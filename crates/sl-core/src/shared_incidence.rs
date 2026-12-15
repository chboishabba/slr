//! Generic exact finite set-incidence with forward and transposed postings.
//! Owner restrictions preserve original occurrence keys; only incidence keys,
//! not original observation payloads, are duplicated between directions. This is not a
//! multiset codec: callers must include occurrence identity where needed.
use std::collections::{BTreeMap,BTreeSet};

#[derive(Debug,Clone,PartialEq,Eq)]
pub struct SharedIncidence<Owner:Ord,Coordinate:Ord>{
    owners:BTreeSet<Owner>,
    rows:BTreeMap<Owner,BTreeSet<Coordinate>>,
    coordinates:BTreeMap<Coordinate,BTreeSet<Owner>>,
}

/// A signed replacement of a row on an already declared owner universe.
/// None is absence, Some(empty) is a recorded empty owner. Old rows are
/// checked in their entirety before any mutation.
pub type CheckedRowDelta<O,C>=BTreeMap<O,(Option<BTreeSet<C>>,Option<BTreeSet<C>>)>;

impl<Owner:Ord+Clone,Coordinate:Ord+Clone> SharedIncidence<Owner,Coordinate>{
    pub fn from_rows(rows:impl IntoIterator<Item=(Owner,BTreeSet<Coordinate>)>)->Option<Self>{
        let mut owners=BTreeSet::new();
        let mut coordinates=BTreeMap::<Coordinate,BTreeSet<Owner>>::new();
        let mut forward=BTreeMap::new();
        for (owner,row) in rows{
            if !owners.insert(owner.clone()){return None;}
            for c in &row{coordinates.entry(c.clone()).or_default().insert(owner.clone());}
            forward.insert(owner,row);
        }
        Some(Self{owners,rows:forward,coordinates})
    }
    pub fn owners(&self)->&BTreeSet<Owner>{&self.owners}
    pub fn coordinates(&self)->&BTreeMap<Coordinate,BTreeSet<Owner>>{&self.coordinates}
    /// Direct posting-list query; unknown coordinate has no recorded owners.
    /// This is exact only for this constructed finite incidence universe.
    pub fn owners_for(&self,coordinate:&Coordinate)->Option<&BTreeSet<Owner>>{
        self.coordinates.get(coordinate)
    }
    /// Conjunctive restriction: an empty demand retains the full owner
    /// universe (including empty rows), missing coordinate returns empty.
    pub fn owners_matching_all<'a>(&self,coordinates:impl IntoIterator<Item=&'a Coordinate>)->BTreeSet<Owner>
        where Coordinate:'a{
        let mut selected:Option<BTreeSet<Owner>>=None;
        for c in coordinates{
            let Some(posting)=self.owners_for(c) else{return BTreeSet::new();};
            selected=Some(match selected{
                None=>posting.clone(),
                Some(old)=>old.intersection(posting).cloned().collect(),
            });
            if selected.as_ref().is_some_and(BTreeSet::is_empty){break;}
        }
        selected.unwrap_or_else(||self.owners.clone())
    }
    pub fn row(&self,owner:&Owner)->Option<BTreeSet<Coordinate>>{
        self.rows.get(owner).cloned()
    }
    /// Apply the signed support difference, retaining every unaffected
    /// coordinate and empty owner. The private forward inverse is maintained
    /// with the transpose; validation visits only supplied old rows.
    /// It does not establish correspondence between distinct source revisions.
    pub fn apply_checked_row_delta(&mut self,delta:&CheckedRowDelta<Owner,Coordinate>)->Option<BTreeSet<Coordinate>>{
        for (owner,(before,_)) in delta{
            if self.rows.get(owner)!=before.as_ref(){return None;}
        }
        let empty=BTreeSet::new();
        let mut changed=BTreeSet::new();
        for (owner,(before,after)) in delta{
            let old=before.as_ref().unwrap_or(&empty);
            let new=after.as_ref().unwrap_or(&empty);
            for coordinate in old.difference(new){
                let support=self.coordinates.get_mut(coordinate).expect("validated original support");
                support.remove(owner);
                if support.is_empty(){self.coordinates.remove(coordinate);}
                changed.insert(coordinate.clone());
            }
            for coordinate in new.difference(old){
                self.coordinates.entry(coordinate.clone()).or_default().insert(owner.clone());
                changed.insert(coordinate.clone());
            }
            if let Some(row)=after{
                self.owners.insert(owner.clone());
                self.rows.insert(owner.clone(),row.clone());
            }else{
                self.owners.remove(owner);
                self.rows.remove(owner);
            }
        }
        Some(changed)
    }

    /// Restriction of the incidence, not a fresh semantic join. Empty
    /// owner rows are retained; no coordinate with empty support survives.
    pub fn restrict(&self,owners:&BTreeSet<Owner>)->Option<Self>{
        if !owners.is_subset(&self.owners){return None;}
        Self::from_rows(owners.iter().map(|o|(o.clone(),self.rows[o].clone())))
    }
}


