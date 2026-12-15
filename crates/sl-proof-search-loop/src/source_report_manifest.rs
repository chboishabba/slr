//! Historical source report manifest: bounded shard read, exact routing and
//! global binary spectral panel. No DB freshness or semantic authority.
use crate::world_observation::{PreparedNativeSourceReport,source_mp_incidence_diagnostic};
use sensiblaw_core::{progress::Progress,shared_incidence::SharedIncidence,shared_posting_codec::{SharedPostingCodec,AxisMultiplicities,decode_restart}};
use crate::source_mention_fibre::MentionFibreBuilder;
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
#[derive(Default)]
struct ReportIndexAccumulator{
    name_rows:Vec<(usize,BTreeSet<String>)>,predicate_rows:Vec<(usize,BTreeSet<String>)>,
    region_rows:Vec<(usize,BTreeSet<String>)>,feature_rows:Vec<(usize,BTreeSet<String>)>,
    feature_regions:Vec<String>,exact_ref_rows:Vec<(usize,BTreeSet<String>)>,
    mention_fibres:MentionFibreBuilder,global_region_ordinal:usize,
    unique_regions:BTreeSet<String>,unique_keys:BTreeSet<String>,unique_relations:BTreeSet<String>,
    unique_names:BTreeSet<String>,unique_batches:BTreeSet<String>,end:usize,totals:Vec<Value>,
}
impl ReportIndexAccumulator{
    fn push(&mut self,i:usize,w:&Value,cap:&Value)->Result<(),String>{
        if i!=self.totals.len(){return Err("noncontiguous index window".into());}
        let input=&cap["factored_input"];let rel=&input["relations"];let names=&input["names"];
        let prepared=PreparedNativeSourceReport::from_manifest_capsule(cap,str_field(w,"original_input_sha256")?)
            .map_err(|e|format!("{e:?}"))?;
        let report=prepared.query("overview","",0,1).map_err(|e|format!("{e:?}"))?;
        let role_incidence=prepared.mention_role_incidence().map_err(|e|format!("{e:?}"))?;
        let mut regions=BTreeSet::new();let mut region_coords=BTreeMap::new();
        for coord in arr(&rel["window_scope"],"selected_region_coordinates")?{
            let r=str_field(coord,"region_ref")?;
            let key=str_field(coord,"compilation_key")?;
            let a=coord["span"][0].as_u64().and_then(|n|usize::try_from(n).ok()).ok_or("invalid span")?;
            let b=coord["span"][1].as_u64().and_then(|n|usize::try_from(n).ok()).ok_or("invalid span")?;
            if a<self.end||a>=b||!self.unique_regions.insert(r.to_owned())||!self.unique_keys.insert(key.to_owned()){
                return Err("cross-window region overlap or duplicate".into());
            }
            self.end=b;regions.insert(r.to_owned());
            region_coords.insert(r.to_owned(),(self.global_region_ordinal,a as u64));self.global_region_ordinal+=1;
        }
        let batches=arr(rel,"original_factor_batches")?;
        for batch in batches{
            if !self.unique_batches.insert(str_field(batch,"batch_ref")?.to_owned()){return Err("duplicate batch".into());}
            let features=crate::world_observation::source_report_batch_feature_row(batch).ok_or("invalid feature row")?;
            self.feature_rows.push((self.feature_regions.len(),features));
            self.feature_regions.push(str_field(batch,"region_ref")?.to_owned());
        }
        let mut exact_refs=regions.clone();
        for batch in batches{
            exact_refs.insert(str_field(batch,"batch_ref")?.to_owned());
            for (key,_) in batch["atoms"].as_object().ok_or("missing atoms")?{exact_refs.insert(key.clone());}
        }
        let mut predicates=BTreeSet::new();
        for row in arr(rel,"answers")?{
            exact_refs.insert(str_field(row,"relation_ref")?.to_owned());
            if !self.unique_relations.insert(str_field(row,"relation_ref")?.to_owned()){return Err("duplicate relation".into());}
            let batch=batches.get(num(row,"original_factor_batch_index")?).ok_or("foreign batch index")?;
            let head=arr(row,"role_inverse")?.first().ok_or("empty role inverse")?;
            let atom=batch["atoms"].get(str_field(head,"original_atom_ref")?).ok_or("unresolved atom")?;
            predicates.insert(str_field(atom,"lemma")?.to_lowercase());
        }
        let mut literals=BTreeSet::new();
        for (ordinal,name) in arr(names,"demands")?.iter().enumerate(){
            let region=str_field(&name["original_coordinate"],"original_region_ref")?;
            let &(region_ordinal,region_start)=region_coords.get(region).ok_or("foreign mention region")?;
            let support=role_incidence.owners_for(&ordinal).map(|s|s.iter().copied().collect()).unwrap_or_default();
            self.mention_fibres.observe(i,ordinal,region_ordinal,region_start,name,support)?;
            if !self.unique_names.insert(str_field(name,"demand_ref")?.to_owned()){return Err("duplicate name demand".into());}
            literals.insert(str_field(name,"candidate_search_literal")?.to_lowercase());
            exact_refs.insert(str_field(name,"demand_ref")?.to_owned());
        }
        self.name_rows.push((i,literals));self.predicate_rows.push((i,predicates));self.region_rows.push((i,regions));
        self.exact_ref_rows.push((i,exact_refs));
        self.totals.push(report["report"]["counts"].clone());
        Ok(())
    }
    fn finish(self,m:&Value,expected:&str,exported:bool)->Result<Value,String>{
        let windows=arr(m,"windows")?;
        let Self{name_rows,predicate_rows,region_rows,feature_rows,feature_regions,exact_ref_rows,
            mention_fibres,unique_regions,unique_relations,unique_names,totals,..}=self;
        if totals.len()!=windows.len(){return Err("index window count mismatch".into());}
    if unique_regions.len()!=num(m,"total_parser_job_regions")?{return Err("region inventory incomplete".into());}
    let features=SharedIncidence::from_rows(feature_rows).ok_or("duplicate feature row")?;
    let mp=source_mp_incidence_diagnostic(&features);
    let axes=BTreeMap::from([
        ("name_postings".to_owned(),posting_json(name_rows)?),
        ("predicate_postings".to_owned(),posting_json(predicate_rows)?),
        ("region_postings".to_owned(),posting_json(region_rows)?),
        ("exact_reference_postings".to_owned(),posting_json(exact_ref_rows)?),
    ]);
    let legacy_posting_bytes=serde_json::to_vec(&axes).map_err(|e|e.to_string())?.len();
    let compressed=SharedPostingCodec::encode(axes.clone(),windows.len()).ok_or("posting codec encode failed")?;
    if compressed.decode(windows.len()).as_ref()!=Some(&axes){return Err("posting inverse mismatch".into());}
    drop(axes);
    let posting_core=json!({"supports":compressed.supports,"axes":compressed.axes});
    let compressed_posting_bytes=serde_json::to_vec(&posting_core).map_err(|e|e.to_string())?.len();
    let mention_fibres=mention_fibres.finish()?;
    let mut body=json!({"schema":"slr.source-report-manifest-index.v2","manifest_sha256":expected,
        "source_revision_ref":m["source_revision_ref"],"source_sha256":m["source_sha256"],
        "parser_run_ref":m["parser_run_ref"],"consumer_ref":m["consumer_ref"],
        "window_count":windows.len(),"total_parser_job_regions":unique_regions.len(),
        "recorded_relation_count":unique_relations.len(),"recorded_name_alternative_count":unique_names.len(),
        "window_counts":totals,"posting_core":posting_core,"mention_fibres":mention_fibres,
        "posting_codec_receipt":{"legacy_posting_map_compact_json_bytes":legacy_posting_bytes,
            "shared_posting_core_compact_json_bytes":compressed_posting_bytes,
            "exact_posting_inverse_verified":true,"physical_storage_budget_paid":false},
        "global_mp":{"diagnostic":mp,"feature_row_region_refs":feature_regions,
            "scope":"all_exported_checked_factor_batches","integer_binary_moments":true,"omission_authorized":false},
        "ordering":"window_job_order_then_original_local_order",
        "all_exported_shards_verified":exported,"current_database_revision_verified":false,
        "semantic_omission_authorized":false,"world_truth_paid":false});
    if !exported{
        body["all_native_window_inputs_verified"]=json!(true);
        body["capsule_files_written"]=json!(false);
    }
    // Hash the parse/encode normal form that later readers verify. This keeps
    // the full index authenticated while avoiding writer-side map-order drift.
    let body_bytes=serde_json::to_vec(&body).map_err(|e|e.to_string())?;
    let canonical_body:Value=serde_json::from_slice(&body_bytes).map_err(|e|e.to_string())?;
    let result=json!({"index_sha256":digest(&canonical_body)?,"index":canonical_body});
        Ok(result)
    }
}

pub fn build_source_report_manifest_index(path:&Path,expected:&str)->Result<Value,String>{
    let m=manifest(path,expected)?;
    let root=path.parent().unwrap_or(Path::new("."));
    let windows=arr(&m,"windows")?;
    let progress=Progress::new("source-report-manifest-index","windows",Some(windows.len()));
    let mut accumulator=ReportIndexAccumulator::default();
    for (i,w) in windows.iter().enumerate(){
        let cap=shard(root,&m,w)?;
        accumulator.push(i,w,&cap)?;
        progress.update(i+1,"verified shard and routing coordinates");
    }
    let result=accumulator.finish(&m,expected,true)?;
    progress.finish("complete","manifest index and global candidate MP");
    Ok(result)
}

