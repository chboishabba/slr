//! Guarded native-only acquisition and publication. Original provider files
//! may still be supplied through exact keyed v2 records; this does not pay
//! live PG retrieval persistence or retire the legacy runtime globally.
use super::*;
use sensiblaw_pg_source_store::{DatabaseConfig,reserve_native_candidate_acquisition,
    record_native_candidate_acquisition,reopen_native_candidate_acquisition,read_native_candidate_adopted_record};

fn pinned(root:&Path,path:&Path)->Res<(Value,Vec<u8>,Selection)>{
    let pin=value(path)?;
    if pin["schema"]!="slr.native-candidate-acquisition-pin.v1"{return Err("foreign acquisition pin".into());}
    let digest=required(&pin,"selection_ref")?;
    if digest.len()!=64||!digest.bytes().all(|b|b.is_ascii_hexdigit()){return Err("invalid selection digest".into());}
    let bytes=fs::read(root.join("route-selections").join(format!("{digest}.json")))?;
    if sha(&bytes)!=digest{return Err("changed original selection".into());}
    let v:Value=serde_json::from_slice(&bytes)?;
    if v["consumer_ref"]!=pin["consumer_ref"]||v["native_route_epoch"].as_i64().is_none(){
        return Err("requires indexed selection receipt".into());}
    let s=serde_json::from_value(v["selection"].clone())?;
    Ok((pin,bytes,s))
}
fn record<K:Serialize+serde::de::DeserializeOwned+PartialEq,V:serde::de::DeserializeOwned>(
    db:&DatabaseConfig,root:&Path,c:&str,g:&str,kind:&str,key:&K)->Res<Option<V>>{
    let local=ledger_path(root,kind,key)?;
    let archived=read_native_candidate_adopted_record(db,c,g,kind,&serde_json::to_string(key)?)?;
    // Adopted history is authoritative. A different local continuation
    // requires the future registered provider-update weld; refuse ambiguity.
    let bytes=if local.exists(){
        let raw=fs::read(&local)?;
        if archived.as_ref().is_some_and(|b|b!=&raw){
            return Err("local provider record differs from adopted history; native update held".into());}
        Some(raw)
    }else{archived};
    if let Some(bytes)=bytes{
        let (actual,v):(K,V)=serde_json::from_slice(&bytes)?;
        if &actual!=key{return Err("foreign keyed provider record".into());}
        Ok(Some(v))
    }else{Ok(None)}
}
fn local_ledger(db:&DatabaseConfig,root:&Path,c:&str,g:&str,packet:&ArticlePacket,html:&[u8],
    revision:&str,parser:&str,language:&str)->Res<MentionLedger>{
    let panel=load_article_mentions(db,packet,html,revision,parser,c)?;
    let mut keys=BTreeSet::new();
    for d in panel["demands"].as_array().ok_or("missing original demands")?{
        if d["page_search_candidate"]==true{
            keys.insert(SearchKey{literal:required(d,"candidate_search_literal")?.into(),language:language.into()});
        }
    }
    let mut ledger=MentionLedger::default();let mut qids=BTreeSet::new();
    if let Some(qid)=reopen_discovery_page_subject(&packet.receipt,&packet.discovery)?{qids.insert(qid);}
    for key in keys{
        let v:Option<Result<MentionSearch,String>>=record(db,root,c,g,"search",&key)?;
        if let Some(v)=v{
            if let Ok(search)=&v{
                for (page,_) in search.checked_pages(&key)?{
                    for hit in page["candidates"].as_array().ok_or("missing checked hits")?{
                        qids.insert(required(hit,"qid_candidate")?.to_owned());
                    }
                }
            }
            ledger.searches.insert(key,v);
        }
    }
    for qid in qids{
        let v:Option<Result<EntityCheckpoint,String>>=record(db,root,c,g,"entity",&qid)?;
        if let Some(v)=v{ledger.entities.insert(qid,v.map(AcquiredEntityRdf::from));}
    }
    Ok(ledger)
}
pub(super) fn run(root:&Path,a:&[String])->Res<()>{
    match a[1].as_str(){
        "mp-indexed"=>{
            if a.len()!=5||a[4]!="--commit"{return Err("mp-indexed CONSUMER DELTA_REF --commit".into());}
            let db=load_database_config(None)?;
            let receipt=sensiblaw_pg_source_store::materialize_native_candidate_delta_moments(&db,&a[2],&a[3],
                &sensiblaw_proof_search_loop::world_observation::source_report_batch_feature_row,
                &sensiblaw_proof_search_loop::world_observation::source_mp_incremental_diagnostic,
                std::env::var("SLR_NATIVE_MP_VERIFY_FULL").as_deref()==Ok("1"))?;
            emit(receipt)
        }
        "next-indexed"=>{
            if a.len()!=4||a[3]!="--acquire"{return Err("next-indexed PIN_JSON --acquire".into());}
            let (pin,bytes,selection)=pinned(root,Path::new(&a[2]))?;
            let c=required(&pin,"consumer_ref")?;let g=required(&pin,"campaign_ref")?;
            let seq=pin["expected_sequence"].as_i64().ok_or("missing predecessor")?;
            let head=required(&pin,"expected_head_ref")?;
            let db=load_database_config(None)?;
            let r=reserve_native_candidate_acquisition(&db,c,g,seq,head,&bytes,90)?;
            let op=required(&r,"operation_ref")?;let fence=r["fence"].as_i64().ok_or("missing fence")?;
            let result:Result<ArticlePacket,String>=if r["provider_call_required"]==true{
                NativeArticleProvider{acquisition_authorized:true}.acquire(&selection.route)
            }else{serde_json::from_value(r["committed_outcome"]["result"].clone())?};
            if let Ok(p)=&result{p.reopen(&selection.route)?;}
            let outcome=json!({"schema":"slr.native-candidate-acquisition-outcome.v1","route":selection.route,
                "selection_ref":pin["selection_ref"],"result":result,"candidate_only":true,"proof_payment_created":false});
            let receipt=record_native_candidate_acquisition(&db,c,g,op,fence,&outcome)?;
            emit(json!({"acquisition":receipt,"provider_called":r["provider_call_required"],"route":selection.route,
                "legacy_mirror_advanced":false,"candidate_only":true}))
        }
        "reenter-indexed"=>{
            if a.len()!=7||a[6]!="--commit"{return Err("reenter-indexed PIN_JSON PREPARED_JSON RENDER_HTML LANGUAGE --commit".into());}
            if std::env::var("SLR_NATIVE_MP_VERIFY_FULL").as_deref()==Ok("1"){
                return Err("discovery-only reentry cannot pay full MP verification; use explicit mp-indexed after publication".into());
            }
            let (pin,bytes,selection)=pinned(root,Path::new(&a[2]))?;
            let c=required(&pin,"consumer_ref")?;let g=required(&pin,"campaign_ref")?;
            let seq=pin["expected_sequence"].as_i64().ok_or("missing predecessor")?;
            let head=required(&pin,"expected_head_ref")?;
            let db=load_database_config(None)?;
            let r=reopen_native_candidate_acquisition(&db,c,g,seq,head,&bytes)?;
            let packet:ArticlePacket=serde_json::from_value(r["committed_outcome"]["result"]["Ok"].clone())?;
            packet.reopen(&selection.route)?;
            let prepared=value(Path::new(&a[3]))?;
            let revision=required(&prepared,"source_revision_ref")?;
            let parser=required(&prepared,"parser_run_ref")?;
            let html=fs::read(&a[4])?;
            let ledger=local_ledger(&db,root,c,g,&packet,&html,revision,parser,&a[5])?;
            let op=required(&r,"operation_ref")?;
            let checkpoint=json!({"schema":"slr.candidate-campaign-step.v1","consumer_ref":c,"campaign_ref":g,
                "operation_ref":op,"acquisition_operation_ref":op,"expected_sequence":seq,"expected_head_ref":head,
                "active_route":selection.route,"selection_ref":pin["selection_ref"],
                "source_revision_ref":revision,"parser_run_ref":parser});
            let receipt=publish_indexed_article_source_report(&db,&packet,&html,revision,parser,c,&a[5],&ledger,&checkpoint)?;
            emit(receipt)
        }
        _=>Err("unknown native lifecycle operation".into()),
    }
}
