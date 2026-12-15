//! Native article -> persisted parser -> full mention inventory -> original
//! Wikidata search alternatives -> revision-bound RDF sitelink candidates.
//! SensibLaw is historical prototype; golden Agda/Lean own proof authority.
//! These are candidate acquisition routes, not proofs of identity or events.
use crate::recursive_article_campaign::{ArticleKey,ArticlePacket,Campaign};
use sensiblaw_core::source_ingest::SourceFamily;
use sensiblaw_pg_source_store::{DatabaseConfig,prepare_db_native_long_source,
    load_generic_text_source,inspect_original_source_page_demands,query_native_original_predicates_with_moments,query_native_source_report_with_moments,
    query_native_source_report_with_moments_and_delta,query_native_source_report_with_delta};
use sensiblaw_proof_search_loop::gap_world_routes::{Association,GapWorldGraph,Node,NodeKind,native_predicate_name_inventory};
use sensiblaw_proof_search_loop::world_observation::{WorldObservation,GetterBackend,
    FreshnessStatus,RetrievalStatus,ProvenanceClass};
use sensiblaw_wikimedia_candidate_provider::{parse_exact_article_rendering,
    parse_name_search_candidates,fetch_name_search_candidates,fetch_name_search_candidates_page,AcquiredEntityRdf,
    fetch_latest_entity_rdf_revision_receipt,entity_revision_receipt_from_rdf,
    emit_multilingual_wikipedia_candidates_from_rdf};
use sensiblaw_route_selector::decode_route_candidate;
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::collections::{BTreeMap,BTreeSet};
fn digest(bytes:&[u8])->String{format!("{:x}",Sha256::digest(bytes))}
fn string<'a>(v:&'a Value,k:&str)->Result<&'a str,String>{
    v[k].as_str().filter(|s|!s.trim().is_empty()).ok_or_else(||format!("missing {k}"))
}
#[derive(Clone,Debug)]
pub struct NativeArticleChart{
    pub parent:ArticleKey,
    pub projection:Value,
    pub source_ref:String,
    pub acquisition_ref:String,
    pub canonical_text:String,
}
/// Verify exact original bytes, then reuse the existing canonical projection.
/// The projection remains a manifestation (not proof of historic template state).
pub fn article_chart(packet:&ArticlePacket,html:&[u8])->Result<NativeArticleChart,String>{
    let route=string(&packet.receipt,"candidate_route")?;
    let parent=packet.reopen(route)?;
    let (projection,canonical_text)=parse_exact_article_rendering(route,parent.page,parent.revision,
        &packet.receipt,html).map_err(|e|e.to_string())?;
    let source_ref=string(&packet.receipt,"original_revision_ref")?.to_owned();
    let acquisition_ref=format!("wikipedia-projection:sha256:{}",digest(&serde_json::to_vec(&projection).map_err(|e|e.to_string())?));
    Ok(NativeArticleChart{parent,projection,source_ref,acquisition_ref,canonical_text})
}
/// Direct call to the existing native parser queue. Caller archives raw HTML,
/// original packet and projection before commit. No new parsing implementation.
pub fn prepare_article_chart(db:&DatabaseConfig,packet:&ArticlePacket,html:&[u8],
    parser:&str,version:&str,model:&str,config:&str,authorized:bool)->Result<Value,String>{
    if !authorized{return Err("native ingestion not authorized".into());}
    let chart=article_chart(packet,html)?;
    let revision=sensiblaw_pg_source_store::canonical_generic_source_revision_ref(
        &chart.source_ref,"wikimedia",&chart.acquisition_ref,&digest(chart.canonical_text.as_bytes()),"text/plain");
    let prepared=prepare_db_native_long_source(db,&chart.source_ref,&revision,"wikimedia",
        &chart.acquisition_ref,SourceFamily::Wiki,None,None,&chart.canonical_text,
        parser,version,model,config).map_err(|e|e.to_string())?;
    Ok(json!({"projection":chart.projection,"source_revision_ref":prepared.source.source_revision_ref,
        "parser_run_ref":prepared.parser_run.parser_run_ref,"regions":prepared.semantic_region_count,
        "queued":prepared.newly_enqueued_job_count,"reused":prepared.reused_existing_job_count,
        "candidate_only":true,"world_truth_paid":false}))
}
/// Reopen the persisted native chart and original mention owner after parser
/// completion. Require original-revision + projection binding, not equal text alone.
pub fn load_article_mentions(db:&DatabaseConfig,packet:&ArticlePacket,html:&[u8],
    revision:&str,parser_run:&str,consumer:&str)->Result<Value,String>{
    let chart=article_chart(packet,html)?;
    let (stored,text)=load_generic_text_source(db,revision).map_err(|e|e.to_string())?;
    if stored.source_ref!=chart.source_ref||stored.acquisition_receipt_ref!=chart.acquisition_ref||
        text!=chart.canonical_text||stored.content_digest_ref!=format!("sha256:{}",digest(text.as_bytes())){
        return Err("foreign native article chart".into());
    }
    let panel=inspect_original_source_page_demands(db,revision,parser_run,consumer).map_err(|e|e.to_string())?;
    validate_inventory(&panel,&text)?;
    Ok(panel)
}
/// Concrete PG-backed re-entry from an existing checked native numeric
/// packet. Reuse the original predicate inventory and the original native
/// name span owner; route from exact event coordinates, not article subject.
pub fn reenter_article_discovery(db:&DatabaseConfig,campaign:&mut Campaign,graph:&mut GapWorldGraph,
    packet:&ArticlePacket,html:&[u8],revision:&str,parser_run:&str,consumer:&str,
    numeric_run:&str,document:&str,snapshot:&str,packet_digest:&str,language:&str,
    ledger:&MentionLedger)->Result<Value,String>{
    let names=load_article_mentions(db,packet,html,revision,parser_run,consumer)?;
    let (native,moments)=query_native_original_predicates_with_moments(db.database_url(),numeric_run,
        parser_run,document,snapshot,packet_digest,revision,string(&names,"source_sha256")?,consumer,
        &sensiblaw_proof_search_loop::world_observation::source_report_batch_feature_row,
        &sensiblaw_proof_search_loop::world_observation::source_mp_incremental_diagnostic,
        std::env::var("SLR_NATIVE_MP_VERIFY_FULL").as_deref()==Ok("1"))
        .map_err(|e|e.to_string())?;
    if native["source_revision_ref"]!=revision||native["parser_run_ref"]!=parser_run||
        native["exact_persisted_packet_readback"]!=true{return Err("foreign native relation packet".into());}
    reenter_checked_source_report(campaign,graph,packet,html,revision,parser_run,language,ledger,names,native,moments)
}

