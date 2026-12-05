//! Native port of SensibLaw ZelphCliSnapshotQueryBackend and the
//! WikidataLateProvider typed Q/P lane. The external executable is the
//! existing Zelph query engine, not a Python semantic implementation.
use super::*;
use sensiblaw_pg_source_store::{DatabaseConfig,NativeH9Request,NativeH9Value,NativeH9Product,
    PublicWikidataRepresentation,PublicWikidataProduct};
use std::process::{Command,Stdio};
use std::io::Read;

fn epoch()->Res<i64>{Ok(i64::try_from(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs())?)}
fn quote(s:&str)->Res<String>{
    if s.is_empty()||s.chars().any(char::is_control)||s.len()>4096{return Err("invalid Zelph query text".into());}
    Ok(format!("\"{}\"",s.replace('\\',"\\\\").replace('"',"\\\"")))
}
fn entity_id(s:&str)->Option<i64>{
    let digits=s.strip_prefix('Q')?;
    if digits.starts_with('0')||digits.is_empty()||!digits.bytes().all(|b|b.is_ascii_digit()){return None;}
    digits.parse::<i64>().ok().filter(|v|*v>0)
}
fn exact_decimal_integer(s:&str)->Option<i64>{
    let (whole,fraction)=s.split_once('.').unwrap_or((s,""));
    if !fraction.bytes().all(|b|b==b'0')||s.ends_with('.') {return None;}
    let digits=whole.strip_prefix('+').or_else(||whole.strip_prefix('-')).unwrap_or(whole);
    if digits.is_empty()||!digits.bytes().all(|b|b.is_ascii_digit()){return None;}
    whole.parse().ok()
}
fn exact_unitless_quantity(v:&Value)->Option<i64>{
    if v["unit"]!="1"{return None;}
    let amount=exact_decimal_integer(v["amount"].as_str()?)?;
    for key in ["lowerBound","upperBound"]{
        if let Some(bound)=v.get(key){
            if exact_decimal_integer(bound.as_str()?)!=Some(amount){return None;}
        }
    }
    Some(amount)
}
fn snapshot_property_value(cell:&str)->Option<NativeH9Value>{
    let id=if let Some((id,suffix))=cell.split_once(char::is_whitespace){
        let suffix=suffix.trim();
        if !suffix.starts_with('(')||!suffix.ends_with(')'){return None;}
        id
    }else{cell};
    if let Some(q)=entity_id(id){return Some(NativeH9Value::Entity(q));}
    if !cell.is_empty()&&cell.bytes().all(|b|b.is_ascii_digit()){
        return cell.parse::<i64>().ok().map(NativeH9Value::Numeric);
    }
    None
}
fn values_from_entity(q:&str,rev:u64,p:i64,raw:&[u8])->Res<Vec<NativeH9Value>>{
    parse_exact_entity_json(q,rev,raw)?;
    let v:Value=serde_json::from_slice(raw)?;
    let key=format!("P{p}");
    let Some(rows)=v["entities"][q]["claims"].get(&key) else{return Ok(vec![]);};
    let rows=rows.as_array().ok_or("invalid property claims")?;
    let preferred=rows.iter().any(|s|s["rank"]=="preferred");
    let mut out=BTreeSet::new();
    for s in rows{
        if s["rank"]=="deprecated"||(preferred&&s["rank"]!="preferred"){continue;}
        if !matches!(s["rank"].as_str(),Some("normal"|"preferred")){return Err("unknown Wikidata rank".into());}
        let snak=&s["mainsnak"];
        if snak["property"]!=key||snak["snaktype"]!="value"{return Err("held_nonvalue_or_foreign_property".into());}
        let value=&snak["datavalue"]["value"];
        // No coercion of quantity units, dates, qualifiers, non-item ids or
        // arbitrary strings into a numeric coordinate. Those stay residual.
        match snak["datatype"].as_str(){
            Some("wikibase-item") if value["entity-type"]=="item"=>{
                let id=value["id"].as_str().and_then(entity_id).ok_or("invalid property item")?;
                if value["numeric-id"].as_i64()!=Some(id){return Err("foreign property numeric item".into());}
                out.insert(NativeH9Value::Entity(id));
            }
            Some("quantity")=>{
                out.insert(NativeH9Value::Numeric(exact_unitless_quantity(value)
                    .ok_or("held_noninteger_unit_or_uncertain_quantity")?));
            }
            _=>return Err("held_unsupported_property_value".into()),
        }
    }
    Ok(out.into_iter().collect())
}
fn snapshot_values(q:&NativeH9Request,output:&str)->Res<Vec<NativeH9Value>>{
    let (_,tail)=output.split_once("__SL_H9_BEGIN__").ok_or("missing snapshot query marker")?;
    let (output,_)=tail.split_once("__SL_H9_END__").ok_or("missing snapshot end marker")?;
    if q.kind==1{
        if output.contains("No node found with name"){return Ok(vec![]);}
        let mut out=Vec::new();
        let prefix="https://www.wikidata.org/wiki/Q";
        for part in output.split(prefix).skip(1){
            let digits=part.bytes().take_while(|b|b.is_ascii_digit()).count();
            let Some(id)=part.get(..digits).and_then(|s|s.parse::<i64>().ok()).filter(|x|*x>0) else{continue;};
            let v=NativeH9Value::Entity(id);if !out.contains(&v){out.push(v);}
            if out.len()==8{break;}
        }
        return Ok(out);
    }
    let mut in_results=false;let mut out=BTreeSet::new();
    for line in output.lines().map(str::trim){
        if line=="?value"{in_results=true;continue;}
        if !in_results||line.is_empty(){continue;}
        if line.starts_with("--"){break;}
        let cell=line.split('\t').next().ok_or("invalid snapshot result")?.trim();
        out.insert(snapshot_property_value(cell).ok_or("held_unsupported_snapshot_property_value")?);
    }
    if !in_results{return Err("missing snapshot query result header".into());}
    Ok(out.into_iter().collect())
}
// A successful snapshot query can be unable to encode the complete typed
// property image. This is a compatible transport miss, not evidence of
// absence. Fall through to exact EntityData; never publish the partial image.
// Malformed query framing and execution failures still refuse.
fn snapshot_transport_values(q:&NativeH9Request,output:&str)->Res<Option<Vec<NativeH9Value>>>{
    match snapshot_values(q,output){
        Ok(values) if values.is_empty()=>Ok(None),
        Ok(values)=>Ok(Some(values)),
        Err(e) if q.kind==2&&e.to_string()=="held_unsupported_snapshot_property_value"=>Ok(None),
        Err(e)=>Err(e),
    }
}
fn snapshot(root:&Path,q:&NativeH9Request,exe:&str,source:&str,reference:&str,source_epoch:i64)->Res<Option<NativeH9Product>>{
    if q.floor.is_some_and(|x|x>source_epoch){return Ok(None);}
    let source=quote(source)?;
    let body=if q.kind==1{
        format!(".lang en\n.load-partial {source} left=none right=none nameOfNode=none\n%(print \"__SL_H9_BEGIN__\")\n.node {}\n%(print \"__SL_H9_END__\")\n.quit\n",
           quote(q.label.as_deref().ok_or("missing discovery label")?)?)
    }else{
        let id=q.subject.filter(|x|*x>0).ok_or("missing property subject")?;
        let p=q.property.filter(|x|*x>0).ok_or("missing property id")?;
        format!(".load-partial {source} nameOfNode=none nodeOfName=none\n.import sparql\n%(print \"__SL_H9_BEGIN__\")\nsparql\nSELECT ?value WHERE {{ wd:Q{id} wdt:P{p} ?value . }}\n\n%(print \"__SL_H9_END__\")\n.quit\n")
    };
    let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos();
    let dir=root.join(format!("h9-snapshot-{}-{nonce}",std::process::id()));fs::create_dir(&dir)?;
    let result=(||->Res<Option<NativeH9Product>>{
        let input=dir.join("input");fs::write(&input,body)?;
        let output=dir.join("output");let log=fs::OpenOptions::new().write(true).create_new(true).open(&output)?;
        let err=dir.join("stderr");let error=fs::OpenOptions::new().write(true).create_new(true).open(&err)?;
        let status=Command::new("timeout").args(["--kill-after=1s","20s",exe])
          .stdin(Stdio::from(fs::File::open(input)?)).stdout(Stdio::from(log)).stderr(Stdio::from(error)).status()?;
        let mut raw=Vec::new();fs::File::open(output)?.take(4*1024*1024+1).read_to_end(&mut raw)?;
        let mut stderr=Vec::new();fs::File::open(err)?.take(1024*1024+1).read_to_end(&mut stderr)?;
        if raw.len()>4*1024*1024||stderr.len()>1024*1024{return Err("snapshot result byte bound".into());}
        let stdout=std::str::from_utf8(&raw)?;
        let diagnostic=std::str::from_utf8(&stderr)?;
        let missing=q.kind==1&&stdout.split_once("__SL_H9_BEGIN__")
            .and_then(|(_,tail)|tail.split_once("__SL_H9_END__"))
            .is_some_and(|(body,_)|body.contains("No node found with name"));
        // Original Zelph backend permits the scoped node-miss diagnostic.
        // Errors outside that query window remain execution failures.
        let outside_error=stdout.split_once("__SL_H9_BEGIN__")
            .and_then(|(before,tail)|tail.split_once("__SL_H9_END__").map(|(_,after)|(before,after)))
            .map_or(true,|(a,b)|a.contains("Error in line")||b.contains("Error in line"));
        if !status.success()||outside_error||diagnostic.contains("Error in line")
            ||(stdout.contains("Error in line")&&!missing){
            return Err("held_snapshot_execution_failed".into());
        }
        let Some(values)=snapshot_transport_values(q,stdout)? else{return Ok(None);};
        Ok(Some(NativeH9Product{values,source_ref:format!("zelph-hf:{reference}"),source_epoch:Some(source_epoch),
          provider_revision:None,raw,provider_calls:1}))
    })();
    fs::remove_dir_all(&dir)?;result
}
fn live(db:&DatabaseConfig,q:&NativeH9Request,prior_calls:u32)->Res<NativeH9Product>{
    let observed=epoch()?;
    if q.floor.is_some_and(|x|x>observed){return Err("held_future_freshness_floor".into());}
    let session=sensiblaw_wikimedia_candidate_provider::WikimediaRetrievalSession::new();
    if q.kind==1{
        let (receipt,raw)=session.search(q.label.as_deref().ok_or("missing discovery label")?,"en",None)?;
        let mut values=Vec::new();
        for row in receipt["candidates"].as_array().ok_or("missing discovery alternatives")?.iter().take(8){
            values.push(NativeH9Value::Entity(row["qid_candidate"].as_str().and_then(entity_id).ok_or("invalid search candidate")?));
        }
        return Ok(NativeH9Product{values,source_ref:"wikidata:wbsearchentities:en".into(),source_epoch:Some(observed),
            provider_revision:None,raw,provider_calls:prior_calls+1});
    }
    let id=q.subject.filter(|x|*x>0).ok_or("missing subject")?;let pid=q.property.filter(|x|*x>0).ok_or("missing property")?;
    let qid=format!("Q{id}");let revision=session.latest_revision(&qid)?;
    let product=sensiblaw_pg_source_store::acquire_public_wikidata_product(db,PublicWikidataRepresentation::EntityDataJson,&qid,revision,
        ||fetch_exact_entity_json(&qid,revision).map(|(_,b)|b))?;
    let (raw,calls)=match product{
        PublicWikidataProduct::Reused(b)=>(b,1),
        PublicWikidataProduct::Acquired(b)=>(b,2),
        PublicWikidataProduct::Busy=>return Err("held_public_exact_product_in_flight".into()),
        PublicWikidataProduct::ProviderError(e)=>return Err(e.into()),
    };
    let values=values_from_entity(&qid,revision,pid,&raw)?;
    Ok(NativeH9Product{values,source_ref:format!("wikidata:{qid}:oldid:{revision}:P{pid}"),source_epoch:Some(observed),
        provider_revision:Some(i64::try_from(revision)?),raw,provider_calls:prior_calls+calls})
}
pub(super) fn dispatch(root:&Path,db:&DatabaseConfig,c:&str,g:&str,op:&str,after:i64)->Res<Value>{
    dispatch_bound(root,db,c,g,op,None,after)
}
pub(super) fn dispatch_source(root:&Path,db:&DatabaseConfig,c:&str,revision:&str,parser:&str,after:i64)->Res<Value>{
    dispatch_bound(root,db,c,"","",Some((revision,parser)),after)
}
fn dispatch_bound(root:&Path,db:&DatabaseConfig,c:&str,g:&str,op:&str,direct:Option<(&str,&str)>,after:i64)->Res<Value>{
    // Explicit trusted snapshot configuration, not a guessed date or
    // mutable branch. Only manifest/partial loads permitted on this path.
    let config=(std::env::var("SLR_H9_ZELPH_EXECUTABLE"),std::env::var("SLR_H9_SNAPSHOT_MANIFEST"),
        std::env::var("SLR_H9_SNAPSHOT_REF"),std::env::var("SLR_H9_SNAPSHOT_EPOCH"));
    let (Ok(exe),Ok(source),Ok(reference),Ok(age))=config else{
        return Ok(json!({"status":"held_missing_snapshot_configuration","next_after":null,"h9_processed":false}));
    };
    let age:i64=age.parse()?;
    if age<=0||age>epoch()?||reference.trim().is_empty()||!source.ends_with(".json"){
        return Err("H9 requires a local pinned partial-load manifest and actual source epoch".into());
    }
    let expected=std::env::var("SLR_H9_SNAPSHOT_SHA256")?;
    let manifest=fs::canonicalize(&source)?;
    if fs::metadata(&manifest)?.len()>64*1024*1024||sha(&fs::read(&manifest)?)!=expected{
        return Err("held_snapshot_manifest_digest_mismatch".into());
    }
    let source=manifest.to_str().ok_or("invalid manifest path")?.to_owned();
    let reference=format!("{reference}:manifest-sha256:{expected}");
    let worker=format!("slr-h9:{}:{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos());
    let fetch=|q:&NativeH9Request|{
        let result=(||->Res<NativeH9Product>{
            let attempted=q.floor.map_or(true,|floor|floor<=age);
            if let Some(p)=snapshot(root,q,&exe,&source,&reference,age)?{return Ok(p);}
            live(db,q,u32::from(attempted))
        })();
        result.map_err(|e|e.to_string())
    };
    Ok(if let Some((revision,parser))=direct{
        sensiblaw_pg_source_store::execute_native_h9_source(db,c,revision,parser,after,&worker,fetch)?
    }else{sensiblaw_pg_source_store::execute_scoped_native_h9(db,c,g,op,after,&worker,fetch)?})
}
#[cfg(test)]
#[test]
fn entity_property_keeps_best_rank_and_does_not_coerce_dates(){
    let raw=br#"{"entities":{"Q1":{"id":"Q1","lastrevid":7,"claims":{"P39":[
      {"rank":"normal","mainsnak":{"property":"P39","snaktype":"value","datatype":"wikibase-item","datavalue":{"value":{"entity-type":"item","id":"Q3","numeric-id":3}}}},
      {"rank":"preferred","mainsnak":{"property":"P39","snaktype":"value","datatype":"wikibase-item","datavalue":{"value":{"entity-type":"item","id":"Q2","numeric-id":2}}}}
    ],"P580":[{"rank":"normal","mainsnak":{"property":"P580","snaktype":"value","datatype":"time"}}]}}}}"#;
    assert_eq!(values_from_entity("Q1",7,39,raw).unwrap(),vec![NativeH9Value::Entity(2)]);
    assert!(values_from_entity("Q1",7,580,raw).is_err());
    assert!(values_from_entity("Q1",8,39,raw).is_err());
}

