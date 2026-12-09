//! EP3 weighted interval source, with the exact local power potential weld.
//! Reference: dashi_agda scripts/reference/grh_ep_weighted_interval.py.
//! Proof owner: GRHEPLocalPowerBudgetExact.powerBudget_potential/glue.
//! Numerical planning only; no prime certificate, or kernel acceptance.
use super::{Int,Rat,Error,Engine,ri,rr,int,floor,isqrt,root_upper,phi_bounds,MAX_BITS,CACHE_MAX};
use num_integer::Integer;
use num_traits::{One,Zero};
use std::collections::BTreeMap;

pub const SOURCE: &str = "EP:arXiv:2003.01925v4:Theorem3:interval-weighted";

/// EP3 permits lo < q, unlike EP1. Do not loosen the EP1 query type.
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Query { q:Int,a:Int,lo:Int,hi:Int }
impl Query {
    pub fn new(q:Int,a:Int,lo:Int,hi:Int)->Result<Self,Error>{
        if q<Int::from(3)||lo<Int::from(2)||lo>=hi||
            q.bits()>MAX_BITS||hi.bits()>MAX_BITS||a.bits()>MAX_BITS{
            return Err(Error::Scope);
        }
        let a=a.mod_floor(&q);
        if a.gcd(&q)!=Int::one(){return Err(Error::Scope);}
        Ok(Self{q,a,lo,hi})
    }
    pub fn modulus(&self)->&Int{&self.q}
    pub fn residue(&self)->&Int{&self.a}
    pub fn lo(&self)->&Int{&self.lo}
    pub fn hi(&self)->&Int{&self.hi}
}

/// External numerical interchange, not an admitted section.
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Receipt {
    pub source:String,
    pub query:Query,
    pub weighted_lower:Rat,
    pub power_budget:Rat,
    pub lower:Rat,
    pub count:Int,
}
impl Receipt {
    /// Only canonical source-tagged receipts may be serialized by this API.
    pub fn json(&self)->Result<String,Error>{
        if self.source!=SOURCE || !canonical(&self.weighted_lower) ||
            !canonical(&self.power_budget) || !canonical(&self.lower) ||
            self.count<Int::zero() || self.power_budget<Rat::zero(){
            return Err(Error::ReceiptMismatch);
        }
        let pair=|v:&Rat|format!("[{},{}]",v.numer(),v.denom());
        Ok(format!(concat!("{{\"source\":\"{}\",\"q\":{},\"a\":{},\"lo\":{},\"hi\":{},",
            "\"weighted_lower\":{},\"power_budget\":{},\"lower\":{},\"count\":{}}}"),
            SOURCE,self.query.q,self.query.a,self.query.lo,self.query.hi,
            pair(&self.weighted_lower),pair(&self.power_budget),pair(&self.lower),self.count))
    }
}
fn canonical(v:&Rat)->bool{
    v.denom()>&Int::zero() && v.numer().gcd(v.denom())==Int::one()
}

/// Floor k-th root of positive n. Exact bracket by integer binary search.
fn iroot(n:&Int,k:u32)->Int{
    debug_assert!(n>=&Int::one() && k>=2);
    if k==2{return isqrt(n);}
    if u64::from(k)>=n.bits(){return Int::one();}
    let mut l=Int::one();
    let mut h=Int::one()<<((n.bits() as usize+k as usize-1)/k as usize);
    while &h-&l>Int::one(){
        let m=(&l+&h)>>1usize;
        if m.pow(k)<=*n{l=m;}else{h=m;}
    }
    l
}

/// P(x)=sum_{k=2}^{floor(log2 x)} (floor(x^(1/k))-1)/k.
/// All omitted terms are zero: roots above this cutoff are one.
fn root_potential(x:&Int)->Rat{
    let mut p=Rat::zero();
    for k in 2..x.bits() as u32{
        p+=Rat::new(iroot(x,k)-Int::one(),Int::from(k));
    }
    p
}