/// Ordinary candidate discovery does not demand numeric token/identity
/// publication. The original source report producer owns exact source and
/// factor checks; historical proof callers still use the anchored entrypoint.
pub fn reenter_article_source_report(db:&DatabaseConfig,campaign:&mut Campaign,graph:&mut GapWorldGraph,
    packet:&ArticlePacket,html:&[u8],revision:&str,parser_run:&str,consumer:&str,language:&str,
    ledger:&MentionLedger)->Result<Value,String>{
    reenter_article_source_report_with_checkpoint(db,campaign,graph,packet,html,revision,parser_run,consumer,language,ledger,None)
}

/// Explicit pinned campaign operation. An old caller keeps the original
/// compatibility contract; no automatic head lookup or silent rebase on retry.
pub fn reenter_article_source_report_with_checkpoint(db:&DatabaseConfig,campaign:&mut Campaign,graph:&mut GapWorldGraph,
    packet:&ArticlePacket,html:&[u8],revision:&str,parser_run:&str,consumer:&str,language:&str,
    ledger:&MentionLedger,checkpoint:Option<&Value>)->Result<Value,String>{
    let chart=article_chart(packet,html)?;
    if checkpoint.is_some()||std::env::var("SLR_NATIVE_GRAPH_DELTA").as_deref()==Ok("1"){
        // Guarded migration path, not a migrated campaign checkpoint.
        let mut staged=None;
        let (_,_,_,pg_receipt)=query_native_source_report_with_moments_and_delta(db,revision,parser_run,consumer,
            &digest(chart.canonical_text.as_bytes()),&chart.source_ref,&chart.acquisition_ref,
            &sensiblaw_proof_search_loop::world_observation::source_report_batch_feature_row,
            &sensiblaw_proof_search_loop::world_observation::source_mp_incremental_diagnostic,
            std::env::var("SLR_NATIVE_MP_VERIFY_FULL").as_deref()==Ok("1"),
            |names,native,moments|{
                validate_inventory(names,&chart.canonical_text)?;
                if native["source_revision_ref"]!=revision||native["parser_run_ref"]!=parser_run
                    ||native["historical_packet_anchor_reopened"]!=false||native["exact_persisted_packet_readback"]!=false{
                    return Err("foreign original source report".into());
                }
                let (next,associations,nominations,receipt)=stage_source_report_reentry(campaign,packet,html,
                    revision,parser_run,language,ledger,names.clone(),native.clone(),moments.clone())?;
                graph.check_append(&associations).map_err(|e|format!("{e:?}"))?;
                let rows=receipt["mention_routes"]["rows"].as_array().ok_or("missing original mention routing rows")?;
                if receipt["page_subject_routes"]["status"]=="entity_pending"||
                    rows.iter().any(|r|matches!(r["status"].as_str(),Some("search_pending"|"continuation_pending"))
                        ||r["alternatives"].as_array().is_some_and(|a|a.iter().any(|x|x["state"]=="entity_pending"))){
                    return Err("original mention frontier still pending; rebuild workset and resume".into());
                }
                let mut delta=json!({"schema":"slr.source-candidate-delta.v1",
                    "article_route":packet.receipt["candidate_route"],"associations":associations,
                    "nominations":nominations,"candidate_only":true,"proof_payment_created":false,"world_truth_paid":false});
                if let Some(request)=checkpoint{delta["campaign_step"]=request.clone();}
                staged=Some((next,associations,receipt));
                Ok(Some(delta))
            }).map_err(|e|e.to_string())?;
        let (next,associations,mut receipt)=staged.ok_or("missing staged source delta")?;
        let pg_receipt=pg_receipt.ok_or("missing committed source delta receipt")?;
        if let Some(step)=pg_receipt.get("candidate_campaign_step").filter(|v|!v.is_null()){
            if step["current_sequence"]!=step["sequence"]{
                return Err("historical campaign operation recovered; local mirror is behind current PG head".into());
            }
        }
        graph.append_checked(associations).map_err(|e|format!("{e:?}"))?;
        *campaign=next;
        receipt["native_graph_delta"]=pg_receipt;
        return Ok(receipt);
    }
    let (names,native,moments)=query_native_source_report_with_moments(db,revision,parser_run,consumer,
        &digest(chart.canonical_text.as_bytes()),&chart.source_ref,&chart.acquisition_ref,
        &sensiblaw_proof_search_loop::world_observation::source_report_batch_feature_row,
        &sensiblaw_proof_search_loop::world_observation::source_mp_incremental_diagnostic,
        std::env::var("SLR_NATIVE_MP_VERIFY_FULL").as_deref()==Ok("1")).map_err(|e|e.to_string())?;
    validate_inventory(&names,&chart.canonical_text)?;
    if native["source_revision_ref"]!=revision||native["parser_run_ref"]!=parser_run
        ||native["historical_packet_anchor_reopened"]!=false||native["exact_persisted_packet_readback"]!=false{
        return Err("foreign original source report".into());
    }
    reenter_checked_source_report(campaign,graph,packet,html,revision,parser_run,language,ledger,names,native,moments)
}


/// Native-only publication: exact source and provider inverse, no Campaign
/// mirror or graph restore. All incidence conflicts are checked by the
/// original serializable PostgreSQL publisher. The strict acquisition
/// operation is required. MP is explicitly deferred, never claimed paid.
pub fn publish_indexed_article_source_report(db:&DatabaseConfig,packet:&ArticlePacket,html:&[u8],
    revision:&str,parser_run:&str,consumer:&str,language:&str,ledger:&MentionLedger,checkpoint:&Value)
    ->Result<Value,String>{
    if checkpoint["consumer_ref"]!=consumer||checkpoint["source_revision_ref"]!=revision
        ||checkpoint["parser_run_ref"]!=parser_run||checkpoint["acquisition_operation_ref"].as_str().is_none()
        ||checkpoint["acquisition_operation_ref"]!=checkpoint["operation_ref"]{
        return Err("foreign strict native checkpoint".into());
    }
    let chart=article_chart(packet,html)?;
    let mut receipt=None;
    let (_,_,_,pg)=query_native_source_report_with_delta(db,revision,parser_run,consumer,
        &digest(chart.canonical_text.as_bytes()),&chart.source_ref,&chart.acquisition_ref,
        |names,native,moments|{
            validate_inventory(names,&chart.canonical_text)?;
            if native["source_revision_ref"]!=revision||native["parser_run_ref"]!=parser_run
                ||native["historical_packet_anchor_reopened"]!=false||native["exact_persisted_packet_readback"]!=false{
                return Err("foreign original source report".into());
            }
            let (associations,nominations,local)=collect_source_report_delta(packet,html,revision,parser_run,
                language,ledger,names.clone(),native.clone(),moments.clone())?;
            let rows=local["mention_routes"]["rows"].as_array().ok_or("missing original mention routing rows")?;
            if local["page_subject_routes"]["status"]=="entity_pending"||
                rows.iter().any(|r|matches!(r["status"].as_str(),Some("search_pending"|"continuation_pending"))
                    ||r["alternatives"].as_array().is_some_and(|a|a.iter().any(|x|x["state"]=="entity_pending"))){
                return Err("original mention frontier still pending".into());
            }
            let delta=json!({"schema":"slr.source-candidate-delta.v1",
                "article_route":packet.receipt["candidate_route"],"associations":associations,
                "nominations":nominations,"campaign_step":checkpoint,"candidate_only":true,
                "proof_payment_created":false,"world_truth_paid":false});
            receipt=Some(local);
            Ok(Some(delta))
        }).map_err(|e|e.to_string())?;
    let mut local=receipt.ok_or("missing source-local receipt")?;
    local["native_graph_delta"]=pg.ok_or("missing committed source receipt")?;
    local["legacy_mirror_advanced"]=json!(false);
    local["global_mp_paid"]=json!(false);
    Ok(local)
}

