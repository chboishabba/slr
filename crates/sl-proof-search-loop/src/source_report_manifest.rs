//! Historical source report manifest: bounded shard read, exact routing and
//! global binary spectral panel. No DB freshness or semantic authority.
use crate::world_observation::{PreparedNativeSourceReport,source_mp_incidence_diagnostic};
use sensiblaw_core::{progress::Progress,shared_incidence::SharedIncidence};
use serde_json::{Value,json};
use sha2::{Digest,Sha256};
use std::{collections::{BTreeMap,BTreeSet},io::Read,path::Path};

fn sha(bytes:&[u8])->String{format!("sha256:{:x}",Sha256::digest(bytes))}
fn digest(v:&Value)->Result<String,String>{Ok(sha(&serde_json::to_vec(v).map_err(|e|e.to_string())?))}
fn str_field<'a>(v:&'a Value,k:&str)->Result<&'a str,String>{v[k].as_str().ok_or_else(||format!("missing {k}"))}
fn num(v:&Value,k:&str)->Result<usize,String>{v[k].as_u64().and_then(|x|usize::try_from(x).ok()).ok_or_else(||format!("invalid {k}"))}
fn arr<'a>(v:&'a Value,k:&str)->Result<&'a Vec<Value>,String>{v[k].as_array().ok_or_else(||format!("missing array {k}"))}
fn read(path:&Path,max:usize)->Result<Vec<u8>,String>{
    let mut b=Vec::new();std::fs::File::open(path).map_err(|e|e.to_string())?.take(max as u64+1)
        .read_to_end(&mut b).map_err(|e|e.to_string())?;
    if b.len()>max{return Err("artifact exceeds bounded read budget".into());}Ok(b)
}
fn json_file(path:&Path,max:usize)->Result<Value,String>{serde_json::from_slice(&read(path,max)?).map_err(|e|e.to_string())}

fn manifest(path:&Path,expected:&str)->Result<Value,String>{
    let envelope=json_file(path,16*1024*1024)?;
    let m=&envelope["manifest"];
    if envelope["manifest_sha256"]!=expected||digest(m)?!=expected
        ||m["schema"]!="slr.source-report-window-export.v1"
        ||m["all_job_windows_exported"]!=true||m["single_read_only_transaction"]!=true
        ||m["global_query_complete"]!=false||m["global_mp_paid"]!=false||m["semantic_omission_authorized"]!=false{
        return Err("manifest identity or completion boundary mismatch".into());
    }
    for k in ["source_revision_ref","source_sha256","parser_run_ref","consumer_ref"]{if str_field(m,k)?.is_empty(){return Err("empty source binding".into());}}
    let mut first=0usize;
    for w in arr(m,"windows")?{
        let n=num(w,"selected_regions")?;
        if num(w,"first_region")?!=first||!(1..=64).contains(&n)
            ||w["file"]!=format!("window-{first:012}.json"){return Err("noncontiguous or invalid window manifest".into());}
        first=first.checked_add(n).ok_or("window count overflow")?;
    }
    if first==0||first!=num(m,"total_parser_job_regions")?{return Err("incomplete manifest".into());}
    Ok(m.clone())
}

fn shard(root:&Path,m:&Value,w:&Value)->Result<Value,String>{
    let bytes=read(&root.join(str_field(w,"file")?),128*1024*1024)?;
    if bytes.len()!=num(w,"capsule_bytes")?||sha(&bytes)!=str_field(w,"capsule_file_sha256")?{
        return Err("shard file hash mismatch".into());
    }
    let cap:Value=serde_json::from_slice(&bytes).map_err(|e|e.to_string())?;
    // File identity is pinned by the manifest. Exact original digest and
    // report validation follow once in from_manifest_capsule, before use.
    let input=&cap["factored_input"];
    let rel=&input["relations"];let names=&input["names"];let scope=&rel["window_scope"];
    for k in ["source_revision_ref","source_sha256","parser_run_ref"]{
        if rel[k]!=m[k]||names[k]!=m[k]{return Err("foreign source shard".into());}
    }
    if names["consumer_ref"]!=m["consumer_ref"]||scope["first_region"]!=w["first_region"]
        ||scope["selected_regions"]!=w["selected_regions"]||scope["total_parser_job_regions"]!=m["total_parser_job_regions"]{
        return Err("foreign window coordinate".into());
    }
    Ok(cap)
}

