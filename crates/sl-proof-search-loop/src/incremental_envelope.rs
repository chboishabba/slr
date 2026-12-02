//! Sparse recomposition of the recorded consumer-local projected envelope.
//! Golden: FiniteConsumerCertificate.lean (retainedRefreshCheckParity,
//! incrementalEnvelopeConsumerClosed); Agda EditTransportLeafLocalityExact.
//! This is candidate accounting, not a production coverage licence.
//! The domain owner MUST enumerate a complete signed membership/input delta
//! and register positive, negative, cross-reading and discovery dependencies.
//! A callback must reopen original successor inputs, not infer truth here.

use sensiblaw_core::shared_incidence::{CheckedRowDelta,SharedIncidence};
use sensiblaw_evidential_reopen::{ConsumerFibreKey,SourceCoordinate};
use std::collections::{BTreeMap,BTreeSet};

#[derive(Debug,Clone,PartialEq,Eq,PartialOrd,Ord)]
pub enum EnvelopeDependency<C> {
    Source(SourceCoordinate),
    Projected(C),
    // Stable producer-owned scope, including previously absent observations.
    DiscoveryScope(String),
}

#[derive(Debug,Clone,PartialEq,Eq)]
pub struct ProjectedRow<C:Ord,A> {
    pub dependencies:BTreeSet<EnvelopeDependency<C>>,
    // None is held, NOT a negative or a value in the answer fibre.
    pub answer:Option<A>,
    pub original_receipt_ref:String,
}

#[derive(Debug,Clone,PartialEq,Eq)]
pub struct EnvelopeSummary<A> {
    pub rows:usize,
    pub held:usize,
    pub distinct_answers:usize,
    pub constant_candidate:Option<A>,
    pub candidate_only:bool,
    pub production_coverage_paid:bool,
    pub source_correspondence_paid:bool,
}

#[derive(Debug,Clone,PartialEq,Eq)]
pub struct EnvelopeUpdate<C:Ord,A> {
    pub before_snapshot:String,
    pub after_snapshot:String,
    pub affected:BTreeSet<C>,
    pub evaluated:usize,
    pub retained:usize,
    pub added:usize,
    pub removed:usize,
    pub summary:EnvelopeSummary<A>,
}

#[derive(Debug,Clone,PartialEq,Eq)]
pub struct ProjectedEnvelope<C:Ord,A:Ord> {
    scope:ConsumerFibreKey,
    snapshot:String,
    dependency:SharedIncidence<C,EnvelopeDependency<C>>,
    answers:SharedIncidence<C,Option<A>>,
    refs:BTreeMap<C,String>,
}

impl<C:Ord+Clone,A:Ord+Clone> ProjectedEnvelope<C,A> {
    pub fn new(scope:ConsumerFibreKey,snapshot:String,
        rows:impl IntoIterator<Item=(C,ProjectedRow<C,A>)>) -> Result<Self,String> {
        if snapshot.trim().is_empty() ||
           [&scope.demand_ref,&scope.consumer_ref,&scope.query_ref,&scope.policy_ref]
             .iter().any(|r|r.trim().is_empty()) {
            return Err("missing consumer scope or snapshot".into());
        }
        let mut refs=BTreeMap::new();
        let mut dependency=Vec::new();
        let mut answers=Vec::new();
        for (c,row) in rows {
            Self::validate_row(&row)?;
            if refs.insert(c.clone(),row.original_receipt_ref).is_some(){
                return Err("duplicate projected coordinate".into());
            }
            dependency.push((c.clone(),row.dependencies));
            answers.push((c,BTreeSet::from([row.answer])));
        }
        Ok(Self{scope,snapshot,refs,
            dependency:SharedIncidence::from_rows(dependency).ok_or("duplicate dependency row")?,
            answers:SharedIncidence::from_rows(answers).ok_or("duplicate answer row")?})
    }

    fn validate_row(row:&ProjectedRow<C,A>)->Result<(),String>{
        if row.original_receipt_ref.trim().is_empty() {
            return Err("missing original row receipt".into());
        }
        if row.dependencies.iter().any(|d|match d {
            EnvelopeDependency::Source(s)=>s.stable_ref.trim().is_empty(),
            EnvelopeDependency::DiscoveryScope(s)=>s.trim().is_empty(),
            EnvelopeDependency::Projected(_)=>false,
        }) {return Err("empty dependency coordinate".into());}
        Ok(())
    }

