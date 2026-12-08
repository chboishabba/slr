//! Generic restart-block front coding of ordered UTF-8 coordinates and
//! interned support sets. No source-specific interpretation, no lossy hashes.
use std::collections::{BTreeMap,BTreeSet};

pub const RESTART:usize=32;
pub type Posting=Vec<usize>;
pub type Entry=(usize,String,usize);
pub type Block=(String,usize,Vec<Entry>);
/// One positive count per window in the existing support, aligned by
/// axis/block/entry order. No repeated coordinate strings or owner ordinals.
pub type AxisMultiplicities=Vec<Vec<Vec<usize>>>;

#[derive(Debug,Clone,PartialEq,Eq)]
pub struct SharedPostingCodec{
    pub supports:Vec<Posting>,
    pub axes:BTreeMap<String,Vec<Block>>,
}

fn shared_prefix(a:&str,b:&str)->usize{
    let mut n=a.as_bytes().iter().zip(b.as_bytes()).take_while(|(x,y)|x==y).count();
    while !a.is_char_boundary(n)||!b.is_char_boundary(n){n-=1;}
    n
}

/// Shared bounded inverse used by typed and borrowed serialized readers.
/// Outer None is malformed; inner None means no coordinate in this block.
pub fn lookup_restart<'a>(first:&str,first_id:usize,
    entries:impl IntoIterator<Item=Option<(usize,&'a str,usize)>>,key:&str)->Option<Option<usize>>{
    let mut current=first.to_owned();
    if current==key{return Some(Some(first_id));}
    for (i,entry) in entries.into_iter().enumerate(){
        if i+1>=RESTART{return None;}
        let (prefix,suffix,id)=entry?;
        let next=format!("{}{}",current.get(..prefix)?,suffix);
        if next<=current{return None;}
        current=next;
        match current.as_str().cmp(key){
            std::cmp::Ordering::Equal=>return Some(Some(id)),
            std::cmp::Ordering::Greater=>break,
            _=>{}
        }
    }
    Some(None)
}

/// Reopen a whole bounded restart fibre once for several consumers. The
/// ordered exact inverse is shared; no support payload is duplicated here.
pub fn decode_restart(first:&str,first_id:usize,entries:&[Entry])->Option<BTreeMap<String,usize>>{
    if entries.len()>=RESTART{return None;}
    let mut current=first.to_owned();
    let mut out=BTreeMap::from([(current.clone(),first_id)]);
    for (prefix,suffix,id) in entries{
        let next=format!("{}{}",current.get(..*prefix)?,suffix);
        if next<=current{return None;}
        out.insert(next.clone(),*id);
        current=next;
    }
    Some(out)
}

impl SharedPostingCodec{
    pub fn encode(axes:BTreeMap<String,BTreeMap<String,Posting>>,owner_count:usize)->Option<Self>{
        let mut supports=Vec::new();let mut support_ids=BTreeMap::new();
        let mut encoded=BTreeMap::new();
        for (axis,map) in axes{
            let mut blocks:Vec<Block>=Vec::new();
            let mut prior=String::new();
            for (key,posting) in map{
                if posting.is_empty()||posting.iter().any(|i|*i>=owner_count)
                    ||posting.windows(2).any(|p|p[0]>=p[1]){return None;}
                let id=if let Some(&id)=support_ids.get(&posting){id}else{
                    let id=supports.len();supports.push(posting.clone());support_ids.insert(posting,id);id
                };
                if blocks.last().map_or(true,|b|b.2.len()+1>=RESTART){
                    blocks.push((key.clone(),id,Vec::new()));
                }else{
                    let n=shared_prefix(&prior,&key);
                    blocks.last_mut()?.2.push((n,key[n..].to_owned(),id));
                }
                prior=key;
            }
            encoded.insert(axis,blocks);
        }
        Some(Self{supports,axes:encoded})
    }

    /// Validate the exact shape of a weighted incidence on an existing axis.
    /// A zero count is not a recorded occurrence; an absent coordinate
    /// remains absent. The sum is checked rather than wrapping.
    pub fn validate_axis_multiplicities(&self,axis:&str,counts:&AxisMultiplicities,owner_count:usize)->Option<usize>{
        let blocks=self.axes.get(axis)?;
        if blocks.len()!=counts.len(){return None;}
        let mut total=0usize;
        for ((first,id,entries),weights) in blocks.iter().zip(counts){
            let decoded=decode_restart(first,*id,entries)?;
            if decoded.len()!=weights.len(){return None;}
            for ((_,support_id),weight) in decoded.into_iter().zip(weights){
                if self.checked_support(support_id,owner_count)?.len()!=weight.len(){return None;}
                for &n in weight{
                    if n==0{return None;}
                    total=total.checked_add(n)?;
                }
            }
        }
        Some(total)
    }

