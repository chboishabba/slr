//! Explicit, bounded native numeric-PNF operator CLI.
//!
//! Inspect and plan are READ ONLY against the ORIGINAL SLR source DB.
//! Compile is opt-in through an exact --commit flag and operates only on
//! original numeric Postgres with bounded sentence lease work.
//! Never performs external QID admission or treats parser/coreference
//! evidence as an admitted document identity.

use sensiblaw_pg_source_store::{
    load_database_config, load_exact_native_numeric_evidence, prepare_native_endpoint_replay,
    plan_original_native_numeric_parser, deterministic_numeric_run_ref, inspect_direct_numeric_source_slice, stage_direct_numeric_source_slice,
    run_native_numeric_exact_source_slice, run_native_numeric_prefix_slice, OriginalNativeNumericEvidence,
    inspect_native_antecedent_review, native_antecedent_frontier,
    compile_native_source_local_answer,
    audit_original_numeric_identity_for_source_answer, certify_original_focus_identity,
    inspect_original_source_name_demands, inspect_original_source_region_panel, publish_native_source_relation_prefix, reuse_original_binding_and_identity_owners, reopen_native_original_relation_packet, reopen_native_original_relation_packet_with_focus, compare_native_original_relation_reference, query_native_original_relations, query_native_recorded_factor_consumer, query_native_recorded_factor_consumer_incremental, query_native_demand_fibre, probe_authenticated_native_query_admission, RefereeReceiptLocator,
    retract_original_numeric_identity_for_source_answer,
    transport_original_numeric_candidates_for_source_answer,
    prepare_native_prefix_recovery, publish_native_prefix_heading_repair, complete_parser_run,
    load_source_partition_changes, transport_original_numeric_candidates_for_source_answer_with_partition,
};
use serde::Serialize;
use std::{env,path::PathBuf};

#[derive(Serialize)]
struct NativeNumericPlanSummary {
    schema: &'static str,
    source_revision_ref: String,
    original_parser_run_ref: String,
    numeric_run_ref: String,
    document_ref: String,
    canonical_source_sha256: String,
    canonical_source_byte_length: usize,
    source_sentence_fibres: usize,
    source_token_count: usize,
    source_entity_count: usize,
    numeric_sentence_rows: usize,
    numeric_token_rows: usize,
    numeric_entity_rows: usize,
    full_document_coverage_paid: bool,
    semantic_identity_paid: bool,
    level_three_paid: bool,
    external_qid_paid: bool,
    residuals: Vec<String>,
}

fn exact_plan(
    source_revision: &str,
    parser_run: &str,
) -> Result<(OriginalNativeNumericEvidence,NativeNumericPlanSummary),String> {
    let config=load_database_config(None).map_err(|e|e.to_string())?;
    let evidence=load_exact_native_numeric_evidence(
        &config,source_revision,parser_run,"slr-strict-numeric-pnf-v1"
    ).map_err(|e|e.to_string())?;
    let numeric_run=deterministic_numeric_run_ref(&evidence.manifest);
    let plan=plan_original_native_numeric_parser(&evidence,&numeric_run)
        .map_err(|e|e.to_string())?;
    let summary=NativeNumericPlanSummary{
        schema:"slr-native-numeric-pnf-source-plan-v1",
        source_revision_ref:evidence.manifest.source_revision_ref.clone(),
        original_parser_run_ref:evidence.manifest.parser_run_ref.clone(),
        numeric_run_ref:numeric_run,
        document_ref:evidence.manifest.document_ref.clone(),
        canonical_source_sha256:evidence.manifest.canonical_content_sha256.clone(),
        canonical_source_byte_length:evidence.manifest.source_byte_length,
        source_sentence_fibres:evidence.original_region_count,
        source_token_count:evidence.original_token_count,
        source_entity_count:evidence.parser_regions.iter().map(|x|x.entities.len()).sum(),
        numeric_sentence_rows:plan.sentences.len(),
        numeric_token_rows:plan.sentences.iter().map(|s|s.tokens.len()).sum(),
        numeric_entity_rows:plan.sentences.iter().map(|s|s.entities.len()).sum(),
        full_document_coverage_paid:evidence.full_document_coverage_paid,
        semantic_identity_paid:false,level_three_paid:false,external_qid_paid:false,
        residuals:plan.residuals,
    };
    Ok((evidence,summary))
}