/// Intermediate exact readout. This is not an independently admissible
/// section: it lacks the query and endpoint seam identity.
#[derive(Clone,Debug,PartialEq,Eq)]
struct Ledger {
    numerator:Rat,powers:Rat,hi_logs:(Rat,Rat),
}
impl Ledger {
    fn margin(&self)->Rat {
        let log=if self.numerator>=Rat::zero(){&self.hi_logs.1}else{&self.hi_logs.0};
        &self.numerator/log-&self.powers
    }
    // The lower path of the commuting square is a diagnostic, not a
    // second public admission path. Its seam is supplied by actual sections.
    #[cfg(test)]
    fn corrected_merge(&self,right:&Self,seam:&Rat)->Self{
        Self{numerator:&self.numerator+&right.numerator+ri(2)*seam,
            powers:&self.powers+&right.powers,hi_logs:right.hi_logs.clone()}
    }
}

/// The full retained carrier. The weighted numerator and power residual
/// are never rounded or divided by a child's log before composition.
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Section {
    query:Query,main:Rat,left_cap:Rat,right_cap:Rat,
    left_power:Rat,right_power:Rat,hi_logs:(Rat,Rat),
}
impl Section {
    pub fn query(&self)->&Query{&self.query}
    fn ledger(&self)->Ledger{
        Ledger{numerator:&self.main-&self.left_cap-&self.right_cap,
            powers:&self.right_power-&self.left_power,hi_logs:self.hi_logs.clone()}
    }
    pub fn receipt(&self)->Receipt{
        let ledger=self.ledger();
        let lower=ledger.margin();
        let count=(floor(&lower)+Int::one()).max(Int::zero());
        Receipt{source:SOURCE.into(),query:self.query.clone(),
            weighted_lower:ledger.numerator,power_budget:ledger.powers,lower,count}
    }
    pub fn compose(&self,right:&Self)->Result<Self,Error>{
        if self.query.q!=right.query.q || self.query.a!=right.query.a ||
            self.query.hi!=right.query.lo || self.right_cap!=right.left_cap ||
            self.right_power!=right.left_power{return Err(Error::SeamMismatch);}
        Ok(Self{query:Query{q:self.query.q.clone(),a:self.query.a.clone(),
            lo:self.query.lo.clone(),hi:right.query.hi.clone()},
            main:&self.main+&right.main,left_cap:self.left_cap.clone(),
            right_cap:right.right_cap.clone(),left_power:self.left_power.clone(),
            right_power:right.right_power.clone(),hi_logs:right.hi_logs.clone()})
    }
}

pub fn compose_chain(expected:&Query,sections:Vec<Section>)->Result<Section,Error>{
    let mut it=sections.into_iter();
    let first=it.next().ok_or(Error::EmptyChain)?;
    let result=it.try_fold(first,|a,b|a.compose(&b))?;
    if result.query()!=expected{return Err(Error::QueryMismatch);}
    Ok(result)
}

