//! Local native immutable paged overlap artifact. No DB writes, no new
//! semantic authority, no assumption that an inventory digest is a proof.
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::{fs,io::{Read,Write},path::{Path,PathBuf}};
const PAGE_ROWS:usize=64;
const MAX_PAGE:usize=32*1024*1024;
const MAX_MANIFEST:usize=32*1024*1024;
const MAX_BASE:usize=64*1024*1024;
const LANES:&[(&str,&str)]=&[
    ("wiki-members","/left_members"),("book-members","/right_members"),
    ("feature-groups","/feature_groups"),("book-factor-batches","/right_original_factor_batches"),
    ("wiki-occurrences","/event_coverage/wiki_occurrences"),
    ("book-occurrences","/event_coverage/book_head_occurrences"),
    ("wiki-unmatched","/event_coverage/wiki_no_candidate_indices"),
    ("book-unmatched","/event_coverage/book_no_candidate_indices"),
    ("mp-scores","/event_coverage/book_mp_diagnostic/scores"),
    ("participant-demands","/book_participant_entity_demands"),
    ("source-name-demands","/source_name_demands/demands"),
    ("name-incidence","/source_name_event_incidence/names"),
    ("participant-incidence","/source_name_event_incidence/participant_atom_inverse"),
    ("unrepresented-regions","/right_coverage_receipt/unrepresented_region_refs"),
];
fn sha(bytes:&[u8])->String{format!("{:x}",Sha256::digest(bytes))}
fn io_err(e:std::io::Error)->String{e.to_string()}
fn json_err(e:serde_json::Error)->String{e.to_string()}
fn valid_sha(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_hexdigit()&&!b.is_ascii_uppercase())}
fn lane_path(name:&str)->Result<&'static str,String>{
    LANES.iter().find(|(n,_)|*n==name).map(|(_,p)|*p).ok_or_else(||"unknown page lane".into())
}
fn page_path(root:&Path,lane:&str,page:usize)->Result<PathBuf,String>{
    lane_path(lane)?;
    Ok(root.join(format!("{lane}-{page:08}.json")))
}
struct HashWriter(Sha256);
impl Write for HashWriter{
    fn write(&mut self,b:&[u8])->std::io::Result<usize>{self.0.update(b);Ok(b.len())}
    fn flush(&mut self)->std::io::Result<()>{Ok(())}
}
fn value_sha(value:&Value)->Result<String,String>{
    let mut w=HashWriter(Sha256::new());
    serde_json::to_writer(&mut w,value).map_err(json_err)?;
    Ok(format!("{:x}",w.0.finalize()))
}
fn write_new(path:&Path,value:&Value,limit:usize)->Result<(String,usize),String>{
    let bytes=serde_json::to_vec(value).map_err(json_err)?;
    if bytes.len()>limit{return Err(format!("artifact exceeds bound: {}",path.display()));}
    let digest=sha(&bytes);
    let mut f=fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(io_err)?;
    f.write_all(&bytes).map_err(io_err)?;f.sync_all().map_err(io_err)?;
    Ok((digest,bytes.len()))
}
fn read_checked(path:&Path,digest:&str,limit:usize)->Result<Value,String>{
    if !valid_sha(digest){return Err("invalid artifact SHA256".into());}
    let f=fs::File::open(path).map_err(io_err)?;
    let mut bytes=Vec::new();f.take((limit+1) as u64).read_to_end(&mut bytes).map_err(io_err)?;
    if bytes.len()>limit||sha(&bytes)!=digest{return Err(format!("artifact size/digest mismatch: {}",path.display()));}
    serde_json::from_slice(&bytes).map_err(json_err)
}
fn u(v:&Value)->Result<usize,String>{
    v.as_u64().and_then(|v|usize::try_from(v).ok()).ok_or_else(||"invalid manifest count".into())
}
fn strv(v:&Value)->Result<&str,String>{v.as_str().ok_or_else(||"invalid manifest string".into())}
pub fn pack(root:&Path,mut overlap:Value)->Result<Value,String>{
    if overlap["schema"]!="slr.heterogeneous-predicate-overlap.v1"||
        overlap["candidate_only"]!=true||overlap["world_truth_paid"]!=false||
        overlap["event_coverage"]["all_original_members_retained"]!=true||
        overlap["event_coverage"]["whole_source_absence_paid"]!=false{
        return Err("invalid overlap candidate receipt".into());
    }
    let progress=sensiblaw_core::progress::Progress::new("event-page-inventory-digest","operations",None);
    let original_sha=value_sha(&overlap)?;
    fs::create_dir(root).map_err(io_err)?;
    let total:usize=LANES.iter().filter_map(|(_,p)|overlap.pointer(p).and_then(Value::as_array)).map(|a|a.len()).sum();
    let mut done=0usize;let mut lanes=serde_json::Map::new();
    progress.phase("event-page-publication","rows",Some(total),0,"local immutable page files; manifest published last");
    for &(lane,path) in LANES{
        let Some(slot)=overlap.pointer_mut(path)else{continue};
        if !slot.is_array(){continue;}
        let Value::Array(rows)=std::mem::take(slot)else{return Err("invalid page array".into())};
        let count=rows.len();
        let mut pages=Vec::new();
        let mut it=rows.into_iter();
        loop{
            let batch:Vec<_>=it.by_ref().take(PAGE_ROWS).collect();
            if batch.is_empty(){break;}
            let page=pages.len();let start=page*PAGE_ROWS;let size=batch.len();
            let body=json!({"schema":"slr.heterogeneous-overlap-page.v1","lane":lane,
                "page":page,"start_index":start,"row_count":size,"original_overlap_sha256":original_sha,
                "rows":batch,"candidate_only":true,"world_truth_paid":false});
            let (digest,bytes)=write_new(&page_path(root,lane,page)?,&body,MAX_PAGE)?;
            pages.push(json!({"page":page,"start_index":start,"row_count":size,"sha256":digest,"bytes":bytes}));
            done+=size;progress.update(done,&format!("lane={lane} page={page}"));
        }
        lanes.insert(lane.into(),json!({"pointer":path,"row_count":count,"pages":pages}));
    }
    let (base_sha,base_bytes)=write_new(&root.join("base.json"),&overlap,MAX_BASE)?;
    let summary=json!({"consumer_ref":overlap["consumer_ref"],"left_source":overlap["left_source"],
        "right_source":overlap["right_source"],"right_coverage_receipt":overlap["right_coverage_receipt"],
        "left_receipt_digest":overlap["left_receipt_digest"],"right_receipt_digest":overlap["right_receipt_digest"],
        "right_recorded_inventory_sha256":overlap["right_recorded_inventory_sha256"],
        "wiki_occurrence_count":overlap["event_coverage"]["wiki_occurrence_count"],
        "book_head_count":overlap["event_coverage"]["book_head_count"],
        "usability_samples":overlap["usability_samples"]});
    let manifest=json!({"schema":"slr.heterogeneous-overlap-pages.v1","original_overlap_sha256":original_sha,
        "page_rows":PAGE_ROWS,"base_sha256":base_sha,"base_bytes":base_bytes,"lanes":lanes,
        "summary":summary,"all_original_members_retained":true,"candidate_only":true,
        "whole_source_absence_paid":false,"world_truth_paid":false,"writes_database":false});
    // No reader sees a manifest until all referenced files were closed.
    let (digest,bytes)=write_new(&root.join("manifest.pending"),&manifest,MAX_MANIFEST)?;
    fs::rename(root.join("manifest.pending"),root.join("manifest.json")).map_err(io_err)?;
    progress.finish("complete",&format!("rows={done} manifest_sha256={digest} manifest_bytes={bytes}"));
    Ok(json!({"schema":"slr.heterogeneous-overlap-page-publication.v1","manifest_sha256":digest,
        "original_overlap_sha256":original_sha,"summary":manifest["summary"],
        "lane_counts":manifest["lanes"].as_object().ok_or("missing lanes")?.iter()
            .map(|(k,v)|(k.clone(),v["row_count"].clone())).collect::<serde_json::Map<String,Value>>(),
        "candidate_only":true,"whole_source_absence_paid":false,"world_truth_paid":false,
        "writes_database":false}))
}
fn manifest(root:&Path,expected:&str)->Result<Value,String>{
    let m=read_checked(&root.join("manifest.json"),expected,MAX_MANIFEST)?;
    if m["schema"]!="slr.heterogeneous-overlap-pages.v1"||m["candidate_only"]!=true||
        m["world_truth_paid"]!=false||m["whole_source_absence_paid"]!=false||
        m["all_original_members_retained"]!=true||u(&m["page_rows"])?!=PAGE_ROWS||
        !valid_sha(strv(&m["original_overlap_sha256"])?)||!m["lanes"].is_object(){
        return Err("invalid overlap page manifest".into());
    }
    Ok(m)
}
fn page_from_manifest(root:&Path,m:&Value,lane:&str,page:usize)->Result<Value,String>{
    let pointer=lane_path(lane)?;
    let l=&m["lanes"][lane];
    if l["pointer"]!=pointer{return Err("lane not present or wrong pointer".into());}
    let total=u(&l["row_count"])?;
    let p=l["pages"].as_array().and_then(|a|a.get(page)).ok_or("page out of range")?;
    let start=page.checked_mul(PAGE_ROWS).ok_or("page offset overflow")?;
    let count=u(&p["row_count"])?;
    if u(&p["page"])?!=page||u(&p["start_index"])?!=start||start>=total||
        count!=PAGE_ROWS.min(total-start){return Err("page metadata mismatch".into());}
    let out=read_checked(&page_path(root,lane,page)?,strv(&p["sha256"])?,MAX_PAGE)?;
    if out["schema"]!="slr.heterogeneous-overlap-page.v1"||out["lane"]!=lane||
        out["original_overlap_sha256"]!=m["original_overlap_sha256"]||
        u(&out["page"])?!=page||u(&out["start_index"])?!=start||u(&out["row_count"])?!=count||
        out["rows"].as_array().map(Vec::len)!=Some(count)||out["candidate_only"]!=true||out["world_truth_paid"]!=false{
        return Err("page coordinate mismatch".into());
    }
    Ok(out)
}
/// Compact manifest view with stable lane lengths and source coordinates.
pub fn inspect_manifest(root:&Path,expected:&str)->Result<Value,String>{
    let m=manifest(root,expected)?;
    let lane_counts=m["lanes"].as_object().ok_or("missing lanes")?.iter()
        .map(|(k,v)|(k.clone(),v["row_count"].clone())).collect::<serde_json::Map<String,Value>>();
    Ok(json!({"schema":"slr.heterogeneous-overlap-page-index.v1","manifest_sha256":expected,
        "original_overlap_sha256":m["original_overlap_sha256"],"page_rows":PAGE_ROWS,
        "summary":m["summary"],"lane_counts":lane_counts,
        "candidate_only":true,"whole_source_absence_paid":false,"world_truth_paid":false,
        "writes_database":false}))
}
pub fn read_page(root:&Path,expected:&str,lane:&str,page:usize)->Result<Value,String>{
    let m=manifest(root,expected)?;
    let mut result=page_from_manifest(root,&m,lane,page)?;
    result["manifest_sha256"]=json!(expected);
    Ok(result)
}
/// Recover exactly one original demand with its native source envelope.
/// This is an occurrence selection, not a name resolution or provider grant.
pub fn read_name_demand(root:&Path,expected:&str,index:usize)->Result<Value,String>{
    let m=manifest(root,expected)?;
    let page=page_from_manifest(root,&m,"source-name-demands",index/PAGE_ROWS)?;
    let row=page["rows"].as_array().and_then(|r|r.get(index%PAGE_ROWS)).ok_or("name demand index out of range")?;
    let base=read_checked(&root.join("base.json"),strv(&m["base_sha256"])?,MAX_BASE)?;
    let mut demand=base["source_name_demands"].clone();
    if demand["schema"]!="slr.original-source-name-demands.v1"||demand["candidate_only"]!=true||
        demand["identity_paid"]!=false||demand["writes_database"]!=false||!demand["demands"].is_null(){
        return Err("invalid original demand envelope".into());
    }
    demand["demands"]=json!([row]);
    demand["selected_original_demand_index"]=json!(index);
    demand["all_original_demands_included"]=json!(false);
    demand["original_overlap_manifest_sha256"]=json!(expected);
    Ok(demand)
}
/// Full reversible readback for explicit audit only. Routine page read does
/// not open other pages or the large base artifact.
pub fn reopen(root:&Path,expected:&str)->Result<Value,String>{
    let m=manifest(root,expected)?;
    let mut base=read_checked(&root.join("base.json"),strv(&m["base_sha256"])?,MAX_BASE)?;
    let lanes=m["lanes"].as_object().ok_or("missing lanes")?;
    let total=lanes.values().map(|l|u(&l["row_count"])).collect::<Result<Vec<_>,_>>()?.into_iter().sum();
    let progress=sensiblaw_core::progress::Progress::new("event-pages-exact-expansion","rows",Some(total));
    let mut done=0;
    for (name,l) in lanes{
        let pointer=lane_path(name)?;
        if l["pointer"]!=pointer{return Err("foreign lane pointer".into());}
        let slot=base.pointer_mut(pointer).ok_or("missing base slot")?;
        if !slot.is_null(){return Err("base slot not empty".into());}
        let count=u(&l["row_count"])?;
        let pages=l["pages"].as_array().ok_or("missing pages")?;
        let expected_pages=count/PAGE_ROWS+(count%PAGE_ROWS!=0) as usize;
        if pages.len()!=expected_pages{return Err("page count mismatch".into());}
        let mut rows=Vec::new();
        for i in 0..pages.len(){
            let mut page=page_from_manifest(root,&m,name,i)?;
            let Value::Array(mut values)=std::mem::take(&mut page["rows"])else{return Err("missing rows".into())};
            done+=values.len();rows.append(&mut values);
            progress.update(done,name);
        }
        if rows.len()!=count{return Err("lane count mismatch".into());}
        *slot=Value::Array(rows);
    }
    if value_sha(&base)?!=strv(&m["original_overlap_sha256"])?{return Err("exact overlap expansion digest mismatch".into());}
    progress.finish("complete","all original overlap fields reconstructed");
    Ok(base)
}

