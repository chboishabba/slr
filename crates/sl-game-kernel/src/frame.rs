//! Versioned native full-snapshot transport. The receiver checks the actual
//! old/new dependency values, never trusts the producer's dirty claim alone.
//! This is an ordered, single-producer protocol, not an authenticated channel.
use crate::{changed_mask,history::{HistoryChess,End,PositionKey}};
use std::io::{self,Read,Write};
const MAGIC:[u8;4]=*b"DGF1";
const MAX_HISTORY:usize=16384;
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Snapshot{
    pub squares:[u8;64],pub side:u8,pub castling:[u8;2],pub ep:u8,
    pub half:u32,pub full:u32,pub complete:bool,pub claimed:bool,
    pub history:Vec<PositionKey>,pub outcome:u8,
}
impl Snapshot{
    pub fn chess(s:&HistoryChess)->Self{
        let k=s.state_key();let p=&s.current().0;
        let mut squares=[0;64];squares.copy_from_slice(&p[..64]);
        Self{squares,side:p[64],castling:[p[65],p[66]],ep:p[67],
            half:k.halfmove,full:k.fullmove,complete:k.complete_history,
            claimed:k.claimed,history:k.history.clone(),outcome:match s.end(){
                None=>0,Some(End::WhiteMate)=>1,Some(End::BlackMate)=>2,
                Some(End::Stalemate)=>3,Some(End::DeadMaterial)=>4,
                Some(End::Fivefold)=>5,Some(End::SeventyFiveMove)=>6,Some(End::Claimed)=>7}}
    }
    fn metadata_eq(&self,b:&Self)->bool{
        self.side==b.side && self.castling==b.castling && self.ep==b.ep &&
        self.half==b.half && self.full==b.full && self.complete==b.complete &&
        self.claimed==b.claimed && self.history==b.history && self.outcome==b.outcome
    }
    fn valid(&self)->bool{
        self.squares.iter().all(|v|*v<=12) && self.side<=1 &&
        self.castling.iter().all(|v|*v<=3) && self.ep<=64 &&
        self.half<=150 && self.full>0 && self.outcome<=7 &&
        self.history.len()<=MAX_HISTORY &&
        self.history.iter().all(|k|k.0[..64].iter().all(|v|*v<=12) &&
            k.0[64]<=1 && k.0[65]<=3 && k.0[66]<=3 && k.0[67]<=64) &&
        self.history.last().map(|p|p.0[..64]==self.squares[..] &&
            p.0[64]==self.side && p.0[65..67]==self.castling[..] &&
            p.0[67]==self.ep).unwrap_or(false)
    }
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Frame{
    pub stream:[u8;16],pub seq:u64,pub parent:Option<u64>,
    pub dirty:u64,pub metadata_dirty:bool,pub snapshot:Snapshot,
}
fn invalid(s:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidData,s)}
impl Frame{
    pub fn initial(stream:[u8;16],snapshot:Snapshot)->Self{
        Self{stream,seq:0,parent:None,dirty:u64::MAX,metadata_dirty:true,snapshot}
    }
    pub fn next(&self,snapshot:Snapshot)->Option<Self>{
        Some(Self{stream:self.stream,seq:self.seq.checked_add(1)?,parent:Some(self.seq),
            dirty:changed_mask(&self.snapshot.squares,&snapshot.squares),
            metadata_dirty:!self.snapshot.metadata_eq(&snapshot),snapshot})
    }
    pub fn write<W:Write>(&self,w:&mut W)->io::Result<()>{
        if !self.snapshot.valid(){return Err(invalid("invalid snapshot"));}
        w.write_all(&MAGIC)?;w.write_all(&self.stream)?;
        w.write_all(&self.seq.to_le_bytes())?;
        w.write_all(&[u8::from(self.parent.is_some())])?;
        w.write_all(&self.parent.unwrap_or(0).to_le_bytes())?;
        w.write_all(&self.dirty.to_le_bytes())?;
        w.write_all(&[u8::from(self.metadata_dirty)])?;
        let s=&self.snapshot;w.write_all(&s.squares)?;
        w.write_all(&[s.side,s.castling[0],s.castling[1],s.ep])?;
        w.write_all(&s.half.to_le_bytes())?;w.write_all(&s.full.to_le_bytes())?;
        w.write_all(&[u8::from(s.complete),u8::from(s.claimed),s.outcome])?;
        w.write_all(&(s.history.len() as u32).to_le_bytes())?;
        for p in &s.history{w.write_all(&p.0)?;}Ok(())
    }
    pub fn read<R:Read>(r:&mut R)->io::Result<Self>{
        fn bytes<const N:usize,R:Read>(r:&mut R)->io::Result<[u8;N]>{
            let mut a=[0;N];r.read_exact(&mut a)?;Ok(a)
        }
        fn boolean(b:u8)->io::Result<bool>{match b{0=>Ok(false),1=>Ok(true),_=>Err(invalid("invalid bool"))}}
        if bytes::<4,_>(r)?!=MAGIC{return Err(invalid("unsupported frame version"));}
        let stream=bytes::<16,_>(r)?;let seq=u64::from_le_bytes(bytes(r)?);
        let has_parent=boolean(bytes::<1,_>(r)?[0])?;
        let p=u64::from_le_bytes(bytes(r)?);
        if !has_parent && p!=0{return Err(invalid("noncanonical absent parent"));}
        let parent=has_parent.then_some(p);let dirty=u64::from_le_bytes(bytes(r)?);
        let metadata_dirty=boolean(bytes::<1,_>(r)?[0])?;
        let squares=bytes::<64,_>(r)?;let m=bytes::<4,_>(r)?;
        let half=u32::from_le_bytes(bytes(r)?);let full=u32::from_le_bytes(bytes(r)?);
        let flags=bytes::<3,_>(r)?;
        let n=u32::from_le_bytes(bytes(r)?) as usize;
        if n==0 || n>MAX_HISTORY{return Err(invalid("history length out of bounds"));}
        let mut history=Vec::with_capacity(n);
        for _ in 0..n{history.push(PositionKey(bytes::<68,_>(r)?));}
        let snapshot=Snapshot{squares,side:m[0],castling:[m[1],m[2]],ep:m[3],half,full,
            complete:boolean(flags[0])?,claimed:boolean(flags[1])?,outcome:flags[2],history};
        if !snapshot.valid(){return Err(invalid("invalid snapshot"));}
        Ok(Self{stream,seq,parent,dirty,metadata_dirty,snapshot})
    }
}
/// A trusted producer owns rule semantics. The receiver validates structural
/// continuity and masks, not legality of arbitrary externally authored snapshots.
pub struct Receiver{current:Option<Frame>}
impl Receiver{
    pub fn new()->Self{Self{current:None}}
    pub fn current(&self)->Option<&Frame>{self.current.as_ref()}
    pub fn accept(&mut self,frame:Frame)->Result<(),&'static str>{
        if !frame.snapshot.valid(){return Err("invalid snapshot");}
        match &self.current{
            None=>if frame.seq!=0||frame.parent.is_some()||frame.dirty!=u64::MAX||!frame.metadata_dirty{
                return Err("invalid initial frame");
            },
            Some(old)=>{
                if frame.stream!=old.stream || frame.parent!=Some(old.seq) ||
                    old.seq.checked_add(1)!=Some(frame.seq){return Err("stale, foreign or out-of-order frame");}
                if frame.dirty!=changed_mask(&old.snapshot.squares,&frame.snapshot.squares) ||
                    frame.metadata_dirty==old.snapshot.metadata_eq(&frame.snapshot){
                    return Err("inconsistent dirty receipt");
                }
            }
        }
        self.current=Some(frame);Ok(())
    }
}
impl Default for Receiver{fn default()->Self{Self::new()}}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::history::{Session,Action};
    #[test]fn wire_and_stale_rejection(){
        let mut s=Session::new(HistoryChess::start());
        let a=Frame::initial([7;16],Snapshot::chess(s.current()));
        s.uci("e2e4").unwrap();let b=a.next(Snapshot::chess(s.current())).unwrap();
        assert_eq!(b.dirty,(1<<12)|(1<<28));assert!(b.metadata_dirty);
        let mut buf=vec![];a.write(&mut buf).unwrap();b.write(&mut buf).unwrap();
        let mut r=Receiver::new();let mut rd=buf.as_slice();
        r.accept(Frame::read(&mut rd).unwrap()).unwrap();
        let decoded=Frame::read(&mut rd).unwrap();assert_eq!(decoded,b);assert!(rd.is_empty());
        let mut bad=decoded.clone();bad.dirty=0;assert!(r.accept(bad).is_err());
        assert_eq!(r.current(),Some(&a));r.accept(decoded.clone()).unwrap();
        assert!(r.accept(decoded).is_err());
        assert!(s.undo());let c=b.next(Snapshot::chess(s.current())).unwrap();
        assert_eq!(c.snapshot,a.snapshot);assert_eq!(c.seq,2);r.accept(c).unwrap();
    }
    #[test]fn metadata_only_claim(){
        let mut s=Session::new(HistoryChess::from_fen("4k3/8/8/8/8/8/8/R3K3 w - - 100 51").unwrap());
        let a=Frame::initial([2;16],Snapshot::chess(s.current()));
        s.apply(Action::ClaimNow).unwrap();let b=a.next(Snapshot::chess(s.current())).unwrap();
        assert_eq!(b.dirty,0);assert!(b.metadata_dirty);assert_eq!(b.snapshot.outcome,7);
        let mut r=Receiver::new();r.accept(a).unwrap();
        let mut bad=b.clone();bad.metadata_dirty=false;assert!(r.accept(bad).is_err());r.accept(b).unwrap();
    }
}
