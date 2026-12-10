//! Independent native replay of the original public arithmetic DPR1/DPJ1
//! format. Reuses the DASHI certificate semantics; no prime discovery,
//! probable-prime promotion, private-key generation or GRH premise.
//! Source: dashi_agda scripts/reference/grh_pocklington_{gmp,restart,journal}.c.
//! This module accepts immutable bytes, not a filesystem durability claim.
use super::{Int,MAX_BITS};
use num_integer::Integer;
use num_traits::{One,Zero};
use std::collections::{BTreeMap,BTreeSet};

pub const MAX_FRAME:usize=4*1024*1024;
pub const MAX_JOURNAL:usize=64*1024*1024;
pub const MAX_RECORDS:usize=8192;
const MAX_NODES:usize=512;
const MAX_FACTORS:usize=64;
const CACHE_NODES:usize=4096;
const CACHE_LABEL_BYTES:usize=8*1024*1024;

#[derive(Debug,Clone,PartialEq,Eq)]
pub enum ReplayError{
    Scope,Format,Budget,Graph,Witness,Decision,Sequence,Rollback,
    Exhausted,CompactionUnavailable,CompactionMismatch,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Scope{q:Int,a:Int,lo:Int,hi:Int}
impl Scope{
    pub fn new(q:Int,a:Int,lo:Int,hi:Int)->Result<Self,ReplayError>{
        if q<=Int::zero()||lo<Int::zero()||lo>hi||
            q.bits()>MAX_BITS||hi.bits()>MAX_BITS||a.bits()>MAX_BITS{
            return Err(ReplayError::Scope);
        }
        let a=a.mod_floor(&q);
        Ok(Self{q,a,lo,hi})
    }
    fn first(&self)->Int{
        let start=(&self.lo+Int::one()).max(Int::from(2));
        let offset=(&self.a-&start).mod_floor(&self.q);
        start+offset
    }
    pub fn modulus(&self)->&Int{&self.q}
    pub fn residue(&self)->&Int{&self.a}
    pub fn lo(&self)->&Int{&self.lo}
    pub fn hi(&self)->&Int{&self.hi}
}

struct Reader<'a>{data:&'a[u8],pos:usize}
impl<'a> Reader<'a>{
    fn new(data:&'a[u8])->Self{Self{data,pos:0}}
    fn take(&mut self,n:usize)->Result<&'a[u8],ReplayError>{
        let end=self.pos.checked_add(n).ok_or(ReplayError::Format)?;
        let s=self.data.get(self.pos..end).ok_or(ReplayError::Format)?;
        self.pos=end;Ok(s)
    }
    fn u32(&mut self)->Result<u32,ReplayError>{
        let b=self.take(4)?;
        Ok(u32::from_be_bytes([b[0],b[1],b[2],b[3]]))
    }
    fn nat(&mut self)->Result<Int,ReplayError>{
        let n=self.u32()? as usize;
        if n>MAX_BITS as usize/8{return Err(ReplayError::Budget);}
        let b=self.take(n)?;
        if b.first()==Some(&0){return Err(ReplayError::Format);}
        Ok(Int::from_bytes_be(num_bigint::Sign::Plus,b))
    }
    fn scope(&mut self,expected:&Scope)->Result<(),ReplayError>{
        for x in [&expected.q,&expected.a,&expected.lo,&expected.hi]{
            if self.nat()?!=*x{return Err(ReplayError::Scope);}
        }
        Ok(())
    }
    fn frame(&mut self)->Result<&'a[u8],ReplayError>{
        let n=self.u32()? as usize;
        if n==0||n>MAX_FRAME{return Err(ReplayError::Budget);}
        self.take(n)
    }
    fn done(&self)->bool{self.pos==self.data.len()}
}

// Descriptor uses the exact mathematical child label, not the local graph
// index. Different witnesses are distinct descriptors, even for the same n.
#[derive(Debug,Clone,PartialEq,Eq,PartialOrd,Ord)]
struct Factor{child:Int,exponent:u32,witness:u32}
#[derive(Debug,Clone,PartialEq,Eq,PartialOrd,Ord)]
struct Node{n:Int,factors:Vec<Factor>}
impl Node{
    fn label_bytes(&self)->usize{
        (self.n.bits() as usize+7)/8+self.factors.iter()
            .map(|f|(f.child.bits() as usize+7)/8+8).sum::<usize>()
    }
}

#[derive(Default)]
struct Cache{nodes:BTreeSet<Node>,label_bytes:usize}
impl Cache{
    fn insert(&mut self,node:Node){
        if self.nodes.contains(&node){return;}
        let size=node.label_bytes();
        if size>CACHE_LABEL_BYTES{return;}
        if self.nodes.len()>=CACHE_NODES||self.label_bytes+size>CACHE_LABEL_BYTES{
            self.nodes.clear();self.label_bytes=0;
        }
        self.label_bytes+=size;self.nodes.insert(node);
    }
}
#[derive(Debug,Default,Clone,Copy,PartialEq,Eq)]
pub struct Work{
    pub verified_nodes:u64,
    pub reused_nodes:u64,
    pub witness_checks:u64,
    pub frames:u64,
}
impl Work{
    fn add(&mut self,w:Work){
        self.verified_nodes+=w.verified_nodes;
        self.reused_nodes+=w.reused_nodes;
        self.witness_checks+=w.witness_checks;
        self.frames+=w.frames;
    }
}

