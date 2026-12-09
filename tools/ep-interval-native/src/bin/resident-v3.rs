//! Local original-wire -> resident V3 qualification. Public arithmetic only.
//! Every interval is independently specified and must be exhausted.
use slr_ep_interval::{Int,histogram::Histogram,journal::{Scope,Journal,replay_snapshot,MAX_FRAME,MAX_JOURNAL},resident::Resident};
use std::{env,fs::File,io::Read,process::ExitCode};
fn number(s:&str)->Result<Int,String>{
    if s.len()>1235{return Err("integer width".into());}
    s.parse().map_err(|_|"invalid integer".into())
}
fn run()->Result<(),String>{
    let args=env::args().skip(1).collect::<Vec<_>>();
    if args.len()<9||(args.len()-6)%3!=0||(args.len()-6)/3>33{
        return Err("usage: resident-v3 Q bound lo hi modes(comma-separated) projection_q (dpr1|dpj1 endpoint path)...".into());
    }
    let q=args[0].parse::<usize>().map_err(|_|"modulus")?;
    let bound=args[1].parse::<u64>().map_err(|_|"bound")?;
    let lo=number(&args[2])?;let hi=number(&args[3])?;
    let modes=args[4].split(',').map(str::parse::<u32>).collect::<Result<Vec<_>,_>>().map_err(|_|"modes")?;
    let project=args[5].parse::<usize>().map_err(|_|"projection modulus")?;
    if q==0||q>4096||lo>hi||project==0||q%project!=0||modes.is_empty()||modes.len()>4096{
        return Err("query scope".into());
    }
    let mut cursor=lo.clone();let mut admitted=Vec::new();
    // All external bytes are immutable in memory, with independent
    // unrestricted scope and exact exhaustion. No early count promotion.
    for a in args[6..].chunks_exact(3){
        let h=number(&a[1])?;
        if h<cursor||h>hi{return Err("section endpoint".into());}
        let cap=match a[0].as_str(){"dpr1"=>MAX_FRAME,"dpj1"=>MAX_JOURNAL,_=>return Err("wire format".into())};
        let scope=Scope::new(Int::from(1),Int::from(0),cursor.clone(),h.clone()).map_err(|e|format!("{e:?}"))?;
        let file=File::open(&a[2]).map_err(|e|e.to_string())?;
        if !file.metadata().map_err(|e|e.to_string())?.is_file(){return Err("regular proof file required".into());}
        let mut bytes=Vec::new();file.take(cap as u64+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
        if bytes.len()>cap{return Err("wire cap".into());}
        let prefix=if a[0]=="dpr1"{replay_snapshot(&bytes,&scope,0).map_err(|e|format!("{e:?}"))?.0}
            else{Journal::replay(&bytes,&scope,0).map_err(|e|format!("{e:?}"))?.prefix().clone()};
        admitted.push(Histogram::unrestricted(q,&cursor,&h,&prefix).map_err(|e|format!("{e:?}"))?);
        cursor=h;
    }
    if cursor!=hi{return Err("incomplete joined scope".into());}
    let expected=Histogram::compose_chain(q,&lo,&hi,&admitted).map_err(|e|format!("{e:?}"))?;
    let mut it=admitted.into_iter();
    let mut resident=Resident::open(it.next().ok_or("no sections")?,bound).map_err(|e|format!("{e:?}"))?;
    let chart=resident.chart();let mut results=Vec::new();
    let mut pending=Some(resident.modes(&modes,true).map_err(|e|format!("{e:?}"))?);
    loop{
        let a=pending.take().ok_or("missing observation")?;
        let repeated=resident.modes(&modes,false).map_err(|e|format!("{e:?}"))?;
        if repeated.newly_paid_cells!=0||a.values!=repeated.values||a.chart!=chart||!a.direct_character_checked{return Err("resident replay mismatch".into());}
        let folded=resident.project(project).map_err(|e|format!("{e:?}"))?;
        results.push((a,folded));
        match it.next(){
            Some(delta)=>{
                resident.append(&delta).map_err(|e|format!("{e:?}"))?;
                pending=Some(resident.modes(&modes,true).map_err(|e|format!("{e:?}"))?);
            }
            None=>break,
        }
    }
    if resident.histogram()!=&expected{return Err("joined census mismatch".into());}
    // A fresh whole-interval transform, same pinned backend and authority,
    // checks the resident result without assuming raw spectra are portable.
    let mut direct=Resident::open(expected,bound).map_err(|e|format!("{e:?}"))?;
    if !direct.same_chart(&resident){return Err("different direct chart".into());}
    let final_read=direct.modes(&modes,true).map_err(|e|format!("{e:?}"))?;
    let (last,last_fold)=results.last().ok_or("no observation")?;
    if last.values!=final_read.values||*last_fold!=direct.project(project).map_err(|e|format!("{e:?}"))?{
        return Err("whole-interval parity".into());
    }
    // Publish only after every scope, repeated read, projection and fresh
    // whole-interval comparator has passed. Counts are scoped diagnostics.
    let (radix,generators,residues)=resident.character_coordinates();
    println!("chart radix={:?} generators={:?} residues={:?}",radix,generators,residues);
    for (a,fold) in results{
        println!("generation={} interval=({},{}] p={} order={} root={} modes={:?} values={:?} newly_paid={} compiled={} projection_q={} bins={:?}",
            a.generation,a.lo,a.hi,a.chart.prime,a.chart.phase_order,a.chart.phase_root,a.modes,a.values,a.newly_paid_cells,a.compiled_cells,project,fold);
    }
    println!("PASS original signed V3 replay and fresh whole-interval parity; independent direct character sums checked; no formal kernel or timing claim");
    Ok(())
}
fn main()->ExitCode{match run(){Ok(())=>ExitCode::SUCCESS,Err(e)=>{eprintln!("REFUSED: {e}");ExitCode::FAILURE}}}