type Postings=BTreeMap<String,Vec<usize>>;
fn posting_json(rows:Vec<(usize,BTreeSet<String>)>)->Result<Postings,String>{
    let index=SharedIncidence::from_rows(rows).ok_or("duplicate index owner")?;
    Ok(index.coordinates().iter().map(|(k,v)|(k.clone(),v.iter().copied().collect())).collect())
}

/// Build only the routing metadata, global feature incidence and counts.
/// Role atoms stay in their original immutable shard. The returned digest
/// must be pinned by the caller before subsequent selective queries.
pub fn build_source_report_manifest_index(path:&Path,expected:&str)->Result<Value,String>{
    let m=manifest(path,expected)?;
    let root=path.parent().unwrap_or(Path::new("."));
    let windows=arr(&m,"windows")?;
    let progress=Progress::new("source-report-manifest-index","windows",Some(windows.len()));
    let mut name_rows=Vec::new();let mut predicate_rows=Vec::new();let mut region_rows=Vec::new();
    let mut feature_rows=Vec::new();let mut feature_regions=Vec::new();
    let mut exact_ref_rows=Vec::new();
    let mut unique_regions=BTreeSet::new();let mut unique_keys=BTreeSet::new();
    let mut unique_relations=BTreeSet::new();let mut unique_names=BTreeSet::new();
    let mut unique_batches=BTreeSet::new();
    let mut end=0usize;let mut totals=Vec::new();
    for (i,w) in windows.iter().enumerate(){
        let cap=shard(root,&m,w)?;
        let input=&cap["factored_input"];let rel=&input["relations"];let names=&input["names"];
        let prepared=PreparedNativeSourceReport::from_manifest_capsule(&cap,str_field(w,"original_input_sha256")?)
            .map_err(|e|format!("{e:?}"))?;
        let report=prepared.query("overview","",0,1).map_err(|e|format!("{e:?}"))?;
        let mut regions=BTreeSet::new();
        for coord in arr(&rel["window_scope"],"selected_region_coordinates")?{
            let r=str_field(coord,"region_ref")?;
            let key=str_field(coord,"compilation_key")?;
            let a=coord["span"][0].as_u64().and_then(|n|usize::try_from(n).ok()).ok_or("invalid span")?;
            let b=coord["span"][1].as_u64().and_then(|n|usize::try_from(n).ok()).ok_or("invalid span")?;
            if a<end||a>=b||!unique_regions.insert(r.to_owned())||!unique_keys.insert(key.to_owned()){
                return Err("cross-window region overlap or duplicate".into());
            }
            end=b;regions.insert(r.to_owned());
        }
        let batches=arr(rel,"original_factor_batches")?;
        for batch in batches{
            if !unique_batches.insert(str_field(batch,"batch_ref")?.to_owned()){return Err("duplicate batch".into());}
            let mut features=BTreeSet::new();
            for atom in batch["atoms"].as_object().ok_or("missing atoms")?.values(){
                features.insert(serde_json::to_string(&(&atom["pos"],&atom["dependency"],&atom["lemma"])).map_err(|e|e.to_string())?);
            }
            feature_rows.push((feature_regions.len(),features));
            feature_regions.push(str_field(batch,"region_ref")?.to_owned());
        }
        let mut exact_refs=regions.clone();
        for batch in batches{
            exact_refs.insert(str_field(batch,"batch_ref")?.to_owned());
            for (key,_) in batch["atoms"].as_object().ok_or("missing atoms")?{exact_refs.insert(key.clone());}
        }
        let mut predicates=BTreeSet::new();
        for row in arr(rel,"answers")?{
            exact_refs.insert(str_field(row,"relation_ref")?.to_owned());
            if !unique_relations.insert(str_field(row,"relation_ref")?.to_owned()){return Err("duplicate relation".into());}
            let batch=batches.get(num(row,"original_factor_batch_index")?).ok_or("foreign batch index")?;
            let head=arr(row,"role_inverse")?.first().ok_or("empty role inverse")?;
            let atom=batch["atoms"].get(str_field(head,"original_atom_ref")?).ok_or("unresolved atom")?;
            predicates.insert(str_field(atom,"lemma")?.to_lowercase());
        }
        let mut literals=BTreeSet::new();
        for name in arr(names,"demands")?{
            if !unique_names.insert(str_field(name,"demand_ref")?.to_owned()){return Err("duplicate name demand".into());}
            literals.insert(str_field(name,"candidate_search_literal")?.to_lowercase());
            exact_refs.insert(str_field(name,"demand_ref")?.to_owned());
        }
        name_rows.push((i,literals));predicate_rows.push((i,predicates));region_rows.push((i,regions));
        exact_ref_rows.push((i,exact_refs));
        totals.push(report["report"]["counts"].clone());
        progress.update(i+1,"verified shard and routing coordinates");
    }
    if unique_regions.len()!=num(&m,"total_parser_job_regions")?{return Err("region inventory incomplete".into());}
    let features=SharedIncidence::from_rows(feature_rows).ok_or("duplicate feature row")?;
    let mp=source_mp_incidence_diagnostic(&features);
    let body=json!({"schema":"slr.source-report-manifest-index.v1","manifest_sha256":expected,
        "source_revision_ref":m["source_revision_ref"],"source_sha256":m["source_sha256"],
        "parser_run_ref":m["parser_run_ref"],"consumer_ref":m["consumer_ref"],
        "window_count":windows.len(),"total_parser_job_regions":unique_regions.len(),
        "recorded_relation_count":unique_relations.len(),"recorded_name_alternative_count":unique_names.len(),
        "window_counts":totals,"name_postings":posting_json(name_rows)?,
        "predicate_postings":posting_json(predicate_rows)?,"region_postings":posting_json(region_rows)?,
        "exact_reference_postings":posting_json(exact_ref_rows)?,
        "global_mp":{"diagnostic":mp,"feature_row_region_refs":feature_regions,
            "scope":"all_exported_checked_factor_batches","integer_binary_moments":true,"omission_authorized":false},
        "ordering":"window_job_order_then_original_local_order",
        "all_exported_shards_verified":true,"current_database_revision_verified":false,
        "semantic_omission_authorized":false,"world_truth_paid":false});
    let result=json!({"index_sha256":digest(&body)?,"index":body});
    progress.finish("complete","manifest index and global candidate MP");
    Ok(result)
}