/// Direct bounded native producer. The operator's caller must feed all
/// windows from one successful original read-only transaction, then finish.
/// No capsule file, no new source or semantic owner; only routing metadata
/// and exact shared feature/mention incidence survive each push.
pub struct NativeReportRoutingBuilder{
    revision:String,parser:String,consumer:String,expected_source_sha:String,count:usize,
    entries:Vec<Value>,next:usize,total:Option<usize>,accumulator:ReportIndexAccumulator,
}
impl NativeReportRoutingBuilder{
    pub fn new(revision:&str,parser:&str,consumer:&str,expected_source_sha:&str,count:usize)->Result<Self,String>{
        if revision.is_empty()||parser.is_empty()||consumer.is_empty()||!(1..=64).contains(&count)
            ||expected_source_sha.len()!=64||!expected_source_sha.bytes().all(|b|b.is_ascii_hexdigit()&&!b.is_ascii_uppercase()){
            return Err("invalid native routing source scope".into());
        }
        Ok(Self{revision:revision.into(),parser:parser.into(),consumer:consumer.into(),
            expected_source_sha:expected_source_sha.into(),count,entries:Vec::new(),next:0,total:None,
            accumulator:ReportIndexAccumulator::default()})
    }
    pub fn push(&mut self,first:usize,input:&Value)->Result<(),String>{
        let rel=&input["relations"];let names=&input["names"];let scope=&rel["window_scope"];
        let total=num(scope,"total_parser_job_regions")?;let n=num(scope,"selected_regions")?;
        if first!=self.next||num(scope,"first_region")?!=first||num(scope,"requested_regions")?!=self.count
            ||self.total.is_some_and(|old|old!=total)||first>=total||n!=self.count.min(total-first)
            ||rel["source_revision_ref"]!=self.revision||rel["source_sha256"]!=self.expected_source_sha
            ||rel["parser_run_ref"]!=self.parser||names["consumer_ref"]!=self.consumer
            ||input["shared_transaction_snapshot"]!=true||scope["global_query_complete"]!=false||scope["global_mp_paid"]!=false{
            return Err("foreign native window input".into());
        }
        let cap=crate::world_observation::compact_native_source_report_inputs(input).map_err(|e|format!("{e:?}"))?;
        let entry=json!({"first_region":first,"selected_regions":n,
            "original_input_sha256":str_field(&cap,"original_input_sha256")?});
        self.accumulator.push(self.entries.len(),&entry,&cap)?;
        self.entries.push(entry);self.total=Some(total);self.next=first+n;
        Ok(())
    }
    pub fn finish(self,completed_total:usize)->Result<Value,String>{
        if completed_total==0||self.total!=Some(completed_total)||self.next!=completed_total{return Err("incomplete native routing fold".into());}
        let m=json!({"schema":"slr.source-report-native-window-snapshot.v1",
            "source_revision_ref":self.revision,"source_sha256":self.expected_source_sha,
            "parser_run_ref":self.parser,"consumer_ref":self.consumer,
            "total_parser_job_regions":completed_total,"requested_window_regions":self.count,"windows":self.entries,
            "all_job_windows_projected":true,"capsule_files_written":false,"single_read_only_transaction":true,
            "global_query_complete":false,"global_mp_paid":false,"semantic_omission_authorized":false});
        let md=digest(&m)?;
        let e=self.accumulator.finish(&m,&md,false)?;
        let id=str_field(&e,"index_sha256")?;
        let packet=routing_projection_from_verified(&m,&e,&md,id)?;
        Ok(json!({"schema":"slr.native-report-routing-build.v1","routing":packet,
            "window_count":e["index"]["window_count"],"recorded_relation_count":e["index"]["recorded_relation_count"],
            "recorded_name_alternative_count":e["index"]["recorded_name_alternative_count"],
            "mention_metrics":e["index"]["mention_fibres"]["metrics"],
            "posting_codec_receipt":e["index"]["posting_codec_receipt"],
            "global_mp":e["index"]["global_mp"],"capsule_files_written":false,
            "semantic_omission_authorized":false,"world_truth_paid":false}))
    }
}