/// Publish exact source-local incidence independently of external discovery.
/// No provider ledger is consumed: missing external keys remain pending in
/// the original workset; a later full publication adds external incidence.
pub fn publish_indexed_source_representation(db:&DatabaseConfig,packet:&ArticlePacket,html:&[u8],
    revision:&str,parser:&str,consumer:&str,campaign:&str,operation:&str,binding:&Value)->Result<Value,String>{
    let chart=article_chart(packet,html)?;
    if binding["source_revision_ref"]!=revision||binding["parser_run_ref"]!=parser||binding["render_sha256"]!=digest(html){
        return Err("foreign source representation binding".into());}
    let language=string(binding,"language")?;
    let (_,_,_,pg)=query_native_source_report_with_delta(db,revision,parser,consumer,
        &digest(chart.canonical_text.as_bytes()),&chart.source_ref,&chart.acquisition_ref,
        |names,native,moments|{
            validate_inventory(names,&chart.canonical_text)?;
            let demands=names["demands"].as_array().ok_or("missing original demands")?;
            let mut keys=BTreeSet::new();let mut eligible=0usize;
            for d in demands{
                if d["page_search_candidate"]==true{
                    eligible+=1;
                    keys.insert(serde_json::to_string(&SearchKey{literal:string(d,"candidate_search_literal")?.into(),
                        language:language.into()}).map_err(|e|e.to_string())?);
                }
            }
            let subjects=sensiblaw_wikimedia_candidate_provider::reopen_discovery_page_subject(&packet.receipt,&packet.discovery)
                .map_err(|e|e.to_string())?.into_iter().map(|q|serde_json::to_string(&q).map_err(|e|e.to_string()))
                .collect::<Result<Vec<_>,_>>()?;
            let (associations,nominations,_)=collect_source_report_delta(packet,html,revision,parser,language,
                &MentionLedger::default(),names.clone(),native.clone(),moments.clone())?;
            Ok(Some(json!({"schema":"slr.source-candidate-delta.v1","article_route":packet.receipt["candidate_route"],
                "associations":associations,"nominations":nominations,"candidate_only":true,
                "proof_payment_created":false,"world_truth_paid":false,
                "source_representation":{"schema":"slr.source-representation-binding.v1","campaign_ref":campaign,
                    "operation_ref":operation,"binding":binding,"search_keys":keys,"subject_keys":subjects,
                    "original_demands":demands.len(),"eligible_occurrences":eligible,
                    "mention_inventory_sha256":digest(&serde_json::to_vec(names).map_err(|e|e.to_string())?),
                    "external_coverage_paid":false,"candidate_only":true}})))
        }).map_err(|e|e.to_string())?;
    pg.ok_or("missing committed source representation".into())
}

// Original entity checkpoint wire type shared by the native producer and driver.
#[derive(Clone,serde::Serialize,serde::Deserialize)]
pub struct EntityCheckpoint{
    pub qid:String,pub revision_id:u64,pub source_revision_ref:String,pub content_digest_ref:String,
    pub rdf_bytes:Vec<u8>,pub candidate_only:bool,pub semantic_promotion:bool,
}
impl From<AcquiredEntityRdf> for EntityCheckpoint{
    fn from(e:AcquiredEntityRdf)->Self{Self{qid:e.qid,revision_id:e.revision_id,
        source_revision_ref:e.source_revision_ref,content_digest_ref:e.content_digest_ref,
        rdf_bytes:e.rdf_bytes,candidate_only:e.candidate_only,semantic_promotion:e.semantic_promotion}}
}
impl From<EntityCheckpoint> for AcquiredEntityRdf{
    fn from(e:EntityCheckpoint)->Self{Self{qid:e.qid,revision_id:e.revision_id,
        source_revision_ref:e.source_revision_ref,content_digest_ref:e.content_digest_ref,
        rdf_bytes:e.rdf_bytes,candidate_only:e.candidate_only,semantic_promotion:e.semantic_promotion}}
}

fn checked_enrichment_inputs(searches:&BTreeMap<String,&[u8]>,entities:&BTreeMap<String,&[u8]>,language:&str)
    ->Result<(MentionLedger,Vec<Value>,BTreeSet<SearchKey>),String>{
    if searches.is_empty()||searches.len()>32||entities.len()>10000{return Err("invalid enrichment batch bound".into());}
    let mut ledger=MentionLedger::default();let mut readsets=Vec::new();
    let mut keys=BTreeSet::new();let mut used_entities=BTreeSet::new();
    for (key,raw) in searches{
        let (actual,result):(SearchKey,Result<MentionSearch,String>)=serde_json::from_slice(raw).map_err(|e|e.to_string())?;
        if serde_json::to_string(&actual).map_err(|e|e.to_string())?!=*key||actual.language!=language||!keys.insert(actual.clone()){
            return Err("foreign enrichment search key".into());}
        let mut image=BTreeSet::new();let mut pending=false;let mut pages=0usize;
        if let Ok(search)=&result{
            pending=search.needs_page();
            let checked=search.checked_pages(&actual)?;pages=checked.len();
            for (page,_) in checked{
                for h in page["candidates"].as_array().ok_or("missing original candidates")?{
                    image.insert(serde_json::to_string(string(h,"qid_candidate")?).map_err(|e|e.to_string())?);
                }
            }
        }
        let mut entity_refs=Vec::new();let mut missing=Vec::new();
        for q in image{
            let Some(bytes)=entities.get(&q) else{missing.push(q);continue;};
            if used_entities.insert(q.clone()){
                let (qid,result):(String,Result<EntityCheckpoint,String>)=serde_json::from_slice(bytes).map_err(|e|e.to_string())?;
                if serde_json::to_string(&qid).map_err(|e|e.to_string())?!=q{return Err("foreign entity enrichment key".into());}
                ledger.entities.insert(qid,result.map(AcquiredEntityRdf::from));
            }
            entity_refs.push(json!({"record_key":q,"payload_sha256":digest(bytes)}));
        }
        ledger.searches.insert(actual,result);
        readsets.push(json!({"search_key":key,"search_payload_sha256":digest(raw),"entities":entity_refs,
            "terminal_complete":!pending&&missing.is_empty(),"missing_entity_keys":missing,
            "search_pending":pending,"search_page_count":pages}));
    }
    if used_entities!=entities.keys().cloned().collect::<BTreeSet<_>>(){return Err("foreign enrichment entity member".into());}
    Ok((ledger,readsets,keys))
}