fn verify_node(node:&Node,work:&mut Work)->Result<(),ReplayError>{
    if node.n==Int::from(2){return Ok(());}
    let m=&node.n-Int::one();
    let mut left=m.clone();
    let mut product=Int::one();
    for f in &node.factors{
        if f.exponent==0||u64::from(f.exponent)>node.n.bits(){
            return Err(ReplayError::Graph);
        }
        for _ in 0..f.exponent{
            if !left.is_multiple_of(&f.child){return Err(ReplayError::Graph);}
            left/=&f.child;product*=&f.child;
        }
        let a=Int::from(f.witness);
        if a<Int::from(2)||a>=node.n{return Err(ReplayError::Witness);}
        work.witness_checks+=1;
        if a.modpow(&m,&node.n)!=Int::one()||
            (a.modpow(&(&m/&f.child),&node.n)-Int::one()).gcd(&node.n)!=Int::one(){
            return Err(ReplayError::Witness);
        }
    }
    if &product*&product<=node.n{return Err(ReplayError::Graph);}
    Ok(())
}
fn graph(reader:&mut Reader<'_>,cache:&Cache,work:&mut Work)->Result<Vec<Node>,ReplayError>{
    let count=reader.u32()? as usize;
    if count>MAX_NODES{return Err(ReplayError::Budget);}
    let mut nodes:Vec<Node>=Vec::with_capacity(count);
    for i in 0..count{
        let n=reader.nat()?;
        let nf=reader.u32()? as usize;
        if nf>MAX_FACTORS{return Err(ReplayError::Budget);}
        if n<Int::from(2)||nodes.last().is_some_and(|v|v.n>=n){
            return Err(ReplayError::Graph);
        }
        if n==Int::from(2){
            if i!=0||nf!=0{return Err(ReplayError::Graph);}
        }else if n.is_even()||nf==0{return Err(ReplayError::Graph);}
        let mut factors=Vec::with_capacity(nf);
        let mut prev:Option<usize>=None;
        for _ in 0..nf{
            let j=reader.u32()? as usize;
            let e=reader.u32()?;
            let a=reader.u32()?;
            if j>=i||prev.is_some_and(|p|p>=j){return Err(ReplayError::Graph);}
            prev=Some(j);
            factors.push(Factor{child:nodes[j].n.clone(),exponent:e,witness:a});
        }
        let node=Node{n,factors};
        // Child proofs were checked in this local graph before a descriptor
        // may reuse the exact same previously verified expensive witness.
        if cache.nodes.contains(&node){work.reused_nodes+=1;}
        else{verify_node(&node,work)?;work.verified_nodes+=1;}
        nodes.push(node);
    }
    Ok(nodes)
}
fn strong_reject(n:&Int,a:&Int)->bool{
    if n<&Int::from(3)||n.is_even()||a<=&Int::one()||a>=n{return false;}
    let m=n-Int::one();
    let mut d=m.clone();let mut s=0u32;
    while d.is_even(){d>>=1usize;s+=1;}
    let mut x=a.modpow(&d,n);
    if x==Int::one()||x==m{return false;}
    for _ in 1..s{
        x=(&x*&x).mod_floor(n);
        if x==m{return false;}
        if x==Int::one(){break;}
    }
    true
}

#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Evidence{Prime,Divisor(Int),StrongReject(Int)}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Decision{n:Int,evidence:Evidence}
impl Decision{
    pub fn candidate(&self)->&Int{&self.n}
    pub fn evidence(&self)->&Evidence{&self.evidence}
    pub fn is_prime(&self)->bool{matches!(&self.evidence,Evidence::Prime)}
}
/// No public constructor; the prefix is backed by actual original proof
/// decisions. A live prefix is not complete interval coverage.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Prefix{
    scope:Scope,next:Int,decisions:Vec<Decision>,prime_count:usize,
}
impl Prefix{
    fn empty(scope:&Scope)->Self{
        Self{scope:scope.clone(),next:scope.first(),decisions:Vec::new(),prime_count:0}
    }
    fn step(&mut self,d:Decision){
        if d.is_prime(){self.prime_count+=1;}
        self.next+=&self.scope.q;self.decisions.push(d);
    }
    pub fn scope(&self)->&Scope{&self.scope}
    pub fn checked(&self)->usize{self.decisions.len()}
    pub fn count(&self)->usize{self.prime_count}
    pub fn complete(&self)->bool{self.next>self.scope.hi}
    pub fn exact_count(&self)->Option<usize>{self.complete().then_some(self.count())}
    pub fn next(&self)->Option<&Int>{(!self.complete()).then_some(&self.next)}
    pub fn decisions(&self)->&[Decision]{&self.decisions}
    pub fn primes(&self)->impl Iterator<Item=&Int>{self.decisions.iter().filter(|d|d.is_prime()).map(|d|&d.n)}
}

struct Decoded{prefix:Prefix,nodes:Vec<Node>,work:Work}
fn decode(bytes:&[u8],scope:&Scope,cache:&Cache)->Result<Decoded,ReplayError>{
    if bytes.len()>MAX_FRAME{return Err(ReplayError::Budget);}
    let mut r=Reader::new(bytes);
    if r.take(4)?!=b"DPR1"{return Err(ReplayError::Format);}
    r.scope(scope)?;
    let mut work=Work::default();
    let nodes=graph(&mut r,cache,&mut work)?;
    let count=r.u32()? as usize;
    if count>MAX_RECORDS{return Err(ReplayError::Budget);}
    let mut prefix=Prefix::empty(scope);
    for _ in 0..count{
        let k=r.u32()?;
        let n=r.nat()?;
        if prefix.next()!=Some(&n){return Err(ReplayError::Sequence);}
        let evidence=match k{
            1=>{
                let root=r.u32()? as usize;
                if nodes.get(root).map(|v|&v.n)!=Some(&n){return Err(ReplayError::Decision);}
                Evidence::Prime
            }
            2=>{
                let d=r.nat()?;
                if d<=Int::one()||d>=n||!n.is_multiple_of(&d){return Err(ReplayError::Decision);}
                Evidence::Divisor(d)
            }
            3=>{
                let a=r.nat()?;
                if !strong_reject(&n,&a){return Err(ReplayError::Decision);}
                Evidence::StrongReject(a)
            }
            _=>return Err(ReplayError::Format),
        };
        prefix.step(Decision{n,evidence});
    }
    if !r.done(){return Err(ReplayError::Format);}
    Ok(Decoded{prefix,nodes,work})
}

