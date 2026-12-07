//! Guarded native-only acquisition and publication. Exact provider records
//! reopen through the original adopted manifest or its checked PG continuation.
//! No local campaign/ledger restoration; no semantic authority promotion.
use super::*;
use sensiblaw_pg_source_store::{DatabaseConfig,reserve_native_candidate_acquisition,
    record_native_candidate_acquisition,reopen_native_candidate_acquisition,
    read_native_candidate_provider_records,record_native_candidate_provider_record,
    reopen_native_candidate_campaign_step,reopen_native_source_candidate_delta};

// Exact bounded inverse of the original sealed archival file format.
// No local legacy directory, network provider or fabricated receipt.
fn archived_active_file(db:&DatabaseConfig,c:&str,g:&str,route:&str,name:&str)->Res<Vec<u8>>{
    let path=format!("articles/{}/{}",sha(route.as_bytes()),name);
    let read=|key:Value|->Res<Vec<u8>>{
        Ok(sensiblaw_pg_source_store::read_native_candidate_adopted_record(db,c,g,"artifact",&serde_json::to_string(&key)?)?
            .ok_or_else(||format!("missing sealed active artifact {path}"))?)
    };
    let m:Value=serde_json::from_slice(&read(json!([path,"file"]))?)?;
    let size=m["byte_count"].as_u64().ok_or("missing archive size")?;
    let chunks=m["chunk_count"].as_u64().ok_or("missing archive chunks")?;
    let chunk_size=8*1024*1024u64;
    if m["relative_path"]!=path||m["chunk_size"]!=chunk_size||size==0
        ||size>sensiblaw_pg_source_store::IMPORT_MAX_BYTES as u64||chunks!=(size+chunk_size-1)/chunk_size{
        return Err("invalid sealed active artifact geometry".into());
    }
    let mut raw=Vec::with_capacity(size as usize);
    for i in 0..chunks{
        let bytes=read(json!([path,"chunk",i]))?;
        if bytes.len() as u64!=(size-i*chunk_size).min(chunk_size){return Err("archive chunk size mismatch".into());}
        raw.extend(bytes);
    }
    if sha(&raw)!=required(&m,"sha256")?{return Err("archive file digest mismatch".into());}
    Ok(raw)
}
fn historical_selection(bytes:&[u8])->Res<bool>{
    let v:Value=serde_json::from_slice(bytes)?;
    Ok(v["historical_continuation"].is_object())
}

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
    records:&BTreeMap<String,Vec<u8>>,kind:&str,key:&K,refs:&mut BTreeMap<(String,String),String>)->Res<Option<V>>{
    let k=serde_json::to_string(key)?;
    if let Some(bytes)=records.get(&k){
        let (actual,v):(K,V)=serde_json::from_slice(bytes)?;
        if &actual!=key{return Err("foreign keyed provider record".into());}
        refs.insert((kind.into(),k),sha(bytes));
        Ok(Some(v))
    }else{Ok(None)}
}
struct SourceLedger{
    ledger:MentionLedger,keys:BTreeSet<SearchKey>,qids:BTreeSet<String>,
    refs:BTreeMap<(String,String),String>,
}
fn source_ledger(db:&DatabaseConfig,c:&str,g:&str,packet:&ArticlePacket,html:&[u8],
    revision:&str,parser:&str,language:&str)->Res<SourceLedger>{
    let panel=load_article_mentions(db,packet,html,revision,parser,c)?;
    let mut keys=BTreeSet::new();
    for d in panel["demands"].as_array().ok_or("missing original demands")?{
        if d["page_search_candidate"]==true{
            keys.insert(SearchKey{literal:required(d,"candidate_search_literal")?.into(),language:language.into()});
        }
    }
    let mut ledger=MentionLedger::default();let mut qids=BTreeSet::new();let mut refs=BTreeMap::new();
    if let Some(qid)=reopen_discovery_page_subject(&packet.receipt,&packet.discovery)?{qids.insert(qid);}
    let search_keys=keys.iter().map(serde_json::to_string).collect::<Result<Vec<_>,_>>()?;
    let searches=read_native_candidate_provider_records(db,c,g,"search",&search_keys)?;
    for key in &keys{
        let v:Option<Result<MentionSearch,String>>=record(&searches,"search",key,&mut refs)?;
        if let Some(v)=v{
            if let Ok(search)=&v{
                for (page,_) in search.checked_pages(key)?{
                    for hit in page["candidates"].as_array().ok_or("missing checked hits")?{
                        qids.insert(required(hit,"qid_candidate")?.to_owned());
                    }
                }
            }
            ledger.searches.insert(key.clone(),v);
        }
    }
    let entity_keys=qids.iter().map(serde_json::to_string).collect::<Result<Vec<_>,_>>()?;
    let entities=read_native_candidate_provider_records(db,c,g,"entity",&entity_keys)?;
    for qid in &qids{
        let v:Option<Result<EntityCheckpoint,String>>=record(&entities,"entity",qid,&mut refs)?;
        if let Some(v)=v{ledger.entities.insert(qid.clone(),v.map(AcquiredEntityRdf::from));}
    }
    Ok(SourceLedger{ledger,keys,qids,refs})
}
pub(super) fn exact_compatible_entity(qid:&str,revision:u64,candidates:Vec<Vec<u8>>)->Res<Option<Vec<u8>>>{
    let mut selected:Option<Vec<u8>>=None;
    for bytes in candidates{
        let (actual,result):(String,Result<EntityCheckpoint,String>)=serde_json::from_slice(&bytes)?;
        if actual!=qid{return Err("foreign compatible entity key".into());}
        let Ok(checkpoint)=result else{continue;};
        if checkpoint.revision_id!=revision{continue;}
        let original=AcquiredEntityRdf::from(checkpoint);
        let reopened=sensiblaw_wikimedia_candidate_provider::entity_revision_receipt_from_rdf(qid,revision,original.rdf_bytes.clone())?;
        if reopened!=original{return Err("compatible entity receipt mismatch".into());}
        if let Some(old)=&selected{
            let (_,prior):(String,Result<EntityCheckpoint,String>)=serde_json::from_slice(old)?;
            if prior.ok().map(AcquiredEntityRdf::from).as_ref()!=Some(&original){
                return Err("conflicting compatible exact entity payloads; hold".into());
            }
        }else{selected=Some(bytes);}
    }
    Ok(selected)
}
fn retryable_retrieval(e:&sensiblaw_wikimedia_candidate_provider::ProviderError)->bool{
    e.network_is_retryable()||matches!(e,sensiblaw_wikimedia_candidate_provider::ProviderError::Io(_))
        ||matches!(e.network_status_code(),Some(408|429|500))
}
// Exact direct event incidence from the original live formal frontier,
// not rank, a lexical heuristic, or a proof of sufficient coverage.
/// Original source inverse, shared by explicit representation and the existing runner.
fn ensure_indexed_representation(db:&DatabaseConfig,c:&str,g:&str,active:&Value)->Res<Value>{
            let op=required(&active,"operation_ref")?;
            if let Some(mut r)=sensiblaw_pg_source_store::inspect_native_source_representation(db,c,g,op)?{
                r["registered_source_work"]=sensiblaw_pg_source_store::nominate_native_represented_source_work(db,c,g,op)?;
                return Ok(r);
            }
            let pin=sensiblaw_pg_source_store::inspect_unfinished_native_candidate_acquisition(db,c,g)?
                .ok_or("missing active source acquisition")?;
            if pin["operation_ref"]!=op{return Err("active source changed".into());}
            let bytes:Vec<u8>=serde_json::from_value(pin["selection_bytes"].clone())?;
            let r=reopen_native_candidate_acquisition(db,c,g,pin["expected_sequence"].as_i64().ok_or("missing sequence")?,
                required(&pin,"expected_head_ref")?,&bytes)?;
            let packet:ArticlePacket=serde_json::from_value(r["committed_outcome"]["result"]["Ok"].clone())?;
            let (_,html)=sensiblaw_pg_source_store::read_native_acquisition_render(db,c,g,op)?.ok_or("missing retained render")?;
            let b=&active["binding"];
            Ok(publish_indexed_source_representation(db,&packet,&html,required(b,"source_revision_ref")?,
                required(b,"parser_run_ref")?,c,g,op,b)?)
}
fn focused_search_plan(db:&DatabaseConfig,c:&str,g:&str,active:&Value)->Res<Value>{
    let op=required(active,"operation_ref")?;let binding=&active["binding"];
    let revision=required(binding,"source_revision_ref")?;let parser=required(binding,"parser_run_ref")?;
    let representation=sensiblaw_pg_source_store::inspect_native_source_representation(db,c,g,op)?
        .ok_or("publish source-local representation before deriving focused acquisition")?;
    let delta=reopen_native_source_candidate_delta(db,c,required(&representation,"delta_ref")?)?;
    let associations:Vec<Association>=serde_json::from_value(delta["delta"]["associations"].clone())?;
    let graph=GapWorldGraph::from_associations(associations.clone()).map_err(|e|format!("{e:?}"))?;
    let formal=sensiblaw_pg_source_store::inspect_consumer_formal_frontier(db,c)?;
    let witness=sensiblaw_proof_search_loop::gap_world_routes::bind_live_formal_event_dependencies(&graph,c,&formal)
        .map_err(|e|format!("{e:?}"))?;
    let mut event_residuals=BTreeMap::<String,BTreeSet<String>>::new();
    for b in witness["bindings"].as_array().ok_or("missing formal event bindings")?{
        if b["source_revision_ref"]==revision{
            event_residuals.entry(required(b,"event_coordinate")?.into()).or_default().insert(required(b,"residual_ref")?.into());
        }
    }
    let panel=sensiblaw_pg_source_store::inspect_original_source_page_demands(db,revision,parser,c)?;
    if sha(&serde_json::to_vec(&panel)?)!=representation["coverage"]["mention_inventory_sha256"].as_str().ok_or("missing retained mention digest")?{
        return Err("original mention inventory changed; focus held".into());
    }
    let mut by_id=BTreeMap::new();
    for d in panel["demands"].as_array().ok_or("missing original demands")?{
        if by_id.insert(required(d,"demand_ref")?,d).is_some(){return Err("duplicate mention demand".into());}
    }
    let language=required(binding,"language")?;
    let mut focus=BTreeMap::<String,BTreeSet<(String,String,String)>>::new();
    for a in &associations{
        if a.observation.relation_ref!="candidate:participant-name-incidence"||a.left.kind!=NodeKind::Event||a.right.kind!=NodeKind::Mention{continue;}
        let Some(rs)=event_residuals.get(&a.left.coordinate()) else{continue;};
        let d=by_id.get(a.right.reference.as_str()).ok_or("missing original mention witness")?;
        if d["page_search_candidate"]!=true{continue;}
        let key=serde_json::to_string(&SearchKey{literal:required(d,"candidate_search_literal")?.into(),language:language.into()})?;
        for residual in rs{
            focus.entry(key.clone()).or_default().insert((residual.clone(),a.right.reference.clone(),a.observation.request_ref.clone()));
        }
    }
    let mut session=sensiblaw_pg_source_store::NativeProviderWorksetSession::open(db,c,g,op,binding)?;
    let seed=session.exact_seed_search_keys()?.into_iter().collect::<BTreeSet<_>>();
    if focus.keys().any(|k|!seed.contains(k)){return Err("focused acquisition outside original seed".into());}
    let h9_keys=session.h9_discovery_focus()?;
    let formal_keys=focus.keys().cloned().collect::<Vec<_>>();
    let keys=formal_keys.iter().cloned().chain(h9_keys.iter().cloned()).collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>();
    if keys.iter().any(|k|!seed.contains(k)){return Err("H9 focus outside original seed".into());}
    let pending=session.pending_focused_search_keys(&keys)?;
    let mut retained=Vec::new();
    for (key,w) in focus{
        retained.push(json!({"key":key,"witnesses":w.into_iter().map(|(r,d,a)|json!({"residual_ref":r,"mention_demand_ref":d,"association_ref":a})).collect::<Vec<_>>()}));
    }
    Ok(json!({"schema":"slr.formal-event-acquisition-focus.v1","consumer_ref":c,"campaign_ref":g,"operation_ref":op,
        "delta_ref":representation["delta_ref"],"binding":binding,"focused_keys":keys,"pending_focused_keys":pending,
        "witnesses":retained,"h9_discovery_keys":h9_keys,"formal_provider_focused_keys":formal_keys,"original_search_keys":seed.len(),"unfocused_search_keys":seed.len()-keys.len(),
        "formal_event_bindings":witness,"formal_frontier_complete":false,"acquisition_sufficiency_paid":false,
        "deferred_not_completed":true,"candidate_only":true,"proof_payment_created":false}))
}

