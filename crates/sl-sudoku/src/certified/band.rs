//! Exact band boundary tables. Only column-digit fibres cross horizontal
//! band boundaries. All other constraints are enforced inside the band.
//! Cap multiplicities at two, retaining actual distinct local witnesses.
use super::*;
pub type Table=BTreeMap<u128,Vec<Vec<usize>>>;
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct BandProof {pub tables:Vec<Table>}

fn region(t:&Topology,q:usize,order:usize)->Option<usize>{
    let m=t.side;let m2=m*m;
    if q<2*m2{Some((q%m2)/(m*order))}
    else if q<3*m2{None}
    else{Some((q-3*m2)/(m*order))}
}
fn bit(t:&Topology,i:usize)->u128{1u128<<(t.cols[i][2]-2*t.side*t.side)}
fn boundary(t:&Topology,s:&Residual)->u128{
    let m2=t.side*t.side;
    (0..m2).fold(0,|a,q|if s.uncovered[2*m2+q]{a|(1u128<<q)}else{a})
}
fn sub(t:&Topology,s:&Residual,order:usize,b:usize)->Residual{
    let mut u=s.uncovered.clone();
    for (q,v) in u.iter_mut().enumerate(){*v&=region(t,q,order)==Some(b);}
    let live=s.live.iter().enumerate().map(|(i,&v)|v&&region(t,t.cols[i][0],order)==Some(b)).collect();
    Residual{live,uncovered:u}
}
fn pay(left:&mut u64,w:&mut Work)->Option<()>{
    if *left==0{return None;}*left-=1;w.band_visits+=1;Some(())
}
fn insert(tab:&mut Table,mask:u128,chosen:&[usize],w:&mut Work)->Option<()>{
    if w.band_witnesses>=100_000{return None;}
    let v=tab.entry(mask).or_default();
    if v.len()<2{let mut a=chosen.to_vec();a.sort_unstable();v.push(a);w.band_witnesses+=1;}
    Some(())
}
// Producer: minimum-support local exact-cover enumeration. Column-digit
// coordinates are secondary (at most once), included in boundary mask.
fn enumerate(t:&Topology,s:&Residual,mask:u128,chosen:&mut Vec<usize>,
             tab:&mut Table,left:&mut u64,w:&mut Work)->Option<()>{
    pay(left,w)?;
    let Some((q,choices))=s.best(t,w)else{insert(tab,mask,chosen,w)?;return Some(());};
    for i in choices{
        let mut next=s.clone();w.mask_slots+=(s.live.len()+s.uncovered.len()) as u64;
        for k in t.cols[i]{
            next.uncovered[k]=false;
            for &j in &t.rows[k]{next.live[j]=false;w.incidence_slots+=1;}
        }
        let b=bit(t,i);debug_assert_eq!(mask&b,0);
        chosen.push(i);
        enumerate(t,&next,mask|b,chosen,tab,left,w)?;
        chosen.pop();
    }
    let _=q;Some(())
}
fn join(tables:&[Table],full:u128,left:&mut u64,w:&mut Work)->Option<Witnesses>{
    if tables.iter().any(Table::is_empty){return Some(vec![]);}
    let mut order:Vec<usize>=(0..tables.len()).collect();
    order.sort_by_key(|&i|tables[i].len());
    let mut out=Vec::new();
    match order.len(){
        1=>{if let Some(v)=tables[order[0]].get(&full){out=v.clone();}}
        2=>for (&a,x) in &tables[order[0]]{
            pay(left,w)?;w.band_join_checks+=1;
            if a&!full!=0{continue;}
            if let Some(y)=tables[order[1]].get(&(full^a)){plus(&mut out,times(x,y));}
            if out.len()==2{break;}
        },
        3=>for (&a,x) in &tables[order[0]]{
            for (&b,y) in &tables[order[1]]{
                pay(left,w)?;w.band_join_checks+=1;
                if a&b!=0||(a|b)&!full!=0{continue;}
                if let Some(z)=tables[order[2]].get(&(full^(a|b))){
                    plus(&mut out,times(&times(x,y),z));
                }
                if out.len()==2{return Some(out);}
            }
        },
        _=>return None,
    }
    Some(out)
}
pub(super) fn produce(t:&Topology,s:&Residual,order:usize,left:&mut u64,w:&mut Work)
    ->Option<(BandProof,Witnesses)>{
    if !(1..=3).contains(&order){return None;}
    let mut tables=Vec::new();
    for b in 0..order{
        let mut tab=Table::new();
        enumerate(t,&sub(t,s,order,b),0,&mut Vec::new(),&mut tab,left,w)?;
        w.band_keys+=tab.len() as u64;
        tables.push(tab);
    }
    let ws=join(&tables,boundary(t,s),left,w)?;
    Some((BandProof{tables},ws))
}