fn postings(index:&Value,axis:&str,key:&str,n:usize)->Result<BTreeSet<usize>,String>{
    if index["schema"]=="slr.source-report-manifest-index.v2"{
        // Digest-pinned canonical table: decode just the selected restart
        // block, not every original long reference or support set.
        let core=&index["posting_core"];
        let blocks=core["axes"][axis].as_array().ok_or("missing compressed axis")?;
        let pos=blocks.partition_point(|b|b[0].as_str().is_some_and(|s|s<=key));
        if pos==0{return Ok(BTreeSet::new());}
        let block=&blocks[pos-1];
        let first=block[0].as_str().ok_or("invalid restart key")?;
        let integer=|v:&Value|v.as_u64().and_then(|x|usize::try_from(x).ok());
        let first_id=integer(&block[1]).ok_or("invalid support")?;
        let entries=block[2].as_array().ok_or("invalid restart block")?;
        if entries.len()>=sensiblaw_core::shared_posting_codec::RESTART{return Err("oversized restart block".into());}
        let id=sensiblaw_core::shared_posting_codec::lookup_restart(first,first_id,
            entries.iter().map(|e|Some((integer(&e[0])?,e[1].as_str()?,integer(&e[2])?))),key)
            .ok_or("malformed restart block")?;
        let Some(id)=id else{return Ok(BTreeSet::new());};
        let a=core["supports"].as_array().and_then(|s|s.get(id)).and_then(Value::as_array).ok_or("unresolved support")?;
        let mut set=BTreeSet::new();
        for i in a{
            let i=i.as_u64().and_then(|x|usize::try_from(x).ok()).ok_or("invalid posting ordinal")?;
            if i>=n||!set.insert(i){return Err("invalid duplicate/outside posting".into());}
        }
        if set.is_empty(){return Err("empty encoded support".into());}
        return Ok(set);
    }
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
        ||!matches!(index["schema"].as_str(),Some("slr.source-report-manifest-index.v1"|"slr.source-report-manifest-index.v2"))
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

/// Reopen one normalized literal fibre, retaining its original source
/// witness per occurrence. The index only stores compact routing geometry.
pub fn query_source_report_mention_fibre(path:&Path,manifest_digest:&str,index_path:&Path,index_digest:&str,
    literal:&str,offset:usize,limit:usize)->Result<Value,String>{
    if literal.trim().is_empty()||!(1..=100).contains(&limit){return Err("invalid mention fibre query".into());}
    let (m,envelope)=verified_index(path,manifest_digest,index_path,index_digest)?;
    let f=&envelope["index"]["mention_fibres"];
    if f["schema"]!="slr.shared-source-mention-fibre.v1"{return Err("rebuild shared mention index".into());}
    let symbols=arr(f,"symbols")?;let groups=arr(f,"normalized_groups")?;
    let key=literal.to_lowercase();
    let symbol=|v:&Value|->Result<&str,String>{
        let id=v.as_u64().and_then(|n|usize::try_from(n).ok()).ok_or("invalid symbol id")?;
        symbols.get(id).and_then(Value::as_str).ok_or_else(||"unknown symbol".into())
    };
    let mut lo=0;let mut hi=groups.len();
    while lo<hi{
        let mid=lo+(hi-lo)/2;
        if symbol(&groups[mid][0])?<key.as_str(){lo=mid+1;}else{hi=mid;}
    }
    let empty=Vec::new();
    let ids=if lo<groups.len()&&symbol(&groups[lo][0])?==key{
        groups[lo][1].as_array().ok_or("invalid occurrence support")?
    }else{&empty};
    let rows=arr(f,"occurrences")?;
    let windows=arr(&m,"windows")?;
    let root=path.parent().unwrap_or(Path::new("."));
    let mut selected=BTreeMap::<usize,Vec<(usize,usize)>>::new();
    for id in ids.iter().skip(offset).take(limit){
        let id=id.as_u64().and_then(|n|usize::try_from(n).ok()).ok_or("invalid occurrence id")?;
        let r=rows.get(id).ok_or("missing occurrence")?;
        let window=r[1].as_u64().and_then(|n|usize::try_from(n).ok()).ok_or("invalid window")?;
        let ordinal=r[2].as_u64().and_then(|n|usize::try_from(n).ok()).ok_or("invalid local demand")?;
        selected.entry(window).or_default().push((id,ordinal));
    }
    let mut out=BTreeMap::new();
    let mut support_out=BTreeMap::new();
    for (window,occurrences) in &selected{
        let w=windows.get(*window).ok_or("foreign window")?;
        let cap=shard(root,&m,w)?;
        let prepared=PreparedNativeSourceReport::from_manifest_capsule(&cap,str_field(w,"original_input_sha256")?)
            .map_err(|e|format!("{e:?}"))?;
        let role_incidence=prepared.mention_role_incidence().map_err(|e|format!("{e:?}"))?;
        let input=&cap["factored_input"];
        let demands=arr(&input["names"],"demands")?;
        let coords=arr(&input["relations"]["window_scope"],"selected_region_coordinates")?;
        for &(id,ordinal) in occurrences{
            let r=&rows[id];let demand=demands.get(ordinal).ok_or("missing original demand")?;
            let coord=&demand["original_coordinate"];
            let global_region=r[3].as_u64().and_then(|n|usize::try_from(n).ok()).ok_or("invalid region id")?;
            let local=global_region.checked_sub(num(w,"first_region")?).ok_or("foreign region")?;
            let region=coords.get(local).ok_or("missing region")?;
            let base=region["span"][0].as_u64().ok_or("invalid region base")?;
            let start=base.checked_add(r[4].as_u64().ok_or("invalid relative start")?).ok_or("span overflow")?;
            let end=base.checked_add(r[5].as_u64().ok_or("invalid relative end")?).ok_or("span overflow")?;
            if coord["literal"]!=symbol(&r[0])?||coord["literal"].as_str().ok_or("invalid literal")?.to_lowercase()!=key
                ||coord["original_region_ref"]!=region["region_ref"]||coord["span"]!=json!([start,end])
                ||demand["page_search_candidate"]!=r[7]{return Err("mention occurrence inverse mismatch".into());}
            let (observed_labels,nominal,_)=crate::source_mention_fibre::observed_mention_labels(demand)?;
            let label_sig=r[6].as_u64().and_then(|n|usize::try_from(n).ok()).ok_or("invalid label signature")?;
            let encoded=arr(f,"label_signatures")?.get(label_sig).and_then(Value::as_array).ok_or("missing label signature")?;
            let labels=encoded.iter().map(|v|symbol(v).map(str::to_owned)).collect::<Result<BTreeSet<_>,_>>()?;
            if labels!=observed_labels||r[8].as_bool()!=Some(nominal){return Err("mention label inverse mismatch".into());}
            let support=role_incidence.owners_for(&ordinal).map(|s|s.iter().copied().collect::<Vec<_>>()).unwrap_or_default();
            let support_id=r[9].as_u64().and_then(|n|usize::try_from(n).ok()).ok_or("invalid role signature")?;
            let encoded=arr(f,"local_relation_role_support_signatures")?.get(support_id).ok_or("missing role signature")?;
            if *encoded!=json!(support){return Err("mention role incidence inverse mismatch".into());}
            support_out.insert(id,mention_role_records(input,demand,support)?);
            out.insert(id,demand.clone());
        }
    }
    Ok(json!({"schema":"slr.source-report-mention-fibre-query.v1","manifest_sha256":manifest_digest,
        "index_sha256":index_digest,"normalized_literal":key,"occurrence_count":ids.len(),
        "offset":offset,"limit":limit,"next_offset":if offset.saturating_add(out.len())<ids.len(){Some(offset+out.len())}else{None},
        "original_demands":out.into_values().collect::<Vec<_>>(),
        "recorded_role_support":support_out.into_values().collect::<Vec<_>>(),"windows_opened":selected.len(),
        "lexical_equivalence_only":true,"identity_paid":false,"world_absence_paid":false,
        "current_database_revision_verified":false,"semantic_omission_authorized":false}))
}

fn mention_role_records(input:&Value,demand:&Value,support:Vec<(usize,usize)>)->Result<Value,String>{
    let mut exact=Vec::new();
    for (relation,role) in support{
        let relation=arr(&input["relations"],"answers")?.get(relation).ok_or("missing relation")?;
        let occurrence=arr(relation,"role_inverse")?.get(role).ok_or("missing role")?;
        exact.push(json!({"relation_ref":relation["relation_ref"],"local_role_ordinal":role,
            "original_role":occurrence["original_role"],"original_atom_ref":occurrence["original_atom_ref"]}));
    }
    Ok(json!({"demand_ref":demand["demand_ref"],"recorded_role_containment":exact,
        "semantic_actor_identity_paid":false}))
}

/// Route existing native reference sets without textual matching. Preserve
/// missing refs and multi-window ambiguity; no claim of formal payment.
fn route_exact_refs(index:&Value,refs:&BTreeSet<String>,n:usize)->Result<Value,String>{
    let mut routed=Vec::new();let mut held=Vec::new();let mut all=BTreeSet::new();
    if !index["exact_reference_postings"].is_object()&&!index["posting_core"]["axes"]["exact_reference_postings"].is_array(){return Err("rebuild index for exact-reference routing".into());}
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
    route_review_on_index(&m,&envelope["index"],manifest_digest,index_digest,review)
}

fn review_item_refs(item:&Value)->Result<BTreeSet<String>,String>{
    let mut refs=BTreeSet::from([str_field(item,"semantic_ref")?.to_owned()]);
    for k in ["source_refs","provenance_refs"]{
        for r in arr(item,k)?{refs.insert(r.as_str().ok_or("invalid review reference")?.to_owned());}
    }
    Ok(refs)
}

/// Exact union of required references, not an inferred textual match.
pub fn source_report_review_routing_keys(review:&Value)->Result<BTreeSet<(String,String)>,String>{
    let mut keys=BTreeSet::new();
    for item in arr(review,"items")?{
        keys.extend(review_item_refs(item)?.into_iter().map(|r|("exact_reference_postings".to_owned(),r)));
    }
    Ok(keys)
}

fn route_review_on_index(m:&Value,index:&Value,manifest_digest:&str,index_digest:&str,review:&Value)->Result<Value,String>{
    let n=arr(m,"windows")?.len();
    if review["schema"]!="slr.source-report-review-frontier.v1"
        ||review["source_revision_ref"]!=m["source_revision_ref"]||review["consumer_ref"]!=m["consumer_ref"]
        ||review["single_read_only_transaction"]!=true||review["semantic_omission_authorized"]!=false
        ||review["world_truth_paid"]!=false{return Err("foreign review frontier".into());}
    let mut out=Vec::new();let mut retain=BTreeSet::<usize>::new();let mut ids=BTreeSet::new();
    for item in arr(review,"items")?{
        let id=str_field(item,"review_item_ref")?;
        if !ids.insert(id)||item["candidate_only"]!=true||item["creates_semantic_authority"]!=false
            ||item["claim_truth_promoted"]!=false{return Err("invalid review item".into());}
        let route=route_exact_refs(index,&review_item_refs(item)?,n)?;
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
    let root=path.parent().unwrap_or(Path::new("."));
    query_source_report_manifest_with_loader(path,expected_manifest,index_path,expected_index,
        kind,needle,offset,limit,|m,w|shard(root,m,w))
}

/// Reopen the selected original window directly from a native read owner.
/// The original input digest is checked by the same prepared capsule owner.
/// The manifest and index are historical routing metadata; unselected
/// regions are not reverified against the current database.
pub fn query_source_report_manifest_native(path:&Path,expected_manifest:&str,index_path:&Path,expected_index:&str,
    revision:&str,parser_run:&str,consumer:&str,kind:&str,needle:&str,offset:usize,limit:usize,
    reader:&mut dyn FnMut(usize,usize)->Result<Value,String>)->Result<Value,String>{
    let m=manifest(path,expected_manifest)?;
    if m["source_revision_ref"]!=revision||m["parser_run_ref"]!=parser_run||m["consumer_ref"]!=consumer{
        return Err("native reader source/consumer mismatch".into());
    }
    let mut result=query_source_report_manifest_with_loader(path,expected_manifest,index_path,expected_index,
        kind,needle,offset,limit,|m,w|native_window_capsule(m,w,reader))?;
    result["retrieval_owner"]=json!("native_postgresql_selected_windows");
    result["selected_windows_original_digest_verified"]=json!(true);
    result["selected_window_check_nonvacuous"]=json!(num(&result,"windows_opened")?>0);
    result["capsule_files_required"]=json!(false);
    // Historical global counts/index still require independently checked
    // current inventory if a consumer requests current completeness.
    result["current_database_revision_verified"]=json!(false);
    Ok(result)
}

fn native_window_capsule(m:&Value,w:&Value,reader:&mut dyn FnMut(usize,usize)->Result<Value,String>)->Result<Value,String>{
    let cap=observe_native_window_capsule(m,w,reader)?;
    if cap["original_input_sha256"]!=w["original_input_sha256"]{
        return Err("native reopened original digest mismatch".into());
    }
    Ok(cap)
}

fn observe_native_window_capsule(m:&Value,w:&Value,reader:&mut dyn FnMut(usize,usize)->Result<Value,String>)->Result<Value,String>{
            // Last window may have fewer selected jobs than the requested
            // size (64 in the original book export). Recover the original
            // requested size from the first full window, not its short tail.
            let requested=if m.get("requested_window_regions").is_some(){num(m,"requested_window_regions")?}
                else{num(arr(m,"windows")?.first().ok_or("missing windows")?,"selected_regions")?};
            let count=num(w,"selected_regions")?;
            let first=num(w,"first_region")?;
            let input=reader(first,requested.max(count))?;
            if input["relations"]["source_revision_ref"]!=m["source_revision_ref"]
                ||input["relations"]["source_sha256"]!=m["source_sha256"]
                ||input["relations"]["parser_run_ref"]!=m["parser_run_ref"]
                ||input["names"]["consumer_ref"]!=m["consumer_ref"]
                ||input["relations"]["window_scope"]["first_region"]!=w["first_region"]
                ||input["relations"]["window_scope"]["selected_regions"]!=w["selected_regions"]
                ||input["relations"]["window_scope"]["total_parser_job_regions"]!=m["total_parser_job_regions"]{
                return Err("native reopened scope mismatch".into());
            }
            let cap=crate::world_observation::compact_native_source_report_inputs(&input).map_err(|e|format!("{e:?}"))?;
            Ok(cap)
}

/// Compare the retained original manifest against actual PG-backed report
/// inputs, with bounded memory and no historical shard files or regeneration.
/// Each invocation owns a read-only repeatable-read snapshot; only a single
/// call covering the full manifest can claim same-snapshot full reference.
pub fn verify_native_source_report_reference_page(path:&Path,expected:&str,revision:&str,
    parser_run:&str,consumer:&str,first:usize,limit:usize,
    reader:&mut dyn FnMut(usize,usize)->Result<Value,String>)->Result<Value,String>{
    if !(1..=128).contains(&limit){return Err("reference page bound must be 1..128 windows".into());}
    let m=manifest(path,expected)?;
    if m["source_revision_ref"]!=revision||m["parser_run_ref"]!=parser_run||m["consumer_ref"]!=consumer{
        return Err("foreign reference scope".into());
    }
    let windows=arr(&m,"windows")?;
    if first>=windows.len(){return Err("reference page begins outside manifest".into());}
    let end=first.checked_add(limit).ok_or("reference page overflow")?.min(windows.len());
    let mut rows=Vec::with_capacity(end-first);
    let mut covered=0usize;let mut matched=0usize;
    for (ordinal,w) in windows.iter().enumerate().take(end).skip(first){
        let cap=observe_native_window_capsule(&m,w,reader)?;
        let actual=str_field(&cap,"original_input_sha256")?;
        let expected_input=str_field(w,"original_input_sha256")?;
        // Exact capsule inverse validation uses the actual source digest, not
        // the historical digest on a changed window.
        let _=PreparedNativeSourceReport::from_capsule(&cap,actual).map_err(|e|format!("{e:?}"))?;
        let count=num(w,"selected_regions")?;
        covered=covered.checked_add(count).ok_or("region coverage overflow")?;
        let equal=actual==expected_input;
        if equal{matched+=1;}
        rows.push(json!({"ordinal":ordinal,"first_region":w["first_region"],"selected_regions":count,
            "expected_input_sha256":expected_input,"actual_input_sha256":actual,"exact_recorded_reference_equal":equal}));
    }
    let all=first==0&&end==windows.len()&&matched==windows.len()&&covered==num(&m,"total_parser_job_regions")?;
    Ok(json!({"schema":"slr.native-source-report-reference-page.v1","manifest_sha256":expected,
        "source_revision_ref":revision,"parser_run_ref":parser_run,"consumer_ref":consumer,
        "source_sha256":m["source_sha256"],"first_ordinal":first,"window_count":windows.len(),
        "observed_windows":rows,"matched_windows":matched,"selected_regions":covered,
        "total_parser_job_regions":m["total_parser_job_regions"],
        "next_ordinal":if end<windows.len(){Some(end)}else{None},
        "same_snapshot_full_recorded_reference_equal":all,"shared_read_only_transaction":true,
        "semantic_coverage_paid":false,"world_truth_paid":false,"writes_database":false}))
}

fn query_source_report_manifest_with_loader(path:&Path,expected_manifest:&str,index_path:&Path,expected_index:&str,
    kind:&str,needle:&str,offset:usize,limit:usize,mut load:impl FnMut(&Value,&Value)->Result<Value,String>)->Result<Value,String>{
    let (m,envelope)=verified_index(path,expected_manifest,index_path,expected_index)?;
    query_verified_manifest(&m,&envelope,expected_manifest,expected_index,kind,needle,offset,limit,&mut load)
}

/// Bounded read-only batch. One immutable digest-verified routing snapshot
/// for all requests; no reuse of an unverified or changed index. Shard
/// preparation is still per query (separate measured remaining cost).
pub fn query_source_report_manifest_batch(path:&Path,expected_manifest:&str,index_path:&Path,expected_index:&str,
    requests:&Value)->Result<Value,String>{
    let root=path.parent().unwrap_or(Path::new("."));
    query_manifest_batch_with_loader(path,expected_manifest,index_path,expected_index,requests,None,|m,w|shard(root,m,w))
}

pub fn query_source_report_manifest_native_batch(path:&Path,expected_manifest:&str,index_path:&Path,expected_index:&str,
    revision:&str,parser_run:&str,consumer:&str,requests:&Value,
    reader:&mut dyn FnMut(usize,usize)->Result<Value,String>)->Result<Value,String>{
    query_manifest_batch_with_loader(path,expected_manifest,index_path,expected_index,requests,
        Some((revision,parser_run,consumer)),|m,w|native_window_capsule(m,w,reader))
}

fn query_manifest_batch_with_loader(path:&Path,expected_manifest:&str,index_path:&Path,expected_index:&str,
    requests:&Value,native_scope:Option<(&str,&str,&str)>,mut load:impl FnMut(&Value,&Value)->Result<Value,String>)
    ->Result<Value,String>{
    let requests=requests.as_array().filter(|r|!r.is_empty()&&r.len()<=32).ok_or("expected 1..32 query requests")?;
    let t=std::time::Instant::now();
    let (m,envelope)=verified_index(path,expected_manifest,index_path,expected_index)?;
    if let Some((revision,parser_run,consumer))=native_scope{
        if m["source_revision_ref"]!=revision||m["parser_run_ref"]!=parser_run||m["consumer_ref"]!=consumer{
            return Err("native reader source/consumer mismatch".into());
        }
    }
    let index_verify_ms=t.elapsed().as_secs_f64()*1000.0;
    let index=&envelope["index"];let n=arr(&m,"windows")?.len();
    let states=requests.iter().map(|r|RoutedQuery::new(index,n,str_field(r,"kind")?,str_field(r,"literal")?,
        num(r,"offset")?,num(r,"limit")?)).collect::<Result<Vec<_>,String>>()?;
    let (answers,physical,timing)=fold_routed_queries(&m,&envelope,expected_manifest,expected_index,states,&mut load)?;
    let mut logical=0usize;let mut results=Vec::new();
    for (mut answer,local_ms) in answers.into_iter().zip(timing){
        let opened=num(&answer,"windows_opened")?;
        logical=logical.checked_add(opened).ok_or("window count overflow")?;
        if native_scope.is_some(){
            answer["retrieval_owner"]=json!("native_postgresql_selected_windows");
            answer["selected_windows_original_digest_verified"]=json!(true);
            answer["selected_window_check_nonvacuous"]=json!(opened>0);
            answer["capsule_files_required"]=json!(false);
        }
        results.push(json!({"answer":answer,"query_local_consumer_wall_ms":local_ms}));
    }
    Ok(json!({"schema":"slr.source-report-manifest-query-batch.v1","manifest_sha256":expected_manifest,
        "index_sha256":expected_index,"results":results,"request_count":requests.len(),
        "manifest_index_verifications":1,"index_verify_wall_ms":index_verify_ms,
        "windows_opened":physical,"logical_consumer_window_visits":logical,"shared_window_preparations":physical,
        "global_mp_recomputations":0,"local_mp_recomputations":0,
        "total_wall_ms":t.elapsed().as_secs_f64()*1000.0,
        "query_local_timing_excludes_shared_window_load_and_preparation":true,
        "native_postgresql_reader":native_scope.is_some(),"historical_routing_only":true,
        "current_database_revision_verified":false,"semantic_omission_authorized":false,"world_truth_paid":false}))
}

fn query_route_terms(kind:&str,needle:&str,limit:usize)->Result<Vec<(String,String)>,String>{
    if !(1..=100).contains(&limit)||(kind=="overview"&&!needle.is_empty())||(kind!="overview"&&needle.trim().is_empty()){
        return Err("invalid query".into());
    }
    Ok(match kind{
        "overview"=>vec![],
        "predicate"=>vec![("predicate_postings".into(),needle.to_lowercase())],
        "region"=>vec![("region_postings".into(),needle.to_owned())],
        "name"=>vec![("name_postings".into(),needle.to_lowercase())],
        "pair"=>{
            let p:[String;2]=serde_json::from_str(needle).map_err(|e|e.to_string())?;
            let p=p.map(|s|s.to_lowercase());
            if p[0]==p[1]||p.iter().any(|s|s.trim().is_empty()){return Err("invalid pair".into());}
            p.into_iter().map(|s|("name_postings".into(),s)).collect()
        },
        _=>return Err("invalid query kind".into())
    })
}
fn selected_query_windows(index:&Value,n:usize,kind:&str,needle:&str,limit:usize)->Result<BTreeSet<usize>,String>{
    let terms=query_route_terms(kind,needle,limit)?;
    if kind=="overview"{return Ok((0..n).collect());}
    let mut out=BTreeSet::new();
    for (axis,key) in terms{out.extend(postings(index,&axis,&key,n)?);}
    Ok(out)
}
pub fn source_report_routing_keys(requests:&Value)->Result<BTreeSet<(String,String)>,String>{
    let req=requests.as_array().filter(|a|!a.is_empty()&&a.len()<=32).ok_or("expected 1..32 query requests")?;
    let mut keys=BTreeSet::new();
    for r in req{
        num(r,"offset")?;
        keys.extend(query_route_terms(str_field(r,"kind")?,str_field(r,"literal")?,num(r,"limit")?)?);
    }
    Ok(keys)
}

/// Derive exact weighted name incidence from every original occurrence
/// already checked by the index producer. Verify ordered local occurrence
/// coordinates, complete count and exact agreement with the name support.
fn mention_axis_multiplicities(index:&Value,codec:&SharedPostingCodec,n:usize)->Result<AxisMultiplicities,String>{
    let f=&index["mention_fibres"];
    if f["schema"]!="slr.shared-source-mention-fibre.v1"{return Err("missing checked mention fibre".into());}
    let symbols=arr(f,"symbols")?;
    let rows=arr(f,"occurrences")?;
    let integer=|v:&Value|v.as_u64().and_then(|x|usize::try_from(x).ok()).ok_or("invalid mention coordinate");
    let mut by_key=BTreeMap::<String,BTreeMap<usize,usize>>::new();
    let mut local=BTreeMap::<usize,usize>::new();
    let mut previous=None;
    for r in rows{
        let literal=symbols.get(integer(&r[0])?).and_then(Value::as_str).ok_or("missing mention symbol")?;
        let w=integer(&r[1])?;let ordinal=integer(&r[2])?;
        if w>=n||previous.is_some_and(|old|old>w){return Err("foreign mention window order".into());}
        previous=Some(w);
        let next=local.entry(w).or_default();
        if ordinal!=*next{return Err("noncontiguous original mention coordinates".into());}
        *next=next.checked_add(1).ok_or("mention ordinal overflow")?;
        let count=by_key.entry(literal.to_lowercase()).or_default().entry(w).or_default();
        *count=count.checked_add(1).ok_or("mention multiplicity overflow")?;
    }
    if rows.len()!=num(index,"recorded_name_alternative_count")?||rows.len()!=num(&f["metrics"],"occurrences")?{
        return Err("incomplete mention count".into());
    }
    let mut counts=Vec::new();
    for (first,id,entries) in codec.axes.get("name_postings").ok_or("missing name axis")?{
        let mut weights=Vec::new();
        for (key,support_id) in decode_restart(first,*id,entries).ok_or("invalid name restart")?{
            let row=by_key.remove(&key).ok_or("unwitnessed name posting")?;
            let support=codec.supports.get(support_id).ok_or("missing name support")?;
            if !row.keys().copied().eq(support.iter().copied()){return Err("mention support inverse mismatch".into());}
            weights.push(row.into_values().collect::<Vec<_>>());
        }
        counts.push(weights);
    }
    if !by_key.is_empty()||codec.validate_axis_multiplicities("name_postings",&counts,n)!=Some(rows.len()){
        return Err("mention cardinality inverse mismatch".into());
    }
    Ok(counts)
}

/// Extract only the routing geometry from a digest-pinned v2 index.
/// The multiplicity is a projection of occurrence coordinates, not payload.
pub fn prepare_native_report_routing_projection(path:&Path,manifest_digest:&str,index_path:&Path,index_digest:&str)->Result<Value,String>{
    let (m,e)=verified_index(path,manifest_digest,index_path,index_digest)?;
    routing_projection_from_verified(&m,&e,manifest_digest,index_digest)
}
fn routing_projection_from_verified(m:&Value,e:&Value,manifest_digest:&str,index_digest:&str)->Result<Value,String>{
    let index=&e["index"];if index["schema"]!="slr.source-report-manifest-index.v2"{return Err("native routing requires v2 index".into());}
    let windows=arr(&m,"windows")?;let counts=arr(index,"window_counts")?;
    if counts.len()!=windows.len(){return Err("window counts mismatch".into());}
    let mut metadata=Vec::new();
    for (w,c) in windows.iter().zip(counts){
        metadata.push(json!({"first_region":num(w,"first_region")?,"selected_regions":num(w,"selected_regions")?,
            "original_input_sha256":str_field(w,"original_input_sha256")?,"predicates":num(c,"predicates")?}));
    }
    let size=if m.get("requested_window_regions").is_some(){num(&m,"requested_window_regions")?}
        else{num(windows.first().ok_or("empty manifest")?,"selected_regions")?};
    let core=&index["posting_core"];
    let codec=SharedPostingCodec{supports:serde_json::from_value(core["supports"].clone()).map_err(|e|e.to_string())?,
        axes:serde_json::from_value(core["axes"].clone()).map_err(|e|e.to_string())?};
    if codec.decode(windows.len()).is_none(){return Err("native posting inverse mismatch".into());}
    let mention_counts=mention_axis_multiplicities(index,&codec,windows.len())?;
    let body=json!({"schema":"slr.native-report-routing-projection.v2",
        "header":{"projection_version":2,"manifest_sha256":manifest_digest,"index_sha256":index_digest,
            "source_revision_ref":m["source_revision_ref"],"source_sha256":m["source_sha256"],
            "parser_run_ref":m["parser_run_ref"],"consumer_ref":m["consumer_ref"],
            "requested_window_regions":size,"total_parser_job_regions":m["total_parser_job_regions"],
            "window_count":windows.len(),"ordering":index["ordering"]},
        "windows":metadata,"supports":codec.supports,"axes":codec.axes,"mention_multiplicities":mention_counts});
    Ok(json!({"routing_sha256":digest(&body)?,"projection":body}))
}

fn checked_native_route<'a>(packet:&'a Value,expected:&str,keys:&BTreeSet<(String,String)>)->Result<&'a Value,String>{
    if packet["schema"]!="slr.native-report-routing-restriction.v1"||packet["routing_sha256"]!=expected
        ||packet["sealed_projection_restricted"]!=true||packet["requested_keys"]!=json!(keys){return Err("foreign routing restriction".into());}
    let h=&packet["header"];
    if arr(packet,"windows")?.len()!=num(h,"window_count")?{return Err("foreign window universe".into());}
    Ok(h)
}

