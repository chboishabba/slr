//! Resident Go session, exact move-log wire transport and ticketed renderer
//! staging. DGC1 checkpoints reconstruct from the empty board; DGG1 events
//! are checked by native rules at the receiver. No parallel rules engine.
use crate::{Game,dag::{Dag,Limits,ResourceConfig,Stop},go::{Go,GoKey,Move},go_spectral::StrategicGo,render_stage::{Staging,Ticket}};
use std::io::{self,Read,Write};
const MAX_MOVES:usize=16384;
const CHECKPOINT_HEADER:usize=37;
const EVENT_LEN:usize=30;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum GoAction{Play(Move),Undo}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct GoEvent{stream:[u8;16],seq:u64,action:GoAction}
impl GoEvent{
    pub fn seq(&self)->u64{self.seq}
    pub fn action(&self)->GoAction{self.action}
    pub fn encoded_len(&self)->usize{EVENT_LEN}
    pub fn write<W:Write+?Sized>(&self,w:&mut W)->io::Result<()>{
        w.write_all(b"DGG1")?;w.write_all(&self.stream)?;w.write_all(&self.seq.to_le_bytes())?;
        w.write_all(&encode_action(self.action)?.to_le_bytes())
    }
    pub fn read<R:Read>(r:&mut R)->io::Result<Self>{
        if bytes::<4,_>(r)?!=*b"DGG1"{return Err(invalid("Go event version"));}
        let stream=bytes(r)?;let seq=u64::from_le_bytes(bytes(r)?);
        let action=decode_action(u16::from_le_bytes(bytes(r)?))?;
        Ok(Self{stream,seq,action})
    }
}
fn invalid(s:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidData,s)}
fn bytes<const N:usize,R:Read>(r:&mut R)->io::Result<[u8;N]>{
    let mut a=[0;N];r.read_exact(&mut a)?;Ok(a)
}
fn encode_action(a:GoAction)->io::Result<u16>{
    match a{GoAction::Undo=>Ok(65534),GoAction::Play(Move::Pass)=>Ok(65535),
        GoAction::Play(Move::Place(p)) if p<361=>Ok(p as u16),_=>Err(invalid("Go point"))}
}
fn decode_action(a:u16)->io::Result<GoAction>{
    match a{65534=>Ok(GoAction::Undo),65535=>Ok(GoAction::Play(Move::Pass)),
        0..=360=>Ok(GoAction::Play(Move::Place(a as usize))),_=>Err(invalid("Go action"))}
}
fn replay(n:usize,k:i32,log:&[Move])->Result<Go,String>{
    let mut s=Go::new(n,k).map_err(|e|format!("{e:?}"))?;
    for &m in log{s.play(m).map_err(|e|format!("{e:?}"))?;}Ok(s)
}
fn checkpoint<W:Write+?Sized>(w:&mut W,stream:[u8;16],seq:u64,n:usize,k:i32,log:&[Move])->io::Result<()>{
    w.write_all(b"DGC1")?;w.write_all(&stream)?;w.write_all(&seq.to_le_bytes())?;
    w.write_all(&[n as u8])?;w.write_all(&k.to_le_bytes())?;
    w.write_all(&(log.len() as u32).to_le_bytes())?;
    for &m in log{w.write_all(&encode_action(GoAction::Play(m))?.to_le_bytes())?;}Ok(())
}
pub struct GoRuntime{
    dag:Dag<StrategicGo>,log:Vec<Move>,max_moves:usize,stream:[u8;16],seq:u64,
    last:Option<GoEvent>,komi2:i32,depth:u16,staging:Staging,
}
impl GoRuntime{
    pub fn new(n:usize,k:i32,stream:[u8;16],depth:u16,limits:Limits,
        mut resources:ResourceConfig,max_moves:usize)->Result<Self,String>{
        if !(1..=MAX_MOVES).contains(&max_moves)||depth==0{return Err("invalid Go session limits".into());}
        let minimum=max_moves.checked_mul(std::mem::size_of::<Move>()).and_then(|n|n.checked_add(resources.external_reserved)).ok_or("log reservation overflow")?;
        if minimum>resources.payload_cap{return Err("log reservation exceeds payload cap".into());}
        let mut log=Vec::new();log.try_reserve_exact(max_moves).map_err(|e|e.to_string())?;
        resources.external_reserved=resources.external_reserved.checked_add(log.capacity()*std::mem::size_of::<Move>()).ok_or("log reservation overflow")?;
        let state=Go::new(n,k).map_err(|e|format!("{e:?}"))?;
        let mut dag=Dag::with_resources(StrategicGo::new(state),depth,limits,resources)?;dag.enable_geometry_order();
        Ok(Self{dag,log,max_moves,stream,seq:0,last:None,komi2:k,depth,staging:Staging::new(resources.external_reserved)})
    }
    pub fn state(&self)->&Go{self.dag.root_state().state()}
    pub fn dag(&self)->&Dag<StrategicGo>{&self.dag}
    pub fn log(&self)->&[Move]{&self.log}
    pub fn komi2(&self)->i32{self.komi2}
    pub fn seq(&self)->u64{self.seq}
    pub fn refine(&mut self,steps:u64)->Stop{self.dag.refine(steps)}
    pub fn configure_scratch(&mut self,bytes:usize){self.dag.configure_scratch(bytes);}
    pub(crate) fn set_payload_cap(&mut self,cap:usize)->Result<(),String>{self.dag.set_payload_cap(cap).map_err(str::to_owned)}
    pub fn apply(&mut self,action:GoAction)->Result<GoEvent,String>{
        let seq=self.seq.checked_add(1).ok_or("Go sequence overflow")?;
        let log=&self.log;let k=self.komi2;let cap=self.max_moves;
        // Admission precedes construction and publication; undo replay
        // and proposed successor are both under the declared scratch.
        self.dag.reroot_from(self.depth,|root|match action{
            GoAction::Play(m)=>{
                if log.len()==cap{return Err("move log capacity".into());}
                root.try_play(m).map_err(|e|format!("{e:?}"))
            }
            GoAction::Undo=>{
                let end=log.len().checked_sub(1).ok_or("cannot undo initial board")?;
                Ok(root.rebase(replay(root.state().size(),k,&log[..end])?))
            }
        })?;
        match action{GoAction::Play(m)=>self.log.push(m),GoAction::Undo=>{self.log.pop();}}
        self.seq=seq;let e=GoEvent{stream:self.stream,seq,action};self.last=Some(e);Ok(e)
    }
    /// Best admitted finite-horizon action; if unresolved, pessimistic
    /// bound and geometry ordering choose a heuristic, never a certificate.
    pub fn genmove(&mut self,steps:u64)->Result<(Move,bool),String>{
        if self.state().terminal().is_some(){return Err("game over".into());}
        self.refine(steps);
        let certified=self.dag.certified().copied();
        let chosen=if let Some(m)=certified{m}else{
            let alternatives=self.dag.alternatives();let max=self.state().maximizing();
            let moves:Vec<_>=if alternatives.is_empty(){self.state().moves()}else{alternatives.iter().map(|(m,_)|**m).collect()};
            let priorities=self.state().geometry_priorities(&moves);
            let i=(0..moves.len()).max_by_key(|&i|{
                let bound=alternatives.get(i).map(|(_,b)|if max{b.lower()}else{-b.upper()}).unwrap_or(0);
                (bound,priorities[i],std::cmp::Reverse(i))
            }).ok_or("no legal Go action")?;moves[i]
        };
        self.apply(GoAction::Play(chosen))?;Ok((chosen,certified.is_some()))
    }
    pub fn stage_checkpoint(&mut self)->Result<Ticket,String>{
        let n=self.state().size();let stream=self.stream;let seq=self.seq;let k=self.komi2;let log=&self.log;
        self.staging.wire(&mut self.dag,CHECKPOINT_HEADER+2*log.len(),|w|checkpoint(w,stream,seq,n,k,log))
    }
    pub fn stage_event(&mut self,e:&GoEvent)->Result<Ticket,String>{
        if self.last.as_ref()!=Some(e){return Err("Go event not current".into());}
        self.staging.wire(&mut self.dag,EVENT_LEN,|w|e.write(w))
    }
    pub fn staged_bytes(&self,t:Ticket)->Option<&[u8]>{self.staging.bytes(t)}
    pub fn complete_staging(&mut self,t:Ticket)->Result<(),String>{self.staging.complete(&mut self.dag,t)}
}
/// Independently replayed renderer state; no caller-supplied dirty mask is
/// trusted. Checkpoints explicitly initialize a receiver, not overwrite it.
static NEXT_RECEIVER:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);
pub struct GoReceiver{state:Go,log:Vec<Move>,stream:[u8;16],seq:u64,komi2:i32,owner:u64}
/// Opaque proposal produced only after predecessor and rule checks.
pub(crate) struct GoReplay{event:GoEvent,owner:u64,predecessor:GoKey,state:Go,dirty:Vec<usize>}
impl GoReplay{
    pub(crate) fn state(&self)->&Go{&self.state}
    pub(crate) fn dirty(&self)->&[usize]{&self.dirty}
}
impl GoReceiver{
    pub fn read_checkpoint<R:Read>(r:&mut R)->io::Result<Self>{
        if bytes::<4,_>(r)?!=*b"DGC1"{return Err(invalid("Go checkpoint version"));}
        let stream=bytes(r)?;let seq=u64::from_le_bytes(bytes(r)?);
        let n=bytes::<1,_>(r)?[0] as usize;let komi2=i32::from_le_bytes(bytes(r)?);
        let len=u32::from_le_bytes(bytes(r)?) as usize;
        if len>MAX_MOVES||seq<(len as u64)||(seq-len as u64)%2!=0{return Err(invalid("Go log length or sequence"));}
        let mut log=Vec::with_capacity(len);
        for _ in 0..len{match decode_action(u16::from_le_bytes(bytes(r)?))?{
            GoAction::Play(m)=>log.push(m),GoAction::Undo=>return Err(invalid("undo in checkpoint log"))
        }}
        let state=replay(n,komi2,&log).map_err(|e|invalid(&e))?;
        use std::sync::atomic::Ordering::Relaxed;
        let owner=NEXT_RECEIVER.fetch_update(Relaxed,Relaxed,|n|n.checked_add(1)).map_err(|_|invalid("Go receiver owner exhausted"))?;
        Ok(Self{state,log,stream,seq,komi2,owner})
    }
    pub fn state(&self)->&Go{&self.state}
    pub fn seq(&self)->u64{self.seq}
    pub(crate) fn preview(&self,e:GoEvent)->Result<GoReplay,String>{
        if e.stream!=self.stream||self.seq.checked_add(1)!=Some(e.seq){return Err("stale or foreign Go event".into());}
        let next=match e.action{
            GoAction::Play(m)=>{
                if self.log.len()==MAX_MOVES{return Err("Go replay capacity".into());}
                let mut s=self.state.clone();s.play(m).map_err(|e|format!("{e:?}"))?;s
            }
            GoAction::Undo=>{let end=self.log.len().checked_sub(1).ok_or("cannot undo initial board")?;
                replay(self.state.size(),self.komi2,&self.log[..end])?}
        };
        let dirty=(0..self.state.size()*self.state.size()).filter(|&p|self.state.at(p)!=next.at(p)).collect();
        Ok(GoReplay{event:e,owner:self.owner,predecessor:self.state.oriented_key(),state:next,dirty})
    }
    pub(crate) fn commit(&mut self,p:GoReplay)->Result<Vec<usize>,String>{
        let e=p.event;
        if p.owner!=self.owner||e.stream!=self.stream||self.seq.checked_add(1)!=Some(e.seq)||p.predecessor!=self.state.oriented_key(){return Err("stale Go replay proposal".into());}
        match e.action{GoAction::Play(m)=>{self.log.try_reserve(1).map_err(|e|e.to_string())?;self.log.push(m);},GoAction::Undo=>{self.log.pop();}}
        self.state=p.state;self.seq=e.seq;Ok(p.dirty)
    }
    pub fn accept(&mut self,e:GoEvent)->Result<Vec<usize>,String>{
        let p=self.preview(e)?;self.commit(p)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn resident_event_capture_pass_undo_and_staging(){
        let mut r=GoRuntime::new(3,1,[3;16],2,Limits::default(),ResourceConfig::default(),64).unwrap();
        let t=r.stage_checkpoint().unwrap();
        let mut recv=GoReceiver::read_checkpoint(&mut r.staged_bytes(t).unwrap()).unwrap();r.complete_staging(t).unwrap();
        for m in [Move::Place(1),Move::Place(4),Move::Place(3),Move::Pass,Move::Place(5),Move::Pass,Move::Place(7)]{
            let e=r.apply(GoAction::Play(m)).unwrap();
            let t=r.stage_event(&e).unwrap();let d=GoEvent::read(&mut r.staged_bytes(t).unwrap()).unwrap();
            let dirty=recv.accept(d).unwrap();assert_eq!(recv.state().oriented_key(),r.state().oriented_key());
            if m==Move::Pass{assert!(dirty.is_empty());}
            assert!(recv.accept(d).is_err());r.complete_staging(t).unwrap();
        }
        assert_eq!(r.state().at(4),None);
        let e=r.apply(GoAction::Undo).unwrap();assert_eq!(recv.accept(e).unwrap(),vec![4,7]);
        assert_eq!(recv.state().oriented_key(),r.state().oriented_key());assert!(r.dag().audit_payload().is_ok());
    }
    #[test]fn proposals_are_receiver_owned_even_for_same_checkpoint(){
        let mut r=GoRuntime::new(3,0,[1;16],1,Limits::default(),ResourceConfig::default(),32).unwrap();
        let t=r.stage_checkpoint().unwrap();let bytes=r.staged_bytes(t).unwrap();
        let a=GoReceiver::read_checkpoint(&mut &bytes[..]).unwrap();
        let mut b=GoReceiver::read_checkpoint(&mut &bytes[..]).unwrap();r.complete_staging(t).unwrap();
        let e=r.apply(GoAction::Play(Move::Place(0))).unwrap();
        let proposal=a.preview(e).unwrap();
        assert!(b.commit(proposal).is_err());assert_eq!(b.seq(),0);
        assert!(b.accept(e).is_ok());
    }
    #[test]fn transition_scratch_refusal_preserves_root_and_log(){
        let mut r=GoRuntime::new(3,0,[1;16],1,Limits::default(),ResourceConfig::default(),32).unwrap();
        let before=r.state().oriented_key();let cap=r.dag().payload_cap();r.configure_scratch(cap);
        assert!(r.apply(GoAction::Play(Move::Place(0))).is_err());
        assert_eq!(r.state().oriented_key(),before);assert_eq!(r.seq(),0);assert!(r.log().is_empty());
        assert_eq!(r.dag().scratch_reserved(),0);
        r.configure_scratch(1024);r.apply(GoAction::Play(Move::Place(0))).unwrap();
        assert_eq!(r.dag().scratch_reserved(),0);r.dag().audit_payload().unwrap();
    }
    #[test]fn illegal_and_capacity_refusals_are_atomic(){
        let mut r=GoRuntime::new(2,0,[1;16],1,Limits::default(),ResourceConfig::default(),1).unwrap();
        r.apply(GoAction::Play(Move::Place(0))).unwrap();
        let key=r.state().oriented_key();let seq=r.seq();
        assert!(r.apply(GoAction::Play(Move::Place(1))).is_err());
        assert_eq!(r.state().oriented_key(),key);assert_eq!(r.seq(),seq);
        r.apply(GoAction::Undo).unwrap();assert!(r.log().is_empty());
    }
}