/// Exact first and second binary moments of the existing frequency-ranked
/// panel. All incidence coordinates (including unselected ones) survive.
/// Integer moments are diagnostics, not semantic coverage or omission licences.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct BinaryPanelMoments<C:Ord>{
    n:usize,
    eligible:usize,
    columns:Vec<(C,usize)>,
    pairs:Vec<Vec<usize>>,
}
/// Persisted integer panel owned by a trusted native transaction. This
/// contains no semantic proof. Checkpoint restoration validates shape and
/// the exact selected posting marginals, not every intersection.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct BinaryPanelCheckpoint<C:Ord>{
    pub n:usize,
    pub eligible:usize,
    pub columns:Vec<(C,usize)>,
    pub pairs:Vec<Vec<usize>>,
}
impl<C:Ord+Clone> BinaryPanelMoments<C>{
    fn selection<O:Ord+Clone>(i:&SharedIncidence<O,C>,cap:usize)->(usize,Vec<(C,usize)>){
        let n=i.owners().len();
        let mut cols=i.coordinates().iter().filter(|(_,s)|!s.is_empty()&&s.len()<n)
            .map(|(c,s)|(c.clone(),s.len())).collect::<Vec<_>>();
        cols.sort_by(|a,b|b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let eligible=cols.len();
        cols.truncate(cap);
        (eligible,cols)
    }
    pub fn from_incidence<O:Ord+Clone>(i:&SharedIncidence<O,C>,cap:usize)->Self{
        let (eligible,columns)=Self::selection(i,cap);
        Self::from_selection(i,eligible,columns)
    }
    fn from_selection<O:Ord+Clone>(i:&SharedIncidence<O,C>,eligible:usize,columns:Vec<(C,usize)>)->Self{
        let p=columns.len();
        let mut pairs=vec![vec![0;p];p];
        for a in 0..p{
            for b in a..p{
                let both=i.coordinates()[&columns[a].0].intersection(&i.coordinates()[&columns[b].0]).count();
                pairs[a][b]=both;pairs[b][a]=both;
            }
        }
        Self{n:i.owners().len(),eligible,columns,pairs}
    }
    pub fn checkpoint(&self)->BinaryPanelCheckpoint<C>{
        BinaryPanelCheckpoint{n:self.n,eligible:self.eligible,columns:self.columns.clone(),pairs:self.pairs.clone()}
    }
    pub fn n(&self)->usize{self.n}
    pub fn eligible(&self)->usize{self.eligible}
    pub fn columns(&self)->&[(C,usize)]{&self.columns}
    pub fn pair(&self,a:usize,b:usize)->Option<usize>{
        self.pairs.get(a)?.get(b).copied()
    }
}

/// Transport a retained binary pair through a checked signed row delta.
/// The caller authenticates the prior pair and the old row supports.
pub fn transport_binary_pair<O:Ord,C:Ord>(prior:usize,a:&C,b:&C,delta:&CheckedRowDelta<O,C>)->Option<usize>{
    let removed=delta.values().filter(|(before,_)|before.as_ref().is_some_and(|r|r.contains(a)&&r.contains(b))).count();
    let added=delta.values().filter(|(_,after)|after.as_ref().is_some_and(|r|r.contains(a)&&r.contains(b))).count();
    prior.checked_sub(removed)?.checked_add(added)
}

/// Own the incidence and its moments together: an external writer cannot
/// invalidate the moment cache. Only a checked signed row delta mutates it.
/// A changing selected panel is refreshed using exact posting intersections,
/// not by replaying source parsing or evaluating semantic consumer rows.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct IncrementalBinaryMoments<O:Ord,C:Ord>{
    incidence:SharedIncidence<O,C>,
    panel:BinaryPanelMoments<C>,
    cap:usize,
}
impl<O:Ord+Clone,C:Ord+Clone> IncrementalBinaryMoments<O,C>{
    pub fn new(incidence:SharedIncidence<O,C>,cap:usize)->Self{
        let panel=BinaryPanelMoments::from_incidence(&incidence,cap);
        Self{incidence,panel,cap}
    }
    /// Restore a previous trusted producer checkpoint, then apply exact
    /// signed deltas. The caller must authenticate its own durable state;
    /// structural checks alone do not prove pair-intersection equality.
    pub fn restore_recorded(incidence:SharedIncidence<O,C>,cap:usize,
        saved:BinaryPanelCheckpoint<C>)->Option<Self>{
        let (eligible,columns)=BinaryPanelMoments::selection(&incidence,cap);
        let n=incidence.owners().len();let p=columns.len();
        if saved.n!=n||saved.eligible!=eligible||saved.columns!=columns
            ||saved.pairs.len()!=p||saved.pairs.iter().any(|row|row.len()!=p){return None;}
        for i in 0..p{
            for j in 0..p{
                let v=saved.pairs[i][j];let a=columns[i].1;let b=columns[j].1;
                if v!=saved.pairs[j][i]||v>a.min(b)||v<a.saturating_sub(n-b)
                    ||(i==j&&v!=a){return None;}
            }
        }
        Some(Self{incidence,cap,panel:BinaryPanelMoments{n,eligible,columns,pairs:saved.pairs}})
    }
    pub fn incidence(&self)->&SharedIncidence<O,C>{&self.incidence}
    pub fn panel(&self)->&BinaryPanelMoments<C>{&self.panel}
    /// None means stale old support (no mutation); Some(true) means the
    /// ranked column identities/order changed; surviving pairs are transported.
    /// Some(false) means only supplied row contributions changed.
    pub fn apply_checked_row_delta(&mut self,delta:&CheckedRowDelta<O,C>)->Option<bool>{
        self.incidence.apply_checked_row_delta(delta)?;
        let (eligible,columns)=BinaryPanelMoments::selection(&self.incidence,self.cap);
        let (next,rank_changed)=transport_binary_panel(
            &self.panel.checkpoint(),self.incidence.owners().len(),eligible,columns,
            self.cap,delta,|a,b|Some(self.incidence.coordinates()[a]
                .intersection(&self.incidence.coordinates()[b]).count()))
            .expect("checked incidence and its private prior moment invariant");
        self.panel=BinaryPanelMoments{n:next.n,eligible:next.eligible,
            columns:next.columns,pairs:next.pairs};
        Some(rank_changed)
    }
}


