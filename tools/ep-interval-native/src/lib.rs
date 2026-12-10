//! Exact numerical EP1 interval sections; not a primality or kernel certificate.
//! Specification: chboishabba/dashi_agda 52988934, scripts/reference/grh_ep_interval.py.
//! Original mathematics: Ernvall-Hytonen--Palojarvi, DOI 10.1090/MCOM/3691.
//! Private Section construction is the in-process numerical admission boundary.
//! No external cached summary may enter the fast composition path.
pub mod weighted;
pub mod journal;
pub mod journal_store;
pub mod histogram;
pub mod ramified;
#[cfg(any(test,feature="v3-resident"))]
mod character_witness;
#[cfg(feature="v3-resident")]
pub mod resident;

use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Zero, ToPrimitive};
use std::collections::BTreeMap;

pub type Int = BigInt;
pub type Rat = BigRational;
pub const SOURCE: &str = "EP:arXiv:2003.01925v4:Theorem1";
pub const MAX_BITS: u64 = 4096;
pub const MAX_PIECES: usize = 32;
const TERMS: usize = 32;
const CACHE_MAX: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Scope, Partition, Budget, LogDomain, QueryMismatch,
    ReceiptMismatch, SeamMismatch, EmptyChain,
}

fn ri(n: i64) -> Rat { Rat::from_integer(Int::from(n)) }
fn rr(n: i64, d: i64) -> Rat { Rat::new(Int::from(n), Int::from(d)) }
fn int(n: &Int) -> Rat { Rat::from_integer(n.clone()) }
fn scale() -> Int { Int::one() << 64usize }
fn floor(x: &Rat) -> Int { x.numer().div_floor(x.denom()) }
fn ceil(x: &Rat) -> Int { x.numer().div_ceil(x.denom()) }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    q: Int, a: Int, lo: Int, hi: Int,
}

impl Query {
    pub fn new(q: Int, a: Int, lo: Int, hi: Int) -> Result<Self, Error> {
        if q < Int::from(3) || q > lo || lo >= hi ||
            hi.bits() > MAX_BITS || a.bits() > MAX_BITS {
            return Err(Error::Scope);
        }
        let a = a.mod_floor(&q);
        if a.gcd(&q) != Int::one() { return Err(Error::Scope); }
        Ok(Self { q, a, lo, hi })
    }
    pub fn modulus(&self) -> &Int { &self.q }
    pub fn residue(&self) -> &Int { &self.a }
    pub fn lo(&self) -> &Int { &self.lo }
    pub fn hi(&self) -> &Int { &self.hi }

    /// Original fixed-width acquisition receiver consumes only this query,
    /// caller's independent target and candidate budget. Never a count claim.
    /// Wide queries are refused here; use the existing wide receipt owner.
    pub fn fixed_width_handoff(&self,target:u64,budget:u64)->Result<[u64;6],Error>{
        if target==0 || budget>1_000_000 { return Err(Error::Budget); }
        Ok([self.q.to_u64().ok_or(Error::Scope)?,
            self.a.to_u64().ok_or(Error::Scope)?,
            self.lo.to_u64().ok_or(Error::Scope)?,
            self.hi.to_u64().ok_or(Error::Scope)?,target,budget])
    }
}

/// Untrusted, replayable interchange record. This is not a Section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    pub source: String,
    pub query: Query,
    pub points: Vec<Int>,
    pub lower: Rat,
    pub count: Int,
}
impl Receipt {
    /// Emit exact integer JSON compatible with the existing offline Lean emitter.
    /// No floats, no claimed proof status, no authority inferred from this JSON.
    pub fn json(&self) -> String {
        let points = self.points.iter().map(ToString::to_string).collect::<Vec<_>>().join(",");
        // Native-generated receipts have the constant source; externally mutated
        // ones must be admitted before publication. Always JSON-escape source.
        let source = self.source.chars().map(|c| match c {
            '"' => "\\\"".to_owned(),
            '\\' => "\\\\".to_owned(),
            c if c.is_control() => format!("\\u{:04x}", c as u32),
            c => c.to_string(),
        }).collect::<Vec<_>>().concat();
        format!(concat!("{{\"source\":\"{}\",\"q\":{},\"a\":{},\"lo\":{},\"hi\":{},",
            "\"pieces\":{},\"lower\":[{},{}],\"count\":{},\"points\":[{}]}}"),
            source,self.query.q,self.query.a,self.query.lo,self.query.hi,
            self.points.len().saturating_sub(1),self.lower.numer(),self.lower.denom(),
            self.count,points)
    }
}

