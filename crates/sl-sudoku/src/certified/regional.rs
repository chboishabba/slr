//! Box-level joint row/column interface, bidirectional semijoin and
//! non-backtracking sparse coefficient contraction. Each filter deletes
//! only keys absent from an exact line complement join.
use super::*;
use super::transfer::{self,Coeff,Relation,Support,TransferReport};
use std::collections::{BTreeMap,BTreeSet};
type BoxRelation=BTreeMap<(u128,u128),Coeff>;
type Group=BTreeMap<u128,Vec<(u128,Coeff)>>;
const CAP:usize=50_000;

fn masks(t:&Topology,s:&Residual,order:usize,b:usize,reverse:bool)->(Vec<usize>,Vec<usize>){
    let n=t.side;let h=n*n;let (br,bc)=(b/order,b%order);
    let mut cells:Vec<usize>=(0..n).map(|i|(br*order+i/order)*n+bc*order+i%order)
        .filter(|&q|s.uncovered[q]).collect();
    if reverse{cells.reverse();}
    let req=(3*h+b*n..3*h+(b+1)*n).filter(|&q|s.uncovered[q]).collect();
    (cells,req)
}
fn box_relation(t:&Topology,s:&Residual,order:usize,b:usize,reverse:bool,left:&mut u64,w:&mut Work)
    ->Option<BoxRelation>{
    let h=t.side*t.side;
    let (cells,req)=masks(t,s,order,b,reverse);
    let layer=transfer::region_layer(t,s,&cells,&req,left,w)?;
    let mut result=BoxRelation::new();
    for (key,v) in layer{
        transfer::charge(left)?;w.regional_box_keys+=1;
        let (mut r,mut c)=(0u128,0u128);
        for q in 0..4*h{
            if !transfer::test(&key,q){continue;}
            if (h..2*h).contains(&q){r|=1u128<<(q-h);}
            else if (2*h..3*h).contains(&q){c|=1u128<<(q-2*h);}
            else{return None;}
        }
        if result.insert((r,c),v).is_some(){return None;}
    }
    Some(result)
}
fn target(t:&Topology,s:&Residual,order:usize,g:usize,col:bool)->u128{
    let n=t.side;let h=n*n;let offset=if col{2*h}else{h};
    (g*order*n..(g+1)*order*n).fold(0,|m,q|if s.uncovered[offset+q]{m|(1u128<<q)}else{m})
}
// Exact compatible tuples, charged complement lookup. Input sets are
// projected keys, not independent coordinate marginals.
fn tuples<F>(sets:&[BTreeSet<u128>],full:u128,left:&mut u64,w:&mut Work,mut f:F)->Option<()>
where F:FnMut(&[(usize,u128)],&mut u64,&mut Work)->Option<()>{
    if sets.iter().any(BTreeSet::is_empty){return Some(());}
    let mut ix:Vec<usize>=(0..sets.len()).collect();ix.sort_by_key(|&i|sets[i].len());
    match ix.len(){
        1=>{transfer::charge(left)?;w.regional_line_checks+=1;
            if sets[ix[0]].contains(&full){f(&[(ix[0],full)],left,w)?;}},
        2=>for &a in &sets[ix[0]]{
            transfer::charge(left)?;w.regional_line_checks+=1;
            if a&!full!=0{continue;}
            let b=full^a;
            if sets[ix[1]].contains(&b){f(&[(ix[0],a),(ix[1],b)],left,w)?;}
        },
        3=>for &a in &sets[ix[0]]{for &b in &sets[ix[1]]{
            transfer::charge(left)?;w.regional_line_checks+=1;
            if a&b!=0||(a|b)&!full!=0{continue;}
            let c=full^(a|b);
            if sets[ix[2]].contains(&c){f(&[(ix[0],a),(ix[1],b),(ix[2],c)],left,w)?;}
        }},
        _=>return None,
    }
    Some(())
}
fn project_keys(boxes:&[BoxRelation],ids:&[usize],col:bool,left:&mut u64,w:&mut Work)->Option<Vec<BTreeSet<u128>>>{
    let mut sets=Vec::new();
    for &i in ids{
        let mut keys=BTreeSet::new();
        for &(r,c) in boxes[i].keys(){
            transfer::charge(left)?;w.regional_filter_slots+=1;
            keys.insert(if col{c}else{r});
        }
        sets.push(keys);
    }
    Some(sets)
}
fn semijoin(t:&Topology,s:&Residual,order:usize,boxes:&mut [BoxRelation],left:&mut u64,w:&mut Work)->Option<()>{
    loop{
        w.regional_passes+=1;let mut changed=false;
        for col in [false,true]{
            for g in 0..order{
                let ids:Vec<usize>=(0..order).map(|j|if col{j*order+g}else{g*order+j}).collect();
                let sets=project_keys(boxes,&ids,col,left,w)?;
                let mut ok:Vec<BTreeSet<u128>>=(0..order).map(|_|BTreeSet::new()).collect();
                tuples(&sets,target(t,s,order,g,col),left,w,|keys,_,_|{
                    for &(i,k) in keys{ok[i].insert(k);}Some(())
                })?;
                for (j,&i) in ids.iter().enumerate(){
                    let before=boxes[i].len();
                    *left=left.checked_sub(before as u64)?;w.regional_filter_slots+=before as u64;
                    boxes[i].retain(|&(r,c),_|ok[j].contains(&(if col{c}else{r})));
                    let removed=before-boxes[i].len();w.regional_removed+=removed as u64;
                    changed|=removed>0;
                }
            }
        }
        if !changed{return Some(());}
    }
}
fn product_add(out:&mut Relation,key:u128,ws:Witnesses,support:Support,left:&mut u64,w:&mut Work)->Option<()>{
    transfer::charge(left)?;w.regional_products+=1;
    if let Some(v)=out.get_mut(&key){plus(&mut v.ws,ws);transfer::union(&mut v.support,&support);}
    else{if out.len()>=CAP{return None;}out.insert(key,Coeff{ws,support});}
    Some(())
}
// Join horizontal line of boxes by full row-digit mask. Column masks
// occupy disjoint stacks, so concatenating them introduces no collision.
fn bands(t:&Topology,s:&Residual,order:usize,boxes:&[BoxRelation],left:&mut u64,w:&mut Work)->Option<Vec<Relation>>{
    let mut result=Vec::new();
    for b in 0..order{
        let mut groups:Vec<Group>=Vec::new();
        for c in 0..order{
            let mut g=Group::new();
            for (&(r,k),v) in &boxes[b*order+c]{
                transfer::charge(left)?;w.regional_filter_slots+=1;
                g.entry(r).or_default().push((k,v.clone()));
            }
            groups.push(g);
        }
        let sets:Vec<BTreeSet<u128>>=groups.iter().map(|g|g.keys().copied().collect()).collect();
        let mut out=Relation::new();
        tuples(&sets,target(t,s,order,b,false),left,w,|keys,left,w|{
            let lists:Vec<&Vec<(u128,Coeff)>>=keys.iter().map(|&(i,k)|&groups[i][&k]).collect();
            match lists.len(){
                1=>for (a,x) in lists[0]{product_add(&mut out,*a,x.ws.clone(),x.support,left,w)?;},
                2=>for (a,x) in lists[0]{for (b,y) in lists[1]{
                    if a&b!=0{return None;}
                    let mut u=x.support;transfer::union(&mut u,&y.support);
                    product_add(&mut out,a|b,times(&x.ws,&y.ws),u,left,w)?;
                }},
                3=>for (a,x) in lists[0]{for (b,y) in lists[1]{for (c,z) in lists[2]{
                    if a&b!=0||(a|b)&c!=0{return None;}
                    let mut u=x.support;transfer::union(&mut u,&y.support);transfer::union(&mut u,&z.support);
                    product_add(&mut out,a|b|c,times(&times(&x.ws,&y.ws),&z.ws),u,left,w)?;
                }}},
                _=>return None,
            }
            Some(())
        })?;
        result.push(out);
    }
    Some(result)
}
fn compile(t:&Topology,s:&Residual,order:usize,reverse:bool,left:&mut u64,w:&mut Work)->Option<Vec<Relation>>{
    if !(1..=3).contains(&order){return None;}
    let mut boxes=Vec::new();
    for b in 0..order*order{boxes.push(box_relation(t,s,order,b,reverse,left,w)?);}
    semijoin(t,s,order,&mut boxes,left,w)?;
    bands(t,s,order,&boxes,left,w)
}
fn finish(t:&Topology,s:&Residual,rs:&[Relation],left:&mut u64,w:&mut Work)
    ->Option<(band::BandProof,Witnesses,Support)>{
    let tables=transfer::tables(rs);
    let (ws,bits)=transfer::evaluate(t,s,rs,&tables,left,w)?;
    Some((band::BandProof{tables},ws,bits))
}
pub(super) fn replay(t:&Topology,s:&Residual,order:usize,p:&band::BandProof,left:&mut u64,w:&mut Work)
    ->Option<(Witnesses,Support)>{
    let rs=compile(t,s,order,true,left,w)?;
    if rs.len()!=p.tables.len(){return None;}
    for (b,(r,tab)) in rs.iter().zip(&p.tables).enumerate(){
        if r.len()!=tab.len(){return None;}
        let local=band::sub(t,s,order,b);
        for (&k,ws) in tab{
            transfer::charge(left)?;w.transfer_replay_keys+=1;
            if !(1..=2).contains(&ws.len())||r.get(&k)?.ws.len()!=ws.len(){return None;}
            let mut seen=Vec::new();
            for v in ws{
                if !band::local_witness(t,&local,k,v){return None;}
                let mut v=v.clone();v.sort_unstable();
                if seen.contains(&v){return None;}seen.push(v);
            }
        }
    }
    transfer::evaluate(t,s,&rs,&p.tables,left,w)
}
// Exact factor key, independent of the rest of the puzzle. Local
// live IDs already encode exclusion by external clues. Cache only
// unfiltered relations: a semijoin exclusion must never survive rollback.
#[derive(PartialEq,Eq)]
struct BoxKey {cells:Vec<usize>,required:Vec<usize>,live:Vec<usize>}
struct Entry{key:BoxKey,relation:std::sync::Arc<BoxRelation>}
pub struct RegionalSession{order:usize,entries:Vec<Vec<Entry>>}
impl RegionalSession{
    pub fn new(order:usize)->Result<Self,InputError>{
        if !(1..=3).contains(&order){return Err(InputError::UnsupportedOrder);}
        Ok(Self{order,entries:(0..order*order).map(|_|Vec::new()).collect()})
    }
    pub fn solve(&mut self,clues:&[usize],budget:u64)->Result<TransferReport,InputError>{
        let order=self.order;
        transfer::solve_terminal(order,clues,budget,|t,s,left,w|{
            let mut boxes=Vec::new();
            for b in 0..order*order{
                let (cells,required)=masks(t,s,order,b,false);
                let mut live=Vec::new();
                for &q in &cells{for &i in &t.rows[q]{
                    transfer::charge(left)?;w.regional_cache_slots+=1;
                    if s.live[i]{live.push(i);}
                }}
                let key=BoxKey{cells,required,live};
                let entries=&mut self.entries[b];
                let mut hit=None;
                for (j,e) in entries.iter().enumerate(){
                    let cost=(key.cells.len()+key.required.len()+key.live.len()) as u64;
                    *left=left.checked_sub(cost)?;w.regional_cache_slots+=cost;
                    if e.key==key{hit=Some(j);break;}
                }
                let relation=if let Some(j)=hit{
                    let e=entries.remove(j);let r=e.relation.clone();entries.push(e);
                    w.regional_cache_hits+=1;r
                }else{
                    w.regional_cache_misses+=1;
                    let a=box_relation(t,s,order,b,false,left,w)?;
                    let z=box_relation(t,s,order,b,true,left,w)?;
                    if a.len()!=z.len(){return None;}
                    for (k,v) in &a{
                        transfer::charge(left)?;w.transfer_replay_keys+=1;
                        let other=z.get(k)?;
                        if v.ws.len()!=other.ws.len()||v.support!=other.support{return None;}
                    }
                    let r=std::sync::Arc::new(a);
                    if entries.len()==2{entries.remove(0);w.regional_cache_evictions+=1;}
                    entries.push(Entry{key,relation:r.clone()});r
                };
                *left=left.checked_sub(relation.len() as u64)?;
                w.regional_cache_slots+=relation.len() as u64;
                boxes.push(relation.as_ref().clone());
            }
            semijoin(t,s,order,&mut boxes,left,w)?;
            let rs=bands(t,s,order,&boxes,left,w)?;
            let (p,ws,bits)=finish(t,s,&rs,left,w)?;
            Some((Node::Regional(p),ws,bits))
        })
    }
}
pub fn solve_regional(order:usize,clues:&[usize],budget:u64)->Result<TransferReport,InputError>{
    transfer::solve_terminal(order,clues,budget,|t,s,left,w|{
        let rs=compile(t,s,order,false,left,w)?;
        let (p,ws,bits)=finish(t,s,&rs,left,w)?;
        let (checked,other)=replay(t,s,order,&p,left,w)?;
        if checked!=ws||other!=bits{return None;}
        Some((Node::Regional(p),ws,bits))
    })
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn hard_bidirectional_box_filter(){
        let clues:Vec<usize>=b"100007090030020008009600500005300900010080002600004000300000010040000007007000300".iter().map(|&d|(d-b'0')as usize).collect();
        let r=solve_regional(3,&clues,10_000_000).unwrap();
        assert_eq!(r.status,Status::Unique);assert_eq!(r.support.iter().filter(|&&v|v).count(),81);
        assert!(r.work.regional_removed>0);
        let p=r.proof.unwrap();let bytes=p.encode().unwrap();
        let copy=Proof::decode(&bytes).unwrap();
        assert_eq!(transfer::verify_transfer_support(3,&clues,&copy,10_000_000),Some((r.status,r.witnesses,r.support)));
    }
    #[test]
    fn box_session_reopens_original_unfiltered_factors(){
        let mut session=RegionalSession::new(2).unwrap();
        let a=[0;16];let mut b=a;b[0]=1;
        let original=session.solve(&a,1_000_000).unwrap();
        let warm=session.solve(&a,1_000_000).unwrap();
        assert_eq!(warm.work.regional_cache_hits,4);
        assert_eq!(warm.work.transfer_transitions,0);
        let changed=session.solve(&b,1_000_000).unwrap();
        assert_eq!(changed.support,solve_regional(2,&b,1_000_000).unwrap().support);
        let restored=session.solve(&a,1_000_000).unwrap();
        assert_eq!(restored.work.regional_cache_hits,4);assert_eq!(restored.support,original.support);
        assert_eq!(transfer::verify_transfer_support(2,&a,&restored.proof.unwrap(),1_000_000),Some((restored.status,restored.witnesses,restored.support)));
    }
    #[test]
    fn empty_four_and_collision(){
        for clues in [vec![0;16],b"1003200000000000".iter().map(|&v|(v-b'0')as usize).collect()]{
            let a=solve_regional(2,&clues,1_000_000).unwrap();
            let b=transfer::solve_transfer(2,&clues,1_000_000).unwrap();
            assert_eq!(a.status,b.status);assert_eq!(a.support,b.support);
        }
    }
}
