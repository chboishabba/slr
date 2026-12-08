//! Incremental union accounting over immutable allocation incidence.
//! Roots represent actual resident owners. A newly reached allocation owns
//! its child references once, regardless of the number of incoming references.
//! Producers must expose a finite acyclic graph of stable live allocations.
//! Address identity is not persisted or used as semantic game identity.
use crate::resources::{Allocation,Usage};
use std::collections::{BTreeMap,BTreeSet};
pub trait ResourceNode {
    fn allocation(&self)->Allocation;
    fn children<'a>(&'a self,out:&mut Vec<&'a dyn ResourceNode>);
}
#[derive(Debug,PartialEq,Eq)]
struct Entry{bytes:usize,refs:usize,children:Vec<usize>}
#[derive(Default)]
pub struct Plan{new:BTreeMap<usize,Entry>,inc:BTreeMap<usize,usize>,bytes:usize,pub visited:usize}
impl Plan{pub fn marginal(&self)->usize{self.bytes}}
pub struct GraphLedger{cap:usize,usage:Usage,entries:BTreeMap<usize,Entry>,scratch:usize,scratch_active:bool}
impl GraphLedger{
    pub fn new(cap:usize,reserved:usize)->Result<Self,&'static str>{
        if reserved>cap{return Err("reservation exceeds cap");}
        Ok(Self{cap,usage:Usage{reserved,peak:reserved,..Usage::default()},entries:BTreeMap::new(),scratch:0,scratch_active:false})
    }
    pub fn cap(&self)->usize{self.cap}
    pub(crate) fn set_cap(&mut self,cap:usize)->Result<(),&'static str>{
        if self.usage.total().checked_add(self.scratch).map_or(true,|x|x>cap){
            return Err("new payload cap below live admission");
        }
        self.cap=cap;Ok(())
    }
    pub fn usage(&self)->Usage{self.usage}
    pub fn scratch(&self)->usize{self.scratch}
    pub fn objects(&self)->usize{self.entries.len()}
    fn fits(&self,local:usize,shared:usize)->bool{
        self.usage.total().checked_add(self.scratch).and_then(|n|n.checked_add(local))
            .and_then(|n|n.checked_add(shared)).is_some_and(|n|n<=self.cap)
    }
    fn peak(&mut self){self.usage.peak=self.usage.peak.max(self.usage.total()+self.scratch);}
    pub fn set_reserved(&mut self,n:usize)->Result<(),&'static str>{
        if self.usage.local.checked_add(self.usage.shared).and_then(|x|x.checked_add(self.scratch))
            .and_then(|x|x.checked_add(n)).map_or(true,|x|x>self.cap){return Err("reservation exceeds cap");}
        self.usage.reserved=n;self.peak();Ok(())
    }
    pub fn begin_scratch(&mut self,n:usize)->Result<(),&'static str>{
        if self.scratch_active||!self.fits(n,0){return Err("scratch admission refused");}
        self.scratch=n;self.scratch_active=true;self.peak();Ok(())
    }
    pub fn end_scratch(&mut self){self.scratch=0;self.scratch_active=false;}
    /// A dry run visits outgoing edges only on first reach. A plan is valid
    /// only against the unchanged ledger from which it was produced.
    pub fn plan(&self,roots:&[&dyn ResourceNode])->Result<Plan,&'static str>{
        enum Event<'a>{Enter(&'a dyn ResourceNode),Exit(usize)}
        let mut p=Plan::default();let mut pending:Vec<_>=roots.iter().map(|r|Event::Enter(*r)).collect();
        let mut active=BTreeSet::new();
        while let Some(event)=pending.pop(){
            let node=match event{Event::Enter(n)=>n,Event::Exit(a)=>{active.remove(&a);continue;}};
            p.visited+=1;let a=node.allocation();
            if active.contains(&a.address){return Err("cyclic allocation incidence");}
            if let Some(e)=self.entries.get(&a.address){
                if e.bytes!=a.bytes{return Err("allocation size changed");}
                let n=p.inc.entry(a.address).or_default();
                *n=n.checked_add(1).ok_or("reference overflow")?;
                e.refs.checked_add(*n).ok_or("reference overflow")?;
            }else if let Some(e)=p.new.get_mut(&a.address){
                if e.bytes!=a.bytes{return Err("allocation size conflict");}
                e.refs=e.refs.checked_add(1).ok_or("reference overflow")?;
            }else{
                let mut children=vec![];node.children(&mut children);
                let ids=children.iter().map(|c|c.allocation().address).collect();
                p.bytes=p.bytes.checked_add(a.bytes).ok_or("payload overflow")?;
                p.new.insert(a.address,Entry{bytes:a.bytes,refs:1,children:ids});
                active.insert(a.address);pending.push(Event::Exit(a.address));
                pending.extend(children.into_iter().map(Event::Enter));
            }
        }
        Ok(p)
    }
    pub fn can_commit(&self,local:usize,p:&Plan)->bool{self.fits(local,p.bytes)}
    /// Replan internally so stale plans cannot be committed after collection.
    pub fn add(&mut self,local:usize,roots:&[&dyn ResourceNode])->Result<usize,&'static str>{
        let p=self.plan(roots)?;
        if !self.can_commit(local,&p){return Err("payload admission refused");}
        self.usage.local+=local;self.usage.shared+=p.bytes;
        for (a,n) in p.inc{self.entries.get_mut(&a).unwrap().refs+=n;}
        self.entries.extend(p.new);self.peak();Ok(p.visited)
    }
    pub fn remove(&mut self,local:usize,roots:&[usize])->usize{
        self.usage.local=self.usage.local.checked_sub(local).expect("local retirement");
        let mut pending=roots.to_vec();let mut visited=0;
        while let Some(a)=pending.pop(){
            visited+=1;let e=self.entries.get_mut(&a).expect("live reference");e.refs-=1;
            if e.refs==0{
                let e=self.entries.remove(&a).unwrap();self.usage.shared-=e.bytes;
                pending.extend(e.children);
            }
        }
        visited
    }
    /// Independent root + edge incidence accounting. No call to plan/add;
    /// reject cycles, missing children, unreachable entries and wrong refs.
    pub fn audit_roots(&self,roots:impl IntoIterator<Item=usize>)->Result<(),&'static str>{
        let mut counts:BTreeMap<usize,usize>=self.entries.keys().map(|&a|(a,0)).collect();
        let mut indegree=counts.clone();let mut reachable=BTreeSet::new();let mut pending=vec![];
        for a in roots{
            *counts.get_mut(&a).ok_or("unregistered root")?+=1;pending.push(a);
        }
        let mut sum=0usize;
        for e in self.entries.values(){
            sum=sum.checked_add(e.bytes).ok_or("audit overflow")?;
            for &a in &e.children{
                *counts.get_mut(&a).ok_or("unregistered child")?+=1;
                *indegree.get_mut(&a).ok_or("unregistered child")?+=1;
            }
        }
        while let Some(a)=pending.pop(){if reachable.insert(a){pending.extend(self.entries[&a].children.iter().copied());}}
        if reachable.len()!=self.entries.len(){return Err("unreachable allocation");}
        if sum!=self.usage.shared||self.entries.iter().any(|(a,e)|counts[a]!=e.refs||e.refs==0){return Err("incidence count mismatch");}
        let mut ready:Vec<_>=indegree.iter().filter_map(|(&a,&n)|(n==0).then_some(a)).collect();
        let mut retired=0usize;
        while let Some(a)=ready.pop(){
            retired+=1;
            for child in &self.entries[&a].children{
                let n=indegree.get_mut(child).unwrap();*n-=1;if *n==0{ready.push(*child);}
            }
        }
        if retired!=self.entries.len(){return Err("cyclic allocation incidence");}Ok(())
    }
    pub fn same_live(&self,b:&Self)->bool{
        self.cap==b.cap&&self.usage.local==b.usage.local&&self.usage.shared==b.usage.shared&&
        self.usage.reserved==b.usage.reserved&&self.entries==b.entries
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    struct N{bytes:usize,children:Vec<std::sync::Arc<N>>}
    impl ResourceNode for N{
        fn allocation(&self)->Allocation{Allocation{address:self as *const Self as usize,bytes:self.bytes}}
        fn children<'a>(&'a self,out:&mut Vec<&'a dyn ResourceNode>){out.extend(self.children.iter().map(|x|x.as_ref() as &dyn ResourceNode));}
    }
    #[test]fn shared_subtree_and_final_retirement(){
        use std::sync::Arc;
        let leaf=Arc::new(N{bytes:20,children:vec![]});
        let a=Arc::new(N{bytes:10,children:vec![leaf.clone()]});
        let b=N{bytes:10,children:vec![a.clone(),leaf.clone()]};
        let mut l=GraphLedger::new(100,5).unwrap();
        assert_eq!(l.add(2,&[a.as_ref()]).unwrap(),2);
        assert_eq!(l.plan(&[&b]).unwrap().marginal(),10);
        assert_eq!(l.add(2,&[&b]).unwrap(),3);
        assert_eq!(l.usage().shared,40);
        l.audit_roots([a.allocation().address,b.allocation().address]).unwrap();
        assert!(l.audit_roots([a.allocation().address]).is_err());
        l.remove(2,&[a.allocation().address]);assert_eq!(l.usage().shared,40);l.audit_roots([b.allocation().address]).unwrap();
        l.remove(2,&[b.allocation().address]);assert_eq!(l.usage().shared,0);assert_eq!(l.objects(),0);
    }
    #[test]fn cyclic_producer_refused_without_admission(){
        struct Cycle;
        impl ResourceNode for Cycle{
            fn allocation(&self)->Allocation{Allocation{address:1,bytes:8}}
            fn children<'a>(&'a self,out:&mut Vec<&'a dyn ResourceNode>){out.push(self);}
        }
        let mut l=GraphLedger::new(100,0).unwrap();
        assert!(l.add(0,&[&Cycle]).is_err());assert_eq!(l.objects(),0);
        l.begin_scratch(0).unwrap();assert!(l.begin_scratch(0).is_err());l.end_scratch();
        l.audit_roots([]).unwrap();
    }
    #[test]fn scratch_refusal_and_release(){
        let a=N{bytes:40,children:vec![]};let mut l=GraphLedger::new(100,10).unwrap();
        l.begin_scratch(55).unwrap();assert!(l.add(0,&[&a]).is_err());assert_eq!(l.objects(),0);
        l.end_scratch();l.add(0,&[&a]).unwrap();assert_eq!(l.usage().shared,40);
        assert!(l.begin_scratch(51).is_err());assert_eq!(l.scratch(),0);
        assert!(l.usage().peak<=100);
    }
}
