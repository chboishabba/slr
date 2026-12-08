//! Bounded serialized tactical proof. The receiver reconstructs the
//! complete initial history from a selected-rules move log, then audits
//! the full or quotient strategy against native game semantics.
use crate::{dag::{BinaryProof,Dag,Limits,ResourceConfig},go::{Go,Move,CaptureQuery,CaptureQuotient}};
use std::io::{self,Read,Write};
const MAX_LOG:usize=16384;
const MAX_NODES:usize=100000;
const MAX_DEPTH:u16=12;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum ProofMode{Full,Quotient,LifeQuotient}
#[derive(Clone,Debug)]
pub struct GoProof{
    pub mode:ProofMode,pub size:usize,pub komi2:i32,pub target:usize,
    pub depth:u16,pub value:i32,pub log:Vec<Move>,pub tree:BinaryProof<Move>,
}
fn invalid(s:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidData,s)}
fn bytes<const N:usize,R:Read>(r:&mut R)->io::Result<[u8;N]>{
    let mut a=[0;N];r.read_exact(&mut a)?;Ok(a)
}
fn encode_move(m:Move,n:usize)->io::Result<u16>{match m{
    Move::Pass=>Ok(65535),Move::Place(p) if p<n*n=>Ok(p as u16),_=>Err(invalid("proof move point"))
}}
fn decode_move(m:u16,n:usize)->io::Result<Move>{
    if m==65535{Ok(Move::Pass)}else if (m as usize)<n*n{Ok(Move::Place(m as usize))}else{Err(invalid("proof move point"))}
}
fn write_tree<W:Write>(w:&mut W,p:&BinaryProof<Move>,n:usize,h:u16,left:&mut usize)->io::Result<()>{
    *left=left.checked_sub(1).ok_or_else(||invalid("proof node cap"))?;
    match p{
        BinaryProof::Leaf=>w.write_all(&[0]),
        BinaryProof::Exists(m,q) if h>0=>{
            w.write_all(&[1])?;w.write_all(&encode_move(*m,n)?.to_le_bytes())?;write_tree(w,q,n,h-1,left)
        }
        BinaryProof::All(es) if h>0&&!es.is_empty()&&es.len()<=n*n+1&&es.len()<=*left=>{
            w.write_all(&[2])?;w.write_all(&(es.len()as u16).to_le_bytes())?;
            for (m,q) in es{w.write_all(&encode_move(*m,n)?.to_le_bytes())?;write_tree(w,q,n,h-1,left)?;}Ok(())
        }
        _=>Err(invalid("proof depth or branch cap"))
    }
}
fn read_tree<R:Read>(r:&mut R,n:usize,h:u16,left:&mut usize)->io::Result<BinaryProof<Move>>{
    *left=left.checked_sub(1).ok_or_else(||invalid("proof node cap"))?;
    match bytes::<1,_>(r)?[0]{
        0=>Ok(BinaryProof::Leaf),
        1 if h>0=>{
            let m=decode_move(u16::from_le_bytes(bytes(r)?),n)?;
            Ok(BinaryProof::Exists(m,Box::new(read_tree(r,n,h-1,left)?)))
        }
        2 if h>0=>{
            let count=u16::from_le_bytes(bytes(r)?)as usize;
            if count==0||count>n*n+1||count>*left{return Err(invalid("proof branch cap"));}
            let mut out=Vec::with_capacity(count);
            for _ in 0..count{let m=decode_move(u16::from_le_bytes(bytes(r)?),n)?;out.push((m,read_tree(r,n,h-1,left)?));}
            Ok(BinaryProof::All(out))
        }
        _=>Err(invalid("proof tag or depth"))
    }
}
impl GoProof{
    fn valid_header(&self)->bool{
        (2..=19).contains(&self.size)&&(-100..=100).contains(&self.komi2)&&
            self.target<self.size*self.size&&self.depth<=MAX_DEPTH&&
            (0..=1).contains(&self.value)&&self.log.len()<=MAX_LOG
    }
    fn query(&self)->Option<CaptureQuery>{
        if !self.valid_header(){return None;}
        let mut s=Go::new(self.size,self.komi2).ok()?;
        for &m in &self.log{s.play(m).ok()?;}CaptureQuery::new(s,self.target)
    }
    pub fn verify(&self)->bool{
        let Some(q)=self.query()else{return false;};
        match self.mode{
            ProofMode::Full=>q.verify(self.depth,self.value,&self.tree,MAX_NODES),
            ProofMode::Quotient=>CaptureQuotient::legacy(q,self.depth).verify(self.value,&self.tree,MAX_NODES),
            ProofMode::LifeQuotient=>CaptureQuotient::new(q,self.depth).verify(self.value,&self.tree,MAX_NODES)
        }
    }
    pub fn verify_independent(&self,work_limit:usize)->crate::go_oracle::Audit{
        if !self.valid_header(){return crate::go_oracle::Audit::Rejected;}
        crate::go_oracle::verify(self.size,self.komi2,&self.log,self.target,self.depth,self.value,
            &self.tree,self.mode!=ProofMode::Full,self.mode==ProofMode::LifeQuotient,work_limit)
    }
    pub fn write<W:Write>(&self,w:&mut W)->io::Result<()>{
        if !self.valid_header(){return Err(invalid("proof header"));}
        w.write_all(b"DGP1")?;w.write_all(&[match self.mode{ProofMode::Full=>0,ProofMode::Quotient=>1,ProofMode::LifeQuotient=>2},self.size as u8])?;
        w.write_all(&self.komi2.to_le_bytes())?;w.write_all(&(self.target as u16).to_le_bytes())?;
        w.write_all(&self.depth.to_le_bytes())?;w.write_all(&[self.value as u8])?;
        w.write_all(&(self.log.len()as u32).to_le_bytes())?;
        for &m in &self.log{w.write_all(&encode_move(m,self.size)?.to_le_bytes())?;}
        let mut left=MAX_NODES;write_tree(w,&self.tree,self.size,self.depth,&mut left)
    }
    pub fn read<R:Read>(r:&mut R)->io::Result<Self>{
        if bytes::<4,_>(r)?!=*b"DGP1"{return Err(invalid("proof version"));}
        let flags=bytes::<2,_>(r)?;let mode=match flags[0]{0=>ProofMode::Full,1=>ProofMode::Quotient,2=>ProofMode::LifeQuotient,_=>return Err(invalid("proof mode"))};
        let size=flags[1]as usize;let komi2=i32::from_le_bytes(bytes(r)?);let target=u16::from_le_bytes(bytes(r)?)as usize;
        let depth=u16::from_le_bytes(bytes(r)?);let value=bytes::<1,_>(r)?[0]as i32;
        let count=u32::from_le_bytes(bytes(r)?)as usize;
        if !(2..=19).contains(&size)||!(-100..=100).contains(&komi2)||target>=size*size||
            depth>MAX_DEPTH||value>1||count>MAX_LOG{return Err(invalid("proof header"));}
        let mut log=Vec::with_capacity(count);
        for _ in 0..count{log.push(decode_move(u16::from_le_bytes(bytes(r)?),size)?);}
        let mut left=MAX_NODES;let tree=read_tree(r,size,depth,&mut left)?;
        Ok(Self{mode,size,komi2,target,depth,value,log,tree})
    }
    pub fn acquire(mode:ProofMode,size:usize,komi2:i32,target:usize,depth:u16,log:Vec<Move>,steps:u64,
        limits:Limits,resources:ResourceConfig,scratch:usize)->Result<Self,String>{
        let mut p=Self{mode,size,komi2,target,depth,value:0,log,tree:BinaryProof::Leaf};
        let q=p.query().ok_or("invalid proof query or replay")?;
        let result=match mode{
            ProofMode::Full=>{
                let mut d=Dag::with_resources(q,depth,limits,resources)?;
                d.configure_scratch(scratch);d.enable_geometry_order();d.refine(steps);d.binary_proof(MAX_NODES)
            }
            ProofMode::Quotient|ProofMode::LifeQuotient=>{
                let state=if mode==ProofMode::LifeQuotient{CaptureQuotient::new(q,depth)}else{CaptureQuotient::legacy(q,depth)};
                let mut d=Dag::with_resources(state,depth,limits,resources)?;
                d.configure_scratch(scratch);d.enable_geometry_order();d.refine(steps);d.binary_proof(MAX_NODES)
            }
        };
        let (value,tree)=result.ok_or("concrete capture proof not acquired")?;p.value=value;p.tree=tree;
        if !p.verify(){return Err("proof replay failed".into());}Ok(p)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn independent_receiver_rejects_omitted_universal_action(){
        let mut p=GoProof::acquire(ProofMode::Full,3,0,0,1,vec![Move::Place(0)],1000,
            Limits::default(),ResourceConfig::default(),0).unwrap();
        assert_eq!(p.value,0);assert_eq!(p.verify_independent(100000),crate::go_oracle::Audit::Accepted);
        let BinaryProof::All(es)=&mut p.tree else{panic!("universal capture proof");};
        es.pop();assert_eq!(p.verify_independent(100000),crate::go_oracle::Audit::Rejected);
    }
    #[test]fn independent_quotient_and_native_proofs_agree_on_reachable_queries(){
        fn walk(log:&mut Vec<Move>,s:&Go,depth:u8,controls:&mut usize){
            for t in 0..4{if s.at(t).is_some(){
                for h in 1..=4{
                    let p=GoProof::acquire(ProofMode::Quotient,2,0,t,h,log.clone(),10000,
                        Limits::default(),ResourceConfig::default(),0).unwrap();
                    assert_eq!(p.verify_independent(1_000_000),crate::go_oracle::Audit::Accepted);
                    *controls+=1;
                }
            }}
            if depth==0{return;}
            use crate::Game;
            for m in s.moves(){log.push(m);walk(log,&s.successor(&m),depth-1,controls);log.pop();}
        }
        let mut controls=0;walk(&mut vec![],&Go::new(2,0).unwrap(),3,&mut controls);assert!(controls>100);
    }
    #[test]fn multi_point_life_has_distinct_wire_mode_and_independent_replay(){
        use crate::{Game,go::Color};
        let mut log=Vec::new();let mut state=Go::new(7,0).unwrap();
        for p in 0..49{
            if [8,9,11,12].contains(&p){continue;}
            if state.turn()==Color::White{state.play(Move::Pass).unwrap();log.push(Move::Pass);}
            state.play(Move::Place(p)).unwrap();log.push(Move::Place(p));
        }
        let cert=state.pass_alive(Color::Black);assert!(cert.contains(0)&&cert.recheck(&state));
        assert_eq!(cert.regions().iter().map(Vec::len).collect::<Vec<_>>(),vec![2,2]);
        assert!(state.two_eye_certificate(0).is_none());
        let q=CaptureQuery::new(state.clone(),0).unwrap();
        assert_eq!(CaptureQuotient::legacy(q.clone(),12).terminal(),None);
        assert_eq!(CaptureQuotient::new(q,12).terminal(),Some(0));
        fn defense(s:&Go,c:&crate::go::PassAlive,h:u8){
            assert!(c.residual(s));
            if h==0||s.terminal().is_some(){return;}
            let moves=if s.turn()==Color::Black{vec![Move::Pass]}else{s.moves()};
            for m in moves{defense(&c.defend_step(s,m).unwrap(),c,h-1);}
        }
        defense(&state,&cert,5);
        let p=GoProof::acquire(ProofMode::LifeQuotient,7,0,0,12,log,1,
            Limits::default(),ResourceConfig::default(),0).unwrap();
        assert_eq!(p.value,0);assert!(matches!(&p.tree,BinaryProof::Leaf));
        assert_eq!(p.verify_independent(10_000_000),crate::go_oracle::Audit::Accepted);
        let mut bytes=Vec::new();p.write(&mut bytes).unwrap();assert_eq!(bytes[4],2);
        let x=GoProof::read(&mut bytes.as_slice()).unwrap();assert!(x.verify());
        bytes[4]=1;let legacy=GoProof::read(&mut bytes.as_slice()).unwrap();
        assert!(!legacy.verify());assert_eq!(legacy.verify_independent(10_000_000),crate::go_oracle::Audit::Rejected);
    }
    #[test]fn codec_replay_and_mutation(){
        let p=GoProof::acquire(ProofMode::Quotient,3,0,0,1,vec![Move::Place(0)],1000,
            Limits::default(),ResourceConfig::default(),0).unwrap();
        assert_eq!(p.value,0);let mut bytes=vec![];p.write(&mut bytes).unwrap();
        let mut r=bytes.as_slice();let mut x=GoProof::read(&mut r).unwrap();assert!(r.is_empty());assert!(x.verify());
        assert_eq!(x.verify_independent(100000),crate::go_oracle::Audit::Accepted);
        assert_eq!(x.verify_independent(0),crate::go_oracle::Audit::WorkLimit);
        x.value=1;assert!(!x.verify());assert_eq!(x.verify_independent(100000),crate::go_oracle::Audit::Rejected);
        assert!(GoProof::read(&mut &bytes[..bytes.len()-1]).is_err());
        bytes[4]=5;assert!(GoProof::read(&mut bytes.as_slice()).is_err());
    }
}
