//! Native family/workbench operations over existing PG owners.
use sensiblaw_pg_source_store::{
    load_database_config,run_persisted_relational_family,inspect_persisted_relational_family,
    prepare_relational_family_revision,publish_relational_family_revision,inspect_relational_family_revision,
    apply_persisted_review_command,ReviewAction,ReviewCommand,load_rel_acceptance_corpus,
    seed_relational_pnf_pair,seed_relational_pnf_pair_scoped,inspect_recorded_family_parity,inspect_family_local_corpus,
};
fn print_json<T:serde::Serialize>(value:&T)->Result<(),String>{
    // Stream JSON instead of allocating another potentially multi-GB string.
    use std::io::Write;
    let progress=sensiblaw_core::progress::Progress::new("relational-json-output","bytes",None);
    struct Counted<'a,W>{inner:W,bytes:usize,progress:&'a sensiblaw_core::progress::Progress}
    impl<W:Write> Write for Counted<'_,W>{
        fn write(&mut self,buf:&[u8])->std::io::Result<usize>{
            let n=self.inner.write(buf)?;
            self.bytes=self.bytes.saturating_add(n);
            self.progress.update(self.bytes,"bytes accepted by output buffer");
            Ok(n)
        }
        fn flush(&mut self)->std::io::Result<()>{self.inner.flush()}
    }
    let stdout=std::io::stdout();
    // Count at the buffered writer's downstream boundary, not per JSON token.
    let counted=Counted{inner:stdout.lock(),bytes:0,progress:&progress};
    let mut writer=std::io::BufWriter::with_capacity(65536,counted);
    serde_json::to_writer_pretty(&mut writer,value).map_err(|e|e.to_string())?;
    writer.write_all(b"\n").map_err(|e|e.to_string())?;
    writer.flush().map_err(|e|e.to_string())?;
    progress.finish("complete",&format!("output_bytes={}",writer.get_ref().bytes));
    Ok(())
}

/// Project the exact native family residuals into the existing proof-search
/// frontier. Acquisition completion is not semantic payment: it defers the
/// old residual for reviewed re-entry. No similarity score is a proof input.
fn family_research_frontier_native(family:&sensiblaw_pg_source_store::PersistedRelationalFamily)
    ->Result<(sensiblaw_proof_search_loop::frontier::ProofFrontier,Vec<serde_json::Value>),String>{
    use sensiblaw_proof_search_loop::frontier::{ProofFrontier,ProofResidual,ResidualStatus};
    use std::collections::BTreeSet;
    use sha2::{Digest,Sha256};
    use serde_json::json;
    let p=&family.projection;
    if !p.candidate_only || p.formal_consumer_equivalence_paid
        || p.all_live_reading_coverage_paid || p.creates_edit_authority
        || family.creates_access_authority || family.applies_external_edit {
        return Err("promotion-bearing family".into());
    }
    let mut frontier=ProofFrontier{consumer_ref:p.consumer_ref.clone(),
        frontier_ref:format!("frontier:relational:{}",family.family_ref),residuals:vec![],
        satisfied_payment_refs:vec![],contested_coordinate_refs:vec![],
        authority_blocked_refs:vec![],authority:"experimental_candidate_only"};
    let mut inverse=Vec::new();
    let mut seen=BTreeSet::new();
    for pair in &p.directed_comparisons {
        let c=&pair.comparison;
        if c.consumer_ref!=p.consumer_ref || c.creates_semantic_authority
            || c.claim_truth_promoted || c.merges_sources || c.proves_independence {
            return Err("wrong consumer or comparison promotion".into());
        }
        for (ordinal,r) in c.residuals.iter().enumerate(){
            let mut demands=p.acquisition_demands.iter().filter(|d|
                d.obligation.comparison_ref==c.comparison_ref &&
                d.obligation.residual_obligation_ref==r.obligation_ref &&
                d.exact_residuals.contains(r));
            let d=demands.next().ok_or("missing exact acquisition demand")?;
            if demands.next().is_some() || !d.obligation.candidate_only
                || d.obligation.creates_semantic_authority || d.obligation.claim_truth_promoted {
                return Err("ambiguous or promoted acquisition demand".into());
            }
            let mut lifecycles=family.acquisition_lifecycles.iter()
                .filter(|l|l.obligation_ref==d.obligation.obligation_ref);
            let l=lifecycles.next().ok_or("missing durable acquisition lifecycle")?;
            if lifecycles.next().is_some(){return Err("ambiguous lifecycle".into());}
            let encoded=serde_json::to_vec(&(&c.comparison_ref,ordinal,r))
                .map_err(|e|e.to_string())?;
            let residual_ref=format!("residual:relational:sha256:{:x}",Sha256::digest(encoded));
            if !seen.insert(residual_ref.clone()){return Err("duplicate exact residual".into());}
            let mut dependencies:BTreeSet<String>=d.obligation.source_revision_refs.iter().cloned().collect();
            dependencies.extend(d.obligation.dependency_target_refs.iter().cloned());
            dependencies.extend([c.comparison_ref.clone(),d.obligation.obligation_ref.clone(),
                d.obligation.authority_or_access_constraint_ref.clone()]);
            dependencies.extend(r.left_ref.iter().chain(r.right_ref.iter()).cloned());
            let deferred=family.superseded_by.is_some() || l.terminal_update.is_some();
            let status=if deferred{ResidualStatus::Underidentified}else{ResidualStatus::Open};
            frontier.residuals.push(ProofResidual{residual_ref:residual_ref.clone(),
                proposition_ref:format!("consumer-obligation:{}",r.obligation_ref),
                producer_class_ref:"producer:relational-discriminator".into(),
                jurisdiction_ref:None,authority_requirement_ref:None,salience:1,
                dependency_refs:dependencies.into_iter().collect(),status});
            inverse.push(json!({"residual_ref":residual_ref,"comparison_ref":c.comparison_ref,
                "ordinal":ordinal,"exact_residual":r,"obligation":d.obligation,
                "lifecycle":l,"requires_reviewed_reentry":deferred}));
        }
    }
    Ok((frontier,inverse))
}
fn family_research_frontier(family:&sensiblaw_pg_source_store::PersistedRelationalFamily)
    ->Result<serde_json::Value,String>{
    use sensiblaw_proof_search_loop::{frontier::ResidualStatus,hypothesis::families_for_frontier};
    use serde_json::json;
    let (frontier,inverse)=family_research_frontier_native(family)?;
    let residuals:Vec<_>=frontier.residuals.iter().map(|r|json!({
        "residual_ref":r.residual_ref,"proposition_ref":r.proposition_ref,
        "producer_class_ref":r.producer_class_ref,"dependency_refs":r.dependency_refs,
        "status":if r.status==ResidualStatus::Open{"open"}else{"underidentified"}
    })).collect();
    let hypotheses:Vec<_>=families_for_frontier(&frontier).iter().map(|h|json!({
        "hypothesis_ref":h.hypothesis_ref,"residual_ref":h.residual_ref,
        "target_proposition_ref":h.target_proposition_ref,"kind":format!("{:?}",h.kind),
        "candidate_only":true
    })).collect();
    Ok(json!({"schema":"slr.relational-research-frontier.v1","family_ref":family.family_ref,
        "consumer_ref":frontier.consumer_ref,"frontier_ref":frontier.frontier_ref,
        "superseded_by":family.superseded_by,"residuals":residuals,"inverse":inverse,
        "hypotheses":hypotheses,"satisfied_payment_refs":frontier.satisfied_payment_refs,
        "candidate_only":true,"formal_consumer_equivalence_paid":false,
        "world_truth_paid":false,"creates_access_authority":false,"writes_database":false,
        "planning_inputs_required":["consumer-owned lexical contexts","declared calibrated values","local index","research world snapshot"]}))
}