/// Transfer exact integer moments without reconstructing the owner universe.
/// The producer must bind the prior checkpoint and checked old/new row delta
/// to the same authoritative transaction, and supply exact successor ranked
/// marginals and intersections. This function checks arithmetic and shape,
/// not the external completeness or authenticity of those inputs.
/// Only pairs involving newly selected columns invoke the posting receiver.
pub fn transport_binary_panel<O:Ord,C:Ord+Clone>(
    prior:&BinaryPanelCheckpoint<C>, n:usize, eligible:usize,
    columns:Vec<(C,usize)>, cap:usize, delta:&CheckedRowDelta<O,C>,
    mut intersection:impl FnMut(&C,&C)->Option<usize>,
)->Option<(BinaryPanelCheckpoint<C>,bool)> {
    fn valid<C:Ord>(p:&BinaryPanelCheckpoint<C>,cap:usize)->bool {
        let k=p.columns.len();
        if k!=p.eligible.min(cap) || p.pairs.len()!=k
            || p.pairs.iter().any(|r|r.len()!=k)
            || p.columns.iter().any(|(_,s)|*s==0||*s>=p.n)
            || p.columns.windows(2).any(|w|w[0].1<w[1].1
                ||(w[0].1==w[1].1&&w[0].0>=w[1].0))
            || p.columns.iter().map(|(c,_)|c).collect::<BTreeSet<_>>().len()!=k {
            return false;
        }
        for i in 0..k { for j in 0..k {
            let a=p.columns[i].1;let b=p.columns[j].1;let v=p.pairs[i][j];
            if v!=p.pairs[j][i]||v>a.min(b)||v<a.saturating_sub(p.n-b)
                ||(i==j&&v!=a){return false;}
        }}
        true
    }
    if !valid(prior,cap) || columns.len()!=eligible.min(cap) {return None;}
    let removed=delta.values().filter(|(a,b)|a.is_some()&&b.is_none()).count();
    let added=delta.values().filter(|(a,b)|a.is_none()&&b.is_some()).count();
    if prior.n.checked_sub(removed)?.checked_add(added)?!=n{return None;}
    let old=prior.columns.iter().enumerate().map(|(i,(c,_))|(c,i))
        .collect::<BTreeMap<_,_>>();
    let rank_changed=!columns.iter().map(|x|&x.0).eq(prior.columns.iter().map(|x|&x.0));
    let p=columns.len();
    let mut pairs=vec![vec![0;p];p];
    let retained=columns.iter().map(|(c,_)|old.get(c).copied()).collect::<Vec<_>>();
    for a in 0..p{for b in a..p{
        if let (Some(i),Some(j))=(retained[a],retained[b]){
            pairs[a][b]=prior.pairs[i][j];pairs[b][a]=pairs[a][b];
        }
    }}
    // Preserve the original sparse row-hit update economy: visit each
    // changed support once per sign, not each row again for every pair.
    for (before,_) in delta.values(){if let Some(row)=before{
        let hit=(0..p).filter(|&a|retained[a].is_some()&&row.contains(&columns[a].0))
            .collect::<Vec<_>>();
        for &a in &hit{for &b in &hit{pairs[a][b]=pairs[a][b].checked_sub(1)?;}}
    }}
    for (_,after) in delta.values(){if let Some(row)=after{
        let hit=(0..p).filter(|&a|retained[a].is_some()&&row.contains(&columns[a].0))
            .collect::<Vec<_>>();
        for &a in &hit{for &b in &hit{pairs[a][b]=pairs[a][b].checked_add(1)?;}}
    }}
    for a in 0..p{for b in a..p{
        if retained[a].is_none()||retained[b].is_none(){
            let count=intersection(&columns[a].0,&columns[b].0)?;
            pairs[a][b]=count;pairs[b][a]=count;
        }
    }}
    let next=BinaryPanelCheckpoint{n,eligible,columns,pairs};
    valid(&next,cap).then_some((next,rank_changed))
}

