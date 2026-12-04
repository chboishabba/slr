//! Explicit bounded replay of one sealed indexed source entity. No legacy state.
use super::*;
use sensiblaw_pg_source_store::{install_indexed_jmd_checkpoint,read_indexed_jmd_entity,
 read_indexed_jmd_input,record_indexed_jmd_input,read_indexed_jmd_replay,record_indexed_jmd_replay,plan_indexed_jmd_registered_work};
use std::process::{Command,Stdio};
fn check_head(golden:&Path,head:&str)->Res<()>{
 if !head_valid(head){return Err("invalid golden head".into());}
 let git=|args:&[&str]|->Res<Vec<u8>>{
   let o=Command::new("timeout").args(["--kill-after=1s","5s","git"]).args(args).current_dir(golden).output()?;
   if !o.status.success(){return Err("golden checkout inspection failed".into());}Ok(o.stdout)
 };
 if String::from_utf8(git(&["rev-parse","HEAD"])?)?.trim()!=head||!git(&["status","--porcelain","--untracked-files=normal"])?.is_empty(){
    return Err("golden checkout is not exact and clean".into());
 }Ok(())
}
fn checked(raw:&Value,b:&[u8],q:&str,rev:u64,digest:&str,status:i32)->Res<Value>{
 let report:Value=serde_json::from_slice(b)?;
 let result=validate_report(raw,&report,q,rev,digest)?;
 if !matches!(status,0|3)||(status==0)!=(result["status"]=="checked"){return Err("golden runner status mismatch".into());}
 Ok(result)
}
pub(super) fn run(root:&Path,a:&[String])->Res<()>{
 let db=load_database_config(None)?;
 if a[1]=="jmd-install-indexed"{
   if a.len()!=3||a[2]!="--commit"{return Err("jmd-install-indexed --commit".into());}
   install_indexed_jmd_checkpoint(&db)?;return emit(json!({"installed":true,"proof_payment_created":false}));
 }
 if matches!(a[1].as_str(),"jmd-compile-indexed-batch"|"jmd-compile-indexed-factored-batch"){
   let factored=a[1]=="jmd-compile-indexed-factored-batch";
   if a.len()<10||a.last().map(String::as_str)!=Some("--commit"){
     return Err("jmd-compile-indexed-batch CONSUMER CAMPAIGN OPERATION QID REV GOLDEN_HEAD WORK_REF... --commit".into());
   }
   let rev:u64=a[6].parse()?;
   use sensiblaw_world_expansion_runtime::jmd_demand_source::{prepare_indexed_entity_batch,prepare_indexed_entity_batch_factored};
   let (sources,manifest)=if factored{
       prepare_indexed_entity_batch_factored(&db,&a[2],&a[3],&a[4],&a[5],rev,&a[7],&a[8..a.len()-1])?
   }else{
       prepare_indexed_entity_batch(&db,&a[2],&a[3],&a[4],&a[5],rev,&a[7],&a[8..a.len()-1])?
   };
   let filename=|h:&str|if factored{format!("Jmd_{h}.lean")}else{format!("{h}.lean")};
   let parent=root.join("jmd-entity-candidate-batches");fs::create_dir_all(&parent)?;
   let bytes=serde_json::to_vec_pretty(&manifest)?;
   let dir=parent.join(sha(&bytes));
   let verify=|path:&Path|->Res<()>{
     if fs::read(path.join("manifest.json"))?!=bytes{return Err("conflicting batch manifest".into());}
     for (h,s) in &sources{
       if fs::read(path.join(filename(h)))?!=s.as_bytes(){return Err("conflicting batch source".into());}
     }
     if fs::read_dir(path)?.count()!=sources.len()+1{return Err("unexpected batch file".into());}
     Ok(())
   };
   if !dir.exists(){
     let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos();
     let stage=parent.join(format!(".stage-{}-{nonce}",std::process::id()));
     fs::create_dir(&stage)?;
     let result=(||->Res<()>{
       for (h,s) in &sources{write_atomic(&stage.join(filename(h)),s.as_bytes())?;}
       write_atomic(&stage.join("manifest.json"),&bytes)?;
       verify(&stage)?;
       match fs::rename(&stage,&dir){
         Ok(())=>(),
         Err(e)=>{if !dir.exists(){return Err(e.into());}verify(&dir)?;}
       }
       fs::File::open(&parent)?.sync_all()?;
       Ok(())
     })();
     if stage.exists(){fs::remove_dir_all(&stage)?;}
     result?;
   }
   verify(&dir)?;
   return emit(json!({"status":"entity_candidate_batch_published","directory":dir,
       "manifest":manifest,"proof_payment_created":false}));
 }
 if a[1]=="jmd-compile-indexed"{
   use sensiblaw_world_expansion_runtime::jmd_demand_source::prepare_indexed_candidate;
   if !matches!(a.len(),8|9)||a.last().map(String::as_str)!=Some("--commit"){
     return Err("jmd-compile-indexed CONSUMER CAMPAIGN OPERATION WORK_REF GOLDEN_HEAD [STATEMENT_JSON] --commit".into());
   }
   let (c,g,op,work,head)=(&a[2],&a[3],&a[4],&a[5],&a[6]);
   let legacy=if a.len()==9{Some(fs::read(&a[7])?)}else{None};
   let (source,receipt)=prepare_indexed_candidate(&db,c,g,op,work,head,legacy.as_deref())?;
   let dir=root.join("jmd-demand-candidates").join(sha(&serde_json::to_vec(&receipt)?));
   fs::create_dir_all(&dir)?;
   let lean=dir.join("DemandPremise.lean");let manifest=dir.join("manifest.json");
   let manifest_bytes=serde_json::to_vec_pretty(&receipt)?;
   for (path,bytes) in [(&lean,source.as_bytes()),(&manifest,manifest_bytes.as_slice())]{
     if path.exists(){if fs::read(path)?!=bytes{return Err("conflicting JMD source candidate".into());}}
     else{write_atomic(path,bytes)?;}
   }
   return emit(json!({"status":"demand_source_candidate","lean_path":lean,"manifest_path":manifest,"receipt":receipt}));
 }
 if a[1]=="jmd-referee-indexed"{
   if a.len()!=6||a[5]!="--commit"{return Err("jmd-referee-indexed CONSUMER CAMPAIGN WORK_REF --commit".into());}
   return emit(sensiblaw_pg_source_store::record_native_registered_jmd_referee(&db,&a[2],&a[3],&a[4])?);
 }
 if a[1]=="jmd-plan-indexed"{
   if a.len()!=6{return Err("jmd-plan-indexed CONSUMER CAMPAIGN OPERATION GOLDEN_HEAD".into());}
   return emit(plan_indexed_jmd_registered_work(&db,&a[2],&a[3],&a[4],&a[5])?);
 }
 if a[1]=="jmd-dispatch-indexed"{
   if a.len()!=8||a[7]!="--commit"{return Err("jmd-dispatch-indexed CONSUMER CAMPAIGN OPERATION GOLDEN_ROOT GOLDEN_HEAD --commit".into());}
   let plan=plan_indexed_jmd_registered_work(&db,&a[2],&a[3],&a[4],&a[6])?;
   let jobs=plan["jobs"].as_array().ok_or("missing indexed jobs")?;
   // Prefer source acquisition, then one uncached replay. Cached artifacts
   // remain outstanding for independent admission, not endlessly re-executed.
   let next=jobs.iter().find(|j|j["phase"]=="acquire").or_else(||jobs.iter().find(|j|j["phase"]=="replay"));
   let Some(job)=next else{return emit(json!({"status":"no_uncached_registered_replay","plan":plan,"proof_payment_created":false,"formal_closure_paid":false}));};
   let q=required(job,"qid")?;
   let pin=read_indexed_jmd_entity(&db,&a[2],&a[3],&a[4],q)?;
   if pin["revision"]!=job["revision"]{
     return emit(json!({"status":"held_foreign_sealed_revision","job":job,"pin":pin,"proof_payment_created":false}));
   }
   let rev=job["revision"].as_u64().ok_or("missing planned revision")?;
   if job["phase"]=="acquire"{
     let (receipt,bytes)=fetch_exact_entity_json(q,rev)?;
     record_indexed_jmd_input(&db,&a[2],q,rev,&bytes)?;
     return emit(json!({"status":"input_checkpointed","job":job,"receipt":receipt,
       "independent_referee_paid":false,"proof_payment_created":false}));
   }
   return replay(root,&db,&a[2],&a[3],&a[4],q,&a[5],&a[6],Some(job));
 }
 if a.len()!=9||a[8]!="--commit"{return Err("jmd-replay-indexed CONSUMER CAMPAIGN OPERATION QID GOLDEN_ROOT GOLDEN_HEAD --commit".into());}
 replay(root,&db,&a[2],&a[3],&a[4],&a[5],&a[6],&a[7],None)
}
fn replay(root:&Path,db:&sensiblaw_pg_source_store::DatabaseConfig,c:&str,g:&str,op:&str,q:&str,golden_root:&str,head:&str,job:Option<&Value>)->Res<()>{
 if !head_valid(head){return Err("invalid golden head".into());}
 let pin=read_indexed_jmd_entity(db,c,g,op,q)?;
 let rev=pin["revision"].as_u64().ok_or("missing pinned entity revision")?;
 if job.is_some_and(|j|j["revision"].as_u64()!=Some(rev)){return Err("changed dispatched entity revision".into());}
 let (bytes,acquired)=match read_indexed_jmd_input(db,c,q,rev)?{
   Some(b)=>(b,false),
   None=>{if job.is_some(){return Err("dispatch replay requires durable input".into());}let (_,b)=fetch_exact_entity_json(q,rev)?;
      parse_exact_entity_json(q,rev,&b)?;
      record_indexed_jmd_input(db,c,q,rev,&b)?;(b,true)}
 };
 let original=parse_exact_entity_json(q,rev,&bytes)?;
 let digest=sha(&bytes);
 if original["entity_sha256"]!=digest{return Err("original input digest mismatch".into());}
 let raw:Value=serde_json::from_slice(&bytes)?;
 let mut reused=true;
 let (status,artifact)=if let Some(p)=read_indexed_jmd_replay(db,c,q,rev,head,&digest)?{p}else{
   reused=false;
   let golden=fs::canonicalize(golden_root)?;
   check_head(&golden,head)?;
   let dir=fs::canonicalize(root)?.join("jmd-indexed-attempts");
   fs::create_dir_all(&dir)?;
   let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos();
   let dir=dir.join(format!("{}-{}",std::process::id(),nonce));fs::create_dir(&dir)?;
   let input=dir.join("input.json");let report=dir.join("report.json");
   write_atomic(&input,&bytes)?;
   let log=fs::File::create(dir.join("runner.log"))?;
   let status=Command::new("timeout").args(["--kill-after=2s","75s","lake","env","lean","--run","tools/JmdAllPropertiesRunner.lean"])
       .arg(q).arg(&input).arg(&digest).arg(&report).current_dir(&golden)
       .stdin(Stdio::null()).stdout(Stdio::from(log.try_clone()?)).stderr(Stdio::from(log)).status()?.code().unwrap_or(-1);
   check_head(&golden,head)?;
   if !matches!(status,0|3){
      return emit(json!({"status":"execution_failed","exit_code":status,"attempt_dir":dir,"pin":pin,
       "retryable":true,"independent_referee_paid":false,"proof_payment_created":false,"world_truth_paid":false}));
   }
   if fs::metadata(&report)?.len()>64*1024*1024{return Err("JMD artifact exceeds byte cap".into());}
   let b=fs::read(&report)?;
   checked(&raw,&b,q,rev,&digest,status)?;
   record_indexed_jmd_replay(db,c,q,rev,head,&digest,status,&b)?;
   (status,b)
 };
 let mut receipt=checked(&raw,&artifact,q,rev,&digest,status)?;
 receipt["pin"]=pin;receipt["golden_head"]=json!(head);receipt["input_sha256"]=json!(digest);
 receipt["artifact_sha256"]=json!(sha(&artifact));receipt["exact_replay"]=json!(reused);
 receipt["input_acquired"]=json!(acquired);receipt["proof_payment_created"]=json!(false);
 receipt["registered_job"]=json!(job);receipt["automatic_dispatch_paid"]=json!(job.is_some());receipt["candidate_only"]=json!(true);
 emit(receipt)
}