fn postings(index:&Value,axis:&str,key:&str,n:usize)->Result<BTreeSet<usize>,String>{
    let map=index[axis].as_object().ok_or("missing posting map")?;
    let Some(v)=map.get(key)else{return Ok(BTreeSet::new());};
    let a=v.as_array().ok_or("invalid posting list")?;
    let mut set=BTreeSet::new();
    for i in a{
        let i=i.as_u64().and_then(|x|usize::try_from(x).ok()).ok_or("invalid posting ordinal")?;
        if i>=n||!set.insert(i){return Err("invalid duplicate/outside posting".into());}
    }
    Ok(set)
}

fn verified_index(path:&Path,expected_manifest:&str,index_path:&Path,expected_index:&str)
    ->Result<(Value,Value),String>{
    let m=manifest(path,expected_manifest)?;
    let envelope=json_file(index_path,128*1024*1024)?;
    let index=&envelope["index"];
    let n=arr(&m,"windows")?.len();
    if envelope["index_sha256"]!=expected_index||digest(index)?!=expected_index
        ||index["schema"]!="slr.source-report-manifest-index.v1"
        ||index["manifest_sha256"]!=expected_manifest||num(index,"window_count")?!=n
        ||index["all_exported_shards_verified"]!=true||index["semantic_omission_authorized"]!=false
        ||index["current_database_revision_verified"]!=false||index["world_truth_paid"]!=false{
        return Err("untrusted index or index scope mismatch".into());
    }
    for k in ["source_revision_ref","source_sha256","parser_run_ref","consumer_ref","total_parser_job_regions"]{
        if m[k]!=index[k]{return Err("foreign index binding".into());}
    }
    Ok((m,envelope))
}

