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
        let mut roots=changed.clone();
        roots.extend(added.iter().chain(removed).cloned().map(EnvelopeDependency::Projected));
        // Shared formal closure kernel; only projected row membership can
        // become an affected row. Source and discovery roots are not rows.
        let closure=sensiblaw_core::shared_incidence::try_affected_closure(
            roots,usize::MAX,usize::MAX,|d,_|Ok(
                self.dependency.owners_for(d).into_iter().flatten()
                    .cloned().map(|c|(EnvelopeDependency::Projected(c),())).collect()))
            .expect("in-memory declared postings and unbounded finite closure");
        closure.reached.into_iter().filter_map(|d|match d{
            EnvelopeDependency::Projected(c) if self.refs.contains_key(&c)||added.contains(&c)=>Some(c),
            _=>None,
        }).collect()
    }

    /// Strict signed topology receiver. Each changed owner supplies its old
    /// and new dependency row (None means absent, Some(empty) means present).
    /// Any owner whose definition changes is a root. Old-topology reachability
    /// then covers the union-topology cone: every new edge enters an already
    /// seeded changed owner. Unchanged rows keep the original receipt.
    /// Producer completeness and successor input authority are external.
    pub fn update_registered(&mut self,scope:&ConsumerFibreKey,prior:&str,next:String,
        changed:&BTreeSet<EnvelopeDependency<C>>,
        topology:&CheckedRowDelta<C,EnvelopeDependency<C>>,
        mut evaluate:impl FnMut(&C)->Result<ProjectedRow<C,A>,String>)
        ->Result<EnvelopeUpdate<C,A>,String>{
        if scope!=&self.scope || prior!=self.snapshot || next.trim().is_empty() || next==prior {
            return Err("foreign consumer or stale/invalid snapshot".into());
        }
        let mut roots=changed.clone();
        let mut added=BTreeSet::new();let mut removed=BTreeSet::new();
        for (c,(before,after)) in topology{
            if before==after||self.dependency.row(c).as_ref()!=before.as_ref(){
                return Err("invalid signed dependency definition inverse".into());
            }
            roots.insert(EnvelopeDependency::Projected(c.clone()));
            if before.is_none(){added.insert(c.clone());}
            if after.is_none(){removed.insert(c.clone());}
        }
        // Only local expected dependency rows, never the whole envelope.
        let affected=self.affected(&roots,&added,&removed);
        let mut expected=BTreeMap::new();
        for c in affected.difference(&removed){
            let deps=match topology.get(c){
                Some((_,after))=>after.clone(),
                None=>self.dependency.row(c),
            }.ok_or("missing successor dependency row")?;
            expected.insert(c.clone(),deps);
        }
        self.update(scope,prior,next,&roots,&added,&removed,|c|{
            let row=evaluate(c)?;
            if expected.get(c)!=Some(&row.dependencies){
                return Err("successor evaluator changed undeclared dependency definition".into());
            }
            Ok(row)
        })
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


// Original native identity-demand projection adapter. The PG producer owns
// typed row membership, original observed horizons, and common dependencies.
// The envelope consumes those rows; it does not derive or admit identity.
pub fn recompose_native_identity_projection(input:&serde_json::Value)->Result<serde_json::Value,String>{
    use serde_json::{json,Value};
    use sha2::{Digest,Sha256};
    type K=(i16,i64);
    type E=ProjectedEnvelope<K,i64>;
    type D=EnvelopeDependency<K>;
    fn text<'a>(v:&'a Value,k:&str)->Result<&'a str,String>{
        v[k].as_str().filter(|s|!s.trim().is_empty()).ok_or_else(||format!("missing {k}"))
    }
    fn key(v:&Value)->Result<K,String>{
        let k=v["target_kind"].as_i64().and_then(|x|i16::try_from(x).ok()).filter(|x|*x>0)
            .ok_or("invalid target kind")?;
        let id=v["target_id"].as_i64().filter(|x|*x>0).ok_or("invalid target id")?;
        Ok((k,id))
    }
    fn rows(v:&Value)->Result<BTreeMap<K,Value>,String>{
        let mut m=BTreeMap::new();
        for r in v.as_array().ok_or("missing producer rows")?{
            let k=key(r)?;
            if m.insert(k,r.clone()).is_some(){return Err("duplicate candidate".into());}
        }
        Ok(m)
    }
    fn receipt(row:&Value,context:&Value)->Result<String,String>{
        Ok(format!("recorded-identity-observation:sha256:{:x}",
            Sha256::digest(serde_json::to_vec(&json!([row,context])).map_err(|e|e.to_string())?)))
    }
    fn project(k:K,r:&Value,context:&Value,common:&str)->Result<ProjectedRow<K,i64>,String>{
        let outcome=&r["outcome"];
        let answer=match outcome["kind"].as_str(){
            Some("original_recorded_class")=>{
                let id=outcome["entity_id"].as_i64().filter(|id|*id>0).ok_or("invalid recorded class")?;
                if context["authority_usable"]==true{Some(id)}else{None}
            },
            Some("unresolved"|"conflicting"|"reported_refuted")=>None,
            _ if k==(0,0)=>None,
            _=>return Err("unknown original candidate outcome".into())
        };
        Ok(ProjectedRow{dependencies:BTreeSet::from([D::DiscoveryScope(common.into()),D::Projected(k)]),
            answer,original_receipt_ref:receipt(r,context)?})
    }
    if input["schema"]!="slr.native-identity-envelope-input.v1"{return Err("foreign producer schema".into());}
    let pin=text(input,"scope_ref")?;
    let s=&input["scope"];
    let demand=s["demand_id"].as_i64().filter(|n|*n>0).ok_or("invalid demand")?;
    let policy=s["policy"].as_str().ok_or("missing policy")?;
    let scope=ConsumerFibreKey{demand_ref:format!("{pin}:{demand}"),
        consumer_ref:text(s,"consumer")?.into(),query_ref:text(s,"query")?.into(),
        policy_ref:format!("original-policy:{policy}")};
    let prior=input["before_revision"].as_i64().filter(|n|*n>=0).ok_or("invalid prior revision")?;
    let next=input["after_revision"].as_i64().filter(|n|*n>=0).ok_or("invalid successor revision")?;
    let before_context=&input["before_context"];let after_context=&input["after_context"];
    let common_changed=before_context!=after_context;
    let old=rows(&input["before_rows"])?;let new=rows(&input["after_rows"])?;
    let mut declared=BTreeMap::new();
    for change in input["changes"].as_array().ok_or("missing signed changes")?{
        let k=key(change)?;
        if declared.insert(k,change).is_some(){return Err("duplicate signed coordinate".into());}
        if old.get(&k).unwrap_or(&Value::Null)!=&change["before"]
            ||new.get(&k).unwrap_or(&Value::Null)!=&change["after"]{
            return Err("signed coordinate does not invert original rows".into());
        }
    }
    let expected=old.keys().chain(new.keys()).copied().collect::<BTreeSet<_>>().into_iter()
        .filter(|k|common_changed||old.get(k)!=new.get(k)).collect::<BTreeSet<_>>();
    if expected!=declared.keys().copied().collect(){return Err("incomplete signed recorded delta".into());}
    let changed_revision=common_changed||!expected.is_empty();
    if (changed_revision&&prior.checked_add(1)!=Some(next))||(!changed_revision&&prior!=next){
        return Err("nonconsecutive recorded revision".into());
    }
    // An extra held coordinate explicitly represents unpaid outside-model
    // coverage. A constant recorded class is not a complete source answer.
    let sentinel=json!({"kind":"unpaid_coverage"});
    let common=format!("identity-discovery:{pin}");
    let make=|data:&BTreeMap<K,Value>,ctx:&Value,rev:i64|->Result<E,String>{
        let mut rs=data.iter().map(|(k,r)|Ok((*k,project(*k,r,ctx,&common)?)))
            .collect::<Result<Vec<_>,String>>()?;
        rs.push(((0,0),project((0,0),&sentinel,ctx,&common)?));
        E::new(scope.clone(),format!("{pin}:{rev}"),rs)
    };
    let mut envelope=make(&old,before_context,prior)?;
    let added=new.keys().filter(|k|!old.contains_key(*k)).copied().collect::<BTreeSet<K>>();
    let removed=old.keys().filter(|k|!new.contains_key(*k)).copied().collect::<BTreeSet<K>>();
    let mut evaluated=0;
    let mut held_rechecked=0;
    if changed_revision{
        let mut deps=expected.iter().copied().map(D::Projected).collect::<BTreeSet<_>>();
        if common_changed{deps.insert(D::DiscoveryScope(common.clone()));}
        let mut topology=CheckedRowDelta::new();
        for k in &added{
            topology.insert(*k,(None,Some(project(*k,&new[k],after_context,&common)?.dependencies)));
        }
        for k in &removed{
            topology.insert(*k,(Some(envelope.row(k).ok_or("missing prior member")?.dependencies),None));
        }
        let update=envelope.update_registered(&scope,&format!("{pin}:{prior}"),format!("{pin}:{next}"),
            &deps,&topology,|k|{
                if *k==(0,0){held_rechecked+=1;return project(*k,&sentinel,after_context,&common);}
                evaluated+=1;
                project(*k,new.get(k).ok_or("missing successor candidate")?,after_context,&common)
            })?;
        if update.evaluated!=evaluated+held_rechecked{return Err("envelope count mismatch".into());}
    }
    // This acceptance boundary still has the complete original inventory.
    // Verify the represented envelope, including the held coverage row,
    // against an independent cold invocation of the same projection.
    let verify_full=std::env::var("SLR_NATIVE_ENVELOPE_VERIFY_FULL").as_deref()==Ok("1");
    if verify_full&&envelope!=make(&new,after_context,next)?{return Err("recorded envelope parity failed".into());}
    let summary=envelope.summary();
    Ok(json!({"schema":"slr.native-identity-envelope-recomposition.v1","scope_ref":pin,
        "before_revision":prior,"after_revision":next,"represented":new.len(),
        "evaluated":evaluated,"retained":new.len()-evaluated,"added":added.len(),"removed":removed.len(),
        "held_coverage_coordinate":true,"held_rows":summary.held,
        "distinct_recorded_classes":summary.distinct_answers,"signed_recomposition_checked":true,
        "full_rebuild_reference_checked":verify_full,"cold_parity":if verify_full{Some(true)}else{None},
        "candidate_only":true,"production_coverage_paid":false,
        "source_correspondence_paid":false,"durable_admission_paid":false}))
}