    pub fn row(&self,c:&C)->Option<ProjectedRow<C,A>>{
        Some(ProjectedRow{
            dependencies:self.dependency.row(c)?,
            answer:self.answers.row(c)?.into_iter().next()?,
            original_receipt_ref:self.refs.get(c)?.clone(),
        })
    }

    pub fn summary(&self)->EnvelopeSummary<A>{
        let held=self.answers.owners_for(&None).map_or(0,|s|s.len());
        let distinct_answers=self.answers.coordinates().len()-if held>0{1}else{0};
        let constant_candidate=if held==0 && distinct_answers==1 {
            self.answers.coordinates().keys().next().cloned().flatten()
        }else{None};
        EnvelopeSummary{rows:self.refs.len(),held,distinct_answers,
            constant_candidate,candidate_only:true,production_coverage_paid:false,source_correspondence_paid:false}
    }

    /// Reverse closure on the retained topology. Additions/removals and
    /// declared changed row definitions seed the cone too. Cycles terminate;
    /// the domain callback, not this index, owns successor fixed-point values.
    /// The result is a sound overapproximation only under dependency coverage.
    pub fn affected(&self,changed:&BTreeSet<EnvelopeDependency<C>>,
        added:&BTreeSet<C>,removed:&BTreeSet<C>)->BTreeSet<C>{
        let mut pending=changed.clone();
        pending.extend(added.iter().chain(removed).cloned().map(EnvelopeDependency::Projected));
        let mut seen=BTreeSet::new();
        let mut affected=BTreeSet::new();
        while let Some(d)=pending.pop_first(){
            if !seen.insert(d.clone()){continue;}
            if let EnvelopeDependency::Projected(c)=&d {
                if self.refs.contains_key(c)||added.contains(c){affected.insert(c.clone());}
            }
            if let Some(owners)=self.dependency.owners_for(&d){
                for c in owners {
                    if affected.insert(c.clone()){
                        pending.insert(EnvelopeDependency::Projected(c.clone()));
                    }
                }
            }
        }
        affected
    }

