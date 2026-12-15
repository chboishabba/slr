//! Explicit bounded replay of one sealed indexed source entity. No legacy state.
use super::*;
use sensiblaw_pg_source_store::{install_indexed_jmd_checkpoint,read_indexed_jmd_entity,read_indexed_jmd_entity_revision,
 read_indexed_jmd_input,record_indexed_jmd_input,read_indexed_jmd_replay,record_indexed_jmd_replay,plan_indexed_jmd_registered_work};
use std::process::{Command,Stdio};

/// Reuse DASHI's existing lock; never update it or realize a new compiler in
/// a bounded work unit. A missing local Nix realization is an explicit hold.
const DASHI_NIX_LEAN_FLAKE:&str="github:chboishabba/dashi_agda/57e509d29202b85cbea10964911bd100fa818d81";
struct NixLeanEnvironment{
    executable:std::path::PathBuf,
    search_roots:Vec<std::path::PathBuf>,
    identity:Value,
}
fn nix_observe(args:&[&str])->Res<Vec<u8>>{
    let out=Command::new("timeout").args(["--kill-after=1s","5s","nix"])
        .args(args).stdin(Stdio::null()).output()?;
    if !out.status.success()||out.stdout.len()>16*1024*1024{
        return Err("held_nix_environment_unavailable_or_oversized".into());
    }
    Ok(out.stdout)
}
/// Canonicalize both the immutable root and the selected directory. Symlinks
/// escaping the Nix store are never accepted as immutable import locations.
fn nix_store_root(path:&Path)->Res<std::path::PathBuf>{
    let canonical=fs::canonicalize(path)?;
    let relative=canonical.strip_prefix("/nix/store")?;
    let first=relative.components().next().ok_or("missing Nix store object")?;
    let name=first.as_os_str().to_str().ok_or("invalid Nix store object")?;
    let (hash,name)=name.split_once('-').ok_or("invalid Nix store object")?;
    if hash.len()!=32||!hash.bytes().all(|b|b"0123456789abcdfghijklmnpqrsvwxyz".contains(&b))||name.is_empty(){
        return Err("invalid Nix store object".into());
    }
    Ok(Path::new("/nix/store").join(first.as_os_str()))
}
/// Keep path, NAR hash and references, not volatile registration timestamps.
fn normalized_nix_closure(raw:&Value,required:&std::collections::BTreeSet<String>)->Res<Value>{
    use std::collections::{BTreeMap,BTreeSet};
    let mut result=BTreeMap::<String,Value>::new();
    let mut insert=|path:&str,v:&Value|->Res<()>{
        if !path.starts_with("/nix/store/")||path["/nix/store/".len()..].contains('/'){
            return Err("foreign Nix closure path".into());
        }
        let h=v["narHash"].as_str().filter(|s|!s.is_empty()).ok_or("missing NAR hash")?;
        let size=v["narSize"].as_u64().ok_or("missing NAR size")?;
        let refs=v["references"].as_array().ok_or("missing Nix reference closure")?
            .iter().map(|r|r.as_str().map(str::to_owned).ok_or("invalid Nix reference"))
            .collect::<Result<BTreeSet<_>,_>>()?;
        if result.insert(path.to_owned(),json!({"narHash":h,"narSize":size,"references":refs})).is_some(){
            return Err("duplicate Nix closure path".into());
        }
        Ok(())
    };
    if let Some(rows)=raw.as_array(){
        for v in rows{insert(v["path"].as_str().ok_or("missing Nix path")?,v)?;}
    }else if let Some(rows)=raw.as_object(){
        for (path,v) in rows{insert(path,v)?;}
    }else{return Err("invalid Nix closure observation".into());}
    if result.len()>16384||required.iter().any(|p|!result.contains_key(p)){
        return Err("missing or oversized Nix closure".into());
    }
    for v in result.values(){
        for p in v["references"].as_array().ok_or("missing closure references")?{
            if !result.contains_key(p.as_str().ok_or("invalid closure reference")?){
                return Err("incomplete transitive Nix closure".into());
            }
        }
    }
    Ok(json!(result))
}
impl NixLeanEnvironment{
    fn resolve(golden:&Path,head:&str)->Res<Self>{
        use std::collections::BTreeSet;
        let toolchain=fs::read(golden.join("lean-toolchain"))?;
        let expected=std::str::from_utf8(&toolchain)?.trim()
            .strip_prefix("leanprover/lean4:v").ok_or("unsupported original Lean toolchain")?;
        if expected!="4.28.0"{return Err("held_original_toolchain_mismatch".into());}
        let target=format!("{DASHI_NIX_LEAN_FLAKE}#lean-world-bin.outPath");
        let output=nix_observe(&["eval","--offline","--no-update-lock-file","--raw",&target])?;
        let selected=Path::new(std::str::from_utf8(&output)?.trim());
        let store=nix_store_root(selected)?;
        if selected!=store{return Err("foreign resolved Lean store root".into());}
        let executable=fs::canonicalize(store.join("bin/lean"))?;
        if !executable.starts_with(&store)||!executable.is_file(){return Err("foreign Lean executable".into());}
        let v=Command::new("timeout").args(["--kill-after=1s","5s"]).arg(&executable)
            .arg("--version").env_clear().stdin(Stdio::null()).output()?;
        let version=std::str::from_utf8(&v.stdout)?.trim();
        if !v.status.success()||!version.starts_with(&format!("Lean (version {expected},")){
            return Err("held_nix_lean_version_mismatch".into());
        }
        // These directories must be provisioned by the original trusted
        // dependency build, not generated by this runtime or taken from PATH.
        let configured=std::env::var_os("SLR_JMD_NIX_IMPORT_PATH").ok_or(
            "held_missing_immutable_original_import_closure")?;
        let mut search_roots=Vec::new();
        let mut objects=BTreeSet::from([store.to_str().ok_or("non-UTF8 store")?.to_owned()]);
        for p in std::env::split_paths(&configured){
            if !p.is_absolute(){return Err("relative Nix import path".into());}
            let canonical=fs::canonicalize(&p)?;
            if !canonical.is_dir()||search_roots.contains(&canonical){
                return Err("invalid or duplicate immutable import root".into());
            }
            let object=nix_store_root(&canonical)?;
            objects.insert(object.to_str().ok_or("non-UTF8 import store")?.to_owned());
            search_roots.push(canonical);
        }
        if search_roots.is_empty()||search_roots.len()>64{
            return Err("invalid bounded original import path".into());
        }
        if !search_roots.iter().any(|p|p.join("RequestProject/Slr/GwbWorldGraphProof.olean").is_file()){
            return Err("held_missing_original_JMD_import".into());
        }
        let mut args=vec!["path-info","--offline","--recursive","--json"];
        args.extend(objects.iter().map(String::as_str));
        let raw:Value=serde_json::from_slice(&nix_observe(&args)?)?;
        let closure=normalized_nix_closure(&raw,&objects)?;
        let identity=json!({"schema":"slr.dashi-nix-lean-environment.v1","flake":DASHI_NIX_LEAN_FLAKE,
            "flake_output":"lean-world-bin","golden_head":head,"lean_store":store,"lean_version":version,
            "lean_toolchain_sha256":sha(&toolchain),
            "lake_manifest_sha256":sha(&fs::read(golden.join("lake-manifest.json"))?),
            "ordered_import_roots":search_roots,"transitive_nix_closure":closure});
        Ok(Self{executable,search_roots,identity})
    }
    fn command(&self,dir:&Path,seconds:&str)->Res<Command>{
        let search=std::env::join_paths(std::iter::once(dir.to_path_buf()).chain(self.search_roots.iter().cloned()))?;
        let mut cmd=Command::new("timeout");
        cmd.args(["--kill-after=1s",seconds]).arg(&self.executable)
            .env_clear().env("LEAN_PATH",search).env("HOME",dir.join("home"))
            .env("TMPDIR",dir.join("tmp")).env("LANG","C.UTF-8")
            .current_dir(dir).stdin(Stdio::null());
        Ok(cmd)
    }
}

#[cfg(test)]
#[test]
fn nix_closure_identity_requires_transitive_references(){
    use std::collections::BTreeSet;
    let a="/nix/store/a-lean";let b="/nix/store/b-lib";
    let required=BTreeSet::from([a.to_owned()]);
    let raw=json!(std::collections::BTreeMap::from([
        (a,json!({"narHash":"sha256-a","narSize":1,"references":[b],"registrationTime":12})),
        (b,json!({"narHash":"sha256-b","narSize":2,"references":[]}))]));
    let first=normalized_nix_closure(&raw,&required).unwrap();
    let mut changed=raw.clone();changed[a]["registrationTime"]=json!(99);
    assert_eq!(first,normalized_nix_closure(&changed,&required).unwrap());
    changed.as_object_mut().unwrap().remove(b);
    assert!(normalized_nix_closure(&changed,&required).is_err());
}

/// Reopen compiled bytes only against the independently retained product.
/// The legacy handoff artifact digest may still be a source digest: never
/// substitute it for a separately authenticated compiled witness digest.
fn reopen_nix_checked_artifact(product:&Value,environment_sha:&str,root:&Path)->Res<Value>{
    use std::collections::BTreeMap;
    if product["nix_environment_sha256"]!=environment_sha{
        return Err("held_checked_product_environment_mismatch".into());
    }
    let leaf=required(product,"leaf_source_sha256")?;
    if leaf.len()!=64||!leaf.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)){
        return Err("invalid checked leaf digest".into());
    }
    let compiled=product["compiled_artifacts"].as_object().ok_or("held_missing_independent_compiled_artifact_binding")?;
    if !compiled.contains_key("olean")||compiled.keys().any(|k|!matches!(k.as_str(),"olean"|"olean.private"|"olean.server")){
        return Err("invalid independent compiled artifact inventory".into());
    }
    let root=fs::canonicalize(root)?;
    let store=nix_store_root(&root)?;
    let path=store.to_str().ok_or("non-UTF8 artifact store")?;
    let raw:Value=serde_json::from_slice(&nix_observe(&["path-info","--offline","--recursive","--json",path])?)?;
    let _=normalized_nix_closure(&raw,&std::collections::BTreeSet::from([path.to_owned()]))?;
    let mut observed=BTreeMap::<String,String>::new();
    for kind in ["olean","olean.private","olean.server"]{
        let file=root.join(format!("Jmd_{leaf}.{kind}"));
        if file.try_exists()?{
            let canonical=fs::canonicalize(&file)?;
            if !canonical.starts_with(&root)||nix_store_root(&canonical)?!=store{
                return Err("compiled artifact escapes immutable root".into());
            }
            let m=fs::metadata(&canonical)?;
            if !m.is_file()||m.len()==0||m.len()>64*1024*1024{
                return Err("compiled artifact byte bound".into());
            }
            let digest=sha(&fs::read(&canonical)?);
            if compiled.get(kind).and_then(Value::as_str)!=Some(digest.as_str()){
                return Err("independent compiled artifact digest mismatch".into());
            }
            observed.insert(kind.to_owned(),digest);
        }else if compiled.contains_key(kind){
            return Err("independently bound compiled artifact unavailable".into());
        }
    }
    Ok(json!({"status":"compatible_independent_compiled_artifacts_reopened",
        "nix_environment_sha256":environment_sha,"compiled_artifacts":observed,
        "artifact_root":root,"kernel_invocations":0,"proof_payment_created":false,
        "loaded_into_kernel":false}))
}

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
/// Bounded observation page of actual registered work with durable exact
/// inputs. A comprehensive replay is not required when the registered
/// statement preimage already exists. The cursor is not completion state.
fn ready_application_page(plan:&Value,after:&str,limit:usize)->Res<(Vec<(String,String,u64,String)>,bool)>{
    if !(1..=16).contains(&limit)||after.len()>128{return Err("invalid ready application page bound".into());}
    let mut ready=std::collections::BTreeMap::new();
    for job in plan["jobs"].as_array().ok_or("missing indexed jobs")?{
        if !matches!(job["phase"].as_str(),Some("reopen"|"replay")){continue;}
        let q=required(job,"qid")?;
        let rev=job["revision"].as_u64().ok_or("missing ready revision")?;
        for item in job["registered_work"].as_array().ok_or("missing ready work")?{
            let work=required(item,"work_ref")?;
            if work.len()!=64||!work.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)){
                return Err("invalid ready work identity".into());
            }
            let key=format!("{q}:{rev:020}:{work}");
            if key.as_str()<=after{continue;}
            if ready.insert(key,(q.to_owned(),rev,work.to_owned())).is_some(){
                return Err("duplicate ready application coordinate".into());
            }
        }
    }
    let more=ready.len()>limit;
    Ok((ready.into_iter().take(limit).map(|(k,(q,r,w))|(k,q,r,w)).collect(),more))
}