fn focused_terminal_entities(key:&str,bytes:&[u8])->Res<BTreeSet<String>>{
    focused_search_entities(key,bytes,true)
}
fn focused_search_entities(key:&str,bytes:&[u8],require_terminal:bool)->Res<BTreeSet<String>>{
    let expected:SearchKey=serde_json::from_str(key)?;
    let (actual,result):(SearchKey,Result<MentionSearch,String>)=serde_json::from_slice(bytes)?;
    if actual!=expected{return Err("foreign focused search record".into());}
    let mut entities=BTreeSet::new();
    if let Ok(search)=result{
        if require_terminal&&search.needs_page(){return Err("completed focused search still has pending page".into());}
        for (page,_) in search.checked_pages(&expected)?{
            for hit in page["candidates"].as_array().ok_or("missing focused hits")?{
                entities.insert(serde_json::to_string(required(hit,"qid_candidate")?)?);
            }
        }
    }
    Ok(entities)
}
fn stream_retrieval(pg_stream:&mut sensiblaw_pg_source_store::NativeProviderWorksetSession<'_>,
    mut progress:Value,max_steps:usize,max_seconds:u64,started:std::time::Instant,
    focus:Option<&[String]>)->Res<Value>{
            let session=sensiblaw_wikimedia_candidate_provider::WikimediaRetrievalSession::new();
            let mut steps=0usize;let mut calls=0usize;let mut cache=0usize;
            let mut success=0usize;let mut failures=0usize;let mut partial=0usize;
            let mut held:Option<String>=None;
            let mut revision_coordinates=BTreeMap::<String,u64>::new();
            let mut revision_batch_requests=0usize;let mut revision_batch_coordinates=0usize;
            let mut compatible_entity_reuses=0usize;let mut public_entity_reuses=0usize;let mut batch_disabled=false;
            let mut focused_entities=BTreeSet::new();
            if let Some(keys)=focus{
                for (key,bytes) in pg_stream.completed_focused_searches(keys)?{
                    focused_entities.extend(focused_terminal_entities(&key,&bytes)?);
                }
            }
            let initial_done=progress["completed_keys"].as_u64().ok_or("missing completed key count")?;
            // Every operation retains the original CAS and key checkpoint.
            // No DB transaction is held during HTTP. Reserve two request
            // timeouts plus checkpoint margin before starting more work.
            while progress["source_retrieval_exhausted"]!=true && steps<max_steps{
            if started.elapsed().as_secs().saturating_add(30)>max_seconds{break;}
            let focused_next=if let Some(keys)=focus{
                if let Some(key)=pg_stream.pending_focused_search_keys(keys)?.into_iter().next(){
                    Some(("search",key))
                }else{
                    let entities=focused_entities.iter().cloned().collect::<Vec<_>>();
                    pg_stream.pending_focused_keys("entity",&entities)?.into_iter().next().map(|key|("entity",key))
                }
            }else{None};
            if focus.is_some()&&focused_next.is_none(){break;}
            let (kind,key)=if let Some((kind,key))=&focused_next{(*kind,key.as_str())}
                else{(required(&progress["next"],"kind")?,required(&progress["next"],"key")?)};
            // Explicit registered dispatch owns historical acquisition.
            if kind=="entity"&&serde_json::from_str::<Value>(key)?.is_array(){
                held=Some("exact revision requires registered JMD dispatch".into());break;
            }
            let prior=pg_stream.read(kind,key)?;
            let prior_sha=prior.as_ref().map(|b|sha(b));
            let mut called=false;
            let mut terminal=true;
            let mut entities=BTreeSet::new();
            let failed:bool;
            let payload=if kind=="search"{
                let key:SearchKey=serde_json::from_str(key)?;
                let mut ledger=MentionLedger::default();
                if let Some(bytes)=&prior{
                    let (actual,result):(SearchKey,Result<MentionSearch,String>)=serde_json::from_slice(bytes)?;
                    if actual!=key{return Err("foreign persisted search key".into());}
                    if let Ok(s)=&result{s.checked_pages(&key)?;}
                    ledger.searches.insert(key.clone(),result);
                }
                if match ledger.searches.get(&key){None=>true,Some(Ok(s))=>s.needs_page(),Some(Err(_))=>false}{
                    if let Some(reason)=ledger.search_stream(key.clone(),&session)?{
                        calls+=1;held=Some(reason);break;
                    }
                    called=true;
                }
                let result=ledger.searches.get(&key).ok_or("missing original search outcome")?;
                failed=match result{Ok(s)=>s.continuation_error.is_some(),Err(_)=>true};
                if let Ok(s)=result{
                    terminal=!s.needs_page();
                    if terminal{
                        for (page,_) in s.checked_pages(&key)?{
                            for hit in page["candidates"].as_array().ok_or("missing checked hits")?{
                                entities.insert(serde_json::to_string(required(hit,"qid_candidate")?)?);
                            }
                        }
                    }else{s.checked_pages(&key)?;}
                }
                if called{serde_json::to_vec(&(&key,result))?}else{prior.clone().ok_or("missing persisted search")?}
            }else if kind=="entity"{
                let qid:String=serde_json::from_str(key)?;
                if let Some(bytes)=&prior{
                    let (actual,result):(String,Result<EntityCheckpoint,String>)=serde_json::from_slice(bytes)?;
                    if actual!=qid{return Err("foreign persisted entity key".into());}
                    failed=result.is_err();
                    bytes.clone()
                }else{
                    // Coordinate batching is a read-ahead optimization only.
                    // Every RDF result still advances its own durable key.
                    if !batch_disabled && !revision_coordinates.contains_key(&qid)
                        && revision_coordinates.is_empty() && max_steps.saturating_sub(steps)>1{
                        let limit=max_steps.saturating_sub(steps).min(
                            sensiblaw_world_expansion_runtime::sprint1_acquisition_machine::MAX_COLD_REMOTE_PHYSICAL_OBJECTS) as i64;
                        let keys=if focus.is_some(){
                            // Never read ahead into unrelated deferred entities.
                            let pending=pg_stream.pending_focused_keys("entity",&focused_entities.iter().cloned().collect::<Vec<_>>())?;
                            let mut missing=Vec::new();
                            for k in pending.into_iter().take(limit as usize){
                                if pg_stream.read("entity",&k)?.is_none(){missing.push(k);}
                            }
                            missing
                        }else{pg_stream.missing_entity_keys(limit)?};
                        let qids=keys.iter().map(|k|serde_json::from_str::<Value>(k)).collect::<Result<Vec<_>,_>>()?
                            .into_iter().filter_map(|v|v.as_str().map(str::to_owned)).collect::<Vec<_>>();
                        if qids.len()>1 && qids.contains(&qid){
                            revision_batch_requests+=1;
                            match session.latest_revisions(&qids){
                                Ok(map)=>{revision_batch_coordinates+=map.len();revision_coordinates=map;},
                                Err(e) if retryable_retrieval(&e)=>{
                                    held=Some(format!("{}; retry_after_seconds={:?}",e,e.network_retry_after_seconds()));break;
                                },
                                Err(_)=>{batch_disabled=true;}
                            }
                        }
                    }
                    let coordinate=match revision_coordinates.remove(&qid){
                        Some(rev)=>Ok(rev),
                        None=>session.latest_revision(&qid)
                    };
                    let result=match coordinate{
                        Ok(rev)=>{
                            if let Some(bytes)=exact_compatible_entity(&qid,rev,pg_stream.compatible_entity_candidates(key)?)?{
                                compatible_entity_reuses+=1;
                                let (_,r):(String,Result<EntityCheckpoint,String>)=serde_json::from_slice(&bytes)?;
                                r
                            }else{
                                use sensiblaw_pg_source_store::{PublicWikidataProduct,PublicWikidataRepresentation};
                                let product=pg_stream.public_wikidata_product(PublicWikidataRepresentation::RdfWire,&qid,rev,||{
                                    let v=session.entity_at_revision(&qid,rev)?;
                                    let r:Result<EntityCheckpoint,String>=Ok(v.into());
                                    serde_json::to_vec(&(&qid,r)).map_err(|e|sensiblaw_wikimedia_candidate_provider::ProviderError::InvalidInput(e.to_string()))
                                })?;
                                let wire=match product{
                                    PublicWikidataProduct::Busy=>{held=Some("held_public_exact_product_in_flight".into());break;},
                                    PublicWikidataProduct::Reused(b)=>{public_entity_reuses+=1;b},
                                    PublicWikidataProduct::Acquired(b)=>{called=true;b},
                                    PublicWikidataProduct::ProviderError(e) if retryable_retrieval(&e)=>{
                                        calls+=1;held=Some(format!("{}; retry_after_seconds={:?}",e,e.network_retry_after_seconds()));break;
                                    },
                                    PublicWikidataProduct::ProviderError(e)=>{
                                        called=true;serde_json::to_vec(&(&qid,Err::<EntityCheckpoint,String>(e.to_string())))?
                                    }
                                };
                                let (actual,r):(String,Result<EntityCheckpoint,String>)=serde_json::from_slice(&wire)?;
                                if actual!=qid{return Err("foreign shared public entity key".into());}
                                if r.is_ok()&&exact_compatible_entity(&qid,rev,vec![wire.clone()])?.is_none(){
                                    return Err("foreign shared public entity revision".into());}
                                r
                            }
                        },
                        Err(e) if retryable_retrieval(&e)=>{
                            calls+=1;held=Some(format!("{}; retry_after_seconds={:?}",e,e.network_retry_after_seconds()));break;
                        },
                        Err(e)=>{called=true;Err(e.to_string())}
                    };
                    failed=result.is_err();
                    serde_json::to_vec(&(&qid,&result))?
                }
            }else{return Err("foreign retrieval key kind".into());};
            if called || prior.is_none(){
                pg_stream.record(kind,key,prior_sha.as_deref(),&payload)?;
            }
            if called{calls+=1;}else{cache+=1;}
            if terminal{
                if failed{failures+=1;}else{success+=1;}
                pg_stream.complete(kind,key,&sha(&payload),
                    &entities.iter().cloned().collect::<Vec<_>>())?;
                if focus.is_some()&&kind=="search"{focused_entities.extend(entities);}
            }
            else{partial+=1;}
            let processed_kind=kind.to_owned();let processed_key=key.to_owned();
            progress=pg_stream.inspect()?.ok_or("lost retrieval workset")?;
            steps+=1;
            progress["processed_kind"]=json!(processed_kind);progress["processed_key"]=json!(processed_key);
            progress["terminal_key"]=json!(terminal);
            eprintln!("[slr-stage-metrics] retrieval steps={} completed={} remaining={} provider_operations={} cache_steps={} failures={} partial_pages={}",
                steps,progress["completed_keys"],progress["remaining_known_keys"],calls,cache,failures,partial);
            }
            let elapsed=started.elapsed().as_secs_f64();
            let advanced=progress["completed_keys"].as_u64().ok_or("missing completed count")?.saturating_sub(initial_done);
            let rate=if elapsed>0.0&&advanced>0{Some(advanced as f64/elapsed)}else{None};
            progress["provider_called"]=json!(session.request_dispatches()>0);
            progress["stream"]=json!({"steps":steps,"provider_operations":calls,"cache_steps":cache,
                "successful_terminal_steps":success,"failed_terminal_steps":failures,"partial_page_steps":partial,
                "completed_delta":advanced,"elapsed_seconds":elapsed,"keys_per_second":rate,
                "eta_known_keys_seconds":rate.and_then(|v|progress["remaining_known_keys"].as_f64().map(|n|n/v)),
                "held_retryable_provider":held,"request_dispatches":session.request_dispatches(),
                "revision_batch_requests":revision_batch_requests,"revision_batch_coordinates":revision_batch_coordinates,
                "compatible_same_consumer_entity_reuses":compatible_entity_reuses,"compatible_public_entity_reuses":public_entity_reuses,"unused_batch_coordinates":revision_coordinates.len(),
                "exact_http_request_count_measured":false,
                "coverage_reduced":false,"checkpoint_per_key":true,"reused_pg_connection":true});

    if let Some(keys)=focus{
        let pending=pg_stream.pending_focused_search_keys(keys)?.len();
        progress["focused_search_remaining"]=json!(pending);
        progress["focused_search_exhausted"]=json!(pending==0);
        let entities=focused_entities.into_iter().collect::<Vec<_>>();
        let entity_pending=pg_stream.pending_focused_keys("entity",&entities)?.len();
        progress["focused_entity_keys"]=json!(entities.len());
        progress["focused_entity_remaining"]=json!(entity_pending);
        progress["entity_followup_required"]=json!(pending>0||entity_pending>0);
        progress["focused_frontier_exhausted"]=json!(pending==0&&entity_pending==0);
        progress["focused_acquisition_sufficiency_paid"]=json!(false);
        progress["outside_focus_deferred_not_completed"]=json!(true);
    }
    Ok(progress)
}