    /// Pure in-memory transaction: stage every affected successor row before
    /// changing anything; retained rows are neither read nor evaluated.
    /// A failed callback, stale snapshot or invalid membership delta is a hold.
    /// Caller must supply a same-snapshot domain evaluator and complete delta;
    /// this function never establishes these external premises by itself.
    pub fn update(&mut self,scope:&ConsumerFibreKey,prior:&str,next:String,
        changed:&BTreeSet<EnvelopeDependency<C>>,added:&BTreeSet<C>,
        removed:&BTreeSet<C>,
        mut evaluate:impl FnMut(&C)->Result<ProjectedRow<C,A>,String>)
        ->Result<EnvelopeUpdate<C,A>,String>{
        if scope!=&self.scope || prior!=self.snapshot || next.trim().is_empty() || next==prior {
            return Err("foreign consumer or stale/invalid snapshot".into());
        }
        if added.iter().any(|c|self.refs.contains_key(c)) ||
           removed.iter().any(|c|!self.refs.contains_key(c)){
            return Err("invalid signed membership delta".into());
        }
        let affected=self.affected(changed,added,removed);
        let retained=self.refs.len()-affected.iter().filter(|c|self.refs.contains_key(*c)).count();
        let mut deps=CheckedRowDelta::new();
        let mut answers=CheckedRowDelta::new();
        let mut refs=BTreeMap::new();
        let mut evaluated=0;
        for c in &affected{
            let before=self.row(c);
            let after=if removed.contains(c){None}else{
                let row=evaluate(c)?;
                Self::validate_row(&row)?;
                evaluated+=1;
                Some(row)
            };
            deps.insert(c.clone(),(before.as_ref().map(|r|r.dependencies.clone()),
                after.as_ref().map(|r|r.dependencies.clone())));
            answers.insert(c.clone(),(before.as_ref().map(|r|BTreeSet::from([r.answer.clone()])),
                after.as_ref().map(|r|BTreeSet::from([r.answer.clone()]))));
            refs.insert(c.clone(),after.map(|r|r.original_receipt_ref));
        }
        // Both old inverses are checked before mutation. The two private
        // incidence indices share exactly the same owner universe.
        if deps.iter().any(|(c,(old,_))|self.dependency.row(c).as_ref()!=old.as_ref()) ||
           answers.iter().any(|(c,(old,_))|self.answers.row(c).as_ref()!=old.as_ref()){
            return Err("stale local inverse".into());
        }
        self.dependency.apply_checked_row_delta(&deps).expect("checked private dependency inverse");
        self.answers.apply_checked_row_delta(&answers).expect("checked private answer inverse");
        for (c,r) in refs{
            if let Some(r)=r{self.refs.insert(c,r);}else{self.refs.remove(&c);}
        }
        let before_snapshot=std::mem::replace(&mut self.snapshot,next.clone());
        Ok(EnvelopeUpdate{before_snapshot,after_snapshot:next,affected,evaluated,retained,
            added:added.len(),removed:removed.len(),summary:self.summary()})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sensiblaw_evidential_reopen::SourceCoordinateKind;
    type D=EnvelopeDependency<u32>;
    type E=ProjectedEnvelope<u32,i32>;
    fn scope()->ConsumerFibreKey{
        ConsumerFibreKey{demand_ref:"d".into(),consumer_ref:"c".into(),query_ref:"q".into(),policy_ref:"p".into()}
    }
    fn source(s:&str)->D{
        D::Source(SourceCoordinate{kind:SourceCoordinateKind::Evidence,stable_ref:s.into()})
    }
    fn row(a:Option<i32>,deps:impl IntoIterator<Item=D>,receipt:&str)->ProjectedRow<u32,i32>{
        ProjectedRow{answer:a,dependencies:deps.into_iter().collect(),original_receipt_ref:receipt.into()}
    }
    fn original()->E{
        E::new(scope(),"s0".into(),[
            (1,row(Some(7),[D::DiscoveryScope("event".into())],"r1")),
            (2,row(Some(7),[D::Projected(1)],"r2")),
            (3,row(Some(7),[source("unrelated")],"r3")),
            (4,row(None,[D::Projected(2)],"r4")),
        ]).unwrap()
    }
    #[test]
    fn signed_scope_delta_matches_full_rebuild_without_touching_retained_rows(){
        let mut e=original();
        let untouched=e.row(&3).unwrap();
        let rows=BTreeMap::from([
            (1,row(Some(8),[source("arrived")],"n1")),
            (2,row(Some(8),[D::Projected(1)],"n2")),
            (3,untouched.clone()),
            (5,row(Some(7),[D::Projected(2)],"n5")),
        ]);
        let mut visited=BTreeSet::new();
        let r=e.update(&scope(),"s0","s1".into(),
            &BTreeSet::from([D::DiscoveryScope("event".into())]),
            &BTreeSet::from([5]),&BTreeSet::from([4]),|c|{
                assert!(visited.insert(*c));Ok(rows[c].clone())
            }).unwrap();
        assert_eq!(visited,BTreeSet::from([1,2,5]));
        assert_eq!(r.affected,BTreeSet::from([1,2,4,5]));
        assert_eq!((r.evaluated,r.retained,r.added,r.removed),(3,1,1,1));
        assert_eq!(e.row(&3),Some(untouched));
        assert_eq!(e,E::new(scope(),"s1".into(),rows).unwrap());
        assert_eq!(r.summary.distinct_answers,2);
        assert_eq!(r.summary.constant_candidate,None);
    }
    #[test]
    fn hold_empty_disagreement_and_constancy_are_distinct(){
        let mut e=original();
        assert_eq!(e.summary().held,1);
        assert_eq!(e.summary().constant_candidate,None);
        let r=e.update(&scope(),"s0","s1".into(),&BTreeSet::new(),
            &BTreeSet::new(),&BTreeSet::from([4]),|_|panic!("deleted row must not execute")).unwrap();
        assert_eq!(r.summary.constant_candidate,Some(7));
        let r=e.update(&scope(),"s1","s2".into(),&BTreeSet::new(),
            &BTreeSet::new(),&BTreeSet::from([1,2,3]),|_|panic!("deleted rows must not execute")).unwrap();
        assert_eq!(r.summary.rows,0);
        assert_eq!(r.summary.constant_candidate,None);
    }
    #[test]
    fn zero_wake_stale_and_partial_failure_are_atomic(){
        let mut e=original();
        let before=e.clone();
        let d=BTreeSet::from([D::DiscoveryScope("event".into())]);
        assert!(e.update(&scope(),"wrong","s1".into(),&d,&BTreeSet::new(),&BTreeSet::new(),|_|panic!("stale")).is_err());
        assert!(e.update(&scope(),"s0","s1".into(),&d,&BTreeSet::new(),&BTreeSet::new(),|c|
            if *c==1{Ok(row(Some(8),[],"new"))}else{Err("held evaluator".into())}).is_err());
        assert_eq!(e,before);
        let r=e.update(&scope(),"s0","s1".into(),&BTreeSet::from([source("other")]),
            &BTreeSet::new(),&BTreeSet::new(),|_|panic!("no wake")).unwrap();
        assert_eq!(r.evaluated,0);assert_eq!(r.retained,4);
    }
    #[test]
    fn dependency_cycle_terminates_and_missing_coordinate_insertion_wakes(){
        let mut e=E::new(scope(),"s0".into(),[
            (1,row(Some(1),[D::Projected(2)],"a")),
            (2,row(Some(1),[D::Projected(1),D::Projected(9)],"b")),
        ]).unwrap();
        let r=e.update(&scope(),"s0","s1".into(),&BTreeSet::new(),
            &BTreeSet::from([9]),&BTreeSet::new(),|c|Ok(row(Some(2),[],&format!("r{c}")))).unwrap();
        assert_eq!(r.affected,BTreeSet::from([1,2,9]));
        assert_eq!(r.summary.constant_candidate,Some(2));
    }
    #[test]
    fn exhaustive_three_row_signed_membership_and_answer_delta_parity(){
        // Each coordinate is absent, held, answer 0 or answer 1.
        // Enumerate every pair of 3-coordinate snapshots. The original
        // independently rebuilt envelope is the differential referee.
        fn states(mut code:u32)->[u32;3] {
            let mut out=[0;3];
            for x in &mut out{*x=code%4;code/=4;}
            out
        }
        fn rows(state:[u32;3])->BTreeMap<u32,ProjectedRow<u32,i32>>{
            state.into_iter().enumerate().filter_map(|(i,x)|{
                let c=i as u32;
                match x {
                    0=>None,
                    _=>Some((c,row(if x==1{None}else{Some((x-2) as i32)},
                         [source(&format!("source:{c}"))],&format!("receipt:{c}:{x}"))))
                }
            }).collect()
        }
        for before in 0..64{
            for after in 0..64{
                let a=states(before);let b=states(after);
                let original=rows(a);let successor=rows(b);
                let mut e=E::new(scope(),"s0".into(),original.clone()).unwrap();
                let added=(0..3u32).filter(|c|a[*c as usize]==0&&b[*c as usize]!=0).collect();
                let removed=(0..3u32).filter(|c|a[*c as usize]!=0&&b[*c as usize]==0).collect();
                let changed=(0..3u32).filter(|c|a[*c as usize]!=b[*c as usize])
                    .map(|c|source(&format!("source:{c}"))).collect();
                let expected=(0..3u32).filter(|c|a[*c as usize]!=b[*c as usize]&&b[*c as usize]!=0)
                    .collect::<BTreeSet<_>>();
                let mut seen=BTreeSet::new();
                let report=e.update(&scope(),"s0","s1".into(),&changed,&added,&removed,|c|{
                    assert!(seen.insert(*c));Ok(successor[c].clone())
                }).unwrap();
                assert_eq!(seen,expected);
                assert_eq!(report.evaluated,expected.len());
                assert_eq!(e,E::new(scope(),"s1".into(),successor).unwrap());
                assert!(!report.summary.production_coverage_paid);
                assert!(!report.summary.source_correspondence_paid);
            }
        }
    }

}