#[cfg(test)]
mod panel_transport_tests {
    use super::*;
    #[test]
    fn local_transport_uses_no_postings_for_retained_pairs() {
        let prior=BinaryPanelCheckpoint{n:3,eligible:2,columns:vec![("a",2),("b",1)],
            pairs:vec![vec![2,1],vec![1,1]]};
        let delta=CheckedRowDelta::from([(0,(Some(BTreeSet::from(["a"])),Some(BTreeSet::from(["b"]))))]);
        let (next,changed)=transport_binary_panel(&prior,3,2,vec![("b",2),("a",1)],2,&delta,
            |_,_|panic!("retained pairs must not reopen postings")).unwrap();
        assert!(changed);
        assert_eq!(next.pairs,vec![vec![2,1],vec![1,1]]);
        assert!(transport_binary_panel(&prior,4,2,vec![("b",2),("a",1)],2,&delta,
            |_,_|None).is_none());
    }
    #[test]
    fn entering_column_queries_only_new_pairs() {
        let prior=BinaryPanelCheckpoint{n:4,eligible:3,columns:vec![("a",3),("b",2)],
            pairs:vec![vec![3,1],vec![1,2]]};
        let delta=CheckedRowDelta::from([(0,(Some(BTreeSet::from(["a","b","c"])),Some(BTreeSet::from(["a","c"]))))]);
        let mut calls=Vec::new();
        let (next,changed)=transport_binary_panel(&prior,4,3,vec![("a",3),("c",2)],2,&delta,
            |a,b|{calls.push((*a,*b));Some(if a==b{2}else{1})}).unwrap();
        assert!(changed);
        assert_eq!(calls,vec![("a","c"),("c","c")]);
        assert_eq!(next.pairs,vec![vec![3,1],vec![1,2]]);
    }
}

#[cfg(test)]
mod tests{
    use super::*;

