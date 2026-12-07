//! Geometric attacked-square observer, not a legal-move generator.
//! A pinned piece still attacks geometrically. Slider observation depends on
//! source plus each ray prefix through its first blocker (inclusive).
use crate::changed_mask;
#[derive(Clone,Copy,Debug,PartialEq,Eq,Default)]
pub struct Ray{pub targets:u64,pub dependencies:u64}
const ORTH:[(i8,i8);4]=[(1,0),(-1,0),(0,1),(0,-1)];
const DIAG:[(i8,i8);4]=[(1,1),(1,-1),(-1,1),(-1,-1)];
const KING:[(i8,i8);8]=[(1,0),(-1,0),(0,1),(0,-1),(1,1),(1,-1),(-1,1),(-1,-1)];
const KNIGHT:[(i8,i8);8]=[(1,2),(2,1),(-1,2),(-2,1),(1,-2),(2,-1),(-1,-2),(-2,-1)];
fn offset(src:usize,dx:i8,dy:i8)->Option<usize>{
    let x=(src%8)as i8+dx;let y=(src/8)as i8+dy;
    if (0..8).contains(&x)&&(0..8).contains(&y){Some((8*y+x)as usize)}else{None}
}
fn observe(board:&[u8;64],src:usize)->Ray{
    let mut r=Ray{targets:0,dependencies:1u64<<src};
    let p=board[src];if p==0{return r;}
    let kind=(p-1)%6+1;
    let pawn=[(-1,if p<=6{1}else{-1}),(1,if p<=6{1}else{-1})];
    let (dirs,slide):(&[(i8,i8)],bool)=match kind{
        1=>(&pawn,false),2=>(&KNIGHT,false),3=>(&DIAG,true),
        4=>(&ORTH,true),5=>(&KING,true),6=>(&KING,false),_=>unreachable!()
    };
    for &(dx,dy) in dirs{
        let mut q=src;
        while let Some(t)=offset(q,dx,dy){
            r.targets|=1u64<<t;
            if !slide{break;}
            r.dependencies|=1u64<<t;
            if board[t]!=0{break;}q=t;
        }
    }
    r
}
fn bits(mut mask:u64)->impl Iterator<Item=usize>{
    std::iter::from_fn(move||{if mask==0{return None;}
        let i=mask.trailing_zeros()as usize;mask&=mask-1;Some(i)})
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct AttackIndex{
    board:[u8;64],rays:[Ray;64],reverse:[u64;64],
    // Counts include occupied targets. Indices 0/1 are white/black.
    counts:[[u8;64];2],
}
#[derive(Debug,PartialEq,Eq)]
pub struct Receipt{pub dirty:u64,pub reopened:u64,pub targets_changed:u64}
impl AttackIndex{
    pub fn new(board:[u8;64])->Option<Self>{
        if board.iter().any(|p|*p>12){return None;}
        let mut a=Self{board,rays:[Ray::default();64],reverse:[0;64],counts:[[0;64];2]};
        for s in 0..64{a.install(s);}
        Some(a)
    }
    fn color(p:u8)->usize{usize::from(p>6)}
    fn install(&mut self,s:usize){
        let r=observe(&self.board,s);self.rays[s]=r;
        for d in bits(r.dependencies){self.reverse[d]|=1u64<<s;}
        for t in bits(r.targets){self.counts[Self::color(self.board[s])][t]+=1;}
    }
    pub fn update(&mut self,next:[u8;64])->Option<Receipt>{
        if next.iter().any(|p|*p>12){return None;}
        let dirty=changed_mask(&self.board,&next);
        let reopened=bits(dirty).fold(0,|a,d|a|self.reverse[d]);
        let old_counts=self.counts;
        for s in bits(reopened){
            let r=self.rays[s];
            for d in bits(r.dependencies){self.reverse[d]&=!(1u64<<s);}
            for t in bits(r.targets){self.counts[Self::color(self.board[s])][t]-=1;}
        }
        self.board=next;
        for s in bits(reopened){self.install(s);}
        let targets_changed=changed_mask(&old_counts[0],&self.counts[0]) |
            changed_mask(&old_counts[1],&self.counts[1]);
        Some(Receipt{dirty,reopened,targets_changed})
    }
    pub fn ray(&self,src:usize)->Option<Ray>{self.rays.get(src).copied()}
    pub fn counts(&self)->&[[u8;64];2]{&self.counts}
    pub fn dense_matches(&self)->bool{Self::new(self.board).as_ref()==Some(self)}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn beyond_blocker_stays_retained_and_removal_reopens(){
        let mut b=[0;64];b[0]=4;b[16]=1;b[32]=8;
        let mut a=AttackIndex::new(b).unwrap();
        assert_eq!(a.ray(0).unwrap().dependencies&(1<<32),0);
        b[32]=0;let r=a.update(b).unwrap();assert_eq!(r.reopened&1,0);
        b[16]=0;let r=a.update(b).unwrap();assert_eq!(r.reopened&1,1);
        assert_ne!(a.ray(0).unwrap().targets&(1<<56),0);assert!(a.dense_matches());
    }
    #[test]fn legal_special_moves_and_undo(){
        use crate::{history::{HistoryChess,Session},frame::Snapshot};
        for (fen,m) in [
            ("4k3/8/8/8/8/8/8/4K2R w K - 7 10","e1g1"),
            ("k7/8/8/3pP3/8/8/8/4K3 w - d6 0 1","e5d6"),
            ("4k3/P7/8/8/8/8/8/4K3 w - - 0 1","a7a8n")]{
            let mut s=Session::new(HistoryChess::from_fen(fen).unwrap());
            let b=Snapshot::chess(s.current()).squares;let mut a=AttackIndex::new(b).unwrap();
            let old=a.clone();s.uci(m).unwrap();
            a.update(Snapshot::chess(s.current()).squares).unwrap();assert!(a.dense_matches());
            assert!(s.undo());a.update(Snapshot::chess(s.current()).squares).unwrap();assert_eq!(a,old);
        }
    }
    #[test]fn deterministic_arbitrary_board_updates(){
        let mut seed=17u64;let mut next=||{seed=seed.wrapping_mul(6364136223846793005).wrapping_add(1);(seed>>32)as usize};
        let mut b=[0;64];let mut a=AttackIndex::new(b).unwrap();
        for _ in 0..1024{
            for _ in 0..(next()%5){let i=next()%64;b[i]=(next()%13)as u8;}
            a.update(b).unwrap();assert!(a.dense_matches());
        }
    }
}