/// Existing proof-search frontier owns candidate generation. Reentry does not
/// mark a missing proof satisfied and does not infer authority from review.
fn signed_frontier_hypotheses(raw:&serde_json::Value)->Result<serde_json::Value,String>{
    use sensiblaw_proof_search_loop::{frontier::{ProofFrontier,ProofResidual,ResidualStatus},
        hypothesis::families_for_frontier};
    use std::collections::BTreeSet;
    use serde_json::json;
    let consumer=raw["consumer_ref"].as_str().ok_or("missing consumer")?;
    let query=raw["query_ref"].as_str().ok_or("missing query")?;
    let mut frontier=ProofFrontier{consumer_ref:consumer.into(),
        frontier_ref:format!("frontier:signed:{}",raw["capsule_digest"].as_str().ok_or("missing capsule")?),
        residuals:vec![],satisfied_payment_refs:vec![],contested_coordinate_refs:vec![],
        authority_blocked_refs:vec![],authority:"experimental_candidate_only"};
    for row in raw["obligations"].as_array().ok_or("missing exact obligations")?{
        let id=row["obligation_ref"].as_str().ok_or("missing obligation")?;
        let reason=row["reason"].as_str().ok_or("missing discriminator")?;
        let producer=match reason{
            "independent_pair_evidence_required"=>"producer:formal-referee",
            "source_consumer_coverage_required"=>"producer:source-consumer-coverage",
            "signed_support_discriminator_required"=>"producer:relational-discriminator",
            "inconsistent_selector_answer"=>"producer:source-binding-repair",
            _=>return Err("unknown query obligation".into())
        };
        if row["candidate_only"]!=true||row["paid"]!=false{return Err("promotion-bearing obligation".into());}
        let mut deps=BTreeSet::from([query.to_owned(),id.to_owned()]);
        for key in ["pair_ref","left_selector_ref","right_selector_ref","selector_ref",
            "forward_comparison_ref","backward_comparison_ref"]{
            if let Some(v)=row[key].as_str(){deps.insert(v.into());}
        }
        if let Some(refs)=row["existing_residual_refs"].as_array(){
            for r in refs{deps.insert(r.as_str().ok_or("invalid residual ref")?.into());}
        }
        frontier.residuals.push(ProofResidual{residual_ref:id.into(),proposition_ref:query.into(),
            producer_class_ref:producer.into(),jurisdiction_ref:None,authority_requirement_ref:None,
            salience:1,dependency_refs:deps.into_iter().collect(),status:ResidualStatus::Open});
    }
    let hypotheses=families_for_frontier(&frontier).into_iter().map(|h|json!({
        "hypothesis_ref":h.hypothesis_ref,"residual_ref":h.residual_ref,
        "kind":format!("{:?}",h.kind),"producer_class_ref":h.producer_class_ref,
        "candidate_only":true})).collect::<Vec<_>>();
    let residuals=frontier.residuals.iter().map(|r|json!({"residual_ref":r.residual_ref,
        "producer_class_ref":r.producer_class_ref,"dependency_refs":r.dependency_refs,
        "status":"open"})).collect::<Vec<_>>();
    Ok(json!({"frontier_ref":frontier.frontier_ref,"residuals":residuals,"hypotheses":hypotheses,
        "satisfied_payment_refs":[],"candidate_only":true,"executes_acquisition":false}))
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct LocalCalibration {
    family_ref:String,
    consumer_ref:String,
    minimum_expected_reduction:u64,
    hypotheses:std::collections::BTreeMap<String,LocalHypothesisCalibration>,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct LocalHypothesisCalibration {
    calibration_ref:String,
    expected_residual_reduction:u64,
    discriminative_value:u64,
    authority_fitness:u64,
    novelty:u64,
    coverage_gain:u64,
    local_bytes_read_cost:u64,
    parser_pnf_cost:u64,
    semantic_assessment_cost:u64,
    operator_review_cost:u64,
    // Explicit additional terms, never inferred evidence or a semantic licence.
    target_terms:Vec<String>,
    discriminator_terms:Vec<String>,
}

/// Local operator-only research over the original persisted text. Without
/// explicit calibration execute the existing lexical candidate retrieval,
/// but do not rank it, claim a separator or create executable provider routes.
fn inspect_local_research(config:&sensiblaw_pg_source_store::DatabaseConfig,
    family_ref:&str,calibration:Option<LocalCalibration>)->Result<serde_json::Value,String>{
    use sensiblaw_proof_search_loop::{local::{LocalIndex,LocalDocument},
        world::ResearchWorldSnapshot,hypothesis::{families_for_frontier,SearchHypothesisKind},
        planner::{QueryLexicalContext,synthesize_queries,execute_local_candidates,deterministic_query_key},
        engine::{DeclaredResearchValue,plan_local_frontier_research},
        frontier::{frontier_pareto,select_frontier_move}};
    use std::collections::{BTreeMap,BTreeSet};
    use serde_json::json;
    let (family,corpus)=inspect_family_local_corpus(config,family_ref).map_err(|e|e.to_string())?;
    let (frontier,inverse)=family_research_frontier_native(&family)?;
    let hypotheses=families_for_frontier(&frontier);
    let mut index=LocalIndex::default();
    let mut texts=BTreeMap::new();
    let mut source_manifest=Vec::new();
    for (source,text) in corpus{
        source_manifest.push(json!({"document_ref":source.document_ref,"source_revision_ref":source.source_revision_ref,
            "content_digest_ref":source.content_digest_ref,"source_family":source.source_family_ref}));
        texts.insert(source.source_revision_ref.clone(),text.clone());
        index.insert(LocalDocument{document_ref:source.document_ref,source_revision_ref:source.source_revision_ref,
            jurisdiction_ref:None,court_ref:None,date_ref:None,canonical_text:text,citation_refs:vec![]});
    }
    let world=ResearchWorldSnapshot{snapshot_ref:format!("local-family-corpus:{family_ref}"),
        authority:"experimental_candidate_only",..Default::default()};
    if let Some(c)=&calibration{
        let expected:BTreeSet<_>=hypotheses.iter().map(|h|h.hypothesis_ref.as_str()).collect();
        if c.family_ref!=family_ref||c.consumer_ref!=frontier.consumer_ref||
            c.hypotheses.keys().map(String::as_str).collect::<BTreeSet<_>>()!=expected{
            return Err("calibration must bind exactly to the current open hypothesis universe".into());
        }
    }
    let mut contexts=BTreeMap::new();let mut values=BTreeMap::new();
    let mut seeds=Vec::new();let mut deferred=Vec::new();
    for h in &hypotheses{
        let row=inverse.iter().find(|r|r["residual_ref"].as_str()==Some(h.residual_ref.as_str()))
            .ok_or("missing native inverse")?;
        let pair=family.projection.directed_comparisons.iter().find(|p|
            row["comparison_ref"].as_str()==Some(p.comparison.comparison_ref.as_str()))
            .ok_or("missing native comparison")?;
        let obs=&family.projection.sources.iter().find(|s|s.selector_ref==pair.left_selector_ref)
            .ok_or("missing source")?.observation;
        let owner=obs.parser_or_producer_ref.strip_prefix("db-parser:").ok_or("not a checked native parser")?;
        let prefix=format!("candidate-pnf-db:{owner}:");
        let mut parts=obs.predicate_candidate_ref.strip_prefix(prefix.as_str()).ok_or("foreign predicate coordinate")?.split(':');
        let _ordinal=parts.next().ok_or("missing token ordinal")?.parse::<u32>().map_err(|e|e.to_string())?;
        let start=parts.next().ok_or("missing span start")?.parse::<usize>().map_err(|e|e.to_string())?;
        let end=parts.next().ok_or("missing span end")?.parse::<usize>().map_err(|e|e.to_string())?;
        if end<=start||parts.next().is_some(){return Err("invalid predicate span".into());}
        let text=texts.get(&obs.source_revision_ref).ok_or("missing original source bytes")?;
        let literal=text.chars().skip(start).take(end-start).collect::<String>();
        if literal.chars().count()!=end-start||!literal.chars().any(char::is_alphanumeric){
            return Err("predicate has no bounded searchable literal".into());
        }
        let mut ctx=QueryLexicalContext{target_phrases:vec![literal.clone()],..Default::default()};
        if let Some(c)=&calibration{
            let v=&c.hypotheses[&h.hypothesis_ref];
            if v.calibration_ref.trim().is_empty()||v.target_terms.iter().chain(v.discriminator_terms.iter()).any(|t|t.trim().is_empty()){
                return Err("invalid declared lexical or calibration coordinate".into());
            }
            ctx.target_terms=v.target_terms.clone();
            match h.kind{
                SearchHypothesisKind::Support=>ctx.support_terms=v.discriminator_terms.clone(),
                SearchHypothesisKind::Defeater=>ctx.defeater_terms=v.discriminator_terms.clone(),
                SearchHypothesisKind::Comparator=>ctx.comparator_terms=v.discriminator_terms.clone(),
                SearchHypothesisKind::Contradiction=>ctx.contradiction_terms=v.discriminator_terms.clone(),
                SearchHypothesisKind::AuthorityTreatment=>ctx.treatment_terms=v.discriminator_terms.clone(),
                SearchHypothesisKind::TerminologyExpansion=>ctx.target_terms.extend(v.discriminator_terms.clone()),
            }
            let mut value=DeclaredResearchValue{expected_residual_reduction:v.expected_residual_reduction,
                discriminative_value:v.discriminative_value,authority_fitness:v.authority_fitness,
                novelty:v.novelty,coverage_gain:v.coverage_gain,execution_cost:Default::default(),
                calibration_ref:v.calibration_ref.clone()};
            value.execution_cost.local_bytes_read_cost=v.local_bytes_read_cost;
            value.execution_cost.parser_pnf_cost=v.parser_pnf_cost;
            value.execution_cost.semantic_assessment_cost=v.semantic_assessment_cost;
            value.execution_cost.operator_review_cost=v.operator_review_cost;
            values.insert(h.hypothesis_ref.clone(),value);
        }
        seeds.push(json!({"hypothesis_ref":h.hypothesis_ref,"source_revision_ref":obs.source_revision_ref,
            "predicate_candidate_ref":obs.predicate_candidate_ref,"literal":literal,"span":[start,end],
            "candidate_only":true}));
        contexts.insert(h.hypothesis_ref.clone(),ctx);
    }
    let mut retrieval=Vec::new();
    let mut queries=BTreeMap::new();
    for h in &hypotheses{
        for q in synthesize_queries(h,&contexts[&h.hypothesis_ref],&world){
            let key=deterministic_query_key(&q);
            let entry=queries.entry(key).or_insert_with(||(q.clone(),Vec::<String>::new()));
            entry.1.push(h.hypothesis_ref.clone());
        }
    }
    for (key,(query,owners)) in queries{
        for x in execute_local_candidates(&index,&[query]){
            let passages:Vec<_>=x.passages.iter().map(|p|json!({"document_ref":p.document_ref,
                "source_revision_ref":p.source_revision_ref,"matched_expression_ref":p.matched_expression_ref,
                "candidate_only":p.candidate_only})).collect();
            if passages.is_empty(){deferred.extend(owners.iter().cloned());}
            retrieval.push(json!({"query_key":key,"hypothesis_refs":owners,"passages":passages,
                "network_requests":x.network_requests,"candidate_only":true}));
        }
    }
    let calibrated=calibration.is_some();
    let (planned,pareto,selected)=if let Some(c)=calibration{
        let moves=plan_local_frontier_research(&frontier,&world,&index,&contexts,&values)
            .map_err(|e|format!("{e:?}"))?;
        let candidates:Vec<_>=moves.iter().map(|m|m.frontier_move.clone()).collect();
        let pareto:Vec<_>=frontier_pareto(&frontier,&candidates,c.minimum_expected_reduction)
            .iter().map(|m|m.move_.move_ref.clone()).collect();
        let selected=select_frontier_move(&frontier,&candidates,c.minimum_expected_reduction)
            .map(|m|m.move_.move_ref.clone());
        let planned:Vec<_>=moves.iter().map(|m|json!({"move_ref":m.frontier_move.move_.move_ref,
            "query_key":m.query_key,"target_residual_refs":m.target_residual_refs,
            "supporting_hypothesis_refs":m.supporting_hypothesis_refs,
            "declared_calibration_ref":m.frontier_move.move_.calibration_ref,
            "expected_whole_frontier_reduction":m.frontier_move.expected_whole_frontier_reduction,
            "candidate_only":true})).collect();
        (planned,pareto,selected)
    }else{(vec![],vec![],None)};
    Ok(json!({"schema":"slr.relational-local-research.v1","family_ref":family_ref,
        "consumer_ref":frontier.consumer_ref,"frontier_ref":frontier.frontier_ref,
        "source_manifest":source_manifest,"lexical_seeds":seeds,"retrieval":retrieval,
        "no_hit_hypothesis_refs":deferred,"planned_moves":planned,"pareto_move_refs":pareto,
        "selected_move_ref":selected,"scope":"selected persisted generic source revisions only",
        "retrieval_limitations":["source-local predicate literal seeds, not proposition correspondence","no separately loaded citations or world vocabulary","no provider dispatch; additional calibrated discriminator terms required for ranked planning"],
        "calibration_is_operator_declared":calibrated,"candidate_only":true,"network_requests":0,
        "creates_access_authority":false,"world_truth_paid":false,"formal_consumer_equivalence_paid":false,
        "writes_database":false,"provider_acquisition_executed":false}))
}


fn diagnostic_lane(kind:&sensiblaw_pg_source_store::ResidualKind,unobserved_context:bool,
    recorded_transport:bool)->(&'static str,&'static str){
    use sensiblaw_pg_source_store::ResidualKind::*;
    if unobserved_context{return ("unavailable_observation","reopen_native_context_producers");}
    match kind{
        UnalignedPredicate|UnalignedRoleFiller if recorded_transport=>
            ("recorded_correspondence_unlicensed","consumer_factorisation_or_semantic_review"),
        UnalignedPredicate|UnalignedRoleFiller|UnalignedType=>
            ("correspondence_ambiguity","typed_candidate_retrieval_and_discriminator"),
        MissingRequiredRole|MissingRoleTypeEvidence=>
            ("unavailable_observation","reopen_native_role_evidence"),
        MissingProvenance=>("provenance_gap","reopen_source_owner"),
        RoleTypeContractPressure=>("semantic_discriminator","consumer_role_type_review"),
        UnresolvedPolarity=>("semantic_discriminator","signed_source_reading_review"),
        ScopeMismatch|TimeMismatch|ModalityMismatch|QuantifierMismatch|
        AttributionMismatch|OntologyMismatch|LanguageMismatch=>
            ("context_discriminator","consumer_context_review"),
    }
}

/// Mabo-style source -> observation -> comparison -> exact residual ->
/// obligation/review/hypothesis/route ancestry, derived from the existing
/// reopened family only. This is a workbench projection, not another store,
/// formal demand constructor, search scheduler or access authority.
fn family_investigation_projection(family:&sensiblaw_pg_source_store::PersistedRelationalFamily)
    ->Result<serde_json::Value,String>{
    use sensiblaw_pg_source_store::{route_frontier_dispositions,potential_reopening_cone};
    use sensiblaw_proof_search_loop::hypothesis::families_for_frontier;
    use std::collections::{BTreeMap,BTreeSet};
    use serde_json::json;
    let (frontier,inverse)=family_research_frontier_native(family)?;
    let hypotheses=families_for_frontier(&frontier);
    let p=&family.projection;
    let mut edges=BTreeSet::<(String,String,String)>::new();
    let mut edge=|from:&str,to:&str,relation:&str|{
        edges.insert((from.to_owned(),to.to_owned(),relation.to_owned()));
    };
    for s in &p.sources{
        edge(&s.observation.source_revision_ref,&s.observation.observation_ref,"source_observation");
        edge(&s.observation.observation_ref,&s.selector_ref,"observation_selector");
    }
    for pair in &p.directed_comparisons{
        edge(&pair.left_selector_ref,&pair.comparison.comparison_ref,"left_input");
        edge(&pair.right_selector_ref,&pair.comparison.comparison_ref,"right_input");
    }
    let mut rows=Vec::new();
    let mut counts=BTreeMap::<&str,usize>::new();
    let mut routes=BTreeMap::new();
    for q in &family.durable_acquisition_queues{
        let disposition=route_frontier_dispositions(&q.obligation,&q.routes).map_err(|e|e.to_string())?;
        if routes.insert(q.obligation.obligation_ref.as_str(),(q,disposition)).is_some(){
            return Err("duplicate durable acquisition queue".into());
        }
    }
    for item in &inverse{
        let residual_ref=item["residual_ref"].as_str().ok_or("missing residual ref")?;
        let comparison_ref=item["comparison_ref"].as_str().ok_or("missing comparison ref")?;
        let ordinal=item["ordinal"].as_u64().ok_or("missing residual ordinal")? as usize;
        let pair=p.directed_comparisons.iter().find(|c|c.comparison.comparison_ref==comparison_ref)
            .ok_or("missing comparison")?;
        let r=pair.comparison.residuals.get(ordinal).ok_or("missing residual")?;
        let obligation_ref=item["obligation"]["obligation_ref"].as_str().ok_or("missing obligation")?;
        let (queue,dispositions)=routes.get(obligation_ref).ok_or("missing durable queue")?;
        let mut reviews=family.residual_review_items.iter().filter(|v|
            v.obligation_ref==obligation_ref && v.comparison_ref==comparison_ref && v.exact_residuals.contains(r));
        let review=reviews.next().ok_or("missing exact review")?;
        if reviews.next().is_some()||!review.candidate_only{return Err("ambiguous or promoted review".into());}
        let lifecycle=family.acquisition_lifecycles.iter().find(|l|l.obligation_ref==obligation_ref)
            .ok_or("missing lifecycle")?;
        let unobserved=r.obligation_ref.strip_prefix("consumer:context-unobserved:")
            .is_some_and(|axis|pair.unobserved_required_context_axes.iter().any(|a|a==axis));
        let transport:Vec<_>=p.declared_transport_meet.rows.iter()
            .filter(|row|row.complete_declared_coordinate_transport)
            .flat_map(|row|row.matches.iter())
            .filter(|m|m.from_selector_ref==pair.left_selector_ref && m.to_selector_ref==pair.right_selector_ref
                && r.left_ref.as_deref()==Some(m.from.value_ref.as_str())
                && r.right_ref.as_deref()==Some(m.to.value_ref.as_str())
                && matches!(m.from.axis.as_str(),"predicate"|"role"))
            .collect();
        let (lane,next_owner)=diagnostic_lane(&r.kind,unobserved,!transport.is_empty());
        *counts.entry(lane).or_default()+=1;
        edge(comparison_ref,residual_ref,"exact_comparison_residual");
        edge(residual_ref,obligation_ref,"residual_requires_investigation");
        edge(obligation_ref,&review.review_item_ref,"obligation_review");
        for q in &queue.routes{edge(obligation_ref,&q.route_ref,"candidate_route");}
        let related_hypotheses:Vec<_>=hypotheses.iter().filter(|h|h.residual_ref==residual_ref)
            .map(|h|{edge(residual_ref,&h.hypothesis_ref,"candidate_hypothesis");h.hypothesis_ref.clone()}).collect();
        let route_state=if family.superseded_by.is_some(){"superseded_family"}
            else if lifecycle.terminal_update.is_some(){"terminal_acquisition_requires_reviewed_reentry"}
            else if queue.routes.is_empty(){"no_candidate_routes"}
            else if lifecycle.effective_executable_frontier_route_refs.is_empty(){"no_executable_frontier_routes"}
            else{"executable_candidates_require_governed_dispatch"};
        rows.push(json!({"residual_ref":residual_ref,"comparison_ref":comparison_ref,
            "ordinal":ordinal,"left_selector_ref":pair.left_selector_ref,"right_selector_ref":pair.right_selector_ref,
            "exact_residual":r,"obligation_ref":obligation_ref,"review":review,
            "lifecycle":lifecycle,"diagnostic_lane":lane,"suggested_existing_producer":next_owner,
            "recorded_transport_matches":transport,"hypothesis_refs":related_hypotheses,
            "route_state":route_state,"route_dispositions":dispositions,
            "formal_route_eligible":false,"candidate_only":true,"residual_paid":false}));
    }
    drop(edge);
    let deps:Vec<_>=edges.iter().map(|(a,b,_)|(a.clone(),b.clone())).collect();
    let sources:BTreeSet<_>=p.sources.iter().map(|s|s.observation.source_revision_ref.as_str()).collect();
    let cones=sources.into_iter().map(|s|potential_reopening_cone(s,&deps))
        .collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
    let graph_edges:Vec<_>=edges.into_iter().map(|(a,b,r)|json!({"from_ref":a,"to_ref":b,"relation":r})).collect();
    Ok(json!({"schema":"slr.relational-investigation.v1","family_ref":family.family_ref,
        "consumer_ref":p.consumer_ref,"frontier_ref":frontier.frontier_ref,
        "superseded_by":family.superseded_by,"gap_rows":rows,"gap_counts":counts,
        "dependency_edges":graph_edges,"potential_reopening_cones":cones,
        "existing_source_reopening":p.potential_reopening_by_source,
        "derived_only":true,"challengeable":true,"candidate_only":true,
        "creates_graph_edges":false,"creates_actual_reopening":false,
        "formal_consumer_equivalence_paid":false,"world_truth_paid":false,
        "creates_access_authority":false,"provider_acquisition_executed":false,
        "writes_database":false}))
}

#[cfg(test)]
mod investigation_diagnostic_tests{
    use super::*;
    use sensiblaw_pg_source_store::ResidualKind::*;
    #[test]
    fn recorded_match_routes_to_factorisation_not_formal_or_semantic_payment(){
        assert_eq!(diagnostic_lane(&UnalignedPredicate,false,true).0,"recorded_correspondence_unlicensed");
        assert_eq!(diagnostic_lane(&UnalignedPredicate,false,false).0,"correspondence_ambiguity");
        assert_eq!(diagnostic_lane(&TimeMismatch,true,false).0,"unavailable_observation");
        assert_eq!(diagnostic_lane(&TimeMismatch,false,false).0,"context_discriminator");
        assert_eq!(diagnostic_lane(&UnresolvedPolarity,false,false).0,"semantic_discriminator");
    }
}


#[derive(serde::Deserialize,serde::Serialize)]
#[serde(deny_unknown_fields)]
struct NativeChartRequest {
    revision:String,run:String,document:String,snapshot:String,packet_digest:String,batches:Vec<String>,
}
#[derive(serde::Deserialize,serde::Serialize)]
#[serde(deny_unknown_fields)]
struct HeterogeneousSelectionRequest {
    indexed_receipt_path:String,consumer_ref:String,indexed_member_ref:String,other_relation_ref:String,
    article:NativeChartRequest,other:NativeChartRequest,context_axes:Vec<String>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    article_parser_run_ref:Option<String>,
}
fn bounded_json<T:serde::de::DeserializeOwned>(path:&str,max:u64)->Result<T,String>{
    use std::io::Read;
    let file=std::fs::File::open(path).map_err(|e|e.to_string())?;
    let mut bytes=Vec::new();
    file.take(max+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
    if bytes.len() as u64>max{return Err("bounded input exceeded".into());}
    serde_json::from_slice(&bytes).map_err(|e|e.to_string())
}

/// Full recorded checked book rows deliberately have no numeric token IDs.
/// Reopen their exact original parser predicate rather than trying to
/// transport through a historical bounded numeric packet.
fn checked_book_role_inverse(row:&serde_json::Value,observation:&serde_json::Value)->Result<(),String>{
    use serde_json::{json,Value};
    let original=&row["original_relation"];
    if original["projection_policy"]!="checked-direct-dependency-v2"||
        original["predicate_candidate_ref"]!=observation["predicate_candidate_ref"]{
        return Err("checked book predicate coordinate mismatch".into());
    }
    let roles=row["role_inverse"].as_array().ok_or("missing original book roles")?;
    let refs=original["role_refs"].as_array().ok_or("missing original role references")?;
    let checked=observation["role_bindings"].as_array().ok_or("missing checked role bindings")?;
    if roles.len()!=refs.len()||refs.len()!=checked.len()+1||refs.is_empty(){
        return Err("checked book role cardinality mismatch".into());
    }
    for (i,(role,reference)) in roles.iter().zip(refs).enumerate(){
        if role["original_role"]["role"]!=reference["role"]||
            role["original_role"]["occurrence"]!=reference["occurrence"]||
            role["original_atom"]["candidate_ref"]!=reference["candidate_ref"]||
            !role["numeric_token_id"].is_null(){
            return Err("original direct-child inverse mismatch".into());
        }
        if i==0{
            if reference["role"]!="head"||reference["candidate_ref"]!=observation["predicate_candidate_ref"]{
                return Err("checked head mismatch".into());
            }
        }else{
            let dep=reference["role"].as_str().ok_or("invalid dependency")?;
            if checked[i-1]!=json!({"role_ref":format!("syntax:{dep}"),
                "filler_candidate_ref":reference["candidate_ref"],"occurrence":reference["occurrence"]}){
                return Err("checked child incidence mismatch".into());
            }
        }
    }
    let metadata=original["native_metadata_refs"].as_array().ok_or("missing original metadata")?;
    let reopened=observation["native_metadata_refs"].as_array().ok_or("missing checked metadata")?;
    if !metadata.iter().all(|r|r.as_str().is_some()&&reopened.contains(r))||
        reopened.iter().filter(|v|v.as_str().is_some_and(|s|s.starts_with("syntax:")))
            .cloned().collect::<Vec<Value>>()!=*metadata{
        return Err("checked predicate metadata changed".into());
    }
    Ok(())
}

/// Exact coordinate cardinality in the full indexed event lane. Preserve
/// repeated records at the same source occurrence rather than choosing one.
fn indexed_head_coordinate_count(receipt:&serde_json::Value,member:&serde_json::Value)
    ->Result<usize,String>{
    use sensiblaw_proof_search_loop::world_observation::indexed_inventory_observations;
    let inventory=indexed_inventory_observations(receipt).map_err(|e|format!("{e:?}"))?;
    let predicate=&member["original"]["predicate"];
    let coordinate=|p:&serde_json::Value|->Result<(u64,u64,String),String>{
        let a=p["start_char"].as_u64().ok_or("missing indexed start")?;
        let b=p["end_char"].as_u64().ok_or("missing indexed end")?;
        let s=p["surface"].as_str().ok_or("missing indexed literal")?;
        if a>=b||s.chars().count() as u64!=b-a{return Err("invalid indexed span".into());}
        Ok((a,b,s.to_owned()))
    };
    let target=coordinate(predicate)?;
    let mut count=0;
    for m in inventory.members.iter().filter(|m|m.lane=="article_lanes:event_candidates"){
        if coordinate(&m.original["predicate"])?==target{count+=1;}
    }
    if count==0{return Err("indexed occurrence missing".into());}
    Ok(count)
}
fn reopen_checked_article_head(config:&sensiblaw_pg_source_store::DatabaseConfig,
    request:&HeterogeneousSelectionRequest,receipt:&serde_json::Value,member:&serde_json::Value)
    ->Result<(Vec<serde_json::Value>,serde_json::Value),String>{
    use serde_json::json;
    let parser=request.article_parser_run_ref.as_deref().filter(|s|!s.trim().is_empty())
        .ok_or("explicit original article parser run required")?;
    let revision=receipt["inventory"]["article_revision"].as_str().ok_or("missing indexed revision")?;
    let sha=receipt["source_sha256"].as_str().ok_or("missing indexed source digest")?;
    if revision!=request.article.revision||request.article.document!=format!("document:sha256:{sha}"){
        return Err("indexed article source differs from explicit chart".into());
    }
    let count=indexed_head_coordinate_count(receipt,member)?;
    let p=&member["original"]["predicate"];
    let start=p["start_char"].as_u64().and_then(|x|u32::try_from(x).ok()).ok_or("invalid article start")?;
    let end=p["end_char"].as_u64().and_then(|x|u32::try_from(x).ok()).ok_or("invalid article end")?;
    let literal=p["surface"].as_str().ok_or("missing article literal")?;
    let discovery=sensiblaw_pg_source_store::discover_checked_predicate(config,revision,sha,start,end,literal,Some(parser))
        .map_err(|e|e.to_string())?;
    let mut inverses=Vec::new();
    let candidates=discovery["candidates"].as_array().ok_or("missing article checked candidates")?;
    for d in candidates{
        let obs=&d["observation"];
        // The persisted article carrier currently records the coarse family
        // as `document`, even for Wikimedia article observations.  Bind the
        // source by its exact revision, digest, parser and Wikimedia provider
        // provenance instead of rejecting a valid carrier on that label.
        if d["parser_run_ref"]!=parser||obs["source_revision_ref"]!=revision||
            !obs["native_metadata_refs"].as_array().is_some_and(|r|r.iter().any(|x|x=="native-source-provider:provider:wikimedia:wikipedia-api"))||
            !obs["provenance_refs"].as_array().is_some_and(|r|r.iter().any(|x|x==&format!("sha256:{sha}"))){
            return Err("article checked predicate source mismatch".into());
        }
        inverses.push(json!({"coordinate_status":if count==1&&discovery["status"]=="unique_checked_candidate"&&
                discovery["truncated"]==false&&candidates.len()==1{"unique_coordinate_match"}else{"ambiguous_coordinate_match"},
            "indexed_count":count,"native_count":candidates.len(),"batch_ref":d["batch_ref"],
            "predicate_candidate_ref":d["predicate_candidate_ref"],"observation":obs,
            "original_checked_discovery":d,"numeric_token_inverse_paid":false}));
    }
    Ok((inverses,discovery))
}
/// Build explicit input coordinates from the immutable manifest and a
/// caller-selected occurrence pair. No chart guesses or automatic pair choice.
fn prepare_checked_paged_request(receipt_path:&str,root:&str,digest:&str,left:&str,right:&str,
    article_parser:&str,axes:&str)->Result<HeterogeneousSelectionRequest,String>{
    use serde_json::Value;
    use sha2::{Digest,Sha256};
    let parse=|s:&str|s.parse::<usize>().map_err(|e|e.to_string());
    let pair=crate::relational_pages::pair_coordinates(std::path::Path::new(root),digest,parse(left)?,parse(right)?)?;
    let receipt:Value=bounded_json(receipt_path,64*1024*1024)?;
    let hash=format!("sha256:{:x}",Sha256::digest(serde_json::to_vec(&receipt).map_err(|e|e.to_string())?));
    if pair["left_receipt_digest"]!=hash||pair["left_source"]["revision"]!=receipt["inventory"]["article_revision"]||
        pair["left_source"]["sha256"]!=receipt["source_sha256"]||article_parser.trim().is_empty()||
        pair["right_source"]["scope"]!="complete_recorded_checked_pnf_batches"{
        return Err("foreign indexed receipt or incomplete recorded book scope".into());
    }
    let coord=|v:&Value|v.as_str().filter(|s|!s.is_empty()).map(str::to_owned).ok_or("missing manifest coordinate".to_owned());
    let r=&pair["right_source"];
    let context_axes:Vec<String>=serde_json::from_str(axes).map_err(|e|e.to_string())?;
    Ok(HeterogeneousSelectionRequest{
        indexed_receipt_path:receipt_path.into(),consumer_ref:coord(&pair["consumer_ref"])?,
        indexed_member_ref:coord(&pair["indexed_member_ref"])?,other_relation_ref:coord(&pair["other_relation_ref"])?,
        article:NativeChartRequest{revision:coord(&pair["left_source"]["revision"])?,
            document:format!("document:sha256:{}",coord(&pair["left_source"]["sha256"])?),
            run:String::new(),snapshot:String::new(),packet_digest:String::new(),batches:vec![]},
        other:NativeChartRequest{revision:coord(&r["revision"])?,run:coord(&r["numeric_run_ref"])?,
            document:coord(&r["document_ref"])?,snapshot:coord(&r["snapshot_ref"])?,packet_digest:coord(&r["packet_sha256"])?,
            batches:vec![]},context_axes,article_parser_run_ref:Some(article_parser.into())
    })
}

fn select_checked_full_book_pair(config:&sensiblaw_pg_source_store::DatabaseConfig,
    request:&HeterogeneousSelectionRequest,receipt:&serde_json::Value,
    article_transport:Option<&serde_json::Value>,predicates:&serde_json::Value)->Result<serde_json::Value,String>{
    use serde_json::{json,Value};
    use sha2::{Digest,Sha256};
    use sensiblaw_proof_search_loop::world_observation::{
        inspect_heterogeneous_predicate_overlap,inspect_indexed_native_predicate_meet};
    let overlap=inspect_heterogeneous_predicate_overlap(receipt,predicates,&request.consumer_ref)
        .map_err(|e|format!("{e:?}"))?;
    let article=if let Some(transport)=article_transport{
        if transport["source_coordinate_meet"]["native_source_family"]!="wiki"{return Err("foreign article source family".into());}
        Some(inspect_indexed_native_predicate_meet(receipt,transport,&request.consumer_ref).map_err(|e|format!("{e:?}"))?)
    }else{None};
    if predicates["scope"]!="complete_recorded_checked_pnf_batches"||
        predicates["historical_packet_anchor_reopened"]!=true||
        predicates["full_inventory_is_historical_packet"]!=false||
        predicates["source_revision_ref"]!=request.other.revision||
        predicates["numeric_run_ref"]!=request.other.run||
        predicates["document_ref"]!=request.other.document||
        predicates["snapshot_ref"]!=request.other.snapshot||
        predicates["packet_sha256"]!=request.other.packet_digest||
        overlap["left_source"]["sha256"]==overlap["right_source"]["sha256"]{
        return Err("invalid full checked book source scope".into());
    }
    let member=|key:&str,id:&str|->Result<(usize,Value),String>{
        let mut hits=overlap[key].as_array().ok_or("missing overlap lane")?.iter().enumerate()
            .filter(|(_,r)|r["member_ref"]==id);
        let (i,r)=hits.next().ok_or("member unavailable")?;
        if hits.next().is_some(){return Err("ambiguous original member".into());}
        Ok((i,r.clone()))
    };
    let (li,left)=member("left_members",&request.indexed_member_ref)?;
    let (ri,right)=member("right_members",&request.other_relation_ref)?;
    let contains=|g:&Value,k:&str,i:usize|g[k].as_array().is_some_and(|a|
        a.iter().any(|v|v.as_u64()==Some(i as u64)));
    let shared=overlap["feature_groups"].as_array().ok_or("missing feature groups")?.iter()
        .filter(|g|contains(g,"left_members",li)&&contains(g,"right_members",ri))
        .map(|g|json!({"axis":g["axis"],"value":g["value"],"left_posting_count":g["left_members"].as_array().map(Vec::len),
            "right_posting_count":g["right_members"].as_array().map(Vec::len),"status":g["status"],"semantic_alignment_paid":false}))
        .collect::<Vec<_>>();
    let mut left_inverse=Vec::new();
    let mut article_discovery=Value::Null;
    if let Some(article)=article{
    for row in article["coordinates"].as_array().ok_or("missing indexed meet")?{
        let indexed=row["indexed"].as_array().ok_or("missing indexed coordinates")?;
        if !indexed.iter().any(|r|r["request_ref"]==request.indexed_member_ref){continue;}
        let native=row["native"].as_array().ok_or("missing native coordinates")?;
        for n in native.iter().filter(|r|r["kind"]=="checked_predicate"){
            left_inverse.push(json!({"coordinate_status":row["status"],"indexed_count":indexed.len(),"native_count":native.len(),
                "batch_ref":n["original"]["batch_ref"],"predicate_candidate_ref":n["original"]["checked_observation"]["predicate_candidate_ref"],
                "observation":n["original"]["checked_observation"],"original_transport":n["original"]}));
        }
    }
    }else{
        (left_inverse,article_discovery)=reopen_checked_article_head(config,request,receipt,&left)?;
    }
    let row=&right["original"];
    let head=row["role_inverse"].as_array().ok_or("missing full book role inverse")?.iter()
        .filter(|r|r["original_role"]["role"]=="head").collect::<Vec<_>>();
    if head.len()!=1{return Err("invalid checked book head cardinality".into());}
    let atom=&head[0]["original_atom"];
    let strval=|v:&Value|v.as_str().filter(|s|!s.is_empty()).map(str::to_owned).ok_or("missing checked source coordinate".to_owned());
    let span=|v:&Value|v.as_u64().and_then(|n|u32::try_from(n).ok()).ok_or("invalid checked source span".to_owned());
    let parser=strval(&predicates["parser_run_ref"])?;
    let discovery=sensiblaw_pg_source_store::discover_checked_predicate(config,
        &request.other.revision,&strval(&predicates["source_sha256"])?,
        span(&atom["span"][0])?,span(&atom["span"][1])?,&strval(&atom["text"])?,Some(&parser))
        .map_err(|e|e.to_string())?;
    let mut holds=Vec::new();
    if shared.is_empty(){holds.push("no_shared_retrieval_feature");}
    if left_inverse.len()!=1||left_inverse[0]["coordinate_status"]!="unique_coordinate_match"||
        left_inverse[0]["indexed_count"]!=1||left_inverse[0]["native_count"]!=1{
        holds.push("article_checked_predicate_inverse_not_unique");
    }
    let mut right_inverse=Vec::new();
    if discovery["status"]=="unique_checked_candidate"&&discovery["truncated"]==false{
        let d=&discovery["candidates"][0];
        if d["batch_ref"]!=row["original_relation"]["batch_ref"]||
            d["predicate_candidate_ref"]!=row["original_relation"]["predicate_candidate_ref"]||
            d["predicate_candidate_ref"]!=atom["candidate_ref"]||
            d["parser_run_ref"]!=parser||
            d["region_ref"]!=atom["original_token_coordinate"]["region_ref"]{
            return Err("full book discovery differs from recorded original predicate".into());
        }
        checked_book_role_inverse(row,&d["observation"])?;
        right_inverse.push(json!({"batch_ref":d["batch_ref"],"predicate_candidate_ref":d["predicate_candidate_ref"],
            "observation":d["observation"],"original_checked_discovery":d,
            "numeric_token_inverse_paid":false,"checked_original_role_inverse":row["role_inverse"]}));
    }else{holds.push("other_checked_predicate_inverse_not_unique");}
    let digest=format!("sha256:{:x}",Sha256::digest(serde_json::to_vec(&(
        &overlap["left_receipt_digest"],&overlap["right_receipt_digest"],&request.consumer_ref,
        &request.indexed_member_ref,&request.other_relation_ref,&left_inverse,&right_inverse,&shared,&discovery,&article_discovery)).map_err(|e|e.to_string())?));
    Ok(json!({"schema":"slr.heterogeneous-native-selection.v1","consumer_ref":request.consumer_ref,
        "selection_ref":format!("selection:{digest}"),"left_receipt_digest":overlap["left_receipt_digest"],
        "right_receipt_digest":overlap["right_receipt_digest"],"left_source":overlap["left_source"],"right_source":overlap["right_source"],
        "left_member":left,"right_member":right,"shared_features":shared,"left_inverse":left_inverse,"right_inverse":right_inverse,
        "left_checked_discovery":article_discovery,"right_checked_discovery":discovery,"holds":holds,"candidate_selector_ready":holds.is_empty(),
        "right_inverse_policy":"checked-original-parser-not-numeric-prefix","candidate_only":true,
        "semantic_alignment_paid":false,"source_independence_paid":false,"formal_consumer_equivalence_paid":false,
        "world_truth_paid":false,"original_checker_replayed":false,"writes_database":false}))
}

fn inspect_heterogeneous_selection(config:&sensiblaw_pg_source_store::DatabaseConfig,
    request:&HeterogeneousSelectionRequest)->Result<serde_json::Value,String>{
    for chart in [&request.article,&request.other]{
        if (request.article_parser_run_ref.is_none()&&chart.batches.is_empty())||chart.batches.len()>4096||
            chart.batches.iter().any(|r|r.trim().is_empty()||r.len()>2048){
            return Err("invalid bounded native chart batches".into());
        }
    }
    let receipt:serde_json::Value=bounded_json(&request.indexed_receipt_path,64*1024*1024)?;
    let transport=|c:&NativeChartRequest|sensiblaw_pg_source_store::read_article_numeric_predicate_transport(
        config,&c.revision,&c.batches,&c.run,&c.document,&c.snapshot,&c.packet_digest).map_err(|e|e.to_string());
    let article=if request.article_parser_run_ref.is_some(){None}else{Some(transport(&request.article)?)};
    let c=&request.other;
    let predicates=sensiblaw_pg_source_store::query_native_original_relations(
        config.database_url(),&c.run,&c.document,&c.snapshot,&c.packet_digest,"predicate").map_err(|e|e.to_string())?;
    let mut selected=if predicates["scope"]=="complete_recorded_checked_pnf_batches"{
        select_checked_full_book_pair(config,request,&receipt,article.as_ref(),&predicates)?
    }else{
        let article=article.as_ref().ok_or("historical scope requires historical article chart")?;
        let other=transport(&request.other)?;
        sensiblaw_proof_search_loop::world_observation::select_heterogeneous_native_pair(
            &receipt,article,&other,&predicates,&request.consumer_ref,&request.indexed_member_ref,
            &request.other_relation_ref).map_err(|e|format!("{e:?}"))?
    };
    use sha2::{Digest,Sha256};
    use std::collections::BTreeSet;
    let axes:BTreeSet<_>=request.context_axes.iter().map(String::as_str).collect();
    if axes.len()!=request.context_axes.len()||axes.iter().any(|a|
        !["scope","time","modality","quantifier","attribution","ontology","language"].contains(a)){
        return Err("invalid explicit context demand".into());
    }
    let selection_ref=selected["selection_ref"].clone();
    let binding=serde_json::to_vec(&(&selection_ref,&axes)).map_err(|e|e.to_string())?;
    selected["coordinate_selection_ref"]=selection_ref;
    selected["requested_context_axes"]=serde_json::json!(axes);
    selected["selection_ref"]=serde_json::json!(format!("selection:scoped:sha256:{:x}",Sha256::digest(binding)));
    Ok(selected)
}
/// Explicit operator action. A prior JSON selection cannot be substituted
/// for native readback; reopen both original charts and derive the selection
/// again. Existing selector/family persistence remains the only writer.
fn run_heterogeneous_family(config:&sensiblaw_pg_source_store::DatabaseConfig,
    request:&HeterogeneousSelectionRequest,access:&str,expected_selection:&str)
    ->Result<serde_json::Value,String>{
    if access.trim().is_empty(){return Err("explicit access constraint required".into());}
    let selection=inspect_heterogeneous_selection(config,request)?;
    publish_heterogeneous_selection(config,request,access,expected_selection,selection)
}
fn publish_heterogeneous_selection(config:&sensiblaw_pg_source_store::DatabaseConfig,
    request:&HeterogeneousSelectionRequest,access:&str,expected_selection:&str,selection:serde_json::Value)
    ->Result<serde_json::Value,String>{
    use serde_json::json;
    if access.trim().is_empty(){return Err("explicit access constraint required".into());}
    if selection["candidate_selector_ready"]!=true||selection["selection_ref"]!=expected_selection{
        return Err("heterogeneous candidate held or changed since inspection".into());
    }
    let coordinate=|side:&str,key:&str|selection[side][0][key].as_str()
        .map(str::to_owned).ok_or_else(||"missing unique native selector coordinate".to_owned());
    let lb=coordinate("left_inverse","batch_ref")?;
    let lp=coordinate("left_inverse","predicate_candidate_ref")?;
    let rb=coordinate("right_inverse","batch_ref")?;
    let rp=coordinate("right_inverse","predicate_candidate_ref")?;
    let axes:Vec<_>=request.context_axes.iter().map(String::as_str).collect();
    let seed=seed_relational_pnf_pair_scoped(config,&request.consumer_ref,&lb,&lp,&rb,&rp,&axes)
        .map_err(|e|e.to_string())?;
    let refs= ["left_selector_ref","right_selector_ref"].iter().map(|k|
        seed[*k].as_str().map(str::to_owned).ok_or("missing persisted selector"))
        .collect::<Result<Vec<_>,_>>()?;
    let family=run_persisted_relational_family(config,&request.consumer_ref,access,&refs)
        .map_err(|e|e.to_string())?;
    // Seed and family writes are existing separate transactions. Reopen and
    // retain the exact evidence path rather than claiming atomic publication.
    let reopened=inspect_persisted_relational_family(config,&family.family_ref).map_err(|e|e.to_string())?;
    if reopened!=family{return Err("family changed on readback".into());}
    let investigation=family_investigation_projection(&reopened)?;
    Ok(json!({"schema":"slr.heterogeneous-family-journey.v1",
        "selection":selection,"selector_seed":seed,"family":reopened,"investigation":investigation,
        "candidate_only":true,"original_checker_replayed":false,"atomic_publication":false,
        "formal_consumer_equivalence_paid":false,"source_independence_paid":false,
        "world_truth_paid":false,"provider_acquisition_executed":false}))
}


fn inspect_paged_selection(config:&sensiblaw_pg_source_store::DatabaseConfig,request:&HeterogeneousSelectionRequest,
    root:&str,digest:&str,left:&str,right:&str)->Result<serde_json::Value,String>{
    let parse=|s:&str|s.parse::<usize>().map_err(|e|e.to_string());
    let pair=crate::relational_pages::pair_coordinates(std::path::Path::new(root),digest,parse(left)?,parse(right)?)?;
    if pair["consumer_ref"]!=request.consumer_ref||pair["indexed_member_ref"]!=request.indexed_member_ref||
        pair["other_relation_ref"]!=request.other_relation_ref{return Err("paged pair request coordinate mismatch".into());}
    let mut selection=inspect_heterogeneous_selection(config,request)?;
    if ["left_receipt_digest","right_receipt_digest","left_source","right_source"].iter().any(|k|selection[*k]!=pair[*k]){
        return Err("stale page inventory: native comparison sources or receipts changed".into());
    }
    selection["page_pair"]=pair;
    Ok(selection)
}


fn exact_seed_observation(seed:&serde_json::Value,original:&serde_json::Value)->Result<(),String>{
    let mut expected=original.clone();let mut actual=seed.clone();
    let obj=expected.as_object_mut().ok_or("missing original observation")?;
    obj.remove("observation_ref");
    let provenance=obj.get_mut("provenance_refs").and_then(serde_json::Value::as_array_mut)
        .ok_or("missing original provenance")?;
    if !provenance.iter().any(|v|v=="native-pnf-existing-run"){
        provenance.push(serde_json::json!("native-pnf-existing-run"));
        provenance.sort_by(|a,b|a.as_str().cmp(&b.as_str()));
    }
    let id=actual.as_object_mut().ok_or("missing seeded observation")?
        .remove("observation_ref").ok_or("missing seed identity")?;
    if !id.as_str().is_some_and(|s|!s.is_empty())||actual!=expected{
        return Err("seeded observation differs from exact checked inverse".into());
    }
    Ok(())
}
/// Nominate a blocked lookup under an actual selected participant residual.
/// This does not authorize network execution or select an entity.
fn name_route_for_current_family(config:&sensiblaw_pg_source_store::DatabaseConfig,
    request:&HeterogeneousSelectionRequest,root:&str,digest:&str,left:&str,right:&str,
    family_ref:&str,obligation_ref:&str,name_index:&str,expected_selection:&str,commit:bool)
    ->Result<serde_json::Value,String>{
    use serde_json::{json,Value};
    use sha2::{Digest,Sha256};
    use sensiblaw_pg_source_store::{AcquisitionRouteCandidate,AccessDisposition,
        EvidenceIndependence,DuplicateRelation,RecordAvailability};
    let selection=inspect_paged_selection(config,request,root,digest,left,right)?;
    if selection["candidate_selector_ready"]!=true||selection["selection_ref"]!=expected_selection||
        selection["right_inverse_policy"]!="checked-original-parser-not-numeric-prefix"{
        return Err("current exact full-book pair selection required".into());
    }
    let family=inspect_persisted_relational_family(config,family_ref).map_err(|e|e.to_string())?;
    if family.superseded_by.is_some()||family.projection.consumer_ref!=request.consumer_ref||
        family.projection.sources.len()!=2{return Err("current two-source consumer family required".into());}
    let mut selectors=Vec::new();
    for side in ["left_inverse","right_inverse"]{
        let original=&selection[side][0]["observation"];
        let candidates=family.projection.sources.iter().filter(|s|
            original["source_revision_ref"]==s.observation.source_revision_ref&&
            original["predicate_candidate_ref"]==s.observation.predicate_candidate_ref)
            .collect::<Vec<_>>();
        if candidates.len()!=1{return Err("selected observation not unique in family".into());}
        let source=candidates[0];
        exact_seed_observation(&serde_json::to_value(&source.observation).map_err(|e|e.to_string())?,original)?;
        selectors.push(source.selector_ref.as_str());
    }
    if selectors[0]==selectors[1]{return Err("pair selector identity collision".into());}
    let queues=family.durable_acquisition_queues.iter().filter(|q|q.obligation.obligation_ref==obligation_ref)
        .collect::<Vec<_>>();
    if queues.len()!=1{return Err("exact family acquisition obligation required".into());}
    let queue=queues[0];
    let life=family.acquisition_lifecycles.iter().find(|l|l.obligation_ref==obligation_ref)
        .ok_or("missing acquisition lifecycle")?;
    if life.terminal_update.is_some()||life.effective_availability!=RecordAvailability::NotLocated{
        return Err("acquisition obligation is terminal".into());
    }
    let pair=family.projection.directed_comparisons.iter()
        .find(|p|p.comparison.comparison_ref==queue.obligation.comparison_ref)
        .ok_or("exact directed comparison required")?;
    let book_on_left=pair.left_selector_ref==selectors[1]&&pair.right_selector_ref==selectors[0];
    let book_on_right=pair.right_selector_ref==selectors[1]&&pair.left_selector_ref==selectors[0];
    if !book_on_left&&!book_on_right{return Err("comparison not owned by selected pair".into());}
    let index=name_index.parse::<usize>().map_err(|e|e.to_string())?;
    let envelope=crate::relational_pages::read_name_demand(std::path::Path::new(root),digest,index)?;
    let demand=&envelope["demands"][0];
    let source=&selection["right_source"];
    let string=|v:&Value|v.as_str().filter(|s|!s.is_empty()).map(str::to_owned).ok_or("missing source name coordinate".to_owned());
    let fresh=sensiblaw_pg_source_store::inspect_original_source_name_demands(config,
        &string(&source["revision"])?,&string(&source["parser_run_ref"])?,&request.consumer_ref)
        .map_err(|e|e.to_string())?;
    let live=fresh["demands"].as_array().ok_or("missing live name demands")?.iter()
        .filter(|d|d["demand_ref"]==demand["demand_ref"]).collect::<Vec<_>>();
    if live.len()!=1||live[0]!=demand||demand["page_search_candidate"]!=true||
        demand["candidate_only"]!=true||demand["identity_paid"]!=false||
        fresh["source_sha256"]!=source["sha256"]||fresh["source_revision_ref"]!=source["revision"]{
        return Err("stale or ineligible source name demand".into());
    }
    let coord=&demand["original_coordinate"];
    let a=coord["span"][0].as_u64().ok_or("missing mention start")?;
    let b=coord["span"][1].as_u64().ok_or("missing mention end")?;
    let literal=string(&coord["literal"])?;
    if a>=b||literal.chars().count() as u64!=b-a||demand["candidate_search_literal"]!=literal{
        return Err("invalid original name literal".into());
    }
    let mut witnesses=Vec::new();
    for role in selection["right_member"]["original"]["role_inverse"].as_array().ok_or("missing book inverse")?{
        if role["original_role"]["role"]=="head"||role["original_atom"]["pos"]!="PROPN"{continue;}
        let atom=&role["original_atom"];
        let start=atom["span"][0].as_u64().ok_or("missing participant start")?;
        let end=atom["span"][1].as_u64().ok_or("missing participant end")?;
        if !(a<=start&&start<end&&end<=b){continue;}
        if literal.chars().skip((start-a) as usize).take((end-start) as usize).collect::<String>()!=string(&atom["text"])?{
            return Err("name/participant literal inverse mismatch".into());
        }
        let filler=string(&atom["candidate_ref"])?;
        for residual in &pair.comparison.residuals{
            let target=if book_on_left{&residual.left_ref}else{&residual.right_ref};
            if residual.obligation_ref==queue.obligation.residual_obligation_ref&&target.as_deref()==Some(filler.as_str()){
                witnesses.push(json!({"participant_role":role,"exact_residual":residual}));
            }
        }
    }
    if witnesses.is_empty(){return Err("name demand does not witness this exact participant residual".into());}
    let binding=json!({"family_ref":family_ref,"obligation_ref":obligation_ref,
        "selection_ref":expected_selection,"page_manifest_sha256":digest,
        "demand_ref":demand["demand_ref"],"original_coordinate":coord,"witnesses":witnesses});
    let hash=format!("{:x}",Sha256::digest(serde_json::to_vec(&binding).map_err(|e|e.to_string())?));
    let route=AcquisitionRouteCandidate{
        route_ref:format!("route:gwb-wikidata-name:sha256:{hash}"),obligation_ref:obligation_ref.into(),
        route_description:"Source-bound Wikidata name candidate search; external access review required".into(),
        source_locator_ref:string(&demand["demand_ref"])?,access_disposition:AccessDisposition::RequiresAuthorization,
        authority_receipt_ref:None,provenance_genealogy_ref:format!("source-demand-binding:sha256:{hash}"),
        independence:EvidenceIndependence::Unknown,independence_receipt_ref:None,duplicate_relation:DuplicateRelation::Unknown,
        information_gain:0,dependency_closure_impact:0,residual_coverage:0,provenance_novelty:0,acquisition_cost:1,
        axis_estimation_receipt_ref:format!("unestimated-gwb-lookup:sha256:{hash}"),
        candidate_only:true,creates_acquisition_authority:false,
    };
    let durable=if commit{
        let mut routes=queue.routes.clone();
        if let Some(existing)=routes.iter().find(|r|r.route_ref==route.route_ref){
            if existing!=&route{return Err("changed immutable route replay".into());}
        }else{routes.push(route.clone());}
        let saved=sensiblaw_pg_source_store::persist_acquisition_queue(config,&queue.obligation,&routes).map_err(|e|e.to_string())?;
        let reopened=sensiblaw_pg_source_store::load_acquisition_queue(config,obligation_ref).map_err(|e|e.to_string())?
            .ok_or("acquisition queue did not reopen")?;
        if reopened!=saved{return Err("acquisition queue changed on reopen".into());}
        Some(reopened)
    }else{None};
    Ok(json!({"schema":"slr.gwb-source-name-residual-route.v1","binding":binding,"name_demand_envelope":envelope,
        "route":route,"persisted_queue":durable,"route_authority_verified":false,"requires_external_access_review":true,
        "route_axis_estimates_paid":false,"candidate_only":true,"identity_paid":false,"semantic_alignment_paid":false,
        "world_truth_paid":false,"provider_acquisition_executed":false,"atomic_family_and_queue_snapshot":false,"writes_database":commit}))
}


use sensiblaw_pg_source_store::{family_name_participant_role as participant_role,
    family_name_contains_factor as name_contains_factor};
/// Demand-conditioned join over every original directed residual and both
/// selected source charts. A source-only name never creates an obligation;
/// an absent eligible name remains a residual, not a proved non-entity.
fn family_name_route_plan(config:&sensiblaw_pg_source_store::DatabaseConfig,family_ref:&str,query:&str,
    evidence:&[sensiblaw_pg_source_store::ViewPairEvidence])->Result<serde_json::Value,String>{
    use serde_json::{json,Value};
    use sha2::{Digest,Sha256};
    use std::collections::BTreeMap;
    use sensiblaw_pg_source_store::{AcquisitionRouteCandidate,AccessDisposition,DuplicateRelation,EvidenceIndependence};
    let closure=sensiblaw_pg_source_store::inspect_family_closure(config,family_ref,query,evidence,false,None).map_err(|e|e.to_string())?;
    let rows=closure["review_rows"].as_array().ok_or("missing residual orbits")?;
    let sources=closure["sources"].as_array().ok_or("missing original sources")?;
    let consumer=closure["consumer_ref"].as_str().ok_or("missing consumer")?;
    let strv=|v:&Value|v.as_str().filter(|s|!s.is_empty()).map(str::to_owned).ok_or("missing exact source coordinate".to_owned());
    let mut alternatives=BTreeMap::<(String,String,String), (Value,Value,Vec<Value>)>::new();
    let mut dispositions=BTreeMap::<String,Vec<(String,String,String)>>::new();
    let mut residuals=BTreeMap::<String,Value>::new();
    for row in rows{
        for r in row["orbit"]["members"].as_array().ok_or("missing original residuals")?{
            let rr=strv(&r["residual_ref"])?;
            if residuals.insert(rr.clone(),r.clone()).is_some(){return Err("duplicate directed residual".into());}
            dispositions.insert(rr,Vec::new());
        }
    }
    let progress=sensiblaw_core::progress::Progress::new("family-name-route-join","sources",Some(sources.len()));
    for (i,source) in sources.iter().enumerate(){
        let region=&source["source_region"];
        if region.is_null(){progress.update(i+1,"non-PNF source retained");continue;}
        let selector=strv(&source["selector_ref"])?;
        let obs=&source["observation"];
        let roles=obs["role_bindings"].as_array().ok_or("missing original roles")?;
        let factors=source["original_batch_factors"].as_array().ok_or("missing original factors")?;
        let mut targets=Vec::new();
        for (rr,r) in &residuals{
            if r["lifecycle"]["terminal_update"]!=Value::Null||r["exact_residual"]["kind"]!="unaligned_role_filler"{continue;}
            for (sel,side) in [("left_selector_ref","left_ref"),("right_selector_ref","right_ref")]{
                if r[sel]!=selector{continue;}
                let Some(filler)=r["exact_residual"][side].as_str()else{continue;};
                for role in roles.iter().filter(|b|b["filler_candidate_ref"]==filler&&b["role_ref"].as_str().is_some_and(participant_role)){
                    let hits=factors.iter().filter(|f|f["factor_ref"]==filler&&f["selected_head_or_child"]==true).collect::<Vec<_>>();
                    if hits.len()!=1{return Err("participant factor not uniquely reopened".into());}
                    targets.push((rr,r,role,hits[0]));
                }
            }
        }
        if targets.is_empty(){progress.update(i+1,"no source-local participant residual");continue;}
        let names=sensiblaw_pg_source_store::inspect_original_region_name_demands(config,
            &strv(&region["revision"])?,&strv(&region["parser_run_ref"])?,consumer,
            &strv(&region["region_ref"])?).map_err(|e|e.to_string())?;
        if names["schema"]!="slr.original-source-name-demands.v1"||names["candidate_only"]!=true||
            names["source_revision_ref"]!=region["revision"]||names["parser_run_ref"]!=region["parser_run_ref"]||
            region["content_digest_ref"]!=format!("sha256:{}",strv(&names["source_sha256"])?)||
            names["consumer_ref"]!=consumer{return Err("foreign original name inventory".into());}
        for d in names["demands"].as_array().ok_or("missing original name demands")?{
            let literal=d["candidate_search_literal"].as_str().unwrap_or("");
            if literal.trim().is_empty()||literal.chars().count()>256{continue;}
            for (rr,r,role,factor) in &targets{
                if !name_contains_factor(d,factor,region)?{continue;}
                let obligation=strv(&r["obligation"]["obligation_ref"])?;
                let key=(obligation,strv(&d["demand_ref"])?,selector.clone());
                let entry=alternatives.entry(key.clone()).or_insert_with(||{
                    let mut envelope=names.clone();
                    envelope["demands"]=json!([d]);
                    envelope["all_original_demands_included"]=json!(false);
                    (d.clone(),envelope,Vec::new())
                });
                let witness=json!({"residual_ref":rr,"comparison_ref":r["comparison_ref"],
                    "original_role":role,"original_factor":factor,"exact_residual":r["exact_residual"]});
                if !entry.2.contains(&witness){entry.2.push(witness);}
                let keys=dispositions.get_mut(*rr).ok_or("missing residual inverse")?;
                if !keys.contains(&key){keys.push(key);}
            }
        }
        progress.update(i+1,"all eligible original participant demands retained");
    }
    let mut route_rows=Vec::new();
    let mut route_refs=BTreeMap::new();
    // One candidate retrieval fibre per exact provider search literal and
    // access scope. Language, endpoint policy, revision/freshness and grant
    // still require an explicit provider request before any reuse is licensed.
    let mut retrieval_groups=BTreeMap::<(String,String),Vec<(String,String,String)>>::new();
    for (key,(demand,envelope,witnesses)) in alternatives{
        let binding=json!({"family_ref":family_ref,"consumer_ref":consumer,
            "obligation_ref":key.0,"selector_ref":key.2,"demand_ref":key.1,
            "original_coordinate":demand["original_coordinate"],"witnesses":witnesses});
        let hash=format!("{:x}",Sha256::digest(serde_json::to_vec(&binding).map_err(|e|e.to_string())?));
        let route=AcquisitionRouteCandidate{
            route_ref:format!("route:gwb-family-name:sha256:{hash}"),obligation_ref:key.0.clone(),
            route_description:"Source-bound candidate lookup; cache/snapshot before live, explicit authority review required".into(),
            source_locator_ref:key.1.clone(),access_disposition:AccessDisposition::RequiresAuthorization,
            authority_receipt_ref:None,provenance_genealogy_ref:format!("source-demand-binding:sha256:{hash}"),
            independence:EvidenceIndependence::Unknown,independence_receipt_ref:None,duplicate_relation:DuplicateRelation::Unknown,
            information_gain:0,dependency_closure_impact:0,residual_coverage:0,provenance_novelty:0,acquisition_cost:1,
            axis_estimation_receipt_ref:format!("unestimated-gwb-lookup:sha256:{hash}"),
            candidate_only:true,creates_acquisition_authority:false};
        let mut scopes=witnesses.iter().map(|w|{
            let rr=strv(&w["residual_ref"])?;
            let r=residuals.get(&rr).ok_or("missing original residual")?;
            strv(&r["obligation"]["authority_or_access_constraint_ref"])
        }).collect::<Result<std::collections::BTreeSet<_>,String>>()?;
        if scopes.len()!=1{return Err("incompatible retrieval access scopes".into());}
        let access=scopes.pop_first().ok_or("missing retrieval access scope")?;
        let exact_literal=strv(&demand["candidate_search_literal"])?;
        retrieval_groups.entry((access,exact_literal)).or_default().push((route.route_ref.clone(),key.0.clone(),key.1.clone()));
        route_refs.insert(key,route.route_ref.clone());
        route_rows.push(json!({"binding":binding,"route":route,"name_demand_envelope":envelope,
            "route_axis_estimates_paid":false,"requires_external_access_review":true}));
    }
    let mut disposition_rows=Vec::new();
    for (rr,keys) in dispositions{
        let r=&residuals[&rr];
        let refs=keys.iter().map(|k|route_refs.get(k).ok_or("missing route inverse")).collect::<Result<Vec<_>,_>>()?;
        let state=if !r["lifecycle"]["terminal_update"].is_null(){"terminal_requires_reentry"}
            else if r["exact_residual"]["kind"]!="unaligned_role_filler"{"non_name_discriminator_required"}
            else if refs.is_empty(){"no_recorded_eligible_name_witness"}else{"candidate_name_routes_require_access_review"};
        disposition_rows.push(json!({"residual_ref":rr,"disposition":state,"route_refs":refs,"residual_paid":false}));
    }
    progress.finish("complete","every directed residual has an explicit name-route disposition");
    // Source inventories have independent snapshots; ensure the family
    // and exact proof/readback state did not change while deriving routes.
    let after=sensiblaw_pg_source_store::inspect_family_closure(config,family_ref,query,evidence,false,None).map_err(|e|e.to_string())?;
    if after!=closure{return Err("family closure changed during original name replay".into());}
    let retrieval_fibres=retrieval_groups.into_iter().map(|((access,literal),members)|json!({
        "candidate_provider":"wikidata","exact_search_literal":literal,"declared_access_scope":access,
        "route_obligation_demand_columns":["route_ref","obligation_ref","demand_ref"],
        "members":members,"provider_language_and_request_policy_paid":false,
        "provider_retrieval_reuse_authorized":false,"access_authority_verified":false,"identity_paid":false
    })).collect::<Vec<_>>();
    let mut plan=json!({"schema":"slr.family-name-route-plan.v1","family_ref":family_ref,"consumer_ref":consumer,"query_ref":query,
        "closure_scope_digest":closure["scope_digest"],
        "closure_packet_digest":format!("sha256:{:x}",Sha256::digest(serde_json::to_vec(&closure).map_err(|e|e.to_string())?)),
        "residual_dispositions":disposition_rows,
        "candidate_routes":route_rows,"candidate_retrieval_fibres":retrieval_fibres,
        "all_recorded_residuals_retained":true,"atomic_snapshot":false,
        "semantic_absence_paid":false,"identity_paid":false,"world_truth_paid":false,
        "provider_acquisition_executed":false,"candidate_only":true,"writes_database":false});
    let hash=format!("sha256:{:x}",Sha256::digest(serde_json::to_vec(&plan).map_err(|e|e.to_string())?));
    plan["plan_digest"]=json!(hash);
    Ok(plan)
}
fn publish_family_name_route(config:&sensiblaw_pg_source_store::DatabaseConfig,family_ref:&str,query:&str,
    evidence:&[sensiblaw_pg_source_store::ViewPairEvidence],route_ref:&str,expected:&str)->Result<serde_json::Value,String>{
    use serde_json::json;
    let plan=family_name_route_plan(config,family_ref,query,evidence)?;
    if plan["plan_digest"]!=expected{return Err("stale name route plan".into());}
    let mut matches=plan["candidate_routes"].as_array().ok_or("missing candidate routes")?.iter()
        .filter(|r|r["route"]["route_ref"]==route_ref);
    let row=matches.next().ok_or("missing exact route")?;
    if matches.next().is_some(){return Err("ambiguous route identity".into());}
    let route:sensiblaw_pg_source_store::AcquisitionRouteCandidate=serde_json::from_value(row["route"].clone()).map_err(|e|e.to_string())?;
    let closure_digest=plan["closure_packet_digest"].as_str().ok_or("missing exact closure packet digest")?;
    let saved=sensiblaw_pg_source_store::publish_blocked_family_name_nomination(
        config,family_ref,query,evidence,closure_digest,&row["binding"],&route).map_err(|e|e.to_string())?;
    Ok(json!({"schema":"slr.family-name-route-publication.v1","plan_digest":expected,"family_ref":family_ref,
        "selected":row,"queue":saved,"candidate_only":true,"creates_access_authority":false,
        "provider_acquisition_executed":false,"identity_paid":false,"world_truth_paid":false,
        "atomic_family_and_queue_snapshot":true,"source_name_inventory_same_transaction":true,"writes_database":true}))
}
/// A protected capsule is a source-complete inverse plus exact region join.
/// Neither the MP diagnostic nor a candidate review authorizes deletion.
fn family_protected_reading(config:&sensiblaw_pg_source_store::DatabaseConfig,family_ref:&str,query:&str,
    evidence:&[sensiblaw_pg_source_store::ViewPairEvidence],selector:&str,expected:Option<&str>)
    ->Result<serde_json::Value,String>{
    use serde_json::{json,Value};
    use sha2::{Digest,Sha256};
    use sensiblaw_proof_search_loop::world_observation::{inspect_source_region_reading_view,
        compact_source_region_reading_view,expand_source_region_reading_capsule};
    let closure=sensiblaw_pg_source_store::inspect_family_closure(config,family_ref,query,evidence,false,None).map_err(|e|e.to_string())?;
    let mut matches=closure["protected_source_regions"].as_array().ok_or("missing protection regions")?.iter()
        .filter(|r|r["selector_ref"]==selector);
    let protection=matches.next().ok_or("unknown exact selector")?;
    if matches.next().is_some(){return Err("ambiguous selector".into());}
    let region=&protection["source_region"];
    if region.is_null(){return Err("this source is not a checked PNF chart".into());}
    let s=|v:&Value|v.as_str().filter(|s|!s.is_empty()).map(str::to_owned).ok_or("missing source coordinate".to_owned());
    let panel=sensiblaw_pg_source_store::inspect_original_source_region_panel(config,&s(&region["revision"])?,
        &s(&region["parser_run_ref"])?,&s(&closure["consumer_ref"])?).map_err(|e|e.to_string())?;
    if region["content_digest_ref"]!=format!("sha256:{}",s(&panel["source_sha256"])?)||
        panel["source_revision_ref"]!=region["revision"]||panel["parser_run_ref"]!=region["parser_run_ref"]{
        return Err("foreign source region panel".into());
    }
    let rows=panel["rows"].as_array().ok_or("missing original panel rows")?;
    let source=closure["sources"].as_array().ok_or("missing original sources")?.iter()
        .find(|r|r["selector_ref"]==selector).ok_or("missing selected original inverse")?;
    let region_rows=rows.iter().filter(|r|r["coordinate"]["original_region_ref"]==region["region_ref"]).collect::<Vec<_>>();
    if region_rows.len()!=1{return Err("selected parser region absent or ambiguous in source partition".into());}
    let row=region_rows[0];
    let coordinate=&row["coordinate"];
    let n=|v:&Value|v.as_u64().ok_or("invalid exact span".to_owned());
    let a=n(&coordinate["span"][0])?;let b=n(&coordinate["span"][1])?;
    let literal=s(&row["literal"])?;
    for factor in source["original_batch_factors"].as_array().ok_or("missing batch factors")?{
        let x=n(&factor["span"][0])?;let y=n(&factor["span"][1])?;
        if !(a<=x&&x<y&&y<=b)||factor["literal"]!=literal.chars().skip((x-a) as usize).take((y-x) as usize).collect::<String>(){
            return Err("original factor does not invert into selected region".into());
        }
    }
    let view=inspect_source_region_reading_view(&panel).map_err(|e|format!("{e:?}"))?;
    let capsule=compact_source_region_reading_view(&view).map_err(|e|format!("{e:?}"))?;
    let digest=s(&capsule["original_view_sha256"])?;
    if expand_source_region_reading_capsule(&capsule,&digest).map_err(|e|format!("{e:?}"))?!=view{
        return Err("reading capsule inverse mismatch".into());
    }
    let after=sensiblaw_pg_source_store::inspect_family_closure(config,family_ref,query,evidence,false,None).map_err(|e|e.to_string())?;
    if after!=closure{return Err("family changed during source protection replay".into());}
    let reviews=closure["review_rows"].as_array().ok_or("missing current review rows")?.iter()
        .filter(|r|protection["orbit_refs"].as_array().is_some_and(|refs|refs.contains(&r["orbit"]["orbit_ref"])))
        .map(|r|json!({"orbit_ref":r["orbit"]["orbit_ref"],"review_item_ref":r["review_item_ref"],
            "review_status":r["review_status"],"review_history":r["review_history"]})).collect::<Vec<_>>();
    let body=json!({"schema":"slr.family-protected-reading.v1","family_ref":family_ref,"query_ref":query,
        "consumer_ref":closure["consumer_ref"],"selector_ref":selector,"closure_scope_digest":closure["scope_digest"],
        "selected_region_row_index":row["row_index"],"selected_region_coordinate":coordinate,
        "protection":protection,"joined_review_coordinates":reviews,
        "reading_capsule":capsule,"exact_expansion_verified":true,"all_original_rows_retained":true,
        "semantic_omission_count":0,"consumer_sufficiency_paid":false,"world_truth_paid":false,
        "candidate_only":true,"shared_transaction_snapshot":false,"writes_database":false});
    let binding=format!("sha256:{:x}",Sha256::digest(serde_json::to_vec(&body).map_err(|e|e.to_string())?));
    if let Some(expected)=expected{
        if binding!=expected{return Err("stale protected reading binding".into());}
        return Ok(json!({"schema":"slr.family-protected-reading-expanded.v1","binding_digest":binding,
            "exact_current_replay":true,"original_view":view,"protected_reading":body,
            "candidate_only":true,"world_truth_paid":false,"writes_database":false}));
    }
    Ok(json!({"binding_digest":binding,"protected_reading":body,"candidate_only":true,"writes_database":false}))
}

pub fn run(args:&[String])->Result<(),String>{
    if let [mode,receipt,root,digest,left,right,parser,axes]=args{
        if mode=="prepare-paged-checked-selection-request"{
            return print_json(&prepare_checked_paged_request(receipt,root,digest,left,right,parser,axes)?);
        }
    }
    if let [mode,path,root,digest,left,right,family,obligation,name,expected,flag]=args{
        if mode=="gwb-source-name-residual-route"{
            if flag!="--inspect"&&flag!="--commit"{return Err("explicit --inspect or --commit required".into());}
            let request:HeterogeneousSelectionRequest=bounded_json(path,4*1024*1024)?;
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            return print_json(&name_route_for_current_family(&config,&request,root,digest,left,right,family,obligation,name,expected,flag=="--commit")?);
        }
    }
    if let [mode,path,root,digest,left,right]=args{
        if mode=="inspect-paged-heterogeneous-selection"{
            let request:HeterogeneousSelectionRequest=bounded_json(path,4*1024*1024)?;
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            return print_json(&inspect_paged_selection(&config,&request,root,digest,left,right)?);
        }
    }
    if let [mode,path,root,digest,left,right,access,expected,flag]=args{
        if mode=="run-paged-heterogeneous-family"{
            if flag!="--commit"{return Err("explicit --commit required".into());}
            let request:HeterogeneousSelectionRequest=bounded_json(path,4*1024*1024)?;
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let selection=inspect_paged_selection(&config,&request,root,digest,left,right)?;
            return print_json(&publish_heterogeneous_selection(&config,&request,access,expected,selection)?);
        }
    }
    if let [mode,root,digest,side,index,offset,limit]=args{
        if mode=="inspect-heterogeneous-member-candidates"{
            let parse=|s:&str|s.parse::<usize>().map_err(|e|e.to_string());
            return print_json(&crate::relational_pages::member_candidates(std::path::Path::new(root),digest,side,parse(index)?,parse(offset)?,parse(limit)?)?);
        }
    }
    if let [mode,root,manifest_sha,lane,page]=args{
        if mode=="read-heterogeneous-page"{
            let page=page.parse::<usize>().map_err(|e|e.to_string())?;
            return print_json(&crate::relational_pages::read_page(std::path::Path::new(root),manifest_sha,lane,page)?);
        }
    }
    if let [mode,root,manifest_sha,index]=args{
        if mode=="read-heterogeneous-name-demand"{
            let index=index.parse::<usize>().map_err(|e|e.to_string())?;
            return print_json(&crate::relational_pages::read_name_demand(std::path::Path::new(root),manifest_sha,index)?);
        }
    }
    if let [mode,root,manifest_sha]=args{
        if mode=="inspect-heterogeneous-page-manifest"{
            return print_json(&crate::relational_pages::inspect_manifest(std::path::Path::new(root),manifest_sha)?);
        }
        if mode=="reopen-heterogeneous-pages"{
            return print_json(&crate::relational_pages::reopen(std::path::Path::new(root),manifest_sha)?);
        }
    }
    if let [mode,receipt_path,consumer,run,doc,snapshot,digest,root]=args{
        if mode=="publish-heterogeneous-pages"{
            let raw=std::fs::read(receipt_path).map_err(|e|e.to_string())?;
            let receipt:serde_json::Value=serde_json::from_slice(&raw).map_err(|e|e.to_string())?;
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let native=sensiblaw_pg_source_store::query_native_original_relations(
                config.database_url(),run,doc,snapshot,digest,"predicate").map_err(|e|e.to_string())?;
            let mut out=sensiblaw_proof_search_loop::world_observation::inspect_heterogeneous_predicate_overlap(
                &receipt,&native,consumer).map_err(|e|format!("{e:?}"))?;
            let revision=native["source_revision_ref"].as_str().ok_or("missing source revision")?;
            let parser=native["parser_run_ref"].as_str().ok_or("missing original parser run")?;
            let names=sensiblaw_pg_source_store::inspect_original_source_name_demands(&config,revision,parser,consumer)
                .map_err(|e|e.to_string())?;
            let incidence=sensiblaw_proof_search_loop::world_observation::attach_source_name_event_incidence(&out,&names)
                .map_err(|e|format!("{e:?}"))?;
            out["source_name_demands"]=names;out["source_name_event_incidence"]=incidence;
            drop(native);drop(receipt);
            return print_json(&crate::relational_pages::pack(std::path::Path::new(root),out)?);
        }
    }
    // Local operator-only bounded cohort manifest. No arbitrary remote
    // filesystem paths, DB writes, network acquisition or proof promotion.
    if let [mode,manifest,consumer]=args{
        if mode=="inspect-indexed-cohort"{
            let paths:Vec<String>=bounded_json(manifest,64*1024)?;
            if paths.len()<2||paths.len()>8{return Err("cohort requires 2–8 pinned indexed receipts".into());}
            let receipts=paths.iter().map(|p|bounded_json::<serde_json::Value>(p,64*1024*1024))
                .collect::<Result<Vec<_>,_>>()?;
            let out=sensiblaw_proof_search_loop::world_observation::inspect_indexed_view_cohort(
                &receipts,consumer).map_err(|e|format!("{e:?}"))?;
            return print_json(&out);
        }
    }
    // Local operator-only receipt inspection; no DB or authority access.
    if let [mode,receipt_path,consumer,required_json]=args{
        if mode=="inspect-indexed-inventory"{
            let raw=std::fs::read(receipt_path).map_err(|e|e.to_string())?;
            let receipt:serde_json::Value=serde_json::from_slice(&raw).map_err(|e|e.to_string())?;
            let required:Vec<String>=serde_json::from_str(required_json).map_err(|e|e.to_string())?;
            let out=sensiblaw_proof_search_loop::world_observation::inspect_indexed_inventory(
                &receipt,consumer,&required).map_err(|e|format!("{e:?}"))?;
            return print_json(&out);
        }
    }
    // Operator supplies an original JMD receipt; native chart is reopened
    // from persisted source owners, not supplied as arbitrary JSON.
    if let [mode,receipt_path,consumer,revision,run,doc,snapshot,digest,batches_json]=args{
        if mode=="inspect-indexed-native-meet"{
            let raw=std::fs::read(receipt_path).map_err(|e|e.to_string())?;
            let receipt:serde_json::Value=serde_json::from_slice(&raw).map_err(|e|e.to_string())?;
            if batches_json.len()>262144{return Err("batch reference request too large".into());}
            let batches:Vec<String>=serde_json::from_str(batches_json).map_err(|e|e.to_string())?;
            if batches.is_empty()||batches.len()>4096||batches.iter().any(|b|b.trim().is_empty()||b.len()>2048){
                return Err("invalid bounded batch references".into());
            }
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let native=sensiblaw_pg_source_store::read_article_numeric_predicate_transport(
                &config,revision,&batches,run,doc,snapshot,digest).map_err(|e|e.to_string())?;
            let out=sensiblaw_proof_search_loop::world_observation::inspect_indexed_native_predicate_meet(
                &receipt,&native,consumer).map_err(|e|format!("{e:?}"))?;
            return print_json(&out);
        }
    }
    // Local operator supplies indexed article receipt; reopen independent
    // native corpus predicate inventory through its existing immutable owner.
    if let [mode,receipt_path,consumer,run,doc,snapshot,digest]=args{
        if matches!(mode.as_str(),"inspect-heterogeneous-overlap"|"inspect-heterogeneous-source-demands"|"inspect-heterogeneous-usability"){
            let raw=std::fs::read(receipt_path).map_err(|e|e.to_string())?;
            let receipt:serde_json::Value=serde_json::from_slice(&raw).map_err(|e|e.to_string())?;
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let native=sensiblaw_pg_source_store::query_native_original_relations(
                config.database_url(),run,doc,snapshot,digest,"predicate").map_err(|e|e.to_string())?;
            let mut out=sensiblaw_proof_search_loop::world_observation::inspect_heterogeneous_predicate_overlap(
                &receipt,&native,consumer).map_err(|e|format!("{e:?}"))?;
            if mode=="inspect-heterogeneous-source-demands"{
                let revision=native["source_revision_ref"].as_str().ok_or("missing source revision")?;
                let parser=native["parser_run_ref"].as_str().ok_or("missing original parser run")?;
                let names=sensiblaw_pg_source_store::inspect_original_source_name_demands(&config,revision,parser,consumer)
                    .map_err(|e|e.to_string())?;
                let incidence=sensiblaw_proof_search_loop::world_observation::attach_source_name_event_incidence(&out,&names)
                    .map_err(|e|format!("{e:?}"))?;
                out["source_name_demands"]=names;out["source_name_event_incidence"]=incidence;
            }
            if mode=="inspect-heterogeneous-usability"{
                let review=serde_json::json!({
                    "schema":"slr.heterogeneous-event-review.v1",
                    "consumer_ref":consumer,"left_source":out["left_source"],
                    "right_source":out["right_source"],"left_receipt_digest":out["left_receipt_digest"],
                    "right_receipt_digest":out["right_receipt_digest"],
                    "wiki_occurrence_count":out["event_coverage"]["wiki_occurrence_count"],
                    "book_head_count":out["event_coverage"]["book_head_count"],
                    "usability_samples":out["usability_samples"],
                    "book_participant_entity_demand_count":out["book_participant_entity_demands"].as_array().map(Vec::len),
                    "book_mp_status":out["event_coverage"]["book_mp_diagnostic"]["status"],
                    "whole_source_absence_paid":false,"semantic_precision_paid":false,
                    "candidate_only":true,"world_truth_paid":false,"writes_database":false});
                return print_json(&review);
            }
            return print_json(&out);
        }
    }
    let config=load_database_config(None).map_err(|e|e.to_string())?;
    match args {
        [mode,revision,sha,start,end,literal,run] if mode=="discover-checked-predicate"=>{
            let start=start.parse::<u32>().map_err(|e|e.to_string())?;
            let end=end.parse::<u32>().map_err(|e|e.to_string())?;
            let run=if run=="--any-run"{None}else{Some(run.as_str())};
            print_json(&sensiblaw_pg_source_store::discover_checked_predicate(&config,revision,sha,start,end,literal,run)
                .map_err(|e|e.to_string())?)
        },
        [mode,path] if mode=="inspect-heterogeneous-selection"=>{
            let request:HeterogeneousSelectionRequest=bounded_json(path,4*1024*1024)?;
            print_json(&inspect_heterogeneous_selection(&config,&request)?)
        },
        [mode,path,access,expected,flag] if mode=="run-heterogeneous-family"=>{
            if flag!="--commit"{return Err("explicit --commit required".into());}
            let request:HeterogeneousSelectionRequest=bounded_json(path,4*1024*1024)?;
            print_json(&run_heterogeneous_family(&config,&request,access,expected)?)
        },
        [mode,consumer,left_batch,left_pred,right_batch,right_pred,axes_json] if mode=="seed-pnf-pair-scoped"=>{
            let axes:Vec<String>=serde_json::from_str(axes_json).map_err(|e|e.to_string())?;
            let refs:Vec<_>=axes.iter().map(String::as_str).collect();
            print_json(&seed_relational_pnf_pair_scoped(&config,consumer,left_batch,left_pred,right_batch,right_pred,&refs)
                .map_err(|e|e.to_string())?)
        },
        [mode,obligation] if mode=="inspect-mabo-formal-demands"=>
            print_json(&sensiblaw_pg_source_store::inspect_mabo_formal_demands(&config,obligation)
                .map_err(|e|e.to_string())?),
        [mode,family] if mode=="inspect-investigation"=>{
            let reopened=inspect_persisted_relational_family(&config,family).map_err(|e|e.to_string())?;
            print_json(&family_investigation_projection(&reopened)?)
        },
        [mode,family] if mode=="inspect-recorded-parity"=>
            print_json(&inspect_recorded_family_parity(&config,family).map_err(|e|e.to_string())?),
        [mode,family] if mode=="inspect-local-research"=>print_json(&inspect_local_research(&config,family,None)?),
        [mode,family,calibration_path] if mode=="plan-local-research"=>{
            let file=std::fs::read(calibration_path).map_err(|e|e.to_string())?;
            if file.len()>4*1024*1024{return Err("calibration packet too large".into());}
            let calibration:LocalCalibration=serde_json::from_slice(&file).map_err(|e|e.to_string())?;
            print_json(&inspect_local_research(&config,family,Some(calibration))?)
        },
        [mode,consumer,left_batch,left_pred,right_batch,right_pred] if mode=="seed-pnf-pair"=>
            print_json(&seed_relational_pnf_pair(&config,consumer,left_batch,left_pred,right_batch,right_pred).map_err(|e|e.to_string())?),
        [mode,revision,batches_path,run,doc,snapshot,digest,observation,consumer,query,evidence,repo,sha,path,thread] if mode=="licensed-semantic"=>{
            let raw=std::fs::read_to_string(batches_path).map_err(|e|e.to_string())?;
            let batches:Vec<String>=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
            let locator=sensiblaw_pg_source_store::RefereeReceiptLocator{
                repo:repo.clone(),sha:sha.clone(),path:path.clone(),canonical_thread_id:thread.clone(),
            };
            print_json(&sensiblaw_pg_source_store::read_authenticated_source_semantic_query(
                &config,revision,&batches,run,doc,snapshot,digest,observation,consumer,query,evidence,&locator)
                .map_err(|e|e.to_string())?)
        },
        [mode,revision,run,doc,snapshot,digest,batches_json] if mode=="inspect-source-fibre"=>{
            // Inline bounded list of persisted batch references, not a caller
            // supplied local filesystem path. Reuses the existing native owners.
            if batches_json.len()>262144{return Err("batch reference request too large".into());}
            let batches:Vec<String>=serde_json::from_str(batches_json).map_err(|e|e.to_string())?;
            if batches.is_empty()||batches.len()>4096||batches.iter().any(|b|b.trim().is_empty()||b.len()>2048){
                return Err("invalid bounded batch references".into());
            }
            print_json(&sensiblaw_pg_source_store::read_article_semantic_candidates(
                &config,revision,&batches,run,doc,snapshot,digest).map_err(|e|e.to_string())?)
        },
        [mode,revision,batches_path,run,doc,snapshot,digest] if mode=="predicate-transport"||mode=="semantic-candidates"=>{
            let raw=std::fs::read_to_string(batches_path).map_err(|e|e.to_string())?;
            let batches:Vec<String>=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
            let answer=if mode=="predicate-transport"{
                sensiblaw_pg_source_store::read_article_numeric_predicate_transport(
                    &config,revision,&batches,run,doc,snapshot,digest)
            }else{
                sensiblaw_pg_source_store::read_article_semantic_candidates(
                    &config,revision,&batches,run,doc,snapshot,digest)
            }.map_err(|e|e.to_string())?;
            print_json(&answer)
        },
        [mode,revision,batches_path,run,doc,snapshot,digest] if mode=="coordinate-meet"=>{
            let raw=std::fs::read_to_string(batches_path).map_err(|e|e.to_string())?;
            let batches:Vec<String>=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
            print_json(&sensiblaw_pg_source_store::read_article_numeric_coordinate_meet(
                &config,revision,&batches,run,doc,snapshot,digest).map_err(|e|e.to_string())?)
        },
        [mode,run,doc,snapshot,digest,mentions_path] if mode=="numeric-action-roles"=>{
            let raw=std::fs::read_to_string(mentions_path).map_err(|e|e.to_string())?;
            let mentions:Vec<i64>=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
            print_json(&sensiblaw_pg_source_store::query_native_recorded_action_roles(
                config.database_url(),run,doc,snapshot,digest,&mentions).map_err(|e|e.to_string())?)
        },
        [mode,revision,batches_path,mentions_path] if mode=="article-actions"=>{
            let read = |path:&str| -> Result<Vec<String>,String> {
                let raw=std::fs::read_to_string(path).map_err(|e|e.to_string())?;
                serde_json::from_str(&raw).map_err(|e|e.to_string())
            };
            let batches=read(batches_path)?;
            let mentions=read(mentions_path)?;
            print_json(&sensiblaw_pg_source_store::read_recorded_article_actions(
                &config,revision,&batches,&mentions).map_err(|e|e.to_string())?)
        },
        [mode,corpus,access] if mode=="acceptance-corpus"=>{
            let suite=load_rel_acceptance_corpus(&config,corpus).map_err(|e|e.to_string())?;
            let mut receipts=Vec::new();
            for case in suite.cases{
                let left=case.left.selector_ref;
                let right=case.right.selector_ref;
                let family=run_persisted_relational_family(&config,&case.consumer.consumer_ref,access,&[left.clone(),right.clone()])
                    .map_err(|e|format!("{}: {e}",case.case_ref))?;
                let reopened=inspect_persisted_relational_family(&config,&family.family_ref).map_err(|e|e.to_string())?;
                if reopened!=family{return Err(format!("{}: exact family reopen mismatch",case.case_ref));}
                let actual=family.projection.directed_comparisons.iter().find(|p|p.left_selector_ref==left&&p.right_selector_ref==right)
                    .ok_or("original directed pair missing")?;
                // Old REL-1C expected labels are historical controls; strict
                // native projection may expose additional real residuals.
                let required=case.required_residual_kinds.iter().all(|k|actual.comparison.residuals.iter().any(|r|&r.kind==k));
                let forbidden=case.forbidden_residual_kinds.iter().any(|k|actual.comparison.residuals.iter().any(|r|&r.kind==k));
                receipts.push(serde_json::json!({"case_ref":case.case_ref,"purpose":case.purpose_ref,
                    "legacy_expected_finding":case.expected_finding,
                    "strict_actual_finding":actual.comparison.finding,
                    "legacy_required_residuals_present":required,"legacy_forbidden_residual_present":forbidden,
                    "family":family,"exact_native_family_reopen":true}));
            }
            if receipts.is_empty(){return Err("empty persisted acceptance corpus".into());}
            print_json(&serde_json::json!({"schema":"itir.native-relational-corpus.v1","corpus_ref":corpus,
                "cases":receipts,"semantic_coverage_paid":false}))
        },
        [mode,consumer,access,views_path,axes_json,flag] if mode=="run-pnf-cohort"=>{
            if flag!="--commit"||access.trim().is_empty(){return Err("explicit --commit and access constraint required".into());}
            let views:Vec<sensiblaw_pg_source_store::NativePnfViewCoordinate>=bounded_json(views_path,262144)?;
            let axes:Vec<String>=serde_json::from_str(axes_json).map_err(|e|e.to_string())?;
            let axes:Vec<_>=axes.iter().map(String::as_str).collect();
            let seed=sensiblaw_pg_source_store::seed_relational_pnf_cohort(&config,consumer,&views,&axes)
                .map_err(|e|e.to_string())?;
            let refs:Vec<String>=serde_json::from_value(seed["selector_refs"].clone()).map_err(|e|e.to_string())?;
            let family=run_persisted_relational_family(&config,consumer,access,&refs).map_err(|e|e.to_string())?;
            let reopened=inspect_persisted_relational_family(&config,&family.family_ref).map_err(|e|e.to_string())?;
            if reopened!=family{return Err("cohort family changed on readback".into());}
            let investigation=family_investigation_projection(&reopened)?;
            print_json(&serde_json::json!({"schema":"slr.native-pnf-cohort-journey.v1",
                "selector_seed":seed,"family":reopened,"investigation":investigation,
                "candidate_only":true,"atomic_publication":false,
                "formal_consumer_equivalence_paid":false,"source_independence_paid":false,
                "world_truth_paid":false,"provider_acquisition_executed":false}))
        },
        [mode,family,query,requests_json] if mode=="inspect-query-context-capsule"=>{
            if requests_json.len()>65536{return Err("cohort evidence request too large".into());}
            let requests:Vec<sensiblaw_pg_source_store::ViewPairEvidence>=serde_json::from_str(requests_json)
                .map_err(|e|e.to_string())?;
            print_json(&sensiblaw_pg_source_store::read_query_context_capsule(
                &config,family,query,&requests,None).map_err(|e|e.to_string())?)
        },
        [mode,family,query,requests_json,expected,obligation,old_selector,new_selector,commit] if mode=="prepare-signed-query-repair"=>{
            if commit!="--commit"||requests_json.len()>65536{return Err("explicit --commit and bounded evidence request required".into());}
            let requests:Vec<sensiblaw_pg_source_store::ViewPairEvidence>=serde_json::from_str(requests_json)
                .map_err(|e|e.to_string())?;
            print_json(&sensiblaw_pg_source_store::prepare_signed_query_repair(
                &config,family,query,&requests,expected,obligation,old_selector,new_selector).map_err(|e|e.to_string())?)
        },
        [mode,transition,query,requests_json,expected] if mode=="inspect-reviewed-signed-reentry"=>{
            if requests_json.len()>65536{return Err("cohort evidence request too large".into());}
            let requests:Vec<sensiblaw_pg_source_store::ViewPairEvidence>=serde_json::from_str(requests_json)
                .map_err(|e|e.to_string())?;
            let mut receipt=sensiblaw_pg_source_store::read_reviewed_signed_reentry(
                &config,transition,query,&requests,expected).map_err(|e|e.to_string())?;
            let hypotheses=signed_frontier_hypotheses(&receipt["frontier"])?;
            receipt["proof_search"]=hypotheses;
            print_json(&receipt)
        },
        [mode,family,query,requests_json,expected] if mode=="inspect-signed-query-frontier"=>{
            if requests_json.len()>65536{return Err("cohort evidence request too large".into());}
            let requests:Vec<sensiblaw_pg_source_store::ViewPairEvidence>=serde_json::from_str(requests_json)
                .map_err(|e|e.to_string())?;
            print_json(&sensiblaw_pg_source_store::read_signed_query_frontier(
                &config,family,query,&requests,expected).map_err(|e|e.to_string())?)
        },
        [mode,family,query,requests_json,expected] if mode=="expand-query-context-capsule"=>{
            if requests_json.len()>65536{return Err("cohort evidence request too large".into());}
            let requests:Vec<sensiblaw_pg_source_store::ViewPairEvidence>=serde_json::from_str(requests_json)
                .map_err(|e|e.to_string())?;
            print_json(&sensiblaw_pg_source_store::read_query_context_capsule(
                &config,family,query,&requests,Some(expected)).map_err(|e|e.to_string())?)
        },
        [mode,family,left,right,query,evidence,repo,sha,path,thread,requests_json,expected,commit] if mode=="pay-guarded-operator-reciprocal-query"=>{
            if commit!="--commit"||requests_json.len()>65536{return Err("explicit --commit and bounded evidence request required".into());}
            let requests:Vec<sensiblaw_pg_source_store::ViewPairEvidence>=serde_json::from_str(requests_json).map_err(|e|e.to_string())?;
            let locator=sensiblaw_pg_source_store::RefereeReceiptLocator{
                repo:repo.clone(),sha:sha.clone(),path:path.clone(),canonical_thread_id:thread.clone()};
            print_json(&sensiblaw_pg_source_store::pay_guarded_operator_reciprocal_query(
                &config,family,left,right,query,evidence,&locator,&requests,expected).map_err(|e|e.to_string())?)
        },
        [mode,family,left,right,query,evidence,repo,sha,path,thread,commit] if mode=="pay-authenticated-reciprocal-query"=>{
            if commit!="--commit"{return Err("explicit --commit required".into());}
            let locator=sensiblaw_pg_source_store::RefereeReceiptLocator{
                repo:repo.clone(),sha:sha.clone(),path:path.clone(),canonical_thread_id:thread.clone()};
            print_json(&sensiblaw_pg_source_store::pay_authenticated_reciprocal_query(
                &config,family,left,right,query,evidence,&locator).map_err(|e|e.to_string())?)
        },
        [mode,family,query,requests_json] if mode=="inspect-family-name-routes"=>{
            if requests_json.len()>65536{return Err("bounded evidence coordinates required".into());}
            let evidence:Vec<sensiblaw_pg_source_store::ViewPairEvidence>=serde_json::from_str(requests_json).map_err(|e|e.to_string())?;
            print_json(&family_name_route_plan(&config,family,query,&evidence)?)
        },
        [mode,family,query,requests_json,route,expected,flag] if mode=="publish-family-name-route"=>{
            if flag!="--commit"||requests_json.len()>65536{return Err("explicit commit and bounded evidence required".into());}
            let evidence:Vec<sensiblaw_pg_source_store::ViewPairEvidence>=serde_json::from_str(requests_json).map_err(|e|e.to_string())?;
            print_json(&publish_family_name_route(&config,family,query,&evidence,route,expected)?)
        },
        [mode,family,query,requests_json,selector] if mode=="inspect-family-protected-reading"=>{
            if requests_json.len()>65536{return Err("bounded evidence coordinates required".into());}
            let evidence:Vec<sensiblaw_pg_source_store::ViewPairEvidence>=serde_json::from_str(requests_json).map_err(|e|e.to_string())?;
            print_json(&family_protected_reading(&config,family,query,&evidence,selector,None)?)
        },
        [mode,family,query,requests_json,selector,expected] if mode=="expand-family-protected-reading"=>{
            if requests_json.len()>65536{return Err("bounded evidence coordinates required".into());}
            let evidence:Vec<sensiblaw_pg_source_store::ViewPairEvidence>=serde_json::from_str(requests_json).map_err(|e|e.to_string())?;
            print_json(&family_protected_reading(&config,family,query,&evidence,selector,Some(expected))?)
        },
        [mode,family,query,requests_json,expected,orbit,command,reviewer,action,flag] if mode=="review-family-orbit"=>{
            if flag!="--commit"||requests_json.len()>65536{return Err("explicit commit and bounded evidence required".into());}
            let evidence:Vec<sensiblaw_pg_source_store::ViewPairEvidence>=serde_json::from_str(requests_json).map_err(|e|e.to_string())?;
            let closure=sensiblaw_pg_source_store::inspect_family_closure(&config,family,query,&evidence,false,None).map_err(|e|e.to_string())?;
            if closure["scope_digest"]!=serde_json::Value::String(expected.clone()){return Err("stale orbit review scope".into());}
            let mut rows=closure["review_rows"].as_array().ok_or("missing original orbits")?.iter().filter(|r|r["orbit"]["orbit_ref"]==orbit.as_str());
            let row=rows.next().ok_or("missing original orbit")?;
            if rows.next().is_some()||row["review_status"]=="not_prepared"{return Err("prepare exact S29 orbit first".into());}
            let review_item=row["review_item_ref"].as_str().ok_or("missing review item")?;
            let action=match action.as_str(){"accept"=>ReviewAction::Accept,"reject"=>ReviewAction::Reject,"abstain"=>ReviewAction::Abstain,
                _=>return Err("explicit review disposition required".into())};
            let (receipt,item)=apply_persisted_review_command(&config,&ReviewCommand{command_ref:command.clone(),review_item_ref:review_item.into(),
                reviewer_ref:reviewer.clone(),action,qualification_ref:None,evidence_request_ref:None}).map_err(|e|e.to_string())?;
            print_json(&serde_json::json!({"schema":"slr.family-orbit-review.v1","family_ref":family,"orbit_ref":orbit,
                "command_ref":receipt.command_ref,"review_item_ref":item.review_item_ref,
                "candidate_review_status":format!("{:?}",item.current_status),"candidate_only":true,"identity_paid":false,
                "semantic_residual_paid":false,"world_truth_paid":false,"atomic_family_and_review_snapshot":false,"writes_database":true}))
        },
        [mode,family,query,requests_json] if mode=="inspect-family-closure"=>{
            if requests_json.len()>65536{return Err("bounded evidence coordinates required".into());}
            let requests:Vec<sensiblaw_pg_source_store::ViewPairEvidence>=serde_json::from_str(requests_json).map_err(|e|e.to_string())?;
            print_json(&sensiblaw_pg_source_store::inspect_family_closure(&config,family,query,&requests,false,None).map_err(|e|e.to_string())?)
        },
        [mode,family,query,requests_json,expected,flag] if mode=="prepare-family-closure-reviews"=>{
            if flag!="--commit"||requests_json.len()>65536{return Err("explicit commit and bounded evidence required".into());}
            let requests:Vec<sensiblaw_pg_source_store::ViewPairEvidence>=serde_json::from_str(requests_json).map_err(|e|e.to_string())?;
            print_json(&sensiblaw_pg_source_store::inspect_family_closure(&config,family,query,&requests,true,Some(expected)).map_err(|e|e.to_string())?)
        },
        [mode,family,query,requests_json,expected,flag] if mode=="archive-operator-workbench"=>{
            if flag!="--commit"||requests_json.len()>65536{return Err("explicit --commit and bounded evidence request required".into());}
            let requests:Vec<sensiblaw_pg_source_store::ViewPairEvidence>=serde_json::from_str(requests_json).map_err(|e|e.to_string())?;
            print_json(&sensiblaw_pg_source_store::archive_operator_workbench(&config,family,query,&requests,expected).map_err(|e|e.to_string())?)
        },
        [mode,family,after,limit] if mode=="list-operator-history"=>{
            let limit=limit.parse::<usize>().map_err(|e|e.to_string())?;
            print_json(&sensiblaw_pg_source_store::list_operator_history(&config,family,after,limit).map_err(|e|e.to_string())?)
        },
        [mode,family,digest] if mode=="reopen-operator-history"=>{
            print_json(&sensiblaw_pg_source_store::reopen_operator_history(&config,family,digest).map_err(|e|e.to_string())?)
        },
        [mode,family,query,requests_json,source_pins] if mode=="inspect-operator-workload-acceptance"=>{
            if requests_json.len()>65536||source_pins.len()>65536{return Err("bounded source and evidence coordinates required".into());}
            let requests:Vec<sensiblaw_pg_source_store::ViewPairEvidence>=serde_json::from_str(requests_json).map_err(|e|e.to_string())?;
            let pins:std::collections::BTreeMap<String,String>=serde_json::from_str(source_pins).map_err(|e|e.to_string())?;
            print_json(&sensiblaw_pg_source_store::inspect_operator_workload_acceptance(&config,family,query,&requests,&pins).map_err(|e|e.to_string())?)
        },
        [mode,family,export_path] if mode=="verify-operator-formal-export"=>{
            let original:serde_json::Value=bounded_json(export_path,134217728)?;
            print_json(&sensiblaw_pg_source_store::verify_operator_formal_export(&config,family,&original).map_err(|e|e.to_string())?)
        },
        [mode,access,consumer] if mode=="operator-access-role-names"=>
            print_json(&sensiblaw_pg_source_store::operator_access_role_names(access,consumer).map_err(|e|e.to_string())?),
        [mode,transition] if mode=="inspect-family-publication-frontier"=>
            print_json(&sensiblaw_pg_source_store::inspect_family_publication_frontier(&config,transition).map_err(|e|e.to_string())?),
        [mode,transition,expected,flag] if mode=="publish-guarded-family-revision"=>{
            if flag!="--commit"{return Err("explicit --commit required".into());}
            print_json(&sensiblaw_pg_source_store::publish_guarded_family_revision(&config,transition,expected).map_err(|e|e.to_string())?)
        },
        [mode,family,query,requests_json] if mode=="inspect-operator-family-workbench"=>{
            if requests_json.len()>65536{return Err("workbench evidence request too large".into());}
            let requests:Vec<sensiblaw_pg_source_store::ViewPairEvidence>=
                serde_json::from_str(requests_json).map_err(|e|e.to_string())?;
            print_json(&sensiblaw_pg_source_store::inspect_operator_family_workbench(
                &config,family,query,&requests).map_err(|e|e.to_string())?)
        },
        [mode,flag] if mode=="install-gwb-office-pair-anchors"=>{
            if flag!="--commit"{return Err("explicit --commit required".into());}
            sensiblaw_pg_source_store::install_gwb_office_pair_anchor_schema(&config)?;
            print_json(&serde_json::json!({"installed":true,"proof_payment_created":false}))
        },
        [mode,family,head,flag] if mode=="register-gwb-office-pair-demands"=>{
            if flag!="--commit"{return Err("explicit --commit required".into());}
            print_json(&sensiblaw_pg_source_store::register_gwb_office_pair_demands(&config,family,head)?)
        },
        [mode,family,head] if mode=="inspect-gwb-office-pair-payment-plan"=>{
            print_json(&sensiblaw_pg_source_store::inspect_gwb_office_pair_payment_plan(&config,family,head)?)
        },
        [mode,family,head,expected,flag] if mode=="pay-gwb-office-pair-cohort"=>{
            if flag!="--commit"{return Err("explicit --commit required".into());}
            print_json(&sensiblaw_pg_source_store::pay_gwb_office_pair_cohort(&config,family,head,expected)?)
        },
        [mode,family] if mode=="prepare-gwb-office-pair-proof-sources"=>{
            print_json(&sensiblaw_pg_source_store::prepare_gwb_office_pair_proof_sources(&config,family).map_err(|e|e.to_string())?)
        },
        [mode,family,query] if mode=="discover-reciprocal-referee-pairs"=>{
            print_json(&sensiblaw_pg_source_store::discover_reciprocal_referee_pairs(&config,family,query).map_err(|e|e.to_string())?)
        },
        [mode,family,query,requests_json] if mode=="inspect-licensed-view-cohort"=>{
            // Inline exact native selectors and existing referee locators;
            // never accept proof answers or arbitrary local input files.
            if requests_json.len()>65536{return Err("cohort evidence request too large".into());}
            let requests:Vec<sensiblaw_pg_source_store::ViewPairEvidence>=
                serde_json::from_str(requests_json).map_err(|e|e.to_string())?;
            print_json(&sensiblaw_pg_source_store::read_authenticated_view_cohort(
                &config,family,query,&requests).map_err(|e|e.to_string())?)
        },
        [mode,family,left,right,query,statement,evidence,answer_path] if mode=="prepare-reciprocal-referee-binding"=>{
            let answer:serde_json::Value=bounded_json(answer_path,16384)?;
            print_json(&sensiblaw_pg_source_store::prepare_reciprocal_referee_binding(
                &config,family,left,right,query,statement,evidence,&answer).map_err(|e|e.to_string())?)
        },
        [mode,family,left,right,query,evidence,repo,sha,path,thread] if mode=="licensed-reciprocal"=>{
            let locator=sensiblaw_pg_source_store::RefereeReceiptLocator{
                repo:repo.clone(),sha:sha.clone(),path:path.clone(),canonical_thread_id:thread.clone(),
            };
            print_json(&sensiblaw_pg_source_store::read_authenticated_reciprocal_query(
                &config,family,left,right,query,evidence,&locator).map_err(|e|e.to_string())?)
        },
        [mode,family,left,right] if mode=="reciprocal"=>{
            let reopened=inspect_persisted_relational_family(&config,family).map_err(|e|e.to_string())?;
            print_json(&sensiblaw_pg_source_store::recorded_reciprocal_query(&reopened,left,right).map_err(|e|e.to_string())?)
        },
        [mode,family,filler] if mode=="participant"=>{
            if filler.trim().is_empty(){return Err("empty exact participant factor".into());}
            let reopened=inspect_persisted_relational_family(&config,family).map_err(|e|e.to_string())?;
            print_json(&sensiblaw_pg_source_store::recorded_participant_query(&reopened,filler))
        },
        [mode,family] if mode=="inspect-research-frontier"=>{
            let reopened=inspect_persisted_relational_family(&config,family).map_err(|e|e.to_string())?;
            print_json(&family_research_frontier(&reopened)?)
        },
        [mode,family] if mode=="inspect"=>print_json(&inspect_persisted_relational_family(&config,family).map_err(|e|e.to_string())?),
        [mode,family,obligation,route,governance,revision,replay_path] if mode=="inspect-family-acquisition-arrival"=>{
            let replay:serde_json::Value=bounded_json(replay_path,32*1024*1024)?;
            print_json(&sensiblaw_pg_source_store::record_family_acquisition_arrival(&config,family,obligation,route,governance,revision,&replay,None,false).map_err(|e|e.to_string())?)
        },
        [mode,family,obligation,route,governance,revision,replay_path,expected,flag] if mode=="record-family-acquisition-arrival"=>{
            if flag!="--commit"{return Err("explicit --commit required".into());}
            let replay:serde_json::Value=bounded_json(replay_path,32*1024*1024)?;
            print_json(&sensiblaw_pg_source_store::record_family_acquisition_arrival(&config,family,obligation,route,governance,revision,&replay,Some(expected),true).map_err(|e|e.to_string())?)
        },
        [mode,family,obligation,new_selector] if mode=="inspect-acquired-family-extension"=>{
            print_json(&sensiblaw_pg_source_store::prepare_acquired_family_extension(&config,family,obligation,new_selector,None,false).map_err(|e|e.to_string())?)
        },
        [mode,family,obligation,new_selector,expected,flag] if mode=="prepare-acquired-family-extension"=>{
            if flag!="--commit"{return Err("explicit --commit required".into());}
            print_json(&sensiblaw_pg_source_store::prepare_acquired_family_extension(&config,family,obligation,new_selector,Some(expected),true).map_err(|e|e.to_string())?)
        },
        [mode,family,obligation,route,governance,old,new] if mode=="inspect-acquired-family-reentry"=>{
            print_json(&sensiblaw_pg_source_store::inspect_acquired_family_reentry(&config,family,obligation,route,governance,old,new).map_err(|e|e.to_string())?)
        },
        [mode,family,obligation,route,governance,old,new,expected,flag] if mode=="prepare-acquired-family-reentry"=>{
            if flag!="--commit"{return Err("explicit --commit required".into());}
            print_json(&sensiblaw_pg_source_store::prepare_acquired_family_reentry(&config,family,obligation,route,governance,old,new,expected).map_err(|e|e.to_string())?)
        },
        [mode,family,old,new] if mode=="prepare-revision"=>print_json(&prepare_relational_family_revision(&config,family,old,new).map_err(|e|e.to_string())?),
        [mode,transition] if mode=="inspect-revision"=>print_json(&inspect_relational_family_revision(&config,transition).map_err(|e|e.to_string())?),
        [mode,transition] if mode=="publish-revision"=>print_json(&publish_relational_family_revision(&config,transition).map_err(|e|e.to_string())?),
        [mode,transition,command,reviewer,action] if mode=="review-revision"=>{
            let t=inspect_relational_family_revision(&config,transition).map_err(|e|e.to_string())?;
            let action=match action.as_str(){"accept"=>ReviewAction::Accept,"reject"=>ReviewAction::Reject,
                "abstain"=>ReviewAction::Abstain,_=>return Err("invalid candidate review action".into())};
            let (receipt,item)=apply_persisted_review_command(&config,&ReviewCommand{
                command_ref:command.clone(),review_item_ref:t.review_item_ref,
                action,reviewer_ref:reviewer.clone(),qualification_ref:None,evidence_request_ref:None,
            }).map_err(|e|e.to_string())?;
            print_json(&serde_json::json!({"command_ref":receipt.command_ref,"review_item_ref":item.review_item_ref,
                "candidate_review_status":format!("{:?}",item.current_status),"creates_semantic_authority":false}))
        },
        _ if (4..=12).contains(&args.len())=>print_json(&run_persisted_relational_family(&config,&args[0],&args[1],&args[2..]).map_err(|e|e.to_string())?),
        _=>Err("usage: relational-family inspect-indexed-cohort MANIFEST_JSON CONSUMER | inspect-heterogeneous-selection REQUEST_JSON | run-heterogeneous-family REQUEST_JSON ACCESS EXPECTED_SELECTION --commit | publish-heterogeneous-pages RECEIPT CONSUMER RUN DOC SNAPSHOT DIGEST NEW_DIR | read-heterogeneous-page DIR MANIFEST_SHA LANE PAGE | reopen-heterogeneous-pages DIR MANIFEST_SHA | inspect-heterogeneous-overlap RECEIPT CONSUMER RUN DOC SNAPSHOT DIGEST | inspect-heterogeneous-source-demands RECEIPT CONSUMER RUN DOC SNAPSHOT DIGEST | inspect-heterogeneous-usability RECEIPT CONSUMER RUN DOC SNAPSHOT DIGEST | inspect-indexed-native-meet RECEIPT CONSUMER REVISION RUN DOC SNAPSHOT DIGEST BATCH_REFS_JSON | inspect-indexed-inventory RECEIPT CONSUMER REQUIRED_LANES_JSON | CONSUMER ACCESS SELECTOR SELECTOR ... | licensed-semantic REVISION BATCH_REFS_JSON RUN DOC SNAPSHOT DIGEST OBSERVATION CONSUMER QUERY EVIDENCE REPO SHA PATH THREAD | predicate-transport REVISION BATCH_REFS_JSON RUN DOC SNAPSHOT DIGEST | semantic-candidates REVISION BATCH_REFS_JSON RUN DOC SNAPSHOT DIGEST | coordinate-meet REVISION BATCH_REFS_JSON RUN DOC SNAPSHOT DIGEST | numeric-action-roles RUN DOC SNAPSHOT DIGEST MENTION_TOKEN_IDS_JSON | article-actions REVISION BATCH_REFS_JSON MENTION_REFS_JSON | run-pnf-cohort CONSUMER ACCESS VIEWS_JSON AXES_JSON --commit | inspect-query-context-capsule FAMILY QUERY EVIDENCE_JSON | expand-query-context-capsule FAMILY QUERY EVIDENCE_JSON EXPECTED_DIGEST | archive-operator-workbench FAMILY QUERY EVIDENCE_JSON EXPECTED --commit | reopen-operator-history FAMILY ARCHIVE_SHA256 | inspect-operator-family-workbench FAMILY QUERY EVIDENCE_JSON | inspect-licensed-view-cohort FAMILY QUERY EVIDENCE_JSON | licensed-reciprocal FAMILY LEFT RIGHT QUERY EVIDENCE REPO SHA PATH THREAD | reciprocal FAMILY LEFT RIGHT | participant FAMILY FILLER_REF | seed-pnf-pair-scoped CONSUMER LEFT_BATCH LEFT_PRED RIGHT_BATCH RIGHT_PRED AXES_JSON | inspect-mabo-formal-demands OBLIGATION | inspect-investigation FAMILY | inspect-recorded-parity FAMILY | inspect-local-research FAMILY | plan-local-research FAMILY CALIBRATION_JSON_PATH | inspect-research-frontier FAMILY | inspect FAMILY | prepare-revision FAMILY OLD_SELECTOR NEW_SELECTOR | inspect-revision TRANSITION | review-revision TRANSITION COMMAND REVIEWER accept|reject|abstain | publish-revision TRANSITION".into())
    }
}

#[cfg(test)]
mod checked_full_book_pair_tests{
    use super::*;
    use serde_json::json;
    #[test]
    fn checked_role_inverse_uses_factor_refs_not_fabricated_numeric_ids(){
        let row=json!({"original_relation":{"projection_policy":"checked-direct-dependency-v2","predicate_candidate_ref":"p",
            "role_refs":[{"role":"head","candidate_ref":"p","occurrence":0},{"role":"nsubj","candidate_ref":"a","occurrence":0}],
            "native_metadata_refs":["syntax:predicate-ordinal:1"]},
            "role_inverse":[{"original_role":{"role":"head","occurrence":0},"original_atom":{"candidate_ref":"p"},"numeric_token_id":null},
                {"original_role":{"role":"nsubj","occurrence":0},"original_atom":{"candidate_ref":"a"},"numeric_token_id":null}]});
        let obs=json!({"predicate_candidate_ref":"p","role_bindings":[{"role_ref":"syntax:nsubj","filler_candidate_ref":"a","occurrence":0}],
            "native_metadata_refs":["syntax:predicate-ordinal:1","native-source-family:document"]});
        assert!(checked_book_role_inverse(&row,&obs).is_ok());
        let mut foreign=obs.clone();foreign["role_bindings"][0]["filler_candidate_ref"]=json!("b");
        assert!(checked_book_role_inverse(&row,&foreign).is_err());
        let mut numeric=row.clone();numeric["role_inverse"][0]["numeric_token_id"]=json!(1);
        assert!(checked_book_role_inverse(&numeric,&obs).is_err());
    }
}

#[cfg(test)]
mod source_route_seed_tests{
    use super::*;
    use serde_json::json;
    #[test]
    fn only_known_seed_marker_and_identity_may_change(){
        let original=json!({"observation_ref":"original","provenance_refs":["batch","digest"],"role_bindings":["a"]});
        let seed=json!({"observation_ref":"seed","provenance_refs":["batch","digest","native-pnf-existing-run"],"role_bindings":["a"]});
        assert!(exact_seed_observation(&seed,&original).is_ok());
        let mut bad=seed.clone();bad["role_bindings"][0]=json!("b");
        assert!(exact_seed_observation(&bad,&original).is_err());
        let mut bad=seed.clone();bad["provenance_refs"][0]=json!("foreign");
        assert!(exact_seed_observation(&bad,&original).is_err());
    }
}

#[cfg(test)]
mod indexed_checked_selection_tests{
    use super::*;
    use serde_json::json;
    #[test]
    fn original_indexed_occurrences_are_not_collapsed_by_same_span(){
        let a="a".repeat(64);
        let row=json!({"predicate":{"surface":"met","start_char":0,"end_char":3}});
        let member=json!({"original":row});
        let mut receipt=json!({"schema":"slr.jmd-indexed-world-fibre-receipt.v1","qid":"Q9","title":"Example",
            "source_observation_checked":true,"cross_source_alignment_paid":false,"world_truth_paid":false,
            "source_sha256":a,"original_slr_sha256":a,"projection_sha256":a,"entity_sha256":a,"entity_revision":42,
            "inventory":{"schema":"slr.jmd-indexed-world-fibre.v1","qid":"Q9","title":"Example","article_revision":"enwiki-revid:23",
                "article_lanes":{"event_candidates":[row]},"wikidata_lanes":{},"semantic_coverage_paid":false,
                "cross_source_alignment_paid":false,"world_truth_paid":false}});
        assert_eq!(indexed_head_coordinate_count(&receipt,&member).unwrap(),1);
        receipt["inventory"]["article_lanes"]["event_candidates"].as_array_mut().unwrap().push(row);
        assert_eq!(indexed_head_coordinate_count(&receipt,&member).unwrap(),2);
        receipt["inventory"]["article_lanes"]["event_candidates"][1]["predicate"]["end_char"]=json!(4);
        assert!(indexed_head_coordinate_count(&receipt,&member).is_err());
    }
}

#[cfg(test)]
mod family_name_witness_tests{
    use super::*;
    use serde_json::json;
    #[test]
    fn exact_full_name_and_participant_containment_not_lemma_or_same_name(){
        let region=json!({"revision":"rev","parser_run_ref":"run","region_ref":"region"});
        let demand=json!({"original_coordinate":{"source_revision_ref":"rev","parser_run_ref":"run",
            "original_region_ref":"region","span":[10,20],"literal":"Alice Chen"},"candidate_search_literal":"Alice Chen",
            "candidate_only":true,"identity_paid":false,"creates_acquisition_authority":false,"provider_acquisition_executed":false,"page_search_candidate":true});
        let f=json!({"span":[16,20],"literal":"Chen"});
        assert!(name_contains_factor(&demand,&f,&region).unwrap());
        let mut foreign=region.clone();foreign["region_ref"]=json!("other");
        assert!(!name_contains_factor(&demand,&f,&foreign).unwrap());
        assert!(name_contains_factor(&demand,&json!({"span":[16,20],"literal":"Chan"}),&region).is_err());
        assert!(!name_contains_factor(&demand,&json!({"span":[21,25],"literal":"Chen"}),&region).unwrap());
        assert!(!participant_role("syntax:aux"));assert!(participant_role("syntax:nsubj"));
    }
}
