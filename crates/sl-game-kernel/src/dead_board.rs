//! Cooperative geometric mate reachability. Unlike minimax or the
//! automatic-draw model, this query uses the board-only legal-move graph.
//! A closed superset of the start with no checkmate is a negative
//! certificate; an actual legal line to mate is a positive certificate.
use chess::{Board,BoardStatus,ChessMove,MoveGen};
use crate::history::{PositionKey,position_key};
use std::collections::{HashMap,HashSet};
pub struct Closure{boards:Vec<Board>}
impl Closure{pub fn len(&self)->usize{self.boards.len()} pub fn is_empty(&self)->bool{self.boards.is_empty()}}
/// Unforgeable in safe external Rust: constructor checks actual closure.
#[derive(Clone,Debug)]
pub struct DeadReceipt{key:PositionKey}
impl DeadReceipt{pub(crate) fn admits(&self,b:&Board)->bool{self.key==position_key(b)}}
pub fn receive_dead(start:&Board,c:&Closure)->Option<DeadReceipt>{
    verify_dead(start,c).then(||DeadReceipt{key:position_key(start)})
}
pub enum Outcome{MatePossible(Vec<ChessMove>),Dead(Closure),Budget,Residency}
#[derive(Debug,Default)]
pub struct Work{pub expanded:u64,pub generated:u64,pub resident:usize}
struct Entry{board:Board,parent:Option<(usize,ChessMove)>}
/// Independently checks every legal outgoing edge, not search history.
pub fn verify_dead(start:&Board,c:&Closure)->bool{
    let keys:HashSet<PositionKey>=c.boards.iter().map(position_key).collect();
    keys.len()==c.boards.len()&&keys.contains(&position_key(start))&&c.boards.iter().all(|b|{
        b.status()!=BoardStatus::Checkmate&&MoveGen::new_legal(b)
            .all(|m|keys.contains(&position_key(&b.make_move_new(m))))
    })
}
pub fn verify_mate(start:&Board,line:&[ChessMove])->bool{
    let mut b=*start;
    for m in line{
        if !MoveGen::new_legal(&b).any(|a|a==*m){return false;}
        b=b.make_move_new(*m);
    }
    b.status()==BoardStatus::Checkmate
}
pub fn decide(start:Board,budget:u64,cap:usize)->(Outcome,Work){
    let mut work=Work::default();
    if cap==0{return (Outcome::Residency,work);}
    let mut nodes=vec![Entry{board:start,parent:None}];
    let mut seen=HashMap::from([(position_key(&start),0usize)]);
    work.resident=1;let mut next=0usize;
    while next<nodes.len(){
        if work.expanded>=budget{return (Outcome::Budget,work);}
        let board=nodes[next].board;work.expanded+=1;
        if board.status()==BoardStatus::Checkmate{
            let mut line=vec![];let mut id=next;
            while let Some((p,m))=nodes[id].parent{line.push(m);id=p;}
            line.reverse();assert!(verify_mate(&start,&line));
            return (Outcome::MatePossible(line),work);
        }
        for m in MoveGen::new_legal(&board){
            work.generated+=1;let b=board.make_move_new(m);let k=position_key(&b);
            if seen.contains_key(&k){continue;}
            if nodes.len()==cap{return (Outcome::Residency,work);}
            let id=nodes.len();nodes.push(Entry{board:b,parent:Some((next,m))});
            seen.insert(k,id);work.resident=nodes.len();
        }
        next+=1;
    }
    let closure=Closure{boards:nodes.into_iter().map(|n|n.board).collect()};
    // Receiver replay is separate work, explicitly invoked by the caller.
    (Outcome::Dead(closure),work)
}
#[cfg(test)]
mod tests{
    use super::*;
    use std::str::FromStr;
    #[test]fn locked_pawns_not_material_only(){
        let s=Board::from_str("4k3/8/8/p1p1p1p1/PpPpPpPp/1P1P1P1P/8/4K3 w - - 0 1").unwrap();
        let (result,w)=decide(s,2000,2000);
        match result{
            Outcome::Dead(c)=>{assert_eq!(c.len(),768);assert_eq!(w.generated,3808);
                let receipt=receive_dead(&s,&c).unwrap();assert!(receipt.admits(&s));
                assert!(!receipt.admits(&Board::default()));}
            _=>panic!("locked pawn closure unresolved")
        }
    }
    #[test]fn closure_mate_and_budget(){
        let s=Board::from_str("4k3/8/8/8/8/8/8/4K3 w - - 0 1").unwrap();
        assert!(matches!(decide(s,0,100).0,Outcome::Budget));
        assert!(matches!(decide(s,100,1).0,Outcome::Residency));
        match decide(s,20000,20000).0{
            Outcome::Dead(c)=>assert!(verify_dead(&s,&c)),_=>panic!("king closure unresolved")
        }
        assert!(!verify_dead(&s,&Closure{boards:vec![s]}));
        let b=Board::from_str("7k/5Q2/6K1/8/8/8/8/8 w - - 0 1").unwrap();
        match decide(b,1000,10000).0{
            Outcome::MatePossible(line)=>assert!(verify_mate(&b,&line)),_=>panic!("mate in one not found")
        }
    }
}