/// Publish selected terminal search observations and currently completed
/// members of their entity image. Missing alternatives remain pending;
/// a later immutable contribution may extend that image. The
/// full original source inventory is checked once per bounded batch.
pub fn publish_indexed_source_enrichment(db:&DatabaseConfig,packet:&ArticlePacket,html:&[u8],
    consumer:&str,campaign:&str,operation:&str,binding:&Value,
    searches:&BTreeMap<String,&[u8]>,entities:&BTreeMap<String,&[u8]>)->Result<Value,String>{
    let revision=string(binding,"source_revision_ref")?;let parser=string(binding,"parser_run_ref")?;
    let language=string(binding,"language")?;
    let chart=article_chart(packet,html)?;
    if binding["render_sha256"]!=digest(html){return Err("foreign source enrichment rendering".into());}
    let (ledger,readsets,keys)=checked_enrichment_inputs(searches,entities,language)?;
    let (_,_,_,pg)=query_native_source_report_with_delta(db,revision,parser,consumer,
        &digest(chart.canonical_text.as_bytes()),&chart.source_ref,&chart.acquisition_ref,
        |names,_native,_moments|{
            validate_inventory(names,&chart.canonical_text)?;
            let inventory_sha=digest(&serde_json::to_vec(names).map_err(|e|e.to_string())?);
            let mut subset=names.clone();let mut demands=Vec::new();let mut seen=BTreeSet::new();
            for d in names["demands"].as_array().ok_or("missing source demands")?{
                if d["page_search_candidate"]!=true{continue;}
                let k=SearchKey{literal:string(d,"candidate_search_literal")?.into(),language:language.into()};
                if keys.contains(&k){seen.insert(k);demands.push(d.clone());}
            }
            if seen!=keys{return Err("enrichment key outside original mention inventory".into());}
            subset["demands"]=json!(demands);
            let (associations,nominations,_receipt)=collect_mentions(packet,html,&subset,language,&ledger)?;
            let nominations=nominations.into_iter().collect::<BTreeSet<_>>().into_iter()
                .map(|(route,witness_ref)|json!({"route":route,"witness_ref":witness_ref})).collect::<Vec<_>>();
            let route=string(&packet.receipt,"candidate_route")?;
            Ok(Some(json!({"schema":"slr.source-candidate-delta.v1","article_route":route,
                "associations":associations,"nominations":nominations,"candidate_only":true,
                "proof_payment_created":false,"world_truth_paid":false,
                "source_enrichment":{"schema":"slr.source-discovery-enrichment.v1","article_route":route,
                    "campaign_ref":campaign,"operation_ref":operation,"binding":binding,
                    "mention_inventory_sha256":inventory_sha,"search_readsets":readsets,"candidate_only":true}})))
        }).map_err(|e|e.to_string())?;
    pg.ok_or("missing committed enrichment".into())
}

fn reenter_checked_source_report(campaign:&mut Campaign,graph:&mut GapWorldGraph,
    packet:&ArticlePacket,html:&[u8],revision:&str,parser_run:&str,language:&str,
    ledger:&MentionLedger,names:Value,native:Value,moments:Value)->Result<Value,String>{
    let (staged,associations,_,receipt)=stage_source_report_reentry(campaign,packet,html,revision,parser_run,
        language,ledger,names,native,moments)?;
    graph.append_checked(associations).map_err(|e|format!("{e:?}"))?;
    *campaign=staged;
    Ok(receipt)
}

fn stage_source_report_reentry(campaign:&Campaign,packet:&ArticlePacket,html:&[u8],
    revision:&str,parser_run:&str,language:&str,ledger:&MentionLedger,names:Value,native:Value,moments:Value)
    ->Result<(Campaign,Vec<Association>,Vec<Value>,Value),String>{
    let (associations,nominations,receipt)=collect_source_report_delta(packet,html,revision,parser_run,language,ledger,names,native,moments)?;
    let parent=article_chart(packet,html)?.parent;
    let mut staged=campaign.clone();
    staged.nominate_many(&parent,nominations.iter().map(|n|(
        n["route"].as_str().unwrap_or_default().to_owned(),n["witness_ref"].as_str().unwrap_or_default().to_owned())))?;
    Ok((staged,associations,nominations,receipt))
}