    #[test]
    fn signed_binary_moments_match_rebuild_for_all_two_row_three_feature_transitions(){
        // Each row is absent, empty, or one of seven nonempty supports.
        fn rows(mut code:usize)->BTreeMap<usize,BTreeSet<usize>>{
            let mut rows=BTreeMap::new();
            for o in 0..2{
                let state=code%9;code/=9;
                if state>0{
                    rows.insert(o,(0..3).filter(|&c|((state-1)&(1<<c))!=0).collect());
                }
            }
            rows
        }
        for cap in [0,1,2,3]{
            for a in 0..81{for b in 0..81{
                let old=rows(a);let new=rows(b);
                let mut index=IncrementalBinaryMoments::new(SharedIncidence::from_rows(old.clone()).unwrap(),cap);
                let delta=(0..2).filter(|o|old.get(o)!=new.get(o))
                    .map(|o|(o,(old.get(&o).cloned(),new.get(&o).cloned()))).collect();
                index.apply_checked_row_delta(&delta).unwrap();
                assert_eq!(index,IncrementalBinaryMoments::new(SharedIncidence::from_rows(new).unwrap(),cap));
            }}
        }
    }
    #[test]
    fn recorded_moment_checkpoint_reopens_ranked_support_and_refuses_invalid_marginals(){
        let i=SharedIncidence::from_rows([(0,BTreeSet::from(["a","b"])),(1,BTreeSet::from(["a"])),
            (2,BTreeSet::from(["b"])),(3,BTreeSet::new())]).unwrap();
        let original=IncrementalBinaryMoments::new(i.clone(),32);
        let saved=original.panel().checkpoint();
        assert_eq!(IncrementalBinaryMoments::restore_recorded(i.clone(),32,saved.clone()),Some(original));
        let mut bad=saved;bad.pairs[0][0]=0;
        assert!(IncrementalBinaryMoments::restore_recorded(i,32,bad).is_none());
    }
    #[test]
    fn stale_binary_moment_delta_refuses_without_mutation(){
        let mut i=IncrementalBinaryMoments::new(SharedIncidence::from_rows([(0,BTreeSet::from(["a"])),(1,BTreeSet::new())]).unwrap(),32);
        let old=i.clone();
        let d=CheckedRowDelta::from([(0,(Some(BTreeSet::new()),None))]);
        assert_eq!(i.apply_checked_row_delta(&d),None);
        assert_eq!(i,old);
    }
    #[test]
    fn signed_row_delta_preserves_empty_owners_and_exact_reverse_support(){
        let before=BTreeMap::from([(0,BTreeSet::from(["a","b"])),(1,BTreeSet::from(["a"])),(2,BTreeSet::new())]);
        let after=BTreeMap::from([(0,BTreeSet::from(["b","c"])),(1,BTreeSet::from(["a"])),(3,BTreeSet::new())]);
        let mut i=SharedIncidence::from_rows(before.clone()).unwrap();
        let delta=CheckedRowDelta::from([
            (0,(Some(before[&0].clone()),Some(after[&0].clone()))),
            (2,(Some(BTreeSet::new()),None)),
            (3,(None,Some(BTreeSet::new())))]);
        let mut bad=delta.clone();bad.get_mut(&0).unwrap().0=Some(BTreeSet::from(["b"]));
        let original=i.clone();
        assert!(i.apply_checked_row_delta(&bad).is_none());assert_eq!(i,original);
        assert_eq!(i.apply_checked_row_delta(&delta),Some(BTreeSet::from(["a","c"])));
        assert_eq!(i,SharedIncidence::from_rows(after).unwrap());
        let reverse=delta.into_iter().map(|(o,(a,b))|(o,(b,a))).collect();
        assert_eq!(i.apply_checked_row_delta(&reverse),Some(BTreeSet::from(["a","c"])));
        assert_eq!(i,original);
    }

    #[test]
    fn transpose_inverse_and_restriction_commute_with_original_rows(){
        let a=BTreeSet::from([("role",0),("role",1)]);
        let b=BTreeSet::from([("role",1),("negative",0)]);
        let empty=BTreeSet::new();
        let rows=[("a",a.clone()),("b",b.clone()),("empty",empty.clone())];
        let i=SharedIncidence::from_rows(rows.clone()).unwrap();
        assert_eq!(i.coordinates().len(),3);
        assert_eq!(i.owners_matching_all([&("role",1)]),BTreeSet::from(["a","b"]));
        assert_eq!(i.owners_matching_all([&("role",1),&("negative",0)]),BTreeSet::from(["b"]));
        assert!(i.owners_matching_all([&("unknown",0)]).is_empty());
        assert_eq!(i.owners_matching_all(std::iter::empty()),i.owners().clone());
        assert_eq!(i.row(&"a"),Some(a.clone()));
        assert_eq!(i.row(&"b"),Some(b));
        assert_eq!(i.row(&"empty"),Some(empty.clone()));
        assert_eq!(i.row(&"outside"),None);
        let selected=BTreeSet::from(["a","empty"]);
        let restricted=i.restrict(&selected).unwrap();
        assert_eq!(restricted,SharedIncidence::from_rows([("a",a),("empty",empty)]).unwrap());
        assert!(i.restrict(&BTreeSet::from(["outside"])).is_none());
        assert!(SharedIncidence::from_rows([rows[0].clone(),rows[0].clone()]).is_none());
    }
}