/// Select two immutable members by original indices. This is a coordinate
/// handoff, not proof of shared features or a semantic correspondence.
pub fn pair_coordinates(root:&Path,expected:&str,left:usize,right:usize)->Result<Value,String>{
    let m=manifest(root,expected)?;
    let get=|lane:&str,index:usize|->Result<Value,String>{
        let p=page_from_manifest(root,&m,lane,index/PAGE_ROWS)?;
        p["rows"].as_array().and_then(|a|a.get(index%PAGE_ROWS)).cloned().ok_or("member index unavailable".into())
    };
    let l=get("wiki-members",left)?;
    let r=get("book-members",right)?;
    let lref=strv(&l["member_ref"])?;
    let rref=strv(&r["member_ref"])?;
    if lref.is_empty()||rref.is_empty(){return Err("missing pair reference".into());}
    Ok(json!({"manifest_sha256":expected,"consumer_ref":m["summary"]["consumer_ref"],
        "left_receipt_digest":m["summary"]["left_receipt_digest"],
        "right_receipt_digest":m["summary"]["right_receipt_digest"],
        "indexed_member_ref":lref,"other_relation_ref":rref,"left_index":left,"right_index":right,
        "left_source":m["summary"]["left_source"],"right_source":m["summary"]["right_source"],
        "candidate_only":true,"semantic_alignment_paid":false}))
}
/// Exact bounded alternative readback for one original occurrence member.
/// The complete factorised postings are scanned, but the Cartesian product
/// is never materialized. Pagination is over distinct opposite member IDs.
pub fn member_candidates(root:&Path,expected:&str,side:&str,index:usize,offset:usize,limit:usize)->Result<Value,String>{
    use std::collections::BTreeSet;
    if !(1..=64).contains(&limit){return Err("candidate limit must be 1..=64".into());}
    let (own_lane,other_lane,own_key,other_key)=match side{
        "wiki"=>("wiki-members","book-members","left_members","right_members"),
        "book"=>("book-members","wiki-members","right_members","left_members"),
        _=>return Err("expected wiki or book member side".into()),
    };
    let m=manifest(root,expected)?;
    let own_total=u(&m["lanes"][own_lane]["row_count"])?;
    let other_total=u(&m["lanes"][other_lane]["row_count"])?;
    if index>=own_total{return Err("original member out of range".into());}
    let read_member=|lane:&str,i:usize|->Result<Value,String>{
        let p=page_from_manifest(root,&m,lane,i/PAGE_ROWS)?;
        p["rows"].as_array().and_then(|a|a.get(i%PAGE_ROWS)).cloned().ok_or("missing member".into())
    };
    let own=read_member(own_lane,index)?;
    let own_ref=strv(&own["member_ref"])?;
    if own_ref.is_empty(){return Err("empty original member ref".into());}
    let lane=&m["lanes"]["feature-groups"];
    let count=u(&lane["row_count"])?;
    let pages=lane["pages"].as_array().ok_or("missing feature pages")?;
    if pages.len()!=count/PAGE_ROWS+(count%PAGE_ROWS!=0) as usize{
        return Err("feature page count mismatch".into());
    }
    let mut partners=BTreeSet::new();
    let mut groups=Vec::new();
    let progress=sensiblaw_core::progress::Progress::new("event-member-candidate-postings","pages",Some(pages.len()));
    for page in 0..pages.len(){
        let p=page_from_manifest(root,&m,"feature-groups",page)?;
        for (j,g) in p["rows"].as_array().ok_or("missing feature rows")?.iter().enumerate(){
            if g["semantic_alignment_paid"]!=false{return Err("promoted feature group".into());}
            let own_ids=g[own_key].as_array().ok_or("missing own posting list")?;
            let opposite=g[other_key].as_array().ok_or("missing opposite posting list")?;
            if !own_ids.iter().any(|v|v.as_u64()==Some(index as u64)){continue;}
            if own_ids.iter().any(|v|u(v).map_or(true,|n|n>=own_total)){
                return Err("own posting out of range".into());
            }
            for n in opposite{
                let n=u(n)?;
                if n>=other_total{return Err("opposite posting out of range".into());}
                partners.insert(n);
            }
            groups.push(json!({"group_index":page*PAGE_ROWS+j,"axis":g["axis"],"value":g["value"],
                "own_posting_count":own_ids.len(),"opposite_posting_count":opposite.len()}));
        }
        progress.update(page+1,"verified original feature postings");
    }
    if offset>partners.len(){return Err("candidate offset out of range".into());}
    let mut rows=Vec::new();
    for i in partners.iter().skip(offset).take(limit){
        let opposite=read_member(other_lane,*i)?;
        let opposite_ref=strv(&opposite["member_ref"])?;
        if opposite_ref.is_empty(){return Err("empty opposite member ref".into());}
        let (left,right)=if side=="wiki"{(own_ref,opposite_ref)}else{(opposite_ref,own_ref)};
        rows.push(json!({"opposite_member_index":i,"opposite_member_ref":opposite_ref,
            "indexed_member_ref":left,"other_relation_ref":right,"original":opposite}));
    }
    let next=offset+rows.len();
    progress.finish("complete","all opposite posting alternatives retained by index");
    Ok(json!({"schema":"slr.heterogeneous-member-candidates.v1","manifest_sha256":expected,
        "original_overlap_sha256":m["original_overlap_sha256"],"consumer_ref":m["summary"]["consumer_ref"],
        "left_source":m["summary"]["left_source"],"right_source":m["summary"]["right_source"],
        "side":side,"member_index":index,"member":own,"feature_group_witnesses":groups,
        "candidate_count":partners.len(),"offset":offset,"rows":rows,
        "next_offset":if next<partners.len(){Some(next)}else{None},
        "complete_recorded_feature_partner_union":true,"semantic_absence_paid":false,
        "semantic_alignment_paid":false,"identity_paid":false,"candidate_only":true,
        "world_truth_paid":false,"writes_database":false}))
}

