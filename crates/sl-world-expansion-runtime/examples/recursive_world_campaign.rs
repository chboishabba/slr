//! Local bounded campaign driver; one durable state transition per invocation.
//! Original sources, native PG parsing, golden proof inputs and candidate world
//! routing are deliberately distinct. No fixture or acquisition pays a proof.
use sensiblaw_world_expansion_runtime::recursive_article_campaign::*;
use sensiblaw_world_expansion_runtime::recursive_mention_bridge::*;
use sensiblaw_world_expansion_runtime::recursive_jmd_replay::validate_report;
use sensiblaw_proof_search_loop::frontier::{ProofFrontier,ProofResidual};
use sensiblaw_proof_search_loop::gap_world_routes::{Association,GapWorldGraph,GapRoute,Route,Node,NodeKind,bind_original_event_dependencies};
use sensiblaw_wikimedia_candidate_provider::{AcquiredEntityRdf,fetch_selected_article_rendering,fetch_exact_entity_json,parse_exact_entity_json,reopen_discovery_page_subject,fetch_latest_entity_rdf_revision_receipt};
use sensiblaw_pg_source_store::load_database_config;
use serde::{Serialize,Deserialize};
use serde_json::{json,Value};
use std::{collections::{BTreeMap,BTreeSet},fs,io::Write,path::{Path,PathBuf}};
use sha2::{Digest,Sha256};