/// Route existing native reference sets without textual matching. Preserve
/// missing refs and multi-window ambiguity; no claim of formal payment.
fn route_exact_refs(index:&Value,refs:&BTreeSet<String>,n:usize)->Result<Value,String>{
    let mut routed=Vec::new();let mut held=Vec::new();let mut all=BTreeSet::new();
    if !index["exact_reference_postings"].is_object(){return Err("rebuild index for exact-reference routing".into());}
    for r in refs{
        let s=postings(index,"exact_reference_postings",r,n)?;
        if s.is_empty(){held.push(r.clone());}
        else{
            all.extend(s.iter().copied());
            routed.push(json!({"reference":r,"window_ordinals":s,"ambiguous_window_support":s.len()>1}));
        }
    }
    Ok(json!({"matched_references":routed,"unresolved_references":held,
        "retain_window_ordinals":all,"reference_join_only":true}))
}

/// Join a live-read review packet to an immutable historical index. Neither
/// historical source freshness nor cross-source identity follows. The
/// packet must be supplied by the native review owner; the digest records
/// the observation, not an external authentication claim.
pub fn route_source_report_review_frontier(path:&Path,manifest_digest:&str,index_path:&Path,index_digest:&str,
    review:&Value)->Result<Value,String>{
    let (m,envelope)=verified_index(path,manifest_digest,index_path,index_digest)?;
    let index=&envelope["index"];let n=arr(&m,"windows")?.len();
    if review["schema"]!="slr.source-report-review-frontier.v1"
        ||review["source_revision_ref"]!=m["source_revision_ref"]||review["consumer_ref"]!=m["consumer_ref"]
        ||review["single_read_only_transaction"]!=true||review["semantic_omission_authorized"]!=false
        ||review["world_truth_paid"]!=false{return Err("foreign review frontier".into());}
    let mut out=Vec::new();let mut retain=BTreeSet::<usize>::new();let mut ids=BTreeSet::new();
    for item in arr(review,"items")?{
        let id=str_field(item,"review_item_ref")?;
        if !ids.insert(id)||item["candidate_only"]!=true||item["creates_semantic_authority"]!=false
            ||item["claim_truth_promoted"]!=false{return Err("invalid review item".into());}
        let mut refs=BTreeSet::from([str_field(item,"semantic_ref")?.to_owned()]);
        for k in ["source_refs","provenance_refs"]{
            for r in arr(item,k)?{refs.insert(r.as_str().ok_or("invalid review reference")?.to_owned());}
        }
        let route=route_exact_refs(index,&refs,n)?;
        for i in arr(&route,"retain_window_ordinals")?{
            retain.insert(i.as_u64().and_then(|x|usize::try_from(x).ok()).ok_or("invalid window ordinal")?);
        }
        // Source-revision-wide references or unlocated evidence remain
        // explicitly unresolved rather than being projected to every atom.
        out.push(json!({"review_item":item,"route":route,
            "native_review_coordinate_resolved":false,"formal_premise_established":false}));
    }
    Ok(json!({"schema":"slr.source-report-protected-review-route.v1",
        "manifest_sha256":manifest_digest,"index_sha256":index_digest,"review_frontier_sha256":digest(review)?,
        "source_revision_ref":m["source_revision_ref"],"consumer_ref":m["consumer_ref"],
        "review_store_present":review["review_store_present"],"items":out,
        "retain_window_ordinals":retain,"all_original_windows_retained":true,
        "formal_protection_inventory_complete":false,"protected_omission_licence_paid":false,
        "current_database_revision_verified":false,"semantic_omission_authorized":false,"world_truth_paid":false}))
}