#[cfg(test)]
mod tests{
    use super::*;

    #[test]
    fn member_alternatives_preserve_union_and_reverse_coordinates(){
        let root=std::env::temp_dir().join(format!("slr-event-member-{}-{}",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let original=json!({"schema":"slr.heterogeneous-predicate-overlap.v1",
            "candidate_only":true,"world_truth_paid":false,"consumer_ref":"consumer:test",
            "left_members":[{"member_ref":"wiki:0"},{"member_ref":"wiki:1"}],
            "right_members":[{"member_ref":"book:0"},{"member_ref":"book:1"},{"member_ref":"book:2"}],
            "feature_groups":[
                {"axis":"a","value":"x","left_members":[0],"right_members":[0,1],"semantic_alignment_paid":false},
                {"axis":"b","value":"y","left_members":[0,1],"right_members":[1],"semantic_alignment_paid":false}],
            "event_coverage":{"all_original_members_retained":true,"whole_source_absence_paid":false}});
        let publication=pack(&root,original).unwrap();
        let digest=publication["manifest_sha256"].as_str().unwrap();
        let first=member_candidates(&root,digest,"wiki",0,0,1).unwrap();
        assert_eq!(first["candidate_count"],2);
        assert_eq!(first["next_offset"],1);
        let second=member_candidates(&root,digest,"wiki",0,1,1).unwrap();
        assert_eq!(second["rows"][0]["other_relation_ref"],"book:1");
        assert!(second["next_offset"].is_null());
        let reverse=member_candidates(&root,digest,"book",1,0,64).unwrap();
        assert_eq!(reverse["candidate_count"],2);
        assert_eq!(reverse["rows"][0]["indexed_member_ref"],"wiki:0");
        let pair=pair_coordinates(&root,digest,0,1).unwrap();
        assert_eq!(pair["indexed_member_ref"],"wiki:0");
        assert_eq!(pair["other_relation_ref"],"book:1");
        assert!(pair_coordinates(&root,digest,2,1).is_err());
        let unmatched=member_candidates(&root,digest,"book",2,0,64).unwrap();
        assert_eq!(unmatched["candidate_count"],0);
        assert_eq!(unmatched["semantic_absence_paid"],false);
        assert!(member_candidates(&root,digest,"wiki",0,0,65).is_err());
        assert!(member_candidates(&root,digest,"wiki",0,3,1).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn page_roundtrip_and_corruption_refusal(){
        let root=std::env::temp_dir().join(format!("slr-event-pages-{}-{}",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let original=json!({"schema":"slr.heterogeneous-predicate-overlap.v1",
            "candidate_only":true,"world_truth_paid":false,
            "left_members":(0..130).collect::<Vec<_>>(),"right_members":[{"literal":"é"}],
            "right_original_factor_batches":null,"event_coverage":{"all_original_members_retained":true,
                "whole_source_absence_paid":false,"wiki_occurrences":[],"book_head_occurrences":[]},
            "unrelated":{"keep":"exact"}});
        let p=pack(&root,original.clone()).unwrap();
        let digest=p["manifest_sha256"].as_str().unwrap();
        let page=read_page(&root,digest,"wiki-members",2).unwrap();
        assert_eq!(page["rows"],json!([128,129]));
        assert_eq!(reopen(&root,digest).unwrap(),original);
        assert!(read_page(&root,digest,"../base",0).is_err());
        assert!(read_page(&root,digest,"wiki-members",3).is_err());
        fs::write(root.join("wiki-members-00000002.json"),b"{}").unwrap();
        assert!(read_page(&root,digest,"wiki-members",2).is_err());
        assert!(reopen(&root,digest).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