/// Pure source-local evidence fold. Both reference and native publication
/// use this constructor; only the reference path mutates a Campaign.
fn collect_source_report_delta(packet:&ArticlePacket,html:&[u8],revision:&str,parser_run:&str,
    language:&str,ledger:&MentionLedger,names:Value,native:Value,moments:Value)
    ->Result<(Vec<Association>,Vec<Value>,Value),String>{
    let inventory=native_predicate_name_inventory(&native,&names).map_err(|e|format!("{e:?}"))?;
    let chart=article_chart(packet,html)?;
    let source_report_only=native["historical_packet_anchor_reopened"]==false;
    let route=string(&packet.receipt,"candidate_route")?;
    let article=node(NodeKind::Article,route);
    let hash=format!("sha256:{}",digest(chart.canonical_text.as_bytes()));
    let mut associations=inventory.associations;
    let mut seen_events=BTreeSet::new();
    // Even a predicate with no named participant remains a source-local
    // event anchor. The exact original packet contains the inverse.
    for answer in native["answers"].as_array().ok_or("missing native predicate inventory")?{
        seen_events.insert(Node::event(revision,string(answer,"relation_ref")?));
    }
    for a in &associations{
        if a.left.kind==NodeKind::Event{seen_events.insert(a.left.clone());}
    }
    let event_refs=seen_events.iter().map(Node::coordinate).collect::<BTreeSet<_>>();
    for event in seen_events{
        associations.push(edge(article.clone(),event.clone(),"candidate:article-recorded-event",
            revision,&hash,json!({"source_revision_ref":revision,"event_coordinate":event.coordinate(),
                "relation_inventory_sha256":native["recorded_inventory_sha256"],"article_revision":packet.receipt}))?);
    }
    let mut subject_nomination=Vec::new();
    let mut subject_receipt=json!({"status":"no_recorded_page_subject","routes":[]});
    if let Some(qid)=sensiblaw_wikimedia_candidate_provider::reopen_discovery_page_subject(&packet.receipt,&packet.discovery)
        .map_err(|e|e.to_string())?{
        let source=string(&packet.receipt,"original_revision_ref")?;
        let subject_edge=edge(article.clone(),node(NodeKind::Entity,&qid),"candidate:article-page-subject",
            source,&format!("sha256:{}",digest(&packet.discovery)),json!({"qid":qid,"page":packet.receipt}))?;
        let subject_ref=subject_edge.observation.request_ref.clone();
        associations.push(subject_edge);
        let mut routes=Vec::new();
        let status=match ledger.entities.get(&qid){
            None=>"entity_pending",
            Some(Err(_))=>"entity_failed",
            Some(Ok(raw))=>{
                let reopened=entity_revision_receipt_from_rdf(&qid,raw.revision_id,raw.rdf_bytes.clone()).map_err(|e|e.to_string())?;
                if &reopened!=raw{return Err("page subject RDF receipt mismatch".into());}
                let mut wire=Vec::new();
                emit_multilingual_wikipedia_candidates_from_rdf(&qid,raw.rdf_bytes.as_slice(),&mut wire)
                    .map_err(|e|e.to_string())?;
                let mut cursor=std::io::Cursor::new(wire);
                while let Some(r)=decode_route_candidate(&mut cursor).map_err(|e|e.to_string())?{
                    if r.source_ref!=qid{return Err("foreign page subject sitelink".into());}
                    let association=edge(node(NodeKind::Entity,&qid),node(NodeKind::Article,&r.target_ref),"candidate:rdf-sitelink",
                        &raw.source_revision_ref,&raw.content_digest_ref,
                        json!({"candidate_id":r.candidate_id,"source_ref":r.source_ref,"target_ref":r.target_ref}))?;
                    if r.target_ref!=route{
                        subject_nomination.push((r.target_ref.clone(),format!("{subject_ref}:{}",association.observation.request_ref)));
                    }
                    routes.push(r.target_ref);associations.push(association);
                }
                if routes.is_empty(){"no_recorded_sitelinks"}else{"candidate_sitelinks"}
            }
        };
        subject_receipt=json!({"qid":qid,"status":status,"routes":routes,"identity_paid":false});
    }
    let source=string(&packet.receipt,"original_revision_ref")?;
    for row in packet.links["rows"].as_array().ok_or("missing original link rows")?{
        if let Some(target)=row["candidate_route"].as_str(){
            if target!=route{associations.push(edge(article.clone(),node(NodeKind::Article,target),
                "candidate:article-explicit-link",source,&format!("sha256:{}",digest(&packet.link_response)),row.clone())?);}
        }
    }
    let (mention_associations,mention_nominations,receipt)=collect_mentions(packet,html,&names,language,ledger)?;
    associations.extend(mention_associations);
    // Explicit original links are retained with their exact witnesses.
    // Re-nomination in the reference path is idempotent.
    let mut link_nominations=Vec::new();
    for row in packet.links["rows"].as_array().ok_or("missing original link rows")?{
        if let Some(route)=row["candidate_route"].as_str(){
            let ordinal=row["ordinal"].as_u64().ok_or("missing original link ordinal")?;
            link_nominations.push((route.to_owned(),format!("mediawiki:{}:{}:{}:link:{ordinal}",
                chart.parent.site,chart.parent.page,chart.parent.revision)));
        }
    }
    let nominations=subject_nomination.into_iter().chain(mention_nominations).chain(link_nominations).collect::<BTreeSet<_>>()
        .into_iter().map(|(route,witness_ref)|json!({"route":route,"witness_ref":witness_ref})).collect();
    Ok((associations,nominations,json!({"schema":"slr.recursive-native-discovery-reentry.v1","source_revision_ref":revision,
        "parser_run_ref":parser_run,"event_dependency_coordinates":event_refs,
        "name_inventory":names,"recorded_relation_query":native,"mention_routes":receipt,"page_subject_routes":subject_receipt,
        "persistent_candidate_moments":moments,"direct_original_source_report":source_report_only,
        "numeric_publication_required_for_discovery":false,
        "candidate_only":true,"proof_payment_created":false,"world_truth_paid":false})))
}

