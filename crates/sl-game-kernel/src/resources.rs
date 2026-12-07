//! Auditable allocation-payload reservation ledger for a single owner.
//! Charges named payloads, not allocator metadata, RSS or GPU residency.
//! Addresses identify LIVE allocations only; remove the final reference before
//! dropping the allocation. No identity survives retirement.
use std::collections::BTreeMap;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Allocation{pub address:usize,pub bytes:usize}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Usage{pub local:usize,pub shared:usize,pub reserved:usize,pub peak:usize}
impl Usage{pub fn total(self)->usize{self.local.saturating_add(self.shared).saturating_add(self.reserved)}}
#[derive(Debug)]
pub struct Ledger{cap:usize,usage:Usage,owners:BTreeMap<usize,(usize,usize)>}
impl Ledger{
    pub fn new(cap:usize,reserved:usize)->Result<Self,&'static str>{
        if reserved>cap{return Err("external reservation exceeds payload cap");}
        Ok(Self{cap,usage:Usage{reserved,peak:reserved,..Usage::default()},owners:BTreeMap::new()})
    }
    pub fn cap(&self)->usize{self.cap}
    pub fn usage(&self)->Usage{self.usage}
    pub fn shared_objects(&self)->usize{self.owners.len()}
    pub fn same_live(&self,other:&Self)->bool{
        self.cap==other.cap&&self.usage.local==other.usage.local&&self.usage.shared==other.usage.shared&&
            self.usage.reserved==other.usage.reserved&&self.owners==other.owners
    }
    // Inventories must be unique by address, and sizes immutable during
    // ownership. Canonicalize before admission; reject conflicting sizes.
    pub fn canonical(mut a:Vec<Allocation>)->Result<Vec<Allocation>,&'static str>{
        a.sort_unstable_by_key(|p|p.address);
        if a.windows(2).any(|w|w[0].address==w[1].address&&w[0].bytes!=w[1].bytes){
            return Err("conflicting allocation sizes");
        }
        a.dedup_by_key(|p|p.address);Ok(a)
    }
    pub fn can_add(&self,local:usize,a:&[Allocation])->bool{
        let mut total=match self.usage.total().checked_add(local){Some(t)=>t,None=>return false};
        let mut previous=None;
        for p in a{
            if previous.is_some_and(|x|x>=p.address){return false;}previous=Some(p.address);
            match self.owners.get(&p.address){
                Some((bytes,refs))=>if *bytes!=p.bytes||*refs==usize::MAX{return false;},
                None=>{total=match total.checked_add(p.bytes){Some(t)=>t,None=>return false};}
            }
        }
        total<=self.cap
    }
    pub fn add(&mut self,local:usize,a:&[Allocation])->Result<(),&'static str>{
        if !self.can_add(local,a){return Err("payload admission refused");}
        self.usage.local+=local;
        for p in a{
            let e=self.owners.entry(p.address).or_insert((p.bytes,0));
            if e.1==0{self.usage.shared+=p.bytes;}e.1+=1;
        }
        self.usage.peak=self.usage.peak.max(self.usage.total());Ok(())
    }
    pub fn remove(&mut self,local:usize,a:&[Allocation]){
        self.usage.local=self.usage.local.checked_sub(local).expect("local retirement");
        for p in a{
            let e=self.owners.get_mut(&p.address).expect("registered owner");
            assert_eq!(e.0,p.bytes);e.1-=1;
            if e.1==0{self.usage.shared-=p.bytes;self.owners.remove(&p.address);}
        }
    }
    /// Reservation for declared sibling consumers (e.g. renderer). No
    /// claim that a consumer actually allocated or enforced these bytes.
    pub fn set_reserved(&mut self,n:usize)->Result<(),&'static str>{
        let used=self.usage.local.checked_add(self.usage.shared).ok_or("overflow")?;
        if n>self.cap-used{return Err("reservation exceeds cap");}
        self.usage.reserved=n;self.usage.peak=self.usage.peak.max(self.usage.total());Ok(())
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn shared_ownership_and_atomic_refusal(){
        let a=Allocation{address:1,bytes:40};let b=Allocation{address:2,bytes:30};
        let mut l=Ledger::new(100,10).unwrap();
        l.add(5,&[a]).unwrap();l.add(5,&[a,b]).unwrap();
        assert_eq!(l.usage().total(),90);let old=l.usage();
        assert!(l.add(11,&[]).is_err());assert_eq!(l.usage(),old);
        assert!(l.set_reserved(21).is_err());assert_eq!(l.usage(),old);
        l.remove(5,&[a]);assert_eq!(l.usage().shared,70);
        l.remove(5,&[a,b]);assert_eq!(l.usage().total(),10);
        l.add(5,&[Allocation{address:1,bytes:20}]).unwrap();
        assert_eq!(l.shared_objects(),1);assert_eq!(l.usage().peak,90);
    }
    #[test]fn inventory_canonical_and_overflow_refusals(){
        let a=Allocation{address:2,bytes:5};
        assert_eq!(Ledger::canonical(vec![a,a]).unwrap(),vec![a]);
        assert!(Ledger::canonical(vec![a,Allocation{address:2,bytes:6}]).is_err());
        let mut l=Ledger::new(usize::MAX,1).unwrap();
        assert!(l.add(usize::MAX,&[]).is_err());
        assert!(l.add(0,&[a,a]).is_err());
    }
}