    fn checked_support(&self,id:usize,owner_count:usize)->Option<&[usize]>{
        let s=self.supports.get(id)?;
        if s.is_empty()||s.iter().any(|i|*i>=owner_count)||s.windows(2).any(|p|p[0]>=p[1]){return None;}
        Some(s)
    }

    /// Validate the entire inverse when accepting an untrusted codec.
    /// Empty axes are legal; empty coordinate supports are not.
    pub fn decode(&self,owner_count:usize)->Option<BTreeMap<String,BTreeMap<String,Posting>>>{
        let mut out=BTreeMap::new();let mut used=BTreeSet::new();
        for (axis,blocks) in &self.axes{
            let mut map=BTreeMap::new();let mut prior:Option<String>=None;
            for (start,id,entries) in blocks{
                if entries.len()>=RESTART||prior.as_ref().is_some_and(|p|p>=start){return None;}
                let block=decode_restart(start,*id,entries)?;
                prior=block.last_key_value().map(|(k,_)|k.clone());
                for (key,id) in block{
                    used.insert(id);
                    map.insert(key,self.checked_support(id,owner_count)?.to_vec());
                }
            }
            out.insert(axis.clone(),map);
        }
        if used.len()!=self.supports.len(){return None;}
        // Canonical inverse also rejects noncanonical restart positions,
        // duplicate supports, or a nonmaximal shared prefix.
        if Self::encode(out.clone(),owner_count)?.ne(self){return None;}
        Some(out)
    }

    /// For an already digest-pinned canonical table, reopen at most one
    /// restart block. None indicates malformed table, not unknown key.
    pub fn lookup(&self,axis:&str,key:&str,owner_count:usize)->Option<Vec<usize>>{
        let blocks=self.axes.get(axis)?;
        let pos=blocks.partition_point(|b|b.0.as_str()<=key);
        if pos==0{return Some(Vec::new());}
        let (first,id,entries)=&blocks[pos-1];
        if entries.len()>=RESTART{return None;}
        match lookup_restart(first,*id,entries.iter().map(|(n,s,id)|Some((*n,s.as_str(),*id))),key)?{
            Some(id)=>Some(self.checked_support(id,owner_count)?.to_vec()),
            None=>Some(Vec::new()),
        }
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn restart_inverse_unicode_and_shared_supports(){
        let map=(0..100).map(|i|(format!("source:長い共通接頭辞:{i:04}"),vec![i%3])).collect::<BTreeMap<_,_>>();
        let axes=BTreeMap::from([("a".to_owned(),map.clone()),("b".to_owned(),map.clone()),
            ("empty".to_owned(),BTreeMap::new())]);
        let codec=SharedPostingCodec::encode(axes.clone(),3).unwrap();
        assert_eq!(codec.supports.len(),3);
        let mut weights=codec.axes["a"].iter().map(|b|vec![vec![2];b.2.len()+1]).collect::<AxisMultiplicities>();
        assert_eq!(codec.validate_axis_multiplicities("a",&weights,3),Some(200));
        weights[0][0][0]=0;
        assert!(codec.validate_axis_multiplicities("a",&weights,3).is_none());
        weights[0][0]=vec![1,2];
        assert!(codec.validate_axis_multiplicities("a",&weights,3).is_none());
        for (first,id,entries) in &codec.axes["a"]{
            let decoded=decode_restart(first,*id,entries).unwrap();
            for (key,support) in decoded{
                assert_eq!(lookup_restart(first,*id,entries.iter().map(|(n,s,i)|Some((*n,s.as_str(),*i))),&key),Some(Some(support)));
            }
        }
        assert!(decode_restart("é",0,&[(1,"x".into(),1)]).is_none());
        assert!(decode_restart("z",0,&[(0,"a".into(),1)]).is_none());
        assert_eq!(codec.decode(3),Some(axes));
        for (k,v) in map{assert_eq!(codec.lookup("a",&k,3),Some(v));}
        assert_eq!(codec.lookup("a","absent",3),Some(vec![]));
        assert_eq!(codec.lookup("empty","x",3),Some(vec![]));
        assert!(codec.lookup("wrong","x",3).is_none());
        let mut bad=codec.clone();bad.axes.get_mut("a").unwrap()[0].2[0].0=usize::MAX;
        assert!(bad.decode(3).is_none());
        let mut bad=codec.clone();bad.supports[0]=vec![3];assert!(bad.decode(3).is_none());
        let unicode=BTreeMap::from([("é".into(),vec![0]),("ê".into(),vec![0])]);
        let c=SharedPostingCodec::encode(BTreeMap::from([("u".into(),unicode.clone())]),1).unwrap();
        assert_eq!(c.decode(1).unwrap()["u"],unicode);
    }
}