pub(super) fn run(root:&Path,a:&[String])->Res<()>{
    match a[1].as_str(){
        "mp-migrate-indexed"=>{
            if a.len()!=4||a[3]!="--commit"{return Err("mp-migrate-indexed CONSUMER --commit".into());}
            let db=load_database_config(None)?;
            emit(sensiblaw_pg_source_store::migrate_native_batch_moment_index(&db,&a[2])?)
        }
        "mp-panel-indexed"=>{
            if a.len()!=5||a[4]!="--commit"{return Err("mp-panel-indexed CONSUMER DELTA_REF --commit".into());}
            let db=load_database_config(None)?;
            emit(sensiblaw_pg_source_store::materialize_native_candidate_delta_panel(&db,&a[2],&a[3],
                &sensiblaw_proof_search_loop::world_observation::source_report_batch_feature_row)?)
        }
        "mp-catchup-indexed"=>{
            if a.len()!=5||a[4]!="--commit"{return Err("mp-catchup-indexed CONSUMER CAMPAIGN --commit".into());}
            let db=load_database_config(None)?;
            let Some(target)=sensiblaw_pg_source_store::next_indexed_mp_catchup_delta(&db,&a[2],&a[3])? else{
                return emit(json!({"status":"sealed_mp_catchup_exhausted","scope":"published_sealed_native_deltas_only",
                    "adopted_archival_source_coverage_paid":false,"whole_campaign_mp_coverage_paid":false,
                    "global_frontier_complete":false,"candidate_only":true}));};
            let op=required(&target,"operation_ref")?;
            let result=sensiblaw_pg_source_store::materialize_native_candidate_delta_panel_if_needed(&db,&a[2],required(&target,"delta_ref")?,
                &sensiblaw_proof_search_loop::world_observation::source_report_batch_feature_row)?;
            emit(json!({"schema":"slr.indexed-mp-catchup-step.v1","operation_ref":op,"result":result,
                "whole_campaign_mp_coverage_paid":false,"global_frontier_complete":false,"candidate_only":true}))
        }
        "mp-audit-source-features-indexed"=>{
            if a.len()!=5{return Err("mp-audit-source-features-indexed CONSUMER SOURCE_REVISION PARSER".into());}
            let db=load_database_config(None)?;
            emit(sensiblaw_pg_source_store::audit_native_registered_source_mp_features(&db,&a[2],&a[3],&a[4],
                &sensiblaw_proof_search_loop::world_observation::source_report_batch_feature_row)?)
        }
        "mp-audit-source-indexed"=>{
            if a.len()!=5{return Err("mp-audit-source-indexed CONSUMER SOURCE_REVISION PARSER".into());}
            let db=load_database_config(None)?;
            emit(sensiblaw_pg_source_store::inspect_native_mp_source_coverage(&db,&a[2],&a[3],&a[4])?)
        }
        "mp-source-panel-indexed"=>{
            if a.len()!=6||a[5]!="--commit"{return Err("mp-source-panel-indexed CONSUMER SOURCE_REVISION PARSER --commit".into());}
            let db=load_database_config(None)?;
            emit(sensiblaw_pg_source_store::materialize_native_registered_source_panel(&db,&a[2],&a[3],&a[4],
                &sensiblaw_proof_search_loop::world_observation::source_report_batch_feature_row)?)
        }
        "inspect-native-authority-debt"=>{
            if a.len()!=4{return Err("inspect-native-authority-debt CONSUMER DEMAND_ID".into());}
            let db=load_database_config(None)?;
            emit(sensiblaw_pg_source_store::inspect_native_authority_debt(&db,&a[2],a[3].parse()?)?)
        }
        "revalidate-registered-query-licence"=>{
            if a.len()!=5||a[4]!="--commit"{return Err("revalidate-registered-query-licence CONSUMER LICENCE_REF --commit".into());}
            let db=load_database_config(None)?;
            emit(sensiblaw_pg_source_store::revalidate_recursive_query_licence(&db,&a[2],&a[3],
                &sensiblaw_proof_search_loop::incremental_envelope::recompose_native_identity_projection)?)
        }
        "inspect-joint-registered-frontier"=>{
            if a.len()!=5{return Err("inspect-joint-registered-frontier ARTICLE_CONSUMER CAMPAIGN BOOK_CONSUMER".into());}
            let db=load_database_config(None)?;
            emit(sensiblaw_pg_source_store::inspect_joint_registered_frontier(&db,&a[2],&a[3],&a[4])?)
        }
        "mp-audit-indexed"=>{
            if a.len()!=3{return Err("mp-audit-indexed CONSUMER".into());}
            let db=load_database_config(None)?;
            emit(sensiblaw_pg_source_store::inspect_native_indexed_batch_moments(&db,&a[2],
                &sensiblaw_proof_search_loop::world_observation::source_mp_incremental_diagnostic)?)
        }
        "mp-indexed"=>{
            if a.len()!=5||a[4]!="--commit"{return Err("mp-indexed CONSUMER DELTA_REF --commit".into());}
            let db=load_database_config(None)?;
            let receipt=sensiblaw_pg_source_store::materialize_native_candidate_delta_moments(&db,&a[2],&a[3],
                &sensiblaw_proof_search_loop::world_observation::source_report_batch_feature_row,
                &sensiblaw_proof_search_loop::world_observation::source_mp_incremental_diagnostic,
                std::env::var("SLR_NATIVE_MP_VERIFY_FULL").as_deref()==Ok("1"))?;
            emit(receipt)
        }
        "inspect-indexed"=>{
            if a.len()!=4{return Err("inspect-indexed CONSUMER CAMPAIGN".into());}
            let db=load_database_config(None)?;
            emit(sensiblaw_pg_source_store::read_native_candidate_route_workset(&db,&a[2],&a[3],1)?)
        }
        "inspect-indexed-pg"=>{
            if a.len()!=2{return Err("inspect-indexed-pg".into());}
            let db=load_database_config(None)?;
            emit(sensiblaw_pg_source_store::inspect_native_indexed_pg_preflight(&db)?)
        }
        "inspect-indexed-parser"=>{
            if a.len()!=6{return Err("inspect-indexed-parser CONSUMER CAMPAIGN SOURCE_REVISION PARSER_RUN".into());}
            let db=load_database_config(None)?;
            emit(sensiblaw_pg_source_store::inspect_native_campaign_parser_membership(&db,&a[2],&a[3],&a[4],&a[5])?)
        }
        "recover-indexed"=>{
            if a.len()!=4{return Err("recover-indexed CONSUMER CAMPAIGN".into());}
            let db=load_database_config(None)?;
            let Some(mut p)=sensiblaw_pg_source_store::inspect_unfinished_native_candidate_acquisition(&db,&a[2],&a[3])? else{
                return emit(json!({"unfinished":false,"candidate_only":true}));};
            let bytes:Vec<u8>=serde_json::from_value(p.as_object_mut().ok_or("invalid recovery")?.remove("selection_bytes").ok_or("missing selection bytes")?)?;
            let id=required(&p,"selection_ref")?;
            if sha(&bytes)!=id{return Err("recovered selection digest mismatch".into());}
            let dir=root.join("route-selections");fs::create_dir_all(&dir)?;
            let path=dir.join(format!("{id}.json"));
            if path.exists(){if fs::read(&path)?!=bytes{return Err("local original selection conflict".into());}}
            else{write_atomic(&path,&bytes)?;}
            let dir=root.join("acquisition-pins");fs::create_dir_all(&dir)?;
            let bytes=serde_json::to_vec(&p)?;let path=dir.join(format!("{}.json",sha(&bytes)));
            if !path.exists(){write_atomic(&path,&bytes)?;}
            emit(json!({"pin":path,"unfinished":true,"provider_called":false,"candidate_only":true}))
        }
        "seed-indexed"|"bounds-indexed"=>{
            let seed=a[1]=="seed-indexed";
            if !(if seed{a.len()==7&&a[6]=="--commit"}else{a.len()==9&&a[8]=="--commit"}){
                return Err("seed-indexed CONSUMER CAMPAIGN EPOCH URL --commit | bounds-indexed CONSUMER CAMPAIGN EPOCH DEPTH ATTEMPTS HOPS --commit".into());
            }
            let db=load_database_config(None)?;
            let epoch:i64=a[4].parse()?;
            let bounds=if seed{None}else{Some(serde_json::to_value(Bounds{article_depth:a[5].parse()?,
                max_attempts:a[6].parse()?,graph_hops:a[7].parse()?})?)};
            emit(sensiblaw_pg_source_store::extend_native_candidate_scope(&db,&a[2],&a[3],epoch,
                bounds.as_ref(),if seed{Some(a[5].as_str())}else{None})?)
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
            let acquired=result.is_ok();
            let outcome=json!({"schema":"slr.native-candidate-acquisition-outcome.v1","route":selection.route,
                "selection_ref":pin["selection_ref"],"result":result,"candidate_only":true,"proof_payment_created":false});
            let receipt=record_native_candidate_acquisition(&db,c,g,op,fence,&outcome)?;
            emit(json!({"acquisition":receipt,"provider_called":r["provider_call_required"],"route":selection.route,
                "legacy_mirror_advanced":false,"acquired":acquired,"candidate_only":true}))
        }
        "render-indexed"=>{
            if a.len()!=5||!matches!(a[4].as_str(),"--acquire"|"--reopen"){return Err("render-indexed PIN_JSON OUTPUT_DIR --acquire|--reopen".into());}
            let reopen_only=a[4]=="--reopen";
            let (pin,bytes,selection)=pinned(root,Path::new(&a[2]))?;
            let db=load_database_config(None)?;
            let c=required(&pin,"consumer_ref")?;let g=required(&pin,"campaign_ref")?;
            let r=reopen_native_candidate_acquisition(&db,c,g,
                pin["expected_sequence"].as_i64().ok_or("missing predecessor")?,
                required(&pin,"expected_head_ref")?,&bytes)?;
            let op=required(&r,"operation_ref")?;
            if !r["published_step_ref"].is_null(){
                let step=reopen_native_candidate_campaign_step(&db,c,g,op)?;
                if step["step_ref"]!=r["published_step_ref"]{return Err("foreign published operation".into());}
                return emit(json!({"published":true,"step":step,"candidate_only":true}));
            }
            let outcome:Result<ArticlePacket,String>=serde_json::from_value(r["committed_outcome"]["result"].clone())?;
            let packet=match outcome{Ok(p)=>p,Err(error)=>return emit(json!({
                "acquisition_failed":true,"operation_ref":op,"error":error,"candidate_only":true}))};
            packet.reopen(&selection.route)?;
            let dir=Path::new(&a[3]);fs::create_dir_all(dir)?;
            let html_path=dir.join("render.html");let receipt_path=dir.join("render-receipt.json");
            let historical=historical_selection(&bytes)?;
            let retained=sensiblaw_pg_source_store::read_native_acquisition_render(&db,c,g,op)?;
            let had_retained=retained.is_some();
            let (receipt,html,called)=match retained{
                Some((receipt,html))=>(receipt,html,false),
                None=>{
                    if reopen_only{return Err("no canonical PG rendering to reopen; migration or acquisition held".into());}
                    if historical{
                        // Migration is explicit through the existing --acquire
                        // authority; it never calls the provider for this route.
                        let html=archived_active_file(&db,c,g,&selection.route,"render.html")?;
                        let receipt:Value=serde_json::from_slice(&archived_active_file(&db,c,g,&selection.route,"render-receipt.json")?)?;
                        let chart=article_chart(&packet,&html)?;
                        for (k,v) in chart.projection.as_object().ok_or("invalid rendering projection")?{
                            if receipt.get(k)!=Some(v){return Err("historical rendering projection mismatch".into());}
                        }
                        sensiblaw_pg_source_store::record_native_acquisition_render(&db,c,g,op,&receipt,&html)?;
                        (receipt,html,false)
                    }else{
                    if receipt_path.exists()||html_path.exists(){
                        return Err("unadopted legacy render cache; explicit migration required".into());
                    }
                    let (receipt,html,_)=fetch_selected_article_rendering(&selection.route,&packet.receipt)?;
                    article_chart(&packet,&html)?;
                    sensiblaw_pg_source_store::record_native_acquisition_render(&db,c,g,op,&receipt,&html)?;
                    (receipt,html,true)
                    }
                }
            };
            let chart=article_chart(&packet,&html)?;
            // Independently rederive every projection coordinate from the
            // original packet and bytes; transport fields are extra provenance.
            for (k,v) in chart.projection.as_object().ok_or("invalid rendering projection")?{
                if receipt.get(k)!=Some(v){return Err("retained rendering projection mismatch".into());}
            }
            let cached_receipt=json!({"operation_ref":op,"selection_ref":pin["selection_ref"],
                "html_sha256":sha(&html),"original_render_receipt":receipt});
            // Local files are disposable projections of the PG product.
            if fs::read(&html_path).ok().as_deref()!=Some(html.as_slice()){write_atomic(&html_path,&html)?;}
            let rb=serde_json::to_vec(&cached_receipt)?;
            if fs::read(&receipt_path).ok().as_deref()!=Some(rb.as_slice()){write_atomic(&receipt_path,&rb)?;}
            emit(json!({"render_ready":true,"operation_ref":op,"html_sha256":sha(&html),
                "html":html_path,"projection":chart.projection,"provider_called":called,"render_provider_called":called,
                "pg_render_reopened":had_retained,"historical_render_adopted":historical&&!had_retained,"historical_continuation":historical,"candidate_only":true}))
        }
        "prepare-indexed"=>{
            if a.len()!=9||a[8]!="--commit"{return Err("prepare-indexed PIN_JSON RENDER_HTML PARSER VERSION MODEL CONFIG --commit".into());}
            let (pin,bytes,selection)=pinned(root,Path::new(&a[2]))?;
            let db=load_database_config(None)?;
            let r=reopen_native_candidate_acquisition(&db,required(&pin,"consumer_ref")?,required(&pin,"campaign_ref")?,
                pin["expected_sequence"].as_i64().ok_or("missing predecessor")?,required(&pin,"expected_head_ref")?,&bytes)?;
            if !r["published_step_ref"].is_null(){return Err("source already published".into());}
            let packet:ArticlePacket=serde_json::from_value(r["committed_outcome"]["result"]["Ok"].clone())?;
            packet.reopen(&selection.route)?;
            let html=fs::read(&a[3])?;
            let (_,retained)=sensiblaw_pg_source_store::read_native_acquisition_render(&db,
                required(&pin,"consumer_ref")?,required(&pin,"campaign_ref")?,required(&r,"operation_ref")?)?
                .ok_or("missing PG rendering product")?;
            if retained!=html{return Err("foreign prepared rendering bytes".into());}
            let historical=historical_selection(&bytes)?;
            let identity=json!({"parser":a[4],"version":a[5],"model":a[6],"config":a[7]});
            let mut prepared=if historical{
                let c=required(&pin,"consumer_ref")?;let g=required(&pin,"campaign_ref")?;
                let p:Value=serde_json::from_slice(&archived_active_file(&db,c,g,&selection.route,"prepared.json")?)?;
                let chart=article_chart(&packet,&html)?;
                let revision=sensiblaw_pg_source_store::canonical_generic_source_revision_ref(
                    &chart.source_ref,"wikimedia",&chart.acquisition_ref,&sha(chart.canonical_text.as_bytes()),"text/plain");
                if p["projection"]!=chart.projection||p["source_revision_ref"]!=revision
                    ||p["candidate_only"]!=true||p["world_truth_paid"]!=false||p["parser_identity"]!=identity{
                    return Err("historical prepared identity mismatch".into());
                }
                sensiblaw_pg_source_store::verify_retained_parser_preparation(&db,&revision,required(&p,"parser_run_ref")?,
                    &chart.source_ref,&chart.acquisition_ref,&chart.canonical_text,&a[4],&a[5],&a[6],&a[7])?;
                p
            }else{prepare_article_chart(&db,&packet,&html,&a[4],&a[5],&a[6],&a[7],true)?};
            prepared["parser_identity"]=identity;
            prepared["historical_continuation"]=json!(historical);
            prepared["acquisition_operation_ref"]=r["operation_ref"].clone();
            prepared["render_sha256"]=json!(sha(&html));
            emit(prepared)
        }
        "publish-deferred-enrichment"=>{
            if a.len()!=7||a[6]!="--commit"{return Err("publish-deferred-enrichment CONSUMER CAMPAIGN OPERATION MAX_SEARCHES --commit".into());}
            let db=load_database_config(None)?;
            emit(publish_deferred_enrichment(&db,&a[2],&a[3],&a[4],a[5].parse()?)?)
        }
        "dispatch-registered-source-recurrent"=>{
            if !matches!(a.len(),7|8)||a[6]!="--commit"||(a.len()==8&&a[7]!="--acquire"){
                return Err("dispatch-registered-source-recurrent CONSUMER SOURCE_REVISION PARSER CURSOR_JSON --commit [--acquire]".into());}
            let db=load_database_config(None)?;
            emit(dispatch_source_recurrent(root,&db,&a[2],&a[3],&a[4],&a[5],a.len()==8)?)
        }
        "dispatch-indexed-recurrent"|"dispatch-indexed-affected-recurrent"=>{
            if !matches!(a.len(),8|9)||a[7]!="--commit"||(a.len()==9&&a[8]!="--acquire"){
                return Err("dispatch-indexed-recurrent CONSUMER CAMPAIGN GOLDEN_HEAD GOLDEN_ROOT CURSOR_JSON --commit [--acquire]".into());}
            let db=load_database_config(None)?;
            emit(dispatch_recurrent(root,&db,&a[2],&a[3],&a[4],&a[5],&a[6],a.len()==9,a[1]=="dispatch-indexed-affected-recurrent")?)
        }
        "dispatch-indexed-numeric"=>{
            if a.len()!=6||a[5]!="--commit"{return Err("dispatch-indexed-numeric CONSUMER CAMPAIGN OPERATION --commit".into());}
            let db=load_database_config(None)?;
            emit(sensiblaw_pg_source_store::dispatch_indexed_registered_numeric(&db,&a[2],&a[3],&a[4])?)
        }
        "catchup-indexed-registered-work"=>{
            if a.len()!=8||a[7]!="--commit"{return Err("catchup-indexed-registered-work CONSUMER CAMPAIGN OPERATION AFTER_DEMAND LIMIT --commit".into());}
            let db=load_database_config(None)?;
            emit(sensiblaw_pg_source_store::catchup_native_registered_source_work(&db,&a[2],&a[3],&a[4],&a[5],a[6].parse()?)?)
        }
        "nominate-represented-source-work"=>{
            if !matches!(a.len(),6|7)||a.last().map(String::as_str)!=Some("--commit"){
                return Err("nominate-represented-source-work CONSUMER CAMPAIGN OPERATION [DEMAND] --commit".into());}
            let db=load_database_config(None)?;
            if a.len()==7{
                return emit(sensiblaw_pg_source_store::nominate_native_registered_demand(&db,&a[2],&a[3],&a[4],&a[5])?);
            }
            emit(sensiblaw_pg_source_store::nominate_native_represented_source_work(&db,&a[2],&a[3],&a[4])?)
        }
        "advance-indexed-source"=>{
            if a.len()!=6||a[5]!="--commit"{return Err("advance-indexed-source CONSUMER CAMPAIGN OPERATION --commit".into());}
            let db=load_database_config(None)?;
            emit(sensiblaw_pg_source_store::advance_native_represented_source(&db,&a[2],&a[3],&a[4])?)
        }
        "inspect-deferred-discovery"=>{
            if a.len()!=4{return Err("inspect-deferred-discovery CONSUMER CAMPAIGN".into());}
            let db=load_database_config(None)?;
            emit(sensiblaw_pg_source_store::inspect_deferred_provider_worksets(&db,&a[2],&a[3])?)
        }
        "resume-deferred-discovery"=>{
            if a.len()!=8||a[5]!="--acquire"{return Err("resume-deferred-discovery CONSUMER CAMPAIGN OPERATION --acquire MAX_STEPS MAX_SECONDS".into());}
            let started=std::time::Instant::now();
            let steps:usize=a[6].parse()?;let seconds:u64=a[7].parse()?;
            if !(1..=1024).contains(&steps)||!(30..=75).contains(&seconds){return Err("invalid deferred stream bounds".into());}
            let db=load_database_config(None)?;
            let active=sensiblaw_pg_source_store::reopen_provider_workset_binding(&db,&a[2],&a[3],Some(&a[4]))?
                .ok_or("no compatible discovery workset")?;
            let mut pg=sensiblaw_pg_source_store::NativeProviderWorksetSession::open(&db,&a[2],&a[3],&a[4],&active["binding"])?;
            let progress=pg.inspect()?.ok_or("lost deferred workset")?;
            let mut out=stream_retrieval(&mut pg,progress,steps,seconds,started,None)?;
            out["operation_ref"]=json!(&a[4]);out["discovery_publication_paid"]=json!(false);
            emit(out)
        }
        "publish-indexed-active-source"=>{
            if !matches!(a.len(),5|6)||a.last().map(String::as_str)!=Some("--commit"){return Err("publish-indexed-active-source CONSUMER CAMPAIGN [EXPECTED_OPERATION] --commit".into());}
            let db=load_database_config(None)?;let c=&a[2];let g=&a[3];
            let Some(active)=sensiblaw_pg_source_store::reopen_active_provider_workset_binding(&db,c,g)? else{
                return emit(json!({"workset_present":false,"candidate_only":true,"provider_called":false}));
            };
            let op=required(&active,"operation_ref")?;
            if a.len()==6&&op!=a[4]{return Err("active source operation changed".into());}
            let representation=ensure_indexed_representation(&db,c,g,&active)?;
            let mut result=sensiblaw_pg_source_store::advance_native_represented_source(&db,c,g,op)?;
            result["representation"]=representation;
            result["operation_ref"]=json!(op);
            result["workset_present"]=json!(true);
            result["provider_called"]=json!(false);
            emit(result)
        }
        "represent-indexed-source"=>{
            if a.len()!=5||a[4]!="--commit"{return Err("represent-indexed-source CONSUMER CAMPAIGN --commit".into());}
            let db=load_database_config(None)?;let c=&a[2];let g=&a[3];
            let Some(active)=sensiblaw_pg_source_store::reopen_active_provider_workset_binding(&db,c,g)? else{
                return emit(json!({"workset_present":false,"candidate_only":true}));
            };
            emit(ensure_indexed_representation(&db,c,g,&active)?)
        }
        "plan-indexed-acquisition-focus"|"retrieve-indexed-focus"|"plan-deferred-acquisition-focus"|"retrieve-deferred-focus"=>{
            let deferred=matches!(a[1].as_str(),"plan-deferred-acquisition-focus"|"retrieve-deferred-focus");
            let execute=matches!(a[1].as_str(),"retrieve-indexed-focus"|"retrieve-deferred-focus");
            let offset=usize::from(deferred);
            if (!execute&&a.len()!=4+offset)||(execute&&(a.len()!=7+offset||a[4+offset]!="--acquire")){
                return Err("plan-indexed-acquisition-focus CONSUMER CAMPAIGN | retrieve-indexed-focus CONSUMER CAMPAIGN --acquire MAX_STEPS MAX_SECONDS | deferred variants add OPERATION after CAMPAIGN".into());
            }
            let started=std::time::Instant::now();
            let db=load_database_config(None)?;let c=&a[2];let g=&a[3];
            let active=sensiblaw_pg_source_store::reopen_provider_workset_binding(&db,c,g,if deferred{Some(a[4].as_str())}else{None})?.ok_or("no compatible workset")?;
            let plan=focused_search_plan(&db,c,g,&active)?;
            if !execute{return emit(plan);}
            let steps:usize=a[5+offset].parse()?;let seconds:u64=a[6+offset].parse()?;
            if !(1..=1024).contains(&steps)||!(30..=75).contains(&seconds){return Err("invalid focus bounds".into());}
            let keys:Vec<String>=serde_json::from_value(plan["formal_provider_focused_keys"].clone())?;
            let mut pg=sensiblaw_pg_source_store::NativeProviderWorksetSession::open(&db,c,g,required(&active,"operation_ref")?,&active["binding"])?;
            let progress=pg.inspect()?.ok_or("lost focus workset")?;
            let mut progress=stream_retrieval(&mut pg,progress,steps,seconds,started,Some(&keys))?;
            progress["focus_plan_sha256"]=json!(sha(&serde_json::to_vec(&plan)?));
            progress["focused_keys"]=json!(keys.len());
            emit(progress)
        }
        "audit-indexed-mention-geometry"=>{
            if a.len()!=4{return Err("audit-indexed-mention-geometry CONSUMER CAMPAIGN".into());}
            let db=load_database_config(None)?;
            let active=sensiblaw_pg_source_store::reopen_active_provider_workset_binding(&db,&a[2],&a[3])?
                .ok_or("no initialized current retrieval workset")?;
            let op=required(&active,"operation_ref")?;
            let binding=&active["binding"];
            let panel=sensiblaw_pg_source_store::inspect_original_source_page_demands(&db,
                required(binding,"source_revision_ref")?,required(binding,"parser_run_ref")?,&a[2])?;
            let mut session=sensiblaw_pg_source_store::NativeProviderWorksetSession::open(&db,&a[2],&a[3],op,binding)?;
            let keys=session.exact_seed_search_keys()?;
            let mut result=audit_original_page_search_geometry(&panel,required(binding,"language")?,&keys)?;
            result["campaign_ref"]=json!(&a[3]);result["operation_ref"]=json!(op);
            emit(result)
        }
        "audit-indexed-retrieval"=>{
            if !(a.len()==5||a.len()==8){return Err("audit-indexed-retrieval CONSUMER CAMPAIGN OPERATION [AFTER_KIND AFTER_KEY LIMIT]".into());}
            let db=load_database_config(None)?;
            let (kind,key,limit)=if a.len()==8{(a[5].as_str(),a[6].as_str(),a[7].parse()?)}else{("","",0)};
            emit(sensiblaw_pg_source_store::audit_native_provider_workset(&db,&a[2],&a[3],&a[4],kind,key,limit)?)
        }
        "initialize-indexed-retrieval"|"retrieve-indexed"=>{
            let initialize_only=a[1]=="initialize-indexed-retrieval";
            if (initialize_only&&(a.len()!=7||a[6]!="--commit"))
                ||(!initialize_only&&(!(a.len()==7||a.len()==9)||a[6]!="--acquire")){
                return Err("initialize-indexed-retrieval PIN_JSON PREPARED_JSON RENDER_HTML LANGUAGE --commit | retrieve-indexed PIN_JSON PREPARED_JSON RENDER_HTML LANGUAGE --acquire [MAX_STEPS MAX_SECONDS]".into());
            }
            let started=std::time::Instant::now();
            let max_steps:usize=if a.len()==9{a[7].parse()?}else{1};
            let max_seconds:u64=if a.len()==9{a[8].parse()?}else{60};
            if !(1..=1024).contains(&max_steps)||!(30..=75).contains(&max_seconds){return Err("invalid retrieval stream bounds".into());}

            let (pin,bytes,selection)=pinned(root,Path::new(&a[2]))?;
            let c=required(&pin,"consumer_ref")?;let g=required(&pin,"campaign_ref")?;
            let db=load_database_config(None)?;
            let r=reopen_native_candidate_acquisition(&db,c,g,pin["expected_sequence"].as_i64().ok_or("missing predecessor")?,
                required(&pin,"expected_head_ref")?,&bytes)?;
            if !r["published_step_ref"].is_null(){return Err("source already published".into());}
            let packet:ArticlePacket=serde_json::from_value(r["committed_outcome"]["result"]["Ok"].clone())?;
            packet.reopen(&selection.route)?;
            let prep=value(Path::new(&a[3]))?;let html=fs::read(&a[4])?;
            use sensiblaw_pg_source_store::{initialize_native_provider_workset,NativeProviderWorksetSession};
            let op=required(&r,"operation_ref")?;
            let (_,retained)=sensiblaw_pg_source_store::read_native_acquisition_render(&db,c,g,op)?
                .ok_or("missing PG rendering product")?;
            if retained!=html{return Err("foreign retrieval rendering bytes".into());}
            let revision=required(&prep,"source_revision_ref")?;
            let parser=required(&prep,"parser_run_ref")?;
            if prep["acquisition_operation_ref"]!=op||prep["render_sha256"]!=sha(&html){
                return Err("foreign prepared source/render for retrieval".into());
            }
            let binding=json!({"source_revision_ref":revision,"parser_run_ref":parser,
                "render_sha256":sha(&html),"language":a[5]});
            let mut pg_stream=NativeProviderWorksetSession::open(&db,c,g,op,&binding)?;
            let progress=match pg_stream.inspect()?{
                Some(progress)=>progress,
                None=>{
                    // Original source demand enumeration is performed once.
                    let panel=load_article_mentions(&db,&packet,&html,revision,parser,c)?;
                    let mut searches=BTreeSet::new();
                    for d in panel["demands"].as_array().ok_or("missing original demands")?{
                        if d["page_search_candidate"]==true{
                            searches.insert(serde_json::to_string(&SearchKey{
                                literal:required(d,"candidate_search_literal")?.into(),language:a[5].clone()})?);
                        }
                    }
                    let mut subjects=Vec::new();
                    if let Some(qid)=reopen_discovery_page_subject(&packet.receipt,&packet.discovery)?{
                        subjects.push(serde_json::to_string(&qid)?);
                    }
                    initialize_native_provider_workset(&db,c,g,op,&binding,
                        &searches.into_iter().collect::<Vec<_>>(),&subjects)?;
                    pg_stream.inspect()?.ok_or("missing initialized retrieval workset")?
                }
            };
            if initialize_only{
                let mut receipt=progress;
                receipt["workset_present"]=json!(true);
                receipt["operation_ref"]=json!(op);
                receipt["provider_called"]=json!(false);
                receipt["initialization_only"]=json!(true);
                return emit(receipt);
            }
            emit(stream_retrieval(&mut pg_stream,progress,max_steps,max_seconds,started,None)?)
        }
        "resume-indexed-retrieval"=>{
            if a.len()!=7||a[4]!="--acquire"{return Err("resume-indexed-retrieval CONSUMER CAMPAIGN --acquire MAX_STEPS MAX_SECONDS".into());}
            let started=std::time::Instant::now();
            let max_steps:usize=a[5].parse()?;let max_seconds:u64=a[6].parse()?;
            if !(1..=1024).contains(&max_steps)||!(30..=75).contains(&max_seconds){return Err("invalid retrieval stream bounds".into());}
            let db=load_database_config(None)?;
            let Some(active)=sensiblaw_pg_source_store::reopen_active_provider_workset_binding(&db,&a[2],&a[3])? else{
                return emit(json!({"workset_present":false,"candidate_only":true}));
            };
            let op=required(&active,"operation_ref")?;
            let mut pg_stream=sensiblaw_pg_source_store::NativeProviderWorksetSession::open(&db,&a[2],&a[3],op,&active["binding"])?;
            let progress=pg_stream.inspect()?.ok_or("lost active workset during resume")?;
            let mut progress=stream_retrieval(&mut pg_stream,progress,max_steps,max_seconds,started,None)?;
            progress["workset_present"]=json!(true);
            progress["operation_ref"]=json!(op);
            progress["full_document_reopened"]=json!(false);
            emit(progress)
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
            let op=required(&r,"operation_ref")?;
            if !r["published_step_ref"].is_null(){
                let step=reopen_native_candidate_campaign_step(&db,c,g,op)?;
                if step["step_ref"]!=r["published_step_ref"]{return Err("foreign published operation".into());}
                let delta=reopen_native_source_candidate_delta(&db,c,required(&step,"delta_ref")?)?;
                if delta["source_revision_ref"]!=revision||delta["parser_run_ref"]!=parser{
                    return Err("changed historical source scope".into());}
                let source_only=step["source_only_publication"]==true;
                return emit(json!({"exact_replay":true,"step":step,"delta":delta,"provider_called":false,
                    "source_only_publication":source_only,"exhaustive_provider_readset_sealed":step["exhaustive_provider_readset_sealed"],
                    "source_report_regenerated":false,"candidate_only":true}));
            }
            let (_,retained)=sensiblaw_pg_source_store::read_native_acquisition_render(&db,c,g,op)?
                .ok_or("missing PG rendering product")?;
            if retained!=html{return Err("foreign publication rendering bytes".into());}
            if prepared["acquisition_operation_ref"]!=op||prepared["render_sha256"]!=sha(&html){
                return Err("foreign prepared source/render for publication".into());
            }
            let binding=json!({"source_revision_ref":revision,"parser_run_ref":parser,
                "render_sha256":sha(&html),"language":a[5]});
            let progress=sensiblaw_pg_source_store::inspect_native_provider_workset(&db,c,g,op,&binding)?
                .ok_or("original retrieval workset not initialized")?;
            if progress["source_retrieval_exhausted"]!=true{return Err("original retrieval workset still pending".into());}
            let local=source_ledger(&db,c,g,&packet,&html,revision,parser,&a[5])?;
            let refs=local.refs.into_iter().map(|((kind,key),sha)|json!({"kind":kind,"record_key":key,"payload_sha256":sha})).collect::<Vec<_>>();
            let checkpoint=json!({"schema":"slr.candidate-campaign-step.v1","consumer_ref":c,"campaign_ref":g,
                "operation_ref":op,"acquisition_operation_ref":op,"expected_sequence":seq,"expected_head_ref":head,
                "active_route":selection.route,"selection_ref":pin["selection_ref"],
                "source_revision_ref":revision,"parser_run_ref":parser,"provider_record_refs":refs,
                "provider_workset_binding":binding});
            let receipt=publish_indexed_article_source_report(&db,&packet,&html,revision,parser,c,&a[5],&local.ledger,&checkpoint)?;
            emit(receipt)
        }
        _=>Err("unknown native lifecycle operation".into()),
    }
}