// Independent enumerator: select one candidate per uncovered CELL,
// enforce disjointness against all four original constraints, and check
// all internal obligations at the leaf. It does not use producer MRV
// fibre selection, mask transition, or its stored table.
fn cell_enum(t:&Topology,s:&Residual,cells:&[usize],at:usize,used:&mut [bool],
             mask:u128,chosen:&mut Vec<usize>,tab:&mut Table,left:&mut u64,w:&mut Work)->Option<()>{
    pay(left,w)?;
    if at==cells.len(){
        if s.uncovered.iter().enumerate().all(|(q,&v)|!v||used[q]){
            insert(tab,mask,chosen,w)?;
        }
        return Some(());
    }
    for &i in &t.rows[cells[at]]{
        w.fibre_slots+=1;
        if !s.live[i]||t.cols[i].iter().any(|&q|used[q]){continue;}
        for q in t.cols[i]{used[q]=true;}
        chosen.push(i);
        cell_enum(t,s,cells,at+1,used,mask|bit(t,i),chosen,tab,left,w)?;
        chosen.pop();
        for q in t.cols[i]{used[q]=false;}
    }
    Some(())
}
fn local_witness(t:&Topology,s:&Residual,mask:u128,v:&[usize])->bool{
    let mut used=vec![false;t.rows.len()];let mut actual=0;
    for &i in v{
        if !s.live.get(i).copied().unwrap_or(false)||t.cols[i].iter().any(|&q|used[q]){return false;}
        for q in t.cols[i]{used[q]=true;}actual|=bit(t,i);
    }
    actual==mask&&s.uncovered.iter().enumerate().all(|(q,&u)|!u||used[q])
}
pub(super) fn replay(t:&Topology,s:&Residual,order:usize,p:&BandProof,left:&mut u64,w:&mut Work)->Option<Witnesses>{
    if !(1..=3).contains(&order)||p.tables.len()!=order{return None;}
    for (b,table) in p.tables.iter().enumerate(){
        let local=sub(t,s,order,b);let mut actual=Table::new();
        let mut cells:Vec<usize>=(0..t.side*t.side).filter(|&q|local.uncovered[q]).collect();
        cells.sort_by_key(|&q|t.rows[q].iter().filter(|&&i|local.live[i]).count());
        cell_enum(t,&local,&cells,0,&mut vec![false;t.rows.len()],0,&mut Vec::new(),&mut actual,left,w)?;
        if actual.len()!=table.len(){return None;}
        for (&key,ws) in table{
            if !(1..=2).contains(&ws.len())||actual.get(&key)?.len()!=ws.len(){return None;}
            let mut seen=Vec::new();
            for v in ws{
                if !local_witness(t,&local,key,v){return None;}
                let mut canon=v.clone();canon.sort_unstable();
                if seen.contains(&canon){return None;}seen.push(canon);
            }
        }
    }
    join(&p.tables,boundary(t,s),left,w)
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn hard_band_geometry(){
        let t=Topology::new(3).unwrap();let mut w=Work::default();
        let clues:Vec<usize>=b"100007090030020008009600500005300900010080002600004000300000010040000007007000300".iter().map(|&d|(d-b'0') as usize).collect();
        let (mut s,mut fixed)=clues_root(&t,&clues,&mut w).unwrap();
        while let Some((_,v))=s.best(&t,&mut w){if v.len()!=1{break;}fixed.push(v[0]);s=s.choose(&t,v[0],&mut w).unwrap();}
        let (p,ws)=produce(&t,&s,3,&mut 1_000_000,&mut w).unwrap();
        assert_eq!(p.tables.iter().map(Table::len).collect::<Vec<_>>(),vec![136,250,6582]);
        assert_eq!(w.band_join_checks,34_000);
        assert_eq!(ws.len(),1);
        assert_eq!(replay(&t,&s,3,&p,&mut 10_000_000,&mut Work::default()),Some(ws.clone()));
        assert_eq!(boards(3,&clues,&fixed,ws).unwrap()[0][68],5);
        let mut bad=p.clone();bad.tables[0].pop_first();
        assert!(replay(&t,&s,3,&bad,&mut 10_000_000,&mut Work::default()).is_none());
    }
}