type Res<T> = Result<T,Box<dyn std::error::Error>>;
#[path="recursive_world_campaign/legacy_import.rs"]
mod legacy_import;
#[path="recursive_world_campaign/indexed_select.rs"]
mod indexed_select;
#[path="recursive_world_campaign/indexed_lifecycle.rs"]
mod indexed_lifecycle;
#[path="recursive_world_campaign/indexed_jmd.rs"]
mod indexed_jmd;
// Keep transport serialization here; no new provider dependency or lockfile edit.
#[derive(Clone,Serialize,Deserialize)]
struct EntityCheckpoint{
    qid:String,revision_id:u64,source_revision_ref:String,content_digest_ref:String,
    rdf_bytes:Vec<u8>,candidate_only:bool,semantic_promotion:bool,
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
#[derive(Serialize,Deserialize)]
struct State{
    schema:String, consumer:String,bounds:Bounds,
    origins:BTreeMap<String,BTreeSet<Origin>>,outcomes:BTreeMap<String,Outcome>,
    packets:Vec<(ArticleKey,ArticlePacket)>,associations:Vec<Association>,
    #[serde(default,skip_serializing)] searches:Vec<(SearchKey,Result<MentionSearch,String>)>,
    #[serde(default,skip_serializing)] entities:Vec<(String,Result<EntityCheckpoint,String>)>,
    residuals:Vec<ProofResidual>,
    active:Option<String>,completed:BTreeSet<String>,
    #[serde(default,skip_serializing)] entity_json:BTreeMap<String,Value>,
    #[serde(default)] discovery_v2_completed:BTreeSet<String>,
    #[serde(default,skip_serializing)] jmd_replays:BTreeMap<String,Value>,
    #[serde(default)] formal_wake_observations:BTreeMap<String,Value>,
}
impl State{
    fn campaign(&self)->Campaign{Campaign{origins:self.origins.clone(),outcomes:self.outcomes.clone(),
        packets:self.packets.iter().cloned().collect()}}
    fn update_campaign(&mut self,c:Campaign){self.origins=c.origins;self.outcomes=c.outcomes;
        self.packets=c.packets.into_iter().collect();}
    fn graph(&self)->Res<GapWorldGraph>{Ok(GapWorldGraph::from_associations(self.associations.clone()).map_err(|e|format!("{e:?}"))?)}
    fn frontier(&self)->ProofFrontier{ProofFrontier{consumer_ref:self.consumer.clone(),frontier_ref:"recursive:recorded-frontier".into(),
        residuals:self.residuals.clone(),satisfied_payment_refs:vec![],contested_coordinate_refs:vec![],
        authority_blocked_refs:vec![],authority:"experimental_candidate_only"}}
    fn ledger(&self)->MentionLedger{MentionLedger{searches:self.searches.iter().cloned().collect(),entities:self.entities.iter().cloned().map(|(q,e)|(q,e.map(AcquiredEntityRdf::from))).collect()}}
    fn packet(&self)->Res<&ArticlePacket>{
        let route=self.active.as_ref().ok_or("no active route")?;
        let key=match self.outcomes.get(route){Some(Outcome::Acquired(k))=>k,_=>return Err("active route not acquired".into())};
        let p=&self.packets.iter().find(|(k,_)|k==key).ok_or("missing article packet")?.1;
        // Stored packet may be the first route alias for this revision.
        p.reopen(p.receipt["candidate_route"].as_str().ok_or("missing route")?)?;
        Ok(p)
    }
}
fn sha(bytes:&[u8])->String{format!("{:x}",Sha256::digest(bytes))}
fn write_atomic(p:&Path,bytes:&[u8])->Res<()>{
    let tmp=p.with_extension(format!("tmp-{}",std::process::id()));
    let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
    f.write_all(bytes)?;f.sync_all()?;drop(f);fs::rename(&tmp,p)?;
    if let Some(parent)=p.parent(){fs::File::open(parent)?.sync_all()?;}
    Ok(())
}
const LEDGER_KINDS:[&str;4]=["search","entity","input","replay"];
fn ledger_dir(root:&Path,kind:&str)->PathBuf{root.join("ledger-v2").join(kind)}
fn ledger_path<K:Serialize>(root:&Path,kind:&str,key:&K)->Res<PathBuf>{
    Ok(ledger_dir(root,kind).join(format!("{}.json",sha(&serde_json::to_vec(key)?))))
}
fn put_record<K:Serialize,V:Serialize>(root:&Path,kind:&str,key:&K,v:&V,install:bool)->Res<()>{
    let path=ledger_path(root,kind,key)?;
    let bytes=serde_json::to_vec(&(key,v))?;
    if path.exists(){
        let old=fs::read(&path)?;
        if old==bytes{return Ok(());}
        if install{return Err("conflicting legacy ledger migration record".into());}
        // A key's own continuation may advance; do not overwrite another key.
        let prior:Value=serde_json::from_slice(&old)?;
        if prior.get(0)!=Some(&serde_json::to_value(key)?){return Err("ledger key collision".into());}
    }
    write_atomic(&path,&bytes)
}
fn read_records<K:Ord+Serialize+serde::de::DeserializeOwned,V:serde::de::DeserializeOwned>(
    root:&Path,kind:&str)->Res<BTreeMap<K,V>>{
    let mut records=BTreeMap::new();
    for entry in fs::read_dir(ledger_dir(root,kind))?{
        let path=entry?.path();
        if path.extension().and_then(|x|x.to_str())!=Some("json"){continue;}
        let (key,v):(K,V)=serde_json::from_slice(&fs::read(&path)?)?;
        if ledger_path(root,kind,&key)?!=path||records.insert(key,v).is_some(){
            return Err("ledger key/path mismatch or duplicate".into());
        }
    }
    Ok(records)
}
fn create_ledger_dirs(root:&Path)->Res<()>{
    for kind in LEDGER_KINDS{fs::create_dir_all(ledger_dir(root,kind))?;}
    fs::File::open(root.join("ledger-v2"))?.sync_all()?;
    fs::File::open(root)?.sync_all()?;
    Ok(())
}
fn save(root:&Path,s:&State)->Res<()>{
    if s.schema!="slr.recursive-world-checkpoint.v2"{return Err("refuse non-v2 state write".into());}
    write_atomic(&root.join("state.json"),&serde_json::to_vec(s)?)
}
fn load_state(root:&Path)->Res<State>{
    let bytes=fs::read(root.join("state.json"))?;
    let mut s:State=serde_json::from_slice(&bytes)?;
    if s.schema=="slr.recursive-world-checkpoint.v1"{
        // Under the existing lifetime lock: copy, verify, publish the new
        // schema marker last. A killed migration can resume the exact copies.
        create_ledger_dirs(root)?;
        let backup=root.join(format!("state-v1-{}.json",sha(&bytes)));
        if backup.exists(){if fs::read(&backup)?!=bytes{return Err("legacy backup changed".into());}}
        else{write_atomic(&backup,&bytes)?;}
        for (k,v) in &s.searches{put_record(root,"search",k,v,true)?;}
        for (k,v) in &s.entities{put_record(root,"entity",k,v,true)?;}
        for (k,v) in &s.entity_json{put_record(root,"input",k,v,true)?;}
        for (k,v) in &s.jmd_replays{put_record(root,"replay",k,v,true)?;}
        if read_records::<SearchKey,Result<MentionSearch,String>>(root,"search")?.len()!=s.searches.len()
            ||read_records::<String,Result<EntityCheckpoint,String>>(root,"entity")?.len()!=s.entities.len()
            ||read_records::<String,Value>(root,"input")?.len()!=s.entity_json.len()
            ||read_records::<String,Value>(root,"replay")?.len()!=s.jmd_replays.len(){
            return Err("legacy ledger migration inventory mismatch".into());
        }
        s.schema="slr.recursive-world-checkpoint.v2".into();
        save(root,&s)?;
    }else if s.schema!="slr.recursive-world-checkpoint.v2"{return Err("unsupported checkpoint".into());}
    s.searches=read_records(root,"search")?.into_iter().collect();
    s.entities=read_records(root,"entity")?.into_iter().collect();
    s.entity_json=read_records(root,"input")?;
    s.jmd_replays=read_records(root,"replay")?;
    Ok(s)
}
fn emit(v:Value)->Res<()>{println!("{}",serde_json::to_string(&v)?);Ok(())}
fn value(p:&Path)->Res<Value>{Ok(serde_json::from_slice(&fs::read(p)?)?)}
fn required<'a>(v:&'a Value,key:&str)->Res<&'a str>{Ok(v[key].as_str().filter(|s|!s.is_empty()).ok_or(format!("missing {key}"))?)}
fn active_dir(root:&Path,s:&State)->Res<PathBuf>{
    let route=s.active.as_ref().ok_or("no active route")?;
    Ok(root.join("articles").join(sha(route.as_bytes())))
}
fn source_files(root:&Path,s:&State)->Res<(PathBuf,Vec<u8>,Value)>{
    let dir=active_dir(root,s)?;
    Ok((dir.clone(),fs::read(dir.join("render.html"))?,value(&dir.join("prepared.json"))?))
}
// Bind each result to the exact golden checkout, QID, revision and input digest.
fn jmd_key(head:&str,qid:&str,rev:u64,digest:&str)->String{format!("{head}:{qid}:{rev}:{digest}")}
fn head_valid(head:&str)->bool{head.len()==40&&head.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
fn jmd_source(root:&Path,s:&State,qid:&str)->Res<(PathBuf,u64,String,Value)>{
    let v=s.entity_json.get(qid).ok_or("unknown entity input")?;
    let receipt=&v["receipt"];let rev=receipt["revision_id"].as_u64().ok_or("missing revision")?;
    let path=root.join("entities").join(required(v,"file")?);
    let raw=fs::read(&path)?;
    let reopened=parse_exact_entity_json(qid,rev,&raw)?;
    if &reopened!=receipt{return Err("original JMD input changed".into());}
    Ok((fs::canonicalize(path)?,rev,required(receipt,"entity_sha256")?.into(),serde_json::from_slice(&raw)?))
}
#[cfg(target_os="linux")]
fn operator_lock(root:&Path)->Res<fs::File>{
    use std::os::unix::io::AsRawFd;
    extern "C"{fn flock(fd:std::os::raw::c_int,operation:std::os::raw::c_int)->std::os::raw::c_int;}
    let file=fs::OpenOptions::new().read(true).write(true).create(true).open(root.join("operator-v2.lock"))?;
    // Linux LOCK_EX | LOCK_NB; file stays owned by the caller. No unlink
    // (which would allow another process to lock a different inode).
    if unsafe{flock(file.as_raw_fd(),2|4)}!=0{return Err(std::io::Error::last_os_error().into());}
    Ok(file)
}
#[cfg(not(target_os="linux"))]
fn operator_lock(_root:&Path)->Res<fs::File>{
    Err("native recursive campaign lifetime lock currently requires Linux".into())
}

fn search_workset(root:&Path,s:&State,language:&str)->Res<BTreeSet<SearchKey>>{
    let dir=active_dir(root,s)?;
    let prepared=value(&dir.join("prepared.json"))?;
    let identity=json!({"source_revision_ref":required(&prepared,"source_revision_ref")?,
        "parser_run_ref":required(&prepared,"parser_run_ref")?,"consumer_ref":s.consumer,
        "language":language,"retrieval_policy":"original-page-spans-v2","article":s.packet()?.receipt["original_revision_ref"]});
    let path=dir.join(format!("search-workset-{}.json",sha(language.as_bytes())));
    if path.exists(){
        let stored=value(&path)?;
        if stored["identity"]!=identity{return Err("search workset scope changed".into());}
        let keys:Vec<SearchKey>=serde_json::from_value(stored["keys"].clone())?;
        if stored["keys_sha256"]!=sha(&serde_json::to_vec(&keys)?){return Err("search workset digest changed".into());}
        let n=keys.len();let result:BTreeSet<_>=keys.into_iter().collect();
        if n!=result.len()||result.iter().any(|k|k.language!=language){return Err("invalid search workset".into());}
        return Ok(result);
    }
    let html=fs::read(dir.join("render.html"))?;
    let db=load_database_config(None)?;
    let panel=load_article_mentions(&db,s.packet()?,&html,required(&prepared,"source_revision_ref")?,
        required(&prepared,"parser_run_ref")?,&s.consumer)?;
    let mut keys=BTreeSet::new();
    for d in panel["demands"].as_array().ok_or("missing demands")?{
        if d["page_search_candidate"]==true{
            keys.insert(SearchKey{literal:required(d,"candidate_search_literal")?.into(),language:language.into()});
        }
    }
    let ordered=keys.iter().cloned().collect::<Vec<_>>();
    write_atomic(&path,&serde_json::to_vec(&json!({"identity":identity,"keys":ordered,
        "keys_sha256":sha(&serde_json::to_vec(&ordered)?),"candidate_only":true}))?)?;
    Ok(keys)
}
fn main()->Res<()>{
    let operation=std::env::args().nth(2).unwrap_or_default();
    let mut timer=sensiblaw_core::runtime_metrics::OperationTimer::new(&operation);
    let allocation=if matches!(operation.as_str(),"next-indexed"|"render-indexed"|"prepare-indexed"|"retrieve-indexed"|"reenter-indexed"|"mp-indexed"|"mp-panel-indexed"|"mp-migrate-indexed"|"pg-adopt"|"seed-indexed"|"bounds-indexed"){
        let config=load_database_config(None).ok();
        Some(sensiblaw_pg_source_store::PgAllocationObserver::begin(config.as_ref()))
    }else{None};
    let result=run();
    if let Some(observer)=allocation{observer.finish(&operation,result.is_ok());}
    timer.finish(result.is_ok());
    result
}
fn run()->Res<()>{
    let a:Vec<String>=std::env::args().skip(1).collect();
    if a.len()<2{return Err("usage: recursive_world_campaign ROOT init|next|prepare|search|entity|jmd-input|reenter|frontier|report ...".into());}
    let root=Path::new(&a[0]);let op=a[1].as_str();
    if op=="init"{
        if a.len()!=7{return Err("init CONSUMER DEPTH ATTEMPTS GRAPH_HOPS SEED_URL".into());}
        fs::create_dir(root)?;fs::create_dir(root.join("articles"))?;fs::create_dir(root.join("entities"))?;
        let mut c=Campaign::default();c.seed(a[6].clone());
        create_ledger_dirs(root)?;
        let s=State{schema:"slr.recursive-world-checkpoint.v2".into(),consumer:a[2].clone(),
            bounds:Bounds{article_depth:a[3].parse()?,max_attempts:a[4].parse()?,graph_hops:a[5].parse()?},
            origins:c.origins,outcomes:c.outcomes,packets:vec![],associations:vec![],searches:vec![],entities:vec![],
            residuals:vec![],active:None,completed:BTreeSet::new(),entity_json:BTreeMap::new(),discovery_v2_completed:BTreeSet::new(),jmd_replays:BTreeMap::new(),formal_wake_observations:BTreeMap::new()};
        if s.consumer.trim().is_empty()||s.bounds.max_attempts==0{return Err("invalid campaign bounds".into());}
        save(root,&s)?;return emit(json!({"initialized":true}));
    }
    // Kernel-owned lifetime lock. SIGTERM/KILL closes the fd; a leftover
    // filename is not a live lease. Linux native host, no extra dependency.
    // Do not concurrently run the historical create_new-lock executable.
    let _guard=operator_lock(root)?;
    if op=="install-indexed-pg"{
        let db=load_database_config(None)?;
        if let Err(e) = sensiblaw_pg_source_store::install_native_source_candidate_delta(&db) {
            return Err(std::io::Error::other(e).into());
        }
        return emit(json!({"installed":true,"candidate_only":true,"creates_semantic_authority":false}));
    }
    if matches!(op,"pg-import-plan"|"pg-import-batch"|"pg-import-seal"){
        return legacy_import::run(root,&a);
    }
    if matches!(op,"pg-adopt"|"plan-indexed"|"plan-indexed-pg"){return indexed_select::run(root,&a);}
    if matches!(op,"next-indexed"|"render-indexed"|"prepare-indexed"|"retrieve-indexed"|"reenter-indexed"|"mp-indexed"|"mp-migrate-indexed"|"mp-panel-indexed"|"mp-audit-indexed"|"seed-indexed"|"bounds-indexed"|"recover-indexed"|"inspect-indexed"|"inspect-indexed-parser"|"inspect-indexed-pg"|"audit-indexed-retrieval"|"audit-indexed-mention-geometry"|"represent-indexed-source"|"advance-indexed-source"|"publish-deferred-enrichment"|"nominate-represented-source-work"|"inspect-deferred-discovery"|"resume-deferred-discovery"|"plan-indexed-acquisition-focus"|"retrieve-indexed-focus"|"plan-deferred-acquisition-focus"|"retrieve-deferred-focus"|"resume-indexed-retrieval"){return indexed_lifecycle::run(root,&a);}
    if matches!(op,"jmd-install-indexed"|"jmd-replay-indexed"|"jmd-plan-indexed"|"jmd-dispatch-indexed"|"jmd-referee-indexed"|"jmd-referee-indexed-legacy"|"jmd-referee-indexed-guarded"|"jmd-reopen-indexed-checked-product"|"jmd-compile-indexed"|"jmd-compile-indexed-batch"|"jmd-compile-indexed-factored-batch"|"jmd-execute-indexed-factored-batch"){return indexed_jmd::run(root,&a);}
    let mut s=load_state(root)?;
    match op{
        "extend-bounds"=>{
            if a.len()!=6||a[5]!="--commit"{return Err("extend-bounds DEPTH ATTEMPTS GRAPH_HOPS --commit".into());}
            let b=Bounds{article_depth:a[2].parse()?,max_attempts:a[3].parse()?,graph_hops:a[4].parse()?};
            if b.article_depth<s.bounds.article_depth||b.max_attempts<s.bounds.max_attempts||b.graph_hops<s.bounds.graph_hops{
                return Err("cannot shrink original campaign bounds".into());
            }
            s.bounds=b;save(root,&s)?;emit(json!({"bounds":s.bounds}))
        }
        "add-seed"=>{
            if a.len()!=4||a[3]!="--commit"{return Err("add-seed URL --commit".into());}
            let mut c=s.campaign();c.seed(a[2].clone());c.normalize_depths()?;s.update_campaign(c);save(root,&s)?;
            emit(json!({"seed":a[2],"candidate_only":true}))
        }
        "plan-pg"=>{
            if a.len()!=4||a[3]!="--commit"{return Err("plan-pg CAMPAIGN --commit".into());}
            if s.active.is_some(){return Err("finish active acquisition first".into());}
            if s.completed.difference(&s.discovery_v2_completed).next().is_some(){
                return Err("historical discovery upgrade held; no reacquisition".into());}
            let c=s.campaign();let g=s.graph()?;let db=load_database_config(None)?;
            let mut routing=s.frontier();
            if !s.associations.is_empty(){
                let formal=sensiblaw_pg_source_store::inspect_consumer_formal_frontier(&db,&s.consumer)?;
                routing.residuals=bind_original_event_dependencies(&routing.residuals,&g,&s.consumer,&formal)
                    .map_err(|e|format!("{e:?}"))?.0;
            }
            let Some(selection)=c.select(s.bounds,&routing,&g)? else{
                return emit(json!({"stop":true,"candidate_only":true}));};
            let head=sensiblaw_pg_source_store::inspect_native_candidate_campaign(&db,&s.consumer,&a[2])?;
            let receipt=json!({"schema":"slr.recursive-route-selection.v2","consumer_ref":s.consumer,
                "bounds":s.bounds,"selection":selection,"origin_witnesses":c.origins.get(&selection.route),
                "candidate_only":true,"proof_payment_created":false});
            let bytes=serde_json::to_vec(&receipt)?;let selection_ref=sha(&bytes);
            let dir=root.join("route-selections");fs::create_dir_all(&dir)?;
            let path=dir.join(format!("{selection_ref}.json"));
            if path.exists(){if fs::read(&path)?!=bytes{return Err("selection digest collision".into());}}
            else{write_atomic(&path,&bytes)?;}
            let pin=json!({"schema":"slr.native-candidate-acquisition-pin.v1","consumer_ref":s.consumer,
                "campaign_ref":a[2],"expected_sequence":head["sequence"],"expected_head_ref":head["head_ref"],
                "selection_ref":selection_ref});
            let dir=root.join("acquisition-pins");fs::create_dir_all(&dir)?;
            let bytes=serde_json::to_vec(&pin)?;let path=dir.join(format!("{}.json",sha(&bytes)));
            if !path.exists(){write_atomic(&path,&bytes)?;}
            emit(json!({"pin":path,"selection":receipt,"provider_called":false,"candidate_only":true}))
        }
        "next-pg"=>{
            if a.len()!=4||a[3]!="--acquire"{return Err("next-pg PIN_JSON --acquire".into());}
            let pin=value(Path::new(&a[2]))?;
            if pin["schema"]!="slr.native-candidate-acquisition-pin.v1"||pin["consumer_ref"]!=s.consumer{
                return Err("foreign acquisition pin".into());}
            let campaign=required(&pin,"campaign_ref")?;
            let sequence=pin["expected_sequence"].as_i64().ok_or("missing expected sequence")?;
            let head=required(&pin,"expected_head_ref")?;
            let selection_ref=required(&pin,"selection_ref")?;
            if selection_ref.len()!=64||!selection_ref.bytes().all(|b|b.is_ascii_hexdigit()){
                return Err("invalid selection digest".into());}
            let bytes=fs::read(root.join("route-selections").join(format!("{selection_ref}.json")))?;
            if sha(&bytes)!=selection_ref{return Err("original selection changed".into());}
            let v:Value=serde_json::from_slice(&bytes)?;
            let selection:Selection=serde_json::from_value(v["selection"].clone())?;
            if v["consumer_ref"]!=s.consumer{return Err("foreign original selection".into());}
            let already=s.outcomes.contains_key(&selection.route);
            if !already&&(v["bounds"]!=serde_json::to_value(s.bounds)?
                ||v["origin_witnesses"]!=serde_json::to_value(s.origins.get(&selection.route))?
                ||s.active.is_some()){
                return Err("changed local selection context or active acquisition".into());}
            let c=s.campaign();let db=load_database_config(None)?;
            let reservation=if already{
                sensiblaw_pg_source_store::reopen_native_candidate_acquisition(&db,&s.consumer,campaign,sequence,head,&bytes)?
            }else{
                sensiblaw_pg_source_store::reserve_native_candidate_acquisition(&db,&s.consumer,campaign,sequence,head,&bytes,90)?
            };
            let operation=required(&reservation,"operation_ref")?;
            let fence=reservation["fence"].as_i64().ok_or("missing fence")?;
            let result:Result<ArticlePacket,String>=if reservation["provider_call_required"]==true{
                if s.outcomes.contains_key(&selection.route){return Err("local outcome exists without committed PG outcome".into());}
                NativeArticleProvider{acquisition_authorized:true}.acquire(&selection.route)
            }else{serde_json::from_value(reservation["committed_outcome"]["result"].clone())?};
            if let Some(old)=s.outcomes.get(&selection.route){
                // Crash after local save: validate original outcome and do
                // not stage the same route or contact provider again.
                let matches=match (&result,old){
                    (Err(e),Outcome::Failed(f))=>e==f,
                    (Ok(p),Outcome::Acquired(k))=>p.reopen(&selection.route)?==*k
                        &&c.packets.get(k).is_some_and(|old|old.wikitext==p.wikitext&&old.links["rows"]==p.links["rows"]),
                    _=>false,
                };
                if !matches{return Err("local/PG acquisition outcome mismatch".into());}
                return emit(json!({"operation_ref":operation,"active":s.active,"exact_replay":true,"provider_called":false}));
            }
            let staged=c.stage(s.bounds,&selection,result.clone())?;
            let outcome=json!({"schema":"slr.native-candidate-acquisition-outcome.v1","route":selection.route,
                "selection_ref":selection_ref,"result":result,"candidate_only":true,"proof_payment_created":false});
            let recorded=sensiblaw_pg_source_store::record_native_candidate_acquisition(&db,&s.consumer,campaign,operation,fence,&outcome)?;
            s.update_campaign(staged);
            if matches!(s.outcomes.get(&selection.route),Some(Outcome::Acquired(_))){s.active=Some(selection.route.clone());}
            save(root,&s)?;
            emit(json!({"active":s.active,"acquisition":recorded,"provider_called":reservation["provider_call_required"],
                "expected_sequence":sequence,"expected_head_ref":head,"selection_ref":selection_ref,"candidate_only":true}))
        }
        "next"=>{
            if a.get(2).map(String::as_str)!=Some("--acquire"){return Err("explicit --acquire required".into());}
            if s.active.is_none(){
                // Upgrade previously completed discovery with the original
                // native receipts. Do not reacquire or regenerate parsing.
                let upgrade=s.completed.difference(&s.discovery_v2_completed).next().cloned();
                if let Some(route)=upgrade{
                    let dir=root.join("articles").join(sha(route.as_bytes()));
                    for name in ["prepared.json","final.json","render.html","discovery-reentry.json"]{
                        if !dir.join(name).is_file(){return Err(format!("historical discovery lacks {name}").into());}
                    }
                    s.active=Some(route);save(root,&s)?;
                    return emit(json!({"active":s.active,"historical_discovery_upgrade":true,
                        "report":s.campaign().report(s.bounds,&s.frontier())}));
                }
                let c=s.campaign();let g=s.graph()?;
                let mut routing=s.frontier();
                if !s.associations.is_empty(){
                    let db=load_database_config(None)?;
                    let formal=sensiblaw_pg_source_store::inspect_consumer_formal_frontier(&db,&s.consumer)?;
                    let (rows,audit)=bind_original_event_dependencies(&routing.residuals,&g,&s.consumer,&formal)
                        .map_err(|e|format!("{e:?}"))?;
                    routing.residuals=rows;
                    write_atomic(&root.join("event-anchor-audit.json"),&serde_json::to_vec(&audit)?)?;
                }
                let Some(selection)=c.select(s.bounds,&routing,&g)? else{
                    let db=load_database_config(None)?;
                    let wakes=sensiblaw_pg_source_store::inspect_recursive_formal_wakes(&db,&s.consumer)?;
                    return emit(json!({"stop":true,"acquisition_work_exhausted":true,
                        "proof_work_pending":wakes["pending_count"],"durable_admission_paid":false,
                        "report":c.report(s.bounds,&routing)}));
                };
                // Persist the original live gap and its checked path before
                // provider action. A timeout/replan keeps each historical
                // selection distinct and does not create a proof receipt.
                let selection_receipt=json!({"schema":"slr.recursive-route-selection.v2",
                    "consumer_ref":s.consumer,"bounds":s.bounds,"selection":selection,
                    "origin_witnesses":c.origins.get(&selection.route),"candidate_only":true,
                    "proof_payment_created":false});
                let bytes=serde_json::to_vec(&selection_receipt)?;
                let selections=root.join("route-selections");fs::create_dir_all(&selections)?;
                let history=selections.join(format!("{}.json",sha(&bytes)));
                if !history.exists(){write_atomic(&history,&bytes)?;}
                let result=NativeArticleProvider{acquisition_authorized:true}.acquire(&selection.route);
                let staged=c.stage(s.bounds,&selection,result)?;
                s.update_campaign(staged);
                if matches!(s.outcomes.get(&selection.route),Some(Outcome::Acquired(_))){
                    s.active=Some(selection.route.clone());
                }
                save(root,&s)?;
            }
            emit(json!({"active":s.active,"report":s.campaign().report(s.bounds,&s.frontier())}))
        }
        "reopen-discovery"=>{
            if a.len()!=4||a[3]!="--commit"{return Err("reopen-discovery ACQUIRED_ROUTE --commit".into());}
            if s.active.is_some(){return Err("finish active acquisition first".into());}
            let route=&a[2];
            if !s.completed.contains(route)||!matches!(s.outcomes.get(route),Some(Outcome::Acquired(_))){
                return Err("not a completed original acquisition".into());
            }
            let dir=root.join("articles").join(sha(route.as_bytes()));
            for name in ["prepared.json","final.json","render.html","discovery-reentry.json"]{
                if !dir.join(name).is_file(){return Err(format!("missing original {name}").into());}
            }
            s.active=Some(route.clone());
            save(root,&s)?;emit(json!({"active":s.active,"reuses_completed_native_parse":true}))
        }
        "prepare"=>{
            if a.len()!=7||a[6]!="--commit"{return Err("prepare PARSER VERSION MODEL CONFIG_JSON --commit".into());}
            let dir=active_dir(root,&s)?;fs::create_dir_all(&dir)?;
            let packet=s.packet()?;
            let route=required(&packet.receipt,"candidate_route")?;
            let html_path=dir.join("render.html");
            if !html_path.exists(){
                let (receipt,html,_)=fetch_selected_article_rendering(route,&packet.receipt)?;
                write_atomic(&dir.join("render-receipt.json"),&serde_json::to_vec(&receipt)?)?;
                write_atomic(&html_path,&html)?;
            }
            let html=fs::read(&html_path)?;
            let db=load_database_config(None)?;
            let identity=json!({"parser":a[2],"version":a[3],"model":a[4],"config":a[5]});
            let prepared_path=dir.join("prepared.json");
            let prepared=if prepared_path.exists(){
                let p=value(&prepared_path)?;
                if p["parser_identity"]!=identity{return Err("prepared parser identity changed".into());}
                let chart=article_chart(packet,&html)?;
                let (stored,text)=sensiblaw_pg_source_store::load_generic_text_source(&db,required(&p,"source_revision_ref")?)?;
                if stored.source_ref!=chart.source_ref||stored.acquisition_receipt_ref!=chart.acquisition_ref||
                    text!=chart.canonical_text||p["projection"]!=chart.projection{return Err("prepared chart replay mismatch".into());}
                p
            }else{
                let mut p=prepare_article_chart(&db,packet,&html,&a[2],&a[3],&a[4],&a[5],true)?;
                p["parser_identity"]=identity;
                write_atomic(&prepared_path,&serde_json::to_vec(&p)?)?;p
            };
            emit(json!({"directory":dir,"prepared":prepared}))
        }
        "search"=>{
            if a.len()!=5||a[4]!="--acquire"{return Err("search LANGUAGE MAX_NEW_SEARCHES --acquire".into());}
            let keys=search_workset(root,&s,&a[2])?;
            let mut l=s.ledger();
            let pending:Vec<_>=keys.into_iter().filter(|k|match l.searches.get(k){
                None=>true,Some(Ok(search))=>search.needs_page(),Some(Err(_))=>false
            }).collect();
            let budget:usize=a[3].parse()?;let progress=sensiblaw_core::progress::Progress::new("recursive-name-search","keys",Some(pending.len()));
            let mut n=0;for key in pending.iter().take(budget){l.search(key.clone(),true)?;put_record(root,"search",key,l.searches.get(key).ok_or("missing search result")?,false)?;n+=1;progress.update(n,"durable search attempt");}
            let remaining=pending.iter().filter(|k|match l.searches.get(*k){
                None=>true,Some(Ok(search))=>search.needs_page(),Some(Err(_))=>false
            }).count();
            progress.finish("bounded","candidate search pages only");emit(json!({"attempted":n,"remaining":remaining}))
        }
        "entity"=>{
            if a.len()!=4||a[3]!="--acquire"{return Err("entity MAX_NEW_ENTITIES --acquire".into());}
            let mut l=s.ledger();let mut candidates=BTreeMap::new();
            for (key,result) in &l.searches{if let Ok(r)=result{
                for (page,_) in r.checked_pages(key)?{
                    for hit in page["candidates"].as_array().ok_or("missing candidates")?{
                        candidates.entry(required(hit,"qid_candidate")?.to_owned()).or_insert_with(||key.clone());
                    }
                }
            }}
            // Include every acquired article subject, even if its own name
            // was not recognized as an unlinked mention. Reopen raw pageprops.
            let mut subjects=BTreeSet::new();
            for (_,p) in &s.packets{
                if let Some(q)=reopen_discovery_page_subject(&p.receipt,&p.discovery)?{subjects.insert(q);}
            }
            let pending_subjects:Vec<_>=subjects.into_iter().filter(|q|!l.entities.contains_key(q)).collect();
            let pending:Vec<_>=candidates.into_iter().filter(|(q,_)|!l.entities.contains_key(q)&&!pending_subjects.contains(q)).collect();
            let total=pending_subjects.len()+pending.len();
            let budget:usize=a[2].parse()?;let progress=sensiblaw_core::progress::Progress::new("recursive-entity-rdf","entities",Some(total));
            let mut n=0;
            for q in pending_subjects.iter().take(budget){
                l.entities.insert(q.clone(),fetch_latest_entity_rdf_revision_receipt(q).map_err(|e|e.to_string()));
                let record=l.entities.get(q).ok_or("missing subject result")?.clone().map(EntityCheckpoint::from);
                put_record(root,"entity",q,&record,true)?;n+=1;progress.update(n,"durable page subject candidate");
            }
            for (qid,key) in pending.iter().take(budget.saturating_sub(n)){l.fetch_entity(key,qid,true)?;let record=l.entities.get(qid).ok_or("missing entity result")?.clone().map(EntityCheckpoint::from);
                put_record(root,"entity",qid,&record,true)?;n+=1;progress.update(n,"durable entity attempt");}
            progress.finish("bounded","candidate entity only");emit(json!({"attempted":n,"remaining":total-n}))
        }
        "jmd-input"=>{
            if a.len()!=4||a[3]!="--acquire"{return Err("jmd-input MAX_NEW_ENTITIES --acquire".into());}
            let budget:usize=a[2].parse()?;let pending:Vec<_>=s.entities.iter().filter_map(|(q,r)|r.as_ref().ok().map(|e|(q.clone(),e.revision_id)))
                .filter(|(q,_)|!s.entity_json.contains_key(q)).collect();
            let progress=sensiblaw_core::progress::Progress::new("recursive-original-jmd-input","entities",Some(pending.len()));
            let mut n=0;for (qid,rev) in pending.iter().take(budget){
                let result=fetch_exact_entity_json(qid,*rev);
                match result{Ok((receipt,raw))=>{
                    let file=root.join("entities").join(format!("{qid}-{rev}.json"));
                    write_atomic(&file,&raw)?;s.entity_json.insert(qid.clone(),json!({"receipt":receipt,"file":file.file_name().unwrap().to_string_lossy()}));
                },Err(e)=>{s.entity_json.insert(qid.clone(),json!({"error":e.to_string(),"revision":rev}));}}
                put_record(root,"input",qid,s.entity_json.get(qid).ok_or("missing original input result")?,true)?;
                n+=1;progress.update(n,"durable original input attempt");
            }
            progress.finish("bounded","proof inputs only");emit(json!({"attempted":n,"remaining":pending.len()-n,
                "proof_inputs":s.entity_json.values().filter(|v|v["file"].as_str().is_some()).count()}))
        }
        "jmd-manifest"=>{
            if a.len()!=2{return Err("jmd-manifest takes no arguments".into());}
            let mut manifest=String::new();
            for (q,v) in &s.entity_json{if let Some(file)=v["file"].as_str(){
                let file=root.join("entities").join(file);let receipt=&v["receipt"];
                let rev=receipt["revision_id"].as_u64().ok_or("missing entity revision")?;
                let reopened=parse_exact_entity_json(q,rev,&fs::read(&file)?)?;
                if &reopened!=receipt{return Err("JMD input changed".into());}
                let absolute=fs::canonicalize(file)?;let p=absolute.to_str().ok_or("invalid manifest path")?;
                if p.contains('\t')||p.contains('\n'){return Err("unsafe manifest path".into());}
                manifest.push_str(&format!("{q}\t{p}\t{}\n",required(receipt,"entity_sha256")?));
            }}
            write_atomic(&root.join("jmd-input.tsv"),manifest.as_bytes())?;
            emit(json!({"proof_inputs":manifest.lines().count(),"manifest":root.join("jmd-input.tsv")}))
        }
        "jmd-next"=>{
            if a.len()!=3||!head_valid(&a[2]){return Err("jmd-next GOLDEN_HEAD".into());}
            let head=&a[2];let mut pending=0usize;let mut next=Value::Null;
            let mut checked=0usize;let mut held=0usize;let mut failed=0usize;
            for (qid,v) in &s.entity_json{
                if v["file"].as_str().is_none(){continue;}
                let rev=v["receipt"]["revision_id"].as_u64().ok_or("missing revision")?;
                let digest=required(&v["receipt"],"entity_sha256")?;
                let key=jmd_key(head,qid,rev,digest);
                match s.jmd_replays.get(&key).and_then(|v|v["status"].as_str()){
                    Some("checked")=>checked+=1,Some("held")=>held+=1,Some("execution_failed")=>failed+=1,
                    Some(_)=>return Err("unknown replay status".into()),
                    None=>{pending+=1;if next.is_null(){
                        let (path,_,_,_)=jmd_source(root,&s,qid)?;
                        next=json!({"qid":qid,"path":path,"revision":rev,"digest":digest,"key":key});
                    }}
                }
            }
            emit(json!({"next":next,"pending":pending,"checked":checked,"held":held,"execution_failed":failed,
                "input_failures":s.entity_json.values().filter(|v|v["file"].as_str().is_none()).count(),
                "independent_referee_paid":false}))
        }
        "jmd-record"=>{
            if a.len()!=6||!head_valid(&a[2]){return Err("jmd-record GOLDEN_HEAD QID EXIT_CODE REPORT_OR_LOG".into());}
            let head=&a[2];let qid=&a[3];let status:i32=a[4].parse()?;
            let (_,rev,digest,raw)=jmd_source(root,&s,qid)?;
            let key=jmd_key(head,qid,rev,&digest);let bytes=fs::read(&a[5])?;
            let mut receipt=if status==0||status==3{
                let report:Value=serde_json::from_slice(&bytes)?;
                let checked=validate_report(&raw,&report,qid,rev,&digest)?;
                if (status==0)!=(checked["status"]=="checked"){return Err("runner status mismatch".into());}
                checked
            }else{json!({"status":"execution_failed","independent_referee_paid":false,"world_truth_paid":false})};
            receipt["golden_head"]=json!(head);receipt["qid"]=json!(qid);receipt["revision"]=json!(rev);
            receipt["input_sha256"]=json!(digest);receipt["artifact_sha256"]=json!(sha(&bytes));
            receipt["exit_code"]=json!(status);
            let artifact=root.join("entities").join(format!("jmd-{}",sha(key.as_bytes())));
            if let Some(old)=s.jmd_replays.get(&key){
                if old!=&receipt||fs::read(&artifact)?!=bytes{return Err("conflicting replay; retain original receipt".into());}
            }else{
                // Only a committed keyed receipt freezes the artifact. An orphan from
                // interruption is not acknowledged work; retry may replace it.
                write_atomic(&artifact,&bytes)?;
                put_record(root,"replay",&key,&receipt,true)?;
            }
            emit(receipt)
        }
        "reenter"|"reenter-cas"=>{
            let cas=op=="reenter-cas";
            if !(if cas{a.len()==4&&a[3]=="--commit"}else{
                (a.len()==3&&a[2]=="--commit")||(a.len()==4&&a[3]=="--commit")
            }){
                return Err("reenter [HISTORICAL_PUBLICATION_JSON] --commit | reenter-cas PINNED_STEP_JSON --commit".into());
            }
            let (dir,html,p)=source_files(root,&s)?;
            let final_receipt=value(&dir.join("final.json"))?;
            let revision=required(&p,"source_revision_ref")?;
            let parser=required(&p,"parser_run_ref")?;
            if final_receipt["source_revision_ref"]!=revision||final_receipt["parser_run_ref"]!=parser
                ||final_receipt["canonical_bytes_reload_identically"]!=true||final_receipt["every_region_reloaded"]!=true
                ||final_receipt["candidate_pnf_reopen_complete"]!=true||final_receipt["candidate_only"]!=true
                ||final_receipt["creates_semantic_authority"]!=false{
                return Err("missing exact original candidate finalization".into());
            }
            let mut c=s.campaign();let mut g=s.graph()?;let db=load_database_config(None)?;
            let language=s.packet()?.receipt["site"].as_str().and_then(|s|s.strip_suffix(".wikipedia.org"))
                .ok_or("missing article language")?;
            let checkpoint=if cas{
                let v=value(Path::new(&a[2]))?;
                if v["schema"]!="slr.candidate-campaign-step.v1"||v["consumer_ref"]!=s.consumer
                    ||v["active_route"].as_str()!=s.active.as_deref()||v["source_revision_ref"]!=revision
                    ||v["parser_run_ref"]!=parser{return Err("foreign pinned campaign step".into());}
                let selection=required(&v,"selection_ref")?;
                if selection.len()!=64||!selection.bytes().all(|b|b.is_ascii_hexdigit()){
                    return Err("invalid selection digest".into());
                }
                let bytes=fs::read(root.join("route-selections").join(format!("{selection}.json")))?;
                if sha(&bytes)!=selection{return Err("changed original selection receipt".into());}
                let selected:Value=serde_json::from_slice(&bytes)?;
                if selected["schema"]!="slr.recursive-route-selection.v2"||selected["consumer_ref"]!=s.consumer
                    ||selected["selection"]["route"]!=v["active_route"]||selected["candidate_only"]!=true
                    ||selected["proof_payment_created"]!=false{return Err("foreign original selection receipt".into());}
                Some(v)
            }else{None};
            let receipt=if !cas&&a.len()==4{
                let pubn=value(Path::new(&a[2]))?;
                reenter_article_discovery(&db,&mut c,&mut g,s.packet()?,&html,revision,parser,
                    &s.consumer,required(&pubn,"numeric_run_ref")?,required(&pubn,"document_ref")?,
                    required(&pubn,"snapshot_ref")?,required(&pubn,"packet_sha256")?,language,&s.ledger())?
            }else{
                match reenter_article_source_report_with_checkpoint(&db,&mut c,&mut g,s.packet()?,&html,revision,parser,
                    &s.consumer,language,&s.ledger(),checkpoint.as_ref()){
                    Ok(receipt)=>receipt,
                    Err(e)=>{
                        // Guarded source transaction rejects pending work
                        // before commit; preserve the original cache invalidation.
                        if e.contains("original mention frontier still pending; rebuild workset and resume"){
                            let cache=dir.join(format!("search-workset-{}.json",sha(language.as_bytes())));
                            if cache.exists(){fs::remove_file(cache)?;}
                        }
                        return Err(e.into());
                    }
                }
            };
            let rows=receipt["mention_routes"]["rows"].as_array().ok_or("missing original mention routing rows")?;
            if receipt["page_subject_routes"]["status"]=="entity_pending" || rows.iter().any(|r|matches!(r["status"].as_str(),Some("search_pending"|"continuation_pending"))||
                r["alternatives"].as_array().is_some_and(|a|a.iter().any(|x|x["state"]=="entity_pending"))){
                // A changed original inventory must be reconsidered rather
                // than silently accepting a stale cached search workset.
                let language=s.packet()?.receipt["site"].as_str().and_then(|x|x.strip_suffix(".wikipedia.org"))
                    .ok_or("missing article language")?;
                let cache=dir.join(format!("search-workset-{}.json",sha(language.as_bytes())));
                if cache.exists(){fs::remove_file(cache)?;}
                return Err("original mention frontier still pending; rebuild workset and resume".into());
            }
            let receipt_path=dir.join("discovery-reentry.json");
            if receipt_path.exists(){
                let previous=fs::read(&receipt_path)?;
                let history=dir.join(format!("discovery-reentry-history-{}.json",sha(&previous)));
                if !history.exists(){write_atomic(&history,&previous)?;}
            }
            write_atomic(&receipt_path,&serde_json::to_vec(&receipt)?)?;
            s.update_campaign(c);s.associations=g.original_associations().cloned().collect();
            if let Some(route)=s.active.take(){s.discovery_v2_completed.insert(route.clone());s.completed.insert(route);}
            save(root,&s)?;emit(json!({"completed":s.completed.len(),"report":s.campaign().report(s.bounds,&s.frontier()),
                "proof_reentry_paid":false}))
        }
        "frontier"=>{
            // Only import exact residual coordinates from the established consumer;
            // refuse any status promotion in this acquisition-only driver.
            if a.len()!=3{return Err("frontier ORIGINAL_RESIDUAL_JSON".into());}
            let v=value(Path::new(&a[2]))?;
            if v["consumer_ref"]!=s.consumer{return Err("foreign consumer".into());}
            let rows:Vec<ProofResidual>=serde_json::from_value(v["residuals"].clone())?;
            if rows.iter().any(|r|r.status!=sensiblaw_proof_search_loop::frontier::ResidualStatus::Open){
                return Err("only open residual acquisition inputs accepted".into());
            }
            // Reopening original proof authority is external to this driver;
            // do not erase existing residuals through an untrusted import.
            let mut merged:BTreeMap<_,_>=s.residuals.iter().cloned().map(|r|(r.residual_ref.clone(),r)).collect();
            for r in rows{if let Some(old)=merged.get(&r.residual_ref){if old!=&r{return Err("conflicting residual".into());}}else{merged.insert(r.residual_ref.clone(),r);}}
            s.residuals=merged.into_values().collect();save(root,&s)?;emit(json!({"open":s.residuals.len()}))
        }
        "gap-audit"=>{
            if a.len()!=2{return Err("gap-audit takes no arguments".into());}
            let db=load_database_config(None)?;
            let g=s.graph()?;let mut routing=s.frontier();
            let formal=sensiblaw_pg_source_store::inspect_consumer_formal_frontier(&db,&s.consumer)?;
            let (residuals,binding)=bind_original_event_dependencies(&routing.residuals,&g,&s.consumer,&formal)
                .map_err(|e|format!("{e:?}"))?;
            routing.residuals=residuals;
            // Include acquired pages so an exercised route remains observable.
            let plan=g.plan(&[],&routing.residuals,&BTreeSet::new(),s.bounds.graph_hops)
                .map_err(|e|format!("{e:?}"))?;
            let mut verified=Vec::new();let mut completed=BTreeSet::new();let mut nominated=BTreeSet::new();
            let mut reentered_sources=BTreeMap::new();
            for route in &s.completed{
                let dir=root.join("articles").join(sha(route.as_bytes()));
                let prepared=value(&dir.join("prepared.json"))?;
                reentered_sources.insert(route.clone(),required(&prepared,"source_revision_ref")?.to_owned());
            }
            let mut historical=BTreeSet::new();
            let dir=root.join("route-selections");
            if dir.is_dir(){
                for file in fs::read_dir(&dir)?{
                    let path=file?.path();
                    if path.extension().and_then(|x|x.to_str())!=Some("json"){continue;}
                    let bytes=fs::read(&path)?;
                    if path.file_stem().and_then(|x|x.to_str())!=Some(sha(&bytes).as_str()){
                        return Err("historical selection digest changed".into());
                    }
                    let v:Value=serde_json::from_slice(&bytes)?;
                    if v["consumer_ref"]!=s.consumer||v["candidate_only"]!=true||v["proof_payment_created"]!=false{
                        return Err("foreign historical selection".into());
                    }
                    let selected=&v["selection"];
                    let route=required(selected,"route")?;
                    for w in selected["gap_witnesses"].as_array().ok_or("missing historical gap witnesses")?{
                        historical.insert((route.to_owned(),required(w,"residual_ref")?.to_owned(),
                            required(w,"proposition_ref")?.to_owned(),
                            serde_json::to_string(&w["nodes"])?,
                            serde_json::to_string(&w["observation_refs"])?));
                        // Check the exact historical path independently, not
                        // just whichever shortest path the expanded graph
                        // now chooses. New edges must not erase prior exercise.
                        let original=GapRoute{residual_ref:required(w,"residual_ref")?.into(),
                            proposition_ref:required(w,"proposition_ref")?.into(),
                            producer_class_ref:required(w,"producer_class_ref")?.into(),
                            jurisdiction_ref:serde_json::from_value(w["jurisdiction_ref"].clone())?,
                            authority_requirement_ref:serde_json::from_value(w["authority_requirement_ref"].clone())?,
                            route:Route{nodes:serde_json::from_value(w["nodes"].clone())?,
                                observation_refs:serde_json::from_value(w["observation_refs"].clone())?}};
                        let target=Node{kind:NodeKind::Article,reference:route.into()};
                        let anchor=original.route.nodes.first().filter(|n|n.kind==NodeKind::Event)
                            .and_then(|n|serde_json::from_str::<Vec<String>>(&n.reference).ok())
                            .and_then(|v|v.first().cloned());
                        if anchor.as_ref().zip(reentered_sources.get(route)).is_some_and(|(a,b)|a!=b)
                            &&routing.residuals.iter().any(|r|g.verify_gap_route(&original,r,&target,s.bounds.graph_hops)){
                            completed.insert(original.residual_ref.clone());
                        }

                    }
                }
            }
            for t in &plan.targets{
                if t.target.kind!=NodeKind::Article{continue;}
                for gap in &t.gaps{
                    if !routing.residuals.iter().any(|r|g.verify_gap_route(gap,r,&t.target,s.bounds.graph_hops)){continue;}
                    let acquired=matches!(s.outcomes.get(&t.target.reference),Some(Outcome::Acquired(_)));
                    let discovered=s.origins.contains_key(&t.target.reference);
                    let read=s.completed.contains(&t.target.reference);
                    let anchor=gap.route.nodes.first().filter(|n|n.kind==NodeKind::Event)
                        .and_then(|n|serde_json::from_str::<Vec<String>>(&n.reference).ok())
                        .and_then(|v|v.first().cloned());
                    let cross_source=anchor.as_ref().zip(reentered_sources.get(&t.target.reference))
                        .is_some_and(|(old,new)|old!=new);
                    let selected_for_gap=historical.contains(&(t.target.reference.clone(),gap.residual_ref.clone(),
                        gap.proposition_ref.clone(),serde_json::to_string(&gap.route.nodes)?,
                        serde_json::to_string(&gap.route.observation_refs)?));
                    if discovered{nominated.insert(gap.residual_ref.clone());}
                    
                    verified.push(json!({"residual_ref":gap.residual_ref,"proposition_ref":gap.proposition_ref,
                        "target":t.target.reference,"nodes":gap.route.nodes,"observation_refs":gap.route.observation_refs,
                        "nominated":discovered,"acquired":acquired,"native_discovery_complete":read,
                        "different_source_revision":cross_source,"historically_selected_for_this_gap":selected_for_gap}));
                }
            }
            emit(json!({"schema":"slr.recursive-original-gap-audit.v1","consumer_ref":s.consumer,
                "original_event_anchor_binding":binding,"open_residuals":routing.residuals.len(),
                "verified_article_paths":verified.len(),"verified_nominated_residuals":nominated,
                "verified_reentered_residuals":completed,"paths":verified,
                "open_gaps_without_anchor":plan.open_gaps_without_anchor,
                "anchored_gaps_without_target":plan.anchored_gaps_without_target,
                "candidate_only":true,"proof_payment_created":false,"world_truth_paid":false}))
        }
        "proof-reopen"=>{
            if a.len()!=8{return Err("proof-reopen RESIDUAL EVIDENCE REPO SHA PATH THREAD".into());}
            let residual=s.residuals.iter().find(|r|r.residual_ref==a[2]&&
                r.status==sensiblaw_proof_search_loop::frontier::ResidualStatus::Open)
                .ok_or("unknown open consumer residual")?;
            let locator=sensiblaw_pg_source_store::RefereeReceiptLocator{repo:a[4].clone(),sha:a[5].clone(),
                path:a[6].clone(),canonical_thread_id:a[7].clone()};
            let db=load_database_config(None)?;
            // PostgreSQL is the authority for pending wake history. Do not
            // acknowledge a wake via the local checkpoint before DB commit.
            let receipt=sensiblaw_pg_source_store::record_recursive_formal_wake_checked(
                &db,&s.consumer,&residual.residual_ref,&residual.proposition_ref,&a[3],&locator,Some(&sensiblaw_proof_search_loop::incremental_envelope::recompose_native_identity_projection))?;
            emit(receipt)
        }
        "proof-retry"=>{
            if a.len()!=3{return Err("proof-retry WAKE_REF".into());}
            let db=load_database_config(None)?;
            let prior=sensiblaw_pg_source_store::inspect_recursive_formal_wake(&db,&s.consumer,&a[2])?;
            let residual=s.residuals.iter().find(|r|Some(r.residual_ref.as_str())==prior["residual_ref"].as_str()
                && Some(r.proposition_ref.as_str())==prior["proposition_ref"].as_str()
                && r.status==sensiblaw_proof_search_loop::frontier::ResidualStatus::Open)
                .ok_or("wake no longer belongs to an open original residual")?;
            let v=&prior["referee_locator"];
            let locator=sensiblaw_pg_source_store::RefereeReceiptLocator{
                repo:required(v,"repo")?.into(),sha:required(v,"sha")?.into(),
                path:required(v,"path")?.into(),canonical_thread_id:required(v,"canonical_thread_id")?.into()};
            emit(sensiblaw_pg_source_store::record_recursive_formal_wake_checked(
                &db,&s.consumer,&residual.residual_ref,&residual.proposition_ref,
                required(&prior,"evidence_ref")?,&locator,Some(&sensiblaw_proof_search_loop::incremental_envelope::recompose_native_identity_projection))?)
        }
        "proof-use"=>{
            if a.len()!=3{return Err("proof-use LICENCE_REF".into());}
            let db=load_database_config(None)?;
            emit(sensiblaw_pg_source_store::revalidate_recursive_query_licence(&db,&s.consumer,&a[2],
                &sensiblaw_proof_search_loop::incremental_envelope::recompose_native_identity_projection)?)
        }
        "proof-withdraw"=>{
            if a.len()!=4{return Err("proof-withdraw LICENCE_REF REASON".into());}
            let db=load_database_config(None)?;
            emit(sensiblaw_pg_source_store::withdraw_recursive_query_licence(&db,&s.consumer,&a[2],&a[3])?)
        }
        "proof-wakes"=>{
            if a.len()!=2{return Err("proof-wakes takes no arguments".into());}
            let db=load_database_config(None)?;
            emit(sensiblaw_pg_source_store::inspect_recursive_formal_wakes(&db,&s.consumer)?)
        }
        "jmd-audit"=>{
            if a.len()!=3||!head_valid(&a[2]){return Err("jmd-audit GOLDEN_HEAD".into());}
            let mut n=0;let mut total=0;let mut held=0;
            for (qid,v) in &s.entity_json{
                if v["file"].as_str().is_none(){continue;}
                let (_,rev,digest,raw)=jmd_source(root,&s,qid)?;
                let key=jmd_key(&a[2],qid,rev,&digest);
                total+=1;
                if let Some(receipt)=s.jmd_replays.get(&key){
                    let bytes=fs::read(root.join("entities").join(format!("jmd-{}",sha(key.as_bytes()))))?;
                    if receipt["artifact_sha256"]!=sha(&bytes){return Err("golden replay artifact digest changed".into());}
                    if receipt["status"]!="execution_failed"{
                        let report:Value=serde_json::from_slice(&bytes)?;
                        let checked=validate_report(&raw,&report,qid,rev,&digest)?;
                        if checked.as_object().ok_or("invalid checked report")?.iter().any(|(k,v)|receipt.get(k)!=Some(v)){
                            return Err("golden replay receipt changed".into());
                        }
                    }
                    if receipt["status"]!="checked"{held+=1;}
                    n+=1;
                }
            }
            emit(json!({"audited":n,"inputs":total,"pending":total-n,"held_or_failed":held,
                "independent_referee_paid":false,"world_truth_paid":false}))
        }
        "report"=>{
            let search_failures=s.searches.iter().filter(|(_,r)|r.is_err()).count();
            let continuation_pending=s.searches.iter().filter(|(_,r)|r.as_ref().ok().is_some_and(|v|v.needs_page())).count();
            let continuation_failed=s.searches.iter().filter(|(_,r)|r.as_ref().ok().is_some_and(|v|v.continuation_error.is_some())).count();
            let entity_failures=s.entities.iter().filter(|(_,r)|r.is_err()).count();
            let jmd_input_failures=s.entity_json.values().filter(|v|v["file"].as_str().is_none()).count();
            emit(json!({"active":s.active,"completed_native_discovery":s.completed.len(),
            "acquisition_holds":{"historical_discovery_upgrade_pending":s.completed.difference(&s.discovery_v2_completed).count(),"search_failures":search_failures,"continuation_pending":continuation_pending,
                "continuation_failed":continuation_failed,"entity_failures":entity_failures,"jmd_input_failures":jmd_input_failures},
            "report":s.campaign().report(s.bounds,&s.frontier()),"golden_local_replays":s.jmd_replays,"historical_formal_wake_observations":s.formal_wake_observations,"golden_proof_reentry_paid":false}))
        }
        _=>Err("unknown operation".into())
    }
}

#[cfg(test)]
mod checkpoint_tests{
    use super::*;
    struct Scratch(PathBuf);
    impl Scratch{
        fn new()->Self{
            let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
            let p=std::env::temp_dir().join(format!("slr-ledger-test-{}-{nonce}",std::process::id()));
            fs::create_dir(&p).unwrap();Self(p)
        }
    }
    impl Drop for Scratch{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    fn legacy()->Value{
        json!({"schema":"slr.recursive-world-checkpoint.v1","consumer":"consumer:test",
            "bounds":{"article_depth":1,"max_attempts":2,"graph_hops":3},
            "origins":{},"outcomes":{},"packets":[],"associations":[],
            "searches":[[{"literal":"test","language":"en"},{"Err":"original provider failure"}]],
            "entities":[["Q1",{"Err":"original RDF failure"}]],"residuals":[],
            "active":null,"completed":[],"entity_json":{"Q1":{"error":"held","revision":7}},
            "jmd_replays":{"original-key":{"status":"held"}}})
    }
    #[test]
    fn migration_resume_and_keyed_write_leave_core_unchanged(){
        let dir=Scratch::new();let root=&dir.0;
        let bytes=serde_json::to_vec(&legacy()).unwrap();
        write_atomic(&root.join("state.json"),&bytes).unwrap();
        // Simulate interruption after the first durable migration record.
        create_ledger_dirs(root).unwrap();
        let key=SearchKey{literal:"test".into(),language:"en".into()};
        let row:Result<MentionSearch,String>=Err("original provider failure".into());
        put_record(root,"search",&key,&row,true).unwrap();
        let s=load_state(root).unwrap();
        assert_eq!(s.schema,"slr.recursive-world-checkpoint.v2");
        assert_eq!(s.searches.len(),1);assert_eq!(s.entities.len(),1);
        assert_eq!(s.entity_json["Q1"]["revision"],7);
        assert_eq!(s.jmd_replays["original-key"]["status"],"held");
        assert_eq!(fs::read(root.join(format!("state-v1-{}.json",sha(&bytes)))).unwrap(),bytes);
        let core=fs::read(root.join("state.json")).unwrap();
        let core_json:Value=serde_json::from_slice(&core).unwrap();
        assert!(core_json.get("searches").is_none()&&core_json.get("jmd_replays").is_none());
        let new_key=SearchKey{literal:"new".into(),language:"en".into()};
        put_record(root,"search",&new_key,&row,true).unwrap();
        let reopened=load_state(root).unwrap();assert_eq!(reopened.searches.len(),2);
        assert_eq!(fs::read(root.join("state.json")).unwrap(),core);
        let file=ledger_path(root,"search",&new_key).unwrap();
        let before=fs::read(&file).unwrap();
        put_record(root,"search",&new_key,&row,true).unwrap();
        assert_eq!(fs::read(&file).unwrap(),before);
        fs::rename(&file,ledger_dir(root,"search").join("foreign.json")).unwrap();
        assert!(load_state(root).is_err());
    }
    #[test]
    fn migration_refuses_conflicting_existing_record_without_advancing_marker(){
        let dir=Scratch::new();let root=&dir.0;
        let bytes=serde_json::to_vec(&legacy()).unwrap();
        write_atomic(&root.join("state.json"),&bytes).unwrap();
        create_ledger_dirs(root).unwrap();
        let key=SearchKey{literal:"test".into(),language:"en".into()};
        let bad:Result<MentionSearch,String>=Err("foreign".into());
        put_record(root,"search",&key,&bad,true).unwrap();
        assert!(load_state(root).is_err());
        assert_eq!(fs::read(root.join("state.json")).unwrap(),bytes);
    }
}