/// The runtime role can only admit an already authenticated application.
/// Regenerate singleton preparation directly from PG, never a local
/// candidate manifest or independent-service credential.
pub(super) fn admit_ready_applications(db:&sensiblaw_pg_source_store::DatabaseConfig,
    c:&str,g:&str,op:&str,head:&str,after:&str,limit:usize)->Res<Value>{
    use sensiblaw_world_expansion_runtime::jmd_demand_source::prepare_indexed_entity_batch_factored;
    let plan=plan_indexed_jmd_registered_work(db,c,g,op,head)?;
    let (page,more)=ready_application_page(&plan,after,limit)?;
    let mut outcomes=Vec::new();
    let mut admitted=0usize;
    for (key,q,rev,work) in &page{
        let (_,manifest)=prepare_indexed_entity_batch_factored(db,c,g,op,q,*rev,head,&[work.clone()])?;
        let r=&manifest["work_receipts"][work];
        let status=required(r,"status")?;
        let outcome=if status=="candidate_source_prepared"{
            let expected=required(&manifest["preparation_dependency_readset"]["work_snapshot_sha256"],work)?;
            let candidate=&r["receipt"]["mathematical_candidate_product_preimage"];
            let result=sensiblaw_pg_source_store::record_native_registered_jmd_available_product(
                db,c,g,work,op,q,*rev,head,expected,candidate)?;
            if result["status"]=="authenticated_formal_wake_recorded"
                &&result["wake"]["historical_notification_replay"]!=true{admitted+=1;}
            result
        }else{json!({"status":status,"proof_payment_created":false})};
        outcomes.push(json!({"cursor":key,"qid":q,"revision":rev,"work_ref":work,"outcome":outcome}));
    }
    let next=if more{page.last().map(|(k,_,_,_)|k.as_str())}else{None};
    Ok(json!({"schema":"slr.indexed-jmd-ready-admission-page.v1",
        "consumer_ref":c,"campaign_ref":g,"operation_ref":op,"golden_head":head,
        "after":after,"next_after":next,"page_exhausted":!more,"attempted":page.len(),
        "authenticated_wake_receipts":admitted,"outcomes":outcomes,
        "independent_issuance_performed":false,"global_frontier_complete":false}))
}

#[cfg(test)]
#[test]
fn ready_application_pages_keep_unpaid_coordinates_and_skip_missing_input(){
    let a="a".repeat(64);let b="b".repeat(64);let c="c".repeat(64);
    let plan=json!({"jobs":[
        {"qid":"Q2","revision":2,"phase":"reopen","registered_work":[{"work_ref":c}]},
        {"qid":"Q1","revision":2,"phase":"replay","registered_work":[{"work_ref":b},{"work_ref":a}]},
        {"qid":"Q0","revision":2,"phase":"acquire","registered_work":[{"work_ref":a}]}]});
    let (first,more)=ready_application_page(&plan,"",1).unwrap();
    assert!(more);assert_eq!(first[0].3,a);
    let (second,more)=ready_application_page(&plan,&first[0].0,2).unwrap();
    assert!(!more);assert_eq!(second.len(),2);assert_eq!(second[0].3,b);assert_eq!(second[1].3,c);
    assert!(ready_application_page(&plan,"",0).is_err());
}

// Separate trusted issuer sweep. The cursor is only an observation of where
// to continue; each issuance reopens and checks the current PG demand.
fn issue_recurrent(root:&Path,db:&sensiblaw_pg_source_store::DatabaseConfig,c:&str,g:&str,head:&str,golden_root:&str,cursor:&str)->Res<Value>{
    use sensiblaw_pg_source_store::{check_native_jmd_issuer,next_deferred_provider_operation};
    check_native_jmd_issuer(db)?;
    if cursor.len()>4096{return Err("issuer cursor bound".into());}
    let raw:Value=if cursor.is_empty(){Value::Null}else{serde_json::from_str(cursor)?};
    let (op,after)=if raw.is_null(){
        let Some(op)=next_deferred_provider_operation(db,c,g,"")? else{
            return Ok(json!({"schema":"slr.independent-jmd-recurrent-step.v1","consumer_ref":c,"campaign_ref":g,"next_cursor":null,
                "sweep_exhausted":true,"global_frontier_complete":false,"result":null}));};
        (op,String::new())
    }else{
        if raw["consumer_ref"]!=c||raw["campaign_ref"]!=g||raw["golden_head"]!=head{
            return Err("foreign independent issuer cursor".into());}
        (required(&raw,"operation_ref")?.to_owned(),raw["after"].as_str().ok_or("missing issuer page")?.to_owned())
    };
    let plan=plan_indexed_jmd_registered_work(db,c,g,&op,head)?;
    let (page,more)=ready_application_page(&plan,&after,1)?;
    let result=if let Some((_,q,rev,work))=page.first(){
        independent_issue(root,db,c,g,&op,q,*rev,head,golden_root,work)?
    }else{json!({"status":"independent_issuer_page_exhausted"})};
    let next=if more{
        Some((op.clone(),page.last().ok_or("missing issuer continuation")?.0.clone()))
    }else{
        next_deferred_provider_operation(db,c,g,&op)?.map(|op|(op,String::new()))
    };
    let next=next.map(|(op,after)|json!({"consumer_ref":c,"campaign_ref":g,"golden_head":head,
        "operation_ref":op,"after":after}));
    Ok(json!({"schema":"slr.independent-jmd-recurrent-step.v1","consumer_ref":c,"campaign_ref":g,
        "operation_ref":op,"result":result,"next_cursor":next,"sweep_exhausted":next.is_none(),
        "global_frontier_complete":false}))
}

// Administrative preflight and real issuance use the same pinned environment.
// On Linux the process owner is the effective uid for an ordinary dumpable
// service. A root-owned/non-dumpable process fails closed.
#[cfg(target_os="linux")]
fn issuer_private_root(root:&Path)->Res<std::path::PathBuf>{
    use std::os::unix::fs::{MetadataExt,PermissionsExt};
    let root=fs::canonicalize(root)?;
    let meta=fs::metadata(&root)?;
    let uid=fs::metadata("/proc/self")?.uid();
    if uid==0||!meta.is_dir()||meta.uid()!=uid||meta.permissions().mode()&0o777!=0o700{
        return Err("independent issuer requires non-root owner and private 0700 root".into());
    }
    Ok(root)
}
#[cfg(not(target_os="linux"))]
fn issuer_private_root(_:&Path)->Res<std::path::PathBuf>{
    Err("independent issuer requires Linux isolated deployment".into())
}
fn issuer_environment(root:&Path,db:&sensiblaw_pg_source_store::DatabaseConfig,head:&str,golden_root:&str)
    ->Res<(std::path::PathBuf,std::path::PathBuf,NixLeanEnvironment,String)>{
    sensiblaw_pg_source_store::check_native_jmd_issuer(db)?;
    let root=issuer_private_root(root)?;
    let trusted=std::env::var("SLR_TRUSTED_JMD_NIX_ENVIRONMENT_SHA256")?;
    if trusted.len()!=64||!trusted.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)){
        return Err("invalid trusted Nix environment digest".into());}
    let golden=fs::canonicalize(golden_root)?;
    check_head(&golden,head)?;
    let env=NixLeanEnvironment::resolve(&golden,head)?;
    if sha(&serde_json::to_vec(&env.identity)?)!=trusted{return Err("held_trusted_nix_environment_mismatch".into());}
    Ok((root,golden,env,trusted))
}
/// Ordinary computational acceptance: exact source and declaration coverage,
/// not an authenticated application or a governed payment.
fn gwb_local_check_complete(manifest:&Value,attempt:&Value)->bool{
    let Some(leaves)=manifest["pair_leaves"].as_object() else{return false;};
    let Some(nodes)=manifest["factored_source_dag"]["nodes"].as_object() else{return false;};
    let Some(observed)=attempt["declaration_observations"].as_object() else{return false;};
    let Some(outcomes)=attempt["outcomes"].as_object() else{return false;};
    leaves.len()==6 && nodes.len()==9 && observed.len()==leaves.len() &&
        outcomes.len()==nodes.len() && attempt["golden_head"]==manifest["golden_head"] &&
        attempt["nix_environment_observed"]==true &&
        nodes.iter().all(|(h,_)|outcomes.get(h).is_some_and(|v|
            v["source_sha256"]==h.as_str() && v["exit_code"]==0 &&
            v["status"]=="lean_process_completed_candidate" &&
            v["olean_sha256"].as_str().is_some_and(|s|s.len()==64))) &&
        leaves.iter().all(|(h,leaf)|observed.get(h).is_some_and(|v|
            v["source_sha256"]==h.as_str() && v["exit_code"]==0 &&
            v["status"]=="elaborated_theorem_observed_candidate" &&
            v["theorem"]==leaf["theorem"] &&
            v["elaborated_observation"]["declaration"]==leaf["theorem"] &&
            v["elaborated_observation"]["axioms"].as_array().is_some_and(|a|
                a.iter().all(|v|matches!(v.as_str(),Some("Classical.choice"|"Quot.sound"|"propext"))))))
}

