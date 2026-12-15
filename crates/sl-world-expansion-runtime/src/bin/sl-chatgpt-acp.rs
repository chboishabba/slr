//! Native text-only ACP provider for the existing authorized ITIR worker.
//! This is a single-process integration slice, NOT durable ACP session load.
//! The re-gpt operation owner retains remote mutation receipts. Never restart
//! an uncertain ACP session or create another conversation to retry it.
//! Explicit operator opt-in; do not expose to untrusted workers or assume
//! that a local cwd is a remote sandbox.
use sensiblaw_world_expansion_runtime::factory_ports::CommandPort;
use serde::Deserialize;
use serde_json::{json,Value};
use std::{collections::{BTreeMap,BTreeSet},fs::File,io::{self,BufRead,Read,Write},
    path::{Path,PathBuf},sync::{Arc,atomic::{AtomicBool,Ordering},mpsc},
    thread,time::{Duration,Instant,SystemTime,UNIX_EPOCH}};

const MAX_LINE:usize=1_048_576;
const MAX_PROMPT:usize=100_000;
const CREATE:&str="itir.chatgpt.create_conversation";
const CONTINUE:&str="itir.chatgpt.dispatch_worker";
const STATUS:&str="itir.chatgpt.operation_status";

#[derive(Clone,Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {worker:CommandPort,allowed_root:PathBuf}
#[derive(Default)]
struct Session {conversation:Option<String>}
struct Active {id:Value,session:String,cancel:Arc<AtomicBool>}
struct Done {conversation:Option<String>,operation:Option<String>,answer:Option<String>}
enum Event {Input(Value),BadInput,End,Done(Done)}