pub fn source_report_mention_routing_keys(literal:&str)->Result<BTreeSet<(String,String)>,String>{
    if literal.trim().is_empty(){return Err("invalid mention fibre query".into());}
    Ok(BTreeSet::from([("name_postings".to_owned(),literal.to_lowercase())]))
}

/// Reopen the original mention fibre directly through native literal incidence.
/// V2 weighted incidence determines the page before payload reopening;
/// legacy V1 counts require scanning all matching windows. No occurrence
/// payload is persisted twice.
pub fn query_native_report_mention_fibre(packet:&Value,expected:&str,literal:&str,offset:usize,limit:usize,
    reader:&mut dyn FnMut(usize,usize)->Result<Value,String>)->Result<Value,String>{
    if !(1..=100).contains(&limit){return Err("invalid mention fibre query".into());}
    let keys=source_report_mention_routing_keys(literal)?;
    let h=checked_native_route(packet,expected,&keys)?;
    let key=literal.to_lowercase();
    let windows=arr(packet,"windows")?;
    let selected=postings(&packet["postings"],"name_postings",&key,windows.len())?;
    let mut m=h.clone();m["windows"]=packet["windows"].clone();
    let mut count=0usize;let mut demands_out=Vec::new();let mut supports_out=Vec::new();
    let weighted=h.get("projection_version").is_some();
    if weighted&&h["projection_version"]!=2{return Err("foreign projection version".into());}
    let weights=if weighted{
        let map=packet["mention_multiplicities"].as_object().ok_or("missing weighted restriction")?;
        let values=match map.get(&key){
            Some(v)=>serde_json::from_value::<Vec<usize>>(v.clone()).map_err(|e|e.to_string())?,
            None if selected.is_empty()=>Vec::new(),
            None=>return Err("missing mention cardinality".into()),
        };
        if values.len()!=selected.len()||values.iter().any(|n|*n==0){return Err("foreign mention cardinality".into());}
        Some(values)
    }else{None};
    let mut page_windows=0usize;let mut opened=0usize;
    for (pos,i) in selected.iter().enumerate(){
        let expected_count=weights.as_ref().map(|v|v[pos]);
        if let Some(n)=expected_count{
            let after=count.checked_add(n).ok_or("mention count overflow")?;
            if after<=offset||count>=offset.saturating_add(limit){count=after;continue;}
        }
        let w=windows.get(*i).ok_or("foreign mention window")?;
        opened+=1;
        let cap=native_window_capsule(&m,w,reader)?;
        let prepared=PreparedNativeSourceReport::from_manifest_capsule(&cap,str_field(w,"original_input_sha256")?)
            .map_err(|e|format!("{e:?}"))?;
        let input=&cap["factored_input"];
        let mut page=Vec::new();let before=count;
        for (ordinal,demand) in arr(&input["names"],"demands")?.iter().enumerate(){
            let original=str_field(&demand["original_coordinate"],"literal")?;
            if str_field(demand,"candidate_search_literal")?!=original{return Err("mention literal inverse mismatch".into());}
            if original.to_lowercase()!=key{continue;}
            if count>=offset&&demands_out.len()+page.len()<limit{page.push((ordinal,demand));}
            count=count.checked_add(1).ok_or("mention count overflow")?;
        }
        if count==before||expected_count.is_some_and(|n|n!=count-before){return Err("native mention posting cardinality inverse mismatch".into());}
        if !page.is_empty(){
            page_windows+=1;
            let incidence=prepared.mention_role_incidence().map_err(|e|format!("{e:?}"))?;
            for (ordinal,demand) in page{
                let support=incidence.owners_for(&ordinal).map(|s|s.iter().copied().collect()).unwrap_or_default();
                supports_out.push(mention_role_records(input,demand,support)?);
                demands_out.push(demand.clone());
            }
        }
    }
    let end=offset.saturating_add(demands_out.len());
    Ok(json!({"schema":"slr.native-report-mention-fibre-query.v1","routing_sha256":expected,
        "manifest_sha256":h["manifest_sha256"],"index_sha256":h["index_sha256"],
        "normalized_literal":key,"occurrence_count":count,"offset":offset,"limit":limit,
        "next_offset":if end<count{Some(end)}else{None},"original_demands":demands_out,
        "recorded_role_support":supports_out,"windows_opened":opened,"page_role_windows":page_windows,
        "matched_window_count":selected.len(),"sealed_cardinality_used":weighted,
        "native_source_snapshot_required":!weighted||opened>0,
        "selected_window_check_nonvacuous":opened>0,"capsule_files_required":false,
        "lexical_equivalence_only":true,"identity_paid":false,"world_absence_paid":false,
        "current_database_revision_verified":false,"semantic_omission_authorized":false}))
}