#[cfg(test)]
#[test]
fn snapshot_marker_scope_does_not_admit_banner_qid(){
    let q=NativeH9Request{request_id:1,kind:1,label:Some("test".into()),subject:None,property:None,axis:None,revision:1,floor:None};
    let output="https://www.wikidata.org/wiki/Q999\n__SL_H9_BEGIN__\nhttps://www.wikidata.org/wiki/Q42\n__SL_H9_END__";
    assert_eq!(snapshot_values(&q,output).unwrap(),vec![NativeH9Value::Entity(42)]);
    assert!(snapshot_values(&q,"https://www.wikidata.org/wiki/Q999").is_err());
}

#[cfg(test)]
#[test]
fn original_snapshot_and_exact_quantity_contract(){
    assert_eq!(snapshot_property_value("Q42 (Douglas Adams)"),Some(NativeH9Value::Entity(42)));
    assert_eq!(snapshot_property_value("42"),Some(NativeH9Value::Numeric(42)));
    for invalid in ["Q+42","Q042","Q42 arbitrary","Q42 (name) extra","-42","42.0"]{
        assert_eq!(snapshot_property_value(invalid),None);
    }
    assert_eq!(exact_unitless_quantity(&json!({"amount":"+42.000","unit":"1","lowerBound":"+42","upperBound":"+42"})),Some(42));
    for invalid in [json!({"amount":"+42.01","unit":"1"}),json!({"amount":"+42","unit":"http://www.wikidata.org/entity/Q11573"}),json!({"amount":"+42","unit":"1","lowerBound":"+41","upperBound":"+43"})]{
        assert_eq!(exact_unitless_quantity(&invalid),None);
    }
}

#[cfg(test)]
#[test]
fn snapshot_transport_refuses_partial_projection_and_preserves_exact_fallback(){
    let q=NativeH9Request{request_id:1,kind:2,label:Some("test".into()),subject:Some(1),
        property:Some(39),axis:Some(1),revision:1,floor:None};
    assert_eq!(snapshot_transport_values(&q,"__SL_H9_BEGIN__\n?value\nQ42\nunsupported value\n__SL_H9_END__").unwrap(),None);
    assert_eq!(snapshot_transport_values(&q,"__SL_H9_BEGIN__\n?value\nQ42\n__SL_H9_END__").unwrap(),
        Some(vec![NativeH9Value::Entity(42)]));
    assert!(snapshot_transport_values(&q,"__SL_H9_BEGIN__\nQ42\n__SL_H9_END__").is_err());
    assert!(snapshot_transport_values(&q,"?value\nQ42").is_err());
}