fn publish_deferred_enrichment(db:&DatabaseConfig,c:&str,g:&str,op:&str,limit:i64)->Res<Value>{
            if !(1..=32).contains(&limit){return Err("invalid enrichment batch".into());}
            let active=sensiblaw_pg_source_store::reopen_provider_workset_binding(db,c,g,Some(op))?
                .ok_or("no compatible deferred discovery")?;
            let plan=focused_search_plan(db,c,g,&active)?;
            let focus:Vec<String>=serde_json::from_value(plan["focused_keys"].clone())?;
            let binding=&active["binding"];
            let mut pg=sensiblaw_pg_source_store::NativeProviderWorksetSession::open(db,c,g,op,binding)?;
            let selected=pg.unpublished_focused_searches(&focus,limit)?;
            let searches=pg.observed_focused_searches(&selected)?.into_iter().collect::<BTreeMap<_,_>>();
            // Terminal record without its completion checkpoint stays held.
            if searches.len()>selected.len(){return Err("foreign enrichment search".into());}
            let mut all_entities=BTreeSet::new();let mut images=BTreeMap::new();
            for (key,bytes) in &searches{
                let entities=focused_search_entities(key,bytes,false)?;
                all_entities.extend(entities.iter().cloned());images.insert(key.clone(),entities);
            }
            let all_entities=all_entities.into_iter().collect::<Vec<_>>();
            let entities=pg.observed_focused_entities(&all_entities)?.into_iter().collect::<BTreeMap<_,_>>();
            let mut ready_searches=BTreeMap::<String,&[u8]>::new();
            let mut ready_entities=BTreeMap::<String,&[u8]>::new();let mut held=0usize;
            for (key,bytes) in &searches{
                let image=images.get(key).ok_or("missing terminal search image")?;
                if image.iter().any(|q|!entities.contains_key(q)){held+=1;}
                ready_searches.insert(key.clone(),bytes.as_slice());
                for q in image{
                    if let Some(raw)=entities.get(q){ready_entities.insert(q.clone(),raw.as_slice());}
                }
            }
            if ready_searches.is_empty(){
                return Ok(json!({"status":"no_ready_unpublished_focused_search_contribution","selected":selected.len(),
                    "held_pending_entities":held,"exhaustive_discovery_paid":false,"candidate_only":true}));
            }
            let acquisition=sensiblaw_pg_source_store::reopen_native_candidate_acquisition_operation(db,c,g,op)?;
            let packet:ArticlePacket=serde_json::from_value(acquisition["committed_outcome"]["result"]["Ok"].clone())?;
            packet.reopen(required(&packet.receipt,"candidate_route")?)?;
            let (_,html)=sensiblaw_pg_source_store::read_native_acquisition_render(db,c,g,op)?.ok_or("missing retained render")?;
            let mut result=publish_indexed_source_enrichment(db,&packet,&html,c,g,op,binding,&ready_searches,&ready_entities)?;
            result["selected_searches"]=json!(selected.len());result["held_pending_entities"]=json!(held);
            result["provider_called"]=json!(false);
            Ok(result)

}


 // Original SensibLaw WikidataLateProvider defaults to eight candidates.
 // Reuse the existing checked raw page inverse and retain every distinct
 // alternative in provider order up to that bound; a failed/empty
 // response is not negative evidence. No invented source epoch.
