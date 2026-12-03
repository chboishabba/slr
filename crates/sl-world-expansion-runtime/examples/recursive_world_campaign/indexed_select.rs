//! Guarded indexed selector. No load_state, Campaign clone or whole graph
//! restoration. Caller supplies the original live residual inventory; this
//! receiver does not certify its completeness or pay proof coverage.
use super::*;
use sensiblaw_pg_source_store::{adopt_native_candidate_campaign,read_native_candidate_route_workset,
    read_native_candidate_campaign_neighbourhood,read_native_candidate_route_origins,read_native_candidate_adopted_residuals,inspect_consumer_formal_route_demands};

pub(super) fn run(root:&Path,a:&[String])->Res<()>{
    if a[1]=="pg-adopt"{
        if a.len()!=6||a[5]!="--commit"{return Err("pg-adopt CONSUMER CAMPAIGN MANIFEST_REF --commit".into());}
        let db=load_database_config(None)?;
        let original=fs::read(root.join("state.json"))?;
        return emit(adopt_native_candidate_campaign(&db,&a[2],&a[3],&a[4],&sha(&original))?);
    }
    if a.len()!=5||a[1]!="plan-indexed"||a[4]!="--commit"{
        return Err("plan-indexed CAMPAIGN ORIGINAL_RESIDUAL_JSON --commit".into());
    }
    let input=value(Path::new(&a[3]))?;
    let consumer=required(&input,"consumer_ref")?;
    let residuals:Vec<ProofResidual>=serde_json::from_value(input["residuals"].clone())?;
    if residuals.iter().any(|r|r.status!=sensiblaw_proof_search_loop::frontier::ResidualStatus::Open){
        return Err("only original open residual inputs admitted".into());}
    let mut frontier=ProofFrontier{consumer_ref:consumer.into(),frontier_ref:"recursive:recorded-frontier".into(),
        residuals,satisfied_payment_refs:vec![],contested_coordinate_refs:vec![],authority_blocked_refs:vec![],
        authority:"experimental_candidate_only"};
    let db=load_database_config(None)?;
    let campaign=&a[2];
    let mut archived:Vec<ProofResidual>=read_native_candidate_adopted_residuals(&db,consumer,campaign)?
        .into_iter().map(serde_json::from_value).collect::<Result<_,_>>()?;
    archived.sort_by(|a,b|a.residual_ref.cmp(&b.residual_ref));
    frontier.residuals.sort_by(|a,b|a.residual_ref.cmp(&b.residual_ref));
    if archived!=frontier.residuals{return Err("original residual inventory changed; native registered frontier update not yet admitted".into());}
    let w=read_native_candidate_route_workset(&db,consumer,campaign,10000)?;
    if w["unfinished_acquisition"]==true{return emit(json!({"held":"unfinished native acquisition","candidate_only":true}));}
    if w["truncated"]==true{return Err("minimum-depth workset truncated; selection held".into());}
    let bounds:Bounds=serde_json::from_value(w["bounds"].clone())?;
    let candidates=w["routes"].as_array().ok_or("invalid native workset")?.iter().map(|r|
        Ok((required(r,"route")?.to_owned(),usize::try_from(r["depth"].as_u64().ok_or("invalid depth")?)?)))
        .collect::<Res<Vec<_>>>()?;
    if candidates.is_empty(){return emit(json!({"stop":true,"candidate_only":true,"proof_closure_paid":false}));}
    let seq=w["sequence"].as_i64().ok_or("missing checkpoint sequence")?;
    let epoch=w["route_epoch"].as_i64().ok_or("missing route epoch")?;
    let head=required(&w,"head_ref")?;
    let seeds=candidates.iter().map(|(r,_)|Node{kind:NodeKind::Article,reference:r.clone()}.coordinate()).collect::<Vec<_>>();
    // For each candidate target, every <=h anchor path is contained in its
    // undirected h-neighbourhood. Union over all minimum-depth targets.
    // At h=0 a target may itself be an existing anchor; fetch incident
    // edges with h=1 solely to recover exact existence, then rank at h=0.
    let neighbourhood=read_native_candidate_campaign_neighbourhood(&db,consumer,campaign,seq,head,
        &seeds,bounds.graph_hops.max(1),10000,10000)?;
    if neighbourhood["truncated"]==true{return Err("candidate neighbourhood truncated; selection held".into());}
    let associations:Vec<Association>=serde_json::from_value(neighbourhood["associations"].clone())?;
    let graph=GapWorldGraph::from_associations(associations).map_err(|e|format!("{e:?}"))?;
    let pairs=frontier.residuals.iter().map(|r|(r.residual_ref.clone(),r.proposition_ref.clone())).collect::<Vec<_>>();
    let formal=inspect_consumer_formal_route_demands(&db,consumer,&pairs)?;
    let (residuals,_)=bind_original_event_dependencies(&frontier.residuals,&graph,consumer,&formal).map_err(|e|format!("{e:?}"))?;
    frontier.residuals=residuals;
    // All supplied candidates are unattempted. Original already-read set
    // only excludes targets, not intermediate BFS nodes.
    let selection=Campaign::rank_candidates(bounds,&frontier,&graph,&BTreeSet::new(),candidates)?
        .ok_or("missing minimum-depth selection")?;
    let raw=read_native_candidate_route_origins(&db,consumer,campaign,&selection.route,epoch,seq,head)?;
    let origins:BTreeSet<Origin>=raw.into_iter().map(serde_json::from_value).collect::<Result<_,_>>()?;
    let receipt=json!({"schema":"slr.recursive-route-selection.v2","consumer_ref":consumer,
        "bounds":bounds,"selection":selection,"origin_witnesses":origins,"native_route_epoch":epoch,
        "candidate_only":true,"proof_payment_created":false});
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
