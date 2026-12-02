//! Embodied reasoning ingress to the existing native proof frontier.
//! Candidate requests only: no new semantic parser or proof authority.
//! Golden: Agda EmbodiedProofSideStreamExact, ConsumerFamilyRefinementKernelExact.
use sensiblaw_proof_search_loop::frontier::{ProofResidual, ResidualStatus, ProofFrontier};
use sensiblaw_proof_search_loop::world_observation::WorldObservation;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::io::{self, Read};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Gap {
    residual_ref: String,
    proposition_ref: String,
    producer_class_ref: String,
    dependency_refs: Vec<String>,
    salience: u64,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    schema: String,
    consumer_ref: String,
    frontier_ref: String,
    world_revision: String,
    action_ref: String,
    gaps: Vec<Gap>,
    observations: Vec<WorldObservation>,
}
#[derive(Serialize)]
struct Response {
    schema: &'static str,
    consumer_ref: String,
    frontier_ref: String,
    world_revision: String,
    action_ref: String,
    residuals: Vec<ProofResidual>,
    observations: Vec<WorldObservation>,
    open_count: usize,
    candidate_only: bool,
    creates_semantic_authority: bool,
    action_authorized: bool,
}
fn route(r: Request) -> Result<Response, &'static str> {
    if r.schema != "dashi.embodied.proof-request.v1" ||
        [&r.consumer_ref,&r.frontier_ref,&r.world_revision,&r.action_ref]
        .iter().any(|s| s.trim().is_empty()) { return Err("invalid request"); }
    let mut seen = BTreeSet::new();
    let mut residuals = Vec::new();
    for g in r.gaps {
        if [&g.residual_ref,&g.proposition_ref,&g.producer_class_ref].iter().any(|s|s.trim().is_empty())
            || g.dependency_refs.iter().any(|s|s.trim().is_empty())
            || !seen.insert(g.residual_ref.clone()) { return Err("invalid gap"); }
        let mut deps=g.dependency_refs;
        deps.extend([r.world_revision.clone(),r.action_ref.clone()]);
        deps.sort();deps.dedup();
        residuals.push(ProofResidual {
            residual_ref:g.residual_ref, proposition_ref:g.proposition_ref,
            producer_class_ref:g.producer_class_ref, jurisdiction_ref:None,
            authority_requirement_ref:None, salience:g.salience,
            dependency_refs:deps,status:ResidualStatus::Open,
        });
    }
    for o in &r.observations { o.validate().map_err(|_|"invalid observation")?; }
    let frontier=ProofFrontier {consumer_ref:r.consumer_ref.clone(),frontier_ref:r.frontier_ref.clone(),
        residuals,satisfied_payment_refs:vec![],contested_coordinate_refs:vec![],
        authority_blocked_refs:vec![],authority:"experimental_candidate_only"};
    let open_count=frontier.open_residuals().count();
    Ok(Response {schema:"dashi.embodied.proof-frontier.v1",consumer_ref:r.consumer_ref,
        frontier_ref:r.frontier_ref,world_revision:r.world_revision,action_ref:r.action_ref,
        residuals:frontier.residuals,observations:r.observations,open_count,
        candidate_only:true,creates_semantic_authority:false,action_authorized:false})
}
fn main() -> Result<(),Box<dyn std::error::Error>> {
    let mut input=String::new();io::stdin().read_to_string(&mut input)?;
    let r:Request=serde_json::from_str(&input)?;
    let out=route(r).map_err(|s|io::Error::new(io::ErrorKind::InvalidData,s))?;
    println!("{}",serde_json::to_string(&out)?);Ok(())
}
#[cfg(test)]
mod tests {
 use super::*;
 #[test]
 fn request_stays_open() {
  let r:Request=serde_json::from_value(serde_json::json!({
   "schema":"dashi.embodied.proof-request.v1","consumer_ref":"fly","frontier_ref":"f",
   "world_revision":"w1","action_ref":"a1","observations":[],
   "gaps":[{"residual_ref":"g","proposition_ref":"reachable","producer_class_ref":"producer:world",
   "dependency_refs":[],"salience":1}]
  })).unwrap();
  let out=route(r).unwrap();
  assert_eq!(out.open_count,1);assert!(!out.action_authorized);
  assert_eq!(out.residuals[0].status,ResidualStatus::Open);
  assert!(out.residuals[0].dependency_refs.contains(&"w1".into()));
 }
}