pub fn replay_snapshot(bytes:&[u8],expected:&Scope,min_checked:usize)->Result<(Prefix,Work),ReplayError>{
    if min_checked>MAX_RECORDS{return Err(ReplayError::Budget);}
    let d=decode(bytes,expected,&Cache::default())?;
    if d.prefix.checked()<min_checked{return Err(ReplayError::Rollback);}
    Ok((d.prefix,d.work))
}

/// In-memory verified journal and independent replay evidence. No stored
/// cursor, count, claimed root or fsync flag is trusted.
pub struct Journal{
    prefix:Prefix,cache:Cache,work:Work,used:usize,
    // First verified descriptor for each actual prime label. Compaction is
    // optional: a journal beyond the old snapshot node cap remains valid.
    union:Option<BTreeMap<Int,Node>>,
}
impl Journal{
    pub fn replay(bytes:&[u8],expected:&Scope,min_checked:usize)->Result<Self,ReplayError>{
        if bytes.len()>MAX_JOURNAL||min_checked>MAX_RECORDS{return Err(ReplayError::Budget);}
        let mut r=Reader::new(bytes);
        if r.take(4)?!=b"DPJ1"{return Err(ReplayError::Format);}
        let header=decode(r.frame()?,expected,&Cache::default())?;
        if !header.nodes.is_empty()||header.prefix.checked()!=0{return Err(ReplayError::Format);}
        let mut j=Self{prefix:header.prefix,cache:Cache::default(),work:Work::default(),
            used:r.pos,union:Some(BTreeMap::new())};
        while !r.done(){j.extend_verified_frame(r.frame()?)?;}
        if j.prefix.checked()<min_checked{return Err(ReplayError::Rollback);}
        Ok(j)
    }
    pub fn prefix(&self)->&Prefix{&self.prefix}
    pub fn work(&self)->Work{self.work}
    /// Validate only the next original frame, then update the in-memory
    /// prefix atomically. The caller owns persistence, locking and fsync.
    pub fn extend_verified_frame(&mut self,frame:&[u8])->Result<(),ReplayError>{
        let n=self.prefix.next().ok_or(ReplayError::Exhausted)?.clone();
        if self.prefix.checked()>=MAX_RECORDS||frame.is_empty()||frame.len()>MAX_FRAME||
            self.used+4+frame.len()>MAX_JOURNAL{return Err(ReplayError::Budget);}
        let cell=Scope::new(self.prefix.scope.q.clone(),self.prefix.scope.a.clone(),
            &n-Int::one(),n)?;
        let mut d=decode(frame,&cell,&self.cache)?;
        if d.prefix.checked()!=1||!d.prefix.complete(){return Err(ReplayError::Sequence);}
        let decision=d.prefix.decisions.pop().ok_or(ReplayError::Sequence)?;
        // All fallible byte/certificate checks above; no cache or prefix
        // mutation from an invalid frame. The cache holds exact descriptors.
        for node in d.nodes{
            let mut overflow=false;
            if let Some(union)=self.union.as_mut(){
                if !union.contains_key(&node.n){
                    if union.len()==MAX_NODES{overflow=true;}
                    else{union.insert(node.n.clone(),node.clone());}
                }
            }
            if overflow{self.union=None;}
            self.cache.insert(node);
        }
        d.work.frames=1;self.work.add(d.work);
        self.prefix.step(decision);self.used+=4+frame.len();
        Ok(())
    }
    /// Re-encode into the ORIGINAL DPR1 format using stable actual prime
    /// labels, not local child indices. Verify the entire compacted byte
    /// image independently before returning it. No durable publication.
    pub fn compact_snapshot(&self)->Result<Vec<u8>,ReplayError>{
        let union=self.union.as_ref().ok_or(ReplayError::CompactionUnavailable)?;
        let nodes=union.values().cloned().collect::<Vec<_>>();
        let bytes=encode_snapshot(&self.prefix.scope,&nodes,&self.prefix.decisions)?;
        let (replayed,_)=replay_snapshot(&bytes,&self.prefix.scope,self.prefix.checked())?;
        if replayed!=self.prefix{return Err(ReplayError::CompactionMismatch);}
        Ok(bytes)
    }
}

fn put32(out:&mut Vec<u8>,n:u32){out.extend(n.to_be_bytes());}
fn put_nat(out:&mut Vec<u8>,n:&Int)->Result<(),ReplayError>{
    if n<&Int::zero()||n.bits()>MAX_BITS{return Err(ReplayError::Budget);}
    let b=if n.is_zero(){Vec::new()}else{n.to_bytes_be().1};
    put32(out,b.len() as u32);out.extend(b);
    if out.len()>MAX_FRAME{return Err(ReplayError::CompactionUnavailable);}
    Ok(())
}
fn encode_snapshot(scope:&Scope,nodes:&[Node],decisions:&[Decision])->Result<Vec<u8>,ReplayError>{
    if nodes.len()>MAX_NODES||decisions.len()>MAX_RECORDS{return Err(ReplayError::Budget);}
    let mut out=b"DPR1".to_vec();
    for x in [&scope.q,&scope.a,&scope.lo,&scope.hi]{put_nat(&mut out,x)?;}
    put32(&mut out,nodes.len() as u32);
    let mut indices:BTreeMap<Int,u32>=BTreeMap::new();
    for (i,node) in nodes.iter().enumerate(){
        put_nat(&mut out,&node.n)?;put32(&mut out,node.factors.len() as u32);
        for f in &node.factors{
            put32(&mut out,*indices.get(&f.child).ok_or(ReplayError::Graph)?);
            put32(&mut out,f.exponent);put32(&mut out,f.witness);
        }
        if out.len()>MAX_FRAME{return Err(ReplayError::CompactionUnavailable);}
        indices.insert(node.n.clone(),i as u32);
    }
    put32(&mut out,decisions.len() as u32);
    for d in decisions{
        let kind=match &d.evidence{Evidence::Prime=>1,Evidence::Divisor(_)=>2,Evidence::StrongReject(_)=>3};
        put32(&mut out,kind);put_nat(&mut out,&d.n)?;
        match &d.evidence{
            Evidence::Prime=>put32(&mut out,*indices.get(&d.n).ok_or(ReplayError::Graph)?),
            Evidence::Divisor(x)|Evidence::StrongReject(x)=>put_nat(&mut out,x)?,
        }
        if out.len()>MAX_FRAME{return Err(ReplayError::CompactionUnavailable);}
    }
    Ok(out)
}