fn validate_inventory(panel:&Value,text:&str)->Result<(),String>{
    if panel["schema"]!="slr.original-source-name-demands.v1"||panel["candidate_only"]!=true||
        panel["identity_paid"]!=false||panel["world_truth_paid"]!=false||
        panel["source_sha256"]!=digest(text.as_bytes()){return Err("foreign name inventory".into());}
    let offsets:Vec<_>=text.char_indices().map(|(i,_)|i).chain(std::iter::once(text.len())).collect();
    let mut ids=BTreeSet::new();
    for d in panel["demands"].as_array().ok_or("missing demands")?{
        let id=string(d,"demand_ref")?;
        let c=&d["original_coordinate"];
        let a=usize::try_from(c["span"][0].as_u64().ok_or("missing start")?).map_err(|_|"invalid start")?;
        let b=usize::try_from(c["span"][1].as_u64().ok_or("missing end")?).map_err(|_|"invalid end")?;
        let literal=string(d,"candidate_search_literal")?;
        if !ids.insert(id)||a>=b||b>=offsets.len()||text.get(offsets[a]..offsets[b])!=Some(literal)||
            c["literal"]!=literal||d["candidate_only"]!=true||d["identity_paid"]!=false||
            !d["page_search_candidate"].is_boolean()||
            ["source_revision_ref","source_sha256","parser_run_ref","consumer_ref"].iter().any(|k|
                c[*k]!=panel[*k]){return Err("invalid native mention inverse".into());}
    }
    Ok(())
}
#[derive(Clone,Debug,PartialEq,Eq,PartialOrd,Ord, serde::Serialize, serde::Deserialize)]
pub struct SearchKey{pub literal:String,pub language:String}
#[derive(Clone,Debug, serde::Serialize, serde::Deserialize)]
pub struct MentionSearch{
    pub receipt:Value,pub raw:Vec<u8>,
    #[serde(default)] pub continuation_pages:Vec<MentionSearchPage>,
    #[serde(default)] pub continuation_error:Option<String>,
}
#[derive(Clone,Debug,serde::Serialize,serde::Deserialize)]
pub struct MentionSearchPage{pub offset:u64,pub receipt:Value,pub raw:Vec<u8>}
impl MentionSearch{
    /// Exact original pages, no synthetic merged provider response.
    pub fn checked_pages<'a>(&'a self,key:&SearchKey)->Result<Vec<(&'a Value,&'a [u8])>,String>{
        let first=parse_name_search_candidates(&key.literal,&key.language,&self.raw).map_err(|e|e.to_string())?;
        if first!=self.receipt{return Err("first search receipt mismatch".into());}
        let mut result=vec![(&self.receipt,self.raw.as_slice())];
        let mut next=first["provider_continuation"].as_u64();
        for page in &self.continuation_pages{
            if next!=Some(page.offset){return Err("foreign search continuation".into());}
            let checked=parse_name_search_candidates(&key.literal,&key.language,&page.raw).map_err(|e|e.to_string())?;
            if checked!=page.receipt{return Err("search continuation receipt mismatch".into());}
            next=checked["provider_continuation"].as_u64();
            if next.is_some_and(|n|n<=page.offset){return Err("nonadvancing search continuation".into());}
            result.push((&page.receipt,page.raw.as_slice()));
        }
        Ok(result)
    }
    pub fn next_offset(&self)->Option<u64>{
        self.continuation_pages.last().map(|p|&p.receipt).unwrap_or(&self.receipt)["provider_continuation"].as_u64()
    }
    pub fn needs_page(&self)->bool{self.continuation_error.is_none()&&self.next_offset().is_some()}
}
#[derive(Clone,Debug,Default)]
pub struct MentionLedger{
    pub searches:BTreeMap<SearchKey,Result<MentionSearch,String>>,
    pub entities:BTreeMap<String,Result<AcquiredEntityRdf,String>>,
}
impl MentionLedger{
    /// One explicit bounded provider call. Repeated exact literals reuse search
    /// bytes, not identity: all occurrence-specific edges are emitted separately.
    pub fn search(&mut self,key:SearchKey,authorized:bool)->Result<(),String>{
        if !authorized{return Err("search not authorized".into());}
        if !self.searches.contains_key(&key){
            let r=fetch_name_search_candidates(&key.literal,&key.language)
                .map(|(receipt,raw)|MentionSearch{receipt,raw,continuation_pages:vec![],continuation_error:None}).map_err(|e|e.to_string());
            self.searches.insert(key,r);
        }else if let Some(Ok(search))=self.searches.get_mut(&key){
            if search.needs_page(){
                search.checked_pages(&key)?;
                let offset=search.next_offset().ok_or("missing continuation")?;
                match fetch_name_search_candidates_page(&key.literal,&key.language,Some(offset)){
                    Ok((receipt,raw))=>{
                        if receipt["provider_continuation"].as_u64().is_some_and(|n|n<=offset){
                            search.continuation_error=Some("nonadvancing provider continuation".into());
                        }else{search.continuation_pages.push(MentionSearchPage{offset,receipt,raw});}
                    }
                    Err(e)=>search.continuation_error=Some(e.to_string())
                }
            }
        }
        Ok(())
    }
    /// Streaming equivalent: transient transport failures leave the original
    /// key/prefix pending, rather than permanently exhausting the obligation.
    /// A retry-after response stops the caller's bounded stream.
    pub fn search_stream(&mut self,key:SearchKey,session:&sensiblaw_wikimedia_candidate_provider::WikimediaRetrievalSession)
        ->Result<Option<String>,String>{
        use sensiblaw_wikimedia_candidate_provider::ProviderError;
        let offset=match self.searches.get(&key){
            None=>None,
            Some(Ok(s)) if s.needs_page()=>{s.checked_pages(&key)?;s.next_offset()},
            _=>return Ok(None)
        };
        let result=session.search(&key.literal,&key.language,offset);
        let transient=|e:&ProviderError|e.network_is_retryable()||matches!(e,ProviderError::Io(_))
            ||matches!(e.network_status_code(),Some(408|429|500));
        if let Err(e)=&result{
            if transient(e){return Ok(Some(format!("{}; retry_after_seconds={:?}",e,e.network_retry_after_seconds())));}
        }
        if let Some(n)=offset{
            let s=self.searches.get_mut(&key).ok_or("missing original search")?.as_mut().map_err(|e|e.clone())?;
            match result{
                Ok((receipt,raw))=>{
                    if receipt["provider_continuation"].as_u64().is_some_and(|x|x<=n){
                        s.continuation_error=Some("nonadvancing provider continuation".into());
                    }else{s.continuation_pages.push(MentionSearchPage{offset:n,receipt,raw});}
                },
                Err(e)=>s.continuation_error=Some(e.to_string())
            }
        }else{
            self.searches.insert(key,result.map(|(receipt,raw)|MentionSearch{receipt,raw,
                continuation_pages:vec![],continuation_error:None}).map_err(|e|e.to_string()));
        }
        Ok(None)
    }
    /// Every retrieved QID alternative remains eligible; no first-hit choice.
    pub fn fetch_entity(&mut self,key:&SearchKey,qid:&str,authorized:bool)->Result<(),String>{
        if !authorized{return Err("entity acquisition not authorized".into());}
        let search=self.searches.get(key).ok_or("search not attempted")?.as_ref().map_err(|e|e.clone())?;
        let pages=search.checked_pages(key)?;
        if !pages.iter().any(|(p,_)|p["candidates"].as_array().is_some_and(|hits|
            hits.iter().any(|h|h["qid_candidate"]==qid))){return Err("foreign entity alternative".into());}
        if !self.entities.contains_key(qid){
            self.entities.insert(qid.into(),fetch_latest_entity_rdf_revision_receipt(qid).map_err(|e|e.to_string()));
        }
        Ok(())
    }
}
fn node(kind:NodeKind,reference:&str)->Node{Node{kind,reference:reference.into()}}
fn edge(left:Node,right:Node,relation:&str,revision:&str,hash:&str,original:Value)->Result<Association,String>{
    let reference=format!("candidate-association:sha256:{}",digest(&serde_json::to_vec(
        &json!([left.coordinate(),right.coordinate(),relation,revision,hash,original])).map_err(|e|e.to_string())?));
    let observation=WorldObservation{request_ref:reference,object_ref:left.coordinate(),value_ref:right.coordinate(),
        relation_ref:relation.into(),source_ref:revision.into(),source_revision_ref:revision.into(),
        content_digest_ref:hash.into(),backend:GetterBackend::SlrNative,retrieval_status:RetrievalStatus::Retrieved,
        freshness_status:FreshnessStatus::Unknown,provenance_class:ProvenanceClass::DigestPinnedExternalSource,
        candidate_only:true,creates_semantic_authority:false,claim_truth_promoted:false};
    Ok(Association{left,right,observation,original})
}
/// Replay all available search and sitelink candidates for one exact native
/// inventory. Unattempted searches, provider failures, no matches, continuation,
/// pending entities and no-sitelink cases stay explicit. No search rank = identity.
pub fn attach_mentions(campaign:&mut Campaign,graph:&mut GapWorldGraph,packet:&ArticlePacket,
    html:&[u8],panel:&Value,language:&str,ledger:&MentionLedger)->Result<Value,String>{
    let chart=article_chart(packet,html)?;
    let (associations,nominations,receipt)=collect_mentions(packet,html,panel,language,ledger)?;
    let mut staged=campaign.clone();
    staged.nominate_many(&chart.parent,nominations)?;
    graph.append_checked(associations).map_err(|e|format!("{e:?}"))?;
    *campaign=staged;
    Ok(receipt)
}

