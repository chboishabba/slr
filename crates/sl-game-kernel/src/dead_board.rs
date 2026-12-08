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
/// DCD1 board-only certificate. A negative proof carries sorted structural
/// keys, never untrusted Board objects. Replay constructs legal boards
/// from the admitted start, and checks every outgoing edge is present.
pub const MAX_CERT_STATES:usize=100_000;
pub enum Verified{Dead(DeadReceipt),MatePossible}
fn invalid(s:&str)->std::io::Error{std::io::Error::new(std::io::ErrorKind::InvalidData,s)}
fn bytes<const N:usize,R:std::io::Read>(r:&mut R)->std::io::Result<[u8;N]>{let mut b=[0;N];r.read_exact(&mut b)?;Ok(b)}
pub fn write_certificate<W:std::io::Write>(w:&mut W,start:&Board,outcome:&Outcome)->std::io::Result<()>{
    match outcome{
        Outcome::Dead(c) if c.len()<=MAX_CERT_STATES&&verify_dead(start,c)=>{
            let mut keys:Vec<_>=c.boards.iter().map(position_key).collect();keys.sort_unstable();
            w.write_all(b"DCD1")?;w.write_all(&position_key(start).0)?;w.write_all(&[0])?;
            w.write_all(&(keys.len()as u32).to_le_bytes())?;
            for k in keys{w.write_all(&k.0)?;}Ok(())
        }
        Outcome::MatePossible(line) if line.len()<=MAX_CERT_STATES&&verify_mate(start,line)=>{
            w.write_all(b"DCD1")?;w.write_all(&position_key(start).0)?;w.write_all(&[1])?;
            w.write_all(&(line.len()as u32).to_le_bytes())?;
            for &m in line{w.write_all(&crate::chess_proof::encode_action(crate::history::Action::Move(m))?)?;}Ok(())
        }
        _=>Err(invalid("concrete board proof unavailable"))
    }
}
pub fn receive_certificate<R:std::io::Read>(r:&mut R,start:&Board,mut work:usize)->std::io::Result<Verified>{
    let root=position_key(start);
    if bytes::<4,_>(r)?!=*b"DCD1"||bytes::<68,_>(r)?!=root.0{return Err(invalid("board proof query mismatch"));}
    let tag=bytes::<1,_>(r)?[0];let n=u32::from_le_bytes(bytes(r)?)as usize;
    if n>MAX_CERT_STATES||n>work{return Err(invalid("board proof cap"));}
    work-=n;
    let charge=|w:&mut usize|->std::io::Result<()>{*w=w.checked_sub(1).ok_or_else(||invalid("board proof work exhausted"))?;Ok(())};
    let result=match tag{
        0=>{
            if n==0{return Err(invalid("empty closure"));}
            let mut keys=Vec::new();keys.try_reserve_exact(n).map_err(|_|invalid("closure allocation refusal"))?;
            for _ in 0..n{
                let k=PositionKey(bytes(r)?);
                if keys.last().is_some_and(|p|p>=&k){return Err(invalid("closure order or duplicate"));}
                keys.push(k);
            }
            let root_id=keys.binary_search(&root).map_err(|_|invalid("closure missing root"))?;
            let mut visited=vec![false;n];visited[root_id]=true;
            let mut pending=vec![*start];let mut count=1;
            while let Some(b)=pending.pop(){
                charge(&mut work)?;
                if b.status()==BoardStatus::Checkmate{return Err(invalid("closure contains mate"));}
                for m in MoveGen::new_legal(&b){
                    charge(&mut work)?;let next=b.make_move_new(m);let k=position_key(&next);
                    let id=keys.binary_search(&k).map_err(|_|invalid("closure omitted legal successor"))?;
                    if !visited[id]{visited[id]=true;count+=1;pending.push(next);}
                }
            }
            if count!=n{return Err(invalid("unreachable closure member"));}
            Verified::Dead(DeadReceipt{key:root})
        }
        1=>{
            let mut b=*start;
            for _ in 0..n{
                let crate::history::Action::Move(m)=crate::chess_proof::decode_action(bytes(r)?)? else{return Err(invalid("claim in board proof"));};
                let mut found=false;
                for legal in MoveGen::new_legal(&b){charge(&mut work)?;if legal==m{found=true;break;}}
                if !found{return Err(invalid("illegal mating line"));}
                b=b.make_move_new(m);
            }
            if b.status()!=BoardStatus::Checkmate{return Err(invalid("mating line has no mate"));}
            Verified::MatePossible
        }
        _=>return Err(invalid("board proof tag"))
    };
    let mut extra=[0];if r.read(&mut extra)?!=0{return Err(invalid("trailing board proof bytes"));}Ok(result)
}
#[cfg(test)]
mod tests{
    use super::*;
    use std::str::FromStr;
    #[test]fn portable_closed_component_and_mate_line(){
        let s=Board::from_str("4k3/8/8/p1p1p1p1/PpPpPpPp/1P1P1P1P/8/4K3 w - - 0 1").unwrap();
        let o=decide(s,2000,2000).0;let mut w=vec![];write_certificate(&mut w,&s,&o).unwrap();
        let Verified::Dead(r)=receive_certificate(&mut w.as_slice(),&s,10000).unwrap()else{panic!("not dead");};
        assert!(r.admits(&s));assert!(receive_certificate(&mut w.as_slice(),&Board::default(),10000).is_err());
        assert!(receive_certificate(&mut w.as_slice(),&s,1).is_err());
        assert!(receive_certificate(&mut &w[..w.len()-1],&s,10000).is_err());
        // Remove a sorted member without leaving a malformed length.
        let mut bad=w.clone();bad[73..77].copy_from_slice(&767u32.to_le_bytes());bad.drain(77..145);
        assert!(receive_certificate(&mut bad.as_slice(),&s,10000).is_err());
        let s=Board::from_str("7k/5Q2/6K1/8/8/8/8/8 w - - 0 1").unwrap();
        let o=decide(s,1000,10000).0;let mut w=vec![];write_certificate(&mut w,&s,&o).unwrap();
        assert!(matches!(receive_certificate(&mut w.as_slice(),&s,10000).unwrap(),Verified::MatePossible));
    }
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
