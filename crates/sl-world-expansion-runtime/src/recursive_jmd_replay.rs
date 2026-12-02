//! Exact original EntityData/report inverse for the golden JMD runner.
//! Local replay is not an independent referee licence or article alignment.
use serde_json::{json, Value};
use std::collections::{BTreeMap,BTreeSet};

fn require(ok:bool,reason:&str)->Result<(),String>{if ok{Ok(())}else{Err(reason.into())}}
fn string<'a>(v:&'a Value,k:&str)->Result<&'a str,String>{
    v[k].as_str().filter(|s|!s.is_empty()).ok_or_else(||format!("missing {k}"))
}
fn count(v:&Value,k:&str,n:usize)->Result<(),String>{require(v[k].as_u64()==Some(n as u64),k)}

/// Checks exact statement inventory (not just counts) against the already
/// digest-verified raw input. Does not independently reprove JMD conclusions.
pub fn validate_report(raw:&Value,report:&Value,qid:&str,revision:u64,digest:&str)->Result<Value,String>{
    require(report["schema"]=="jmd.all-original-properties.v1" && report["qid"]==qid &&
        report["entity_revision"].as_u64()==Some(revision) && report["entity_sha256"]==digest &&
        report["article_alignment_paid"]==false && report["world_truth_paid"]==false,"report binding")?;
    let entity=&raw["entities"][qid];
    require(entity["id"]==qid && entity["lastrevid"].as_u64()==Some(revision),"original entity binding")?;
    let claims=entity["claims"].as_object().ok_or("missing original claims")?;
    let mut originals=BTreeMap::new();
    let mut best=0usize;
    for (p,rs) in claims{
        let rs=rs.as_array().ok_or("invalid property rows")?;
        let preferred=rs.iter().any(|r|r["rank"]=="preferred");
        for row in rs{
            let id=string(row,"id")?.to_ascii_lowercase();
            let selected=if preferred{row["rank"]=="preferred"}else{row["rank"]=="normal"};
            if selected{best+=1;}
            require(originals.insert(id,(p.as_str(),row,selected)).is_none(),"duplicate original statement")?;
        }
    }
    require(!claims.is_empty()&&!originals.is_empty(),"empty original inventory")?;
    let props=report["properties"].as_array().ok_or("missing report properties")?;
    let mut seen_props=BTreeSet::new();
    for p in props{require(seen_props.insert(p.as_str().ok_or("invalid property")?),"duplicate report property")?;}
    require(seen_props==claims.keys().map(String::as_str).collect(),"property inventory mismatch")?;
    count(report,"property_count",claims.len())?;
    let rows=report["statements"].as_array().ok_or("missing report rows")?;
    let mut seen=BTreeSet::new();let mut eligible=0usize;let mut supported=0usize;
    for r in rows{
        let row=&r["statement"];let id=string(row,"id")?.to_ascii_lowercase();
        let (p,original,selected)=originals.get(&id).ok_or("foreign statement")?;
        require(seen.insert(id)&&row==*original&&r["property"]==*p&&
            r["recorded_row_checked"]==true&&r["best_rank_selected"]==*selected&&
            r["typed_value_semantics_paid"]==false&&r["article_alignment_paid"]==false&&r["world_truth_paid"]==false,
            "statement inverse or scope mismatch")?;
        let m=&row["mainsnak"];
        let target=m["datavalue"]["value"]["id"].as_str().filter(|t|t.starts_with('Q'));
        let expected=if m["datatype"]=="wikibase-item"&&m["snaktype"]=="value"&&row["rank"]!="deprecated"{target}else{None};
        require(match expected{Some(t)=>r["item_target"]==t,None=>r["item_target"].is_null()},"item target inverse")?;
        if expected.is_some(){eligible+=1;}
        match r["jmd_item_property_supported"].as_bool(){
            Some(true) if expected.is_some()=>supported+=1,
            Some(false)=>(),_=>return Err("invalid item support".into()),
        }
    }
    require(seen.len()==originals.len(),"omitted statement")?;
    count(report,"recorded_statement_count",originals.len())?;
    count(report,"checked_statement_count",originals.len())?;
    count(report,"best_rank_selected_count",best)?;
    count(report,"best_rank_snak_projection_count",best)?;
    count(report,"eligible_item_count",eligible)?;
    count(report,"jmd_item_property_supported_count",supported)?;
    let consistent=report["best_rank_snak_clash_free"].as_bool().ok_or("missing clash result")?;
    count(report,"best_rank_projected_entailment_count",if consistent{best}else{0})?;
    require(report["snak_entailment_scope"]=="original-best-rank-projection-only","entailment scope")?;
    Ok(json!({"status":if consistent&&eligible==supported{"checked"}else{"held"},
        "property_count":claims.len(),"statement_count":originals.len(),"eligible_item_count":eligible,
        "supported_item_count":supported,"best_rank_clash_free":consistent,
        "independent_referee_paid":false,"article_alignment_paid":false,"world_truth_paid":false}))
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn exact_inventory_not_equal_count(){
        let row=json!({"id":"Q1$A","rank":"normal","mainsnak":{"datatype":"string","snaktype":"value","datavalue":{"type":"string","value":"a"}}});
        let raw=json!({"entities":{"Q1":{"id":"Q1","lastrevid":7,"claims":{"P1":[row.clone()]}}}});
        let report=json!({"schema":"jmd.all-original-properties.v1","qid":"Q1","entity_revision":7,"entity_sha256":"x",
          "properties":["P1"],"property_count":1,"recorded_statement_count":1,"checked_statement_count":1,
          "best_rank_selected_count":1,"best_rank_snak_projection_count":1,"best_rank_snak_clash_free":true,
          "best_rank_projected_entailment_count":1,"snak_entailment_scope":"original-best-rank-projection-only",
          "eligible_item_count":0,"jmd_item_property_supported_count":0,"article_alignment_paid":false,"world_truth_paid":false,
          "statements":[{"property":"P1","statement":row,"recorded_row_checked":true,"best_rank_selected":true,
          "item_target":null,"jmd_item_property_supported":false,"typed_value_semantics_paid":false,"article_alignment_paid":false,"world_truth_paid":false}]});
        assert_eq!(validate_report(&raw,&report,"Q1",7,"x").unwrap()["status"],"checked");
        let mut bad=report.clone();bad["statements"][0]["statement"]["mainsnak"]["datavalue"]["value"]=json!("b");
        assert!(validate_report(&raw,&bad,"Q1",7,"x").is_err());
        bad=report.clone();bad["world_truth_paid"]=json!(true);
        assert!(validate_report(&raw,&bad,"Q1",7,"x").is_err());
        assert!(validate_report(&raw,&report,"Q1",8,"x").is_err());
    }
}