// Pure source-local fold shared by direct reentry and compatibility caller.
fn collect_mentions(packet:&ArticlePacket,html:&[u8],panel:&Value,language:&str,ledger:&MentionLedger)
    ->Result<(Vec<Association>,Vec<(String,String)>,Value),String>{
    let chart=article_chart(packet,html)?;
    validate_inventory(panel,&chart.canonical_text)?;
    let mut associations=Vec::new();
    let mut nominations=Vec::new();
    let mut rows=Vec::new();
    // Shared retrieval products are decoded once per literal/QID, while
    // occurrence-local mention edges and route witnesses stay distinct.
    let mut checked_searches=BTreeMap::<SearchKey,Vec<(&Value,String)>>::new();
    let mut entity_routes=BTreeMap::<String,Vec<(String,String)>>::new();
    for d in panel["demands"].as_array().ok_or("missing demands")?{
        let id=string(d,"demand_ref")?;
        let key=SearchKey{literal:string(d,"candidate_search_literal")?.into(),language:language.into()};
        let mut status="ineligible";
        let mut alternatives=Vec::new();
        let mut continuation=Value::Null;
        if d["page_search_candidate"]==true{
            status="search_pending";
            if let Some(result)=ledger.searches.get(&key){
                match result{
                    Err(_)=>status="search_failed",
                    Ok(search)=>{
                        if !checked_searches.contains_key(&key){
                            let pages=search.checked_pages(&key)?.into_iter()
                                .map(|(v,raw)|(v,format!("sha256:{}",digest(raw)))).collect();
                            checked_searches.insert(key.clone(),pages);
                        }
                        let pages=checked_searches.get(&key).ok_or("missing checked search")?;
                        continuation=json!(search.next_offset());
                        status=if search.continuation_error.is_some(){"continuation_failed"}
                            else if search.next_offset().is_some(){"continuation_pending"}
                            else if pages.iter().all(|(p,_)|p["candidates"].as_array().is_some_and(|h|h.is_empty())){
                                "no_recorded_hits"
                            }else{"candidate_hits"};
                        for (checked,h) in pages{
                        let hits=checked["candidates"].as_array().ok_or("missing hits")?;
                        for hit in hits{
                            let qid=string(hit,"qid_candidate")?;
                            let mention=node(NodeKind::Mention,id);
                            let entity=node(NodeKind::Entity,qid);
                            associations.push(edge(mention,entity.clone(),"candidate:mention-search",
                                &format!("wikidata-search:{h}"),h,json!({"demand":d,"search_hit":hit,"search_receipt":checked}))?);
                            let mut routes=Vec::new();
                            let mut state="entity_pending";
                            match ledger.entities.get(qid){
                                Some(Err(_))=>state="entity_failed",
                                Some(Ok(raw))=>{
                                    if !entity_routes.contains_key(qid){
                                        let reopened=entity_revision_receipt_from_rdf(qid,raw.revision_id,raw.rdf_bytes.clone()).map_err(|e|e.to_string())?;
                                        if &reopened!=raw{return Err("entity receipt mismatch".into());}
                                        let mut wire=Vec::new();
                                        emit_multilingual_wikipedia_candidates_from_rdf(qid,raw.rdf_bytes.as_slice(),&mut wire).map_err(|e|e.to_string())?;
                                        let mut cursor=std::io::Cursor::new(wire);
                                        let mut retained=Vec::new();
                                        while let Some(r)=decode_route_candidate(&mut cursor).map_err(|e|e.to_string())?{
                                            if r.source_ref!=qid{return Err("foreign sitelink".into());}
                                            let association=edge(entity.clone(),node(NodeKind::Article,&r.target_ref),"candidate:rdf-sitelink",
                                                &raw.source_revision_ref,&raw.content_digest_ref,
                                                json!({"candidate_id":r.candidate_id,"source_ref":r.source_ref,"target_ref":r.target_ref}))?;
                                            retained.push((r.target_ref,association.observation.request_ref.clone()));
                                            associations.push(association);
                                        }
                                        entity_routes.insert(qid.into(),retained);
                                    }
                                    for (target,ref_id) in entity_routes.get(qid).ok_or("missing shared RDF routes")?{
                                        nominations.push((target.clone(),format!("{id}:{ref_id}")));
                                        routes.push(target.clone());
                                    }
                                    state=if routes.is_empty(){"no_recorded_sitelinks"}else{"candidate_sitelinks"};
                                }
                                None=>{}
                            }
                            alternatives.push(json!({"qid":qid,"state":state,"routes":routes,"identity_paid":false}));
                        }
                        }
                    }
                }
            }
        }
        rows.push(json!({"demand_ref":id,"status":status,"continuation":continuation,"alternatives":alternatives}));
    }
    Ok((associations,nominations,json!({"schema":"slr.recursive-mention-bridge.v1","source_revision_ref":panel["source_revision_ref"],
        "rows":rows,"candidate_only":true,"identity_paid":false,"world_truth_paid":false,
        "all_identity_candidates_paid":false})))
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn original_unicode_span_and_wrong_source_are_distinguished(){
        let text="é Rice";
        let sha=digest(text.as_bytes());
        let mut panel=json!({"schema":"slr.original-source-name-demands.v1","source_revision_ref":"r",
            "source_sha256":sha,"parser_run_ref":"p","consumer_ref":"c","candidate_only":true,
            "identity_paid":false,"world_truth_paid":false,"demands":[{"demand_ref":"m",
            "candidate_search_literal":"Rice","candidate_only":true,"identity_paid":false,"page_search_candidate":true,
            "original_coordinate":{"source_revision_ref":"r","source_sha256":sha,"parser_run_ref":"p","consumer_ref":"c",
            "span":[2,6],"literal":"Rice"}}]});
        assert!(validate_inventory(&panel,text).is_ok());
        let names=panel.clone();
        let mut native=json!({"schema":"slr.original-relation-query.v1","query_relation_type":"predicate",
            "complete_recorded_query":true,"world_truth_paid":false,"governed_identity_paid":false,
            "source_revision_ref":"r","source_sha256":names["source_sha256"],"parser_run_ref":"p",
            "answer_count":1,"answers":[{"relation_ref":"event1","role_inverse":[
                {"original_role":{"role":"subject"},"original_atom":{"pos":"PROPN","text":"Rice","span":[2,6]}}]}]});
        let mut names=names;
        names["writes_database"]=json!(false);
        let inv=native_predicate_name_inventory(&native,&names).unwrap();
        assert_eq!(inv.associations.len(),1);
        assert_eq!(inv.associations[0].left,Node::event("r","event1"));
        native["source_revision_ref"]=json!("foreign");
        assert!(native_predicate_name_inventory(&native,&names).is_err());
        panel["demands"][0]["original_coordinate"]["source_revision_ref"]=json!("other");
        assert!(validate_inventory(&panel,text).is_err());
    }
    #[test]
    fn continuation_reopens_all_original_pages_and_rejects_wrong_offset(){
        let key=SearchKey{literal:"Rice".into(),language:"en".into()};
        let first=br#"{"success":1,"search":[{"id":"Q1"}],"search-continue":10}"#.to_vec();
        let second=br#"{"success":1,"search":[{"id":"Q2"},{"id":"Q1"}]}"#.to_vec();
        let mut search=MentionSearch{receipt:parse_name_search_candidates(&key.literal,&key.language,&first).unwrap(),
            raw:first,continuation_pages:vec![],continuation_error:None};
        assert!(search.needs_page());
        search.continuation_pages.push(MentionSearchPage{offset:10,
            receipt:parse_name_search_candidates(&key.literal,&key.language,&second).unwrap(),raw:second});
        assert!(!search.needs_page());
        let pages=search.checked_pages(&key).unwrap();
        assert_eq!(pages.len(),2);
        assert_eq!(pages[1].0["candidates"][0]["qid_candidate"],"Q2");
        assert_eq!(pages[1].0["identity_paid"],false);
        search.continuation_pages[0].offset=11;
        assert!(search.checked_pages(&key).is_err());
        search.continuation_pages[0].offset=10;
        search.continuation_pages[0].receipt["candidates"][0]["qid_candidate"]=json!("Q3");
        assert!(search.checked_pages(&key).is_err());
    }

    #[test]
    fn unauthorized_provider_calls_do_not_create_attempts(){
        let mut ledger=MentionLedger::default();
        let key=SearchKey{literal:"Rice".into(),language:"en".into()};
        assert!(ledger.search(key.clone(),false).is_err());
        assert!(ledger.fetch_entity(&key,"Q1",false).is_err());
        assert!(ledger.searches.is_empty()&&ledger.entities.is_empty());
    }
}