/// The trusted index pins completeness of routing over the historical
/// manifest, not live DB truth. Reverify each opened shard against manifest.
/// Name and relation pages have independent offsets even though the public
/// query uses one common requested offset.
pub fn query_source_report_manifest(path:&Path,expected_manifest:&str,index_path:&Path,expected_index:&str,
    kind:&str,needle:&str,offset:usize,limit:usize)->Result<Value,String>{
    let (m,envelope)=verified_index(path,expected_manifest,index_path,expected_index)?;
    let index=&envelope["index"];
    let windows=arr(&m,"windows")?;let n=windows.len();
    if !(1..=100).contains(&limit)||(kind=="overview"&&!needle.is_empty())||(kind!="overview"&&needle.trim().is_empty()){
        return Err("invalid query".into());
    }
    let selected=match kind{
        "overview"=>(0..n).collect(),
        "predicate"=>postings(index,"predicate_postings",&needle.to_lowercase(),n)?,
        "region"=>postings(index,"region_postings",needle,n)?,
        "name"=>postings(index,"name_postings",&needle.to_lowercase(),n)?,
        "pair"=>{
            let p:[String;2]=serde_json::from_str(needle).map_err(|e|e.to_string())?;
            let p=p.map(|s|s.to_lowercase());
            if p[0]==p[1]||p.iter().any(|s|s.trim().is_empty()){return Err("invalid pair".into());}
            // Union needed for independent name page. The existing local
            // pair consumer enforces same-region and distinct-factor checks.
            let mut a=postings(index,"name_postings",&p[0],n)?;
            a.extend(postings(index,"name_postings",&p[1],n)?);a
        },
        _=>return Err("invalid query kind".into())
    };
    let root=path.parent().unwrap_or(Path::new("."));
    let progress=Progress::new("source-report-manifest-query","windows",Some(selected.len()));
    let mut relation_count=0usize;let mut name_count=0usize;let mut direct_count=0usize;
    let mut relations=Vec::new();let mut names=Vec::new();let mut opened=0usize;
    let counts=arr(index,"window_counts")?;
    if counts.len()!=n{return Err("window count index mismatch".into());}
    for (done,i) in selected.iter().copied().enumerate(){
        // Trusted overview counts are already in the verified index.
        // Reopen only windows intersecting the requested page.
        if kind=="overview"{
            let rc=num(&counts[i],"predicates")?;
            let ro=offset.saturating_sub(relation_count);
            if ro>=rc||relations.len()==limit{
                relation_count=relation_count.checked_add(rc).ok_or("relation count overflow")?;
                progress.update(done+1,"overview count reused; no shard reopened");
                continue;
            }
        }
        let cap=shard(root,&m,&windows[i])?;
        opened+=1;
        let prepared=PreparedNativeSourceReport::from_manifest_capsule(&cap,str_field(&windows[i],"original_input_sha256")?)
            .map_err(|e|format!("{e:?}"))?;
        let first=prepared.query(kind,needle,0,1).map_err(|e|format!("{e:?}"))?;
        let q=&first["report"]["query"];
        let rc=num(q,"match_count")?;let nc=num(q,"matching_name_occurrence_count")?;
        if kind=="overview"&&rc!=num(&counts[i],"predicates")?{return Err("overview count mismatch".into());}
        if let Some(v)=q["direct_name_match_count"].as_u64(){direct_count=direct_count.checked_add(usize::try_from(v).map_err(|_|"direct count overflow")?).ok_or("direct count overflow")?;}
        let ro=offset.saturating_sub(relation_count);
        let no=offset.saturating_sub(name_count);
        if ro<rc&&relations.len()<limit{
            let r=prepared.query(kind,needle,ro,limit-relations.len()).map_err(|e|format!("{e:?}"))?;
            for row in arr(&r["report"],"relations")?{
                relations.push(json!({"window_first_region":windows[i]["first_region"],"relation":row}));
            }
        }
        if no<nc&&names.len()<limit{
            let r=prepared.query(kind,needle,no,limit-names.len()).map_err(|e|format!("{e:?}"))?;
            for row in arr(&r["report"]["query"],"matching_name_occurrence_page")?{
                names.push(json!({"window_first_region":windows[i]["first_region"],"name_occurrence":row}));
            }
        }
        relation_count=relation_count.checked_add(rc).ok_or("relation count overflow")?;
        name_count=name_count.checked_add(nc).ok_or("name count overflow")?;
        progress.update(done+1,"selected shard verified and queried");
    }
    progress.finish("complete","historical routed query");
    Ok(json!({"schema":"slr.source-report-manifest-query.v1","manifest_sha256":expected_manifest,
        "index_sha256":expected_index,"source_revision_ref":m["source_revision_ref"],"source_sha256":m["source_sha256"],
        "parser_run_ref":m["parser_run_ref"],"consumer_ref":m["consumer_ref"],
        "scope":"complete_exported_recorded_job_windows","ordering":index["ordering"],
        "query":{"kind":kind,"literal":needle,"offset":offset,"limit":limit,
            "match_count":relation_count,"direct_name_match_count":if matches!(kind,"name"|"pair"){Some(direct_count)}else{None},
            "matching_name_occurrence_count":name_count,
            "next_offset":if offset.saturating_add(relations.len())<relation_count{Some(offset+relations.len())}else{None},
            "name_occurrence_next_offset":if offset.saturating_add(names.len())<name_count{Some(offset+names.len())}else{None}},
        "relations":relations,"matching_name_occurrences":names,
        "windows_opened":opened,"windows_routed":selected.len(),"total_windows":n,
        "global_mp_recomputations":0,"local_mp_recomputations":0,
        "global_recorded_routing_complete_for_pinned_index":true,"current_database_revision_verified":false,
        "semantic_omission_authorized":false,"world_absence_paid":false,"world_truth_paid":false}))
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn exact_reference_routing_preserves_ambiguity_and_missing_coordinates(){
        let index=json!({"exact_reference_postings":{"r":[1],"shared":[0,2]}});
        let refs=BTreeSet::from(["r".to_owned(),"shared".to_owned(),"unlocated".to_owned()]);
        let route=route_exact_refs(&index,&refs,3).unwrap();
        assert_eq!(route["retain_window_ordinals"],json!([0,1,2]));
        assert_eq!(route["unresolved_references"],json!(["unlocated"]));
        assert_eq!(route["matched_references"][1]["ambiguous_window_support"],true);
        assert!(route_exact_refs(&json!({}),&refs,3).is_err());
    }
    #[test]
    fn posting_union_keeps_independent_name_pages(){
        let p=json!({"name_postings":{"a":[0,2],"b":[1,2]}});
        let mut a=postings(&p,"name_postings","a",3).unwrap();
        a.extend(postings(&p,"name_postings","b",3).unwrap());
        assert_eq!(a,BTreeSet::from([0,1,2]));
        assert!(postings(&p,"name_postings","missing",3).unwrap().is_empty());
        assert!(postings(&p,"name_postings","a",2).is_err());
    }
    #[test]
    fn global_binary_moments_match_existing_dense_candidate_mp(){
        use crate::world_observation::source_mp_candidate_diagnostic;
        let rows=vec![BTreeSet::from(["a".to_owned(),"b".to_owned()]),BTreeSet::from(["a".to_owned()]),
            BTreeSet::from(["c".to_owned()]),BTreeSet::new(),BTreeSet::from(["b".to_owned()])];
        let incidence=SharedIncidence::from_rows(rows.iter().cloned().enumerate()).unwrap();
        let a=source_mp_candidate_diagnostic(&rows);let b=source_mp_incidence_diagnostic(&incidence);
        assert_eq!(a["feature_columns"],b["feature_columns"]);
        assert_eq!(a["above_edge_modes"],b["above_edge_modes"]);
        for k in ["variance","mp_upper"]{assert!((a[k].as_f64().unwrap()-b[k].as_f64().unwrap()).abs()<1e-12);}
        for (x,y) in a["eigenvalues"].as_array().unwrap().iter().zip(b["eigenvalues"].as_array().unwrap()){
            assert!((x.as_f64().unwrap()-y.as_f64().unwrap()).abs()<1e-10);
        }
    }
}