/// Route the current native review observations against the pinned historical
/// coordinate projection. The store wrapper obtains both in one RR read.
pub fn route_native_report_review_frontier(packet:&Value,expected:&str,review:&Value)->Result<Value,String>{
    let keys=source_report_review_routing_keys(review)?;
    let h=checked_native_route(packet,expected,&keys)?;
    let mut m=h.clone();m["windows"]=packet["windows"].clone();
    let mut result=route_review_on_index(&m,&packet["postings"],str_field(h,"manifest_sha256")?,
        str_field(h,"index_sha256")?,review)?;
    result["routing_sha256"]=json!(expected);
    result["capsule_files_required"]=json!(false);
    result["original_windows_opened"]=json!(0);
    Ok(result)
}

/// The PG owner has restricted a sealed, exact-readback projection to all
/// requested keys. Same query/window fold; no full index JSON verification
/// at this query boundary. Not a cryptographic proof of an untrusted DB.
pub fn query_native_report_from_persisted_routing(packet:&Value,expected:&str,requests:&Value,
    reader:&mut dyn FnMut(usize,usize)->Result<Value,String>)->Result<Value,String>{
    let keys=source_report_routing_keys(requests)?;
    let h=checked_native_route(packet,expected,&keys)?;let mut m=h.clone();m["windows"]=packet["windows"].clone();
    let mut index=packet["postings"].clone();
    index["schema"]=json!("slr.source-report-manifest-index.v1");
    index["ordering"]=h["ordering"].clone();
    index["window_counts"]=json!(arr(packet,"windows")?.iter().map(|w|json!({"predicates":w["predicates"]})).collect::<Vec<_>>());
    let n=arr(&m,"windows")?.len();
    if n!=num(h,"window_count")?{return Err("foreign window universe".into());}
    let req=requests.as_array().ok_or("invalid requests")?;
    let states=req.iter().map(|r|RoutedQuery::new(&index,n,str_field(r,"kind")?,str_field(r,"literal")?,
        num(r,"offset")?,num(r,"limit")?)).collect::<Result<Vec<_>,String>>()?;
    let t=std::time::Instant::now();
    let envelope=json!({"index":index});
    let (answers,physical,timing)=fold_routed_queries(&m,&envelope,str_field(h,"manifest_sha256")?,str_field(h,"index_sha256")?,
        states,&mut |m,w|native_window_capsule(m,w,reader))?;
    let mut results=Vec::new();let mut logical=0usize;
    for (mut a,ms) in answers.into_iter().zip(timing){
        let opened=num(&a,"windows_opened")?;
        logical=logical.checked_add(opened).ok_or("logical work overflow")?;
        a["retrieval_owner"]=json!("native_postgresql_selected_windows");
        a["selected_windows_original_digest_verified"]=json!(true);
        a["selected_window_check_nonvacuous"]=json!(opened>0);
        a["capsule_files_required"]=json!(false);
        results.push(json!({"answer":a,"query_local_consumer_wall_ms":ms}));
    }
    Ok(json!({"schema":"slr.native-report-persisted-routing-query-batch.v1","routing_sha256":expected,
        "manifest_sha256":h["manifest_sha256"],"index_sha256":h["index_sha256"],"results":results,
        "request_count":req.len(),"windows_opened":physical,"shared_window_preparations":physical,
        "native_source_snapshot_required":h["projection_version"]!=2||physical>0,
        "logical_consumer_window_visits":logical,"restart_block_reads":packet["restart_block_reads"],
        "shared_support_reads":packet["shared_support_reads"],"full_index_file_reads":0,"capsule_file_reads":0,
        "global_mp_recomputations":0,"local_mp_recomputations":0,
        "consumer_fold_wall_ms":t.elapsed().as_secs_f64()*1000.0,"trusted_sealed_native_projection":true,
        "current_database_revision_verified":false,"semantic_omission_authorized":false,"world_truth_paid":false}))
}

