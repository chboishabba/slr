//! Bounded UCI analysis consumer. Only actual legal board moves are emitted.
//! A draw-claim action is not a UCI move; it remains in the rule search and
//! is reported separately if selected. Stop is cooperative between DAG steps.
use crate::{Game,LIMIT,dag::{Dag,Limits,ResourceConfig,Stop},
    history::{Action,HistoryChess},chess_geometry::GeometryChess};
use std::{io::{self,BufRead,Write},sync::{Arc,atomic::{AtomicBool,Ordering}},
    thread::{self,JoinHandle},time::{Duration,Instant}};
#[derive(Clone,Copy,Debug)]
struct Go{depth:u16,steps:u64,time:Option<Duration>,infinite:bool}
fn parse_go(words:&[&str],white:bool)->Result<Go,String>{
    let mut g=Go{depth:12,steps:1_000_000,time:None,infinite:false};
    let (mut w,mut b,mut wi,mut bi)=(None,None,0u64,0u64);
    let mut i=0;let mut explicit=false;
    while i<words.len(){
        let k=words[i];i+=1;
        if k=="infinite"{g.infinite=true;explicit=true;continue;}
        let v:u64=words.get(i).ok_or("go option requires value")?.parse().map_err(|_|"invalid go value")?;i+=1;
        match k{
            "depth"=>{g.depth=u16::try_from(v).map_err(|_|"depth range")?.clamp(1,12);explicit=true;},
            "nodes"=>{g.steps=v;explicit=true;},
            "movetime"=>{g.time=Some(Duration::from_millis(v));explicit=true;},
            "wtime"=>w=Some(v),"btime"=>b=Some(v),"winc"=>wi=v,"binc"=>bi=v,
            "movestogo"=>{}, // Clock allocation is a conservative fixed fraction.
            _=>return Err(format!("unsupported go option {k}")),
        }
    }
    if g.time.is_none(){
        if let Some(ms)=if white{w}else{b}{
            let inc=if white{wi}else{bi};
            g.time=Some(Duration::from_millis((ms/30+inc/2).min(ms.saturating_sub(20)).max(1)));
        }else if !explicit{g.time=Some(Duration::from_millis(1000));}
    }
    Ok(g)
}
pub fn position(words:&[&str])->Result<HistoryChess,String>{
    let (mut s,mut i)=match words.first().copied(){
        Some("startpos")=>(HistoryChess::start(),1),
        Some("fen") if words.len()>=7=>(HistoryChess::from_fen(&words[1..7].join(" "))?,7),
        _=>return Err("position startpos or position fen <six fields>".into()),
    };
    if i<words.len(){
        if words[i]!="moves"{return Err("expected moves".into());}i+=1;
        for m in &words[i..]{s=s.try_uci(m)?;}
    }
    Ok(s)
}
fn line(s:&str){let mut out=io::stdout().lock();let _=writeln!(out,"{s}");let _=out.flush();}
fn search(state:HistoryChess,g:Go,cancel:Arc<AtomicBool>,limits:Limits,resources:ResourceConfig,scratch:usize,proof_scans:usize,retained:Option<Dag<GeometryChess>>)->Option<Dag<GeometryChess>>{
    let max=state.maximizing();let source=GeometryChess::new(state);
    // Fallback is legal, never advertised as a certified minimax decision.
    let mut best=source.moves().into_iter().find_map(|m|if let Action::Move(m)=m{Some(m)}else{None});
    if best.is_none(){line("bestmove 0000");return retained;}
    let start=Instant::now();
    let mut d=match retained{
        Some(d)=>d,
        None=>match Dag::with_resources(source.clone(),1,limits,resources){
            Ok(d)=>d,Err(e)=>{line(&format!("info string resource refusal: {e}"));line(&format!("bestmove {}",best.unwrap()));return None;}
        }
    };
    d.configure_scratch(scratch);d.configure_proof_order(proof_scans);
    let start_steps=d.meter().steps;let start_reuse=d.meter().reused;
    let done=|d:&Dag<GeometryChess>|cancel.load(Ordering::Acquire)||d.meter().steps.saturating_sub(start_steps)>=g.steps||
        g.time.is_some_and(|t|start.elapsed()>=t);
    for depth in 1..=g.depth{
        if done(&d){break;}
        if let Err(e)=d.reroot(source.clone(),depth){line(&format!("info string root refused: {e}"));break;}
        let mut stop=Stop::Budget;
        while !done(&d){
            stop=d.refine(1);if stop!=Stop::Budget{break;}
        }
        let certified=d.certified().copied();
        if let Some(Action::Move(m))=certified{best=Some(m);}
        else if depth==1{
            // Choose pessimistic bound among actual moves, not draw claims.
            if let Some((Action::Move(m),_))=d.alternatives().into_iter().filter(|(a,_)|matches!(a,Action::Move(_)))
                .max_by_key(|(_,v)|if max{(v.lower(),v.upper())}else{(-v.upper(),-v.lower())}){
                best=Some(*m);
            }
        }
        let v=d.bounds();let (lo,hi)=if max{(v.lower(),v.upper())}else{(-v.upper(),-v.lower())};
        line(&format!("info string depth {depth} interval [{lo},{hi}] stop {stop:?} certified {certified:?}"));
        // Mate distance is not available, so never encode terminal magnitude as mate count.
        if v.is_exact()&&v.lower().abs()<LIMIT&&matches!(certified,Some(Action::Move(_))){
            line(&format!("info depth {depth} nodes {} time {} score cp {lo}",d.meter().steps.saturating_sub(start_steps),start.elapsed().as_millis()));
        }
        if matches!(certified,Some(Action::ClaimNow|Action::ClaimByMove(_))){
            line("info string draw claim is available; UCI emits a legal board move instead");
        }
        if matches!(stop,Stop::Payload|Stop::Residency)||done(&d){break;}
    }
    if g.infinite&&!cancel.load(Ordering::Acquire){
        while !cancel.load(Ordering::Acquire){thread::sleep(Duration::from_millis(5));}
    }
    line(&format!("info string retained_nodes {} reused_this_search {} steps_this_search {}",d.resident_nodes(),d.meter().reused.saturating_sub(start_reuse),d.meter().steps.saturating_sub(start_steps)));
    line(&format!("bestmove {}",best.unwrap()));Some(d)
}
struct Worker{cancel:Arc<AtomicBool>,join:JoinHandle<Option<Dag<GeometryChess>>>}
fn stop(worker:&mut Option<Worker>,retained:&mut Option<Dag<GeometryChess>>){
    if let Some(w)=worker.take(){
        w.cancel.store(true,Ordering::Release);
        match w.join.join(){Ok(d)=>*retained=d,Err(_)=>{*retained=None;line("info string search worker failed");}}
    }
}
pub fn run(limits:Limits,mut resources:ResourceConfig,scratch:usize,proof_scans:usize)->Result<(),String>{
    let mut state=HistoryChess::start();let mut worker=None;let mut retained=None;
    for input in io::stdin().lock().lines(){
        let input=match input{Ok(s)=>s,Err(e)=>{stop(&mut worker,&mut retained);return Err(e.to_string());}};let words:Vec<_>=input.split_whitespace().collect();
        match words.first().copied(){
            Some("uci")=>{line("id name DASHI Geometry");line("id author DASHI");line("option name Hash type spin default 256 min 1 max 4096");line("uciok");}
            Some("isready")=>line("readyok"),
            Some("setoption")=>{
                if let ["setoption","name","Hash","value",n]=words.as_slice(){
                    if let Ok(n)=n.parse::<usize>(){if (1..=4096).contains(&n){
                        stop(&mut worker,&mut retained);resources.payload_cap=n*1024*1024;retained=None;continue;
                    }}
                }
                line("info string unsupported option or value");
            }
            Some("ucinewgame")=>{stop(&mut worker,&mut retained);state=HistoryChess::start();retained=None;}
            Some("position")=>{stop(&mut worker,&mut retained);match position(&words[1..]){
                Ok(s)=>state=s,Err(e)=>line(&format!("info string position refused: {e}")),
            }}
            Some("go")=>{stop(&mut worker,&mut retained);match parse_go(&words[1..],state.maximizing()){
                Ok(g)=>{let cancel=Arc::new(AtomicBool::new(false));let c=cancel.clone();let s=state.clone();let old=retained.take();
                    worker=Some(Worker{cancel,join:thread::spawn(move||search(s,g,c,limits,resources,scratch,proof_scans,old))});}
                Err(e)=>line(&format!("info string go refused: {e}")),
            }}
            Some("stop")=>stop(&mut worker,&mut retained),
            Some("quit")=>{stop(&mut worker,&mut retained);return Ok(());}
            Some(_)=>line("info string unsupported command"),
            None=>{},
        }
    }
    stop(&mut worker,&mut retained);Ok(())
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn position_replay_and_admission(){
        let s=position(&["startpos","moves","e2e4","e7e5"]).unwrap();
        assert_eq!(s.state_key().history.len(),3);
        assert!(position(&["startpos","moves","e2e5"]).is_err());
        assert!(position(&["fen","4k3/8/8/8/8/8/8/4K2R","w","K","-","0","1"]).is_ok());
    }
    #[test]fn repeated_go_retains_exact_query_and_fresh_step_budget(){
        let state=HistoryChess::start();let g=parse_go(&["depth","1","nodes","10000"],true).unwrap();
        let d=search(state.clone(),g,Arc::new(AtomicBool::new(false)),Limits::default(),ResourceConfig::default(),0,0,None).unwrap();
        assert!(d.bounds().is_exact());let steps=d.meter().steps;let reuse=d.meter().reused;
        let d=search(state,g,Arc::new(AtomicBool::new(false)),Limits::default(),ResourceConfig::default(),0,0,Some(d)).unwrap();
        assert_eq!(d.meter().steps,steps);assert!(d.meter().reused>reuse);
        d.audit_graph(1000,1000).unwrap();
    }
    #[test]fn bounded_go_parser(){
        let g=parse_go(&["depth","3","nodes","7"],true).unwrap();assert_eq!(g.depth,3);assert_eq!(g.steps,7);
        assert!(parse_go(&["searchmoves","e2e4"],true).is_err());
        assert!(parse_go(&["movetime","1"],true).unwrap().time.is_some());
    }
}
