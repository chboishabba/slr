//! DCP1: portable signed chess proof, bound to the externally reconstructed
//! exact query. Fixed geometry evaluator/rules version; no trusted values
//! or raw arena indices. A FEN-only query is not a complete game history.
use crate::{dag::{BinaryProof,ValueProof,verify_value},history::{Action,HistoryChess},
    chess_geometry::GeometryChess};
use chess::{ChessMove,Piece,ALL_SQUARES};
use std::io::{self,Read,Write};
pub const MAX_NODES:usize=100_000;
pub const MAX_DEPTH:u16=12;
const MAX_HISTORY:usize=16_384;
const MAX_ACTIONS:usize=512;
fn invalid(s:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidData,s)}
fn bytes<const N:usize,R:Read>(r:&mut R)->io::Result<[u8;N]>{let mut a=[0;N];r.read_exact(&mut a)?;Ok(a)}
pub(crate) fn encode_action(a:Action)->io::Result<[u8;4]>{
    let (kind,m)=match a{Action::Move(m)=>(0,m),Action::ClaimByMove(m)=>(2,m),Action::ClaimNow=>return Ok([1,0,0,0])};
    let promotion=match m.get_promotion(){
        None=>0,Some(Piece::Knight)=>1,Some(Piece::Bishop)=>2,Some(Piece::Rook)=>3,Some(Piece::Queen)=>4,
        _=>return Err(invalid("invalid promotion"))
    };
    Ok([kind,m.get_source().to_index() as u8,m.get_dest().to_index() as u8,promotion])
}
pub(crate) fn decode_action(a:[u8;4])->io::Result<Action>{
    if a==[1,0,0,0]{return Ok(Action::ClaimNow);}
    if !matches!(a[0],0|2)||a[1]>=64||a[2]>=64||a[1]==a[2]{return Err(invalid("action coordinate"));}
    let p=match a[3]{0=>None,1=>Some(Piece::Knight),2=>Some(Piece::Bishop),3=>Some(Piece::Rook),4=>Some(Piece::Queen),_=>return Err(invalid("promotion"))};
    let m=ChessMove::new(ALL_SQUARES[a[1] as usize],ALL_SQUARES[a[2] as usize],p);
    Ok(if a[0]==0{Action::Move(m)}else{Action::ClaimByMove(m)})
}
fn write_tree<W:Write>(w:&mut W,p:&BinaryProof<Action>,h:u16,left:&mut usize)->io::Result<()>{
    *left=left.checked_sub(1).ok_or_else(||invalid("proof node cap"))?;
    match p{
        BinaryProof::Leaf=>w.write_all(&[0]),
        BinaryProof::Exists(m,q) if h>0=>{w.write_all(&[1])?;w.write_all(&encode_action(*m)?)?;write_tree(w,q,h-1,left)}
        BinaryProof::All(es) if h>0&&!es.is_empty()&&es.len()<=MAX_ACTIONS&&es.len()<=*left=>{
            w.write_all(&[2])?;w.write_all(&(es.len()as u16).to_le_bytes())?;
            for (m,q) in es{w.write_all(&encode_action(*m)?)?;write_tree(w,q,h-1,left)?;}Ok(())
        }
        _=>Err(invalid("proof depth or branch cap"))
    }
}
fn read_tree<R:Read>(r:&mut R,h:u16,left:&mut usize)->io::Result<BinaryProof<Action>>{
    *left=left.checked_sub(1).ok_or_else(||invalid("proof node cap"))?;
    match bytes::<1,_>(r)?[0]{
        0=>Ok(BinaryProof::Leaf),
        1 if h>0=>{let m=decode_action(bytes(r)?)?;Ok(BinaryProof::Exists(m,Box::new(read_tree(r,h-1,left)?)))}
        2 if h>0=>{
            let n=u16::from_le_bytes(bytes(r)?)as usize;
            if n==0||n>MAX_ACTIONS||n>*left{return Err(invalid("proof branch cap"));}
            let mut es=Vec::new();es.try_reserve_exact(n).map_err(|_|invalid("proof allocation refusal"))?;
            for _ in 0..n{let m=decode_action(bytes(r)?)?;es.push((m,read_tree(r,h-1,left)?));}Ok(BinaryProof::All(es))
        }
        _=>Err(invalid("proof tag or depth"))
    }
}
fn write_query<W:Write>(w:&mut W,s:&HistoryChess,depth:u16)->io::Result<()>{
    let k=s.state_key();
    if depth>MAX_DEPTH||k.history.len()>MAX_HISTORY||k.dead_certified{return Err(invalid("query not supported by DCP1"));}
    w.write_all(b"DCP1")?;w.write_all(&depth.to_le_bytes())?;
    w.write_all(&k.halfmove.to_le_bytes())?;w.write_all(&k.fullmove.to_le_bytes())?;
    w.write_all(&[u8::from(k.complete_history),u8::from(k.claimed)])?;
    w.write_all(&(k.history.len()as u32).to_le_bytes())?;
    for p in &k.history{w.write_all(&p.0)?;}Ok(())
}
fn check_query<R:Read>(r:&mut R,s:&HistoryChess,depth:u16)->io::Result<()>{
    let k=s.state_key();
    if depth>MAX_DEPTH||k.dead_certified||bytes::<4,_>(r)?!=*b"DCP1"||
        u16::from_le_bytes(bytes(r)?)!=depth||u32::from_le_bytes(bytes(r)?)!=k.halfmove||
        u32::from_le_bytes(bytes(r)?)!=k.fullmove||bytes::<2,_>(r)?!=[u8::from(k.complete_history),u8::from(k.claimed)]{
        return Err(invalid("query identity mismatch"));
    }
    let n=u32::from_le_bytes(bytes(r)?)as usize;
    if n>MAX_HISTORY||n!=k.history.len(){return Err(invalid("query chronology length"));}
    for p in &k.history{if bytes::<68,_>(r)?!=p.0{return Err(invalid("query chronology mismatch"));}}
    Ok(())
}
pub fn write<W:Write>(w:&mut W,s:&HistoryChess,depth:u16,p:&ValueProof<Action>)->io::Result<()>{
    if !verify_value(&GeometryChess::new(s.clone()),depth,p,MAX_NODES){return Err(invalid("proof replay refused"));}
    write_query(w,s,depth)?;w.write_all(&p.value.to_le_bytes())?;
    let mut left=MAX_NODES;write_tree(w,&p.lower,depth,&mut left)?;write_tree(w,&p.upper,depth,&mut left)
}
pub fn receive<R:Read>(r:&mut R,s:&HistoryChess,depth:u16,budget:usize)->io::Result<i32>{
    check_query(r,s,depth)?;
    let value=i32::from_le_bytes(bytes(r)?);let mut left=budget.min(MAX_NODES);
    let lower=read_tree(r,depth,&mut left)?;let upper=read_tree(r,depth,&mut left)?;
    let mut extra=[0];if r.read(&mut extra)?!=0{return Err(invalid("trailing proof bytes"));}
    if !verify_value(&GeometryChess::new(s.clone()),depth,&ValueProof{value,lower,upper},budget.min(MAX_NODES)){
        return Err(invalid("proof replay refused or exhausted"));
    }Ok(value)
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::dag::Dag;
    #[test]fn wire_replay_query_and_mutation(){
        let s=HistoryChess::start();let mut d=Dag::new(GeometryChess::new(s.clone()),1);
        d.refine(10000);let p=d.value_proof(MAX_NODES).unwrap();let mut wire=vec![];
        write(&mut wire,&s,1,&p).unwrap();
        assert_eq!(receive(&mut wire.as_slice(),&s,1,MAX_NODES).unwrap(),p.value);
        assert!(receive(&mut wire.as_slice(),&HistoryChess::from_fen(crate::history::START_FEN).unwrap(),1,MAX_NODES).is_err());
        assert!(receive(&mut wire.as_slice(),&s,2,MAX_NODES).is_err());
        assert!(receive(&mut wire.as_slice(),&s,1,0).is_err());
        assert!(receive(&mut &wire[..wire.len()-1],&s,1,MAX_NODES).is_err());
        let value_offset=20+68;
        let mut bad=wire.clone();bad[value_offset..value_offset+4].copy_from_slice(&(p.value+1).to_le_bytes());
        assert!(receive(&mut bad.as_slice(),&s,1,MAX_NODES).is_err());
        wire.push(0);assert!(receive(&mut wire.as_slice(),&s,1,MAX_NODES).is_err());
    }
    #[test]fn action_codec_all_coordinates(){
        for &a in &ALL_SQUARES{for &b in &ALL_SQUARES{if a==b{continue;}
            for p in [None,Some(Piece::Knight),Some(Piece::Bishop),Some(Piece::Rook),Some(Piece::Queen)]{
                let m=ChessMove::new(a,b,p);
                for x in [Action::Move(m),Action::ClaimByMove(m)]{assert_eq!(decode_action(encode_action(x).unwrap()).unwrap(),x);}
            }
        }}
        assert_eq!(decode_action([1,0,0,0]).unwrap(),Action::ClaimNow);
        assert!(decode_action([1,1,0,0]).is_err());
    }
}