#[derive(Default,Debug,Clone,Copy,PartialEq,Eq)]
pub struct Work{pub power_misses:u64,pub endpoint_misses:u64,pub log_misses:u64}
pub struct WeightedEngine{
    arithmetic:Engine,
    powers:BTreeMap<Int,Rat>,
    caps:BTreeMap<(Int,Int),Rat>,
    remainder:BTreeMap<Int,Rat>,
    work:Work,
}
impl Default for WeightedEngine{fn default()->Self{Self::new()}}
impl WeightedEngine{
    pub fn new()->Self{
        Self{arithmetic:Engine::new(),powers:BTreeMap::new(),caps:BTreeMap::new(),
            remainder:BTreeMap::new(),work:Work::default()}
    }
    pub fn work(&self)->Work{
        Work{log_misses:self.arithmetic.work().log_misses,..self.work}
    }
    fn potential(&mut self,x:&Int)->Rat{
        if let Some(v)=self.powers.get(x){return v.clone();}
        let v=root_potential(x);
        self.work.power_misses+=1;
        if self.powers.len()>=CACHE_MAX{self.powers.clear();}
        self.powers.insert(x.clone(),v.clone());v
    }
    fn r1(&mut self,q:&Int)->Result<Rat,Error>{
        if let Some(v)=self.remainder.get(q){return Ok(v.clone());}
        let (_,Q)=self.arithmetic.log(int(q))?;
        let v=if q<&Int::from(400000){
            let x=root_upper(q,false);
            rr(14,1000)*&x*&Q+rr(34,1000)*x+rr(3679,1000)*&Q+rr(263886,1000)
        }else if q<&Int::from(10).pow(29){
            rr(1858,1000)*&Q*&Q+rr(3679,1000)*&Q+rr(104626,1000)
        }else{
            let (_,v)=self.arithmetic.log(Q.clone())?;
            (rr(297,1000)*v+rr(603,1000))*&Q*&Q+rr(3679,1000)*&Q+rr(104626,1000)
        };
        if self.remainder.len()>=CACHE_MAX{self.remainder.clear();}
        self.remainder.insert(q.clone(),v.clone());Ok(v)
    }
    fn cap(&mut self,q:&Int,x:&Int)->Result<Rat,Error>{
        let key=(q.clone(),x.clone());
        if let Some(v)=self.caps.get(&key){return Ok(v.clone());}
        let (pl,_)=phi_bounds(q);
        let (_,Q)=self.arithmetic.log(int(q))?;
        let (l,L)=self.arithmetic.log(int(x))?;
        if l<=Rat::zero(){return Err(Error::LogDomain);}
        let X=root_upper(x,false);
        let pi=rr(3141592653589793,1000000000000000);
        let t1=(Rat::new(Int::one(),Int::from(8)*pl)+rr(1,6))/pi*&X*&L*&L;
        let t2=(rr(184,1000)*&Q+rr(8250,1000))*&X*&L;
        let t3=(rr(5314,1000)*&Q+rr(124318,1000))*&X;
        let t4=(rr(5048,1000)*&Q*&Q+rr(109573,1000)*&Q+rr(725316,1000))*&X/l;
        let t5=(rr(2015,1000)*&Q+rr(1,2))*&L;
        let v=t1+t2+t3+t4+t5+self.r1(q)?;
        self.work.endpoint_misses+=1;
        if self.caps.len()>=CACHE_MAX{self.caps.clear();}
        self.caps.insert(key,v.clone());Ok(v)
    }
    pub fn certify(&mut self,query:&Query)->Result<Section,Error>{
        let (_,pu)=phi_bounds(query.modulus());
        let main=Rat::new(query.hi()-query.lo(),pu);
        let left_cap=self.cap(query.modulus(),query.lo())?;
        let right_cap=self.cap(query.modulus(),query.hi())?;
        let left_power=self.potential(query.lo());
        let right_power=self.potential(query.hi());
        let hi_logs=self.arithmetic.log(int(query.hi()))?;
        Ok(Section{query:query.clone(),main,left_cap,right_cap,left_power,right_power,hi_logs})
    }
    pub fn admit(&mut self,expected:&Query,receipt:&Receipt)->Result<Section,Error>{
        if &receipt.query!=expected{return Err(Error::QueryMismatch);}
        if receipt.source!=SOURCE || !canonical(&receipt.weighted_lower) ||
            !canonical(&receipt.power_budget)||!canonical(&receipt.lower)||
            receipt.count<Int::zero(){return Err(Error::ReceiptMismatch);}
        let s=self.certify(expected)?;
        if s.receipt()!=*receipt{return Err(Error::ReceiptMismatch);}
        Ok(s)
    }
    pub fn search(&mut self,scope:&Query,min_count:&Int,attempts:usize)->Result<Option<Section>,Error>{
        if min_count<=&Int::zero() || !(1..=64).contains(&attempts){return Err(Error::Budget);}
        let width=scope.hi()-scope.lo();
        let mut span=scope.modulus().clone().min(width.clone());
        for _ in 0..attempts{
            let q=Query::new(scope.q.clone(),scope.a.clone(),scope.lo.clone(),scope.lo()+&span)?;
            let s=self.certify(&q)?;
            if &s.receipt().count>=min_count{return Ok(Some(s));}
            if span==width{break;}
            span=(span*Int::from(2)).min(width.clone());
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn q(q:i64,a:i64,l:i64,h:i64)->Query{
        Query::new(q.into(),a.into(),l.into(),h.into()).unwrap()
    }
    #[test]
    fn indexed_ledger_square_fresh_sign_and_endpoint(){
        let mut e=WeightedEngine::new();
        for (modulus,residue,lo,mid,hi) in [
            (3,1,3,393219,786435),(3,1,2,3,4),(49,2,2,63,1000),
            (7,-4,100,100000,100000000),(4097,1,4097,1000000,10000000000),
        ]{
            let a=e.certify(&q(modulus,residue,lo,mid)).unwrap();
            let b=e.certify(&q(modulus,residue,mid,hi)).unwrap();
            let before=e.work();
            let glued=a.compose(&b).unwrap();
            let fine=a.ledger().corrected_merge(&b.ledger(),&a.right_cap);
            assert_eq!(glued.ledger(),fine);
            assert_eq!(glued.receipt().lower,fine.margin());
            assert_eq!(glued.ledger().hi_logs,b.ledger().hi_logs);
            assert_eq!(before,e.work());
            let direct=e.certify(glued.query()).unwrap();
            assert_eq!(glued,direct);
            if hi==786435{
                assert!(a.ledger().numerator<Rat::zero() && b.ledger().numerator<Rat::zero());
                assert!(fine.numerator>Rat::zero());
                assert_eq!(a.receipt().count+b.receipt().count,Int::zero());
                assert_eq!(glued.receipt().count,Int::from(7345));
                // Applying either child log to the merged positive numerator
                // is incorrect if that endpoint differs from the final one.
                assert_ne!(&fine.numerator/&a.hi_logs.1-&fine.powers,fine.margin());
                assert_ne!(&fine.numerator/&b.hi_logs.0-&fine.powers,fine.margin());
            }
        }
    }
    #[test]
    fn root_potential_and_direct_brackets(){
        for x in 2..=512{
            let n=Int::from(x);
            for k in 2..12{
                let r=iroot(&n,k);
                assert!(r.pow(k)<=n && (&r+Int::one()).pow(k)>n);
            }
        }
        for (l,m,h) in [(2,3,4),(3,7,64),(7,127,1024),(63,64,65),(49,121,343)]{
            let (l,m,h)=(Int::from(l),Int::from(m),Int::from(h));
            let direct=|a:&Int,b:&Int|->Rat{
                (2..b.bits() as u32).map(|k|Rat::new(iroot(b,k)-iroot(a,k),Int::from(k))).sum()
            };
            assert_eq!(root_potential(&h)-root_potential(&l),direct(&l,&h));
            assert_eq!(direct(&l,&h),direct(&l,&m)+direct(&m,&h));
        }
    }
    #[test]
    fn exact_reopen_and_fold(){
        let mut e=WeightedEngine::new();
        let a=e.certify(&q(49,2,2,63)).unwrap();
        let b=e.certify(&q(49,2,63,1000)).unwrap();
        let c=e.certify(&q(49,2,1000,10000000000)).unwrap();
        let before=e.work();
        let s=a.compose(&b).unwrap().compose(&c).unwrap();
        assert_eq!(s,a.compose(&b.compose(&c).unwrap()).unwrap());
        assert_eq!(s,compose_chain(&q(49,2,2,10000000000),vec![a.clone(),b.clone(),c]).unwrap());
        assert_eq!(before,e.work());
        assert_eq!(s,e.admit(s.query(),&s.receipt()).unwrap());
        assert!(s.receipt().count>Int::zero());
        assert_eq!(a.receipt().count,Int::zero());
        assert!(a.receipt().weighted_lower<Rat::zero());
        assert_eq!(b.compose(&a),Err(Error::SeamMismatch));
        let mut bad=a.receipt();bad.power_budget+=ri(1);
        assert_eq!(e.admit(a.query(),&bad),Err(Error::ReceiptMismatch));
        assert!(super::super::Query::new(49.into(),2.into(),2.into(),63.into()).is_err());
    }
    #[test]
    fn search_refusal_and_branches(){
        let mut e=WeightedEngine::new();
        assert!(e.search(&q(3,1,2,3),&Int::one(),64).unwrap().is_none());
        assert!(e.search(&q(49,2,2,10000000000),&Int::from(3),64).unwrap().is_some());
        for m in [Int::from(399999),Int::from(400000),
            Int::from(10).pow(29)-Int::one(),Int::from(10).pow(29)]{
            let query=Query::new(m,Int::one(),2.into(),64.into()).unwrap();
            assert!(e.certify(&query).is_ok());
        }
    }
}