struct RoutedQuery<'a>{
    kind:&'a str,needle:&'a str,offset:usize,limit:usize,
    selected:BTreeSet<usize>,relation_count:usize,name_count:usize,direct_count:usize,
    relations:Vec<Value>,names:Vec<Value>,opened:usize,
}
impl<'a> RoutedQuery<'a>{
    fn new(index:&Value,n:usize,kind:&'a str,needle:&'a str,offset:usize,limit:usize)->Result<Self,String>{
        Ok(Self{kind,needle,offset,limit,selected:selected_query_windows(index,n,kind,needle,limit)?,
            relation_count:0,name_count:0,direct_count:0,relations:Vec::new(),names:Vec::new(),opened:0})
    }
    fn needs_window(&mut self,counts:&Value)->Result<bool,String>{
        if self.kind=="overview"{
            let rc=num(counts,"predicates")?;
            if self.offset.saturating_sub(self.relation_count)>=rc||self.relations.len()==self.limit{
                self.relation_count=self.relation_count.checked_add(rc).ok_or("relation count overflow")?;
                return Ok(false);
            }
        }
        Ok(true)
    }
    fn consume(&mut self,prepared:&PreparedNativeSourceReport<'_>,window:&Value,counts:&Value)->Result<(),String>{
        self.opened+=1;
        let first=prepared.query(self.kind,self.needle,0,1).map_err(|e|format!("{e:?}"))?;
        let q=&first["report"]["query"];
        let rc=num(q,"match_count")?;let nc=num(q,"matching_name_occurrence_count")?;
        if self.kind=="overview"&&rc!=num(counts,"predicates")?{return Err("overview count mismatch".into());}
        if let Some(v)=q["direct_name_match_count"].as_u64(){
            self.direct_count=self.direct_count.checked_add(usize::try_from(v).map_err(|_|"direct count overflow")?).ok_or("direct count overflow")?;
        }
        let ro=self.offset.saturating_sub(self.relation_count);
        let no=self.offset.saturating_sub(self.name_count);
        if ro<rc&&self.relations.len()<self.limit{
            let r=prepared.query(self.kind,self.needle,ro,self.limit-self.relations.len()).map_err(|e|format!("{e:?}"))?;
            for row in arr(&r["report"],"relations")?{
                self.relations.push(json!({"window_first_region":window["first_region"],"relation":row}));
            }
        }
        if no<nc&&self.names.len()<self.limit{
            let r=prepared.query(self.kind,self.needle,no,self.limit-self.names.len()).map_err(|e|format!("{e:?}"))?;
            for row in arr(&r["report"]["query"],"matching_name_occurrence_page")?{
                self.names.push(json!({"window_first_region":window["first_region"],"name_occurrence":row}));
            }
        }
        self.relation_count=self.relation_count.checked_add(rc).ok_or("relation count overflow")?;
        self.name_count=self.name_count.checked_add(nc).ok_or("name count overflow")?;
        Ok(())
    }
    fn finish(self,m:&Value,index:&Value,expected_manifest:&str,expected_index:&str,n:usize)->Value{
        json!({"schema":"slr.source-report-manifest-query.v1","manifest_sha256":expected_manifest,
        "index_sha256":expected_index,"source_revision_ref":m["source_revision_ref"],"source_sha256":m["source_sha256"],
        "parser_run_ref":m["parser_run_ref"],"consumer_ref":m["consumer_ref"],
        "scope":"complete_exported_recorded_job_windows","ordering":index["ordering"],
        "query":{"kind":self.kind,"literal":self.needle,"offset":self.offset,"limit":self.limit,
            "match_count":self.relation_count,"direct_name_match_count":if matches!(self.kind,"name"|"pair"){Some(self.direct_count)}else{None},
            "matching_name_occurrence_count":self.name_count,
            "next_offset":if self.offset.saturating_add(self.relations.len())<self.relation_count{Some(self.offset+self.relations.len())}else{None},
            "name_occurrence_next_offset":if self.offset.saturating_add(self.names.len())<self.name_count{Some(self.offset+self.names.len())}else{None}},
        "relations":self.relations,"matching_name_occurrences":self.names,
        "windows_opened":self.opened,"windows_routed":self.selected.len(),"total_windows":n,
        "global_mp_recomputations":0,"local_mp_recomputations":0,
        "global_recorded_routing_complete_for_pinned_index":true,"current_database_revision_verified":false,
        "semantic_omission_authorized":false,"world_absence_paid":false,"world_truth_paid":false})
    }
}