#[cfg(test)]
mod tests{
    use super::*;
    fn scope(q:i64,a:i64,l:i64,h:i64)->Scope{Scope::new(q.into(),a.into(),l.into(),h.into()).unwrap()}
    fn node(n:i64,fs:&[(i64,u32,u32)])->Node{
        Node{n:n.into(),factors:fs.iter().map(|&(p,e,a)|Factor{child:p.into(),exponent:e,witness:a}).collect()}
    }
    fn decision(n:i64,evidence:Evidence)->Decision{Decision{n:n.into(),evidence}}
    fn append(bytes:&mut Vec<u8>,frame:&[u8]){put32(bytes,frame.len() as u32);bytes.extend_from_slice(frame);}
    #[test]
    fn original_three_frames_and_compaction(){
        let s=scope(2,1,6,11);
        let f7=encode_snapshot(&scope(2,1,6,7),&[node(2,&[]),node(3,&[(2,1,2)]),node(7,&[(3,1,2)])],&[decision(7,Evidence::Prime)]).unwrap();
        let f9=encode_snapshot(&scope(2,1,8,9),&[],&[decision(9,Evidence::StrongReject(2.into()))]).unwrap();
        let f11=encode_snapshot(&scope(2,1,10,11),&[node(2,&[]),node(5,&[(2,2,2)]),node(11,&[(5,1,2)])],&[decision(11,Evidence::Prime)]).unwrap();
        let mut bytes=b"DPJ1".to_vec();
        append(&mut bytes,&encode_snapshot(&s,&[],&[]).unwrap());
        let mut bounds=vec![bytes.len()];
        for frame in [&f7,&f9,&f11]{append(&mut bytes,frame);bounds.push(bytes.len());}
        for k in 0..=bytes.len(){
            let got=Journal::replay(&bytes[..k],&s,0);
            assert_eq!(got.is_ok(),bounds.contains(&k));
        }
        for (i,&b) in bounds.iter().enumerate(){
            let j=Journal::replay(&bytes[..b],&s,i).unwrap();
            assert_eq!(j.prefix().checked(),i);
            assert_eq!(j.prefix().exact_count(),if i==3{Some(2)}else{None});
            assert_eq!(replay_snapshot(&j.compact_snapshot().unwrap(),&s,i).unwrap().0,*j.prefix());
            if i<3{assert!(matches!(Journal::replay(&bytes[..b],&s,i+1),Err(ReplayError::Rollback)));}
        }
        let j=Journal::replay(&bytes,&s,3).unwrap();
        assert_eq!(j.prefix().primes().cloned().collect::<Vec<_>>(),vec![Int::from(7),Int::from(11)]);
        assert_eq!(j.work().reused_nodes,1);
        assert_eq!(j.work().verified_nodes,5);
        let mut j=Journal::replay(&bytes[..bounds[0]],&s,0).unwrap();
        let before=j.work();
        assert!(j.extend_verified_frame(&f11).is_err());
        assert_eq!(j.work(),before);assert_eq!(j.prefix().checked(),0);
        j.extend_verified_frame(&f7).unwrap();
        assert!(j.extend_verified_frame(&f7).is_err());
        j.extend_verified_frame(&f9).unwrap();
        j.extend_verified_frame(&f11).unwrap();
        assert_eq!(j.prefix().exact_count(),Some(2));
        assert!(j.extend_verified_frame(&f11).is_err());
    }
    #[test]
    fn anchored_original_journal_publication(){
        use crate::journal_store::{AnchoredJournal,StoreError};
        use std::{fs,path::PathBuf,sync::atomic::{AtomicU64,Ordering}};
        static SERIAL:AtomicU64=AtomicU64::new(0);
        struct Temp(PathBuf);
        impl Drop for Temp{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
        let dir=std::env::temp_dir().join(format!("slr-dpj1-{}-{}",
            std::process::id(),SERIAL.fetch_add(1,Ordering::Relaxed)));
        fs::create_dir(&dir).unwrap();let dir=Temp(dir);
        let path=dir.0.join("source.dpj1");let pending=dir.0.join("source.dpj1.pending");
        let s=scope(2,1,6,11);
        let f7=encode_snapshot(&scope(2,1,6,7),&[node(2,&[]),node(3,&[(2,1,2)]),node(7,&[(3,1,2)])],&[decision(7,Evidence::Prime)]).unwrap();
        let f9=encode_snapshot(&scope(2,1,8,9),&[],&[decision(9,Evidence::StrongReject(2.into()))]).unwrap();
        let alternative=encode_snapshot(&scope(2,1,8,9),&[],&[decision(9,Evidence::Divisor(3.into()))]).unwrap();
        let f11=encode_snapshot(&scope(2,1,10,11),&[node(2,&[]),node(5,&[(2,2,2)]),node(11,&[(5,1,2)])],&[decision(11,Evidence::Prime)]).unwrap();
        let mut header=b"DPJ1".to_vec();append(&mut header,&encode_snapshot(&s,&[],&[]).unwrap());
        fs::write(&path,&header).unwrap();
        let j=AnchoredJournal::attach(&path,&s,&header,0).unwrap();
        assert!(j.append(&f11).is_err());assert_eq!(fs::read(&path).unwrap(),header);
        let j7=j.append(&f7).unwrap();
        assert!(matches!(j.append(&f7),Err(StoreError::StaleSource)));
        fs::write(&pending,b"unresolved pending file").unwrap();
        assert!(j7.append(&f9).is_err());
        assert_eq!(fs::read(&pending).unwrap(),b"unresolved pending file");
        assert_eq!(fs::read(&path).unwrap(),j7.source_bytes());
        fs::remove_file(&pending).unwrap();
        let j9=j7.append(&f9).unwrap();let j11=j9.append(&f11).unwrap();
        let batch_path=dir.0.join("batch.dpj1");
        fs::write(&batch_path,j7.source_bytes()).unwrap();
        let batch=AnchoredJournal::attach(&batch_path,&s,j7.source_bytes(),1).unwrap();
        assert!(batch.append_many(&[]).is_err());
        assert!(batch.append_many(&[&f9,&f7]).is_err());
        assert_eq!(fs::read(&batch_path).unwrap(),j7.source_bytes());
        let batched=batch.append_many(&[&f9,&f11]).unwrap();
        assert_eq!(batched.source_bytes(),j11.source_bytes());
        assert_eq!(batched.prefix(),j11.prefix());

        assert_eq!(j11.prefix().exact_count(),Some(2));
        assert!(!pending.exists());
        let reopened=AnchoredJournal::attach(&path,&s,j9.source_bytes(),2).unwrap();
        assert_eq!(reopened.prefix(),j11.prefix());
        assert_eq!(reopened.source_bytes(),j11.source_bytes());
        assert_eq!(replay_snapshot(&reopened.compact_snapshot().unwrap(),&s,3).unwrap().0,*reopened.prefix());
        assert_eq!(fs::read(&path).unwrap(),j11.source_bytes());
        // Same decision count and prime labels, different valid evidence.
        let mut alternate=j7.source_bytes().to_vec();append(&mut alternate,&alternative);append(&mut alternate,&f11);
        fs::write(&path,&alternate).unwrap();
        assert!(Journal::replay(&alternate,&s,3).is_ok());
        assert!(matches!(AnchoredJournal::attach(&path,&s,j9.source_bytes(),2),Err(StoreError::AnchorMismatch)));
        // Every torn byte of the final frame is refused; complete old
        // boundary is valid only if independent anchor permits it.
        for n in j9.source_bytes().len()..j11.source_bytes().len(){
            fs::write(&path,&j11.source_bytes()[..n]).unwrap();
            assert!(AnchoredJournal::attach(&path,&s,j11.source_bytes(),3).is_err());
            if n>j9.source_bytes().len(){
                assert!(AnchoredJournal::attach(&path,&s,j9.source_bytes(),2).is_err());
            }
        }
        fs::write(&path,j11.source_bytes()).unwrap();
        assert!(AnchoredJournal::attach(&path,&s,j9.source_bytes(),3).is_err());
        assert!(AnchoredJournal::attach(&path,&scope(2,1,6,13),&header,0).is_err());
        // The unrestricted admission path cannot use an incomplete
        // journal or a proof of only one residue class as a histogram.
        assert!(j7.histogram(63).is_err());assert!(j11.histogram(63).is_err());
    }
    #[test]
    fn anchored_unrestricted_restart(){
        use crate::journal_store::AnchoredJournal;
        use std::{fs,path::PathBuf,sync::atomic::{AtomicU64,Ordering}};
        static SERIAL:AtomicU64=AtomicU64::new(0);
        struct Temp(PathBuf);
        impl Drop for Temp{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
        let dir=std::env::temp_dir().join(format!("slr-unrestricted-dpj1-{}-{}",
            std::process::id(),SERIAL.fetch_add(1,Ordering::Relaxed)));
        fs::create_dir(&dir).unwrap();let dir=Temp(dir);
        let path=dir.0.join("source.dpj1");
        let s=scope(1,0,1,5);
        let mut header=b"DPJ1".to_vec();append(&mut header,&encode_snapshot(&s,&[],&[]).unwrap());
        fs::write(&path,&header).unwrap();
        let frames=[
            encode_snapshot(&scope(1,0,1,2),&[node(2,&[])],&[decision(2,Evidence::Prime)]).unwrap(),
            encode_snapshot(&scope(1,0,2,3),&[node(2,&[]),node(3,&[(2,1,2)])],&[decision(3,Evidence::Prime)]).unwrap(),
            encode_snapshot(&scope(1,0,3,4),&[],&[decision(4,Evidence::Divisor(2.into()))]).unwrap(),
            encode_snapshot(&scope(1,0,4,5),&[node(2,&[]),node(5,&[(2,2,2)])],&[decision(5,Evidence::Prime)]).unwrap(),
        ];
        let mut j=AnchoredJournal::attach(&path,&s,&header,0).unwrap();
        for (i,frame) in frames.iter().enumerate(){
            assert!(j.histogram(63).is_err());
            j=j.append(frame).unwrap();
            assert_eq!(j.prefix().checked(),i+1);
        }
        let admitted=j.source_bytes().to_vec();
        let snapshot=j.compact_snapshot().unwrap();
        let p=replay_snapshot(&snapshot,&s,4).unwrap().0;
        let live63=j.histogram(63).unwrap();
        let live91=j.histogram(91).unwrap();
        drop(j);
        let restored=AnchoredJournal::attach(&path,&s,&admitted,4).unwrap();
        assert_eq!(restored.prefix(),&p);
        for q in [63usize,91]{
            let h=restored.histogram(q).unwrap();
            assert_eq!(h,if q==63{live63.clone()}else{live91.clone()});
            assert_eq!(h.bins().iter().sum::<u64>(),3);
            for n in [2usize,3,5]{assert_eq!(h.bins()[n],1);}
            #[cfg(feature="v3-resident")]
            {
                use crate::resident::Resident;
                use crate::ramified::Actor;
                let mut g=Resident::open(h.clone(),8).unwrap();
                let mut fresh=Resident::open(if q==63{live63.clone()}else{live91.clone()},8).unwrap();
                assert!(g.same_chart(&fresh));
                let ks=(0..g.chart().modes).collect::<Vec<_>>();
                assert_eq!(g.modes(&ks,true).unwrap().values,fresh.modes(&ks,true).unwrap().values);
                let mut pairs=0;
                for k in 0..g.chart().modes{for t in 0..g.chart().modes{
                    let Ok(section)=g.joint_cubic_section(k,t) else{continue};
                    let baseline=fresh.joint_cubic_section(k,t).unwrap();
                    assert_eq!(section,baseline);
                    let history=section.scaled_ramified_observation(4).unwrap();
                    assert_eq!(history,baseline.scaled_ramified_observation(4).unwrap());
                    for a in [Actor::CentralA,Actor::CentralB,Actor::Normalizer,Actor::InverseA,Actor::InverseB,Actor::InverseN]{
                        let moved=history.transport(a).unwrap();
                        assert_eq!(moved.transport(a.inverse()).unwrap(),history);
                        assert_eq!(moved,baseline.scaled_ramified_observation(4).unwrap().transport(a).unwrap());
                    }
                    pairs+=1;
                }}
                assert_eq!(pairs,48);
            }
        }
        assert_eq!(fs::read(&path).unwrap(),admitted);
    }
    #[test]
    fn histogram_requires_complete_scope_and_all_residues(){
        use crate::histogram::Histogram;
        let all=scope(1,0,1,5);
        let nodes=[node(2,&[]),node(3,&[(2,1,2)]),node(5,&[(2,2,2)])];
        let ds=[decision(2,Evidence::Prime),decision(3,Evidence::Prime),
            decision(4,Evidence::Divisor(2.into())),decision(5,Evidence::Prime)];
        let p=replay_snapshot(&encode_snapshot(&all,&nodes,&ds).unwrap(),&all,4).unwrap().0;
        let h=Histogram::unrestricted(2,all.lo(),all.hi(),&p).unwrap();
        assert_eq!(h.bins(),&[1,2]);
        let mut ps=Vec::new();
        for a in 0..2{
            let s=scope(2,a,1,5);
            let subset=ds.iter().filter(|d|d.n.mod_floor(&Int::from(2))==Int::from(a)).cloned().collect::<Vec<_>>();
            ps.push(replay_snapshot(&encode_snapshot(&s,&nodes,&subset).unwrap(),&s,2).unwrap().0);
        }
        assert_eq!(Histogram::residues(2,all.lo(),all.hi(),&ps).unwrap(),h);
        // Actual exhausted subintervals, not fabricated bin summaries.
        let sa=scope(1,0,1,3);let sb=scope(1,0,3,5);
        let pa=replay_snapshot(&encode_snapshot(&sa,&nodes,&ds[..2]).unwrap(),&sa,2).unwrap().0;
        let pb=replay_snapshot(&encode_snapshot(&sb,&nodes,&ds[2..]).unwrap(),&sb,2).unwrap().0;
        let ha=Histogram::unrestricted(2,sa.lo(),sa.hi(),&pa).unwrap();
        let hb=Histogram::unrestricted(2,sb.lo(),sb.hi(),&pb).unwrap();
        assert_eq!(ha.compose(&hb).unwrap(),h);
        assert_eq!(Histogram::compose_chain(2,all.lo(),all.hi(),&[ha.clone(),hb.clone()]).unwrap(),h);
        assert!(ha.compose(&ha).is_err());
        assert!(hb.compose(&ha).is_err());
        assert!(ha.compose(&Histogram::unrestricted(3,sb.lo(),sb.hi(),&pb).unwrap()).is_err());
        assert!(Histogram::compose_chain(2,sa.lo(),sa.hi(),&[ha.clone(),hb.clone()]).is_err());
        // Every same-chart linear readout preserves the exact bin sum.
        for weights in [[0u64,1u64],[1,1],[1,16],[16,1]]{
            let read=|x:&Histogram|x.bins().iter().zip(weights).map(|(v,w)|*v*w%17).sum::<u64>()%17;
            assert_eq!(read(&h),(read(&ha)+read(&hb))%17);
        }
        assert!(Histogram::residues(2,all.lo(),all.hi(),&[ps[0].clone(),ps[0].clone()]).is_err());
        assert!(Histogram::residues(2,all.lo(),all.hi(),&ps[..1]).is_err());
        assert!(Histogram::unrestricted(2,&Int::from(0),all.hi(),&p).is_err());
        let incomplete=replay_snapshot(&encode_snapshot(&all,&nodes,&ds[..3]).unwrap(),&all,3).unwrap().0;
        assert!(Histogram::unrestricted(2,all.lo(),all.hi(),&incomplete).is_err());
    }
    #[test]
    fn exhausted_integer_divisor_rechart(){
        use crate::histogram::Histogram;
        let nodes=[node(2,&[]),node(3,&[(2,1,2)]),node(5,&[(2,2,2)])];
        let ds=[decision(2,Evidence::Prime),decision(3,Evidence::Prime),
            decision(4,Evidence::Divisor(2.into())),decision(5,Evidence::Prime)];
        let get=|l:i64,h:i64,ds:&[Decision]|{
            let s=scope(1,0,l,h);
            replay_snapshot(&encode_snapshot(&s,&nodes,ds).unwrap(),&s,ds.len()).unwrap().0
        };
        let a=get(1,3,&ds[..2]);let b=get(3,5,&ds[2..]);let whole=get(1,5,&ds);
        for q in [1usize,6,8,49,121,360]{
            let make=|q,p:&Prefix|Histogram::unrestricted(q,p.scope().lo(),p.scope().hi(),p).unwrap();
            let x=make(q,&a);let y=make(q,&b);let z=make(q,&whole);
            for d in 1..=q{if q%d==0{
                let direct=make(d,&whole);
                assert_eq!(z.coarsen(d).unwrap(),direct);
                assert_eq!(x.compose(&y).unwrap().coarsen(d).unwrap(),
                    x.coarsen(d).unwrap().compose(&y.coarsen(d).unwrap()).unwrap());
                for e in 1..=d{if d%e==0{
                    assert_eq!(z.coarsen(d).unwrap().coarsen(e).unwrap(),z.coarsen(e).unwrap());
                }}
            }}
            assert!(z.coarsen(0).is_err());assert!(z.coarsen(q*2).is_err());
        }
    }
    #[cfg(feature="v3-resident")]
    #[test]
    fn resident_v3_original_wire_sections(){
        use crate::{histogram::Histogram,resident::{Resident,Error}};
        let nodes=[node(2,&[]),node(3,&[(2,1,2)]),node(5,&[(2,2,2)])];
        let ds=[decision(2,Evidence::Prime),decision(3,Evidence::Prime),
            decision(4,Evidence::Divisor(2.into())),decision(5,Evidence::Prime)];
        let to_hist=|q:usize,l:i64,h:i64,ds:&[Decision]|{
            let s=scope(1,0,l,h);
            let p=replay_snapshot(&encode_snapshot(&s,&nodes,ds).unwrap(),&s,ds.len()).unwrap().0;
            Histogram::unrestricted(q,s.lo(),s.hi(),&p).unwrap()
        };
        for q in [1usize,2,8,49,63,91,121]{
            let a=to_hist(q,1,3,&ds[..2]);let b=to_hist(q,3,5,&ds[2..]);
            let whole=to_hist(q,1,5,&ds);
            let mut g=Resident::open(a.clone(),8).unwrap();
            let chart=g.chart();let ks=[0,chart.modes-1,chart.modes/2];
            let old=g.modes(&ks,true).unwrap();
            assert_eq!(g.modes(&ks,false).unwrap().newly_paid_cells,0);
            assert!(g.append(&a).is_err());assert_eq!(g.generation(),0);
            g.append(&b).unwrap();
            let joined=g.modes(&ks,true).unwrap();
            assert_eq!(g.chart(),chart);assert_eq!(g.histogram(),&whole);
            assert_eq!(old.generation,0);assert_eq!(joined.generation,1);
            assert_eq!(old.hi,Int::from(3));assert_eq!(joined.hi,Int::from(5));
            assert_eq!(g.modes(&ks,false).unwrap().newly_paid_cells,0);
            let mut direct=Resident::open(whole.clone(),8).unwrap();
            assert!(direct.same_chart(&g));
            assert_eq!(direct.modes(&ks,true).unwrap().values,joined.values);
            let mut right=Resident::open(b.clone(),8).unwrap();assert!(right.same_chart(&g));
            let tail=right.modes(&ks,true).unwrap();
            for ((x,y),z) in old.values.iter().zip(tail.values.iter()).zip(joined.values.iter()){
                assert_eq!((u128::from(*x)+u128::from(*y))%u128::from(chart.prime),u128::from(*z));
            }
            for d in 1..=q{if q%d==0{assert_eq!(g.project(d).unwrap(),direct.project(d).unwrap());}}
            // Actual CRT chart order-three modes only. Mode labels
            // are never inferred from the numerical mode index.
            for k in 0..chart.modes{
                let Ok(full)=g.cubic_section(k) else{continue};
                let left=Resident::open(a.clone(),8).unwrap();
                let lhs=left.cubic_section(k).unwrap();
                let rhs=right.cubic_section(k).unwrap();
                assert_eq!(lhs.compose(&rhs).unwrap(),full);
                assert!(lhs.compose(&lhs).is_err());
                assert!(g.evaluate_cubic(k,&lhs).is_err());
                assert_eq!(full.conjugate().conjugate(),full);
                assert_eq!(g.evaluate_cubic(k,&full).unwrap(),g.modes(&[k],true).unwrap().values[0]);
                let (mut target,_)=g.reopen(q,100_000,&[k]).unwrap();
                assert_eq!(target.evaluate_cubic(k,&full).unwrap(),target.modes(&[k],true).unwrap().values[0]);
                let inverse=(0..chart.modes).find(|&j|g.cubic_section(j).ok().as_ref()==Some(&full.conjugate())).unwrap();
                assert_ne!(inverse,k);
                assert!(g.evaluate_cubic(k,&full.conjugate()).is_err());
                assert_eq!(g.evaluate_cubic(inverse,&full.conjugate()).unwrap(),g.modes(&[inverse],true).unwrap().values[0]);
            }
            if q==63||q==91{
                // Original unrestricted wire receipts, actual independent
                // characters, not synthetic bins. Rechart all GL2(F3).
                let mut candidates=Vec::new();
                for k in 0..chart.modes{
                    if g.cubic_section(k).is_ok(){candidates.push(k);}
                }
                let mut pairs=Vec::new();
                for &k in &candidates{for &t in &candidates{
                    if let Ok(section)=g.joint_cubic_section(k,t){pairs.push((k,t,section));}
                }}
                assert_eq!(pairs.len(),48);
                let (k,t,full)=&pairs[0];
                let left=Resident::open(a.clone(),8).unwrap();
                assert_eq!(left.joint_cubic_section(*k,*t).unwrap().compose(
                    &right.joint_cubic_section(*k,*t).unwrap()).unwrap(),*full);
                // Same literal exhausted wire, two independent actual
                // CRT charts: Q63 has unit mass2/nonunit1, Q91 mass3/nonunit0.
                use crate::ramified::{Actor,CensusScale,census_prefix_integral};
                let mass=if q==63{2}else{3};
                assert_eq!(full.coordinates().0,mass);
                assert_eq!(full.coordinates().2,3-mass);
                assert_eq!(full.metric_e8_coordinates().is_some(),q==91);
                let source_counts=full.phase_counts();
                let history=full.scaled_ramified_observation(4).unwrap();
                assert_eq!(history.nonnegative_bins(),Some(source_counts));
                assert_eq!(history.nonunit_mass(),3-mass);
                let original=full.ramified_history(2);
                assert_eq!(original.is_some(),q==91);
                let actors=[Actor::CentralA,Actor::CentralB,Actor::Normalizer,
                    Actor::InverseA,Actor::InverseB,Actor::InverseN];
                for (i,&actor) in actors.iter().enumerate(){
                    let n=full.normalizer_observation(i%3,i>=3).unwrap();
                    assert_eq!(n.iter().sum::<i128>(),9*i128::from(mass));
                    let signed=history.transport(actor).unwrap();
                    assert_eq!(signed.numerators(),Some(n));
                    assert_eq!(signed.transport(actor.inverse()).unwrap(),history);
                    let integral=n.iter().all(|v|v%9==0);
                    assert_eq!(full.normalizer_integer_compatible(actor),Some(integral));
                    assert_eq!(census_prefix_integral(mass,CensusScale::TripleRoot,
                        signed.history().digits()),Some(integral));
                    if let Some(h)=&original{
                        let transformed=h.transport(actor).unwrap();
                        assert_eq!(census_prefix_integral(mass,CensusScale::IntegralRoot,
                            transformed.digits()),Some(integral));
                    }else{assert!(!integral);}
                }
                // Same literal source and label partition survive renewal.
                // A signed observation is never used to open a new resident.
                let (mut renewed,_)=g.reopen(q,100_000,&[*k,*t]).unwrap();
                let renewed_full=renewed.joint_cubic_section(*k,*t).unwrap();
                assert_eq!(renewed_full, *full);
                assert_eq!(renewed_full.scaled_ramified_observation(4),Some(history));
                assert_eq!(renewed.evaluate_joint_cubic(*k,*t,&renewed_full,1,0).unwrap(),
                    renewed.modes(&[*k],true).unwrap().values[0]);
                assert_eq!(full.phase_counts(),source_counts);
                let mut n=0;
                for a in 0..3{for b in 0..3{for c in 0..3{for d in 0..3{
                    let Ok(recharted)=full.rechart([[a,b],[c,d]]) else{continue};
                    let (u,v,target)=pairs.iter().find(|(_,_,p)|p==&recharted).unwrap();
                    assert_eq!(recharted,*target);
                    assert_eq!(g.evaluate_joint_cubic(*u,*v,&recharted,1,0).unwrap(),
                        g.modes(&[*u],true).unwrap().values[0]);
                    n+=1;
                }}}}
                assert_eq!(n,48);
                assert!(full.rechart([[1,1],[2,2]]).is_err());
            }
            let mut small=Resident::open(a,2).unwrap();
            let before=small.chart();
            assert_eq!(small.append(&b),Err(Error::Mass));
            assert_eq!(small.chart(),before);assert_eq!(small.generation(),0);
            assert_eq!(small.project(1).unwrap(),vec![2]);
            // Renewal is explicit, and uses the same retained exact census.
            // Failed staging must leave the old paid graph intact.
            let old_small=small.modes(&[0],true).unwrap();
            assert!(small.reopen_with(&b,q,2,&[0]).is_err());
            assert!(small.reopen_with(&b,q,8,&[u32::MAX]).is_err());
            assert!(small.reopen_with(&b,0,8,&[0]).is_err());
            assert!(small.reopen_with(&b,q*2,8,&[0]).is_err());
            let (mut renewed,obs)=small.reopen_with(&b,q,8,&ks).unwrap();
            assert_eq!(renewed.generation(),0);assert_eq!(renewed.histogram(),&whole);
            assert!(renewed.same_chart(&direct));
            assert!(obs.local_signed_replay&&obs.direct_character_checked);
            assert_eq!(obs.values,joined.values);
            assert_eq!(renewed.modes(&ks,false).unwrap().newly_paid_cells,0);
            assert_eq!(small.generation(),0);assert_eq!(small.chart(),before);
            assert_eq!(small.modes(&[0],false).unwrap().values,old_small.values);
            assert_eq!(small.modes(&[0],false).unwrap().newly_paid_cells,0);
            for d in 1..=q{if q%d==0{
                let (mut coarse,read)=g.reopen(d,8,&[0]).unwrap();
                assert_eq!(coarse.histogram(),&whole.coarsen(d).unwrap());
                assert_eq!(coarse.project(d).unwrap(),g.project(d).unwrap());
                assert_eq!(read.generation,0);
            }}
            // The finite resident epoch cap is a separate reason to
            // renew, even when mass has not changed. Empty exhausted
            // adjacent sections are real receipts, not fabricated bins.
            if q==1{
                let empty=to_hist(1,5,5,&[]);
                for _ in 1..32{g.append(&empty).unwrap();}
                assert_eq!(g.generation(),32);
                assert_eq!(g.append(&empty),Err(Error::Resource));
                let (mut new,read)=g.reopen_with(&empty,1,8,&[0]).unwrap();
                assert_eq!(new.generation(),0);
                assert_eq!(new.histogram(),&whole);
                assert_eq!(new.project(1).unwrap(),vec![3]);
                assert_eq!(read.values,vec![3]);
                assert_eq!(g.generation(),32);
            }
            assert!(g.modes(&[chart.modes],false).is_err());
        }
    }
    #[test]
    fn malformed_and_false_evidence(){
        let s=scope(2,1,6,7);
        for nodes in [vec![node(2,&[]),node(7,&[(2,1,2)])],
            vec![node(2,&[]),node(3,&[(2,1,2)]),node(7,&[(3,1,1)])]]{
            let b=encode_snapshot(&s,&nodes,&[decision(7,Evidence::Prime)]).unwrap();
            assert!(replay_snapshot(&b,&s,0).is_err());
        }
        for e in [Evidence::Divisor(2.into()),Evidence::StrongReject(2.into())]{
            let b=encode_snapshot(&s,&[],&[decision(7,e)]).unwrap();
            assert!(replay_snapshot(&b,&s,0).is_err());
        }
        let b=encode_snapshot(&s,&[],&[]).unwrap();
        assert!(replay_snapshot(&b,&scope(3,1,6,7),0).is_err());
        let mut b=b;b.push(0);
        assert!(replay_snapshot(&b,&s,0).is_err());
        let empty=scope(2,1,0,2);
        let b=encode_snapshot(&empty,&[],&[]).unwrap();
        assert_eq!(replay_snapshot(&b,&empty,0).unwrap().0.exact_count(),Some(0));
    }
}
