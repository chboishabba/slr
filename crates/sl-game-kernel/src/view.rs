//! Native spatial observer for dashiRTX's selective refresh contract.
//! Only display cells are cached here; rule metadata remains a separate channel.
use crate::{frame::{Frame,Receiver},quadrant_mask,attack::AttackIndex};
#[derive(Debug,Default,PartialEq,Eq)]
pub struct Refresh{pub nodes_examined:u32,pub cells_updated:u32,pub metadata_changed:bool,pub attacks_reopened:u32,pub attack_targets_changed:u64}
const GLYPHS:[u8;13]=*b".PNBRQKpnbrqk";
pub struct BoardView{receiver:Receiver,cells:[u8;64],attacks:AttackIndex}
impl BoardView{
    pub fn new()->Self{Self{receiver:Receiver::new(),cells:[b'.';64],attacks:AttackIndex::new([0;64]).unwrap()}}
    pub fn current(&self)->Option<&Frame>{self.receiver.current()}
    pub fn cells(&self)->&[u8;64]{&self.cells}
    pub fn validate(&self,f:&Frame)->Result<(),&'static str>{self.receiver.validate(f)}
    pub fn accept(&mut self,f:Frame)->Result<Refresh,&'static str>{
        // Reject stale or inconsistent input before touching retained cells.
        self.receiver.accept(f)?;
        let f=self.receiver.current().unwrap();
        let mut receipt=Refresh{metadata_changed:f.metadata_dirty,..Refresh::default()};
        fn refresh(x:u8,y:u8,size:u8,mask:u64,src:&[u8;64],dst:&mut[u8;64],r:&mut Refresh){
            r.nodes_examined+=1;
            if quadrant_mask(x,y,size).unwrap()&mask==0{return;}
            if size==1{
                let i=(8*y+x)as usize;dst[i]=GLYPHS[src[i]as usize];r.cells_updated+=1;
                return;
            }
            let h=size/2;
            for (a,b) in [(x,y),(x+h,y),(x,y+h),(x+h,y+h)]{refresh(a,b,h,mask,src,dst,r);}
        }
        refresh(0,0,8,f.dirty,&f.snapshot.squares,&mut self.cells,&mut receipt);
        let attack=self.attacks.update(f.snapshot.squares).expect("admitted piece codes");
        receipt.attacks_reopened=attack.reopened.count_ones();
        receipt.attack_targets_changed=attack.targets_changed;
        Ok(receipt)
    }
    pub fn attack_counts(&self)->&[[u8;64];2]{self.attacks.counts()}
    pub fn dense_matches(&self)->bool{
        self.receiver.current().map(|f|self.cells.iter().zip(f.snapshot.squares.iter())
            .all(|(a,b)|*a==GLYPHS[*b as usize]) && self.attacks.dense_matches()).unwrap_or(false)
    }
    pub fn ascii(&self)->String{
        let mut out=String::new();
        for r in (0..8).rev(){
            for c in 0..8{out.push(char::from(self.cells[r*8+c]));}
            out.push('\n');
        }
        out
    }
}
impl Default for BoardView{fn default()->Self{Self::new()}}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::{frame::Snapshot,history::{Session,HistoryChess,Action}};
    #[test]fn dense_incremental_equivalence_and_stale_refusal(){
        let mut s=Session::new(HistoryChess::start());
        let mut f=Frame::initial([9;16],Snapshot::chess(s.current()));
        let mut v=BoardView::new();assert_eq!(v.accept(f.clone()).unwrap().cells_updated,64);
        assert!(v.dense_matches());
        for m in ["e2e4","e7e5","g1f3","b8c6","f1b5"]{
            s.uci(m).unwrap();f=f.next(Snapshot::chess(s.current())).unwrap();
            let receipt=v.accept(f.clone()).unwrap();
            assert_eq!(receipt.cells_updated,2);assert!(v.dense_matches());
            let retained=*v.cells();assert!(v.accept(f.clone()).is_err());assert_eq!(v.cells(),&retained);
        }
        while s.undo(){
            f=f.next(Snapshot::chess(s.current())).unwrap();
            v.accept(f.clone()).unwrap();assert!(v.dense_matches());
        }
        assert_eq!(v.ascii(),"rnbqkbnr\npppppppp\n........\n........\n........\n........\nPPPPPPPP\nRNBQKBNR\n");
    }
    #[test]fn metadata_only_refresh(){
        let mut s=Session::new(HistoryChess::from_fen("4k3/8/8/8/8/8/8/R3K3 w - - 100 51").unwrap());
        let f=Frame::initial([4;16],Snapshot::chess(s.current()));
        let mut v=BoardView::new();v.accept(f.clone()).unwrap();
        s.apply(Action::ClaimNow).unwrap();
        let r=v.accept(f.next(Snapshot::chess(s.current())).unwrap()).unwrap();
        assert_eq!(r.cells_updated,0);assert!(r.metadata_changed);assert!(v.dense_matches());
    }
}