fn nonempty(v:&Value,key:&str)->Option<String>{
    v.get(key).and_then(Value::as_str).filter(|s|!s.trim().is_empty()).map(str::to_owned)
}
fn read_bounded(reader:impl Read)->Result<Vec<u8>,String>{
    let mut b=Vec::new();
    reader.take(MAX_LINE as u64+1).read_to_end(&mut b).map_err(|_|"read failed")?;
    if b.len()>MAX_LINE{return Err("input too large".into());}Ok(b)
}
fn call(cfg:&Config,tool:&str,payload:Value,deadline:Instant)->Result<Value,String>{
    if !matches!(tool,CREATE|CONTINUE|STATUS){return Err("outside worker tool allowlist".into());}
    let remaining=deadline.saturating_duration_since(Instant::now()).as_secs();
    if remaining==0{return Err("operation deadline".into());}
    let mut port=cfg.worker.clone();
    port.timeout_seconds=port.timeout_seconds.min(remaining);
    let bytes=serde_json::to_vec(&json!({"tool":tool,"payload":payload}))
        .map_err(|_|"request encoding failed")?;
    let response=port.call_bytes(&bytes)?;
    let v:Value=serde_json::from_slice(&response).map_err(|_|"malformed worker response")?;
    if v["ok"]!=true||!v["result"]["operation"].is_object(){
        return Err("missing worker operation receipt".into());
    }
    Ok(v["result"]["operation"].clone())
}
fn turn(cfg:Config,mut conversation:Option<String>,prompt:String,cancel:Arc<AtomicBool>)->Done{
    let mut operation=None;
    let mut answer=None;
    let deadline=Instant::now()+Duration::from_secs(90);
    let _=(||->Result<(),String>{
        if cancel.load(Ordering::Acquire){return Err("cancelled".into());}
        // Exactly one invocation. Never fall back to create or retry.
        let mut current=match &conversation{
            None=>call(&cfg,CREATE,json!({"prompt":prompt,"follow":false}),deadline)?,
            Some(c)=>call(&cfg,CONTINUE,json!({"conversation_id":c,"prompt":prompt,"follow":false}),deadline)?,
        };
        operation=nonempty(&current,"operation_id");
        let id=operation.as_ref().ok_or("missing operation identity")?.clone();
        loop{
            if nonempty(&current,"operation_id").as_deref()!=Some(id.as_str()){
                return Err("operation identity changed".into());
            }
            if let Some(c)=nonempty(&current,"conversation_id"){
                if conversation.as_ref().is_some_and(|old|old!=&c){
                    return Err("conversation identity changed".into());
                }
                conversation=Some(c);
            }
            if cancel.load(Ordering::Acquire){return Err("cancelled".into());}
            match current["state"].as_str(){
                Some("complete")=>{
                    if conversation.is_none(){return Err("missing conversation identity".into());}
                    answer=nonempty(&current,"assistant_text");
                    if answer.is_none(){return Err("no operation-attributed answer".into());}
                    return Ok(());
                },
                Some("async_starting"|"committed"|"committed_pending")=>{
                    if deadline.saturating_duration_since(Instant::now())<Duration::from_secs(3){
                        return Err("operation deadline".into());
                    }
                    thread::sleep(Duration::from_secs(2));
                    if cancel.load(Ordering::Acquire){return Err("cancelled".into());}
                    current=call(&cfg,STATUS,json!({"operation_id":id}),deadline)?;
                },
                _=>return Err("operation not complete".into())
            }
        }
    })();
    Done{conversation,operation,answer}
}
fn send(v:Value)->Result<(),String>{
    let mut o=io::stdout().lock();
    serde_json::to_writer(&mut o,&v).map_err(|_|"ACP write failed")?;
    o.write_all(b"\n").and_then(|_|o.flush()).map_err(|_|"ACP write failed".into())
}
fn result(id:&Value,v:Value)->Result<(),String>{send(json!({"jsonrpc":"2.0","id":id,"result":v}))}
fn error(id:&Value,code:i32,message:&str)->Result<(),String>{
    send(json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}}))
}
fn main(){
    if let Err(e)=execute(){eprintln!("{e}");std::process::exit(2)}
}
fn execute()->Result<(),String>{
    if std::env::var("SLR_ACP_SINGLE_PROCESS").as_deref()!=Ok("1"){
        return Err("single-process ACP smoke explicitly disabled".into());
    }
    let file=std::env::var("SLR_ACP_CONFIG").map_err(|_|"protected ACP config required")?;
    if !Path::new(&file).is_absolute(){return Err("absolute config required".into());}
    let cfg:Config=serde_json::from_slice(&read_bounded(File::open(file).map_err(|_|"config unavailable")?)?)
        .map_err(|_|"invalid config")?;
    let root=cfg.allowed_root.canonicalize().map_err(|_|"root unavailable")?;
    if !root.is_dir(){return Err("invalid root".into());}
    let (tx,rx)=mpsc::channel::<Event>();
    let input_tx=tx.clone();
    thread::spawn(move||{
        let mut stdin=io::stdin().lock();
        loop{
            let mut line=Vec::new();
            match (&mut stdin).take(MAX_LINE as u64+1).read_until(b'\n',&mut line){
                Ok(0)=>break,
                Ok(_) if line.len()<=MAX_LINE=>{
                    let event=serde_json::from_slice(&line).map(Event::Input).unwrap_or(Event::BadInput);
                    if input_tx.send(event).is_err(){return;}
                },
                _=>{let _=input_tx.send(Event::BadInput);break;}
            }
        }
        let _=input_tx.send(Event::End);
    });
    let nonce=SystemTime::now().duration_since(UNIX_EPOCH).map_err(|_|"clock unavailable")?.as_nanos();
    let mut sessions=BTreeMap::<String,Session>::new();
    let mut initialized=false;let mut frozen=false;let mut ended=false;
    let mut active:Option<Active>=None;
    let mut seen=BTreeSet::new();
    while let Ok(event)=rx.recv(){
        match event{
            Event::End=>{
                ended=true;
                if let Some(a)=&active{a.cancel.store(true,Ordering::Release);}
                else{break;}
            },
            Event::BadInput=>error(&Value::Null,-32700,"Invalid or oversized JSON")?,
            Event::Done(d)=>{
                let a=active.take().ok_or("unexpected worker result")?;
                if ended {break;}
                if a.cancel.load(Ordering::Acquire){
                    frozen=true;result(&a.id,json!({"stopReason":"cancelled"}))?;
                }else if let (Some(c),Some(answer))=(d.conversation,d.answer){
                    sessions.get_mut(&a.session).ok_or("missing session")?.conversation=Some(c);
                    send(json!({"jsonrpc":"2.0","method":"session/update","params":{
                        "sessionId":a.session,"update":{"sessionUpdate":"agent_message_chunk",
                        "content":{"type":"text","text":answer}}}}))?;
                    result(&a.id,json!({"stopReason":"end_turn"}))?;
                }else{
                    frozen=true;
                    error(&a.id,-32603,&format!("ITIR operation held: {}; reconcile, never resend",
                        d.operation.as_deref().unwrap_or("unknown")))?;
                }
            },
            Event::Input(msg)=>{
                if ended{continue;}
                let id=msg.get("id").cloned().unwrap_or(Value::Null);
                let notification=msg.get("id").is_none();
                if msg["jsonrpc"]!="2.0"||!msg["method"].is_string()||
                    (!id.is_null()&&!id.is_string()&&!id.is_i64()&&!id.is_u64()){
                    error(&Value::Null,-32600,"Invalid request")?;continue;
                }
                let method=msg["method"].as_str().unwrap_or("");
                let params=&msg["params"];
                if !notification{
                    if seen.len()>=4096{return Err("RPC request capacity exhausted; no automatic restart".into());}
                    let key=serde_json::to_string(&id).map_err(|_|"invalid id")?;
                    if !seen.insert(key){continue;}
                }
                if method=="session/cancel"{
                    if let Some(a)=&active{
                        if params["sessionId"]==a.session{a.cancel.store(true,Ordering::Release);}
                    }
                    if !notification{result(&id,json!({}))?;}
                    continue;
                }
                if notification{continue;}
                match method{
                    "initialize"=>{
                        if params["protocolVersion"].as_u64()!=Some(1){
                            error(&id,-32602,"ACP v1 required")?;continue;
                        }
                        initialized=true;
                        result(&id,json!({"protocolVersion":1,"agentCapabilities":{"loadSession":false,
                            "promptCapabilities":{"image":false,"audio":false,"embeddedContext":false},
                            "mcpCapabilities":{"http":false,"sse":false}},
                            "agentInfo":{"name":"slr-chatgpt","title":"SLR ChatGPT via ITIR","version":"0.1.0"},
                            "authMethods":[]}))?;
                    },
                    "session/new" if initialized=>{
                        let valid=params["cwd"].as_str().map(Path::new).filter(|p|p.is_absolute())
                            .and_then(|p|p.canonicalize().ok()).is_some_and(|p|p.is_dir()&&p.starts_with(&root));
                        if !valid||frozen||sessions.len()>=128{
                            error(&id,-32603,"Invalid scope, held process or session capacity")?;continue;
                        }
                        let sid=format!("slr-acp-{}-{nonce}-{}",std::process::id(),sessions.len());
                        sessions.insert(sid.clone(),Session::default());
                        result(&id,json!({"sessionId":sid}))?;
                    },
                    "session/prompt" if initialized=>{
                        let sid=params["sessionId"].as_str().unwrap_or("");
                        let Some(s)=sessions.get(sid)else{error(&id,-32602,"Unknown session")?;continue;};
                        if active.is_some()||frozen{error(&id,-32603,"Busy or held; no dispatch")?;continue;}
                        let Some(parts)=params["prompt"].as_array()else{error(&id,-32602,"Text prompt required")?;continue;};
                        let texts:Option<Vec<_>>=parts.iter().map(|p|if p["type"]=="text"{p["text"].as_str()}else{None}).collect();
                        let Some(texts)=texts else{error(&id,-32602,"Text only")?;continue;};
                        let prompt=texts.join("\n");
                        if prompt.trim().is_empty()||prompt.len()>MAX_PROMPT{error(&id,-32602,"Empty or oversized prompt")?;continue;}
                        let cancel=Arc::new(AtomicBool::new(false));
                        active=Some(Active{id,session:sid.into(),cancel:cancel.clone()});
                        let worker=cfg.clone();let conversation=s.conversation.clone();let done=tx.clone();
                        thread::spawn(move||{let _=done.send(Event::Done(turn(worker,conversation,prompt,cancel)));});
                    },
                    _=>error(&id,-32601,"Unsupported method or initialize required")?
                }
            }
        }
    }
    Ok(())
}