/// Directed, proof-bearing finite affected closure over the declared relation.
/// Formal owner: DASHI.Core.AffectedDependencyClosureExact. A path is
/// oriented prerequisite -> dependent. A reached root needs no edge.
/// Completeness is relative to the supplied postings; this does not prove
/// that producers registered every semantic dependency or create authority.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AffectedClosure<N: Ord, W> {
    pub roots: BTreeSet<N>,
    pub reached: BTreeSet<N>,
    pub predecessor: BTreeMap<N, (N, W)>,
    pub returned_edges: usize,
}

/// Each callback must return ALL outgoing registered edges, or fail if
/// its remaining edge allowance cannot hold them. Never return a partial
/// result as a closed cone. Each vertex is expanded once, including cycles.
/// The witness forest retains one exact path from a changed root per vertex.
pub fn try_affected_closure<N: Ord + Clone, W>(
    roots: BTreeSet<N>, max_nodes: usize, max_edges: usize,
    mut outgoing: impl FnMut(&N, usize) -> Result<Vec<(N, W)>, String>,
) -> Result<AffectedClosure<N, W>, String> {
    use std::collections::VecDeque;
    if roots.len() > max_nodes { return Err("affected root budget exceeded".into()); }
    let mut reached = roots.clone();
    let mut queue: VecDeque<_> = roots.iter().cloned().collect();
    let mut predecessor = BTreeMap::new();
    let mut returned_edges = 0usize;
    while let Some(source) = queue.pop_front() {
        let remaining = max_edges - returned_edges;
        let rows = outgoing(&source, remaining)?;
        if rows.len() > remaining { return Err("affected edge budget exceeded".into()); }
        returned_edges += rows.len();
        for (target, witness) in rows {
            if reached.contains(&target) { continue; }
            if reached.len() >= max_nodes { return Err("affected node budget exceeded".into()); }
            reached.insert(target.clone());
            predecessor.insert(target.clone(), (source.clone(), witness));
            queue.push_back(target);
        }
    }
    Ok(AffectedClosure { roots, reached, predecessor, returned_edges })
}

#[cfg(test)]
mod affected_closure_tests {
    use super::*;
    #[test]
    fn exhaustive_directed_closure_and_path_witnesses() {
        let pairs = [(0,1),(1,0),(1,2),(2,1),(2,3),(3,0),(0,3),(3,2)];
        for mask in 0..256usize {
            let edges: Vec<_> = pairs.iter().copied().enumerate()
                .filter(|(i,_)| mask & (1 << i) != 0).collect();
            for root_mask in 1..16usize {
                let roots: BTreeSet<_> = (0..4).filter(|i|root_mask & (1 << i) != 0).collect();
                let result = try_affected_closure(roots.clone(),4,8,|u,_|
                    Ok(edges.iter().filter(|(_, (a,_))|a==u)
                        .map(|(i,(_,b))|(*b,*i)).collect())).unwrap();
                let mut reference = roots.clone();
                loop {
                    let before = reference.clone();
                    for (_, (a,b)) in &edges { if before.contains(a) { reference.insert(*b); } }
                    if before == reference { break; }
                }
                assert_eq!(result.reached, reference);
                for mut node in result.reached.iter().copied() {
                    let mut steps = 0;
                    while !roots.contains(&node) {
                        let (prior, index) = result.predecessor[&node];
                        assert_eq!(pairs[index],(prior,node));
                        assert_ne!(mask & (1 << index),0);
                        node = prior; steps += 1; assert!(steps < 4);
                    }
                }
            }
        }
    }
    #[test]
    fn budget_and_provider_failure_never_return_closed_prefix() {
        let roots=BTreeSet::from([0]);
        assert!(try_affected_closure(roots.clone(),1,1,|_,_|Ok(vec![(1,())])).is_err());
        assert!(try_affected_closure(roots.clone(),2,0,|_,_|Ok(vec![(1,())])).is_err());
        assert!(try_affected_closure::<_,()>(roots,2,1,|_,_|Err("held posting".into())).is_err());
    }
}


