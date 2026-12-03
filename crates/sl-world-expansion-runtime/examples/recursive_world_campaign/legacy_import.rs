//! Cold, explicit migration only. Source checkpoint bytes stay untouched.
use super::*;
use sensiblaw_pg_source_store::{CandidateImportManifest,CandidateImportEntry,CandidateImportRecord,
    IMPORT_MAX_RECORDS,IMPORT_MAX_BYTES,begin_native_candidate_import,put_native_candidate_import_records,
    seal_native_candidate_import,inspect_native_candidate_campaign};
use std::io::Read;
const CHUNK:usize=8*1024*1024;
type Entries=BTreeMap<(String,String),CandidateImportEntry>;

fn spool_record(spool:&Path,entries:&mut Entries,kind:&str,key:String,bytes:Vec<u8>)->Res<()>{
    if bytes.len()>IMPORT_MAX_BYTES{return Err(format!("oversized logical record {kind}/{key}; hold migration").into());}
    let r=CandidateImportRecord{kind:kind.into(),key,bytes};
    let e=r.entry();let path=spool.join("payloads").join(&e.sha256);
    if path.exists(){if fs::read(&path)?!=r.bytes{return Err("spool content digest conflict".into());}}
    else{write_atomic(&path,&r.bytes)?;}
    if entries.insert((e.kind.clone(),e.key.clone()),e).is_some(){return Err("duplicate legacy record key".into());}
    Ok(())
}
fn logical(spool:&Path,entries:&mut Entries,field:&str,key:Value,value:&Value)->Res<()>{
    spool_record(spool,entries,"state",serde_json::to_string(&json!([field,key]))?,serde_json::to_vec(value)?)
}
fn archive_file(root:&Path,path:&Path,spool:&Path,entries:&mut Entries)->Res<()>{
    let name=path.strip_prefix(root)?.to_str().ok_or("non-UTF8 legacy artifact path")?;
    let before=fs::symlink_metadata(path)?;
    if !before.is_file(){return Err("legacy artifact must be a regular file".into());}
    let mut f=fs::File::open(path)?;let mut hasher=Sha256::new();let mut total=0_u64;let mut n=0_u64;
    loop{
        let mut buf=Vec::new();(&mut f).take(CHUNK as u64).read_to_end(&mut buf)?;
        if buf.is_empty(){break;}
        hasher.update(&buf);total=total.checked_add(buf.len() as u64).ok_or("artifact length overflow")?;
        spool_record(spool,entries,"artifact",serde_json::to_string(&json!([name,"chunk",n]))?,buf)?;
        n=n.checked_add(1).ok_or("artifact chunk overflow")?;
    }
    let after=fs::symlink_metadata(path)?;
    if !after.is_file()||total!=before.len()||after.len()!=before.len()||after.modified()?!=before.modified()?{
        return Err("legacy artifact changed during migration plan".into());}
    spool_record(spool,entries,"artifact",serde_json::to_string(&json!([name,"file"]))?,
        serde_json::to_vec(&json!({"relative_path":name,"sha256":format!("{:x}",hasher.finalize()),
            "byte_count":total,"chunk_count":n,"chunk_size":CHUNK}))?)
}
fn archive_tree(root:&Path,path:&Path,spool:&Path,entries:&mut Entries)->Res<()>{
    let meta=fs::symlink_metadata(path)?;
    if meta.is_dir(){
        let mut children=fs::read_dir(path)?.map(|x|x.map(|e|e.path())).collect::<Result<Vec<_>,_>>()?;
        children.sort();
        for p in children{archive_tree(root,&p,spool,entries)?;}
    }else if meta.is_file(){archive_file(root,path,spool,entries)?;}
    else{return Err(format!("unsupported legacy artifact {}",path.display()).into());}
    Ok(())
}
fn ledger_record<K:Ord+Serialize+serde::de::DeserializeOwned,V:Serialize+serde::de::DeserializeOwned>(
    root:&Path,spool:&Path,entries:&mut Entries,kind:&str,legacy:&BTreeMap<K,V>,v2:bool)->Res<()>{
    let dir=ledger_dir(root,kind);
    let mut seen=BTreeSet::new();
    if dir.exists(){
        for e in fs::read_dir(&dir)?{
            let p=e?.path();
            if p.extension().and_then(|s|s.to_str())!=Some("json"){continue;}
            if !fs::symlink_metadata(&p)?.is_file(){return Err("nonregular keyed ledger".into());}
            let raw=fs::read(&p)?;
            let (k,v):(K,V)=serde_json::from_slice(&raw)?;
            if ledger_path(root,kind,&k)?!=p||!seen.insert(serde_json::to_string(&k)?){
                return Err("legacy ledger key/path mismatch".into());}
            if !v2{
                let old=legacy.get(&k).ok_or("foreign partially migrated ledger key")?;
                if serde_json::to_value(old)?!=serde_json::to_value(&v)?{return Err("conflicting partial v1 migration".into());}
            }
            spool_record(spool,entries,kind,serde_json::to_string(&k)?,raw)?;
        }
    }else if v2{return Err("missing v2 keyed ledger directory".into());}
    if v2&&!legacy.is_empty(){return Err("ambiguous v2 inline ledger".into());}
    if !v2{
        for (k,v) in legacy{
            let key=serde_json::to_string(k)?;
            if !seen.contains(&key){spool_record(spool,entries,kind,key,serde_json::to_vec(&(k,v))?)?;}
        }
    }
    Ok(())
}
fn unique_map<K:Ord,V>(rows:Vec<(K,V)>)->Res<BTreeMap<K,V>>{
    let count=rows.len();let m=rows.into_iter().collect::<BTreeMap<_,_>>();
    if count!=m.len(){return Err("duplicate inline legacy ledger key".into());}Ok(m)
}
fn build_plan(root:&Path,spool:&Path,head:&Value)->Res<CandidateImportManifest>{
    let raw=fs::read(root.join("state.json"))?;
    let state_sha=sha(&raw);
    let original:Value=serde_json::from_slice(&raw)?;
    let s:State=serde_json::from_value(original.clone())?;
    let v2=match s.schema.as_str(){
        "slr.recursive-world-checkpoint.v1"=>false,
        "slr.recursive-world-checkpoint.v2"=>true,
        _=>return Err("unknown legacy schema".into())};
    if head["consumer_ref"]!=s.consumer{return Err("foreign legacy campaign".into());}
    // Cold validation, not a new semantic producer. Original graph and
    // packet inverses must reopen; historical failure/hold rows stay intact.
    s.graph()?;
    for (k,p) in &s.packets{
        if p.reopen(required(&p.receipt,"candidate_route")?)?!=*k{return Err("legacy packet key mismatch".into());}
    }
    fs::create_dir_all(spool.join("payloads"))?;
    let mut entries=Entries::new();
    for (field,v) in original.as_object().ok_or("legacy state not object")?{
        match field.as_str(){
            // Keyed ledgers handled separately, including partial v1 imports.
            "searches"|"entities"|"entity_json"|"jmd_replays"=>{},
            "origins"|"outcomes"|"formal_wake_observations"=>{
                for (k,row) in v.as_object().ok_or("expected legacy state map")?{
                    logical(spool,&mut entries,field,json!(k),row)?;
                }
            }
            "packets"=>{
                for row in v.as_array().ok_or("expected legacy packet pairs")?{
                    let pair=row.as_array().filter(|x|x.len()==2).ok_or("invalid legacy packet pair")?;
                    logical(spool,&mut entries,field,pair[0].clone(),&pair[1])?;
                }
            }
            "associations"|"residuals"=>{
                for row in v.as_array().ok_or("expected legacy incidence/residual array")?{
                    let k=if field=="associations"{required(&row["observation"],"request_ref")?}
                        else{required(row,"residual_ref")?};
                    logical(spool,&mut entries,field,json!(k),row)?;
                }
            }
            "completed"|"discovery_v2_completed"=>{
                for row in v.as_array().ok_or("expected legacy completion set")?{
                    if !row.is_string(){return Err("invalid legacy completed route".into());}
                    logical(spool,&mut entries,field,row.clone(),row)?;
                }
            }
            _=>logical(spool,&mut entries,field,Value::Null,v)?,
        }
    }
    let searches=unique_map(s.searches)?;let entities=unique_map(s.entities)?;
    ledger_record(root,spool,&mut entries,"search",&searches,v2)?;
    ledger_record(root,spool,&mut entries,"entity",&entities,v2)?;
    ledger_record(root,spool,&mut entries,"input",&s.entity_json,v2)?;
    ledger_record(root,spool,&mut entries,"replay",&s.jmd_replays,v2)?;
    // Preserve the exact original state, provider/selection files, historical
    // proof inputs, failed receipts and any other retained artifacts. Chunked
    // bytes are archive evidence only, never the live canonical graph.
    for e in fs::read_dir(root)?{
        let path=e?.path();let name=path.file_name().and_then(|s|s.to_str()).ok_or("invalid legacy path")?;
        if matches!(name,"operator-v2.lock"|"runner.lock"){continue;}
        archive_tree(root,&path,spool,&mut entries)?;
    }
    if sha(&fs::read(root.join("state.json"))?)!=state_sha{return Err("state changed while planning migration".into());}
    let m=CandidateImportManifest{header:json!({"schema":"slr.candidate-campaign-import.v1","candidate_only":true,
        "activation_paid":false,"consumer_ref":s.consumer,"campaign_ref":head["campaign_ref"],
        "expected_sequence":head["sequence"],"expected_head_ref":head["head_ref"],"genesis_ref":head["genesis_ref"],
        "state_schema":s.schema,"original_state_sha256":state_sha}),entries:entries.into_values().collect()};
    m.identity()?;Ok(m)
}

