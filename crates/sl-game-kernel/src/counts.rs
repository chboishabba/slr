//! Persistent exact repetition-count dictionary.
//! AVL path copying shares untouched subtrees. Hash is a cached commutative digest, never authoritative identity.
//! Equality still compares ordered entries exactly on digest match.
use crate::history::PositionKey;
use std::{cmp::Ordering,hash::{Hash,Hasher},sync::Arc};
type Link=Option<Arc<Node>>;
#[derive(Debug)]
struct Node{key:PositionKey,count:u32,left:Link,right:Link,height:u16,len:usize,digest:u64,max_count:u32}
fn h(t:&Link)->u16{t.as_ref().map_or(0,|n|n.height)}
fn len(t:&Link)->usize{t.as_ref().map_or(0,|n|n.len)}
fn digest(t:&Link)->u64{t.as_ref().map_or(0,|n|n.digest)}
fn entry_digest(key:&PositionKey,count:u32)->u64{
    let mut h=std::collections::hash_map::DefaultHasher::new();key.hash(&mut h);count.hash(&mut h);h.finish()
}
fn max_count(t:&Link)->u32{t.as_ref().map_or(0,|n|n.max_count)}
fn make(key:PositionKey,count:u32,left:Link,right:Link)->Arc<Node>{
    let max_count=count.max(max_count(&left)).max(max_count(&right));
    let digest=entry_digest(&key,count)^digest(&left)^digest(&right);
    Arc::new(Node{key,count,digest,max_count,height:1+h(&left).max(h(&right)),
        len:1+len(&left)+len(&right),left,right})
}
fn balanced(key:PositionKey,count:u32,left:Link,right:Link)->Arc<Node>{
    if h(&left)>h(&right)+1{
        let l=left.as_ref().unwrap();
        if h(&l.left)>=h(&l.right){
            return make(l.key.clone(),l.count,l.left.clone(),
                Some(make(key,count,l.right.clone(),right)));
        }
        let m=l.right.as_ref().unwrap();
        return make(m.key.clone(),m.count,
            Some(make(l.key.clone(),l.count,l.left.clone(),m.left.clone())),
            Some(make(key,count,m.right.clone(),right)));
    }
    if h(&right)>h(&left)+1{
        let r=right.as_ref().unwrap();
        if h(&r.right)>=h(&r.left){
            return make(r.key.clone(),r.count,
                Some(make(key,count,left,r.left.clone())),r.right.clone());
        }
        let m=r.left.as_ref().unwrap();
        return make(m.key.clone(),m.count,
            Some(make(key,count,left,m.left.clone())),
            Some(make(r.key.clone(),r.count,m.right.clone(),r.right.clone())));
    }
    make(key,count,left,right)
}
fn increment(t:&Link,key:&PositionKey)->Arc<Node>{
    let Some(n)=t else{return make(key.clone(),1,None,None);};
    match key.cmp(&n.key){
        Ordering::Less=>balanced(n.key.clone(),n.count,Some(increment(&n.left,key)),n.right.clone()),
        Ordering::Greater=>balanced(n.key.clone(),n.count,n.left.clone(),Some(increment(&n.right,key))),
        Ordering::Equal=>make(n.key.clone(),n.count.checked_add(1).expect("count overflow"),
            n.left.clone(),n.right.clone()),
    }
}
#[derive(Clone,Default,Debug)]
pub(crate) struct Counts(Link);
impl crate::resource_graph::ResourceNode for Node{
    fn allocation(&self)->crate::resources::Allocation{
        crate::resources::Allocation{address:self as *const Self as usize,bytes:std::mem::size_of::<Self>()}
    }
    fn children<'a>(&'a self,out:&mut Vec<&'a dyn crate::resource_graph::ResourceNode>){
        if let Some(n)=&self.left{out.push(n.as_ref());}
        if let Some(n)=&self.right{out.push(n.as_ref());}
    }
}
impl Counts{
    pub(crate) fn increment(&self,key:&PositionKey)->Self{Self(Some(increment(&self.0,key)))}
    pub(crate) fn has_repeat(&self)->bool{max_count(&self.0)>=2}
    pub(crate) fn get(&self,key:&PositionKey)->u32{
        let mut t=self.0.as_deref();
        while let Some(n)=t{match key.cmp(&n.key){
            Ordering::Less=>t=n.left.as_deref(),Ordering::Greater=>t=n.right.as_deref(),
            Ordering::Equal=>return n.count,
        }}
        0
    }
    pub(crate) fn resource_roots<'a>(&'a self,out:&mut Vec<&'a dyn crate::resource_graph::ResourceNode>){
        if let Some(n)=&self.0{out.push(n.as_ref());}
    }
    pub(crate) fn allocations(&self,out:&mut Vec<crate::resources::Allocation>){
        fn visit(t:&Link,out:&mut Vec<crate::resources::Allocation>){
            if let Some(n)=t{
                out.push(crate::resources::Allocation{address:Arc::as_ptr(n) as usize,bytes:std::mem::size_of::<Node>()});
                visit(&n.left,out);visit(&n.right,out);
            }
        }
        visit(&self.0,out);
    }
    pub(crate) fn entries(&self)->impl Iterator<Item=(&PositionKey,u32)>{
        let mut stack=vec![];let mut t=self.0.as_deref();
        std::iter::from_fn(move||{
            while let Some(n)=t{stack.push(n);t=n.left.as_deref();}
            let n=stack.pop()?;t=n.right.as_deref();Some((&n.key,n.count))
        })
    }
}
impl PartialEq for Counts{
    fn eq(&self,b:&Self)->bool{
        if let (Some(a),Some(b))=(&self.0,&b.0){if Arc::ptr_eq(a,b){return true;}}
        len(&self.0)==len(&b.0)&&digest(&self.0)==digest(&b.0)&&self.entries().eq(b.entries())
    }
}
impl Eq for Counts{}
impl Hash for Counts{
    fn hash<H:Hasher>(&self,h:&mut H){
        len(&self.0).hash(h);digest(&self.0).hash(h);
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use std::collections::{BTreeMap,hash_map::DefaultHasher};
    fn key(i:u32)->PositionKey{let mut k=[0;68];k[..4].copy_from_slice(&i.to_be_bytes());PositionKey(k)}
    fn check(t:&Link,min:Option<&PositionKey>,max:Option<&PositionKey>){
        if let Some(n)=t{
            assert!(min.map_or(true,|k|k<&n.key)&&max.map_or(true,|k|&n.key<k));
            assert!(h(&n.left).abs_diff(h(&n.right))<=1);
            assert_eq!(n.height,1+h(&n.left).max(h(&n.right)));
            assert_eq!(n.len,1+len(&n.left)+len(&n.right));
            assert_eq!(n.digest,entry_digest(&n.key,n.count)^digest(&n.left)^digest(&n.right));
            assert_eq!(n.max_count,n.count.max(max_count(&n.left)).max(max_count(&n.right)));
            check(&n.left,min,Some(&n.key));check(&n.right,Some(&n.key),max);
        }
    }
    #[test]fn persistent_sorted_reverse_and_mixed_insertions(){
        let mut a=Counts::default();let mut b=Counts::default();
        for i in 0..512{a=a.increment(&key(i));b=b.increment(&key(511-i));}
        check(&a.0,None,None);check(&b.0,None,None);assert_eq!(a,b);
        let hash=|c:&Counts|{let mut h=DefaultHasher::new();c.hash(&mut h);h.finish()};
        assert_eq!(hash(&a),hash(&b));
        let old=a.clone();let mut dense:BTreeMap<_,_>=old.entries().map(|(k,v)|(k.clone(),v)).collect();
        for i in 0..2048{
            let k=key((i*37)%731);a=a.increment(&k);*dense.entry(k.clone()).or_insert(0)+=1;
            assert_eq!(a.get(&k),dense[&k]);check(&a.0,None,None);
        }
        assert_eq!(a.entries().map(|(k,v)|(k.clone(),v)).collect::<BTreeMap<_,_>>(),dense);
        assert_eq!(old,b);
    }
}
