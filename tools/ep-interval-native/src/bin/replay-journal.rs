//! Independent immutable-byte replay. Reads original DPR1/DPJ1 bytes from
//! stdin; no file publication, cursor trust or prime search.
use slr_ep_interval::{Int,journal::{Scope,Journal,replay_snapshot,MAX_FRAME,MAX_JOURNAL}};
use std::{env,io::{self,Read},process::ExitCode};
fn number(s:&str)->Result<Int,String>{
    if s.len()>1235{return Err("integer width".into());}
    s.parse().map_err(|_|"invalid integer".into())
}
fn run()->Result<(),String>{
    let a=env::args().skip(1).collect::<Vec<_>>();
    if a.len()!=6{return Err("usage: replay-journal dpr1|dpj1 q a lo hi min_checked < proof".into());}
    let cap=match a[0].as_str(){"dpr1"=>MAX_FRAME,"dpj1"=>MAX_JOURNAL,_=>return Err("format".into())};
    let scope=Scope::new(number(&a[1])?,number(&a[2])?,number(&a[3])?,number(&a[4])?).map_err(|e|format!("{e:?}"))?;
    let floor=a[5].parse::<usize>().map_err(|_|"floor")?;
    let mut bytes=Vec::new();io::stdin().lock().take(cap as u64+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
    if bytes.len()>cap{return Err("byte cap".into());}
    let (prefix,work,compact)=if a[0]=="dpj1"{
        let j=Journal::replay(&bytes,&scope,floor).map_err(|e|format!("{e:?}"))?;
        let compact=match j.compact_snapshot(){
            Ok(b)=>Some(b.len()),
            Err(slr_ep_interval::journal::ReplayError::CompactionUnavailable)=>None,
            Err(e)=>return Err(format!("{e:?}")),
        };
        (j.prefix().clone(),j.work(),compact)
    }else{
        let (p,w)=replay_snapshot(&bytes,&scope,floor).map_err(|e|format!("{e:?}"))?;
        (p,w,None)
    };
    let primes=prefix.primes().map(ToString::to_string).collect::<Vec<_>>().join(",");
    let next=prefix.next().map(ToString::to_string).unwrap_or_else(||"null".into());
    let exact=prefix.exact_count().map(|n|n.to_string()).unwrap_or_else(||"null".into());
    let compact=compact.map(|n|n.to_string()).unwrap_or_else(||"null".into());
    println!(concat!("{{\"checked\":{},\"count\":{},\"complete\":{},\"next\":{},",
        "\"exact_count\":{},\"primes\":[{}],\"verified_nodes\":{},\"reused_nodes\":{},",
        "\"witness_checks\":{},\"compact_bytes\":{}}}"),prefix.checked(),prefix.count(),
        prefix.complete(),next,exact,primes,work.verified_nodes,work.reused_nodes,work.witness_checks,compact);
    Ok(())
}
fn main()->ExitCode{match run(){Ok(())=>ExitCode::SUCCESS,Err(e)=>{eprintln!("REFUSED: {e}");ExitCode::FAILURE}}}