fn decode_retained_h9_discovery(key:&str,bytes:&[u8])->Result<Option<Vec<(i64,i32)>>,String>{
    let expected:SearchKey=serde_json::from_str(key).map_err(|e|e.to_string())?;
    let (actual,result):(SearchKey,Result<MentionSearch,String>)=serde_json::from_slice(bytes).map_err(|e|e.to_string())?;
    if expected!=actual||expected.language!="en"{return Err("foreign H9 discovery search".into());}
    let Ok(search)=result else{return Ok(None);};
    let pages=search.checked_pages(&expected)?;
    let mut seen=BTreeSet::new();let mut candidates=Vec::new();
    for (page,_) in pages{
        for hit in page["candidates"].as_array().ok_or("missing H9 checked candidates")?{
            let q=hit["qid_candidate"].as_str().and_then(|s|s.strip_prefix('Q'))
                .and_then(|n|n.parse::<i64>().ok()).filter(|n|*n>0).ok_or("invalid numeric H9 QID")?;
            if seen.insert(q){candidates.push((q,candidates.len() as i32));}
            if candidates.len()==8{return Ok(Some(candidates));}
        }
    }
    if candidates.is_empty()||search.continuation_error.is_some()||search.needs_page(){return Ok(None);}
    Ok(Some(candidates))
}