#[cfg(test)]
#[test]
fn gwb_local_check_requires_exact_complete_declarations_and_standard_axioms(){
    let mut leaves=serde_json::Map::new();let mut nodes=serde_json::Map::new();
    let mut observed=serde_json::Map::new();let mut outcomes=serde_json::Map::new();
    for i in 0..9{
        let h=format!("{i:064x}");let name=format!("theorem_{i}");
        nodes.insert(h.clone(),json!({}));
        outcomes.insert(h.clone(),json!({"source_sha256":h,"exit_code":0,
            "status":"lean_process_completed_candidate","olean_sha256":"a".repeat(64)}));
        if i>=3{
            leaves.insert(h.clone(),json!({"theorem":name}));
            observed.insert(h.clone(),json!({"source_sha256":h,"exit_code":0,"theorem":name,
                "status":"elaborated_theorem_observed_candidate",
                "elaborated_observation":{"declaration":name,"axioms":["propext"]}}));
        }
    }
    let manifest=json!({"golden_head":"head","pair_leaves":leaves,"factored_source_dag":{"nodes":nodes}});
    let attempt=json!({"golden_head":"head","nix_environment_observed":true,
        "declaration_observations":observed,"outcomes":outcomes});
    assert!(gwb_local_check_complete(&manifest,&attempt));
    let h=format!("{:064x}",3);
    let mut bad=attempt.clone();bad["declaration_observations"][&h]["elaborated_observation"]["axioms"]=json!(["sorryAx"]);
    assert!(!gwb_local_check_complete(&manifest,&bad));
    let mut bad=attempt.clone();bad["declaration_observations"][&h]["elaborated_observation"]["declaration"]=json!("foreign");
    assert!(!gwb_local_check_complete(&manifest,&bad));
    let mut bad=attempt.clone();let o=bad["declaration_observations"].as_object_mut().unwrap();
    let v=o.remove(&h).unwrap();o.insert("foreign".into(),v);
    assert!(!gwb_local_check_complete(&manifest,&bad));
    let mut bad=attempt.clone();bad["outcomes"][format!("{:064x}",0)]["exit_code"]=json!(1);
    assert!(!gwb_local_check_complete(&manifest,&bad));
}

