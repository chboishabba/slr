//! Operational progress only: never a semantic or persistence receipt.
//! Default stderr heartbeat; stdout remains reserved for machine consumers.
use std::{sync::{Arc,Mutex,Condvar},thread,time::{Duration,Instant}};
use std::io::Write;

#[derive(Debug)]
struct State {
    phase:String,unit:String,total:Option<usize>,done:usize,baseline:usize,
    started:Instant,phase_started:Instant,last_change:Instant,last_emit:Instant,
    detail:String,closed:bool,
}
fn estimate(done:usize,baseline:usize,total:Option<usize>,elapsed:f64,idle:f64)->(Option<f64>,Option<f64>){
    let rate=(done>baseline&&elapsed>0.0).then(||(done-baseline) as f64/elapsed);
    let eta=match (rate,total){
        (Some(r),Some(t)) if done<t&&idle<15.0=>Some((t-done) as f64/r),
        (_,Some(t)) if done==t=>Some(0.0),
        _=>None,
    };
    (rate,eta)
}
/// Campaign estimate uses an immutable workset and actual persisted counts.
/// The previous checkpoint must show net advancement before projecting an ETA.
/// This is a wall-clock scope estimate (possibly including other workers),
/// not a promise of when subsequent semantic or receipt gates will pass.
pub fn checkpoint_estimate(total:usize,baseline:usize,previous:usize,current:usize,elapsed:f64)
    ->Option<(Option<f64>,Option<f64>)>{
    if baseline>previous||previous>current||current>total||!elapsed.is_finite()||elapsed<0.0{
        return None;
    }
    let (rate,eta)=estimate(current,baseline,Some(total),elapsed,0.0);
    Some((rate,if current==previous&&current<total{None}else{eta}))
}

fn emit(s:&mut State,status:&str){
    let now=Instant::now();
    let elapsed=now.duration_since(s.phase_started).as_secs_f64();
    let idle=now.duration_since(s.last_change).as_secs_f64();
    let (rate,eta)=estimate(s.done,s.baseline,s.total,elapsed,idle);
    let total=s.total.map(|v|v.to_string()).unwrap_or_else(||"?".into());
    let remaining=s.total.and_then(|t|t.checked_sub(s.done)).map(|v|v.to_string()).unwrap_or_else(||"?".into());
    let pct=s.total.filter(|t|*t>0&&s.done<=*t).map(|t|format!("{:.1}%",100.0*s.done as f64/t as f64)).unwrap_or_else(||"unknown".into());
    let rate=rate.map(|v|format!("{v:.2}")).unwrap_or_else(||"unknown".into());
    let eta=eta.map(|v|format!("{v:.1}s")).unwrap_or_else(||"unknown".into());
    let activity=if idle>=15.0&&status=="running"{"no_counter_advance"}else{"observed"};
    // Broken log sinks must not abort or change semantic work.
    let _=writeln!(std::io::stderr().lock(),
        "[slr-progress] phase={} state={} activity={} unit={} done={}/{} percent={} remaining={} rate={}/s phase_elapsed={:.1}s elapsed={:.1}s eta={} idle={:.1}s {}",
        s.phase,status,activity,s.unit,s.done,total,pct,remaining,rate,elapsed,
        now.duration_since(s.started).as_secs_f64(),eta,idle,s.detail);
    s.last_emit=now;
}
/// One reporter per operation; phase counters are scoped, never mixed.
/// The background thread reports liveness even during blocking SQL calls.
/// Drop joins the heartbeat and labels early return as interrupted, not success.
pub struct Progress {
    shared:Arc<(Mutex<State>,Condvar)>,
    worker:Option<thread::JoinHandle<()>>,
    enabled:bool,
}
impl Progress {
    pub fn new(phase:&str,unit:&str,total:Option<usize>)->Self{
        let now=Instant::now();
        let shared=Arc::new((Mutex::new(State{phase:phase.into(),unit:unit.into(),total,done:0,baseline:0,
            started:now,phase_started:now,last_change:now,last_emit:now,detail:String::new(),closed:false}),Condvar::new()));
        let enabled=std::env::var("SLR_PROGRESS").as_deref()!=Ok("0");
        let worker=if enabled{
            if let Ok(mut s)=shared.0.lock(){emit(&mut s,"running");}
            let copy=Arc::clone(&shared);
            thread::Builder::new().name("slr-progress".into()).spawn(move||{
                let (lock,cv)=&*copy;
                let Ok(mut state)=lock.lock()else{return};
                while !state.closed{
                    let Ok((next,_))=cv.wait_timeout(state,Duration::from_secs(5))else{return};
                    state=next;
                    if !state.closed&&state.last_emit.elapsed()>=Duration::from_secs(5){emit(&mut state,"running");}
                }
            }).ok()
        }else{None};
        Self{shared,worker,enabled}
    }
    /// Start a new measured phase, including resumed durable baseline.
    pub fn phase(&self,phase:&str,unit:&str,total:Option<usize>,baseline:usize,detail:&str){
        if !self.enabled{return;}
        if let Ok(mut s)=self.shared.0.lock(){
            if s.closed{return;}
            let now=Instant::now();
            s.phase=phase.into();s.unit=unit.into();s.total=total;s.done=baseline;s.baseline=baseline;
            s.phase_started=now;s.last_change=now;s.detail=detail.into();
            emit(&mut s,"running");
        }
    }
    /// Only call after observed work; the detail may describe the next blocking step.
    pub fn update(&self,done:usize,detail:&str){
        if !self.enabled{return;}
        if let Ok(mut s)=self.shared.0.lock(){
            if s.closed{return;}
            if done>s.done{s.last_change=Instant::now();}
            s.done=done;s.detail=detail.into();
            if s.last_emit.elapsed()>=Duration::from_secs(1){emit(&mut s,"running");}
        }
    }
    pub fn finish(&self,status:&str,detail:&str){
        if !self.enabled{return;}
        if let Ok(mut s)=self.shared.0.lock(){
            if s.closed{return;}
            s.detail=detail.into();emit(&mut s,status);s.closed=true;
            self.shared.1.notify_all();
        }
    }
}
impl Drop for Progress{
    fn drop(&mut self){
        self.finish("interrupted","scope exited without terminal receipt");
        if let Some(w)=self.worker.take(){let _=w.join();}
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn resumed_rate_and_eta_exclude_prior_work(){
        assert_eq!(estimate(60,50,Some(100),5.0,0.0),(Some(2.0),Some(20.0)));
    }
    #[test]fn checkpoint_eta_is_scope_bound_and_suppresses_no_advance(){
        assert_eq!(checkpoint_estimate(100,20,40,60,20.0),Some((Some(2.0),Some(20.0))));
        assert_eq!(checkpoint_estimate(100,20,60,60,30.0),Some((Some(40.0/30.0),None)));
        assert_eq!(checkpoint_estimate(100,20,60,59,30.0),None);
        assert_eq!(checkpoint_estimate(100,20,60,101,30.0),None);
        assert_eq!(checkpoint_estimate(100,100,100,100,0.0),Some((None,Some(0.0))));
    }
    #[test]fn no_progress_unknown_scope_and_stale_eta(){
        assert_eq!(estimate(50,50,Some(100),5.0,0.0),(None,None));
        assert_eq!(estimate(60,50,None,5.0,0.0),(Some(2.0),None));
        assert_eq!(estimate(60,50,Some(100),20.0,15.0),(Some(0.5),None));
        assert_eq!(estimate(100,100,Some(100),0.0,0.0),(None,Some(0.0)));
    }
}