#[cfg(test)]
#[test]
fn retained_h9_search_inverse_holds_empty_and_partial_without_erasing_candidates(){
    let key=SearchKey{literal:"Bush".into(),language:"en".into()};
    let k=serde_json::to_string(&key).unwrap();
    let make=|raw:&[u8]|{
        let receipt=sensiblaw_wikimedia_candidate_provider::parse_name_search_candidates(&key.literal,&key.language,raw).unwrap();
        serde_json::to_vec(&(&key,Ok::<MentionSearch,String>(MentionSearch{
            receipt,raw:raw.to_vec(),continuation_pages:vec![],continuation_error:None}))).unwrap()
    };
    let terminal=make(br#"{"success":1,"search":[{"id":"Q2"},{"id":"Q1"}]}"#);
    assert_eq!(decode_retained_h9_discovery(&k,&terminal).unwrap(),Some(vec![(2,0),(1,1)]));
    let partial=make(br#"{"success":1,"search":[{"id":"Q2"}],"search-continue":10}"#);
    assert!(decode_retained_h9_discovery(&k,&partial).unwrap().is_none());
    let empty=make(br#"{"success":1,"search":[]}"#);
    assert!(decode_retained_h9_discovery(&k,&empty).unwrap().is_none());
    let foreign=serde_json::to_string(&SearchKey{literal:"Other".into(),language:"en".into()}).unwrap();
    assert!(decode_retained_h9_discovery(&foreign,&terminal).is_err());
}

// One bounded unit of the existing recurrent native lifecycle. All
// authority stays in the original owners; a traversal cursor can be lost
// and rebuilt by starting a fresh sweep of the live PG registry.
// Progress is an actual receipt, not a processed-key count, provider call,
// elapsed time, or cursor movement. Unchanged and held fibres do not
// keep an affected sweep alive. The durable queue remains authoritative.
fn recurrent_numeric_progress(phase:&str,result:&Value)->bool{
    let positive=|v:&Value|v.as_u64().unwrap_or(0)>0;
    match phase{
        "numeric"=>{
            let projection=&result["signed_projection"];
            let delta=if projection["delta"].is_object(){&projection["delta"]}else{projection};
            let step=&result["step"];
            positive(&delta["changed_numeric_output_rows"])
                ||delta["numeric_authority_gate_changed"]==true
                ||positive(&result["legacy_authority_debt_added"])
                ||step["native_input_changes"]==true||step["h3_processed"]==true||step["h6_processed"]==true
                ||positive(&step["h6_evidence_inserted"])
                ||positive(&step["current_validity"]["native_h3_state_rows_changed"])
                ||positive(&step["current_validity"]["state_rows_changed"])
                ||positive(&step["native_h3_revalidation"]["current_validity"]["native_h3_state_rows_changed"])
                ||positive(&step["native_h3_revalidation"]["current_validity"]["state_rows_changed"])
        },
        "registered-catchup"=>positive(&result["new_nominations"]),
        "enrichment"=>positive(&result["new_search_contributions"]),
        "formal-admission"=>positive(&result["authenticated_wake_receipts"]),
        "formal-source"=>matches!(result["status"].as_str(),Some("exact_entity_checkpointed"|"input_checkpointed"))
            ||(result["artifact_sha256"].as_str().is_some()&&result["exact_replay"]==false),
        "focused-acquisition"=>positive(&result["stream"]["completed_delta"]),
        "mp-source-panel"=>result["moments"]["schema"]=="slr.native-indexed-batch-panel.v2"
            &&result["moments"]["exact_replay"]==false,
        "h9-retained-discovery"=>result["status"]=="retained_h9_discovery_completed",
        "h9-provider"=>result["status"]=="native_h9_provider_completed"
            ||(result["status"]=="h9_cache_reopened"&&result["request_completed"]==true),
        _=>false,
    }
}

// Only a pure numeric output delta is eligible for the sparse queue as an
// intermediate resweep. Other progress can reopen a nonnumeric owner.
fn recurrent_requires_full_resweep(phase:&str,result:&Value)->bool{
    if !recurrent_numeric_progress(phase,result){return false;}
    if phase!="numeric"{return true;}
    let projection=&result["signed_projection"];
    let delta=if projection["delta"].is_object(){&projection["delta"]}else{projection};
    let step=&result["step"];
    let positive=|v:&Value|v.as_u64().unwrap_or(0)>0;
    delta["numeric_authority_gate_changed"]==true
        ||positive(&result["legacy_authority_debt_added"])
        ||step["native_input_changes"]==true||step["h3_processed"]==true||step["h6_processed"]==true
        ||positive(&step["h6_evidence_inserted"])
        ||positive(&step["current_validity"]["native_h3_state_rows_changed"])
        ||positive(&step["current_validity"]["state_rows_changed"])
        ||positive(&step["native_h3_revalidation"]["current_validity"]["native_h3_state_rows_changed"])
        ||positive(&step["native_h3_revalidation"]["current_validity"]["state_rows_changed"])
}

// The command binds the initial traversal mode, not every later sweep.
 // A producer-triggered full fallback must survive bounded invocations.
fn recurrent_affected_pass(raw:&Value,initial:bool)->Res<bool>{
    match raw.get("affected_pass"){
        None=>Ok(initial),
        Some(v)=>v.as_bool().ok_or_else(||"invalid recurrent affected-pass cursor".into()),
    }
}

// Campaign-step MP deltas need not have provider worksets. Drain the existing
// exact sealed-delta inverse at the full traversal boundary, one bounded
// native owner transition per invocation. Cursor is observation only.
fn recurrent_campaign_mp_cursor(c:&str,g:&str,head:&str,acquire:bool,affected_only:bool,
    changed:bool,stalled:Option<&str>)->Value{
    json!({"consumer_ref":c,"campaign_ref":g,"golden_head":head,"acquire":acquire,
        "affected_numeric_only":affected_only,"affected_pass":false,
        "campaign_mp_catchup":true,"campaign_mp_changed":changed,"last_stalled_delta":stalled})
}

fn dispatch_campaign_mp_recurrent(db:&DatabaseConfig,c:&str,g:&str,head:&str,acquire:bool,
    affected_only:bool,raw:&Value)->Res<Value>{
    use sensiblaw_pg_source_store::{next_indexed_mp_catchup_delta,next_deferred_provider_operation,
        materialize_native_candidate_delta_panel_if_needed};
    if raw["consumer_ref"]!=c||raw["campaign_ref"]!=g||raw["golden_head"]!=head
        ||raw["acquire"]!=acquire||raw["affected_numeric_only"]!=affected_only
        ||raw["affected_pass"]!=false||raw["campaign_mp_catchup"]!=true{
        return Err("foreign campaign MP recurrent cursor".into());
    }
    let changed=raw["campaign_mp_changed"].as_bool().ok_or("missing campaign MP progress bit")?;
    let stalled=match &raw["last_stalled_delta"]{
        Value::Null=>None,Value::String(s) if !s.is_empty()=>Some(s.as_str()),
        _=>return Err("invalid campaign MP stall coordinate".into()),
    };
    let started=std::time::Instant::now();
    let target=next_indexed_mp_catchup_delta(db,c,g)?;
    let (operation,result,progress,next,repeated)=if let Some(target)=target{
        let op=required(&target,"operation_ref")?;
        let delta=required(&target,"delta_ref")?;
        // Reopening the same unfulfilled target without an observed owner
        // transition is a hold, not progress and not an exhausted frontier.
        if stalled==Some(delta){return Err("sealed campaign MP target remains unresolved after no-progress materialization".into());}
        let result=materialize_native_candidate_delta_panel_if_needed(db,c,delta,
            &sensiblaw_proof_search_loop::world_observation::source_report_batch_feature_row)?;
        let progress=recurrent_numeric_progress("mp-source-panel",&result);
        let next=recurrent_campaign_mp_cursor(c,g,head,acquire,affected_only,
            changed||progress,if progress{None}else{Some(delta)});
        (Some(op.to_owned()),result,progress,Some(next),false)
    }else{
        // Drain all targeted deltas first. Only then reopen the conservative
        // registry once if a changed MP product may have woken another owner.
        let next=if changed{
            next_deferred_provider_operation(db,c,g,"")?.map(|op|json!({
                "consumer_ref":c,"campaign_ref":g,"golden_head":head,"acquire":acquire,
                "affected_numeric_only":affected_only,"affected_pass":false,
                "numeric_sweep_changed":false,"producer_sweep_changed":false,
                "operation_ref":op,"phase":0,"after":""}))
        }else{None};
        let repeated=next.is_some();
        (None,json!({"status":"sealed_mp_catchup_exhausted",
            "scope":"published_sealed_native_deltas_only","adopted_archival_source_coverage_paid":false,
            "whole_campaign_mp_coverage_paid":false}),false,next,repeated)
    };
    Ok(json!({"schema":"slr.indexed-recurrent-step.v1","consumer_ref":c,"campaign_ref":g,
        "operation_ref":operation,"phase":"mp-campaign-catchup","result":result,"next_cursor":next,
        "affected_numeric_only":affected_only,"affected_pass":false,"numeric_progress":progress,
        "automatic_affected_resweep":repeated,"elapsed_ms":started.elapsed().as_millis(),
        "sweep_exhausted":next.is_none(),"global_frontier_complete":false,
        "independent_issuance_performed":false,"full_workload_acceptance_paid":false}))
}

// Ordered union of existing owner frontiers. Independent read snapshots can
// race with arrivals; the full-registry fallback and original transaction
// guards remain binding. Never interpret sparse exhaustion as closure.
fn first_recurrent_candidate(numeric:Option<String>,formal:Option<String>)->Option<String>{
    match (numeric,formal){
        (Some(n),Some(f))=>Some(n.min(f)),
        (Some(n),None)=>Some(n),
        (None,Some(f))=>Some(f),
        (None,None)=>None,
    }
}

fn dispatch_recurrent(root:&Path,db:&DatabaseConfig,c:&str,g:&str,head:&str,golden_root:&str,
    cursor:&str,acquire:bool,affected_only:bool)->Res<Value>{
    use sensiblaw_pg_source_store::{next_deferred_provider_operation,next_indexed_affected_numeric_operation,next_indexed_registered_catchup_operation,catchup_native_registered_source_work,dispatch_indexed_registered_numeric_checked_after};
    const PHASES:[&str;9]=["registered-catchup","enrichment","numeric","formal-admission","formal-source","focused-acquisition","h9-retained-discovery","h9-provider","mp-source-panel"];
    if cursor.len()>4096{return Err("recurrent cursor bound".into());}
    let raw:Value=if cursor.is_empty(){Value::Null}else{serde_json::from_str(cursor)?};
    if raw.get("campaign_mp_catchup").is_some(){
        return dispatch_campaign_mp_recurrent(db,c,g,head,acquire,affected_only,&raw);
    }
    let mut affected_pass=recurrent_affected_pass(&raw,affected_only)?;
    let mut sweep_changed=raw["numeric_sweep_changed"]==true;
    let mut producer_changed=raw["producer_sweep_changed"]==true;
    let next_operation=|after:&str,affected:bool|->Result<Option<String>,String>{if affected{
        Ok(first_recurrent_candidate(
            next_indexed_affected_numeric_operation(db,c,g,after)?,
            next_indexed_registered_catchup_operation(db,c,g,after)?))
    }else{next_deferred_provider_operation(db,c,g,after)}};
    let (op,phase,after)=if raw.is_null(){
        let mut first=next_operation("",affected_pass)?;
        if first.is_none()&&affected_pass{affected_pass=false;first=next_operation("",false)?;}
        let Some(op)=first else{
            return dispatch_campaign_mp_recurrent(db,c,g,head,acquire,affected_only,
                &recurrent_campaign_mp_cursor(c,g,head,acquire,affected_only,false,None));};
        (op,0usize,String::new())
    }else{
        if raw["consumer_ref"]!=c||raw["campaign_ref"]!=g||raw["golden_head"]!=head||raw["acquire"]!=acquire
            ||raw.get("affected_numeric_only").map_or(affected_only,|v|v!=&json!(affected_only)){
            return Err("foreign recurrent cursor".into());}
        let phase=usize::try_from(raw["phase"].as_u64().ok_or("missing recurrent phase")?)?;
        if phase>=PHASES.len(){return Err("invalid recurrent phase".into());}
        (required(&raw,"operation_ref")?.to_owned(),phase,raw["after"].as_str().ok_or("missing recurrent page")?.to_owned())
    };
    let active=sensiblaw_pg_source_store::reopen_provider_workset_binding(db,c,g,Some(&op))?.ok_or("lost retained operation")?;
    let started=std::time::Instant::now();
    let result=match phase{
        0=>catchup_native_registered_source_work(db,c,g,&op,&after,32)?,
        1=>publish_deferred_enrichment(db,c,g,&op,4)?,
        2=>dispatch_indexed_registered_numeric_checked_after(db,c,g,&op,&after,
            Some(&sensiblaw_proof_search_loop::incremental_envelope::recompose_native_identity_projection))?,
        3=>super::indexed_jmd::admit_ready_applications(db,c,g,&op,head,&after,1)?,
        4 if acquire=>super::indexed_jmd::dispatch_jmd_value(root,db,c,g,&op,golden_root,head)?,
        5 if acquire=>{
            let plan=focused_search_plan(db,c,g,&active)?;
            let keys:Vec<String>=serde_json::from_value(plan["formal_provider_focused_keys"].clone())?;
            let mut pg=sensiblaw_pg_source_store::NativeProviderWorksetSession::open(db,c,g,&op,&active["binding"])?;
            let progress=pg.inspect()?.ok_or("lost recurrent retrieval workset")?;
            stream_retrieval(&mut pg,progress,16,60,started,Some(&keys))?
        }
        6=>{
            let page=if after.is_empty(){0}else{after.parse::<i64>()?};
            let mut pg=sensiblaw_pg_source_store::NativeProviderWorksetSession::open(db,c,g,&op,&active["binding"])?;
            let mut value=pg.project_h9_discovery(page,decode_retained_h9_discovery)?;
            if let Some(next)=value["next_after"].as_i64(){value["next_after"]=json!(next.to_string());}
            value
        }
        7 if acquire=>super::indexed_h9::dispatch(root,db,c,g,&op,if after.is_empty(){0}else{after.parse()?})?,
        8=>{
            let representation=sensiblaw_pg_source_store::inspect_native_source_representation(db,c,g,&op)?
                .ok_or("missing sealed source representation")?;
            sensiblaw_pg_source_store::materialize_native_candidate_delta_panel_if_needed(db,c,required(&representation,"delta_ref")?,
                &sensiblaw_proof_search_loop::world_observation::source_report_batch_feature_row)?
        }
        4|5|7=>json!({"status":"held_explicit_acquisition_authorization_required","provider_called":false}),
        _=>return Err("invalid recurrent phase".into()),
    };
    let progress=recurrent_numeric_progress(PHASES[phase],&result);
    sweep_changed|=progress;
    // A formal/source product may make a different operation executable even
    // when it has no pending numeric row. The sparse selector cannot see that.
    producer_changed|=recurrent_requires_full_resweep(PHASES[phase],&result);
    let page=if matches!(phase,0|2|3|6|7){result["next_after"].as_str()}else{None};
    let mut next=if let Some(page)=page{
        Some((op.clone(),phase,page.to_owned()))
    }else if phase+1<PHASES.len(){Some((op.clone(),phase+1,String::new()))}
    else{next_operation(&op,affected_pass)?.map(|op|(op,0,String::new()))};
    let mut repeated=false;
    // A later operation may have reopened an earlier one. Re-enter the
    // original affected PG queue at the beginning, but only after genuine
    // progress in the completed sweep. Keep held work explicit.
    if next.is_none()&&sweep_changed{
        let mut sparse=!producer_changed;
        next=next_operation("",sparse)?.map(|op|(op,0,String::new()));
        // A changed numeric output can wake a nonnumeric consumer. If no
        // numeric incidence remains, close the sweep over the full registry.
        if next.is_none()&&sparse{
            sparse=false;
            next=next_operation("",false)?.map(|op|(op,0,String::new()));
        }
        if next.is_some(){affected_pass=sparse;sweep_changed=false;producer_changed=false;repeated=true;}
    }else if next.is_none()&&affected_pass{
        // Sparse exhaustion alone cannot certify the nonnumeric frontier.
        // The next full no-progress pass terminates without cycling.
        next=next_operation("",false)?.map(|op|(op,0,String::new()));
        if next.is_some(){affected_pass=false;repeated=true;}
    }
    let cursor=next.map(|(op,phase,after)|json!({"consumer_ref":c,"campaign_ref":g,"golden_head":head,
        "acquire":acquire,"affected_numeric_only":affected_only,"affected_pass":affected_pass,
        "numeric_sweep_changed":sweep_changed,"producer_sweep_changed":producer_changed,
        "operation_ref":op,"phase":phase,"after":after}))
        .or_else(||Some(recurrent_campaign_mp_cursor(c,g,head,acquire,affected_only,false,None)));
    Ok(json!({"schema":"slr.indexed-recurrent-step.v1","consumer_ref":c,"campaign_ref":g,"operation_ref":op,
        "phase":PHASES[phase],"result":result,"next_cursor":cursor,"affected_numeric_only":affected_only,
        "affected_pass":affected_pass,"affected_selector":"numeric_or_registered_nomination_candidate",
        "numeric_progress":progress,"automatic_affected_resweep":repeated,
        "elapsed_ms":started.elapsed().as_millis(),
        "sweep_exhausted":cursor.is_none(),"global_frontier_complete":false,
        "independent_issuance_performed":false,"full_workload_acceptance_paid":false}))
}

// Generic retained source receiver: books and other non-article sources
// use the same numeric and H9 owners, without inventing an acquisition
// operation or duplicating a campaign workset.
fn dispatch_source_recurrent(root:&Path,db:&DatabaseConfig,c:&str,revision:&str,parser:&str,cursor:&str,acquire:bool)->Res<Value>{
    if cursor.len()>4096{return Err("source recurrent cursor bound".into());}
    let raw:Value=if cursor.is_empty(){Value::Null}else{serde_json::from_str(cursor)?};
    let (phase,after)=if raw.is_null(){(0u64,"")}else{
        if raw["consumer_ref"]!=c||raw["source_revision_ref"]!=revision||raw["parser_run_ref"]!=parser||raw["acquire"]!=acquire{
            return Err("foreign source recurrent cursor".into());}
        (raw["phase"].as_u64().ok_or("missing source phase")?,raw["after"].as_str().ok_or("missing source cursor")?)
    };
    let result=match phase{
        0=>sensiblaw_pg_source_store::dispatch_registered_numeric_source_checked_after(db,c,revision,parser,after,
            Some(&sensiblaw_proof_search_loop::incremental_envelope::recompose_native_identity_projection))?,
        1 if acquire=>super::indexed_h9::dispatch_source(root,db,c,revision,parser,if after.is_empty(){0}else{after.parse()?})?,
        1=>json!({"status":"held_explicit_acquisition_authorization_required","provider_called":false}),
        2=>sensiblaw_pg_source_store::materialize_native_registered_source_panel(db,c,revision,parser,
            &sensiblaw_proof_search_loop::world_observation::source_report_batch_feature_row)?,
        _=>return Err("invalid source recurrent phase".into())
    };
    let progress=recurrent_numeric_progress(match phase{0=>"numeric",1=>"h9-provider",_=>"mp-source-panel"},&result);
    let mut sweep_changed=raw["numeric_sweep_changed"]==true||progress;
    let mut repeated=false;
    let next=if let Some(after)=result["next_after"].as_str(){Some((phase,after))}
        else if phase<2{Some((phase+1,""))}
        else if sweep_changed{sweep_changed=false;repeated=true;Some((0,""))}else{None};
    let next=next.map(|(phase,after)|json!({"consumer_ref":c,"source_revision_ref":revision,"parser_run_ref":parser,
        "acquire":acquire,"phase":phase,"after":after,"numeric_sweep_changed":sweep_changed}));
    Ok(json!({"schema":"slr.registered-source-recurrent-step.v1","consumer_ref":c,"source_revision_ref":revision,
        "parser_run_ref":parser,"phase":match phase{0=>"numeric",1=>"h9-provider",_=>"mp-source-panel"},
        "result":result,"next_cursor":next,"sweep_exhausted":next.is_none(),
        "numeric_progress":progress,"automatic_affected_resweep":repeated,
        "global_frontier_complete":false,"full_workload_acceptance_paid":false}))
}
#[cfg(test)]
#[test]
fn affected_recurrence_requires_actual_progress_not_traversal(){
    assert!(!recurrent_numeric_progress("numeric",&json!({"next_after":"later","step":{"h3_processed":false}})));
    assert!(!recurrent_numeric_progress("numeric",&json!({"signed_projection":{"delta":{"changed_numeric_output_rows":0,"numeric_authority_gate_changed":false,"context_changed":true}}})));
    assert!(recurrent_numeric_progress("numeric",&json!({"signed_projection":{"delta":{"changed_numeric_output_rows":1}}})));
    assert!(recurrent_numeric_progress("numeric",&json!({"step":{"native_input_changes":true}})));
    assert!(recurrent_numeric_progress("h9-provider",&json!({"status":"native_h9_provider_completed"})));
    assert!(!recurrent_numeric_progress("h9-provider",&json!({"status":"held_h9_provider_result","provider_calls":1})));
    assert!(!recurrent_numeric_progress("formal-admission",&json!({"authenticated_wake_receipts":0,"attempted":1})));
    assert!(recurrent_numeric_progress("formal-source",&json!({"status":"input_checkpointed"})));
    assert!(recurrent_numeric_progress("formal-source",&json!({"artifact_sha256":"a","exact_replay":false})));
    assert!(!recurrent_numeric_progress("formal-source",&json!({"artifact_sha256":"a","exact_replay":true})));
    assert!(!recurrent_numeric_progress("formal-source",&json!({"status":"execution_failed","provider_called":true})));
    assert!(recurrent_numeric_progress("focused-acquisition",&json!({"stream":{"completed_delta":1}})));
    assert!(!recurrent_numeric_progress("focused-acquisition",&json!({"stream":{"completed_delta":0,"provider_operations":1}})));
    assert!(recurrent_numeric_progress("mp-source-panel",&json!({"moments":{"schema":"slr.native-indexed-batch-panel.v2","exact_replay":false}})));
    assert!(!recurrent_numeric_progress("mp-source-panel",&json!({"moments":{"schema":"slr.native-indexed-batch-panel.v2","exact_replay":true}})));
    assert!(!recurrent_numeric_progress("mp-source-panel",&json!({"status":"held_missing_indexed_mp_owner"})));
}

#[cfg(test)]
#[test]
fn producer_full_fallback_survives_sparse_command_resume(){
    assert!(recurrent_numeric_progress("enrichment",&json!({"new_search_contributions":1})));
    assert!(!recurrent_numeric_progress("enrichment",&json!({"new_search_contributions":0,"selected_searches":4})));
    assert!(recurrent_requires_full_resweep("enrichment",&json!({"new_search_contributions":1})));
    assert!(recurrent_requires_full_resweep("numeric",&json!({"step":{"native_input_changes":true}})));
    assert!(recurrent_requires_full_resweep("numeric",&json!({"signed_projection":{"delta":{"numeric_authority_gate_changed":true}}})));
    assert!(!recurrent_requires_full_resweep("numeric",&json!({"signed_projection":{"delta":{"changed_numeric_output_rows":1}}})));
    assert!(recurrent_requires_full_resweep("mp-source-panel",&json!({"moments":{"schema":"slr.native-indexed-batch-panel.v2","exact_replay":false}})));
    assert!(recurrent_affected_pass(&Value::Null,true).unwrap());
    assert!(!recurrent_affected_pass(&json!({"affected_pass":false}),true).unwrap());
    assert!(recurrent_affected_pass(&json!({"affected_pass":true}),false).unwrap());
    assert!(recurrent_affected_pass(&json!({"affected_pass":"false"}),true).is_err());
}


#[cfg(test)]
#[test]
fn campaign_mp_recurrent_cursor_retains_scope_and_stall(){
    let cursor=recurrent_campaign_mp_cursor("c","g","h",false,true,true,Some("delta:1"));
    assert_eq!(cursor["consumer_ref"],"c");
    assert_eq!(cursor["campaign_ref"],"g");
    assert_eq!(cursor["golden_head"],"h");
    assert_eq!(cursor["acquire"],false);
    assert_eq!(cursor["affected_numeric_only"],true);
    assert_eq!(cursor["affected_pass"],false);
    assert_eq!(cursor["campaign_mp_catchup"],true);
    assert_eq!(cursor["campaign_mp_changed"],true);
    assert_eq!(cursor["last_stalled_delta"],"delta:1");
    assert!(recurrent_campaign_mp_cursor("c","g","h",false,false,false,None)["last_stalled_delta"].is_null());
}


#[cfg(test)]
#[test]
fn sparse_recurrent_union_preserves_formal_only_and_numeric_only_coordinates(){
    let p=|s:&str|Some(s.to_owned());
    assert_eq!(first_recurrent_candidate(None,p("formal")),p("formal"));
    assert_eq!(first_recurrent_candidate(p("numeric"),None),p("numeric"));
    assert_eq!(first_recurrent_candidate(p("b"),p("a")),p("a"));
    assert_eq!(first_recurrent_candidate(p("a"),p("b")),p("a"));
    assert_eq!(first_recurrent_candidate(p("a"),p("a")),p("a"));
    assert_eq!(first_recurrent_candidate(None,None),None);
}