/// Only produced by Engine::certify, Engine::admit, or Section::compose.
/// Retained arithmetic is numerical evidence under EP1, not kernel acceptance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    query: Query,
    points: Vec<Int>,
    main: Rat,
    left_cap: Rat,
    right_cap: Rat,
}

impl Section {
    pub fn query(&self) -> &Query { &self.query }
    pub fn main(&self) -> &Rat { &self.main }
    pub fn endpoint_caps(&self) -> (&Rat,&Rat) { (&self.left_cap,&self.right_cap) }
    pub fn pieces(&self) -> usize { self.points.len()-1 }
    pub fn receipt(&self) -> Receipt {
        let lower = &self.main - &self.left_cap - &self.right_cap;
        let count = (floor(&lower) + Int::one()).max(Int::zero());
        Receipt { source: SOURCE.into(), query: self.query.clone(),
            points: self.points.clone(), lower, count }
    }

    /// Same-source, same-residue, adjacent sections; an equal oriented cap
    /// is required. Exactly one rational addition; no arithmetic engine.
    pub fn compose(&self, right: &Self) -> Result<Self, Error> {
        if self.query.q != right.query.q || self.query.a != right.query.a ||
            self.query.hi != right.query.lo || self.right_cap != right.left_cap {
            return Err(Error::SeamMismatch);
        }
        if self.pieces() + right.pieces() > MAX_PIECES { return Err(Error::Budget); }
        let mut points = self.points.clone();
        points.extend(right.points.iter().skip(1).cloned());
        Ok(Self {
            query: Query { q: self.query.q.clone(), a: self.query.a.clone(),
                lo: self.query.lo.clone(), hi: right.query.hi.clone() },
            points, main: &self.main + &right.main,
            left_cap: self.left_cap.clone(), right_cap: right.right_cap.clone(),
        })
    }
}

/// No project/count observation until the full requested section is composed.
pub fn compose_chain(expected: &Query, sections: Vec<Section>) -> Result<Section, Error> {
    let mut it = sections.into_iter();
    let first = it.next().ok_or(Error::EmptyChain)?;
    let result = it.try_fold(first, |a,b| a.compose(&b))?;
    if result.query() != expected { return Err(Error::QueryMismatch); }
    Ok(result)
}

fn series(y: &Rat) -> (Rat,Rat) {
    let yy = y*y;
    let mut term = y.clone();
    let mut total = Rat::zero();
    for j in 0..TERMS {
        total += ri(2)*&term/ri((2*j+1) as i64);
        term *= &yy;
    }
    let upper = &total + ri(2)*term/(ri((2*TERMS+1) as i64)*(ri(1)-yy));
    (total,upper)
}

fn log_uncached(x: &Rat, log2: &(Rat,Rat)) -> Result<(Rat,Rat), Error> {
    if x < &ri(1) { return Err(Error::LogDomain); }
    let mut k = (x.numer().bits()-x.denom().bits()) as usize;
    let mut pow = Int::one() << k;
    if x < &int(&pow) {
        if k == 0 { return Err(Error::LogDomain); }
        k -= 1;
        pow >>= 1usize;
    }
    let y = x/int(&pow);
    let z = (&y-ri(1))/(&y+ri(1));
    if z < Rat::zero() || z > rr(1,3) { return Err(Error::LogDomain); }
    let (lo,hi) = series(&z);
    let k = Rat::from_integer(Int::from(k));
    let s = scale();
    let sr = int(&s);
    let scaled_lo = (&k*&log2.0+lo)*&sr;
    let scaled_hi = (&k*&log2.1+hi)*&sr;
    Ok((Rat::new(floor(&scaled_lo),s.clone()),
        Rat::new(ceil(&scaled_hi),s)))
}

