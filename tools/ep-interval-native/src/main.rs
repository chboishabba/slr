//! CLI emits only numerical candidate receipts for the existing Lean emitter.
use slr_ep_interval::{compose_chain,Engine,Int,Query,MAX_PIECES};
use std::{env,process::ExitCode};

fn integer(s:&str)->Result<Int,String>{
    if s.len()>1235 { return Err("integer width".into()); }
    s.parse().map_err(|_|"invalid integer".into())
}
fn run()->Result<(),String>{
    let args=env::args().skip(1).collect::<Vec<_>>();
    if args.len()<5 || args.len()>4+MAX_PIECES {
        return Err("usage: ep-interval q a lo hi lo,cut,...,hi [next-partition ...]".into());
    }
    let q=integer(&args[0])?; let a=integer(&args[1])?;
    let expected=Query::new(q.clone(),a.clone(),integer(&args[2])?,integer(&args[3])?)
        .map_err(|e|format!("{e:?}"))?;
    let mut engine=Engine::new(); let mut leaves=Vec::new();
    let mut pieces=0usize;
    for leaf in &args[4..] {
        if leaf.len()>(MAX_PIECES+1)*1236 { return Err("partition width".into()); }
        let fields=leaf.split(',').collect::<Vec<_>>();
        if fields.len()<2 || fields.len()>MAX_PIECES+1 { return Err("partition size".into()); }
        pieces+=fields.len()-1;
        if pieces>MAX_PIECES { return Err("partition budget".into()); }
        let points=fields.into_iter().map(integer).collect::<Result<Vec<_>,_>>()?;
        let local=Query::new(q.clone(),a.clone(),points[0].clone(),points.last().unwrap().clone())
            .map_err(|e|format!("{e:?}"))?;
        leaves.push(engine.certify(&local,points).map_err(|e|format!("{e:?}"))?);
    }
    let before=engine.work();
    let result=compose_chain(&expected,leaves).map_err(|e|format!("{e:?}"))?;
    if before!=engine.work() { return Err("unexpected replay".into()); }
    eprintln!("candidate-only: rectangles={} log_misses={} endpoint_misses={}",before.rectangles,before.log_misses,before.endpoint_misses);
    println!("{}",result.receipt().json());
    Ok(())
}
fn main()->ExitCode{
    match run(){Ok(())=>ExitCode::SUCCESS,Err(e)=>{eprintln!("REFUSED: {e}");ExitCode::FAILURE}}
}