#[cfg(test)]
mod native_identity_adapter_tests{
    use super::*;
    use serde_json::json;
    fn row(id:i64,entity:i64)->serde_json::Value{
        json!({"target_kind":1,"target_id":id,"outcome":{"kind":"original_recorded_class","entity_id":entity}})
    }
    #[test]
    fn original_signed_membership_recomposes_and_coverage_stays_held(){
        let a=row(1,9);let b=row(2,9);let c=row(3,7);
        let mut input=json!({"schema":"slr.native-identity-envelope-input.v1","scope_ref":"s",
            "scope":{"demand_id":1,"consumer":"c","query":"q","policy":""},
            "before_revision":1,"after_revision":2,
            "before_context":{"authority_usable":true},"after_context":{"authority_usable":true},
            "before_rows":[a,b],"after_rows":[b,c],
            "changes":[{"target_kind":1,"target_id":1,"before":a,"after":null},
                {"target_kind":1,"target_id":3,"before":null,"after":c}]});
        let r=recompose_native_identity_projection(&input).unwrap();
        assert_eq!(r["evaluated"],1);assert_eq!(r["retained"],1);
        assert_eq!(r["held_rows"],1);assert_eq!(r["durable_admission_paid"],false);
        input["changes"].as_array_mut().unwrap().pop();
        assert!(recompose_native_identity_projection(&input).is_err());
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

    #[test]
    fn registered_topology_change_wakes_new_dependents_and_retains_other_receipts(){
        let mut e=original();
        let untouched=e.row(&3).unwrap();
        let before=e.clone();
        let mut delta=CheckedRowDelta::new();
        delta.insert(1,(Some(e.row(&1).unwrap().dependencies),Some(BTreeSet::from([source("new")]))));
        let roots=BTreeSet::from([source("new")]);
        assert!(e.update_registered(&scope(),"s0","s1".into(),&roots,&delta,|c|
            Ok(row(Some(8),[],&format!("bad:{c}")))).is_err());
        assert_eq!(e,before);
        let update=e.update_registered(&scope(),"s0","s1".into(),&roots,&delta,|c|
            Ok(match *c{
                1=>row(Some(8),[source("new")],"n1"),
                2=>row(Some(8),[D::Projected(1)],"n2"),
                4=>row(Some(8),[D::Projected(2)],"n4"),
                _=>panic!("retained row evaluated"),
            })).unwrap();
        assert_eq!(update.affected,BTreeSet::from([1,2,4]));
        assert_eq!(e.row(&3),Some(untouched));
        assert_eq!(update.retained,1);
        assert!(e.update_registered(&scope(),"s1","s2".into(),&roots,&delta,|_|panic!("stale inverse")).is_err());
    }

    #[test]
    fn old_topology_closure_equals_union_when_every_edited_owner_is_seeded(){
        let edges=[(0u32,1u32),(0,2),(1,0),(1,2),(2,0),(2,1)];
        // Independent fixed-point receiver for the full union graph.
        fn reference(edges:&[(u32,u32)],mask:usize,roots:&BTreeSet<u32>)->BTreeSet<u32>{
            let mut reached=roots.clone();
            loop{
                let before=reached.clone();
                for (i,(a,b)) in edges.iter().enumerate(){
                    if mask&(1<<i)!=0&&before.contains(a){reached.insert(*b);}
                }
                if reached==before{return reached;}
            }
        }
        for old in 0..64usize{for new in 0..64usize{
            for roots in 0..8usize{
                let mut seeds=(0..3u32).filter(|i|roots&(1<<*i)!=0).collect::<BTreeSet<_>>();
                for (i,(_,b)) in edges.iter().enumerate(){
                    if (old^new)&(1<<i)!=0{seeds.insert(*b);}
                }
                let actual=sensiblaw_core::shared_incidence::try_affected_closure(
                    seeds.clone(),3,6,|a,_|Ok(edges.iter().enumerate()
                        .filter(|(i,(x,_))|old&(1<<*i)!=0&&x==a)
                        .map(|(i,(_,b))|(*b,i)).collect())).unwrap();
                assert_eq!(actual.reached,reference(&edges,old|new,&seeds));
            }
        }}
    }

}