/// Exact acquisition quotient audit, not a new eligibility policy. Retain
/// every source occurrence; group only identical literal/language requests.
/// A lexical-only witness is not evidence that the mention is irrelevant.
pub fn audit_original_page_search_geometry(panel:&Value,language:&str,seed_keys:&[String])->Result<Value,String>{
    let demands=panel["demands"].as_array().ok_or("missing original demand inventory")?;
    if panel["candidate_only"]!=true||panel["identity_paid"]!=false||panel["world_truth_paid"]!=false
        ||panel["full_document_parser_coverage"]!=true||panel["lexical_noun_page_candidates_included"]!=true{
        return Err("incomplete original page demand coverage".into());
    }
    let mut fibres=BTreeMap::<String,(usize,usize,usize,usize)>::new();
    let mut ids=BTreeSet::new();let mut eligible=0usize;
    for d in demands{
        let id=string(d,"demand_ref")?;
        if !ids.insert(id){return Err("duplicate original demand".into());}
        let page=d["page_search_candidate"].as_bool().ok_or("missing page eligibility")?;
        if !page{continue;}
        eligible+=1;
        let literal=string(d,"candidate_search_literal")?;
        if d["original_coordinate"]["literal"]!=literal{return Err("foreign literal".into());}
        let witnesses=d["mention_witnesses"].as_array().ok_or("missing original witnesses")?;
        let lexical_only=!witnesses.is_empty()&&witnesses.iter().all(|w|
            w["kind"]=="original_nominal_span"&&w["licenses"].as_array().is_some_and(|ls|
                !ls.is_empty()&&ls.iter().all(|v|v=="lexical_token")));
        let parser_entity=witnesses.iter().any(|w|w["kind"]=="original_parser_entity");
        let named_shape=witnesses.iter().any(|w|w["licenses"].as_array().is_some_and(|ls|ls.iter().any(|v|v=="named_entity_shape")));
        let key=serde_json::to_string(&SearchKey{literal:literal.to_owned(),language:language.to_owned()}).map_err(|e|e.to_string())?;
        let f=fibres.entry(key).or_default();
        f.0+=1;f.1+=usize::from(lexical_only);f.2+=usize::from(parser_entity);f.3+=usize::from(named_shape);
    }
    let expected:BTreeSet<_>=fibres.keys().cloned().collect();
    let retained:BTreeSet<_>=seed_keys.iter().cloned().collect();
    if retained.len()!=seed_keys.len(){return Err("duplicate retained search seed".into());}
    let lexical_only_keys=fibres.values().filter(|f|f.0==f.1).count();
    let parser_keys=fibres.values().filter(|f|f.2>0).count();
    let named_keys=fibres.values().filter(|f|f.3>0).count();
    Ok(json!({"schema":"slr.original-page-search-geometry-audit.v1",
        "source_revision_ref":panel["source_revision_ref"],"parser_run_ref":panel["parser_run_ref"],
        "consumer_ref":panel["consumer_ref"],"language":language,
        "original_demands":demands.len(),"eligible_occurrences":eligible,
        "distinct_exact_search_keys":expected.len(),"repeated_exact_occurrences":eligible-expected.len(),
        "lexical_only_witness_occurrences":fibres.values().map(|f|f.1).sum::<usize>(),
        "keys_all_occurrences_lexical_only":lexical_only_keys,
        "keys_with_parser_entity_witness":parser_keys,"keys_with_named_shape_witness":named_keys,
        "retained_seed_keys":retained.len(),"exact_seed_parity":expected==retained,
        "missing_seed_key_count":expected.difference(&retained).count(),
        "extra_seed_key_count":retained.difference(&expected).count(),
        "lexical_only_keys_are_not_omission_authority":true,
        "coverage_reduced":false,"candidate_only":true,"identity_paid":false,"writes_database":false}))
}

#[cfg(test)]
mod enrichment_readset_tests{
    use super::*;
    #[test]
    fn terminal_failure_is_retained_without_entity_or_absence_payment(){
        let key=SearchKey{literal:"Example".into(),language:"en".into()};
        let wire=serde_json::to_vec(&(key.clone(),Err::<MentionSearch,String>("provider failed".into()))).unwrap();
        let encoded=serde_json::to_string(&key).unwrap();
        let searches=BTreeMap::from([(encoded.clone(),wire.as_slice())]);
        let entities=BTreeMap::new();
        let (ledger,refs,keys)=checked_enrichment_inputs(&searches,&entities,"en").unwrap();
        assert!(ledger.searches[&key].is_err());
        assert!(ledger.entities.is_empty());assert_eq!(keys,BTreeSet::from([key]));
        assert_eq!(refs[0]["search_payload_sha256"],digest(&wire));
        assert_eq!(refs[0]["entities"],json!([]));
        assert!(checked_enrichment_inputs(&searches,&entities,"fr").is_err());
        let foreign=BTreeMap::from([("\"Q1\"".to_owned(),wire.as_slice())]);
        assert!(checked_enrichment_inputs(&searches,&foreign,"en").is_err());
        let wrong=BTreeMap::from([("wrong".to_owned(),wire.as_slice())]);
        assert!(checked_enrichment_inputs(&wrong,&entities,"en").is_err());
    }
}
