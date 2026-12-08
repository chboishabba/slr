//! Native host staging owner for dashiRTX. The caller supplies an actual
//! renderer completion acknowledgement; this module does NOT issue Vulkan
//! submissions or infer completion from a frame sequence.
use std::{collections::BTreeMap,io::{self,Write}};
use crate::{dag::{Dag,DagGame},frame::{Frame,Delta}};
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub struct Ticket{owner:u64,id:u64}
impl Ticket{pub fn id(self)->u64{self.id}}
static NEXT_OWNER:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);
pub struct Staging{
    owner:u64,next:u64,pending:BTreeMap<Ticket,Vec<u8>>,bytes:usize,base_reserve:usize,
}
struct Bounded<'a>{dst:&'a mut Vec<u8>,limit:usize}
impl Write for Bounded<'_>{
    fn write(&mut self,b:&[u8])->io::Result<usize>{
        if b.len()>self.limit-self.dst.len(){return Err(io::Error::new(io::ErrorKind::InvalidData,"frame length exceeded"));}
        self.dst.extend_from_slice(b);Ok(b.len())
    }
    fn flush(&mut self)->io::Result<()>{Ok(())}
}
impl Staging{
    pub fn new(base_reserve:usize)->Self{
        use std::sync::atomic::Ordering::Relaxed;
        let owner=NEXT_OWNER.fetch_update(Relaxed,Relaxed,|n|n.checked_add(1)).expect("staging owner exhausted");
        Self{owner,next:0,pending:BTreeMap::new(),bytes:0,base_reserve}
    }
    pub fn pending_bytes(&self)->usize{self.bytes}
    pub fn pending_count(&self)->usize{self.pending.len()}
    pub fn bytes(&self,t:Ticket)->Option<&[u8]>{self.pending.get(&t).map(Vec::as_slice)}
    fn stage<G:DagGame>(&mut self,dag:&mut Dag<G>,len:usize,
        encode:impl FnOnce(&mut Bounded<'_>)->io::Result<()>)->Result<Ticket,String>{
        let id=Ticket{owner:self.owner,id:self.next};let next=self.next.checked_add(1).ok_or("ticket overflow")?;
        let previous=self.base_reserve.checked_add(self.bytes).ok_or("reservation overflow")?;
        if dag.payload().reserved!=previous{return Err("external reservation owner mismatch".into());}
        let proposed=previous.checked_add(len).ok_or("reservation overflow")?;
        dag.reserve_external(proposed)?;
        let result=(||{
            let mut buf=Vec::new();buf.try_reserve_exact(len).map_err(|e|e.to_string())?;
            let capacity=buf.capacity();
            dag.reserve_external(previous.checked_add(capacity).ok_or("capacity overflow")?)?;
            encode(&mut Bounded{dst:&mut buf,limit:len}).map_err(|e|e.to_string())?;
            if buf.len()!=len{return Err("frame length mismatch".to_string());}
            Ok(buf)
        })();
        match result{
            Ok(buf)=>{
                self.bytes+=buf.capacity();assert!(self.pending.insert(id,buf).is_none());self.next=next;Ok(id)
            }
            Err(e)=>{dag.reserve_external(previous).expect("restore previous reservation");Err(e)}
        }
    }
    /// Shared wire staging for additional versioned game encodings.
    pub fn wire<G:DagGame>(&mut self,dag:&mut Dag<G>,len:usize,
        encode:impl FnOnce(&mut dyn Write)->io::Result<()>)->Result<Ticket,String>{
        self.stage(dag,len,|w|encode(w))
    }
    pub fn checkpoint<G:DagGame>(&mut self,dag:&mut Dag<G>,f:&Frame)->Result<Ticket,String>{
        let len=f.snapshot.history.len().checked_mul(68).and_then(|n|n.checked_add(129)).ok_or("frame length overflow")?;
        self.stage(dag,len,|w|f.write(w))
    }
    pub fn delta<G:DagGame>(&mut self,dag:&mut Dag<G>,d:&Delta)->Result<Ticket,String>{
        self.stage(dag,d.encoded_len(),|w|d.write(w))
    }
    /// Acknowledgement is ticket-specific, never inferred from newer frames.
    /// Caller is responsible for ensuring downstream access has completed.
    pub fn complete<G:DagGame>(&mut self,dag:&mut Dag<G>,t:Ticket)->Result<(),String>{
        let expected=self.base_reserve.checked_add(self.bytes).ok_or("reservation overflow")?;
        if dag.payload().reserved!=expected{return Err("external reservation owner mismatch".into());}
        let buf=self.pending.remove(&t).ok_or("unknown or retired ticket")?;
        self.bytes-=buf.capacity();drop(buf);
        dag.reserve_external(self.base_reserve+self.bytes).expect("retirement cannot increase reservation");Ok(())
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::{history::HistoryChess,frame::Snapshot,dag::{Limits,ResourceConfig}};
    #[test]fn actual_host_buffer_admission_and_ticket_retirement(){
        let s=HistoryChess::start();let f=Frame::initial([7;16],Snapshot::chess(&s));
        let initial=Dag::new(s.clone(),1).payload().total();
        let mut d=Dag::with_resources(s,1,Limits::default(),ResourceConfig{payload_cap:initial+400,external_reserved:10}).unwrap();
        let mut st=Staging::new(10);
        let a=st.checkpoint(&mut d,&f).unwrap();
        assert_eq!(st.bytes(a).unwrap().len(),197);
        assert_eq!(d.payload().reserved,10+st.pending_bytes());
        assert!(st.checkpoint(&mut d,&f).is_err());
        assert_eq!(st.pending_count(),1);
        st.complete(&mut d,a).unwrap();assert_eq!(d.payload().reserved,10);
        assert!(st.complete(&mut d,a).is_err());
        let b=st.checkpoint(&mut d,&f).unwrap();assert_ne!(a,b);st.complete(&mut d,b).unwrap();
    }
}