pub(super) fn run(root:&Path,a:&[String])->Res<()>{
    match a[1].as_str(){
        "pg-import-plan"=>{
            if a.len()!=5||a[4]!="--commit"{return Err("pg-import-plan CAMPAIGN EXTERNAL_SPOOL --commit".into());}
            let spool=PathBuf::from(&a[3]);
            // Reject a spool under the original campaign before mkdir.
            if spool.exists()&&fs::canonicalize(&spool)?.starts_with(fs::canonicalize(root)?){
                return Err("migration spool must be outside original campaign root".into());}
            if !spool.exists(){
                let parent=spool.parent().filter(|p|!p.as_os_str().is_empty()).unwrap_or(Path::new("."));
                if fs::canonicalize(parent)?.starts_with(fs::canonicalize(root)?){return Err("spool inside campaign".into());}
                fs::create_dir(&spool)?;
            }
            let spool=fs::canonicalize(&spool)?;
            if spool.starts_with(fs::canonicalize(root)?){return Err("spool inside campaign".into());}
            let s:Value=serde_json::from_slice(&fs::read(root.join("state.json"))?)?;
            let db=load_database_config(None)?;
            let head=inspect_native_candidate_campaign(&db,required(&s,"consumer")?,&a[2])?;
            let m=build_plan(root,&spool,&head)?;
            let bytes=serde_json::to_vec(&m)?;let path=spool.join("manifest.json");
            if path.exists(){if fs::read(&path)?!=bytes{return Err("existing spool has different manifest".into());}}
            else{write_atomic(&path,&bytes)?;}
            emit(json!({"manifest":path,"manifest_ref":m.identity()?,"entries":m.entries.len(),
                "original_state_unchanged":true,"activation_paid":false}))
        }
        "pg-import-batch"=>{
            if a.len()!=5||a[4]!="--commit"{return Err("pg-import-batch SPOOL START_ORDINAL --commit".into());}
            let spool=Path::new(&a[2]);
            let m:CandidateImportManifest=serde_json::from_slice(&fs::read(spool.join("manifest.json"))?)?;
            let start:usize=a[3].parse()?;
            if start>=m.entries.len(){return Err("import ordinal out of bounds".into());}
            let db=load_database_config(None)?;begin_native_candidate_import(&db,&m)?;
            let mut total=0_usize;let mut rows=Vec::new();
            for e in m.entries.iter().skip(start).take(IMPORT_MAX_RECORDS){
                let n=usize::try_from(e.byte_count)?;
                if total.checked_add(n).ok_or("import byte overflow")?>IMPORT_MAX_BYTES{break;}
                let r=CandidateImportRecord{kind:e.kind.clone(),key:e.key.clone(),bytes:fs::read(spool.join("payloads").join(&e.sha256))?};
                if r.entry()!=*e{return Err("spooled payload changed".into());}
                total+=n;rows.push(r);
            }
            let mut receipt=put_native_candidate_import_records(&db,&m,&rows)?;
            receipt["next_ordinal"]=json!(start+rows.len());receipt["total_entries"]=json!(m.entries.len());
            emit(receipt)
        }
        "pg-import-seal"=>{
            if a.len()!=4||a[3]!="--commit"{return Err("pg-import-seal SPOOL --commit".into());}
            let m:CandidateImportManifest=serde_json::from_slice(&fs::read(Path::new(&a[2]).join("manifest.json"))?)?;
            // No activation if the operator changed original core meanwhile.
            if sha(&fs::read(root.join("state.json"))?)!=required(&m.header,"original_state_sha256")?{
                return Err("original state changed after migration plan".into());}
            let db=load_database_config(None)?;
            begin_native_candidate_import(&db,&m)?;
            emit(seal_native_candidate_import(&db,&m)?)
        }
        _=>Err("unknown legacy import operation".into()),
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    struct Scratch(PathBuf);
    impl Drop for Scratch{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    fn scratch()->Scratch{
        let p=std::env::temp_dir().join(format!("slr-pg-import-{}-{}",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir(&p).unwrap();Scratch(p)
    }
    fn head()->Value{json!({"consumer_ref":"c","campaign_ref":"g","sequence":0,"head_ref":"h0","genesis_ref":"genesis"})}
    fn v1()->Value{json!({"schema":"slr.recursive-world-checkpoint.v1","consumer":"c",
        "bounds":{"article_depth":1,"max_attempts":2,"graph_hops":3},"origins":{},"outcomes":{},"packets":[],
        "associations":[],"residuals":[],"active":null,"completed":[],
        "searches":[[{"literal":"x","language":"en"},{"Err":"held"}]],"entities":[],"entity_json":{},"jmd_replays":{}})}
    #[test] fn original_v1_and_v2_keyed_bytes_are_retained(){
        let tmp=scratch();let root=tmp.0.join("root");fs::create_dir(&root).unwrap();
        let bytes=serde_json::to_vec(&v1()).unwrap();fs::write(root.join("state.json"),&bytes).unwrap();
        fs::write(root.join("original.bin"),[0,1,255]).unwrap();
        let spool=tmp.0.join("spool1");let first=build_plan(&root,&spool,&head()).unwrap();
        assert_eq!(first,build_plan(&root,&spool,&head()).unwrap());
        assert_eq!(fs::read(root.join("state.json")).unwrap(),bytes);
        let archive=first.entries.iter().find(|e|e.kind=="artifact"&&e.key=="[\"original.bin\",\"chunk\",0]").unwrap();
        assert_eq!(fs::read(spool.join("payloads").join(&archive.sha256)).unwrap(),vec![0,1,255]);
        load_state(&root).unwrap();
        let key=SearchKey{literal:"x".into(),language:"en".into()};
        let original=fs::read(ledger_path(&root,"search",&key).unwrap()).unwrap();
        let spool=tmp.0.join("spool2");let second=build_plan(&root,&spool,&head()).unwrap();
        let entry=second.entries.iter().find(|e|e.kind=="search").unwrap();
        assert_eq!(fs::read(spool.join("payloads").join(&entry.sha256)).unwrap(),original);
        assert_ne!(first.identity().unwrap(),second.identity().unwrap());
    }
    #[test] fn partial_v1_conflict_is_refused_without_changing_checkpoint(){
        let tmp=scratch();let root=tmp.0.join("root");fs::create_dir(&root).unwrap();
        let bytes=serde_json::to_vec(&v1()).unwrap();fs::write(root.join("state.json"),&bytes).unwrap();
        create_ledger_dirs(&root).unwrap();
        let key=SearchKey{literal:"x".into(),language:"en".into()};
        let wrong:Result<MentionSearch,String>=Err("foreign".into());put_record(&root,"search",&key,&wrong,true).unwrap();
        assert!(build_plan(&root,&tmp.0.join("spool"),&head()).is_err());
        assert_eq!(fs::read(root.join("state.json")).unwrap(),bytes);
    }
}
