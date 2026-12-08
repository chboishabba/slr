//! Guarded indexed selector. No load_state, Campaign clone or whole graph
//! restoration. Caller supplies the original live residual inventory; this
//! receiver does not certify its completeness or pay proof coverage.
use super::*;
use sensiblaw_pg_source_store::adopt_native_candidate_campaign;

pub(super) fn run(root:&Path,a:&[String])->Res<()>{
    if a[1]=="pg-adopt"{
        if a.len()!=6||a[5]!="--commit"{return Err("pg-adopt CONSUMER CAMPAIGN MANIFEST_REF --commit".into());}
        let db=load_database_config(None)?;
        let original=fs::read(root.join("state.json"))?;
        return emit(adopt_native_candidate_campaign(&db,&a[2],&a[3],&a[4],&sha(&original))?);
    }
    if a.len()!=5||!matches!(a[1].as_str(),"plan-indexed"|"plan-indexed-pg")||a[4]!="--commit"{
        return Err("plan-indexed-pg CONSUMER CAMPAIGN --commit | plan-indexed CAMPAIGN ORIGINAL_RESIDUAL_JSON --commit (historical comparator)".into());
    }
    let db=load_database_config(None)?;
    let (consumer,campaign,residuals):(String,String,Vec<ProofResidual>)=if a[1]=="plan-indexed-pg"{
        let rows=sensiblaw_pg_source_store::read_native_candidate_adopted_residuals(&db,&a[2],&a[3])?;
        (a[2].clone(),a[3].clone(),rows.into_iter().map(serde_json::from_value).collect::<Result<_,_>>()?)
    }else{
        let input=value(Path::new(&a[3]))?;
        (required(&input,"consumer_ref")?.to_owned(),a[2].clone(),serde_json::from_value(input["residuals"].clone())?)
    };
    let consumer=consumer.as_str();let campaign=campaign.as_str();
    let (receipt,seq,head)=match select_indexed_article_route(&db,consumer,campaign,residuals)?{
        IndexedArticlePlan::Held=>return emit(json!({"held":"unfinished native acquisition","candidate_only":true})),
        IndexedArticlePlan::Exhausted=>return emit(json!({"stop":true,"candidate_only":true,"proof_closure_paid":false})),
        IndexedArticlePlan::Selected{receipt,sequence,head_ref}=>(receipt,sequence,head_ref),
    };
    let bytes=serde_json::to_vec(&receipt)?;let selection_ref=sha(&bytes);
    let dir=root.join("route-selections");fs::create_dir_all(&dir)?;
    let path=dir.join(format!("{selection_ref}.json"));
    if path.exists(){if fs::read(&path)?!=bytes{return Err("selection digest collision".into());}}
    else{write_atomic(&path,&bytes)?;}
    let pin=json!({"schema":"slr.native-candidate-acquisition-pin.v1","consumer_ref":consumer,
        "campaign_ref":campaign,"expected_sequence":seq,"expected_head_ref":head,"selection_ref":selection_ref});
    let dir=root.join("acquisition-pins");fs::create_dir_all(&dir)?;
    let bytes=serde_json::to_vec(&pin)?;let path=dir.join(format!("{}.json",sha(&bytes)));
    if !path.exists(){write_atomic(&path,&bytes)?;}
    emit(json!({"pin":path,"selection":receipt,"provider_called":false,"candidate_only":true,
        "neighbourhood_complete_for_target_ranking":true,"full_formal_frontier_coverage_paid":false,
        "actual_examined_rows_measured":false}))
}