fn print_json<T:Serialize>(value:&T)->Result<(),String>{
    use std::io::Write;
    let progress=sensiblaw_core::progress::Progress::new("numeric-json-output","operations",None);
    let stdout=std::io::stdout();
    let mut out=std::io::BufWriter::with_capacity(65536,stdout.lock());
    serde_json::to_writer_pretty(&mut out,value).map_err(|e|e.to_string())?;
    out.write_all(b"\n").map_err(|e|e.to_string())?;
    out.flush().map_err(|e|e.to_string())?;
    progress.finish("complete","JSON flushed; stdout format unchanged");
    Ok(())
}
/// Read the original prepared train stream by its exact byte identity.
/// Only the declared prefix supplies target observations; later rows are
/// hashed, not fit. The reviewed context adapter still owns the independent
/// source alignment and authentication (this is not a semantic proof).
fn observed_future_support_panel(path:&str,expected:&str,prefix:usize,horizon:usize,budget:usize,mandatory:u16)
    ->Result<serde_json::Value,String>{
    use std::{collections::BTreeSet,io::{BufRead,BufReader,Read}};
    use sha2::{Digest,Sha256};
    use sensiblaw_core::shared_incidence::SharedIncidence;
    if expected.len()!=64||!expected.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))||
        prefix==0||prefix>4096||horizon==0||horizon>64||budget==0||budget>13{
        return Err("future support fit bounds".into())
    }
    let file=std::fs::File::open(path).map_err(|e|e.to_string())?;
    if file.metadata().map_err(|e|e.to_string())?.len()>512*1024*1024{
        return Err("future support source byte bound".into())
    }
    let mut input=BufReader::new(file);let mut hash=Sha256::new();let mut line=Vec::new();
    let read_line=|input:&mut BufReader<std::fs::File>,line:&mut Vec<u8>,hash:&mut Sha256|->Result<bool,String>{
        line.clear();
        let n=(&mut *input).take(16385).read_until(b'\n',line).map_err(|e|e.to_string())?;
        if n==0{return Ok(false)}
        if n>16384||line.last()!=Some(&b'\n'){return Err("future support row bound".into())}
        hash.update(&*line);Ok(true)
    };
    if !read_line(&mut input,&mut line,&mut hash)?{return Err("missing original source header".into())}
    let header=std::str::from_utf8(&line).map_err(|e|e.to_string())?.split_whitespace().collect::<Vec<_>>();
    let parse=|s:&str|s.parse::<usize>().map_err(|e|e.to_string());
    if header.len()!=4||header[0]!="X369PARALLEL2"{return Err("original transported source required".into())}
    let vocab=parse(header[1])?;let width=parse(header[2])?;let windows=parse(header[3])?;
    if !(2..=65536).contains(&vocab)||width<66||width>2048||windows<prefix||windows>1_000_000{
        return Err("future support original source extent".into())
    }
    let mut rows=Vec::new();let mut variation=[0u8;13];
    for i in 0..windows{
        if !read_line(&mut input,&mut line,&mut hash)?{return Err("missing original source row".into())}
        if i>=prefix{continue}
        let values=std::str::from_utf8(&line).map_err(|e|e.to_string())?.split_whitespace()
            .map(|s|s.parse::<i32>().map_err(|e|e.to_string())).collect::<Result<Vec<_>,_>>()?;
        let k=values.first().copied().ok_or("missing original episode")?;
        if !(1..=64).contains(&k)||values.len()!=1+67*k as usize{return Err("original episode extent".into())}
        let mut previous=None;
        for (step,word) in values[1..].chunks_exact(67).enumerate(){
            if word[..2].iter().any(|&t|t<0||t as usize>=vocab)||previous.is_some_and(|v|v!=word[0]){
                return Err("original episode causal token seam".into())
            }
            previous=Some(word[1]);let mut coords=BTreeSet::new();
            for (axis,a) in word[2..].chunks_exact(5).enumerate(){
                let [s,present,p,n,auth]=[a[0],a[1],a[2],a[3],a[4]];
                if [present,p,n,auth].iter().any(|&x|x!=0&&x!=1)||s!=p-n||
                    (present==0&&(p!=0||n!=0||auth!=0)){return Err("original support trit contract".into())}
                let code=if present==0{0}else{1+4*auth+2*p+n};
                coords.insert((axis,code));
                if step>=horizon&&present==1&&auth==1{variation[axis]|=1<<(2*p+n);}
            }
            if step>=horizon{rows.push(((i,step),coords));}
        }
    }
    if read_line(&mut input,&mut line,&mut hash)?{return Err("trailing original source rows".into())}
    let digest=format!("{:x}",hash.finalize());
    if digest!=expected{return Err("original train stream digest mismatch".into())}
    let varying=variation.iter().enumerate().fold(0u16,|m,(i,v)|if v.count_ones()>1{m|(1<<i)}else{m});
    let count=rows.len();
    let incidence=SharedIncidence::from_rows(rows).ok_or("duplicate original train occurrence")?;
    let selected=incidence.minimum_observed_target_panel(13,|c|Some(c.0),mandatory,varying,budget,2_000_000)
        .map_err(str::to_string)?;
    let p=selected.ok_or("no consumer-sufficient target panel within budget")?;
    Ok(serde_json::json!({"schema":"slr.observed-future-support-panel.v1",
        "source_sha256":digest,"fit_prefix":prefix,"horizon":horizon,"group_budget":budget,
        "mandatory_mask":mandatory,"varying_authenticated_mask":varying,"selected_mask":p.mask,
        "target_occurrences":count,"distinct_rows":p.distinct_rows,"difference_masks":p.difference_masks,
        "checked_pairs":p.checked_pairs,"train_only":true,"observed_consumer_sufficient":true,
        "independent_causal_alignment_proved":false,"universal_noncollapse_proved":false}))
}
pub fn run(args:&[String])->Result<(),String>{
    match args {
        [mode,path,expected,prefix,horizon,budget,mandatory] if mode=="future-support-panel"=>{
            let parse=|s:&str|s.parse::<usize>().map_err(|e|e.to_string());
            print_json(&observed_future_support_panel(path,expected,parse(prefix)?,parse(horizon)?,
                parse(budget)?,mandatory.parse::<u16>().map_err(|e|e.to_string())?)?)
        }
        [mode,total,baseline,previous,current,elapsed] if mode=="checkpoint-progress"=>{
            let parse=|s:&str|s.parse::<usize>().map_err(|e|e.to_string());
            let (total,baseline,previous,current)=(parse(total)?,parse(baseline)?,parse(previous)?,parse(current)?);
            let elapsed=elapsed.parse::<f64>().map_err(|e|e.to_string())?;
            let (rate,eta)=sensiblaw_core::progress::checkpoint_estimate(total,baseline,previous,current,elapsed)
                .ok_or("inconsistent checkpoint counts or elapsed time")?;
            print_json(&serde_json::json!({"schema":"slr.checkpoint-progress.v1",
                "total":total,"baseline":baseline,"previous":previous,"completed":current,
                "remaining":total-current,"elapsed_seconds":elapsed,"net_scope_rate_per_second":rate,
                "estimated_remaining_seconds":eta,"no_counter_advance":current==previous,
                "scope_complete":current==total,"semantic_or_receipt_completion_inferred":false}))
        }

        [mode,revision,parser_run,consumer] if mode=="source-region-reading-view"||mode=="source-region-reading-capsule"=>{
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let panel=inspect_original_source_region_panel(&config,revision,parser_run,consumer)
                .map_err(|e|e.to_string())?;
            let view=sensiblaw_proof_search_loop::world_observation::inspect_source_region_reading_view(&panel)
                .map_err(|e|format!("{e:?}"))?;
            if mode=="source-region-reading-capsule"{
                let capsule=sensiblaw_proof_search_loop::world_observation::compact_source_region_reading_view(&view).map_err(|e|format!("{e:?}"))?;
                print_json(&capsule)
            }else{print_json(&view)}
        }
        [mode,path,expected] if mode=="expand-source-region-reading-capsule"=>{
            use std::io::Read;
            let file=std::fs::File::open(path).map_err(|e|e.to_string())?;
            let mut raw=Vec::new();file.take(128*1024*1024+1).read_to_end(&mut raw).map_err(|e|e.to_string())?;
            if raw.len()>128*1024*1024{return Err("reading capsule too large".into());}
            let cap:serde_json::Value=serde_json::from_slice(&raw).map_err(|e|e.to_string())?;
            print_json(&sensiblaw_proof_search_loop::world_observation::expand_source_region_reading_capsule(&cap,expected).map_err(|e|format!("{e:?}"))?)
        }
        [mode,path,expected,index,index_digest,revision,consumer] if mode=="source-report-protected-review-route"=>{
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let review=sensiblaw_pg_source_store::inspect_source_report_review_frontier(&config,revision,consumer)
                .map_err(|e|e.to_string())?;
            let route=sensiblaw_proof_search_loop::source_report_manifest::route_source_report_review_frontier(
                std::path::Path::new(path),expected,std::path::Path::new(index),index_digest,&review)?;
            print_json(&route)
        }
        [mode,path,expected,index,index_digest,literal,offset,limit] if mode=="query-source-report-mention-fibre"=>{
            let offset=offset.parse::<usize>().map_err(|_|"invalid offset")?;
            let limit=limit.parse::<usize>().map_err(|_|"invalid limit")?;
            let report=sensiblaw_proof_search_loop::source_report_manifest::query_source_report_mention_fibre(
                std::path::Path::new(path),expected,std::path::Path::new(index),index_digest,literal,offset,limit)?;
            print_json(&report)
        }
        [mode,path,expected] if mode=="source-report-manifest-index"=>{
            let index=sensiblaw_proof_search_loop::source_report_manifest::build_source_report_manifest_index(
                std::path::Path::new(path),expected)?;
            print_json(&index)
        }
        [mode,revision,parser_run,consumer,source_sha,count,commit] if mode=="build-native-report-routing"&&matches!(commit.as_str(),"--inspect"|"--commit")=>{
            let count=count.parse::<usize>().map_err(|_|"invalid window size")?;
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let mut builder=sensiblaw_proof_search_loop::source_report_manifest::NativeReportRoutingBuilder::new(
                revision,parser_run,consumer,source_sha,count)?;
            let total=sensiblaw_pg_source_store::visit_native_source_report_windows(&config,revision,parser_run,consumer,count,
                |first,input|builder.push(first,&input))?;
            let mut build=builder.finish(total)?;
            let digest=build["routing"]["routing_sha256"].as_str().ok_or("missing routing digest")?.to_owned();
            let publication=if commit=="--commit"{
                Some(sensiblaw_pg_source_store::persist_native_report_routing(&config,&build["routing"],&digest)?)
            }else{None};
            build.as_object_mut().ok_or("invalid build receipt")?.remove("routing");
            build["routing_sha256"]=serde_json::json!(digest);
            build["publication"]=serde_json::json!(publication);
            print_json(&build)
        }
        [mode,path,expected,index,index_digest] if mode=="prepare-native-report-routing"=>{
            let packet=sensiblaw_proof_search_loop::source_report_manifest::prepare_native_report_routing_projection(
                std::path::Path::new(path),expected,std::path::Path::new(index),index_digest)?;
            print_json(&packet)
        }
        [mode,path,expected,index,index_digest,routing_digest,commit] if mode=="publish-native-report-routing"&&commit=="--commit"=>{
            let packet=sensiblaw_proof_search_loop::source_report_manifest::prepare_native_report_routing_projection(
                std::path::Path::new(path),expected,std::path::Path::new(index),index_digest)?;
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let receipt=sensiblaw_pg_source_store::persist_native_report_routing(&config,&packet,routing_digest)?;
            print_json(&receipt)
        }
        [mode,routing,revision,parser,consumer,obligation,pin,frontier,ordinal] if mode=="expand-native-report-state-capsule"=>{
            let ordinal=ordinal.parse::<usize>().map_err(|_|"invalid expansion window ordinal")?;
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            print_json(&sensiblaw_pg_source_store::expand_native_report_state_capsule(&config,routing,revision,parser,consumer,obligation,pin,frontier,ordinal)?)
        }
        [mode,routing,revision,parser,consumer,obligation] if mode=="inspect-native-report-state-capsule"=>{
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            print_json(&sensiblaw_pg_source_store::inspect_native_report_state_capsule(&config,routing,revision,parser,consumer,obligation,None,None)?)
        }
        [mode,routing,revision,parser,consumer,obligation,pin,frontier] if mode=="verify-native-report-state-capsule"=>{
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            print_json(&sensiblaw_pg_source_store::inspect_native_report_state_capsule(&config,routing,revision,parser,consumer,obligation,Some(pin),Some(frontier))?)
        }
        [mode,before,after,start,old_end,new_end,offset,limit] if mode=="audit-native-report-source-edit-payload"=>{
            let start=start.parse::<usize>().map_err(|_|"invalid edit start")?;
            let old_end=old_end.parse::<usize>().map_err(|_|"invalid old edit end")?;
            let new_end=new_end.parse::<usize>().map_err(|_|"invalid new edit end")?;
            let offset=offset.parse::<usize>().map_err(|_|"invalid payload offset")?;
            let limit=limit.parse::<usize>().map_err(|_|"invalid payload limit")?;
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            print_json(&sensiblaw_pg_source_store::inspect_native_report_source_edit_payload(&config,before,after,start,old_end,new_end,offset,limit)?)
        }
        [mode,before,after,start,old_end,new_end] if mode=="audit-native-report-source-edit"=>{
            let start=start.parse::<usize>().map_err(|_|"invalid edit start")?;
            let old_end=old_end.parse::<usize>().map_err(|_|"invalid old edit end")?;
            let new_end=new_end.parse::<usize>().map_err(|_|"invalid new edit end")?;
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            print_json(&sensiblaw_pg_source_store::inspect_native_report_source_edit(&config,before,after,start,old_end,new_end)?)
        }
        [mode,before,after,pairs] if mode=="audit-native-report-routing-delta"=>{
            if pairs.len()>4*1024*1024{return Err("transport chart exceeds byte budget".into());}
            let pairs:Vec<(usize,usize)>=serde_json::from_str(pairs).map_err(|e|e.to_string())?;
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            print_json(&sensiblaw_pg_source_store::inspect_native_report_routing_delta(&config,before,after,&pairs)?)
        }
        [mode,routing_digest,revision,parser_run,consumer,literal,offset,limit] if mode=="query-native-report-mention-fibre"=>{
            let offset=offset.parse::<usize>().map_err(|_|"invalid offset")?;
            let limit=limit.parse::<usize>().map_err(|_|"invalid limit")?;
            if !(1..=100).contains(&limit){return Err("invalid limit".into());}
            let keys=sensiblaw_proof_search_loop::source_report_manifest::source_report_mention_routing_keys(literal)?;
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let report=sensiblaw_pg_source_store::with_persisted_report_routing_reader(&config,routing_digest,revision,parser_run,consumer,&keys,
                |packet,reader|sensiblaw_proof_search_loop::source_report_manifest::query_native_report_mention_fibre(
                    packet,routing_digest,literal,offset,limit,reader))?;
            print_json(&report)
        }
        [mode,routing_digest,revision,parser_run,consumer] if mode=="route-native-report-protected-review"=>{
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let report=sensiblaw_pg_source_store::with_persisted_report_review_routing(&config,routing_digest,revision,parser_run,consumer,
                sensiblaw_proof_search_loop::source_report_manifest::source_report_review_routing_keys,
                |packet,review|sensiblaw_proof_search_loop::source_report_manifest::route_native_report_review_frontier(packet,routing_digest,review))?;
            print_json(&report)
        }
        [mode,routing_digest,revision,parser_run,consumer,requests] if mode=="query-native-report-routing-batch"=>{
            if requests.len()>1024*1024{return Err("query request batch exceeds byte bound".into());}
            let requests:serde_json::Value=serde_json::from_str(requests).map_err(|e|e.to_string())?;
            let keys=sensiblaw_proof_search_loop::source_report_manifest::source_report_routing_keys(&requests)?;
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let report=sensiblaw_pg_source_store::with_persisted_report_routing_reader(&config,routing_digest,revision,parser_run,consumer,&keys,
                |packet,reader|sensiblaw_proof_search_loop::source_report_manifest::query_native_report_from_persisted_routing(
                    packet,routing_digest,&requests,reader))?;
            print_json(&report)
        }
        [mode,path,expected,index,index_digest,revision,parser_run,consumer,requests] if mode=="query-native-source-report-manifest-batch"=>{
            if requests.len()>1024*1024{return Err("query request batch exceeds byte bound".into());}
            let requests:serde_json::Value=serde_json::from_str(requests).map_err(|e|e.to_string())?;
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let report=sensiblaw_pg_source_store::with_native_source_report_window_reader(&config,revision,parser_run,consumer,
                |reader|sensiblaw_proof_search_loop::source_report_manifest::query_source_report_manifest_native_batch(
                    std::path::Path::new(path),expected,std::path::Path::new(index),index_digest,
                    revision,parser_run,consumer,&requests,reader))?;
            print_json(&report)
        }
        [mode,path,expected,index,index_digest,revision,parser_run,consumer,kind,needle,offset,limit] if mode=="query-native-source-report-manifest"=>{
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let offset=offset.parse::<usize>().map_err(|_|"invalid offset")?;
            let limit=limit.parse::<usize>().map_err(|_|"invalid limit")?;
            let report=sensiblaw_pg_source_store::with_native_source_report_window_reader(&config,revision,parser_run,consumer,
                |reader|sensiblaw_proof_search_loop::source_report_manifest::query_source_report_manifest_native(
                    std::path::Path::new(path),expected,std::path::Path::new(index),index_digest,
                    revision,parser_run,consumer,kind,needle,offset,limit,reader))?;
            print_json(&report)
        }
        [mode,path,expected,index,index_digest,requests] if mode=="query-source-report-manifest-batch"=>{
            if requests.len()>1024*1024{return Err("query request batch exceeds byte bound".into());}
            let requests:serde_json::Value=serde_json::from_str(requests).map_err(|e|e.to_string())?;
            let report=sensiblaw_proof_search_loop::source_report_manifest::query_source_report_manifest_batch(
                std::path::Path::new(path),expected,std::path::Path::new(index),index_digest,&requests)?;
            print_json(&report)
        }
        [mode,path,expected,index,index_digest,kind,needle,offset,limit] if mode=="query-source-report-manifest"=>{
            let offset=offset.parse::<usize>().map_err(|_|"invalid offset")?;
            let limit=limit.parse::<usize>().map_err(|_|"invalid limit")?;
            let report=sensiblaw_proof_search_loop::source_report_manifest::query_source_report_manifest(
                std::path::Path::new(path),expected,std::path::Path::new(index),index_digest,kind,needle,offset,limit)?;
            print_json(&report)
        }
        [mode,path,expected,revision,parser_run,consumer,first,limit] if mode=="verify-source-report-reference-page"=>{
            let first=first.parse::<usize>().map_err(|_|"invalid first window ordinal")?;
            let limit=limit.parse::<usize>().map_err(|_|"invalid reference page limit")?;
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let report=sensiblaw_pg_source_store::with_native_source_report_reference_reader(&config,revision,parser_run,consumer,
                |reader|sensiblaw_proof_search_loop::source_report_manifest::verify_native_source_report_reference_page(
                    std::path::Path::new(path),expected,revision,parser_run,consumer,first,limit,reader))?;
            print_json(&report)
        }
        [mode,revision,parser_run,consumer,sha,expected] if mode=="verify-source-report-reference"=>{
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let input=sensiblaw_pg_source_store::inspect_native_source_report_inputs(&config,revision,parser_run,consumer)
                .map_err(|e|e.to_string())?;
            if input["relations"]["source_revision_ref"]!=*revision||input["relations"]["parser_run_ref"]!=*parser_run
                ||input["relations"]["source_sha256"]!=*sha||input["names"]["consumer_ref"]!=*consumer{
                return Err("foreign original report reference".into());
            }
            let cap=sensiblaw_proof_search_loop::world_observation::compact_native_source_report_inputs(&input)
                .map_err(|e|format!("{e:?}"))?;
            let actual=cap["original_input_sha256"].as_str().ok_or("missing report input digest")?;
            let _=sensiblaw_proof_search_loop::world_observation::PreparedNativeSourceReport::from_capsule(&cap,actual)
                .map_err(|e|format!("{e:?}"))?;
            print_json(&serde_json::json!({"schema":"slr.native-source-report-reference.v1",
                "source_revision_ref":revision,"parser_run_ref":parser_run,"consumer_ref":consumer,"source_sha256":sha,
                "expected_input_sha256":expected,"actual_input_sha256":actual,"exact_recorded_reference_equal":actual==expected,
                "writes_database":false,"semantic_coverage_paid":false,"world_truth_paid":false}))
        }
        [mode,revision,parser_run,consumer,first,count] if mode=="source-report-window-capsule"=>{
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let first=first.parse::<usize>().map_err(|_|"invalid first region")?;
            let count=count.parse::<usize>().map_err(|_|"invalid window size")?;
            let input=sensiblaw_pg_source_store::inspect_native_source_report_window(&config,revision,parser_run,consumer,first,count)
                .map_err(|e|e.to_string())?;
            let cap=sensiblaw_proof_search_loop::world_observation::compact_native_source_report_inputs(&input)
                .map_err(|e|format!("{e:?}"))?;
            print_json(&cap)
        }
        [mode,revision,parser_run,consumer,count,output] if mode=="source-report-window-export"=>{
            use std::io::Write;
            use sha2::{Digest,Sha256};
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let count=count.parse::<usize>().map_err(|_|"invalid window size")?;
            if !(1..=64).contains(&count){return Err("window size must be 1..=64".into());}
            // New directory only; interrupted runs cannot masquerade as a
            // completed snapshot. Individual completed shards remain audit
            // artifacts but never automatically resume across transactions.
            let dir=std::path::Path::new(output);
            std::fs::create_dir(dir).map_err(|e|e.to_string())?;
            let mut entries=Vec::new();
            let mut source_sha:Option<String>=None;
            let total=sensiblaw_pg_source_store::visit_native_source_report_windows(&config,revision,parser_run,consumer,count,
                |first,input|{
                    let sha=input["relations"]["source_sha256"].as_str().ok_or("missing source digest")?;
                    if source_sha.as_deref().is_some_and(|s|s!=sha){return Err("window source digest changed".into());}
                    source_sha=Some(sha.to_owned());
                    let cap=sensiblaw_proof_search_loop::world_observation::compact_native_source_report_inputs(&input)
                        .map_err(|e|format!("{e:?}"))?;
                    let digest=cap["original_input_sha256"].as_str().ok_or("missing original digest")?;
                    let _prepared=sensiblaw_proof_search_loop::world_observation::PreparedNativeSourceReport::from_capsule(&cap,digest)
                        .map_err(|e|format!("{e:?}"))?;
                    let name=format!("window-{first:012}.json");
                    let bytes=serde_json::to_vec(&cap).map_err(|e|e.to_string())?;
                    let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(dir.join(&name)).map_err(|e|e.to_string())?;
                    file.write_all(&bytes).and_then(|_|file.sync_all()).map_err(|e|e.to_string())?;
                    entries.push(serde_json::json!({"file":name,"first_region":first,
                        "selected_regions":input["relations"]["window_scope"]["selected_regions"],
                        "original_input_sha256":digest,"capsule_file_sha256":format!("sha256:{:x}",Sha256::digest(&bytes)),
                        "capsule_bytes":bytes.len()}));
                    Ok(())
                })?;
            let body=serde_json::json!({"schema":"slr.source-report-window-export.v1","source_revision_ref":revision,
                "parser_run_ref":parser_run,"consumer_ref":consumer,"source_sha256":source_sha.ok_or("missing export source digest")?,
                "total_parser_job_regions":total,"requested_window_regions":count,"windows":entries,"all_job_windows_exported":true,"single_read_only_transaction":true,
                "global_query_complete":false,"global_mp_paid":false,"semantic_omission_authorized":false});
            let bytes=serde_json::to_vec(&body).map_err(|e|e.to_string())?;
            let manifest=serde_json::json!({"manifest":body,"manifest_sha256":format!("sha256:{:x}",Sha256::digest(&bytes))});
            let staged=dir.join("manifest.partial");
            let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(&staged).map_err(|e|e.to_string())?;
            serde_json::to_writer(&mut file,&manifest).map_err(|e|e.to_string())?;
            file.sync_all().map_err(|e|e.to_string())?;drop(file);
            std::fs::rename(&staged,dir.join("manifest.json")).map_err(|e|e.to_string())?;
            std::fs::File::open(dir).and_then(|f|f.sync_all()).map_err(|e|e.to_string())?;
            print_json(&manifest)
        }
        [mode,revision,parser_run,consumer,run,doc,snapshot,packet,sha] if mode=="source-report-discovery-parity"=>{
            use sensiblaw_proof_search_loop::gap_world_routes::native_predicate_name_inventory;
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let compare=|a:&serde_json::Value,b:&serde_json::Value,names:&serde_json::Value|->Result<usize,String>{
                let normalize=|packet:&serde_json::Value|->Result<Vec<String>,String>{
                    let inv=native_predicate_name_inventory(packet,names).map_err(|e|format!("{e:?}"))?;
                    let mut rows=Vec::new();
                    for edge in inv.associations{
                        // Compare exact local event/name/role inverse; the
                        // historical transport-derived demand ID is distinct.
                        let mut atom=edge.original["participant_atom"].clone();
                        let c=atom["original_coordinate"].as_object_mut().ok_or("missing original coordinate")?;
                        for k in ["numeric_run_ref","snapshot_ref","packet_sha256"]{c.remove(k);}
                        atom.as_object_mut().ok_or("invalid atom")?.remove("demand_ref");
                        rows.push(serde_json::to_string(&serde_json::json!({
                            "event":edge.left.coordinate(),"mention":edge.right.coordinate(),
                            "name":edge.original["name"],"participant_atom":atom,
                            "role":edge.original["incident_relation"]})).map_err(|e|e.to_string())?);
                    }
                    rows.sort();
                    Ok(rows)
                };
                let a=normalize(a)?;let b=normalize(b)?;
                if a!=b{return Err("source-local incidence differs".into());}
                Ok(a.len())
            };
            let report=sensiblaw_pg_source_store::compare_native_source_report_discovery(&config,
                revision,parser_run,consumer,run,doc,snapshot,packet,sha,&compare).map_err(|e|e.to_string())?;
            print_json(&report)
        }
        [mode,revision,parser_run,consumer] if mode=="source-report-capsule"=>{
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let input=sensiblaw_pg_source_store::inspect_native_source_report_inputs(&config,revision,parser_run,consumer)
                .map_err(|e|e.to_string())?;
            let cap=sensiblaw_proof_search_loop::world_observation::compact_native_source_report_inputs(&input)
                .map_err(|e|format!("{e:?}"))?;
            print_json(&cap)
        }
        [mode,path,expected,requests] if mode=="query-source-report-capsule-batch"=>{
            use std::io::Read;
            #[derive(serde::Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Request{kind:String,literal:String,offset:usize,limit:usize}
            let file=std::fs::File::open(path).map_err(|e|e.to_string())?;
            let mut raw=Vec::new();
            file.take(128*1024*1024+1).read_to_end(&mut raw).map_err(|e|e.to_string())?;
            if raw.len()>128*1024*1024{return Err("source report capsule too large".into());}
            let capsule:serde_json::Value=serde_json::from_slice(&raw).map_err(|e|e.to_string())?;
            let requests:Vec<Request>=serde_json::from_str(requests).map_err(|e|e.to_string())?;
            if !(1..=32).contains(&requests.len()){return Err("expected 1..=32 report requests".into());}
            let prepared=sensiblaw_proof_search_loop::world_observation::PreparedNativeSourceReport::from_capsule(&capsule,expected)
                .map_err(|e|format!("{e:?}"))?;
            let progress=sensiblaw_core::progress::Progress::new("prepared-source-report","queries",Some(requests.len()));
            let mut reports=Vec::with_capacity(requests.len());
            let mut query_work=Vec::with_capacity(requests.len());
            for (i,q) in requests.iter().enumerate(){
                let (report,work)=prepared.query_with_work(&q.kind,&q.literal,q.offset,q.limit).map_err(|e|format!("{e:?}"))?;
                reports.push(report);query_work.push(work);
                progress.update(i+1,"historical report query");
            }
            progress.finish("complete","prepared inventory reused");
            print_json(&serde_json::json!({"schema":"slr.prepared-source-report-batch.v1",
                "historical_reports":reports,"query_work":query_work,"source_inventory_digest":expected,
                "inventory_preparations":1,"current_database_revision_verified":false,
                "semantic_omission_authorized":false}))
        }
        [mode,path,expected,kind,needle,offset,limit] if mode=="query-source-report-capsule"=>{
            use std::io::Read;
            let file=std::fs::File::open(path).map_err(|e|e.to_string())?;
            let mut raw=Vec::new();
            file.take(128*1024*1024+1).read_to_end(&mut raw).map_err(|e|e.to_string())?;
            if raw.len()>128*1024*1024{return Err("source report capsule too large".into());}
            let capsule:serde_json::Value=serde_json::from_slice(&raw).map_err(|e|e.to_string())?;
            let offset=offset.parse::<usize>().map_err(|_|"invalid report offset")?;
            let limit=limit.parse::<usize>().map_err(|_|"invalid report limit")?;
            let report=sensiblaw_proof_search_loop::world_observation::query_native_source_report_capsule(&capsule,expected,kind,needle,offset,limit)
                .map_err(|e|format!("{e:?}"))?;
            print_json(&serde_json::json!({"historical_report":report,
                "current_database_revision_verified":false,"semantic_omission_authorized":false}))
        }
        [mode,commit] if mode=="install-parser-annotation-storage"&&commit=="--commit"=>{
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let receipt=sensiblaw_pg_source_store::install_parser_annotation_storage(&config).map_err(|e|e.to_string())?;
            print_json(&receipt)
        }
        [mode,revision,parser_run] if mode=="native-lexical-storage-audit"=>{
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let receipt=sensiblaw_pg_source_store::inspect_native_lexical_storage(&config,revision,parser_run)?;
            print_json(&receipt)
        }
        [mode] if mode=="corpus-storage-budget"=>{
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            print_json(&sensiblaw_pg_source_store::inspect_native_corpus_storage_budget(&config).map_err(|e|e.to_string())?)
        }
        [mode,revision,parser_run,consumer,kind,needle,offset,limit,expected] if mode=="source-book-report"||mode=="source-world-report"=>{
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let offset=offset.parse::<usize>().map_err(|_|"invalid report offset")?;
            let limit=limit.parse::<usize>().map_err(|_|"invalid report limit")?;
            let input=sensiblaw_pg_source_store::inspect_native_source_report_inputs(&config,revision,parser_run,consumer)
                .map_err(|e|e.to_string())?;
            let report=sensiblaw_proof_search_loop::world_observation::native_source_world_report(&input,kind,needle,offset,limit)
                .map_err(|e|format!("{e:?}"))?;
            if report["report"]["source_inventory_digest"]!=expected.as_str(){return Err("source report inventory changed; reopen overview".into());}
            println!("{}",serde_json::to_string(&report).map_err(|e|e.to_string())?);
            Ok(())
        }
        [mode,revision,parser_run,consumer,kind,needle,offset,limit] if mode=="source-book-report"||mode=="source-world-report"=>{
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let offset=offset.parse::<usize>().map_err(|_|"invalid report offset")?;
            let limit=limit.parse::<usize>().map_err(|_|"invalid report limit")?;
            let input=sensiblaw_pg_source_store::inspect_native_source_report_inputs(&config,revision,parser_run,consumer)
                .map_err(|e|e.to_string())?;
            let report=sensiblaw_proof_search_loop::world_observation::native_source_world_report(&input,kind,needle,offset,limit)
                .map_err(|e|format!("{e:?}"))?;
            println!("{}",serde_json::to_string(&report).map_err(|e|e.to_string())?);
            Ok(())
        }
        [mode,revision,parser_run,consumer] if mode=="source-name-demands"=>{
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            print_json(&inspect_original_source_name_demands(&config,revision,parser_run,consumer)
                .map_err(|e|e.to_string())?)
        }
        [mode,revision,parser_run] if mode=="last-source-token"=>{
            let (evidence,plan)=exact_plan(revision,parser_run)?;
            let last=evidence.parser_regions.iter().flat_map(|r|r.tokens.iter())
                .max_by_key(|t|(t.end_char,t.start_char)).ok_or("no original tokens")?;
            print_json(&serde_json::json!({"schema":"slr.last-original-source-token.v1",
                "plan":plan,"start":last.start_char,"end":last.end_char,"literal":last.surface,
                "full_document_parser_coverage":evidence.full_document_coverage_paid,
                "candidate_only":true,"writes_database":false,"world_truth_paid":false}))
        }
        [mode,revision,parser_run,start,budget,flag] if mode=="compile-prefix"&&flag=="--commit"=>{
            let start=start.parse::<i64>().map_err(|_|"invalid focus start")?;
            let budget=budget.parse::<usize>().map_err(|_|"invalid sentence budget")?;
            if start<0||!(1..=64).contains(&budget){return Err("invalid bounded prefix".into());}
            let url=env::var("SENSIBLAW_DATABASE_URL").map_err(|_|"SENSIBLAW_DATABASE_URL required")?;
            let root=env::var("SLR_NATIVE_NUMERIC_SOURCE_ROOT").map(PathBuf::from)
                .map_err(|_|"SLR_NATIVE_NUMERIC_SOURCE_ROOT required")?;
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            print_json(&run_native_numeric_prefix_slice(&config,&url,revision,parser_run,&root,budget,start)
                .map_err(|e|e.to_string())?)
        }
        [mode,revision,parser_run,sha,start,end,literal,flag] if mode=="publish-checked-relation-prefix-step"&&flag=="--commit"=>{
            use serde_json::json;
            let a=start.parse::<u32>().map_err(|_|"invalid checked predicate start")?;
            let b=end.parse::<u32>().map_err(|_|"invalid checked predicate end")?;
            if a>=b||literal.chars().count()!=usize::try_from(b-a).map_err(|_|"invalid span")?
                ||sha.len()!=64||!sha.bytes().all(|v|v.is_ascii_hexdigit()&&!v.is_ascii_uppercase()){
                return Err("invalid checked predicate coordinates".into());}
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            // Same checked inverse as the existing multiview producer.
            let inverse=serde_json::to_value(sensiblaw_pg_source_store::discover_checked_predicate(
                &config,revision,sha,a,b,literal,Some(parser_run.as_str())).map_err(|e|e.to_string())?)
                .map_err(|e|e.to_string())?;
            if inverse["status"]!="unique_checked_candidate"||inverse["truncated"]!=false
                ||inverse["source_revision_ref"]!=*revision||inverse["source_sha256"]!=*sha
                ||inverse["parser_run_constraint"]!=*parser_run||inverse["source_start_char"]!=a
                ||inverse["source_end_char"]!=b||inverse["literal"]!=*literal
                ||inverse["writes_database"]!=false||inverse["world_truth_paid"]!=false
                ||inverse["candidates"].as_array().map_or(true,|v|v.len()!=1||v[0]["parser_run_ref"]!=*parser_run){
                return Err("held missing or ambiguous original checked predicate inverse".into());}
            let url=env::var("SENSIBLAW_DATABASE_URL").map_err(|_|"SENSIBLAW_DATABASE_URL required")?;
            let root=env::var("SLR_NATIVE_NUMERIC_SOURCE_ROOT").map(PathBuf::from)
                .map_err(|_|"SLR_NATIVE_NUMERIC_SOURCE_ROOT required")?;
            let part=run_native_numeric_prefix_slice(&config,&url,revision,parser_run,&root,64,i64::from(a))
                .map_err(|e|e.to_string())?;
            if part.original_source_revision_ref!=*revision||part.original_parser_run_ref!=*parser_run
                ||part.original_source_sha256!=*sha||part.historical_truth_paid{
                return Err("foreign original numeric prefix receipt".into());}
            let ready=part.sentence_jobs_remaining==0&&part.exact_parser_sentence_receipts
                &&!part.residuals.iter().any(|r|r.starts_with("original_numeric_parser_sentence_bootstrap_pending:"));
            if !ready{return print_json(&json!({"schema":"slr.checked-relation-prefix-step.v1",
                "status":"held_prefix_work_remaining","checked_inverse":inverse,"numeric_step":part,
                "candidate_only":true,"family_created":false,"world_truth_paid":false}));}
            let doc=format!("document:sha256:{sha}");
            let packet=publish_native_source_relation_prefix(&url,&part.numeric_run_ref,&doc,revision,parser_run,sha,
                i64::from(a),i64::from(b),literal).map_err(|e|e.to_string())?;
            if packet["selected_predicate_count"].as_u64().unwrap_or(0)==0{
                return Err("held selected predicate absent from original numeric grammar".into());}
            let snap=packet["snapshot_ref"].as_str().ok_or("missing packet snapshot")?;
            let digest=packet["packet_sha256"].as_str().ok_or("missing packet digest")?;
            let reopened=reopen_native_original_relation_packet(&url,&part.numeric_run_ref,&doc,snap,digest)
                .map_err(|e|e.to_string())?;
            if reopened["exact_persisted_packet_readback"]!=true||reopened["writes_database"]!=false
                ||reopened["packet_sha256"]!=digest||reopened["packet"]["comparison"]["source_revision_ref"]!=*revision
                ||reopened["packet"]["comparison"]["parser_run_ref"]!=*parser_run{
                return Err("foreign checked prefix readback".into());}
            print_json(&json!({"schema":"slr.checked-relation-prefix-step.v1","status":"packet_reopened",
                "checked_inverse":inverse,"numeric_step":part,"publication":packet,
                "candidate_only":true,"family_created":false,"world_truth_paid":false}))
        }
        [mode,revision,parser_run,start,end,literal,flag] if mode=="publish-relation-prefix"&&flag=="--commit"=>{
            let start=start.parse::<i64>().map_err(|_|"invalid focus start")?;
            let end=end.parse::<i64>().map_err(|_|"invalid focus end")?;
            let (_,plan)=exact_plan(revision,parser_run)?;
            let url=env::var("SENSIBLAW_DATABASE_URL").map_err(|_|"SENSIBLAW_DATABASE_URL required")?;
            print_json(&publish_native_source_relation_prefix(&url,&plan.numeric_run_ref,&plan.document_ref,
                revision,parser_run,&plan.canonical_source_sha256,start,end,literal)
                .map_err(|e|e.to_string())?)
        }
        [subcommand,run,doc,source_sha,demand,consumer,query,horizon,evidence,repo,sha,path,thread] if subcommand=="probe-query-admission"=>{
            let url=env::var("SENSIBLAW_DATABASE_URL").map_err(|_|"query admission requires SENSIBLAW_DATABASE_URL")?;
            let id=demand.parse::<i64>().map_err(|_|"invalid demand id")?;
            let horizon=horizon.parse::<i16>().map_err(|_|"invalid horizon")?;
            let locator=RefereeReceiptLocator{
                repo:repo.clone(),sha:sha.clone(),path:path.clone(),canonical_thread_id:thread.clone(),
            };
            print_json(&probe_authenticated_native_query_admission(
                &url,run,doc,source_sha,id,consumer,query,horizon,evidence,&locator
            ).map_err(|e|e.to_string())?)
        }
        [subcommand,run,doc,source_sha,demand,consumer,query,policy] if subcommand=="identity-projection-incremental"=>{
            let url=env::var("SENSIBLAW_DATABASE_URL").map_err(|_|"numeric identity projection requires SENSIBLAW_DATABASE_URL")?;
            let id=demand.parse::<i64>().map_err(|_|"invalid demand id")?;
            let result=sensiblaw_pg_source_store::record_native_identity_projection_checked(
                &url,run,doc,source_sha,id,consumer,query,policy,
                Some(&sensiblaw_proof_search_loop::incremental_envelope::recompose_native_identity_projection))
                .map_err(|e|e.to_string())?;
            print_json(&result)
        }
        [subcommand,consumer,revision,parser,after,limit] if subcommand=="registered-source-frontier"=>{
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let limit=limit.parse::<i64>().map_err(|_|"invalid frontier limit")?;
            print_json(&sensiblaw_pg_source_store::inspect_registered_numeric_source_frontier(
                &config,consumer,revision,parser,after,limit)?)
        }
        [subcommand,run,doc,source_sha,demand] if subcommand=="demand-fibre"=>{
            let url=env::var("SENSIBLAW_DATABASE_URL").map_err(|_|"numeric demand fibre requires SENSIBLAW_DATABASE_URL")?;
            let id=demand.parse::<i64>().map_err(|_|"invalid demand id")?;
            print_json(&query_native_demand_fibre(&url,run,doc,source_sha,id).map_err(|e|e.to_string())?)
        }
        [subcommand,run,doc,snapshot,digest,axis] if subcommand=="factor-consumer-incremental"=>{
            let url=env::var("SENSIBLAW_DATABASE_URL").map_err(|_|"numeric factor query requires SENSIBLAW_DATABASE_URL")?;
            print_json(&query_native_recorded_factor_consumer_incremental(&url,run,doc,snapshot,digest,axis).map_err(|e|e.to_string())?)
        }
        [subcommand,run,doc,snapshot,digest,axis] if subcommand=="factor-consumer"=>{
            let url=env::var("SENSIBLAW_DATABASE_URL").map_err(|_|"numeric factor query requires SENSIBLAW_DATABASE_URL")?;
            print_json(&query_native_recorded_factor_consumer(&url,run,doc,snapshot,digest,axis).map_err(|e|e.to_string())?)
        }
        [subcommand,run,doc,snapshot,digest,kind] if subcommand=="relation-query"=>{
            let url=env::var("SENSIBLAW_DATABASE_URL").map_err(|_|"numeric relation query requires SENSIBLAW_DATABASE_URL")?;
            print_json(&query_native_original_relations(&url,run,doc,snapshot,digest,kind).map_err(|e|e.to_string())?)
        }
        [subcommand,run,doc,snapshot,digest] if subcommand=="relation-reopen"=>{
            let url=env::var("SENSIBLAW_DATABASE_URL").map_err(|_|"numeric relation readback requires SENSIBLAW_DATABASE_URL")?;
            let receipt=reopen_native_original_relation_packet(&url,run,doc,snapshot,digest).map_err(|e|e.to_string())?;
            print_json(&receipt)
        }
        [subcommand,run,doc,snapshot,digest,start,end] if subcommand=="relation-reopen"=>{
            let url=env::var("SENSIBLAW_DATABASE_URL").map_err(|_|"numeric relation readback requires SENSIBLAW_DATABASE_URL")?;
            let start=start.parse::<i64>().map_err(|_|"invalid focus start")?;
            let end=end.parse::<i64>().map_err(|_|"invalid focus end")?;
            if start<0||end<=start{return Err("invalid focus span".into());}
            let receipt=reopen_native_original_relation_packet_with_focus(&url,run,doc,snapshot,digest,Some((start,end))).map_err(|e|e.to_string())?;
            print_json(&receipt)
        }
        [subcommand,packet,reference] if subcommand=="relation-compare"=>{
            let native:serde_json::Value=serde_json::from_slice(&std::fs::read(packet).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
            let reference:serde_json::Value=serde_json::from_slice(&std::fs::read(reference).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
            let receipt=compare_native_original_relation_reference(&native,&reference).map_err(|e|e.to_string())?;
            print_json(&receipt)
        }
        [subcommand,source_revision,parser_run,first,count,flag] if subcommand=="direct-stage"&&flag=="--commit"=>{
            let first=first.parse::<usize>().map_err(|_|"invalid first sentence")?;
            let count=count.parse::<usize>().map_err(|_|"invalid sentence budget")?;
            if !(1..=64).contains(&count){return Err("direct staging budget must be 1..=64".into());}
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let receipt=stage_direct_numeric_source_slice(&config,source_revision,parser_run,first,count)
                .map_err(|e|e.to_string())?;
            print_json(&receipt)
        }
        [subcommand,source_revision,parser_run,first,count] if subcommand=="direct-inspect"=>{
            let first=first.parse::<usize>().map_err(|_|"invalid first sentence")?;
            let count=count.parse::<usize>().map_err(|_|"invalid sentence budget")?;
            if !(1..=64).contains(&count){return Err("direct inspection budget must be 1..=64".into());}
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let receipt=inspect_direct_numeric_source_slice(&config,source_revision,parser_run,first,count)
                .map_err(|e|e.to_string())?;
            print_json(&receipt)
        }
        [subcommand,review,parser_run,flag] if subcommand=="prefix-prepare"&&(flag=="--commit"||flag=="--inspect")=>{
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let receipt=prepare_native_prefix_recovery(&config,review,parser_run,flag=="--commit")?;
            print_json(&receipt)
        }
        [subcommand,review,parser_run,flag] if subcommand=="prefix-repair"&&flag=="--commit"=>{
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let publication=publish_native_prefix_heading_repair(&config,review,parser_run)?;
            print_json(&publication)
        }
        [subcommand,review,parser_run,flag] if subcommand=="endpoint"&&flag=="--commit"=>{
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let replay_session=if env::var("SLR_NATIVE_ENDPOINT_REPLAY_MODE").as_deref()==Ok("1"){
                let url=env::var("SENSIBLAW_DATABASE_URL").map_err(|_|"SENSIBLAW_DATABASE_URL required")?;
                prepare_native_endpoint_replay(&config,&url,review,parser_run).map_err(|e|e.to_string())?
            }else{None};
            if let Some(session)=&replay_session{
                if let Some(hit)=session.reopen().map_err(|e|e.to_string())?{
                    return print_json(&hit);
                }
            }
            // Existing parser-only worker may already have completed queued
            // jobs. Finalize just this original run, never source compilation.
            let scope=prepare_native_prefix_recovery(&config,review,parser_run,false)?;
            if !scope.parser_scope_ready || !scope.source_region_prefix_covered || !scope.original_parser_token_prefix_covered{
                return print_json(&serde_json::json!({
                    "schema":"slr-native-antecedent-endpoint-v1","prefix_scope":scope,
                    "outcome":"unresolved_original_prefix_parser_scope",
                    "governed_identity_paid":false,"level_three_paid":false
                }));
            }
            complete_parser_run(&config,parser_run).map_err(|e|e.to_string())?;
            let url=env::var("SENSIBLAW_DATABASE_URL").map_err(|_|"SENSIBLAW_DATABASE_URL required")?;
            let root=env::var("SLR_NATIVE_NUMERIC_SOURCE_ROOT").map(PathBuf::from)
                .map_err(|_|"SLR_NATIVE_NUMERIC_SOURCE_ROOT required")?;
            let mut publication=Vec::new();
            for _ in 0..8 {
                let step=run_native_numeric_prefix_slice(&config,&url,&scope.source_revision_ref,parser_run,&root,64,
                    i64::try_from(scope.focus_start_char).map_err(|e|e.to_string())?)
                    .map_err(|e|e.to_string())?;
                let done=step.sentence_jobs_remaining==0&&
                    !step.residuals.iter().any(|r|r.starts_with("original_numeric_parser_sentence_bootstrap_pending:"));
                publication.push(step);
                if done{break;}
            }
            if !publication.last().is_some_and(|p|p.exact_parser_sentence_receipts&&p.sentence_jobs_remaining==0){
                return print_json(&serde_json::json!({
                    "schema":"slr-native-antecedent-endpoint-v1","prefix_scope":scope,
                    "numeric_publication":publication,"outcome":"bounded_original_numeric_publication_pending",
                    "governed_identity_paid":false,"level_three_paid":false,"external_qid_paid":false,
                    "historical_truth_paid":false
                }));
            }
            let inspection=inspect_native_antecedent_review(&config,review).map_err(|e|e.to_string())?;
            let frontier=native_antecedent_frontier(&config,review,parser_run).map_err(|e|e.to_string())?;
            let answer=compile_native_source_local_answer(&inspection,&frontier).map_err(|e|e.to_string())?;
            if !answer.source_local_policy_inference_paid{
                return print_json(&serde_json::json!({"schema":"slr-native-antecedent-endpoint-v1",
                    "prefix_scope":scope,"numeric_publication":publication,"source_local_answer":answer,
                    "outcome":"source_local_policy_unresolved","governed_identity_paid":false,"level_three_paid":false}));
            }
            // The original publication receipt already binds the immutable
            // source/parser manifest. Do not reopen the full original tape.
            let numeric_run=publication.last().ok_or("no scoped publication receipt")?.numeric_run_ref.clone();
            // Closed original typed worlds must be reopened through the
            // actual original authority, not sent back to candidate-only transport.
            let existing=audit_original_numeric_identity_for_source_answer(&url,&numeric_run,&answer)
                .map_err(|e|e.to_string())?;
            if existing.numeric_demand_open_world.iter().any(|w|!w.outside_model_possible){
                let certificate=certify_original_focus_identity(&url,&numeric_run,&answer).map_err(|e|e.to_string())?;
                return print_json(&serde_json::json!({
                    "schema":"slr-native-antecedent-endpoint-v1","prefix_scope":scope,
                    "numeric_publication":publication,"source_local_answer":answer,
                    "original_focus_certificate":certificate,
                    "outcome":"original_focus_authority_readback_separate_from_full_relation_parity",
                    "governed_identity_paid":certificate.governed_identity_paid,
                    "level_three_paid":certificate.level_three_paid,
                    "full_relation_parity_paid":false,
                    "external_qid_paid":false,"historical_truth_paid":false
                }));
            }
            let source_partition_changes=load_source_partition_changes(&config,&scope.source_revision_ref,
                &format!("sha256:{}",scope.source_sha256)).map_err(|e|e.to_string())?;
            let mut passes=Vec::new();
            for _ in 0..8 {
                let step=transport_original_numeric_candidates_for_source_answer_with_partition(
                    &url,&numeric_run,&answer,64,&source_partition_changes)
                    .map_err(|e|e.to_string())?;
                let done=(step.governed_identity_rollback_probe.is_some()||step.identity_execution_replay.is_some())
                    &&(!step.consumer_horizon_work.h3_ready_after&&!step.consumer_horizon_work.h6_ready_after
                        ||step.consumer_horizon_work.nonmonotone_input_residual);
                let progress=!step.inserted_candidate_ids.is_empty()||step.nominal_head_objects_inserted>0
                    ||step.original_mention_binding_campaign.newly_materialized_span_objects>0
                    ||step.native_binding_bridge.numeric_relation_factors_inserted>0
                    ||step.native_binding_bridge.numeric_relation_objects_inserted>0
                    ||step.morphology_observations_inserted>0||step.consumer_horizon_work.h3_processed||step.consumer_horizon_work.h6_processed;
                passes.push(step);
                if done||!progress{break;}
            }
            let readback=reuse_original_binding_and_identity_owners(&url,&numeric_run,&answer).map_err(|e|e.to_string())?;
            // A governed owner can close the original focus while the
            // candidate campaign runs. Route that state through the same
            // independent current-owner proof and inverse, not the
            // read-only audit's intentionally unpaid observation flags.
            if readback.original_numeric_audits.iter().any(|a|a.numeric_run_ref==numeric_run
                &&a.numeric_demand_open_world.iter().any(|w|!w.outside_model_possible)){
                let certificate=certify_original_focus_identity(&url,&numeric_run,&answer).map_err(|e|e.to_string())?;
                return print_json(&serde_json::json!({
                    "schema":"slr-native-antecedent-endpoint-v1","prefix_scope":scope,
                    "numeric_publication":publication,"source_local_answer":answer,
                    "original_focus_certificate":certificate,
                    "outcome":"original_focus_authority_readback_separate_from_full_relation_parity",
                    "governed_identity_paid":certificate.governed_identity_paid,
                    "level_three_paid":certificate.level_three_paid,
                    "full_relation_parity_paid":false,
                    "external_qid_paid":false,"historical_truth_paid":false
                }));
            }
            let last=passes.last().ok_or("no native binding pass")?;
            // Same immutable packet and focus coordinates as the binding
            // pass, read in the existing correspondence owner. No new parser.
            let focus_start=i64::try_from(answer.original_focus_span[0]).map_err(|e|e.to_string())?;
            let focus_end=i64::try_from(answer.original_focus_span[1]).map_err(|e|e.to_string())?;
            let focus_readback=reopen_native_original_relation_packet_with_focus(
                &url,&numeric_run,&answer.source_document_ref,&last.native_binding_bridge.snapshot_ref,
                &last.native_binding_bridge.original_relation_packet.packet_sha256,Some((focus_start,focus_end)))
                .map_err(|e|e.to_string())?;
            let focus_correspondence=focus_readback["focus_correspondence"].clone();
            let prefix_complete=last.original_mention_binding_campaign.prefix_uncovered_nonwhitespace==0;
            let cross_owner=last.native_binding_bridge.indexed_entity_spans_missing_from_projected.is_empty()
                &&last.native_binding_bridge.projected_entity_spans_missing_from_index.is_empty();
            let entity_sets=readback.original_binding_sets.iter().filter(|s|s.same_manifestation
                &&s.referential_type_ref=="entity_reference"&&s.reference_factor_revision_ref.starts_with("factor-revision:native-binding-v2:")
                &&last.native_binding_bridge.candidate_sets.iter().any(|m|m.candidate_set_ref==s.candidate_set_ref
                    &&m.referential_type==s.referential_type_ref))
                .collect::<Vec<_>>();
            let expected_entity_sets=last.native_binding_bridge.candidate_sets.iter()
                .filter(|s|s.referential_type=="entity_reference").map(|s|s.candidate_set_ref.as_str())
                .collect::<std::collections::BTreeSet<_>>();
            let actual_entity_sets=entity_sets.iter().map(|s|s.candidate_set_ref.as_str())
                .collect::<std::collections::BTreeSet<_>>();
            let inverse=!entity_sets.is_empty()&&actual_entity_sets==expected_entity_sets
                &&entity_sets.iter().all(|s|s.exact_entity_inverse_complete
                &&s.native_projection_verified&&s.original_index_matches_persisted_members
                &&s.original_index_prefix_matches_full_query);
            let projected=last.governed_identity_rollback_probe.as_ref().map(|p|&p.candidate_class_projection);
            let mut rivals=Vec::new();
            let mut typed_objects=std::collections::BTreeSet::new();
            for set in &entity_sets{
                for member in &set.original_members{
                    let objects=&member.exact_same_manifestation_numeric_object_ids;
                    typed_objects.extend(objects.iter().copied());
                    let original_person_support=answer.original_person_support.iter().filter(|support|
                        member.original_span_coordinates.iter().any(|(a,b)|
                            i64::from(*a)<=support.start_char as i64&&i64::from(*b)>=support.end_char as i64))
                        .collect::<Vec<_>>();
                    let prospective_classes=projected.map(|p|p.admitted_classes.iter()
                        .filter(|(_,ids)|ids.iter().any(|id|objects.contains(id)))
                        .map(|(id,_)|*id).collect::<Vec<_>>()).unwrap_or_default();
                    let persistent_classes=last.original_document_identity_observations.iter()
                        .filter(|o|objects.contains(&o.object_id)).collect::<Vec<_>>();
                    let signed_horizons=last.original_horizon_observations.iter()
                        .filter(|o|o.target_kind==1&&objects.contains(&o.target_id)).collect::<Vec<_>>();
                    rivals.push(serde_json::json!({"binding_set_ref":set.candidate_set_ref,
                        "factor_revision_ref":member.candidate_factor_revision_ref,
                        "spans":member.original_span_coordinates,"object_ids":objects,
                        "exact_token_ids":member.exact_projection_token_ids,
                        "original_person_support_contained_not_identity":original_person_support,
                        "actual_document_identity_observations":persistent_classes,
                        "rollback_only_entity_class_ids":prospective_classes,"signed_horizons":signed_horizons,
                        "accessibility_path":member.accessibility_path_ref,
                        "distance_tokens":member.distance_tokens}));
                }
            }
            let transported_not_indexed=last.original_document_identity_observations.iter()
                .filter(|o|!typed_objects.contains(&o.object_id)).map(|o|o.object_id).collect::<Vec<_>>();
            let mut blockers=Vec::new();
            if focus_correspondence["exact_persisted_correspondence"]!=true{blockers.push("original_focus_numeric_role_correspondence_unpaid");}
            if !prefix_complete{blockers.push("exact_numeric_prefix_token_coverage_unpaid");}
            if !cross_owner{blockers.push("original_projected_typed_membership_disagreement");}
            if !inverse{blockers.push("typed_entity_inverse_unpaid");}
            if !last.complete_typed_coverage_paid{blockers.push("original_typed_coverage_witness_unpaid");}
            if last.outside_model_possible{blockers.push("outside_model_possible");}
            if !last.native_binding_bridge.structural_relation_parity_paid{blockers.push("full_original_relation_parity_unpaid");}
            if last.morphology_head_unobservable_count>0{blockers.push("scalar_morphology_head_residual");}
            if !transported_not_indexed.is_empty(){blockers.push("transported_objects_outside_typed_index_not_refuted");}
            // Exact current original index families and the represented
            // numeric universe are different observation coordinates.
            // Retain every relation-member inverse without inventing
            // numeric object IDs for eventualities/propositions.
            let typed_families=readback.original_binding_sets.iter()
                .filter(|s|s.same_manifestation&&s.reference_factor_revision_ref.starts_with("factor-revision:native-binding-v2:")
                    &&last.native_binding_bridge.candidate_sets.iter().any(|m|m.candidate_set_ref==s.candidate_set_ref
                        &&m.referential_type==s.referential_type_ref))
                .map(|s|serde_json::json!({
                    "referential_type":s.referential_type_ref,"candidate_set_ref":s.candidate_set_ref,
                    "full_index_member_count":s.original_index_member_count,"cap_deferred_count":s.original_cap_deferred_count,
                    "index_query_complete":s.original_index_query_complete,
                    "members":s.original_members.iter().map(|m|serde_json::json!({
                        "factor_revision_ref":m.candidate_factor_revision_ref,"factor_ref":m.candidate_factor_ref,
                        "exact_source_spans":m.original_span_coordinates,"exact_token_ids":m.exact_projection_token_ids,
                        "inverse_verified":m.native_inverse_matches_snapshot,
                        "object_ids":m.exact_same_manifestation_numeric_object_ids,
                        "accessibility_path":m.accessibility_path_ref
                    })).collect::<Vec<_>>()
                })).collect::<Vec<_>>();
            let live_h3=last.original_horizon_observations.iter().filter(|h|h.horizon==3&&!h.refuted)
                .map(|h|(h.target_kind,h.target_id)).collect::<std::collections::BTreeSet<_>>();
            let outside_ids=transported_not_indexed.iter().copied().collect::<std::collections::BTreeSet<_>>();
            let indexed_ids=typed_objects.iter().copied().collect::<std::collections::BTreeSet<_>>();
            let represented_objects=live_h3.iter().filter(|(kind,_)|*kind==1).map(|(_,id)|*id)
                .collect::<std::collections::BTreeSet<_>>();
            let union=indexed_ids.union(&outside_ids).copied().collect::<std::collections::BTreeSet<_>>();
            let typed_partition=serde_json::json!({
                "live_object_keys":represented_objects,
                "indexed_object_keys":indexed_ids,"outside_index_object_keys":outside_ids,
                "indexed_outside_disjoint":indexed_ids.is_disjoint(&outside_ids),
                "index_union_exact_live_object_domain":union==represented_objects,
                "other_live_numeric_keys":live_h3.iter().filter(|(kind,_)|*kind!=1).collect::<Vec<_>>(),
                "all_kind_index_families":typed_families,
                "expletive_alternative_retained":last.native_binding_bridge.focus_reference_alternatives.contains(&"expletive_realisation"),
                "outside_model_possible":last.outside_model_possible,
                "complete_typed_coverage_paid":false,"semantic_refutation_from_partition_paid":false
            });
            let typed_dossier=serde_json::json!({
                "full_index_entity_rivals":rivals,"typed_entity_object_count":typed_objects.len(),
                "transported_objects_outside_index":transported_not_indexed,
                "focus_reference_alternatives":last.native_binding_bridge.focus_reference_alternatives,
                "prospective_identity_classes_not_admitted":projected,
                "typed_observation_partition":typed_partition,"focus_relation_correspondence":focus_correspondence,
                "blockers":blockers,"automatic_semantic_refutation_from_index_absence":false
            });
            // The original read-only audit cannot pay governed identity
            // or L3. Those payments have exactly one current owner above.
            // Candidate execution remains a separate, replayable lane.
            let endpoint="source_local_answer_with_governed_identity_unresolved";
            let mut payload=serde_json::json!({
                "schema":"slr-native-antecedent-endpoint-v1","prefix_scope":scope,
                "numeric_publication":publication,"binding_passes":passes,"original_owner_reuse":readback,
                "source_partition_changes":source_partition_changes,
                "source_local_answer":answer,"typed_consumer_dossier":typed_dossier,
                "observed_prefix_token_coverage":prefix_complete,
                "projected_vs_original_entity_membership_parity":cross_owner,"exact_entity_inverse_complete":inverse,
                "outcome":endpoint,"governed_identity_paid":false,"level_three_paid":false,
                "external_qid_paid":false,"historical_truth_paid":false
            });
            if let Some(session)=&replay_session {
                let seeded=session.record_if_quiescent(&payload).map_err(|e|e.to_string())?;
                payload["endpoint_execution_replay"]=serde_json::json!({
                    "schema":"slr-native-endpoint-replay-seed:v1","hit":false,"quiescent_receipt_recorded":seeded,
                    "source_observation_scan_performed":true,"numeric_binding_scan_performed":true,
                    "semantic_recomputation_performed":true,"conservative_database_wide_invalidation":true
                });
            }
            print_json(&payload)
        }
        [subcommand,source_revision,parser_run] if subcommand=="inspect" => {
            let (evidence,_)=exact_plan(source_revision,parser_run)?;
            let total_entities=evidence.parser_regions.iter()
                .map(|r|r.entities.len()).sum::<usize>();
            print_json(&serde_json::json!({
                "schema":"slr-native-numeric-source-inspection-v1",
                "original_source_revision_ref":source_revision,
                "original_parser_run_ref":parser_run,
                "canonical_document_ref":evidence.manifest.document_ref,
                "source_sha256":evidence.manifest.canonical_content_sha256,
                "source_byte_length":evidence.manifest.source_byte_length,
                "source_codepoint_length":evidence.manifest.source_codepoint_length,
                "sentence_regions":evidence.original_region_count,
                "token_count":evidence.original_token_count,
                "entity_count":total_entities,
                "full_original_parser_coverage":evidence.full_document_coverage_paid,
                "residuals":evidence.residuals,
                "semantic_identity_paid":false,
                "external_qid_paid":false,
                "writes_database":false
            }))
        }
        [subcommand,source_revision,parser_run] if subcommand=="plan" => {
            let (_,summary)=exact_plan(source_revision,parser_run)?;
            print_json(&summary)
        }
        [subcommand,review_item_ref,original_parser_run]
        | [subcommand,review_item_ref,original_parser_run,_,_]
            if (matches!(subcommand.as_str(),"audit"|"reuse-original") && args.len()==3)
                || (subcommand=="retract" && args.len()==5)
                || (matches!(subcommand.as_str(),"bind"|"bind-campaign") && args.len()==5) => {
            let transport_budget=if matches!(subcommand.as_str(),"bind"|"bind-campaign"){
                if args[4]!="--commit"{return Err("candidate transport requires --commit".into());}
                let n=args[3].parse::<usize>().map_err(|_|"invalid candidate budget")?;
                if !(1..=64).contains(&n){return Err("candidate budget must be 1..=64".into());}
                Some(n)
            }else{None};
            let retraction=if subcommand=="retract" {
                let id=args[3].parse::<i64>().map_err(|_|"invalid witness ID")?;
                let commit=match args[4].as_str(){
                    "--commit"=>true,"--rollback-probe"=>false,
                    _=>return Err("retraction requires --commit or --rollback-probe".into()),
                };
                if id<=0{return Err("invalid witness ID".into());}
                Some((id,commit))
            }else{None};
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let inspection=inspect_native_antecedent_review(
                &config,review_item_ref
            ).map_err(|e|e.to_string())?;
            let frontier=native_antecedent_frontier(
                &config,review_item_ref,original_parser_run
            ).map_err(|e|e.to_string())?;
            let answer=compile_native_source_local_answer(
                &inspection,&frontier
            ).map_err(|e|e.to_string())?;
            let evidence=load_exact_native_numeric_evidence(
                &config,&answer.source_revision_ref,original_parser_run,
                "slr-strict-numeric-pnf-v1"
            ).map_err(|e|e.to_string())?;
            if evidence.manifest.canonical_content_sha256!=
                answer.source_content_sha256{
                return Err("source consumer and numeric compiler use different canonical bytes".into());
            }
            let numeric_url=env::var("SENSIBLAW_DATABASE_URL")
                .map_err(|_|"numeric audit requires SENSIBLAW_DATABASE_URL")?;
            let numeric_run=deterministic_numeric_run_ref(&evidence.manifest);
            if subcommand=="reuse-original" {
                let receipt=reuse_original_binding_and_identity_owners(&numeric_url,&numeric_run,&answer)
                    .map_err(|e|e.to_string())?;
                return print_json(&receipt);
            }
            if let Some(budget)=transport_budget {
                if subcommand=="bind-campaign" {
                    let mut passes=Vec::new();
                    let mut stop_reason="bounded_pass_limit";
                    for _ in 0..8 {
                        let receipt=transport_original_numeric_candidates_for_source_answer(
                            &numeric_url,&numeric_run,&answer,budget
                        ).map_err(|e|e.to_string())?;
                        let done=(receipt.governed_identity_rollback_probe.is_some()||receipt.identity_execution_replay.is_some())
                            &&(!receipt.consumer_horizon_work.h3_ready_after&&!receipt.consumer_horizon_work.h6_ready_after
                               ||receipt.consumer_horizon_work.nonmonotone_input_residual);
                        let progress=!receipt.inserted_candidate_ids.is_empty()
                            ||receipt.nominal_head_objects_inserted>0
                            ||receipt.original_mention_binding_campaign.newly_materialized_span_objects>0
                            ||receipt.native_binding_bridge.numeric_relation_factors_inserted>0
                            ||receipt.native_binding_bridge.numeric_relation_objects_inserted>0
                            ||receipt.morphology_observations_inserted>0
                            ||receipt.consumer_horizon_work.h3_processed||receipt.consumer_horizon_work.h6_processed;
                        passes.push(receipt);
                        if done{stop_reason="bounded_execution_drained_governed_probe_completed";break;}
                        if !progress{stop_reason="unresolved_without_execution_progress";break;}
                    }
                    let owner_reuse=reuse_original_binding_and_identity_owners(&numeric_url,&numeric_run,&answer)
                        .map_err(|e|e.to_string())?;
                    let last=passes.last().ok_or("no native binding pass")?;
                    let start=i64::try_from(answer.original_focus_span[0]).map_err(|e|e.to_string())?;
                    let end=i64::try_from(answer.original_focus_span[1]).map_err(|e|e.to_string())?;
                    let reopened=reopen_native_original_relation_packet_with_focus(
                        &numeric_url,&numeric_run,&answer.source_document_ref,
                        &last.native_binding_bridge.snapshot_ref,&last.native_binding_bridge.original_relation_packet.packet_sha256,
                        Some((start,end))).map_err(|e|e.to_string())?;
                    return print_json(&serde_json::json!({
                        "schema":"slr-native-binding-campaign-v2",
                        "stop_reason":stop_reason,"committed_passes":passes.len(),
                        "focus_relation_readback":reopened,
                        "passes":passes,"original_owner_reuse":owner_reuse,"focus_identity_paid":false,"typed_coverage_paid":false
                    }));
                }
                let receipt=transport_original_numeric_candidates_for_source_answer(
                    &numeric_url,&numeric_run,&answer,budget
                ).map_err(|e|e.to_string())?;
                return print_json(&receipt);
            }
            if let Some((witness_id,commit))=retraction {
                let receipt=retract_original_numeric_identity_for_source_answer(
                    &numeric_url,&numeric_run,&answer,witness_id,commit
                ).map_err(|e|e.to_string())?;
                return print_json(&receipt);
            }
            let audit=audit_original_numeric_identity_for_source_answer(
                &numeric_url,&numeric_run,&answer
            ).map_err(|e|e.to_string())?;
            print_json(&audit)
        }
        [subcommand,source_revision,parser_run,budget,flag]
        | [subcommand,source_revision,parser_run,budget,flag,_]
            if subcommand=="compile" && flag=="--commit" => {
            if matches!(args,[_,_,_,_,_,arg] if arg!="--allow-partial-source") {
                return Err("unexpected numeric source compile option".into());
            }
            let max_sentences=budget.parse::<usize>()
                .map_err(|_|"sentence budget must be a positive integer".to_owned())?;
            if !(1..=64).contains(&max_sentences){
                return Err("bounded native compiler supports 1..=64 sentences per invocation".into());
            }
            let numeric_url=env::var("SENSIBLAW_DATABASE_URL")
                .map_err(|_|"SENSIBLAW_DATABASE_URL required for explicit original numeric writes")?;
            if numeric_url.trim().is_empty(){
                return Err("empty original numeric database URL".into());
            }
            let root=env::var("SLR_NATIVE_NUMERIC_SOURCE_ROOT")
                .map(PathBuf::from)
                .map_err(|_|"SLR_NATIVE_NUMERIC_SOURCE_ROOT required for durable source artifacts")?;
            let (evidence,summary)=exact_plan(source_revision,parser_run)?;
            // A source-native parser run may cover an exact **bounded set**
            // of sentence regions without the whole document. Allow only an
            // explicit scoped compile; preserve open-world residuals and
            // prohibit any identity admission from that partial coverage.
            let partial_requested=matches!(args,
                [_,_,_,_,_,arg] if arg=="--allow-partial-source");
            if !evidence.full_document_coverage_paid && !partial_requested {
                return Err("original parser only covers a source slice; explicit --allow-partial-source required and global identity closure remains unpaid".into());
            }
            if summary.numeric_run_ref.is_empty()||summary.source_token_count==0{
                return Err("original source numeric plan is incomplete".into());
            }
            let config=load_database_config(None).map_err(|e|e.to_string())?;
            let receipt=run_native_numeric_exact_source_slice(
                &config,&numeric_url,source_revision,parser_run,&root,max_sentences
            ).map_err(|e|e.to_string())?;
            if receipt.numeric_run_ref!=summary.numeric_run_ref
                ||receipt.original_source_sha256!=summary.canonical_source_sha256 {
                return Err("native original numeric commit receipt disagrees with preflight plan".into());
            }
            print_json(&receipt)
        }
        _=>Err(
            "numeric-pnf-native usage: verify-source-report-reference-page MANIFEST EXPECTED_DIGEST SOURCE_REV PARSER_RUN CONSUMER FIRST_ORDINAL LIMIT | verify-source-report-reference SOURCE_REV PARSER_RUN CONSUMER SOURCE_SHA256 EXPECTED_INPUT_DIGEST | source-report-discovery-parity SOURCE_REV PARSER_RUN CONSUMER NUMERIC_RUN DOCUMENT SNAPSHOT PACKET_SHA256 SOURCE_SHA256 | source-report-capsule SOURCE_REV PARSER_RUN CONSUMER | source-report-manifest-index MANIFEST EXPECTED_MANIFEST_DIGEST | source-report-protected-review-route MANIFEST EXPECTED_MANIFEST_DIGEST INDEX EXPECTED_INDEX_DIGEST SOURCE_REV CONSUMER | query-source-report-mention-fibre MANIFEST EXPECTED_MANIFEST_DIGEST INDEX EXPECTED_INDEX_DIGEST LITERAL OFFSET LIMIT | build-native-report-routing SOURCE_REV PARSER_RUN CONSUMER SOURCE_SHA256 COUNT --inspect|--commit | prepare-native-report-routing MANIFEST EXPECTED_MANIFEST_DIGEST INDEX EXPECTED_INDEX_DIGEST | publish-native-report-routing MANIFEST EXPECTED_MANIFEST_DIGEST INDEX EXPECTED_INDEX_DIGEST ROUTING_DIGEST --commit | expand-native-report-state-capsule ROUTING_DIGEST SOURCE_REV PARSER_RUN CONSUMER OBLIGATION CAPSULE_DIGEST SCOPED_FRONTIER_REV WINDOW_ORDINAL | inspect-native-report-state-capsule ROUTING_DIGEST SOURCE_REV PARSER_RUN CONSUMER OBLIGATION | verify-native-report-state-capsule ROUTING_DIGEST SOURCE_REV PARSER_RUN CONSUMER OBLIGATION CAPSULE_DIGEST SCOPED_FRONTIER_REV | audit-native-report-source-edit-payload BEFORE_ROUTING_DIGEST AFTER_ROUTING_DIGEST START_CODEPOINT OLD_END_CODEPOINT NEW_END_CODEPOINT OFFSET LIMIT | audit-native-report-source-edit BEFORE_ROUTING_DIGEST AFTER_ROUTING_DIGEST START_CODEPOINT OLD_END_CODEPOINT NEW_END_CODEPOINT | audit-native-report-routing-delta BEFORE_ROUTING_DIGEST AFTER_ROUTING_DIGEST DECLARED_WINDOW_PAIRS_JSON | query-native-report-mention-fibre ROUTING_DIGEST SOURCE_REV PARSER_RUN CONSUMER LITERAL OFFSET LIMIT | route-native-report-protected-review ROUTING_DIGEST SOURCE_REV PARSER_RUN CONSUMER | query-native-report-routing-batch ROUTING_DIGEST SOURCE_REV PARSER_RUN CONSUMER REQUESTS_JSON | query-native-source-report-manifest-batch MANIFEST EXPECTED_MANIFEST_DIGEST INDEX EXPECTED_INDEX_DIGEST SOURCE_REV PARSER_RUN CONSUMER REQUESTS_JSON | query-native-source-report-manifest MANIFEST EXPECTED_MANIFEST_DIGEST INDEX EXPECTED_INDEX_DIGEST SOURCE_REV PARSER_RUN CONSUMER KIND LITERAL OFFSET LIMIT | query-source-report-manifest-batch MANIFEST EXPECTED_MANIFEST_DIGEST INDEX EXPECTED_INDEX_DIGEST REQUESTS_JSON | query-source-report-manifest MANIFEST EXPECTED_MANIFEST_DIGEST INDEX EXPECTED_INDEX_DIGEST KIND LITERAL OFFSET LIMIT | source-report-window-capsule SOURCE_REV PARSER_RUN CONSUMER FIRST COUNT | source-report-window-export SOURCE_REV PARSER_RUN CONSUMER COUNT NEW_DIRECTORY | query-source-report-capsule-batch FILE EXPECTED_INVENTORY_DIGEST REQUESTS_JSON | query-source-report-capsule FILE EXPECTED_INVENTORY_DIGEST overview|name|pair|predicate|region LITERAL OFFSET LIMIT | source-world-report (alias source-book-report) SOURCE_REV PARSER_RUN CONSUMER overview|name|pair|predicate|region LITERAL OFFSET LIMIT [EXPECTED_INVENTORY_DIGEST] | install-parser-annotation-storage --commit | native-lexical-storage-audit SOURCE_REV PARSER_RUN | corpus-storage-budget | source-region-reading-view SOURCE_REV PARSER_RUN CONSUMER | source-name-demands SOURCE_REV PARSER_RUN CONSUMER | last-source-token SOURCE_REV PARSER_RUN | publish-checked-relation-prefix-step SOURCE_REV PARSER_RUN SOURCE_SHA256 START END LITERAL --commit | compile-prefix SOURCE_REV PARSER_RUN FOCUS_START MAX_SENTENCES --commit | publish-relation-prefix SOURCE_REV PARSER_RUN START END LITERAL --commit | relation-reopen RUN DOCUMENT SNAPSHOT PACKET_SHA256 [FOCUS_START FOCUS_END] | relation-compare REOPENED_PACKET_JSON INDEPENDENT_REFERENCE_JSON | direct-inspect SOURCE_REV PARSER_RUN FIRST_SENTENCE MAX_SENTENCES | direct-stage SOURCE_REV PARSER_RUN FIRST_SENTENCE MAX_SENTENCES --commit | prefix-prepare REVIEW PARSER_RUN --inspect|--commit | prefix-repair REVIEW PARSER_RUN --commit | endpoint REVIEW PARSER_RUN --commit | inspect SOURCE_REV PARSER_RUN | plan SOURCE_REV PARSER_RUN | audit S29_REVIEW_ITEM_REF PARSER_RUN | reuse-original S29_REVIEW_ITEM_REF PARSER_RUN | bind S29_REVIEW_ITEM_REF PARSER_RUN MAX_CANDIDATES --commit | bind-campaign S29_REVIEW_ITEM_REF PARSER_RUN MAX_CANDIDATES --commit | retract S29_REVIEW_ITEM_REF PARSER_RUN WITNESS_ID --rollback-probe|--commit | compile SOURCE_REV PARSER_RUN MAX_SENTENCES --commit [--allow-partial-source] (numeric DB URL required for audit/compile, durable source root for compile)".into()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn future_support_panel_reads_only_fit_prefix_and_checks_source_digest(){
        use sha2::{Digest,Sha256};
        let row=|a:i32,b:i32|{
            let mut v=vec![2,0,1];v.extend([0;65]);v.extend([1,2]);
            for value in [a,b]{v.extend([value,1,value,0,1]);}
            v.extend([0;55]);
            v.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ")
        };
        let raw=format!("X369PARALLEL2 3 80 3\n{}\n{}\n{}\n",row(0,0),row(1,1),row(0,1));
        let path=std::env::temp_dir().join(format!("slr-future-panel-{}-{}.tokens",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::write(&path,&raw).unwrap();
        let digest=format!("{:x}",Sha256::digest(raw.as_bytes()));
        let name=path.to_str().unwrap();
        let p=observed_future_support_panel(name,&digest,2,1,13,0).unwrap();
        assert_eq!(p["selected_mask"].as_u64(),Some(1));
        let q=observed_future_support_panel(name,&digest,3,1,13,0).unwrap();
        assert_eq!(q["selected_mask"].as_u64(),Some(3));
        assert!(observed_future_support_panel(name,&digest,3,1,1,0).is_err());
        assert!(observed_future_support_panel(name,&"0".repeat(64),2,1,13,0).is_err());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn incomplete_or_wrong_commit_command_never_runs() {
        assert!(run(&["compile".into()]).is_err());
        assert!(run(&["compile-prefix","rev","run","0","65","--commit"].map(str::to_owned)).is_err());
        assert!(run(&["publish-relation-prefix","rev","run","0","1","a","--inspect"].map(str::to_owned)).is_err());
        assert!(run(&["relation-reopen".into(),"run".into(),"doc".into()]).is_err());
        assert!(run(&["relation-compare".into(),"packet".into()]).is_err());
        assert!(run(&["direct-stage".into(),"source".into(),"run".into(),"0".into(),"1".into()]).is_err());
        assert!(run(&["direct-stage".into(),"source".into(),"run".into(),"0".into(),"65".into(),"--commit".into()]).is_err());
        assert!(run(&["direct-inspect".into(),"source".into(),"run".into(),"0".into(),"0".into()]).is_err());
        assert!(run(&["bind".into(),"a".into(),"b".into(),"65".into(),"--commit".into()]).is_err());
        assert!(run(&["bind-campaign".into(),"a".into(),"b".into(),"65".into(),"--commit".into()]).is_err());
        assert!(run(&["bind-campaign".into(),"a".into(),"b".into(),"1".into(),"--rollback-probe".into()]).is_err());
        assert!(run(&["bind".into(),"a".into(),"b".into(),"1".into(),"--dry-run".into()]).is_err());
        assert!(run(&["retract".into(),"a".into(),"b".into(),"1".into(),"--dry-run".into()]).is_err());
        assert!(run(&["retract".into(),"a".into(),"b".into(),"0".into(),"--commit".into()]).is_err());
        assert!(run(&["compile".into(),"a".into(),"b".into(),
            "65".into(),"--commit".into()]).is_err());
        assert!(run(&["compile".into(),"a".into(),"b".into(),
            "1".into(),"--dry-run".into()]).is_err());
    }
}
