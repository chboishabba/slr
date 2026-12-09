//! Offline EP3 candidate receipt; explicit independent scope and leaf cuts.
use slr_ep_interval::{Int,MAX_PIECES,weighted::{Query,WeightedEngine,compose_chain}};
use std::{env,process::ExitCode};
fn number(s:&str)->Result<Int,String>{
    if s.len()>1235{return Err("integer width".into());}
    s.parse().map_err(|_|"invalid integer".into())
}
fn run()->Result<(),String>{
    let args=env::args().skip(1).collect::<Vec<_>>();
    if args.len()<4 || args.len()>3+MAX_PIECES+1{
        return Err("usage: ep3 q a lo hi [interior cuts in increasing order]".into());
    }
    let q=number(&args[0])?;let a=number(&args[1])?;
    let lo=number(&args[2])?;let hi=number(&args[3])?;
    let expected=Query::new(q.clone(),a.clone(),lo.clone(),hi.clone()).map_err(|e|format!("{e:?}"))?;
    let mut cuts=vec![lo];for s in &args[4..]{cuts.push(number(s)?);}cuts.push(hi);
    let mut engine=WeightedEngine::new();
    let mut sections=Vec::new();
    for pair in cuts.windows(2){
        let leaf=Query::new(q.clone(),a.clone(),pair[0].clone(),pair[1].clone()).map_err(|e|format!("{e:?}"))?;
        sections.push(engine.certify(&leaf).map_err(|e|format!("{e:?}"))?);
    }
    let work=engine.work();
    let section=compose_chain(&expected,sections).map_err(|e|format!("{e:?}"))?;
    if engine.work()!=work{return Err("unexpected replay".into());}
    eprintln!("candidate only: {work:?}");
    println!("{}",section.receipt().json().map_err(|e|format!("{e:?}"))?);
    Ok(())
}
fn main()->ExitCode{match run(){Ok(())=>ExitCode::SUCCESS,Err(e)=>{eprintln!("REFUSED: {e}");ExitCode::FAILURE}}}