pub(super) fn run(root:&Path,a:&[String])->Res<()>{
 let db=load_database_config(None)?;
 if a[1]=="jmd-issue-gwb-office-pairs"{
   if a.len()!=7||a[6]!="--commit"{return Err("jmd-issue-gwb-office-pairs FAMILY GOLDEN_HEAD GOLDEN_ROOT LIMIT --commit".into());}
   return emit(independent_gwb_pair_step(root,&db,&a[2],&a[3],&a[4],a[5].parse()?)?);
 }
 if a[1]=="jmd-check-gwb-office-pairs"{
   if a.len()!=5{return Err("jmd-check-gwb-office-pairs FAMILY GOLDEN_HEAD GOLDEN_ROOT".into());}
   // No issuer role, issuer private root, or administrative environment pin.
   // The same executor still requires exact golden source and immutable Nix imports.
   let local=fs::canonicalize(root)?;
   let golden=fs::canonicalize(&a[4])?;
   check_head(&golden,&a[3])?;
   use sensiblaw_pg_source_store::prepare_gwb_office_factored_candidate;
   let (sources,manifest)=prepare_gwb_office_factored_candidate(&db,&a[2],&a[3])?;
   let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos();
   let batch=local.join(format!("gwb-office-source-{}-{nonce}",std::process::id()));
   fs::create_dir(&batch)?;
   for (h,source) in &sources{write_atomic(&batch.join(format!("Jmd_{h}.lean")),source.as_bytes())?;}
   let golden_path=golden.to_str().ok_or("invalid golden path")?;
   let attempt=execute_factored_candidate(&local,&batch,golden_path,&a[3],&sources,&manifest,None)?;
   let (latest_sources,latest)=prepare_gwb_office_factored_candidate(&db,&a[2],&a[3])?;
   check_head(&golden,&a[3])?;
   let current=latest==manifest&&latest_sources==sources;
   let all_observed=gwb_local_check_complete(&manifest,&attempt);
   let result=json!({"schema":"slr.gwb-office-local-check-observation.v1","family_ref":a[2],
       "status":if current&&all_observed{"current_declarations_observed_no_issuance"}else{"held_incomplete_or_changed_declarations"},
       "consumer_ref":manifest["consumer_ref"],
       "source_current_after_check":current,"all_six_declarations_observed":all_observed,
       "local_mathematical_check_passed":current&&all_observed,
       "fresh_kernel_execution":attempt["local_module_cache_hits"]==0&&attempt["local_observer_cache_hits"]==0,
       "local_computation_replayed":attempt["local_module_cache_hits"].as_u64().unwrap_or(0)>0||
           attempt["local_observer_cache_hits"].as_u64().unwrap_or(0)>0,
       "authority_authenticated":false,"issuer_role_required":false,
       "attempt":attempt,"formal_demand_registered":false,"independent_referee_paid":false,
       "proof_payment_created":false,"writes_database":false});
   write_atomic(&batch.join("local-check.json"),&serde_json::to_vec_pretty(&result)?)?;
   fs::File::open(&batch)?.sync_all()?;
   return emit(result);
 }
 if a[1]=="jmd-inspect-issuer-environment"{
   if a.len()!=4{return Err("jmd-inspect-issuer-environment GOLDEN_HEAD GOLDEN_ROOT".into());}
   sensiblaw_pg_source_store::check_native_jmd_issuer(&db)?;
   issuer_private_root(root)?;
   let golden=fs::canonicalize(&a[3])?;
   check_head(&golden,&a[2])?;
   let env=NixLeanEnvironment::resolve(&golden,&a[2])?;
   return emit(json!({"schema":"slr.independent-jmd-environment-observation.v1","golden_head":a[2],
       "environment_sha256":sha(&serde_json::to_vec(&env.identity)?),
       "environment":env.identity,"proof_payment_created":false,"writes_database":false}));
 }
 if a[1]=="jmd-preflight-independent"{
   if a.len()!=4{return Err("jmd-preflight-independent GOLDEN_HEAD GOLDEN_ROOT".into());}
   let (_,_,_,trusted)=issuer_environment(root,&db,&a[2],&a[3])?;
   return emit(json!({"schema":"slr.independent-jmd-preflight.v1","golden_head":a[2],
       "environment_sha256":trusted,"issuer_role_checked":true,"private_root_checked":true,
       "proof_payment_created":false,"writes_database":false}));
 }
 if a[1]=="jmd-admit-indexed-ready"{
   if a.len()!=9||a[8]!="--commit"{return Err("jmd-admit-indexed-ready CONSUMER CAMPAIGN OPERATION GOLDEN_HEAD AFTER LIMIT --commit".into());}
   return emit(admit_ready_applications(&db,&a[2],&a[3],&a[4],&a[5],&a[6],a[7].parse()?)?);
 }
 if a[1]=="jmd-issue-indexed-independent"{
   if a.len()!=11||a[10]!="--commit"{return Err("jmd-issue-indexed-independent CONSUMER CAMPAIGN OPERATION QID REV GOLDEN_HEAD GOLDEN_ROOT WORK_REF --commit".into());}
   return emit(independent_issue(root,&db,&a[2],&a[3],&a[4],&a[5],a[6].parse()?,&a[7],&a[8],&a[9])?);
 }
 if a[1]=="jmd-issue-indexed-recurrent"{
   if a.len()!=8||a[7]!="--commit"{return Err("jmd-issue-indexed-recurrent CONSUMER CAMPAIGN GOLDEN_HEAD GOLDEN_ROOT CURSOR_JSON --commit".into());}
   return emit(issue_recurrent(root,&db,&a[2],&a[3],&a[4],&a[5],&a[6])?);
 }
 if a[1]=="jmd-issue-indexed-ready"{
   if a.len()!=9||a[8]!="--commit"{return Err("jmd-issue-indexed-ready CONSUMER CAMPAIGN OPERATION GOLDEN_HEAD GOLDEN_ROOT AFTER --commit".into());}
   sensiblaw_pg_source_store::check_native_jmd_issuer(&db)?;
   let plan=plan_indexed_jmd_registered_work(&db,&a[2],&a[3],&a[4],&a[5])?;
   let (page,more)=ready_application_page(&plan,&a[7],1)?;
   let Some((key,q,rev,work))=page.first() else{return emit(json!({"status":"independent_issuer_page_exhausted","next_after":null,"global_frontier_complete":false}));};
   let result=independent_issue(root,&db,&a[2],&a[3],&a[4],q,*rev,&a[5],&a[6],work)?;
   return emit(json!({"schema":"slr.independent-jmd-issuer-step.v1","operation_ref":a[4],"work_ref":work,
      "result":result,"next_after":if more{Some(key)}else{None},"global_frontier_complete":false}));
 }
 if a[1]=="jmd-install-indexed"{
   if a.len()!=3||a[2]!="--commit"{return Err("jmd-install-indexed --commit".into());}
   install_indexed_jmd_checkpoint(&db)?;return emit(json!({"installed":true,"proof_payment_created":false}));
 }
 if matches!(a[1].as_str(),"jmd-compile-indexed-batch"|"jmd-compile-indexed-factored-batch"|"jmd-execute-indexed-factored-batch"){
   let execute=a[1]=="jmd-execute-indexed-factored-batch";
   let factored=a[1]!="jmd-compile-indexed-batch";
   let first_work=if execute{9}else{8};
   if a.len()<first_work+2||a.last().map(String::as_str)!=Some("--commit"){
     return Err("jmd-compile-indexed[-factored]-batch CONSUMER CAMPAIGN OPERATION QID REV GOLDEN_HEAD WORK_REF... --commit; jmd-execute-indexed-factored-batch adds GOLDEN_ROOT immediately after GOLDEN_HEAD".into());
   }
   let rev:u64=a[6].parse()?;
   use sensiblaw_world_expansion_runtime::jmd_demand_source::{prepare_indexed_entity_batch,prepare_indexed_entity_batch_factored};
   let (sources,manifest)=if factored{
       prepare_indexed_entity_batch_factored(&db,&a[2],&a[3],&a[4],&a[5],rev,&a[7],&a[first_work..a.len()-1])?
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
   if execute{
       let mut receipt=execute_factored_candidate(root,&dir,&a[8],&a[7],&sources,&manifest,None)?;
       if receipt["status"]=="candidate_attempt_retained"{
           let observed=sensiblaw_world_expansion_runtime::jmd_demand_source::reopen_factored_preparation(&db,&manifest)
               .unwrap_or_else(|_|json!({"schema":"slr.jmd-post-execution-currentness.v1",
                   "status":"held_preparation_reopen_failed","atomic_with_admission":false,"proof_payment_created":false}));
           let attempt=Path::new(receipt["directory"].as_str().ok_or("missing execution attempt")?);
           write_atomic(&attempt.join("completion-currentness.json"),&serde_json::to_vec_pretty(&observed)?)?;
           receipt["completion_currentness"]=observed;
       }
       return emit(receipt);
   }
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
 if matches!(a[1].as_str(),"jmd-referee-indexed-guarded"|"jmd-reopen-indexed-checked-product"|"jmd-admit-indexed-available"){
   let reopen=a[1]=="jmd-reopen-indexed-checked-product";
   let automatic=a[1]=="jmd-admit-indexed-available";
   if (reopen&&a.len()!=7)||(automatic&&(a.len()!=5||a[4]!="--commit"))||
      (!reopen&&!automatic&&(a.len()!=6||a[5]!="--commit")){
       return Err("jmd-referee-indexed-guarded CANDIDATE_MANIFEST WORK_REF CHECKED_PRODUCT_SHA256 --commit; jmd-reopen-indexed-checked-product CANDIDATE_MANIFEST WORK_REF CHECKED_PRODUCT_SHA256 GOLDEN_ROOT ARTIFACT_ROOT".into());
   }
   let path=Path::new(&a[2]);
   if fs::metadata(path)?.len()>64*1024*1024{return Err("oversized candidate manifest".into());}
   let manifest:Value=serde_json::from_slice(&fs::read(path)?)?;
   if manifest["schema"]!="slr.jmd-entity-candidate-batch.v3"||
      manifest["work_receipts"][&a[3]]["status"]!="candidate_source_prepared"{
       return Err("foreign or unprepared factored candidate".into());
   }
   let expected=manifest["preparation_dependency_readset"]["work_snapshot_sha256"][&a[3]]
       .as_str().ok_or("missing exact work preparation digest")?;
   let rev=manifest["revision"].as_u64().ok_or("missing revision")?;
   let candidate=&manifest["work_receipts"][&a[3]]["receipt"]["mathematical_candidate_product_preimage"];
   let c=required(&manifest,"consumer_ref")?;let g=required(&manifest,"campaign_ref")?;
   let op=required(&manifest,"operation_ref")?;let q=required(&manifest,"qid")?;
   let head=required(&manifest,"golden_head")?;
   if reopen{
       let mut result=sensiblaw_pg_source_store::read_native_registered_jmd_checked_product(
           &db,c,g,&a[3],op,q,rev,head,expected,candidate,&a[4])?;
       if result["status"]!="independent_checked_application_reopened"{return emit(result);}
       let golden=fs::canonicalize(&a[5])?;
       check_head(&golden,head)?;
       let environment=NixLeanEnvironment::resolve(&golden,head)?;
       let digest=sha(&serde_json::to_vec(&environment.identity)?);
       result["artifact_reopening"]=reopen_nix_checked_artifact(
           &result["checked_product_binding"]["product"],&digest,Path::new(&a[6]))?;
       check_head(&golden,head)?;
       return emit(result);
   }
   if automatic{
       return emit(sensiblaw_pg_source_store::record_native_registered_jmd_available_product(
           &db,c,g,&a[3],op,q,rev,head,expected,candidate)?);
   }
   return emit(sensiblaw_pg_source_store::record_native_registered_jmd_checked_product(
       &db,c,g,&a[3],op,q,rev,head,expected,candidate,&a[4])?);
 }
 if a[1]=="jmd-referee-indexed"{
   return Err("production JMD admission requires jmd-referee-indexed-guarded CANDIDATE_MANIFEST WORK_REF CHECKED_PRODUCT_SHA256 --commit; historical fixtures use jmd-referee-indexed-legacy".into());
 }
 if a[1]=="jmd-referee-indexed-legacy"{
   if a.len()!=6||a[5]!="--commit"{return Err("jmd-referee-indexed-legacy CONSUMER CAMPAIGN WORK_REF --commit".into());}
   return emit(sensiblaw_pg_source_store::record_native_registered_jmd_referee(&db,&a[2],&a[3],&a[4])?);
 }
 if a[1]=="jmd-plan-indexed"{
   if a.len()!=6{return Err("jmd-plan-indexed CONSUMER CAMPAIGN OPERATION GOLDEN_HEAD".into());}
   return emit(plan_indexed_jmd_registered_work(&db,&a[2],&a[3],&a[4],&a[5])?);
 }
 if a[1]=="jmd-dispatch-indexed"{
   if a.len()!=8||a[7]!="--commit"{return Err("jmd-dispatch-indexed CONSUMER CAMPAIGN OPERATION GOLDEN_ROOT GOLDEN_HEAD --commit".into());}
   return emit(dispatch_jmd_value(root,&db,&a[2],&a[3],&a[4],&a[5],&a[6])?);
 }
 if a.len()!=9||a[8]!="--commit"{return Err("jmd-replay-indexed CONSUMER CAMPAIGN OPERATION QID GOLDEN_ROOT GOLDEN_HEAD --commit".into());}
 emit(replay(root,&db,&a[2],&a[3],&a[4],&a[5],&a[6],&a[7],None)?)
}
fn public_entity_json(db:&sensiblaw_pg_source_store::DatabaseConfig,q:&str,rev:u64)->Res<Option<(Vec<u8>,bool)>>{
 use sensiblaw_pg_source_store::{acquire_public_wikidata_product,PublicWikidataProduct,PublicWikidataRepresentation};
 let result=acquire_public_wikidata_product(db,PublicWikidataRepresentation::EntityDataJson,q,rev,||
    fetch_exact_entity_json(q,rev).map(|(_,b)|b))?;
 match result{
    PublicWikidataProduct::Busy=>Ok(None),
    PublicWikidataProduct::Reused(b)=>Ok(Some((b,false))),
    PublicWikidataProduct::Acquired(b)=>Ok(Some((b,true))),
    PublicWikidataProduct::ProviderError(e)=>Err(e.into()),
 }
}
pub(super) fn dispatch_jmd_value(root:&Path,db:&sensiblaw_pg_source_store::DatabaseConfig,c:&str,g:&str,op:&str,golden_root:&str,head:&str)->Res<Value>{
   let plan=plan_indexed_jmd_registered_work(db,c,g,op,head)?;
   let jobs=plan["jobs"].as_array().ok_or("missing indexed jobs")?;
   // Prefer source acquisition, then one uncached replay. Cached artifacts
   // remain outstanding for independent admission, not endlessly re-executed.
   let next=jobs.iter().find(|j|j["phase"]=="acquire").or_else(||jobs.iter().find(|j|j["phase"]=="replay"))
       .or_else(||jobs.iter().find(|j|j["phase"]=="held_missing_sealed_entity"));
   let Some(job)=next else{return Ok(json!({"status":"no_uncached_registered_replay","plan":plan,"proof_payment_created":false,"formal_closure_paid":false}));};
   let q=required(job,"qid")?;
   let rev=job["revision"].as_u64().ok_or("missing planned revision")?;
   if job["phase"]=="held_missing_sealed_entity"{
     let (c,g,op)=(c,g,op);
     let active=sensiblaw_pg_source_store::reopen_provider_workset_binding(db,c,g,Some(op))?
         .ok_or("missing exact acquisition workset")?;
     let mut pg=sensiblaw_pg_source_store::NativeProviderWorksetSession::open(db,c,g,op,&active["binding"])?;
     let key=pg.register_exact_jmd_entity(q,rev,head)?;
     let prior=pg.read("entity",&key)?;
     let cached=match prior{Some(b)=>Some(b),None=>super::indexed_lifecycle::exact_compatible_entity(q,rev,pg.compatible_entity_candidates(&key)?)?};
     let mut provider_called=false;let mut public_reused=false;let mut public_busy=false;let mut public_wire=None;
     use sensiblaw_world_expansion_runtime::sprint1_acquisition_machine::{ProducerExecutionPlan,Sprint1AcquisitionError};
     use sensiblaw_world_expansion_runtime::recursive_mention_bridge::EntityCheckpoint;
     use sensiblaw_world_expansion_runtime::sprint1_producers::execute_exact_identity_product;
     let work=job["registered_work"].as_array().and_then(|w|w.first()).ok_or("missing registered acquisition work")?;
     let selected=ProducerExecutionPlan{
         residual_ref:required(&work["demand"],"residual_ref")?.into(),
         move_ref:required(work,"work_ref")?.into(),
         producer:sensiblaw_route_selector::ProducerFamily::IdentitySource,
         target_ref:format!("wikidata:{q}:oldid:{rev}"),
     };
     let execution=execute_exact_identity_product(&selected,q,rev,||{
         if let Some(b)=cached.as_ref(){
             let (actual,record):(String,Result<EntityCheckpoint,String>)=serde_json::from_slice(b)
                 .map_err(|e|Sprint1AcquisitionError::Provider(e.to_string()))?;
             if actual!=q{return Err(Sprint1AcquisitionError::Provider("foreign cached QID".into()));}
             record.map(Into::into).map_err(Sprint1AcquisitionError::Provider)
         }else{
             use sensiblaw_pg_source_store::{PublicWikidataProduct,PublicWikidataRepresentation};
             let session=sensiblaw_wikimedia_candidate_provider::WikimediaRetrievalSession::new();
             let product=pg.public_wikidata_product(PublicWikidataRepresentation::RdfWire,q,rev,||{
                 let v=session.entity_at_revision(q,rev)?;
                 let r:Result<EntityCheckpoint,String>=Ok(v.into());
                 serde_json::to_vec(&(q,r)).map_err(|e|sensiblaw_wikimedia_candidate_provider::ProviderError::InvalidInput(e.to_string()))
             }).map_err(Sprint1AcquisitionError::Provider)?;
             let wire=match product{
                 PublicWikidataProduct::Busy=>{public_busy=true;return Err(Sprint1AcquisitionError::Provider("held_public_exact_product_in_flight".into()));},
                 PublicWikidataProduct::Reused(b)=>{public_reused=true;b},
                 PublicWikidataProduct::Acquired(b)=>{provider_called=true;b},
                 PublicWikidataProduct::ProviderError(e)=>return Err(Sprint1AcquisitionError::Provider(e.to_string())),
             };
             let (actual,record):(String,Result<EntityCheckpoint,String>)=serde_json::from_slice(&wire)
                 .map_err(|e|Sprint1AcquisitionError::Provider(e.to_string()))?;
             if actual!=q{return Err(Sprint1AcquisitionError::Provider("foreign public QID".into()));}
             public_wire=Some(wire);
             record.map(Into::into).map_err(Sprint1AcquisitionError::Provider)
         }
     });
     if public_busy{return Ok(json!({"status":"held_public_exact_product_in_flight","proof_payment_created":false}));}
     let (acquired,evidence)=execution?;
     let bytes=if let Some(b)=cached.or(public_wire){b}else{
         let result:Result<EntityCheckpoint,String>=Ok(acquired.into());
         serde_json::to_vec(&(q,result))?
     };
     if pg.register_exact_jmd_entity(q,rev,head)?!=key{return Err("changed exact entity coordinate".into());}
     let digest=sha(&bytes);
     pg.record("entity",&key,None,&bytes)?;
     pg.complete("entity",&key,&digest,&[])?;
     return Ok(json!({"status":"exact_entity_checkpointed","qid":q,"revision":rev,
       "provider_called":provider_called,"public_product_reused":public_reused,"payload_sha256":digest,"producer_evidence_ref":evidence.evidence_ref,
       "source_revision_ref":evidence.source_revision_ref,"shared_producer_guard":true,"proof_payment_created":false}));
   }
   let pin=read_indexed_jmd_entity_revision(db,c,g,op,q,rev)?;
   if pin["revision"].as_u64()!=Some(rev){return Err("foreign sealed revision".into());}
   if job["phase"]=="acquire"{
     let Some((bytes,called))=public_entity_json(db,q,rev)? else{
         return Ok(json!({"status":"held_public_exact_product_in_flight","proof_payment_created":false}));};
     let receipt=parse_exact_entity_json(q,rev,&bytes)?;
     record_indexed_jmd_input(db,c,q,rev,&bytes)?;
     return Ok(json!({"status":"input_checkpointed","job":job,"receipt":receipt,"provider_called":called,
       "independent_referee_paid":false,"proof_payment_created":false}));
   }
   return replay(root,db,c,g,op,q,golden_root,head,Some(job));

}
fn replay(root:&Path,db:&sensiblaw_pg_source_store::DatabaseConfig,c:&str,g:&str,op:&str,q:&str,golden_root:&str,head:&str,job:Option<&Value>)->Res<Value>{
 if !head_valid(head){return Err("invalid golden head".into());}
 let pin=if let Some(j)=job{
    read_indexed_jmd_entity_revision(db,c,g,op,q,j["revision"].as_u64().ok_or("missing planned revision")?)?
 }else{read_indexed_jmd_entity(db,c,g,op,q)?};
 let rev=pin["revision"].as_u64().ok_or("missing pinned entity revision")?;
 if job.is_some_and(|j|j["revision"].as_u64()!=Some(rev)){return Err("changed dispatched entity revision".into());}
 let (bytes,acquired,provider_called)=match read_indexed_jmd_input(db,c,q,rev)?{
   Some(b)=>(b,false,false),
   None=>{if job.is_some(){return Err("dispatch replay requires durable input".into());}
      let Some((b,called))=public_entity_json(db,q,rev)? else{
          return Ok(json!({"status":"held_public_exact_product_in_flight","proof_payment_created":false}));};
      parse_exact_entity_json(q,rev,&b)?;
      record_indexed_jmd_input(db,c,q,rev,&b)?;(b,true,called)}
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
      return Ok(json!({"status":"execution_failed","exit_code":status,"attempt_dir":dir,"pin":pin,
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
 receipt["input_acquired"]=json!(acquired);receipt["provider_called"]=json!(provider_called);receipt["proof_payment_created"]=json!(false);
 receipt["registered_job"]=json!(job);receipt["automatic_dispatch_paid"]=json!(job.is_some());receipt["candidate_only"]=json!(true);
 Ok(receipt)
}


// Local runtime-owned computation cache, not an independent proof store.
// A matching key binds the exact environment, source/observer and recursively
// bound dependency artifact identities. The ordinary OS owner is trusted here;
// the protected issuer path never reads or writes this cache.
#[cfg(unix)]
fn local_compute_cache(root:&Path)->Res<std::path::PathBuf>{
    use std::os::unix::fs::{DirBuilderExt,MetadataExt,PermissionsExt};
    let path=root.join("jmd-local-computation-v1");
    match fs::DirBuilder::new().mode(0o700).create(&path){
        Ok(())=>{fs::File::open(root)?.sync_all()?;},
        Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>{},
        Err(e)=>return Err(e.into()),
    }
    let meta=fs::symlink_metadata(&path)?;
    if !meta.is_dir()||meta.permissions().mode()&0o777!=0o700
        ||meta.uid()!=fs::metadata(root)?.uid(){
        return Err("local computation cache must be owner-private".into());
    }
    Ok(path)
}
#[cfg(not(unix))]
fn local_compute_cache(_:&Path)->Res<std::path::PathBuf>{Err("local cache requires Unix private root".into())}

const LOCAL_MODULE_PARTS:[&str;3]=["olean","olean.private","olean.server"];
const LOCAL_CACHE_BYTE_CAP:u64=64*1024*1024;
type LocalPayload=std::collections::BTreeMap<String,Vec<u8>>;
fn local_payload_identity(bytes:&LocalPayload)->Value{
    json!(bytes.iter().map(|(k,v)|(k.clone(),sha(v))).collect::<std::collections::BTreeMap<_,_>>())
}
fn local_cache_key(kind:&str,environment:&str,source:&str,dependencies:&Value)->Res<String>{
    Ok(sha(&serde_json::to_vec(&json!({"schema":"slr.local-jmd-computation-key.v1",
        "kind":kind,"environment_sha256":environment,"source_sha256":source,
        "dependencies":dependencies}))?))
}
fn local_read_bounded(path:&Path,cap:u64)->Res<Vec<u8>>{
    let meta=fs::symlink_metadata(path)?;
    if !meta.is_file()||meta.len()==0||meta.len()>cap{return Err("invalid local cache payload".into());}
    // Bound the actual read too, rather than trusting metadata alone.
    use std::io::Read;
    let mut file=fs::File::open(path)?.take(cap+1);
    let mut bytes=Vec::new();file.read_to_end(&mut bytes)?;
    if bytes.is_empty()||bytes.len() as u64>cap{return Err("local cache byte bound".into());}
    Ok(bytes)
}
fn local_cache_read(root:&Path,key:&str,required_part:&str,allowed:&[&str])->Res<Option<LocalPayload>>{
    let dir=root.join(key);
    match fs::symlink_metadata(&dir){
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(None),
        Err(e)=>return Err(e.into()),
        Ok(m) if !m.is_dir()=>return Err("foreign local cache entry".into()),
        _=>{},
    }
    let record:Value=serde_json::from_slice(&local_read_bounded(&dir.join("record.json"),16384)?)?;
    let parts=record["parts"].as_object().ok_or("missing local cache inventory")?;
    if record["schema"]!="slr.local-jmd-computation.v1"||record["key"]!=key
        ||!parts.contains_key(required_part)||parts.keys().any(|p|!allowed.contains(&p.as_str())){
        return Err("foreign local computation identity".into());
    }
    let mut bytes=LocalPayload::new();
    for (part,digest) in parts{
        let value=local_read_bounded(&dir.join(part),LOCAL_CACHE_BYTE_CAP)?;
        if digest.as_str()!=Some(sha(&value).as_str()){return Err("local cache content mismatch".into());}
        bytes.insert(part.clone(),value);
    }
    Ok(Some(bytes))
}
fn local_cache_publish(root:&Path,key:&str,bytes:&LocalPayload)->Res<()>{
    if bytes.is_empty()||bytes.values().any(|b|b.is_empty()||b.len() as u64>LOCAL_CACHE_BYTE_CAP){
        return Err("invalid local computation publication".into());
    }
    let dest=root.join(key);
    if dest.try_exists()?{return Ok(());}
    let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos();
    let stage=root.join(format!(".stage-{}-{nonce}",std::process::id()));
    fs::create_dir(&stage)?;
    let result=(||->Res<()>{
        for (part,b) in bytes{write_atomic(&stage.join(part),b)?;}
        write_atomic(&stage.join("record.json"),&serde_json::to_vec(&json!({
            "schema":"slr.local-jmd-computation.v1","key":key,"parts":local_payload_identity(bytes)}))?)?;
        fs::File::open(&stage)?.sync_all()?;
        match fs::rename(&stage,&dest){
            Ok(())=>fs::File::open(root)?.sync_all()?,
            Err(_) if dest.is_dir()=>{}, // another complete publication won
            Err(e)=>return Err(e.into()),
        }
        Ok(())
    })();
    if stage.exists(){let _=fs::remove_dir_all(&stage);}
    result
}
fn local_module_payload(dir:&Path,h:&str)->Res<LocalPayload>{
    let mut bytes=LocalPayload::new();
    for part in LOCAL_MODULE_PARTS{
        let path=dir.join(format!("Jmd_{h}.{part}"));
        if part=="olean"||path.try_exists()?{bytes.insert(part.to_owned(),local_read_bounded(&path,LOCAL_CACHE_BYTE_CAP)?);}
    }
    Ok(bytes)
}
fn local_cache_lookup(root:&Path,key:&str,required_part:&str,allowed:&[&str])->Option<LocalPayload>{
    match local_cache_read(root,key,required_part,allowed){
        Ok(v)=>v,
        Err(e)=>{eprintln!("local computation cache rejected {key}: {e}");None}
    }
}
fn local_cache_retain(root:&Path,key:&str,bytes:&LocalPayload){
    if let Err(e)=local_cache_publish(root,key,bytes){eprintln!("local computation cache publication held {key}: {e}");}
}

#[cfg(test)]
#[test]
fn local_computation_key_changes_only_with_actual_dependencies(){
    let a=local_cache_key("module","environment","source",&json!({"a":"old"})).unwrap();
    assert_eq!(a,local_cache_key("module","environment","source",&json!({"a":"old"})).unwrap());
    assert_ne!(a,local_cache_key("module","environment","source",&json!({"a":"new"})).unwrap());
    assert_ne!(a,local_cache_key("module","other","source",&json!({"a":"old"})).unwrap());
    assert_ne!(a,local_cache_key("observer","environment","source",&json!({"a":"old"})).unwrap());
}

#[cfg(test)]
#[test]
fn local_computation_cache_reopens_exact_bytes_and_refuses_corruption(){
    let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let scratch=std::env::temp_dir().join(format!("slr-local-computation-test-{}-{nonce}",std::process::id()));
    fs::create_dir(&scratch).unwrap();
    let root=local_compute_cache(&scratch).unwrap();
    let key=local_cache_key("module","environment","source",&json!({})).unwrap();
    let bytes=LocalPayload::from([("olean".to_owned(),vec![1,2,3]),("olean.private".to_owned(),vec![4,5])]);
    assert!(local_cache_read(&root,&key,"olean",&LOCAL_MODULE_PARTS).unwrap().is_none());
    local_cache_publish(&root,&key,&bytes).unwrap();
    assert_eq!(local_cache_read(&root,&key,"olean",&LOCAL_MODULE_PARTS).unwrap(),Some(bytes));
    fs::write(root.join(&key).join("olean.private"),[9,5]).unwrap();
    assert!(local_cache_read(&root,&key,"olean",&LOCAL_MODULE_PARTS).is_err());
    fs::remove_dir_all(&scratch).unwrap();
}

/// A producer-side attempt only. Fresh directory and exact in-memory source
/// DAG from the registered compiler; no arbitrary manifest/source execution,
/// ordinary GWB may reopen owner-local products; the issuer never does.
/// Independent semantic/type/axiom validation and environment identity remain
/// separate. Keep every unit's status, even when an unrelated branch fails.
fn execute_factored_candidate(root:&Path,batch:&Path,golden_root:&str,head:&str,
    sources:&std::collections::BTreeMap<String,String>,manifest:&Value,trusted_environment:Option<&str>)->Res<Value>{
 use std::collections::{BTreeMap,BTreeSet};
 use std::time::{Duration,Instant};
 const BYTE_CAP:u64=64*1024*1024;
 let dag=&manifest["factored_source_dag"];
 if sources.is_empty(){
    return Ok(json!({"status":"held_no_prepared_source_units","directory":batch,
        "proof_payment_created":false,"independent_referee_paid":false}));
 }
 if dag["schema"]!="slr.jmd-factored-source-dag.v1"||manifest["golden_head"]!=head{
    return Err("foreign factored execution candidate".into());
 }
 let order=dag["topological_order"].as_array().ok_or("missing source order")?;
 let nodes=dag["nodes"].as_object().ok_or("missing source nodes")?;
 if order.len()!=sources.len()||nodes.len()!=sources.len()||order.len()>129{
    return Err("invalid bounded source DAG".into());
 }
 let observers=sensiblaw_world_expansion_runtime::jmd_demand_source::factored_declaration_observers(manifest)?;
 let mut seen=BTreeSet::new();
 for h in order{
    let h=h.as_str().ok_or("missing source digest")?;
    let source=sources.get(h).ok_or("unknown source unit")?;
    let node=nodes.get(h).ok_or("unknown source node")?;
    if sha(source.as_bytes())!=h||node["module"]!=format!("Jmd_{h}")||
       node["source_sha256"]!=h||seen.contains(h){
        return Err("invalid exact source unit identity".into());
    }
    for dep in node["requires"].as_array().ok_or("missing source dependencies")?{
        let dep=dep.as_str().ok_or("invalid dependency")?;
        if !seen.contains(dep){return Err("source DAG not topological".into());}
    }
    seen.insert(h.to_owned());
 }
 let golden=fs::canonicalize(golden_root)?;
 let started=Instant::now();
 check_head(&golden,head)?;
 let parent=root.join("jmd-factored-execution-attempts");
 fs::create_dir_all(&parent)?;
 let parent=fs::canonicalize(parent)?;
 let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos();
 let dir=parent.join(format!("{}-{nonce}",std::process::id()));
 fs::create_dir(&dir)?;
 let manifest_bytes=serde_json::to_vec_pretty(manifest)?;
 write_atomic(&dir.join("candidate-manifest.json"),&manifest_bytes)?;
 for (h,source) in sources{
    let name=format!("Jmd_{h}.lean");
    if fs::read(batch.join(&name))?!=source.as_bytes(){return Err("candidate source publication changed".into());}
    write_atomic(&dir.join(name),source.as_bytes())?;
 }
 // Reuse the exact DASHI Nix toolchain and immutable ordered import roots.
 // No Lake update, mutable .lake fallback, or system Lean invocation.
 let environment=NixLeanEnvironment::resolve(&golden,head)?;
 let environment_sha256=sha(&serde_json::to_vec(&environment.identity)?);
 if trusted_environment.is_some_and(|e|e!=environment_sha256){return Err("held_trusted_nix_environment_mismatch".into());}
 write_atomic(&dir.join("nix-environment.json"),&serde_json::to_vec_pretty(&environment.identity)?)?;
 fs::create_dir(dir.join("home"))?;
 fs::create_dir(dir.join("tmp"))?;
 let deadline=Duration::from_secs(68);
 let cache=if trusted_environment.is_none()&&manifest["schema"]=="slr.jmd-gwb-office-candidate-batch.v1"{
    Some(local_compute_cache(root)?)
 }else{None};
 let mut module_products=BTreeMap::<String,Value>::new();
 let mut module_hits=0usize;let mut observer_hits=0usize;let mut kernel_invocations=0usize;
 let mut outcomes=BTreeMap::<String,Value>::new();
 let mut successful=BTreeSet::<String>::new();
 for (i,h) in order.iter().enumerate(){
    let h=h.as_str().ok_or("missing source digest")?;
    let node=&nodes[h];
    let deps=node["requires"].as_array().ok_or("missing source dependencies")?;
    let blocked:Vec<_>=deps.iter().filter(|dep|dep.as_str().map_or(true,|s|!successful.contains(s))).collect();
    let remaining=deadline.saturating_sub(started.elapsed());
    let mut receipt=json!({"source_sha256":h,"module":node["module"],"theorem":node["theorem"],
        "requires":deps,"candidate_only":true,"kernel_certified":false,"proof_payment_created":false});
    if !blocked.is_empty(){
        receipt["status"]=json!("held_dependency_not_completed");
        receipt["blocked_by"]=json!(blocked);
    }else if remaining.as_secs()<2{
        receipt["status"]=json!("held_attempt_budget");
    }else{
        let module=format!("Jmd_{h}");
        let source=dir.join(format!("{module}.lean"));
        let output=dir.join(format!("{module}.olean"));
        let log=dir.join(format!("{module}.log"));
        if fs::read(&source)?!=sources[h].as_bytes(){return Err("attempt source changed".into());}
        let cache_key=if cache.is_some(){
            let dependency_products=deps.iter().map(|d|->Res<(String,Value)>{
                let key=d.as_str().ok_or("invalid local dependency")?;
                Ok((key.to_owned(),module_products.get(key).ok_or("missing local dependency product")?.clone()))
            }).collect::<Res<BTreeMap<_,_>>>()?;
            Some(local_cache_key("module",&environment_sha256,h,&json!(dependency_products))?)
        }else{None};
        let reused=cache.as_ref().zip(cache_key.as_ref()).and_then(|(r,k)|local_cache_lookup(r,k,"olean",&LOCAL_MODULE_PARTS));
        if let Some(bytes)=reused{
            for (part,b) in &bytes{write_atomic(&dir.join(format!("{module}.{part}")),b)?;}
            receipt["status"]=json!("lean_process_completed_candidate");
            receipt["exit_code"]=json!(0); // retained successful computation, not a new exit
            receipt["olean_sha256"]=json!(sha(&bytes["olean"]));
            receipt["local_computation_reused"]=json!(true);
            receipt["local_computation_key"]=json!(cache_key);
            module_products.insert(h.to_owned(),json!({"key":cache_key,"parts":local_payload_identity(&bytes)}));
            successful.insert(h.to_owned());module_hits+=1;
        }else{
        let log_file=fs::File::create(&log)?;
        let t=Instant::now();
        kernel_invocations+=1;
        let seconds=format!("{}s",remaining.as_secs().saturating_sub(1));
        let root_arg=format!("--root={}",dir.display());
        let status=environment.command(&dir,&seconds)?
            .arg(root_arg).arg("-o").arg(&output).arg(&source)
            .stdout(Stdio::from(log_file.try_clone()?))
            .stderr(Stdio::from(log_file)).status()?.code().unwrap_or(-1);
        receipt["elapsed_ms"]=json!(t.elapsed().as_millis());
        receipt["exit_code"]=json!(status);
        if fs::read(&source)?!=sources[h].as_bytes(){return Err("attempt source changed after execution".into());}
        if fs::metadata(&log)?.len()<=BYTE_CAP{
            receipt["log_sha256"]=json!(sha(&fs::read(&log)?));
        }else{receipt["log_oversized"]=json!(true);}
        if status==0&&fs::metadata(&output).map(|m|m.is_file()&&m.len()>0&&m.len()<=BYTE_CAP).unwrap_or(false)
            &&receipt["log_oversized"]!=true{
            receipt["status"]=json!("lean_process_completed_candidate");
            receipt["olean_sha256"]=json!(sha(&fs::read(&output)?));
            if let Some((r,k))=cache.as_ref().zip(cache_key.as_ref()){
                let bytes=local_module_payload(&dir,h)?;
                module_products.insert(h.to_owned(),json!({"key":k,"parts":local_payload_identity(&bytes)}));
                local_cache_retain(r,k,&bytes);
                receipt["local_computation_key"]=json!(k);
                receipt["local_computation_reused"]=json!(false);
            }
            successful.insert(h.to_owned());
        }else{
            receipt["status"]=json!(if matches!(status,124|137){"held_attempt_timeout"}else{"held_lean_process_failure"});
        }
        }
        if fs::read(&source)?!=sources[h].as_bytes(){return Err("attempt source changed after execution".into());}
    }
    write_atomic(&dir.join(format!("Jmd_{h}.receipt.json")),&serde_json::to_vec_pretty(&receipt)?)?;
    outcomes.insert(h.to_owned(),receipt);
    eprintln!("jmd factored execution: {}/{} units, {} completed, {}ms",
        i+1,order.len(),successful.len(),started.elapsed().as_millis());
 }
 let mut declaration_observations=BTreeMap::<String,Value>::new();
 for (h,(source,name)) in observers{
    let remaining=deadline.saturating_sub(started.elapsed());
    let mut observed=json!({"source_sha256":h,"theorem":name,"candidate_only":true,
        "independent_referee_paid":false,"axiom_policy_checked":false});
    if !successful.contains(&h){
        observed["status"]=json!("held_premise_not_completed");
    }else if remaining.as_secs()<2{
        observed["status"]=json!("held_attempt_budget");
    }else{
        let path=dir.join(format!("Observe_{h}.lean"));
        let log=dir.join(format!("Observe_{h}.log"));
        write_atomic(&path,source.as_bytes())?;
        let observer_sha=sha(source.as_bytes());
        let cache_key=if cache.is_some(){Some(local_cache_key("observer",&environment_sha256,&observer_sha,
            module_products.get(&h).ok_or("missing observed local module product")?)?)}else{None};
        let reused=cache.as_ref().zip(cache_key.as_ref()).and_then(|(r,k)|local_cache_lookup(r,k,"log",&["log"]))
            .filter(|b|sensiblaw_world_expansion_runtime::jmd_demand_source::decode_factored_declaration_observation(&b["log"],&name).is_ok());
        let reused_observer=reused.is_some();
        let code=if let Some(bytes)=reused{
            write_atomic(&log,&bytes["log"])?;observer_hits+=1;0
        }else{
            let file=fs::File::create(&log)?;
            let seconds=format!("{}s",remaining.as_secs().saturating_sub(1));
            let root_arg=format!("--root={}",dir.display());
            kernel_invocations+=1;
            environment.command(&dir,&seconds)?.arg(root_arg).arg(&path)
                .stdout(Stdio::from(file.try_clone()?))
                .stderr(Stdio::from(file)).status()?.code().unwrap_or(-1)
        };
        observed["local_computation_reused"]=json!(reused_observer);
        observed["local_computation_key"]=json!(cache_key);
        observed["observer_source_sha256"]=json!(sha(source.as_bytes()));
        observed["exit_code"]=json!(code);
        if fs::read(&path)?!=source.as_bytes(){return Err("declaration observer source changed".into());}
        if fs::metadata(&log)?.len()<=BYTE_CAP{
            let bytes=fs::read(&log)?;
            observed["log_sha256"]=json!(sha(&bytes));
            let parsed=sensiblaw_world_expansion_runtime::jmd_demand_source::decode_factored_declaration_observation(&bytes,&name);
            if let (0,Ok(value))=(code,parsed){
                observed["status"]=json!("elaborated_theorem_observed_candidate");
                observed["elaborated_observation_sha256"]=json!(sha(&serde_json::to_vec(&value)?));
                if !reused_observer&&value["axioms"].as_array().is_some_and(|a|
                    a.iter().all(|v|matches!(v.as_str(),Some("Classical.choice"|"Quot.sound"|"propext")))){
                    if let Some((r,k))=cache.as_ref().zip(cache_key.as_ref()){
                        local_cache_retain(r,k,&LocalPayload::from([("log".to_owned(),bytes)]));
                    }
                }
                observed["elaborated_observation"]=value;
                // Candidate diagnostics only: independent referee must
                // rerun or reopen a compatible authenticated kernel product.
                observed["structured_axiom_observation_retained"]=json!(true);
                observed["imported_module_names_observed"]=json!(true);
                observed["transitive_import_bytes_authenticated"]=json!(false);
            }else{
                observed["status"]=json!("held_declaration_observation_failed");
            }
        }else{observed["status"]=json!("held_oversized_observation_log");}
        if fs::read(&path)?!=source.as_bytes(){return Err("declaration observer source changed".into());}
    }
    write_atomic(&dir.join(format!("Observe_{h}.receipt.json")),&serde_json::to_vec_pretty(&observed)?)?;
    declaration_observations.insert(h,observed);
 }
 check_head(&golden,head)?;
 let receipt=json!({"schema":"slr.jmd-factored-execution-attempt.v1","status":"candidate_attempt_retained",
    "declaration_observations":declaration_observations,
    "directory":dir,"candidate_directory":batch,"candidate_manifest_sha256":sha(&manifest_bytes),
    "golden_head":head,"elapsed_ms":started.elapsed().as_millis(),
    "source_units":order.len(),"completed_candidate_units":successful.len(),"outcomes":outcomes,
    "nix_environment_sha256":environment_sha256,"nix_environment_observed":true,
    "local_computation_cache_enabled":cache.is_some(),"local_module_cache_hits":module_hits,
    "local_observer_cache_hits":observer_hits,"kernel_invocations":kernel_invocations,
    "local_cache_is_authenticated_authority":false,
    "execution_environment_bound":false,"checked_declaration_identity_paid":false,
    "current_consumer_admission_paid":false,"independent_referee_paid":false,
    "proof_payment_created":false,"automatic_resume_paid":false});
 write_atomic(&dir.join("attempt.json"),&serde_json::to_vec_pretty(&receipt)?)?;
 fs::File::open(&dir)?.sync_all()?;
 Ok(receipt)
}


fn restore_issuer_checked_product(root:&Path,db:&sensiblaw_pg_source_store::DatabaseConfig,
    product:&Value,trusted:&str,demand:&str)->Res<()>{
        let bytes=sensiblaw_pg_source_store::read_issuer_jmd_artifacts(db,product,demand)?;
        let expected_root=required(product,"artifact_root")?;
        if !Path::new(expected_root).try_exists()?{
            let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos();
            let stage=root.join(format!("restore-checked-{}-{nonce}",std::process::id()));
            fs::create_dir(&stage)?;
            let bundle=stage.join("checked-artifacts");fs::create_dir(&bundle)?;
            for (name,raw) in &bytes{write_atomic(&bundle.join(name),raw)?;}
            let retained=nix_observe(&["store","add-path","--offline",bundle.to_str().ok_or("invalid bundle path")?])?;
            if std::str::from_utf8(&retained)?.trim()!=expected_root{return Err("changed immutable artifact cache identity".into());}
        }
        for (name,raw) in &bytes{
            if fs::read(Path::new(expected_root).join(name))?!=*raw{return Err("foreign immutable compiled module".into());}
        }
        reopen_nix_checked_artifact(product,trusted,Path::new(expected_root))?;

    Ok(())
}
fn checked_product_from_attempt(batch:&Path,dir:&Path,
    sources:&std::collections::BTreeMap<String,String>,manifest:&Value,attempt:&Value,
    candidate:&Value,env:&NixLeanEnvironment,trusted:&str)
    ->Res<(Value,std::collections::BTreeMap<String,Vec<u8>>)>{
    use std::collections::BTreeMap;
    use sensiblaw_world_expansion_runtime::jmd_demand_source::observe_resolved_import_bytes;
    let leaf=required(&candidate["coordinates"],"lean_source_sha256")?;
        let observed=&attempt["declaration_observations"][leaf];
        if observed["status"]!="elaborated_theorem_observed_candidate"{return Err("independent theorem observation incomplete".into());}
        let theorem=&observed["elaborated_observation"];
        if theorem["declaration"]!=candidate["coordinates"]["theorem"]||
            !theorem["axioms"].as_array().is_some_and(|a|a.iter().all(|v|matches!(v.as_str(),Some("Classical.choice"|"Quot.sound"|"propext")))){
            return Err("independent axiom/type policy rejected theorem".into());}
        let mut roots=env.search_roots.clone();roots.push(nix_store_root(&env.executable)?);roots.push(dir.to_path_buf());
        let imports=observe_resolved_import_bytes(theorem,&roots,512*1024*1024)?;
        let mut artifacts=BTreeMap::<String,String>::new();
        let bundle=batch.join("checked-artifacts");fs::create_dir(&bundle)?;
        let mut all_compiled=BTreeMap::<String,Value>::new();
        let mut compiled_bytes=BTreeMap::<String,Vec<u8>>::new();let mut compiled_total=0usize;
        for h in sources.keys(){
            let mut parts=BTreeMap::<String,String>::new();
            for kind in ["olean","olean.private","olean.server"]{
                let name=format!("Jmd_{h}.{kind}");let file=dir.join(&name);
                if !file.try_exists()?{if kind=="olean"{return Err("missing independently compiled module".into());}continue;}
                if fs::metadata(&file)?.len()>64*1024*1024{return Err("independent compiled byte bound".into());}
                let bytes=fs::read(&file)?;let digest=sha(&bytes);
                if kind=="olean"&&attempt["outcomes"][h]["olean_sha256"]!=digest{return Err("independent artifact changed".into());}
                compiled_total=compiled_total.checked_add(bytes.len()).ok_or("compiled byte overflow")?;
                if compiled_total>256*1024*1024{return Err("compiled bundle bound".into());}
                write_atomic(&bundle.join(&name),&bytes)?;
                compiled_bytes.insert(name,bytes);
                parts.insert(kind.into(),digest.clone());
                if h==leaf{artifacts.insert(kind.into(),digest);}
            }
            all_compiled.insert(h.clone(),json!(parts));
        }
        let artifact=artifacts.get("olean").ok_or("missing independent leaf artifact")?;
        let dependency=sha(&serde_json::to_vec(&json!({"schema":"slr.independent-jmd-dependencies.v1",
            "environment_sha256":trusted,"source_dag":manifest["factored_source_dag"],
            "compiled_modules":&all_compiled,"resolved_import_inventory":imports["inventory"]}))?);
        // Immutable Nix execution cache, not another mutable runtime store.
        let path=bundle.to_str().ok_or("invalid artifact bundle path")?;
        let retained=nix_observe(&["store","add-path","--offline",path])?;
        let artifact_root=std::str::from_utf8(&retained)?.trim();
        let product=json!({"schema":"slr.checked-lean-product.v1","candidate_product_sha256":sha(&serde_json::to_vec(candidate)?),
            "statement_digest":candidate["coordinates"]["statement_digest"],"theorem":candidate["coordinates"]["theorem"],
            "leaf_source_sha256":leaf,"artifact_digest":artifact,"checker_digest":trusted,
            "dependency_digest":dependency,"toolchain_sha256":env.identity["lean_toolchain_sha256"],
            "elaborated_type_sha256":theorem["elaborated_type_sha256"],"proof_witness_sha256":theorem["proof_witness_sha256"],
            "axiom_policy":"slr.lean-standard-axioms.v1","axioms":theorem["axioms"],
            "nix_environment_sha256":trusted,"compiled_artifacts":artifacts,"compiled_module_content":all_compiled,"artifact_root":artifact_root});
        reopen_nix_checked_artifact(&product,trusted,Path::new(artifact_root))?;

    Ok((product,compiled_bytes))
}

/// Cut the existing topological DAG to the exact ancestor closure of
/// selected original pair declarations. Never recompile unrelated leaves.
fn gwb_factored_cut(sources:&std::collections::BTreeMap<String,String>,manifest:&Value,
    selected:&std::collections::BTreeSet<String>)
    ->Res<(std::collections::BTreeMap<String,String>,Value)>{
    use std::collections::{BTreeMap,BTreeSet};
    if selected.is_empty()||selected.len()>6{return Err("invalid GWB declaration cut".into());}
    let dag=&manifest["factored_source_dag"];
    let mut closure=selected.clone();let mut stack=selected.iter().cloned().collect::<Vec<_>>();
    let mut leaves=BTreeMap::<String,Value>::new();
    for h in selected{
        let l=manifest["pair_leaves"].get(h).ok_or("foreign GWB selected leaf")?;
        leaves.insert(h.clone(),l.clone());
    }
    while let Some(h)=stack.pop(){
        for dep in dag["nodes"][&h]["requires"].as_array().ok_or("missing source closure")?{
            let dep=dep.as_str().ok_or("invalid source dependency")?.to_owned();
            if closure.insert(dep.clone()){stack.push(dep);}
        }
        if closure.len()>9{return Err("foreign GWB source closure bound".into());}
    }
    let mut cut_sources=BTreeMap::new();let mut nodes=BTreeMap::<String,Value>::new();let mut order=Vec::new();
    for h in dag["topological_order"].as_array().ok_or("missing GWB topological order")?{
        let h=h.as_str().ok_or("invalid source order")?;
        if !closure.contains(h){continue;}
        cut_sources.insert(h.to_owned(),sources.get(h).ok_or("missing source unit")?.clone());
        nodes.insert(h.to_owned(),dag["nodes"][h].clone());order.push(h.to_owned());
    }
    if cut_sources.len()!=closure.len()||order.len()!=closure.len(){return Err("incomplete GWB source closure".into());}
    let mut cut=manifest.clone();
    cut["gwb_execution_cut"]=json!(true);
    cut["pair_leaves"]=json!(leaves);
    cut["factored_source_dag"]=json!({"schema":"slr.jmd-factored-source-dag.v1","nodes":nodes,
        "topological_order":order,"statement_leaves":{},"generated_source_bytes":cut_sources.values().map(String::len).sum::<usize>(),
        "kernel_checked":false});
    Ok((cut_sources,cut))
}

/// A previously issued receipt must retain the full original pair geometry
/// as well as its checked application identity. No application-only replay.
fn check_gwb_existing_application(manifest:&Value,h:&str,existing:&Value)->Res<()>{
    let p=&manifest["pair_leaves"][h]["pair"];let answer=&p["candidate_answer"];
    let evidence=required(existing,"evidence_ref")?;
    let expected=json!({"schema":"slr-reciprocal-source-query-binding-v1","proof_scope":"bounded-source-proposition",
        "family_ref":manifest["family_ref"],"consumer_ref":manifest["consumer_ref"],"query_ref":p["query_ref"],
        "left_selector_ref":p["left"]["selector_ref"],"right_selector_ref":p["right"]["selector_ref"],
        "left_source_revision_ref":p["left"]["source_revision_ref"],"right_source_revision_ref":p["right"]["source_revision_ref"],
        "left_observation_ref":p["left"]["observation_ref"],"right_observation_ref":p["right"]["observation_ref"],
        "left_observation_sha256":p["left"]["observation_sha256"],"right_observation_sha256":p["right"]["observation_sha256"],
        "forward_comparison_ref":p["forward_comparison_ref"],"backward_comparison_ref":p["backward_comparison_ref"],
        "statement_digest":manifest["pair_leaves"][h]["statement_digest"],"evidence_ref":evidence,
        "answer_sha256":format!("sha256:{}",sha(&serde_json::to_vec(answer)?))});
    if existing["reciprocal_binding"]!=expected||existing["reciprocal_answer"]!=*answer{
        return Err("foreign previously issued GWB pair binding".into());}
    Ok(())
}

/// Independent, bounded, replayable pair issuance. Uses the original
/// private root, exact Nix checker, product fence, immutable artifact store
/// and protected native receipt writer. The caller supplies no proof bytes.
fn independent_gwb_pair_step(root:&Path,db:&sensiblaw_pg_source_store::DatabaseConfig,
    family:&str,head:&str,golden_root:&str,limit:usize)->Res<Value>{
    use std::collections::{BTreeMap,BTreeSet};
    use sensiblaw_pg_source_store::{prepare_registered_gwb_office_pairs,NativeJmdIssuerFence,
        read_issuer_existing_jmd_application,read_issuer_compatible_jmd_product,issue_native_gwb_pair_applications};
    if !(1..=6).contains(&limit){return Err("invalid bounded GWB pair issuance limit".into());}
    let (root,golden,env,trusted)=issuer_environment(root,db,head,golden_root)?;
    let (sources,manifest)=prepare_registered_gwb_office_pairs(db,family,head)?;
    let apps=manifest["registered_applications"].as_object().ok_or("missing original pair applications")?;
    if apps.len()!=6{return Err("incomplete registered GWB pair cohort".into());}
    let mut products=BTreeMap::<String,Value>::new();let mut missing=BTreeSet::<String>::new();
    let mut fences=Vec::new();let mut already=Vec::new();let mut held=Vec::new();let mut reused=0usize;
    for (h,a) in apps{
        let candidate=&a["candidate"];let work=required(a,"work_ref")?;
        let readset=required(a,"preparation_readset_sha256")?;let demand=required(a,"demand_ref")?;
        if let Some(existing)=read_issuer_existing_jmd_application(db,candidate,work,readset,demand,&trusted)?{
            check_gwb_existing_application(&manifest,h,&existing)?;
            already.push(h.clone());continue;
        }
        if products.len()+missing.len()>=limit{continue;}
        let Some(fence)=NativeJmdIssuerFence::try_open(db,candidate,&trusted,demand)? else{
            held.push(json!({"leaf":h,"reason":"compatible_producer_busy"}));continue;};
        // Recheck after acquiring the shared product fence.
        if let Some(existing)=read_issuer_existing_jmd_application(db,candidate,work,readset,demand,&trusted)?{
            check_gwb_existing_application(&manifest,h,&existing)?;
            already.push(h.clone());continue;
        }
        if let Some(product)=read_issuer_compatible_jmd_product(db,candidate,&trusted,demand)?{
            restore_issuer_checked_product(&root,db,&product,&trusted,demand)?;
            products.insert(h.clone(),product);reused+=1;
        }else{missing.insert(h.clone());}
        fences.push(fence);
    }
    let mut compiled=BTreeMap::<String,BTreeMap<String,Vec<u8>>>::new();
    let mut attempt_receipt=Value::Null;let mut kernel_invocations=0usize;let mut bytes_total=0usize;
    if !missing.is_empty(){
        let (cut_sources,cut)=gwb_factored_cut(&sources,&manifest,&missing)?;
        let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos();
        let batch=root.join(format!("gwb-pair-issuer-{}-{nonce}",std::process::id()));
        fs::create_dir(&batch)?;
        for (h,source) in &cut_sources{write_atomic(&batch.join(format!("Jmd_{h}.lean")),source.as_bytes())?;}
        let attempt=execute_factored_candidate(&root,&batch,golden.to_str().ok_or("invalid golden path")?,
            head,&cut_sources,&cut,Some(&trusted))?;
        let dir=Path::new(required(&attempt,"directory")?);
        kernel_invocations=attempt["outcomes"].as_object().map_or(0,|m|m.values().filter(|v|v["exit_code"].is_number()).count())
            +attempt["declaration_observations"].as_object().map_or(0,|m|m.values().filter(|v|v["exit_code"].is_number()).count());
        for h in &missing{
            if attempt["declaration_observations"][h]["status"]!="elaborated_theorem_observed_candidate"{
                held.push(json!({"leaf":h,"reason":"incomplete_bounded_kernel_or_declaration_observation"}));continue;}
            let (leaf_sources,leaf_manifest)=gwb_factored_cut(&sources,&manifest,&BTreeSet::from([h.clone()]))?;
            if leaf_sources.keys().any(|k|attempt["outcomes"][k]["status"]!="lean_process_completed_candidate"){
                held.push(json!({"leaf":h,"reason":"incomplete_exact_source_closure"}));continue;}
            let stage=batch.join(format!("product-{h}"));fs::create_dir(&stage)?;
            let (product,bytes)=checked_product_from_attempt(&stage,dir,&leaf_sources,&leaf_manifest,&attempt,
                &apps[h]["candidate"],&env,&trusted)?;
            let size=bytes.values().try_fold(0usize,|n,b|n.checked_add(b.len())).ok_or("GWB byte count overflow")?;
            if bytes_total.checked_add(size).is_none_or(|n|n>256*1024*1024){
                held.push(json!({"leaf":h,"reason":"bounded_checked_product_bundle_bytes"}));continue;}
            bytes_total+=size;compiled.insert(h.clone(),bytes);products.insert(h.clone(),product);
        }
        attempt_receipt=attempt;
    }
    check_head(&golden,head)?;
    let (_,latest)=prepare_registered_gwb_office_pairs(db,family,head)?;
    if latest!=manifest{return Err("held_changed_gwb_pair_preparation".into());}
    let issued=if products.is_empty(){Value::Null}
        else{issue_native_gwb_pair_applications(db,family,head,&manifest,&products,&compiled)?};
    let issued_count=issued["receipts"].as_array().map_or(0,Vec::len);
    let total=already.len()+issued_count;
    drop(fences);
    Ok(json!({"schema":"slr.gwb-office-independent-issuer-step.v1","family_ref":family,
        "status":if total==6{"all_direct_pair_applications_issued"}else{"bounded_pair_issuer_step"},
        "already_issued_leaves":already,"new_or_rebound_application_count":issued_count,
        "compatible_checked_products_reused":reused,"kernel_invocations":kernel_invocations,
        "registered_count":6,"observed_issued_count":total,"held":held,"issuance":issued,"attempt":attempt_receipt,
        "formal_premise_paid":false,"proof_payment_created":false,"global_frontier_complete":false}))
}

/// Independent process must be deployed under an OS account that owns its
/// private root and protected referee INSERT login, never the runtime user.
/// No candidate-supplied manifest, source, compiled artifact or log is read.
#[cfg(unix)]
fn independent_issue(root:&Path,db:&sensiblaw_pg_source_store::DatabaseConfig,c:&str,g:&str,op:&str,
    q:&str,rev:u64,head:&str,golden_root:&str,work:&str)->Res<Value>{
    use std::os::unix::fs::{PermissionsExt,MetadataExt};
    use sensiblaw_pg_source_store::{NativeJmdIssuerFence,read_issuer_compatible_jmd_product,read_issuer_existing_jmd_application,read_issuer_jmd_artifacts,issue_native_jmd_application};
    use sensiblaw_world_expansion_runtime::jmd_demand_source::{prepare_indexed_entity_batch_factored,reopen_factored_preparation,observe_resolved_import_bytes};
    let (root,golden,env,trusted)=issuer_environment(root,db,head,golden_root)?;
    let meta=fs::metadata(&root)?;
    let (sources,manifest)=prepare_indexed_entity_batch_factored(db,c,g,op,q,rev,head,&[work.to_owned()])?;
    let r=&manifest["work_receipts"][work];
    if r["status"]!="candidate_source_prepared"{return Ok(json!({"status":"held_independent_preparation","proof_payment_created":false}));}
    let candidate=&r["receipt"]["mathematical_candidate_product_preimage"];
    let expected=required(&manifest["preparation_dependency_readset"]["work_snapshot_sha256"],work)?;
    let leaf=required(&candidate["coordinates"],"lean_source_sha256")?;
    let demand=required(&r["receipt"]["registered_work"]["demand"],"demand_ref")?;
    let Some(_fence)=NativeJmdIssuerFence::try_open(db,candidate,&trusted,demand)? else{
        return Ok(json!({"status":"held_compatible_independent_producer_busy","kernel_invocations":0,"proof_payment_created":false}));
    };
    if let Some(existing)=read_issuer_existing_jmd_application(db,candidate,work,expected,demand,&trusted)?{
        if reopen_factored_preparation(db,&manifest)?["status"]!="preparation_current_at_reopen"{return Err("held_changed_independent_preparation".into());}
        return Ok(existing);
    }
    let reused=read_issuer_compatible_jmd_product(db,candidate,&trusted,demand)?;
    let (product,kernel_invocations,compiled)=if let Some(product)=reused{
        restore_issuer_checked_product(&root,db,&product,&trusted,demand)?;
        (product,0,None)
    }else{
        let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos();
        let batch=root.join(format!("independent-source-{}-{nonce}",std::process::id()));
        fs::create_dir(&batch)?;fs::set_permissions(&batch,fs::Permissions::from_mode(0o700))?;
        if fs::metadata(&batch)?.uid()!=meta.uid(){return Err("foreign independent root owner".into());}
        for (h,source) in &sources{write_atomic(&batch.join(format!("Jmd_{h}.lean")),source.as_bytes())?;}
        let attempt=execute_factored_candidate(&root,&batch,golden_root,head,&sources,&manifest,Some(&trusted))?;
        let dir=Path::new(required(&attempt,"directory")?);
        if attempt["source_units"]!=attempt["completed_candidate_units"]{
            return Ok(json!({"status":"held_independent_kernel_execution","attempt":attempt,"proof_payment_created":false}));}
        let (product,compiled_bytes)=checked_product_from_attempt(&batch,dir,&sources,&manifest,&attempt,candidate,&env,&trusted)?;
        (product,sources.len()+1,Some(compiled_bytes))
    };
    check_head(&golden,head)?;
    if reopen_factored_preparation(db,&manifest)?["status"]!="preparation_current_at_reopen"{return Err("held_changed_independent_preparation".into());}
    let mut issued=issue_native_jmd_application(db,c,g,op,q,rev,head,work,expected,candidate,&product,compiled.as_ref())?;
    issued["kernel_invocations"]=json!(kernel_invocations);
    issued["compatible_checked_product_reused"]=json!(kernel_invocations==0);
    Ok(issued)
}
#[cfg(not(unix))]
fn independent_issue(_: &Path,_:&sensiblaw_pg_source_store::DatabaseConfig,_:&str,_:&str,_:&str,_:&str,_:u64,_:&str,_:&str,_:&str)->Res<Value>{
    Err("independent issuer requires the trusted Unix deployment".into())
}