/// Transpose consumer -> window incidence and restrict one window at a time.
/// No retained whole-book payload; independent query page order is unchanged.
fn fold_routed_queries(m:&Value,envelope:&Value,expected_manifest:&str,expected_index:&str,
    mut states:Vec<RoutedQuery<'_>>,load:&mut impl FnMut(&Value,&Value)->Result<Value,String>)
    ->Result<(Vec<Value>,usize,Vec<f64>),String>{
    let index=&envelope["index"];let windows=arr(m,"windows")?;let n=windows.len();
    let counts=arr(index,"window_counts")?;
    if counts.len()!=n{return Err("window count index mismatch".into());}
    let incidence=SharedIncidence::from_rows(states.iter().enumerate().map(|(i,q)|(i,q.selected.clone())))
        .ok_or("invalid query window incidence")?;
    let progress=Progress::new("source-report-manifest-query","windows",Some(incidence.coordinates().len()));
    let mut physical=0usize;let mut timing=vec![0.0;states.len()];
    for (done,(i,consumers)) in incidence.coordinates().iter().enumerate(){
        let window=windows.get(*i).ok_or("foreign window")?;let count=&counts[*i];
        let mut active=Vec::new();
        for q in consumers{
            let t=std::time::Instant::now();
            if states[*q].needs_window(count)?{active.push(*q);}
            timing[*q]+=t.elapsed().as_secs_f64()*1000.0;
        }
        if !active.is_empty(){
            let cap=load(m,window)?;
            let prepared=PreparedNativeSourceReport::from_manifest_capsule(&cap,str_field(window,"original_input_sha256")?)
                .map_err(|e|format!("{e:?}"))?;
            physical+=1;
            for q in active{
                let t=std::time::Instant::now();
                states[q].consume(&prepared,window,count)?;
                timing[q]+=t.elapsed().as_secs_f64()*1000.0;
            }
        }
        progress.update(done+1,"one checked window; all active consumers");
    }
    progress.finish("complete","historical routed query incidence");
    Ok((states.into_iter().map(|q|q.finish(m,index,expected_manifest,expected_index,n)).collect(),physical,timing))
}

fn query_verified_manifest(m:&Value,envelope:&Value,expected_manifest:&str,expected_index:&str,
    kind:&str,needle:&str,offset:usize,limit:usize,load:&mut impl FnMut(&Value,&Value)->Result<Value,String>)
    ->Result<Value,String>{
    let q=RoutedQuery::new(&envelope["index"],arr(m,"windows")?.len(),kind,needle,offset,limit)?;
    let (mut answers,_,_)=fold_routed_queries(m,envelope,expected_manifest,expected_index,vec![q],load)?;
    answers.pop().ok_or_else(||"missing single answer".into())
}

#[cfg(test)]
mod tests{
    use super::*;
    /// Two physically separate immutable windows, including a name-only
    /// alternative in a window that does not satisfy the pair. Compare
    /// global counts and pages against the in-memory complete owner.
    #[test]
    fn manifest_end_to_end_matches_complete_report_and_holds_tampering(){
        use crate::world_observation::{native_book_report_tests::fixture,compact_native_source_report_inputs,native_source_world_report};
        use std::sync::atomic::{AtomicU64,Ordering};
        static NEXT:AtomicU64=AtomicU64::new(0);
        struct Temp(std::path::PathBuf);
        impl Drop for Temp{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        let dir=Temp(std::env::temp_dir().join(format!("slr-manifest-test-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed))));
        std::fs::create_dir(&dir.0).unwrap();
        let mut inputs=Vec::new();let mut entries=Vec::new();
        for i in 0..2usize{
            let mut input=fixture();
            let start=(i*20) as u64;
            let region=format!("region-{i}");
            let batch=format!("batch-{i}");
            input["source_utf8_bytes"]=json!(33);
            let b=&mut input["relations"]["original_factor_batches"][0];
            b["region_ref"]=json!(region);b["batch_ref"]=json!(batch);
            let original_atoms=b["atoms"].as_object().unwrap().clone();
            let mut atoms=serde_json::Map::new();
            for (k,mut a) in original_atoms{
                let key=format!("{k}-{i}");
                a["candidate_ref"]=json!(key);
                a["span"]=json!([a["span"][0].as_u64().unwrap()+start,a["span"][1].as_u64().unwrap()+start]);
                atoms.insert(key,a);
            }
            b["atoms"]=Value::Object(atoms.clone());
            let row=&mut input["relations"]["answers"][0];
            row["relation_ref"]=json!(format!("r-{i}"));row["original_factor_batch_ref"]=json!(batch);
            for role in row["role_inverse"].as_array_mut().unwrap(){
                let key=format!("{}-{i}",role["original_atom"]["candidate_ref"].as_str().unwrap());
                role["original_atom"]=atoms[&key].clone();
            }
            let demands=input["names"]["demands"].as_array_mut().unwrap();
            if i==1{demands.retain(|d|d["candidate_search_literal"]!="Bob");}
            for demand in demands{
                demand["demand_ref"]=json!(format!("{}-{i}",demand["demand_ref"].as_str().unwrap()));
                let c=&mut demand["original_coordinate"];
                c["original_region_ref"]=json!(region);
                c["span"]=json!([c["span"][0].as_u64().unwrap()+start,c["span"][1].as_u64().unwrap()+start]);
            }
            let scope=json!({"schema":"slr.source-report-window.v1","first_region":i,
                "requested_regions":1,"selected_regions":1,"total_parser_job_regions":2,
                "next_first_region":if i==0{Some(1)}else{None},
                "selected_region_coordinates":[{"region_ref":region,"compilation_key":format!("key-{i}"),"span":[start,start+13]}],
                "global_query_complete":false,"global_mp_paid":false});
            input["relations"]["scope"]=json!("bounded_recorded_checked_pnf_batches");
            input["relations"]["complete_recorded_query"]=json!(false);
            input["relations"]["complete_recorded_parser_region_batch_coverage"]=json!(false);
            input["relations"]["full_document_parser_coverage"]=json!(false);
            input["names"]["full_document_parser_coverage"]=json!(false);
            input["names"]["original_region_count"]=json!(1);
            input["relations"]["window_scope"]=scope.clone();input["names"]["window_scope"]=scope;
            let cap=compact_native_source_report_inputs(&input).unwrap();
            let bytes=serde_json::to_vec(&cap).unwrap();
            let file=format!("window-{i:012}.json");
            std::fs::write(dir.0.join(&file),&bytes).unwrap();
            entries.push(json!({"file":file,"first_region":i,"selected_regions":1,
                "original_input_sha256":cap["original_input_sha256"],"capsule_file_sha256":sha(&bytes),"capsule_bytes":bytes.len()}));
            inputs.push(input);
        }
        let body=json!({"schema":"slr.source-report-window-export.v1","source_revision_ref":"rev","source_sha256":"sha",
            "parser_run_ref":"parser","consumer_ref":"consumer","total_parser_job_regions":2,"windows":entries,
            "all_job_windows_exported":true,"single_read_only_transaction":true,"global_query_complete":false,
            "global_mp_paid":false,"semantic_omission_authorized":false});
        let md=digest(&body).unwrap();let path=dir.0.join("manifest.json");
        std::fs::write(&path,serde_json::to_vec(&json!({"manifest":body,"manifest_sha256":md})).unwrap()).unwrap();
        let index=build_source_report_manifest_index(&path,&md).unwrap();
        let id=index["index_sha256"].as_str().unwrap().to_owned();
        let ip=dir.0.join("index.json");std::fs::write(&ip,serde_json::to_vec(&index).unwrap()).unwrap();
        let requests=json!([
            {"kind":"overview","literal":"","offset":0,"limit":1},
            {"kind":"name","literal":"Alice","offset":0,"limit":2},
            {"kind":"name","literal":"unrecorded","offset":0,"limit":1}
        ]);
        let batched=query_source_report_manifest_batch(&path,&md,&ip,&id,&requests).unwrap();
        assert_eq!(batched["manifest_index_verifications"],1);
        assert_eq!(batched["windows_opened"],2);
        assert_eq!(batched["shared_window_preparations"],2);
        assert_eq!(batched["logical_consumer_window_visits"],3);
        for (i,r) in requests.as_array().unwrap().iter().enumerate(){
            let single=query_source_report_manifest(&path,&md,&ip,&id,r["kind"].as_str().unwrap(),
                r["literal"].as_str().unwrap(),0,r["limit"].as_u64().unwrap() as usize).unwrap();
            assert_eq!(batched["results"][i]["answer"],single);
        }
        assert!(query_source_report_manifest_batch(&path,&md,&ip,"wrong",&requests).is_err());
        assert!(query_source_report_manifest_batch(&path,&md,&ip,&id,&json!([])).is_err());
        assert_eq!(index["index"]["schema"],"slr.source-report-manifest-index.v2");
        assert_eq!(index["index"]["posting_codec_receipt"]["exact_posting_inverse_verified"],true);
        let exported=prepare_native_report_routing_projection(&path,&md,&ip,&id).unwrap();
        let mut native_builder=NativeReportRoutingBuilder::new("rev","parser","consumer",&"a".repeat(64),1).unwrap();
        // A changed source digest must be rejected, not repinned.
        assert!(native_builder.push(0,&inputs[0]).is_err());
        // The fixture's synthetic digest is not a real 64-hex pin.
        // Test direct fold with original synthetic source digest by using
        // private builder state; public constructor remains strict.
        native_builder.expected_source_sha="sha".into();
        for (i,input) in inputs.iter().enumerate(){native_builder.push(i,input).unwrap();}
        let native=native_builder.finish(2).unwrap();
        for key in ["windows","supports","axes","mention_multiplicities"]{
            assert_eq!(native["routing"]["projection"][key],exported["projection"][key]);
        }
        assert_eq!(native["capsule_files_written"],false);
        assert_eq!(native["global_mp"],index["index"]["global_mp"]);
        let keys=source_report_routing_keys(&requests).unwrap();
        let core=&exported["projection"];
        let codec=SharedPostingCodec{supports:serde_json::from_value(core["supports"].clone()).unwrap(),
            axes:serde_json::from_value(core["axes"].clone()).unwrap()};
        let full=codec.decode(2).unwrap();
        let mut maps=full.keys().map(|a|(a.clone(),BTreeMap::<String,Vec<usize>>::new())).collect::<BTreeMap<_,_>>();
        for (axis,key) in &keys{
            if let Some(v)=full[axis].get(key){maps.get_mut(axis).unwrap().insert(key.clone(),v.clone());}
        }
        let rid=exported["routing_sha256"].as_str().unwrap();
        let packet=json!({"schema":"slr.native-report-routing-restriction.v1","routing_sha256":rid,
            "header":core["header"],"windows":core["windows"],"requested_keys":keys,"postings":maps,
            "restart_block_reads":2,"shared_support_reads":1,"sealed_projection_restricted":true});
        let mut opened=Vec::new();
        let mut reader=|first:usize,_:usize|{opened.push(first);Ok(inputs[first].clone())};
        let q=query_native_report_from_persisted_routing(&packet,rid,&requests,&mut reader).unwrap();
        assert_eq!(opened,vec![0,1]);assert_eq!(q["windows_opened"],2);
        assert_eq!(q["logical_consumer_window_visits"],3);
        for (i,answer) in q["results"].as_array().unwrap().iter().enumerate(){
            let mut actual=answer["answer"].clone();
            for k in ["retrieval_owner","selected_windows_original_digest_verified","selected_window_check_nonvacuous","capsule_files_required"]{
                actual.as_object_mut().unwrap().remove(k);
            }
            assert_eq!(actual,batched["results"][i]["answer"]);
        }
        assert_eq!(index["index"]["mention_fibres"]["metrics"]["occurrences"],5);
        let fibre=query_source_report_mention_fibre(&path,&md,&ip,&id,"ALICE",0,10).unwrap();
        assert_eq!(fibre["occurrence_count"],2);
        assert_eq!(fibre["original_demands"][0],inputs[0]["names"]["demands"][0]);
        assert_eq!(fibre["original_demands"][1],inputs[1]["names"]["demands"][0]);
        assert_eq!(fibre["recorded_role_support"][0]["recorded_role_containment"][0]["relation_ref"],"r-0");
        assert_eq!(fibre["identity_paid"],false);
        for (literal,offset,limit) in [("ALICE",0,10),("Alice",1,1),("unrecorded",0,1),("Alice",usize::MAX,1)]{
            let keys=source_report_mention_routing_keys(literal).unwrap();
            let mut restricted=packet.clone();restricted["requested_keys"]=json!(keys);
            restricted["postings"]=json!({"name_postings":{}});
            for (_,key) in keys{
                if let Some(v)=full["name_postings"].get(&key){restricted["postings"]["name_postings"][key]=json!(v);}
            }
            let mut weight_map=BTreeMap::new();
            let counts:AxisMultiplicities=serde_json::from_value(core["mention_multiplicities"].clone()).unwrap();
            for ((first,id,entries),weights) in codec.axes["name_postings"].iter().zip(counts){
                for ((key,_),weight) in decode_restart(first,*id,entries).unwrap().into_iter().zip(weights){
                    if key==literal.to_lowercase(){weight_map.insert(key,weight);}
                }
            }
            restricted["mention_multiplicities"]=json!(weight_map);
            let mut native_reader=|first:usize,_:usize|Ok(inputs[first].clone());
            let actual=query_native_report_mention_fibre(&restricted,rid,literal,offset,limit,&mut native_reader).unwrap();
            let old=query_source_report_mention_fibre(&path,&md,&ip,&id,literal,offset,limit).unwrap();
            for k in ["occurrence_count","next_offset","original_demands","recorded_role_support","identity_paid"]{
                assert_eq!(actual[k],old[k],"{literal} {offset} {k}");
            }
            assert_eq!(actual["windows_opened"],old["windows_opened"]);
            assert_eq!(actual["sealed_cardinality_used"],true);
            let mut legacy=restricted.clone();legacy["header"].as_object_mut().unwrap().remove("projection_version");
            legacy.as_object_mut().unwrap().remove("mention_multiplicities");
            let old_native=query_native_report_mention_fibre(&legacy,rid,literal,offset,limit,&mut native_reader).unwrap();
            for k in ["occurrence_count","next_offset","original_demands","recorded_role_support"]{assert_eq!(actual[k],old_native[k]);}
            assert!(query_native_report_mention_fibre(&restricted,"wrong",literal,offset,limit,&mut native_reader).is_err());
            if literal=="ALICE"{
                let mut bad=restricted.clone();bad["mention_multiplicities"]["alice"]=json!([2,1]);
                assert!(query_native_report_mention_fibre(&bad,rid,literal,0,10,&mut native_reader).is_err());
                bad["mention_multiplicities"]["alice"]=json!([1]);
                assert!(query_native_report_mention_fibre(&bad,rid,literal,0,10,&mut native_reader).is_err());
            }
            if literal=="ALICE"{
                let mut changed=|first:usize,_:usize|{let mut v=inputs[first].clone();v["source_utf8_bytes"]=json!(999);Ok(v)};
                assert!(query_native_report_mention_fibre(&restricted,rid,literal,offset,limit,&mut changed).is_err());
            }
        }
        let empty=query_source_report_mention_fibre(&path,&md,&ip,&id,"unrecorded",0,1).unwrap();
        assert_eq!(empty["windows_opened"],0);
        assert_eq!(empty["occurrence_count"],0);
        let page=query_source_report_mention_fibre(&path,&md,&ip,&id,"Alice",1,1).unwrap();
        assert_eq!(page["windows_opened"],1);
        assert_eq!(page["original_demands"][0],inputs[1]["names"]["demands"][0]);
        let mut full=inputs[0].clone();
        full["relations"].as_object_mut().unwrap().remove("window_scope");
        full["names"].as_object_mut().unwrap().remove("window_scope");
        full["relations"]["scope"]=json!("complete_recorded_checked_pnf_batches");
        full["relations"]["complete_recorded_query"]=json!(true);
        full["relations"]["original_factor_batches"].as_array_mut().unwrap().push(inputs[1]["relations"]["original_factor_batches"][0].clone());
        let mut second=inputs[1]["relations"]["answers"][0].clone();second["original_factor_batch_index"]=json!(1);
        full["relations"]["answers"].as_array_mut().unwrap().push(second);
        full["relations"]["answer_count"]=json!(2);
        full["relations"]["original_region_count"]=json!(2);
        full["relations"]["represented_region_count"]=json!(2);
        full["relations"]["original_factor_count"]=json!(6);
        full["names"]["original_region_count"]=json!(2);
        full["names"]["demands"].as_array_mut().unwrap().extend(inputs[1]["names"]["demands"].as_array().unwrap().iter().cloned());
        for (kind,needle) in [("overview",""),("name","Alice"),("name","missing"),("predicate","MEET"),
            ("region","region-1"),("pair",r#"["Alice","Bob"]"#),("pair",r#"["Alice","Alice met"]"#)]{
            for offset in [0,1,2,4,usize::MAX]{
                for limit in [1,2]{
                    let q=query_source_report_manifest(&path,&md,&ip,&id,kind,needle,offset,limit).unwrap();
                    let expected=native_source_world_report(&full,kind,needle,offset,limit).unwrap();
                    let r=&expected["report"];
                    for k in ["match_count","direct_name_match_count","matching_name_occurrence_count","next_offset","name_occurrence_next_offset"]{
                        assert_eq!(q["query"][k],r["query"][k],"{kind} {needle} {offset} {limit} {k}");
                    }
                    let rows=q["relations"].as_array().unwrap().iter().map(|r|r["relation"].clone()).collect::<Vec<_>>();
                    let names=q["matching_name_occurrences"].as_array().unwrap().iter().map(|r|r["name_occurrence"].clone()).collect::<Vec<_>>();
                    assert_eq!(json!(rows),r["relations"]);
                    assert_eq!(json!(names),r["query"]["matching_name_occurrence_page"]);
                    assert_eq!(q["local_mp_recomputations"],0);
                    if kind=="overview"&&offset==0&&limit==1{assert_eq!(q["windows_opened"],1);}
                    if needle=="missing"{assert_eq!(q["windows_opened"],0);}
                }
            }
        }
        // Native path uses original producer inputs and no capsule file.
        // Temporarily remove both file payloads; manifest/index are enough
        // to route, but not enough to authorize a changed native window.
        for i in 0..2{std::fs::remove_file(dir.0.join(format!("window-{i:012}.json"))).unwrap();}
        let mut opened=Vec::new();
        let mut reader=|first:usize,count:usize|{
            opened.push((first,count));inputs.get(first).cloned().ok_or_else(||"missing fixture".into())
        };
        let native=query_source_report_manifest_native(&path,&md,&ip,&id,"rev","parser","consumer","region","region-1",0,1,&mut reader).unwrap();
        assert_eq!(native["windows_opened"],1);
        assert_eq!(native["relations"][0]["relation"]["relation_ref"],"r-1");
        assert_eq!(native["capsule_files_required"],false);
        assert_eq!(opened,vec![(1,1)]);
        let mut reference_reader=|first:usize,_:usize|Ok(inputs[first].clone());
        let reference=verify_native_source_report_reference_page(&path,&md,"rev","parser","consumer",0,2,&mut reference_reader).unwrap();
        assert_eq!(reference["same_snapshot_full_recorded_reference_equal"],true);
        assert_eq!(reference["matched_windows"],2);
        assert_eq!(reference["selected_regions"],2);
        let page=verify_native_source_report_reference_page(&path,&md,"rev","parser","consumer",0,1,&mut reference_reader).unwrap();
        assert_eq!(page["same_snapshot_full_recorded_reference_equal"],false);
        assert_eq!(page["next_ordinal"],1);
        assert!(verify_native_source_report_reference_page(&path,&md,"rev","parser","other",0,2,&mut reference_reader).is_err());
        assert!(verify_native_source_report_reference_page(&path,&md,"rev","parser","consumer",2,1,&mut reference_reader).is_err());
        // A changed input remains an explicitly different recorded product,
        // not a database/authority error or a match of just row counts.
        let mut changed_reference_reader=|first:usize,_:usize|{
            let mut v=inputs[first].clone();
            if first==1{v["source_utf8_bytes"]=json!(999);}
            Ok(v)
        };
        let changed=verify_native_source_report_reference_page(&path,&md,"rev","parser","consumer",0,2,&mut changed_reference_reader).unwrap();
        assert_eq!(changed["same_snapshot_full_recorded_reference_equal"],false);
        assert_eq!(changed["matched_windows"],1);
        assert_eq!(changed["observed_windows"][1]["exact_recorded_reference_equal"],false);
        let mut failed_reader=|_:usize,_:usize|Err("database failure".to_owned());
        assert!(verify_native_source_report_reference_page(&path,&md,"rev","parser","consumer",0,2,&mut failed_reader).is_err());
        let mut bad=|first:usize,_:usize|{
            let mut v=inputs[first].clone();v["source_utf8_bytes"]=json!(999);Ok(v)
        };
        assert!(query_source_report_manifest_native(&path,&md,&ip,&id,"rev","parser","consumer","region","region-1",0,1,&mut bad).is_err());
        let review=json!({"schema":"slr.source-report-review-frontier.v1","source_revision_ref":"rev","consumer_ref":"consumer",
            "single_read_only_transaction":true,"semantic_omission_authorized":false,"world_truth_paid":false,"review_store_present":true,
            "items":[{"review_item_ref":"review:1","semantic_ref":"r-1","candidate_only":true,"creates_semantic_authority":false,
                "claim_truth_promoted":false,"source_refs":["rev"],"provenance_refs":["missing-proof"],"current_status":"rejected","review_history":[]}]});
        let route=route_source_report_review_frontier(&path,&md,&ip,&id,&review).unwrap();
        assert_eq!(route["retain_window_ordinals"],json!([1]));
        assert_eq!(route["items"][0]["route"]["unresolved_references"],json!(["missing-proof","rev"]));
        assert_eq!(route["items"][0]["review_item"]["current_status"],"rejected");
        assert_eq!(route["protected_omission_licence_paid"],false);
        let keys=source_report_review_routing_keys(&review).unwrap();
        let mut restricted=packet.clone();restricted["requested_keys"]=json!(keys);
        restricted["postings"]=json!({"exact_reference_postings":{}});
        for (_,key) in keys{
            if let Some(v)=full["exact_reference_postings"].get(&key){restricted["postings"]["exact_reference_postings"][key]=json!(v);}
        }
        let native_route=route_native_report_review_frontier(&restricted,rid,&review).unwrap();
        for k in ["items","retain_window_ordinals","protected_omission_licence_paid","review_frontier_sha256"]{
            assert_eq!(native_route[k],route[k]);
        }
        let mut foreign=review.clone();foreign["consumer_ref"]=json!("other");
        assert!(route_native_report_review_frontier(&restricted,rid,&foreign).is_err());
        assert!(query_source_report_manifest(&path,&md,&ip,"wrong","overview","",0,1).is_err());
        std::fs::write(dir.0.join("window-000000000001.json"),b"tampered").unwrap();
        assert!(query_source_report_manifest(&path,&md,&ip,&id,"region","region-1",0,1).is_err());
        assert!(build_source_report_manifest_index(&path,&md).is_err());
    }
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
    fn cached_mp_matches_original_after_signed_revision_and_rank_change(){
        use sensiblaw_core::shared_incidence::{CheckedRowDelta,IncrementalBinaryMoments};
        use crate::world_observation::source_mp_incremental_diagnostic;
        fn row(s:&[&str])->BTreeSet<String>{s.iter().map(|x|(*x).to_owned()).collect()}
        let old=BTreeMap::from([(0,row(&["a","b"])),(1,row(&["a"])),
            (2,row(&["a","c"])),(3,row(&["b"]))]);
        let new=BTreeMap::from([(0,row(&["a","b"])),(1,row(&["b","d"])),
            (2,row(&["a","c"])),(3,row(&["b"])),(4,row(&[]))]);
        let mut index=IncrementalBinaryMoments::new(SharedIncidence::from_rows(old.clone()).unwrap(),32);
        let delta=CheckedRowDelta::from([
            (1,(Some(old[&1].clone()),Some(new[&1].clone()))),
            (4,(None,Some(new[&4].clone())))]);
        assert_eq!(index.apply_checked_row_delta(&delta),Some(true));
        let full=SharedIncidence::from_rows(new).unwrap();
        assert_eq!(source_mp_incremental_diagnostic(&index),source_mp_incidence_diagnostic(&full));
        // Unselected features and original owners stay available, irrespective
        // of numerical ranking or a zero/degenerate spectral panel.
        assert_eq!(index.incidence(),&full);
        assert_eq!(source_mp_incremental_diagnostic(&index)["rows_hidden"],0);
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