// Integer Newton root, no floats and no width narrowing.
fn isqrt(n: &Int) -> Int {
    if n <= &Int::one() { return n.clone(); }
    let mut x = Int::one() << ((n.bits() as usize + 1)/2);
    loop {
        let y = (&x + n/&x) >> 1usize;
        if y >= x { return x; }
        x = y;
    }
}
fn root_upper(x: &Int, fourth: bool) -> Rat {
    let power = if fourth { 4u32 } else { 2u32 };
    let s = scale();
    let target = x*s.pow(power);
    let mut n = isqrt(&target);
    if fourth { n = isqrt(&n); }
    if n.pow(power) < target { n += Int::one(); }
    Rat::new(n,s)
}
fn phi_bounds(q: &Int) -> (Int,Int) {
    if let Some(n) = q.to_u32().filter(|n| *n <= 4096) {
        let p = Int::from((0..n).filter(|a| a.gcd(&n)==1).count());
        (p.clone(),p)
    } else { (Int::from(2),q.clone()) }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Work {
    pub log_misses: u64,
    pub endpoint_misses: u64,
    pub rectangles: u64,
}

/// Caches are private; every admission recomputes the partition from typed input.
/// The cache only memoizes canonical pure enclosures, not outside receipts.
pub struct Engine {
    log2: (Rat,Rat),
    logs: BTreeMap<Rat,(Rat,Rat)>,
    caps: BTreeMap<(Int,Int),Rat>,
    work: Work,
}
impl Default for Engine { fn default() -> Self { Self::new() } }
impl Engine {
    pub fn new() -> Self {
        Self { log2: series(&rr(1,3)), logs: BTreeMap::new(),
            caps: BTreeMap::new(), work: Work::default() }
    }
    pub fn work(&self) -> Work { self.work }
    fn log(&mut self,x: Rat) -> Result<(Rat,Rat),Error> {
        if let Some(v) = self.logs.get(&x) { return Ok(v.clone()); }
        let v = log_uncached(&x,&self.log2)?;
        self.work.log_misses += 1;
        if self.logs.len() >= CACHE_MAX { self.logs.clear(); }
        self.logs.insert(x,v.clone());
        Ok(v)
    }
    fn cap(&mut self,q: &Int,x: &Int) -> Result<Rat,Error> {
        let key = (q.clone(),x.clone());
        if let Some(v) = self.caps.get(&key) { return Ok(v.clone()); }
        let (pl,_) = phi_bounds(q);
        let (_,qlog) = self.log(int(q))?;
        let (l,h) = self.log(int(x))?;
        if l <= ri(1) { return Err(Error::LogDomain); }
        let (_,v) = self.log(h.clone())?;
        let sx = root_upper(x,false);
        let fx = root_upper(x,true);
        let pi = rr(3141592653589793,1000000000000000);
        let q2 = &qlog*&qlog;
        let l2 = &l*&l;
        let l3 = &l2*&l;
        let t1 = (Rat::new(Int::one(),Int::from(8)*pl)+rr(1,6))/pi*&sx*&h;
        let t2 = (rr(184,1000)*&qlog+rr(8396,1000))*&sx;
        let t3 = (rr(605,100)*&qlog+rr(158745,1000))*&sx/&l;
        let t4 = (rr(5048,1000)*&q2+rr(152085,1000)*&qlog+rr(1731270,1000))*&sx/l2;
        let t5 = (rr(184,1000)*&qlog+rr(8250,1000))*&fx*v;
        let t6 = (rr(5254,1000)*&q2+rr(121765,1000)*&qlog+rr(939260,1000))*&fx;
        let t7 = (rr(80768,1000)*&q2+rr(1753168,1000)*&qlog+rr(11605056,1000))*&sx/l3;
        let result = t1+t2+t3+t4+t5+t6+t7-rr(237934,1000);
        self.work.endpoint_misses += 1;
        if self.caps.len() >= CACHE_MAX { self.caps.clear(); }
        self.caps.insert(key,result.clone());
        Ok(result)
    }

    pub fn certify(&mut self,query: &Query,points: Vec<Int>) -> Result<Section,Error> {
        if points.len() < 2 || points.len() > MAX_PIECES+1 { return Err(Error::Budget); }
        if points.first()!=Some(query.lo()) || points.last()!=Some(query.hi()) ||
            points.windows(2).any(|p| p[0]>p[1]) { return Err(Error::Partition); }
        let (_,pu)=phi_bounds(query.modulus());
        let mut main=Rat::zero();
        for p in points.windows(2) {
            let (_,h)=self.log(int(&p[1]))?;
            main += Rat::new(&p[1]-&p[0],pu.clone())/h;
            self.work.rectangles += 1;
        }
        let left_cap=self.cap(query.modulus(),query.lo())?;
        let right_cap=self.cap(query.modulus(),query.hi())?;
        Ok(Section { query: query.clone(),points,main,left_cap,right_cap })
    }

    pub fn equal_grid(&mut self,query: &Query,pieces: usize) -> Result<Section,Error> {
        if !(1..=MAX_PIECES).contains(&pieces) { return Err(Error::Budget); }
        let width=query.hi()-query.lo();
        let points=(0..=pieces).map(|j| query.lo()+&width*Int::from(j)/Int::from(pieces)).collect();
        self.certify(query,points)
    }

    /// Existing reference geometric endpoint scheduler. A result is a
    /// numerical planning section, not actual prime existence or minimality.
    pub fn search(&mut self,scope:&Query,min_count:&Int,attempts:usize,pieces:usize)
        -> Result<Option<Section>,Error>
    {
        if min_count<=&Int::zero() || !(1..=64).contains(&attempts) ||
            !(1..=MAX_PIECES).contains(&pieces) { return Err(Error::Budget); }
        let width=scope.hi()-scope.lo();
        let mut span=scope.modulus().clone().min(width.clone());
        for _ in 0..attempts {
            let hi=scope.lo()+&span;
            let candidate=Query::new(scope.q.clone(),scope.a.clone(),scope.lo.clone(),hi)?;
            let section=self.equal_grid(&candidate,pieces)?;
            if &section.receipt().count>=min_count { return Ok(Some(section)); }
            if span==width { break; }
            span=(span*Int::from(2)).min(width.clone());
        }
        Ok(None)
    }

    /// External callers must supply expected query independently.
    /// Recompute exact canonical receipt before handing out a private Section.
    pub fn admit(&mut self,expected: &Query,receipt: &Receipt) -> Result<Section,Error> {
        if &receipt.query!=expected { return Err(Error::QueryMismatch); }
        if receipt.source!=SOURCE ||
            receipt.lower.denom()<=&Int::zero() ||
            receipt.lower.numer().gcd(receipt.lower.denom())!=Int::one() ||
            receipt.count<Int::zero() {
            return Err(Error::ReceiptMismatch);
        }
        if receipt.points.len()<2 || receipt.points.len()>MAX_PIECES+1 {
            return Err(Error::Budget);
        }
        let actual=self.certify(expected,receipt.points.clone())?;
        if actual.receipt()!=*receipt { return Err(Error::ReceiptMismatch); }
        Ok(actual)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn q(q:i64,a:i64,l:i64,h:i64)->Query {
        Query::new(q.into(),a.into(),l.into(),h.into()).unwrap()
    }
    #[test]
    fn zero_recovery_and_no_replay() {
        let mut e=Engine::new();
        let a=e.equal_grid(&q(3,1,3,3145731),4).unwrap();
        let b=e.equal_grid(&q(3,1,3145731,6291459),3).unwrap();
        assert_eq!(a.receipt().count,Int::zero());
        assert_eq!(b.receipt().count,Int::zero());
        let work=e.work();
        let ab=a.compose(&b).unwrap();
        assert_eq!(e.work(),work);
        assert_eq!(ab.receipt().count,Int::from(55049));
        // Full reference margin from the pinned Python scheduler, not just count.
        let num: Int="1516181648098137513716671949368725864308320863292484244274807156207103381840177281946722713496916970750651900539101059392407137713123487870178670863358802029072598915860716677637173187127113361622326081482059248166948074600043658769513289134876873313963822485563382725163130241950638424558746964693940549692342285403677094493257030780181909".parse().unwrap();
        let den: Int="27542865389721292252249232420349689487720108149516936221117142414087541130869050303113124874475517385866181566103568539318309099099485169550390711940972659011815154234496823453282478723160505416630253294835776546286889137461058500355926054364680757664710735620040840405742844568119635061524433851081947808280854859078694862848000000000".parse().unwrap();
        assert_eq!(ab.receipt().lower,Rat::new(num,den));
        assert_eq!(ab.receipt().lower,a.receipt().lower+b.receipt().lower+ri(2)*a.endpoint_caps().1);
        assert_eq!(e.admit(ab.query(),&ab.receipt()).unwrap(),ab);
    }
    #[test]
    fn all_five_parenthesizations() {
        let mut e=Engine::new();
        let cuts=[3,1000,100000,3145731,6291459];
        let v=cuts.windows(2).map(|w|e.equal_grid(&q(3,1,w[0],w[1]),4).unwrap()).collect::<Vec<_>>();
        let [a,b,c,d]=v.as_slice() else { panic!("fixture") };
        let before=e.work();
        let ab=a.compose(b).unwrap(); let bc=b.compose(c).unwrap(); let cd=c.compose(d).unwrap();
        let x=ab.compose(c).unwrap().compose(d).unwrap();
        assert_eq!(x,a.compose(&bc).unwrap().compose(d).unwrap());
        assert_eq!(x,ab.compose(&cd).unwrap());
        assert_eq!(x,a.compose(&bc.compose(d).unwrap()).unwrap());
        assert_eq!(x,a.compose(&b.compose(&cd).unwrap()).unwrap());
        assert_eq!(x,compose_chain(&q(3,1,3,6291459),v.clone()).unwrap());
        assert_eq!(e.work(),before);
        assert_eq!(x.receipt().count,Int::from(56097));
        assert_eq!(e.admit(x.query(),&x.receipt()).unwrap(),x);
    }
    #[test]
    fn invalid_seams_and_mutations() {
        let mut e=Engine::new();
        let a=e.equal_grid(&q(3,1,3,100),4).unwrap();
        let b=e.equal_grid(&q(3,1,100,1000),4).unwrap();
        let other=e.equal_grid(&q(3,2,100,1000),4).unwrap();
        assert_eq!(a.compose(&other),Err(Error::SeamMismatch));
        assert_eq!(b.compose(&a),Err(Error::SeamMismatch));
        let mut bad=b.clone(); bad.left_cap+=ri(1);
        assert_eq!(a.compose(&bad),Err(Error::SeamMismatch));
        let wide=e.equal_grid(&q(3,1,3,100),32).unwrap();
        assert_eq!(wide.compose(&b),Err(Error::Budget));
        let r=a.receipt();
        let mut m=r.clone(); m.count+=1;
        assert_eq!(e.admit(a.query(),&m),Err(Error::ReceiptMismatch));
        let mut m=r.clone(); m.lower+=ri(1);
        assert_eq!(e.admit(a.query(),&m),Err(Error::ReceiptMismatch));
        let mut m=r.clone(); m.lower=Rat::new_raw(r.lower.numer()*Int::from(2),r.lower.denom()*Int::from(2));
        assert_eq!(e.admit(a.query(),&m),Err(Error::ReceiptMismatch));
        let mut m=r.clone(); m.lower=Rat::new_raw(Int::one(),Int::zero());
        assert_eq!(e.admit(a.query(),&m),Err(Error::ReceiptMismatch));
        let mut m=r.clone(); m.points.swap(0,1);
        assert_eq!(e.admit(a.query(),&m),Err(Error::Partition));
        assert_eq!(e.admit(other.query(),&r),Err(Error::QueryMismatch));
        assert_eq!(compose_chain(other.query(),vec![a]),Err(Error::QueryMismatch));
    }
    #[test]
    fn parity_counts_and_wide_scope() {
        let mut e=Engine::new();
        let a=e.equal_grid(&q(7,-4,100,100000000),4).unwrap();
        let b=e.equal_grid(&q(7,3,100000000,1000000000),3).unwrap();
        assert_eq!(a.compose(&b).unwrap().receipt().count,Int::from(7322783));
        let a=e.equal_grid(&q(4097,1,4097,1000000000000),4).unwrap();
        let b=e.equal_grid(&q(4097,1,1000000000000,10000000000000000),3).unwrap();
        assert_eq!(a.compose(&b).unwrap().receipt().count,Int::from(65016147752i64));
        let a=e.equal_grid(&q(3,1,3,4),32).unwrap();
        assert_eq!(a.receipt().count,Int::zero());
        let hi=(Int::one()<<4095usize)+Int::from(123);
        let wide=Query::new(3.into(),1.into(),3.into(),hi).unwrap();
        let s=e.equal_grid(&wide,1).unwrap();
        assert!(s.receipt().count>Int::zero());
        assert_eq!(e.admit(&wide,&s.receipt()).unwrap(),s);
        assert!(Query::new(3.into(),1.into(),3.into(),Int::one()<<4096usize).is_err());
        assert_eq!(wide.fixed_width_handoff(1,1),Err(Error::Scope));
    }
    #[test]
    fn original_search_and_query_only_handoff(){
        let mut e=Engine::new();
        let s=e.search(&q(3,1,3,10000000),&Int::from(3),64,4).unwrap().unwrap();
        assert_eq!(s.query().hi(),&Int::from(6291459));
        assert_eq!(s.receipt().count,Int::from(52782));
        assert_eq!(s.query().fixed_width_handoff(3,10000).unwrap(),[3,1,3,6291459,3,10000]);
        assert_eq!(s.query().fixed_width_handoff(0,10000),Err(Error::Budget));
        assert_eq!(s.query().fixed_width_handoff(3,1000001),Err(Error::Budget));
        assert_eq!(e.search(&q(3,1,3,4),&Int::one(),64,4).unwrap(),None);
    }

    #[test]
    #[ignore = "local matched-work timing; use --ignored --nocapture"]
    fn matched_fold_benchmark(){
        use std::{hint::black_box,time::Instant};
        let mut e=Engine::new();
        let cuts=[3,1000,100000,3145731,6291459];
        let leaves=cuts.windows(2).map(|w|e.equal_grid(&q(3,1,w[0],w[1]),4).unwrap()).collect::<Vec<_>>();
        let expected=q(3,1,3,6291459);
        let sample=compose_chain(&expected,leaves.clone()).unwrap();
        let points=sample.receipt().points;
        // Same warm engine and same full partition. Neither path performs
        // final independent acceptance within the timed interval.
        assert_eq!(e.certify(&expected,points.clone()).unwrap(),sample);
        let before=e.work();
        let repetitions=128u64;
        let start=Instant::now();
        for _ in 0..repetitions {
            let result=compose_chain(black_box(&expected),black_box(leaves.clone())).unwrap();
            assert_eq!(black_box(result),sample);
        }
        let fold=start.elapsed();
        assert_eq!(e.work(),before);
        let start=Instant::now();
        for _ in 0..repetitions {
            let result=e.certify(black_box(&expected),black_box(points.clone())).unwrap();
            assert_eq!(black_box(result),sample);
        }
        let replay=start.elapsed();
        let after=e.work();
        assert_eq!(after.rectangles-before.rectangles,repetitions*sample.pieces() as u64);
        println!("matched warm sections={} repetitions={repetitions} fold_ns={} replay_ns={} replay_rectangles={} fold_rectangles=0",
            sample.pieces(),fold.as_nanos(),replay.as_nanos(),after.rectangles-before.rectangles);
    }
}