/// Minimum group observer for the complete *observed* target incidence.
/// One group is an original signed support axis (including its residual
/// and availability), not an arbitrary individual bit. Distinct original
/// target rows must have distinct selected rows. Only the caller's admitted
/// train occurrence universe is used; no universal or heldout sufficiency.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct ObservedTargetPanel{
    pub mask:u16,
    pub distinct_rows:usize,
    pub difference_masks:usize,
    pub checked_pairs:usize,
}
impl<O:Ord+Clone,C:Ord+Clone> SharedIncidence<O,C>{
    pub fn minimum_observed_target_panel(&self,groups:usize,
        mut group:impl FnMut(&C)->Option<usize>,mandatory:u16,
        varying_authenticated:u16,max_groups:usize,max_pairs:usize)
        ->Result<Option<ObservedTargetPanel>,&'static str>{
        if groups==0||groups>13||max_groups==0||max_groups>groups{return Err("target panel budget")}
        let size=1usize<<groups;let all=(size-1) as u16;
        if mandatory&!all!=0||varying_authenticated&!all!=0||varying_authenticated==0{
            return Err("target panel required variation")
        }
        // Compress equal ORIGINAL rows first, then compare grouped
        // symmetric differences. All occurrence rows remain in self.
        let mut coordinates=BTreeMap::new();
        for c in self.coordinates.keys(){
            let g=group(c).ok_or("unowned target coordinate")?;
            if g>=groups{return Err("target coordinate group")}
            coordinates.insert(c.clone(),g);
        }
        let rows=self.rows.values().collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>();
        if rows.len()<2{return Err("collapsed target incidence")}
        let pairs=rows.len().checked_mul(rows.len()-1).ok_or("target pair overflow")?/2;
        if pairs>max_pairs{return Err("target pair budget")}
        let mut conflicts=vec![false;size];
        for i in 0..rows.len(){for j in i+1..rows.len(){
            let mut diff=0usize;
            for c in rows[i].symmetric_difference(rows[j]){diff|=1usize<<coordinates[c];}
            if diff==0{return Err("distinct target rows lost group support")}
            conflicts[diff]=true;
        }}
        let difference_masks=conflicts.iter().filter(|&&v|v).count();
        // Boolean subset transform: bad[complement(mask)] says that
        // some original distinct pair is invisible to this proposal.
        for bit in 0..groups{for m in 0..size{if m&(1<<bit)!=0{
            conflicts[m]|=conflicts[m^(1<<bit)];
        }}}
        let best=(1..size).map(|m|m as u16).filter(|&m|
            m&mandatory==mandatory&&m&varying_authenticated!=0&&m.count_ones() as usize<=max_groups&&
            !conflicts[(all^m) as usize]).min_by_key(|&m|(m.count_ones(),m));
        Ok(best.map(|mask|ObservedTargetPanel{mask,distinct_rows:rows.len(),
            difference_masks,checked_pairs:pairs}))
    }
}

#[cfg(test)]
mod observed_target_panel_tests{
    use super::*;
    #[test]
    fn exact_group_selection_preserves_observed_complete_rows(){
        let i=SharedIncidence::from_rows([
            (0,BTreeSet::from([(0,1),(1,1),(2,0)])),
            (1,BTreeSet::from([(0,2),(1,2),(2,0)])),
            (2,BTreeSet::from([(0,1),(1,1),(2,1)])),
            (3,BTreeSet::from([(0,2),(1,2),(2,1)])),
        ]).unwrap();
        let p=i.minimum_observed_target_panel(3,|c|Some(c.0),0,3,2,6).unwrap().unwrap();
        assert_eq!(p.mask,5);assert_eq!(p.distinct_rows,4);
        assert!(i.minimum_observed_target_panel(3,|c|Some(c.0),0,3,1,6).unwrap().is_none());
        assert!(i.minimum_observed_target_panel(3,|c|Some(c.0),0,3,3,5).is_err());
        assert_eq!(i.minimum_observed_target_panel(3,|c|Some(c.0),2,3,2,6).unwrap().unwrap().mask,6);
    }
}
