//! Compose existing REL and INV owners across a bounded family of original
//! source observations. This is a native candidate read/repair work surface,
//! not another ontology, truth authority, or a proof of all-live sufficiency.
use std::collections::{BTreeMap,BTreeSet};
use sensiblaw_core::balanced_ternary::Trit;
use serde::{Serialize,Deserialize};
use sensiblaw_core::review_workstation::{ReviewItemKind,ReviewItem,ReviewStatus,ReviewAction};
use crate::review_workstation_store::{install_review_workstation_on_client,persist_review_projection_on_tx,load_review_item_with_client,canonical_review_item_for_persistence,same_review_projection_shape,ReviewWorkstationStoreError};
use sha2::{Digest,Sha256};
use thiserror::Error;
use postgres::{Client,GenericClient,NoTls};
use crate::workbench_projection::acceptance_control_store::load_relational_selection_on_client;
use crate::workbench_projection::persisted_relational_observation::{relational_observations_from_checked_batch_on_client,relational_observation_from_persisted_wikidata_on_client};
use crate::relational_interlingua_store::{RelationalSourceDigests,persist_relational_comparison_on_client,load_relational_comparison_on_client};
use crate::investigation_acquisition_store::{ensure_acquisition_obligation_on_client,load_acquisition_lifecycle_on_client,load_acquisition_queue_rows,AcquisitionLifecycle};
use crate::{
    AcceptanceObservationKind, AcceptanceObservationSelector, DatabaseConfig,
    RelationalObservation, RelationalConsumer, Polarity, ComparisonResidual,
    RelationalComparison, compare_relational_observations_strict, RelationalComparisonError,
    DurableRelationalComparison, DurableRelationalError, RELATIONAL_COMPARISON_SQL,
    STRICT_RELATIONAL_INTERLINGUA_SCHEMA,
    PersistedWikidataObservationRequest, PersistedRelationalObservationError,
    AcceptanceControlStoreError, AcquisitionObligation, InvestigationAcquisitionError,
    InvestigationStoreError, DurableAcquisitionQueue, obligation_from_residual,
    INVESTIGATION_ACQUISITION_SQL,
    SelectiveReopeningReceipt, selective_reopening,
};

#[derive(Debug, Error)]
pub enum RelationalFamilyError {
    #[error("family requires 2–10 distinct selectors, observations and source revisions")]
    InvalidFamily,
    #[error("typed selector missing a required coordinate")]
    InvalidSelector,
    #[error("explicit access constraint reference required; no acquisition authority inferred")]
    MissingAccessConstraint,
    #[error("existing durable result or acquisition obligation differs from current scope")]
    ChangedReplay,
    #[error(transparent)] Selection(#[from] AcceptanceControlStoreError),
    #[error(transparent)] Observation(#[from] PersistedRelationalObservationError),
    #[error(transparent)] Comparison(#[from] RelationalComparisonError),
    #[error(transparent)] Store(#[from] DurableRelationalError),
    #[error(transparent)] Investigation(#[from] InvestigationAcquisitionError),
    #[error(transparent)] InvestigationStore(#[from] InvestigationStoreError),
    #[error(transparent)] Pg(#[from] postgres::Error),
    #[error(transparent)] Review(#[from] ReviewWorkstationStoreError),
    #[error(transparent)] Encoding(#[from] serde_json::Error),
    #[error(transparent)]
    FormalProof(#[from] sensiblaw_formal_proof_bridge::FormalProofBridgeError),
    #[error("independent reciprocal query proof is not bound to the current source pair, query and answer")]
    ReciprocalProofBinding,
    #[error("operator scope and consumer PostgreSQL role membership required")]
    OperatorScopeRequired,
    #[error("new publication or payment requires an expected guarded frontier")]
    GuardRequired,
    #[error("family or revision transition not found")]
    MissingFamily,
    #[error("revision transition requires the current exact S29 candidate review to be accepted")]
    ReviewRequired,
    #[error("acquired-source reentry binding is missing, foreign, stale or not reviewable")]
    AcquisitionReentryBinding,
    #[error(transparent)] Governance(#[from] crate::GovernanceStoreError),
    #[error("family already superseded or replacement does not preserve all unaffected selections")]
    InvalidTransition,
}

/// Classify the ordered SOURCE polarity pair, not truth or a reviewed ternary
/// warrant. All 9 states survive; (0,0) is not negative agreement.
#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize)]
#[serde(rename_all="snake_case")]
pub enum SourcePolarityClass {
    AgreeNegative, LeftNegativeRightUnknown, NegativeToPositive,
    LeftUnknownRightNegative, BothUnknown, LeftUnknownRightPositive,
    PositiveToNegative, LeftPositiveRightUnknown, AgreePositive,
}
pub fn classify_source_polarity(left:Polarity,right:Polarity)->SourcePolarityClass {
    use Polarity::*;
    use SourcePolarityClass::*;
    match (left,right) {
        (Counters,Counters)=>AgreeNegative,
        (Counters,Undetermined)=>LeftNegativeRightUnknown,
        (Counters,Supports)=>NegativeToPositive,
        (Undetermined,Counters)=>LeftUnknownRightNegative,
        (Undetermined,Undetermined)=>BothUnknown,
        (Undetermined,Supports)=>LeftUnknownRightPositive,
        (Supports,Counters)=>PositiveToNegative,
        (Supports,Undetermined)=>LeftPositiveRightUnknown,
        (Supports,Supports)=>AgreePositive,
    }
}
pub fn source_polarity_pair(class:SourcePolarityClass)->(Polarity,Polarity){
    use Polarity::*;
    use SourcePolarityClass::*;
    match class {
        AgreeNegative=>(Counters,Counters),
        LeftNegativeRightUnknown=>(Counters,Undetermined),
        NegativeToPositive=>(Counters,Supports),
        LeftUnknownRightNegative=>(Undetermined,Counters),
        BothUnknown=>(Undetermined,Undetermined),
        LeftUnknownRightPositive=>(Undetermined,Supports),
        PositiveToNegative=>(Supports,Counters),
        LeftPositiveRightUnknown=>(Supports,Undetermined),
        AgreePositive=>(Supports,Supports),
    }
}

#[derive(Debug,Clone,PartialEq,Eq,Serialize)]
pub struct SelectedRelationalSource {
    pub selector_ref:String,
    pub observation:RelationalObservation,
}
#[derive(Debug,Clone,PartialEq,Eq,Serialize)]
pub struct DirectionalRelationalComparison {
    pub left_selector_ref:String,
    pub right_selector_ref:String,
    pub source_polarity_class:SourcePolarityClass,
    /// Missing required context on both sides is not parity merely because
    /// the legacy comparison treats equal optional values as equal shape.
    pub unobserved_required_context_axes:Vec<String>,
    pub comparison:RelationalComparison,
}
#[derive(Debug,Clone,PartialEq,Eq,Serialize)]
pub struct FamilyAcquisitionDemand {
    pub obligation:AcquisitionObligation,
    /// One existing acquisition key may own several exact residuals. Never
    /// reduce those to one arbitrary representative coordinate.
    pub exact_residuals:Vec<ComparisonResidual>,
}
#[derive(Debug,Clone,PartialEq,Eq,Serialize)]
pub struct RelationalFamilyProjection {
    pub schema:&'static str,
    pub consumer_ref:String,
    pub sources:Vec<SelectedRelationalSource>,
    pub directed_comparisons:Vec<DirectionalRelationalComparison>,
    pub acquisition_demands:Vec<FamilyAcquisitionDemand>,
    pub potential_reopening_by_source:Vec<SelectiveReopeningReceipt>,
    /// The common part of the exact OBSERVED coordinate inventory, not a
    /// cross-language or world-semantic equivalence certificate.
    pub observed_coordinate_meet:Vec<ObservedCoordinateFibre>,
    pub declared_transport_meet:DeclaredTransportMeet,
    pub source_sign_ledger:Vec<SourceSignEntry>,
    pub synthesis_candidates:Vec<FamilySynthesisColumn>,
    pub candidate_only:bool,
    pub all_live_reading_coverage_paid:bool,
    pub formal_consumer_equivalence_paid:bool,
    pub source_independence_paid:bool,
    pub creates_edit_authority:bool,
}
#[derive(Debug,Clone,PartialEq,Eq,Serialize)]
pub struct PersistedRelationalFamily {
    pub family_ref:String,
    pub superseded_by:Option<String>,
    /// A prepared child is not a published replacement.
    pub prepared_revision_refs:Vec<String>,
    pub published_parent_transition_refs:Vec<String>,
    pub projection:RelationalFamilyProjection,
    pub durable_comparisons:Vec<DurableRelationalComparison>,
    pub durable_acquisition_queues:Vec<DurableAcquisitionQueue>,
    pub residual_review_items:Vec<FamilyReviewProjection>,
    pub acquisition_lifecycles:Vec<AcquisitionLifecycle>,
    /// Existing queues are reloaded; no fabricated routes or access grants.
    pub creates_access_authority:bool,
    pub applies_external_edit:bool,
}

/// Typed native observable: exact equality only, never string-based entity
/// resolution. The source observation itself remains the inverse carrier.
#[derive(Debug,Clone,PartialEq,Eq,PartialOrd,Ord,Serialize,Deserialize)]
pub struct ObservedCoordinate {
    pub axis:String,
    pub slot:String,
    pub occurrence:u32,
    pub value_ref:String,
}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
pub struct ObservedCoordinateFibre {
    pub coordinate:ObservedCoordinate,
    pub present_in:Vec<String>,
    pub not_recorded_in:Vec<String>,
}
fn observed_coordinates(o:&RelationalObservation)->BTreeSet<ObservedCoordinate>{
    let mut out=BTreeSet::new();
    let mut put=|axis:&str,slot:&str,occurrence:u32,value:&str|{
        if !value.trim().is_empty(){out.insert(ObservedCoordinate{
            axis:axis.into(),slot:slot.into(),occurrence,value_ref:value.into(),
        });}
    };
    put("predicate","predicate",0,&o.predicate_candidate_ref);
    for role in &o.role_bindings{
        put("role",&role.role_ref,role.occurrence,&role.filler_candidate_ref);
    }
    for typ in &o.role_type_hypotheses{
        put("role_type",&typ.role_ref,typ.occurrence,&typ.candidate_type_ref);
    }
    for typ in &o.candidate_type_refs{put("candidate_type","type",0,typ);}
    let c=&o.context;
    for (slot,value) in [("scope",&c.scope_ref),("time",&c.time_ref),
        ("modality",&c.modality_ref),("quantifier",&c.quantifier_ref),
        ("attribution",&c.attribution_ref),("ontology",&c.ontology_ref),
        ("language",&c.language_ref)]{
        if let Some(value)=value{put("context",slot,0,value);}
    }
    out
}

/// A lossless incidence transpose of the selected observations, indexed by
/// their immutable selector refs. A common coordinate is present in every
/// selected row; absent means not recorded, NEVER semantic refutation.
/// This is the finite source-observer specialization of
/// ConsumerDescentMinimalObserverExact, not a live semantic enumerator.
pub fn observed_family_meet(sources:&[SelectedRelationalSource])->Vec<ObservedCoordinateFibre>{
    // The public historical helper accepted repeated selector labels as
    // set union. Preserve that ABI while the production family constructor
    // independently refuses duplicate selectors.
    let mut rows=BTreeMap::<String,BTreeSet<ObservedCoordinate>>::new();
    for s in sources{
        rows.entry(s.selector_ref.clone()).or_default().extend(observed_coordinates(&s.observation));
    }
    let incidence=sensiblaw_core::shared_incidence::SharedIncidence::from_rows(rows)
        .expect("BTreeMap guarantees unique owner keys");
    incidence.coordinates().iter().map(|(coordinate,owners)|ObservedCoordinateFibre{
        coordinate:coordinate.clone(),present_in:owners.iter().cloned().collect(),
        not_recorded_in:incidence.owners().difference(owners).cloned().collect(),
    }).collect()
}

/// Actual finite bidirectional coordinate transport under the existing
/// consumer's explicitly declared alignments. No inferred transitive
/// closure, source identity, lexical equivalence or semantic authority.
/// Distinct source coordinates are retained even when transport matches.
#[derive(Debug,Clone,PartialEq,Eq,Serialize)]
pub struct TransportCoordinateMember{
    pub selector_ref:String,
    pub source_revision_ref:String,
    pub coordinate:ObservedCoordinate,
}
#[derive(Debug,Clone,PartialEq,Eq,Serialize)]
pub struct TransportCoordinateMatch{
    pub from_selector_ref:String,
    pub to_selector_ref:String,
    pub from:ObservedCoordinate,
    pub to:ObservedCoordinate,
    pub witness_refs:Vec<String>,
    pub licence_refs:Vec<String>,
}
#[derive(Debug,Clone,PartialEq,Eq,Serialize)]
pub struct TransportCoordinateRow{
    pub anchor_coordinate:ObservedCoordinate,
    pub members:Vec<TransportCoordinateMember>,
    pub matches:Vec<TransportCoordinateMatch>,
    pub held_selector_refs:Vec<String>,
    pub holds:Vec<String>,
    pub complete_declared_coordinate_transport:bool,
}
#[derive(Debug,Clone,PartialEq,Eq,Serialize)]
pub struct DeclaredTransportMeet{
    pub anchor_selector_ref:String,
    pub consumer_ref:String,
    pub rows:Vec<TransportCoordinateRow>,
    pub required_context_and_pair_debt_refs:Vec<String>,
    pub candidate_only:bool,
    pub formal_preservation_paid:bool,
}
fn shared_content_digest(a:&RelationalObservation,b:&RelationalObservation)->bool{
    let left=a.provenance_refs.iter().filter(|r|r.starts_with("sha256:")).collect::<BTreeSet<_>>();
    let right=b.provenance_refs.iter().filter(|r|r.starts_with("sha256:")).collect::<BTreeSet<_>>();
    !left.is_disjoint(&right)
}
fn native_coordinate_key(value:&str)->Option<&str>{
    let (_,tail)=value.split_once("candidate-pnf-db:")?;
    let (_,tail)=tail.rsplit_once(":sentence:")?;
    Some(tail)
}
fn coordinate_value_matches(left:&str,right:&str,source_coordinate_bridge:bool)->bool{
    left==right || (source_coordinate_bridge
        && native_coordinate_key(left).is_some()
        && native_coordinate_key(left)==native_coordinate_key(right))
}
fn coordinate_match(a:&ObservedCoordinate,b:&ObservedCoordinate,c:&RelationalConsumer,
    source_coordinate_bridge:bool)
    ->Option<(Vec<String>,Vec<String>)>{
    use crate::relational_interlingua::alignment;
    if a.axis!=b.axis||a.occurrence!=b.occurrence{return None;}
    let mut witnesses=BTreeSet::new();
    let mut licences=BTreeSet::new();
    let mut match_ref=|x:&str,y:&str,list:&[crate::LicensedAlignment]|{
        if coordinate_value_matches(x,y,source_coordinate_bridge){return true;}
        let Some(forward)=alignment(x,y,c,list) else{return false};
        let Some(reverse)=alignment(y,x,c,list) else{return false};
        for w in [forward,reverse]{
            witnesses.insert(w.witness_ref.clone());licences.insert(w.licence_ref.clone());
        }
        true
    };
    let matched=match a.axis.as_str(){
        "predicate"=>a.slot==b.slot&&match_ref(&a.value_ref,&b.value_ref,&c.predicate_alignments),
        "role"=>match_ref(&a.slot,&b.slot,&c.role_alignments)
            &&match_ref(&a.value_ref,&b.value_ref,&c.filler_alignments),
        "role_type"=>match_ref(&a.slot,&b.slot,&c.role_alignments)
            &&match_ref(&a.value_ref,&b.value_ref,&c.type_alignments),
        "candidate_type"=>a.slot==b.slot&&match_ref(&a.value_ref,&b.value_ref,&c.type_alignments),
        "context"=>a==b,
        _=>false,
    };
    matched.then(||(witnesses.into_iter().collect(),licences.into_iter().collect()))
}
/// The first selector in stable lexical order is a chart only, not a
/// preferred source. For every anchor coordinate require one forward and
/// inverse match in each source, then check every cross-source pair
/// directly. Thus a path A↔B↔C cannot manufacture A↔C, and a many-to-one
/// alias cannot silently erase a coordinate. Failed rows remain inspectable.
fn declared_transport_meet(sources:&[SelectedRelationalSource],consumer:&RelationalConsumer,
    comparisons:&[DirectionalRelationalComparison])->DeclaredTransportMeet{
    let mut charts=sources.iter().map(|s|(s,observed_coordinates(&s.observation))).collect::<Vec<_>>();
    charts.sort_by(|a,b|a.0.selector_ref.cmp(&b.0.selector_ref));
    let (anchor,coordinates)=&charts[0];
    let mut rows=Vec::new();
    for coordinate in coordinates{
        let mut members=Vec::new();
        let mut held=BTreeSet::new();
        let mut holds=BTreeSet::new();
        for (source,source_coords) in &charts{
            let source_coordinate_bridge=shared_content_digest(&anchor.observation,&source.observation);
            let matching=source_coords.iter().filter(|candidate|coordinate_match(coordinate,candidate,consumer,source_coordinate_bridge).is_some())
                .collect::<Vec<_>>();
            let [candidate]=matching.as_slice() else{
                held.insert(source.selector_ref.clone());
                holds.insert(if matching.is_empty(){"missing_bidirectional_coordinate"}else{"ambiguous_bidirectional_coordinate"}.to_owned());
                continue;
            };
            if coordinates.iter().filter(|a|coordinate_match(a,candidate,consumer,source_coordinate_bridge).is_some()).count()!=1{
                held.insert(source.selector_ref.clone());holds.insert("noninjective_inverse".into());continue;
            }
            members.push(TransportCoordinateMember{selector_ref:source.selector_ref.clone(),
                source_revision_ref:source.observation.source_revision_ref.clone(),coordinate:(**candidate).clone()});
        }
        let mut matches=Vec::new();
        for a in &members{
            for b in &members{
                if a.selector_ref==b.selector_ref{continue;}
                let source_a=&sources.iter().find(|s|s.selector_ref==a.selector_ref).expect("member selector").observation;
                let source_b=&sources.iter().find(|s|s.selector_ref==b.selector_ref).expect("member selector").observation;
                if let Some((witness_refs,licence_refs))=coordinate_match(&a.coordinate,&b.coordinate,consumer,shared_content_digest(source_a,source_b)){
                    matches.push(TransportCoordinateMatch{from_selector_ref:a.selector_ref.clone(),
                        to_selector_ref:b.selector_ref.clone(),from:a.coordinate.clone(),to:b.coordinate.clone(),
                        witness_refs,licence_refs});
                }else{
                    held.insert(a.selector_ref.clone());held.insert(b.selector_ref.clone());
                    holds.insert("missing_direct_cross_chart_transport".into());
                }
            }
        }
        let complete=held.is_empty()&&members.len()==sources.len()
            &&matches.len()==sources.len()*(sources.len()-1);
        rows.push(TransportCoordinateRow{anchor_coordinate:coordinate.clone(),members,matches,
            held_selector_refs:held.into_iter().collect(),holds:holds.into_iter().collect(),
            complete_declared_coordinate_transport:complete});
    }
    let required_context_and_pair_debt_refs=comparisons.iter()
        .flat_map(|pair|pair.comparison.residuals.iter().map(move |r|
            format!("{}:{}",pair.comparison.comparison_ref,r.obligation_ref)))
        .collect::<BTreeSet<_>>().into_iter().collect();
    DeclaredTransportMeet{anchor_selector_ref:anchor.selector_ref.clone(),consumer_ref:consumer.consumer_ref.clone(),
        rows,required_context_and_pair_debt_refs,candidate_only:true,formal_preservation_paid:false}
}

#[derive(Debug,Clone,PartialEq,Eq,Serialize)]
pub struct SourceSignEntry{
    pub selector_ref:String,
    pub observation_ref:String,
    pub source_revision_ref:String,
    pub polarity:Polarity,
}
/// Existing Agda TernaryComparisonSynthesisExact has three possible
/// synthesis choices for each ordered pair. Here choices are only indices
/// of a future candidate (not signed proof, verdict, or inferred Z).
#[derive(Debug,Clone,PartialEq,Eq,Serialize)]
pub struct FamilySynthesisColumn{
    pub comparison_ref:String,
    pub left_selector_ref:String,
    pub right_selector_ref:String,
    pub source_polarity_class:SourcePolarityClass,
    pub possible_synthesis_signs:[i8;3],
    pub selected_synthesis_sign:Option<i8>,
    pub requires_independent_interaction_witness:bool,
}

#[derive(Debug,Clone,PartialEq,Eq,Serialize)]
pub struct FamilyReviewProjection{
    pub review_item_ref:String,
    pub obligation_ref:String,
    pub comparison_ref:String,
    pub current_status:String,
    pub exact_residuals:Vec<ComparisonResidual>,
    pub source_revision_refs:Vec<String>,
    pub consumer_ref:String,
    pub candidate_only:bool,
}
fn review_status_tag(status:ReviewStatus)->&'static str{
    match status{
        ReviewStatus::Pending=>"pending",ReviewStatus::Accepted=>"accepted",
        ReviewStatus::Rejected=>"rejected",ReviewStatus::Abstained=>"abstained",
        ReviewStatus::Qualified=>"qualified",ReviewStatus::Superseded=>"superseded",
        ReviewStatus::NeedsEvidence=>"needs_evidence",
    }
}
fn residual_review_item(demand:&FamilyAcquisitionDemand,consumer:&str)->ReviewItem{
    let obligation=&demand.obligation;
    ReviewItem{
        review_item_ref:format!("review-item:{}",obligation.obligation_ref),
        semantic_ref:obligation.obligation_ref.clone(),
        item_kind:ReviewItemKind::ResearchAcquisition,
        reason:obligation.target_description.clone(),
        provenance_refs:vec![obligation.comparison_ref.clone(),obligation.residual_obligation_ref.clone()],
        source_refs:obligation.source_revision_refs.clone(),
        current_status:ReviewStatus::Pending,
        available_actions:vec![ReviewAction::Reject,ReviewAction::Abstain,
            ReviewAction::Qualify,ReviewAction::Supersede,ReviewAction::RequestEvidence,
            ReviewAction::OpenSource,ReviewAction::FollowAuthority],
        affected_consumer_refs:vec![consumer.into()],
        candidate_only:true,creates_semantic_authority:false,
        applicability_promoted:false,claim_truth_promoted:false,
    }
}

fn checked_observation(client:&mut impl GenericClient,s:&AcceptanceObservationSelector)
    ->Result<RelationalObservation,RelationalFamilyError>{
    let required=|x:&Option<String>|x.clone().ok_or(RelationalFamilyError::InvalidSelector);
    match s.kind {
        AcceptanceObservationKind::CandidatePnf=>{
            let selected=required(&s.selected_predicate_candidate_ref)?;
            let batch=relational_observations_from_checked_batch_on_client(client,
                &required(&s.batch_ref)?,s.source_family.ok_or(RelationalFamilyError::InvalidSelector)?,
                &s.context,&s.provenance_refs)?;
            // A caller's unrelated digest is not the canonical source digest.
            // Keep the legacy receipt shape, but fail closed rather than
            // allowing injected raw digests to enable same-content transport.
            if s.provenance_refs.iter().any(|r|r.starts_with("sha256:")&&r!=&batch.source_content_digest_ref){
                return Err(RelationalFamilyError::InvalidSelector);
            }
            batch.observations.into_iter().find(|o|o.predicate_candidate_ref==selected)
                .ok_or(RelationalFamilyError::InvalidSelector)
        },
        AcceptanceObservationKind::WikidataNative=>Ok(relational_observation_from_persisted_wikidata_on_client(
            client,&PersistedWikidataObservationRequest{
                diagnostic_ref:required(&s.diagnostic_ref)?,
                native_statement_ref:required(&s.native_statement_ref)?,
                observation_ref:s.observation_ref.clone(),
                context:s.context.clone(),provenance_refs:s.provenance_refs.clone(),
            })?),
    }
}
fn unobserved_context(a:&RelationalObservation,b:&RelationalObservation,c:&RelationalConsumer)->Vec<String>{
    let a=&a.context;let b=&b.context;
    [
        ("scope",c.compare_scope,&a.scope_ref,&b.scope_ref),
        ("time",c.compare_time,&a.time_ref,&b.time_ref),
        ("modality",c.compare_modality,&a.modality_ref,&b.modality_ref),
        ("quantifier",c.compare_quantifier,&a.quantifier_ref,&b.quantifier_ref),
        ("attribution",c.compare_attribution,&a.attribution_ref,&b.attribution_ref),
        ("ontology",c.compare_ontology,&a.ontology_ref,&b.ontology_ref),
        ("language",c.compare_language,&a.language_ref,&b.language_ref),
    ].into_iter().filter(|(_,required,l,r)|*required &&
        (l.as_deref().is_none_or(|v|v.trim().is_empty())
        ||r.as_deref().is_none_or(|v|v.trim().is_empty())))
        .map(|(axis,_,_,_)|axis.to_owned()).collect()
}

pub fn project_relational_family(
    sources:&[SelectedRelationalSource],consumer:&RelationalConsumer,access_constraint_ref:&str,
)->Result<RelationalFamilyProjection,RelationalFamilyError>{
    if !(2..=10).contains(&sources.len())
        ||sources.iter().any(|s|s.selector_ref.trim().is_empty())
        ||sources.iter().map(|s|&s.selector_ref).collect::<BTreeSet<_>>().len()!=sources.len()
        ||sources.iter().map(|s|&s.observation.observation_ref).collect::<BTreeSet<_>>().len()!=sources.len()
        ||sources.iter().map(|s|&s.observation.source_revision_ref).collect::<BTreeSet<_>>().len()!=sources.len()
    {return Err(RelationalFamilyError::InvalidFamily);}
    if access_constraint_ref.trim().is_empty(){return Err(RelationalFamilyError::MissingAccessConstraint);}
    let mut directed_comparisons=Vec::with_capacity(sources.len()*(sources.len()-1));
    let mut acquisition_demands=Vec::new();
    let mut edges=Vec::new();
    let mut universe=BTreeSet::new();
    for (i,left) in sources.iter().enumerate(){
        for (j,right) in sources.iter().enumerate(){
            if i==j{continue;}
            let l=&left.observation;let r=&right.observation;
            // Directional licences are not reversed by swapping a label.
            // Evaluate both directions through the existing comparison owner.
            let comparison=compare_relational_observations_strict(l,r,consumer)?;
            for rev in [&l.source_revision_ref,&r.source_revision_ref]{
                edges.push((rev.clone(),comparison.comparison_ref.clone()));
            }
            universe.insert(comparison.comparison_ref.clone());
            let mut groups=BTreeMap::<String,Vec<ComparisonResidual>>::new();
            for residual in &comparison.residuals{
                groups.entry(residual.obligation_ref.clone()).or_default().push(residual.clone());
            }
            for (key,exact_residuals) in groups{
                let obligation=obligation_from_residual(&comparison,&exact_residuals[0],
                    vec![l.source_revision_ref.clone(),r.source_revision_ref.clone()],
                    &format!("Resolve consumer obligation {key} at its retained source coordinates"),
                    access_constraint_ref,vec![consumer.consumer_ref.clone()])?;
                edges.push((comparison.comparison_ref.clone(),obligation.obligation_ref.clone()));
                universe.insert(obligation.obligation_ref.clone());
                acquisition_demands.push(FamilyAcquisitionDemand{obligation,exact_residuals});
            }
            directed_comparisons.push(DirectionalRelationalComparison{
                left_selector_ref:left.selector_ref.clone(),right_selector_ref:right.selector_ref.clone(),
                source_polarity_class:classify_source_polarity(l.polarity,r.polarity),
                unobserved_required_context_axes:unobserved_context(l,r,consumer),
                comparison,
            });
        }
    }
    let universe=universe.into_iter().collect::<Vec<_>>();
    let mut potential_reopening_by_source=Vec::new();
    // This is a derived cone over this family only, not an actual database
    // retraction, and does not supersede the existing dependency owner.
    let mut graph_keys=directed_comparisons.iter().map(|p|p.comparison.comparison_ref.as_str()).collect::<Vec<_>>();
    graph_keys.sort_unstable();
    // Every key is a content digest of its full directional contract.
    let graph_ref=format!("relational-family:sha256:{:x}",Sha256::digest(graph_keys.join("|").as_bytes()));
    for source in sources{
        potential_reopening_by_source.push(selective_reopening(
            &source.observation.source_revision_ref,&graph_ref,&edges,&universe)?);
    }
    let observed_coordinate_meet=observed_family_meet(sources);
    let declared_transport_meet=declared_transport_meet(sources,consumer,&directed_comparisons);
    let source_sign_ledger=sources.iter().map(|s|SourceSignEntry{
        selector_ref:s.selector_ref.clone(),observation_ref:s.observation.observation_ref.clone(),
        source_revision_ref:s.observation.source_revision_ref.clone(),polarity:s.observation.polarity,
    }).collect();
    let synthesis_candidates=directed_comparisons.iter().map(|p|FamilySynthesisColumn{
        comparison_ref:p.comparison.comparison_ref.clone(),left_selector_ref:p.left_selector_ref.clone(),
        right_selector_ref:p.right_selector_ref.clone(),source_polarity_class:p.source_polarity_class,
        possible_synthesis_signs:[-1,0,1],selected_synthesis_sign:None,
        requires_independent_interaction_witness:true,
    }).collect();
    Ok(RelationalFamilyProjection{
        schema:"itir.relational-family.v2",consumer_ref:consumer.consumer_ref.clone(),
        sources:sources.to_vec(),directed_comparisons,acquisition_demands,
        potential_reopening_by_source,observed_coordinate_meet,declared_transport_meet,source_sign_ledger,synthesis_candidates,
        candidate_only:true,all_live_reading_coverage_paid:false,
        formal_consumer_equivalence_paid:false,source_independence_paid:false,creates_edit_authority:false,
    })
}

// These are lineage/index sidecars, not a second observation or proof store.
// Every source, comparison, obligation and review is read from its existing
// owner. A family replacement retires that family selection only; L1,
// unrelated pair rows and numeric governed L3 are never mutated here.

// Additive archive of readbacks, not a new semantic owner. Only immutable
// content-addressed snapshots are inserted. Original facts and permissions
// stay with their owners; historical replay cannot pay a live obligation.
const OPERATOR_HISTORY_SQL:&str=r#"
CREATE TABLE IF NOT EXISTS semantic.itir_relational_operator_history (
  archive_sha256 TEXT PRIMARY KEY,
  family_ref TEXT NOT NULL REFERENCES semantic.itir_relational_family(family_ref),
  packet_json TEXT NOT NULL,
  CHECK(length(archive_sha256)=71)
);
CREATE TABLE IF NOT EXISTS semantic.itir_relational_operator_publication (
  event_ref TEXT PRIMARY KEY,
  archive_sha256 TEXT NOT NULL REFERENCES semantic.itir_relational_operator_history(archive_sha256),
  operation_ref TEXT NOT NULL,
  source_event_ref TEXT NOT NULL,
  family_ref TEXT NOT NULL REFERENCES semantic.itir_relational_family(family_ref)
);
CREATE INDEX IF NOT EXISTS itir_relational_operator_publication_family_idx
  ON semantic.itir_relational_operator_publication(family_ref,source_event_ref,event_ref);
"#;
const OPERATOR_ARCHIVE_MAX_BYTES:usize=128*1024*1024;
const OPERATOR_PROTECTION_MAX_ROWS:usize=4096;

/// The global formal-obligation owner is independent of the source family.
/// Retain a digest of ALL open original obligation rows, not their bodies
/// in the family archive. Do not expose unrelated matters' payloads.
/// This is an inventory of this SQL owner only, not all global authorities.
fn global_formal_open_commitment(tx:&mut postgres::Transaction<'_>)
    ->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::{json,Value};
    let exists:bool=tx.query_one("SELECT to_regclass('legal_controversy.proof_obligation') IS NOT NULL",&[])?.get(0);
    if !exists{return Ok(json!({"owner_present":false,"complete_open_owner_scan":false,"digest":null,"count":null}));}
    let rows=tx.query("SELECT to_jsonb(o) FROM legal_controversy.proof_obligation o
        WHERE o.is_open ORDER BY o.obligation_ref LIMIT 4097",&[])?;
    if rows.len()>OPERATOR_PROTECTION_MAX_ROWS{return Err(RelationalFamilyError::ChangedReplay);}
    let values=rows.iter().map(|r|r.get::<_,Value>(0)).collect::<Vec<_>>();
    let digest=context_digest("slr.global-formal-open-obligations.v1",&json!(values))?;
    let formal_exists:bool=tx.query_one("SELECT to_regclass(\'formal_bridge.demand\') IS NOT NULL",&[])?.get(0);
    let pair_values=if formal_exists {
        let rows=tx.query("SELECT jsonb_build_object(\'obligation_ref\',d.obligation_ref,\'demand_ref\',d.demand_ref,\'family_ref\',to_jsonb(d)->>\'source_pair_family_ref\',\'query_ref\',to_jsonb(d)->>\'source_pair_query_ref\',\'is_open\',true,\'candidate_only\',true,\'creates_semantic_authority\',false,\'creates_legal_authority\',false,\'applicability_promoted\',false,\'claim_truth_promoted\',false) FROM formal_bridge.demand d WHERE to_jsonb(d)->>\'source_pair_family_ref\' IS NOT NULL AND NOT EXISTS(SELECT 1 FROM semantic.itir_relational_family_successor s WHERE s.old_family_ref=to_jsonb(d)->>\'source_pair_family_ref\') ORDER BY d.demand_ref LIMIT 4097",&[])?;
        if rows.len()>OPERATOR_PROTECTION_MAX_ROWS{return Err(RelationalFamilyError::ChangedReplay);}
        rows.iter().map(|r|r.get::<_,Value>(0)).collect::<Vec<_>>()
    }else{Vec::new()};
    let pair_digest=context_digest("slr.global-source-pair-open-obligations.v1",&json!(pair_values))?;
    Ok(json!({"owner_present":true,"complete_open_owner_scan":true,"digest":digest,"count":values.len(),"source_pair_count":pair_values.len(),"source_pair_digest":pair_digest}))
}

/// Complete declared consumer inventory from original owners, not a list
/// selected by the candidate. Includes review rows related by source OR
/// consumer, and all this consumer's formal demands across revisions.
/// Unknown schema is explicit; partial schema fails in the original owner.
fn operator_protection_on_tx(tx:&mut postgres::Transaction<'_>,family:&PersistedRelationalFamily)
    ->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::{json,Value};
    let consumer=&family.projection.consumer_ref;
    let formal=crate::source_report_routing_store::observed_consumer_formal_frontier(tx,consumer)
        .map_err(|_|RelationalFamilyError::ChangedReplay)?;
    let global=global_formal_open_commitment(tx)?;
    let revisions=family.projection.sources.iter().map(|s|s.observation.source_revision_ref.as_str()).collect::<BTreeSet<_>>();
    let mut review=BTreeMap::<String,Value>::new();
    for revision in &revisions{
        let packet=crate::review_workstation_store::inspect_source_report_review_frontier_on_tx(tx,revision,consumer)?;
        if packet["review_store_present"]!=true{return Err(RelationalFamilyError::ChangedReplay);}
        for row in packet["items"].as_array().ok_or(RelationalFamilyError::ChangedReplay)?{
            let id=row["review_item_ref"].as_str().ok_or(RelationalFamilyError::ChangedReplay)?;
            if let Some(prior)=review.insert(id.to_owned(),row.clone()){
                if prior!=*row{return Err(RelationalFamilyError::ChangedReplay);}
            }
            if review.len()>OPERATOR_PROTECTION_MAX_ROWS{return Err(RelationalFamilyError::ChangedReplay);}
        }
    }
    let body=json!({"schema":"slr.operator-protection-inventory.v1","consumer_ref":consumer,
        "family_ref":family.family_ref,"source_revision_refs":revisions,"consumer_formal_frontier":formal,
        "global_formal_open_owner_commitment":global,"review_items":review,
        "all_declared_review_sources_covered":true,"global_protection_inventory_complete":false,
        "semantic_omission_authorized":false,"promotion_authorized":false});
    let digest=context_digest("slr.operator-protection-inventory.v1",&body)?;
    Ok(json!({"inventory":body,"protection_sha256":digest}))
}


// Independent export contains original SQL rows, not a candidate-selected
// reference list. Exact equality pays this recorded comparison only.
fn compare_operator_formal_export(protection:&serde_json::Value,original:&serde_json::Value)
    ->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::json;
    let bad=||RelationalFamilyError::ChangedReplay;
    let p=&protection["inventory"];
    let formal=&p["consumer_formal_frontier"];
    let global=&p["global_formal_open_owner_commitment"];
    if original["schema"]!="slr.independent-operator-formal-protection.v1"
        ||original["scope_matches_candidate_budget"]!=true
        ||original["consumer_ref"]!=p["consumer_ref"]
        ||p["consumer_ref"].as_str().is_none()
        ||formal["formal_store_present"]!=true||formal["obligation_store_present"]!=true
        ||global["complete_open_owner_scan"]!=true
        ||protection["protection_sha256"]!=context_digest("slr.operator-protection-inventory.v1",p)?{
        return Err(bad());
    }
    let mut counts=BTreeMap::new();
    for key in ["demands","obligations","route_pointers","evidence_pointers","payment_pointers"]{
        let rows=original[key].as_array().ok_or_else(bad)?;
        if rows.len()>OPERATOR_PROTECTION_MAX_ROWS||original[key]!=formal[key]{return Err(bad());}
        counts.insert(key,rows.len());
    }
    if let Some(expected)=formal.get("source_pair_obligations"){
        let rows=original["source_pair_obligations"].as_array().ok_or_else(bad)?;
        if rows.len()>OPERATOR_PROTECTION_MAX_ROWS||&original["source_pair_obligations"]!=expected{return Err(bad());}
        counts.insert("source_pair_obligations",rows.len());
    }
    if global.get("source_pair_count").is_some(){
        let rows=original["global_open_source_pair_obligations"].as_array().ok_or_else(bad)?;
        if rows.len()>OPERATOR_PROTECTION_MAX_ROWS||global["source_pair_count"].as_u64()!=Some(rows.len() as u64)
            ||global["source_pair_digest"]!=context_digest("slr.global-source-pair-open-obligations.v1",&original["global_open_source_pair_obligations"])?{return Err(bad());}
    }
    let open=original["global_open_obligations"].as_array().ok_or_else(bad)?;
    if open.len()>OPERATOR_PROTECTION_MAX_ROWS||global["count"].as_u64()!=Some(open.len() as u64)
        ||global["digest"]!=context_digest("slr.global-formal-open-obligations.v1",&original["global_open_obligations"])?{
        return Err(bad());
    }
    Ok(json!({"schema":"slr.independent-operator-protection-comparison.v1",
        "consumer_ref":p["consumer_ref"],"family_ref":p["family_ref"],
        "protection_sha256":protection["protection_sha256"],"row_counts":counts,
        "global_open_count":open.len(),"exact_formal_owner_rows_match":true,
        "independent_export_authentication_paid":false,"same_snapshot_proved":false,
        "all_review_owners_checked_independently":false,
        "global_protection_inventory_complete":false,"promotion_authorized":false}))
}

pub fn verify_operator_formal_export(config:&DatabaseConfig,family_ref:&str,original:&serde_json::Value)
    ->Result<serde_json::Value,RelationalFamilyError>{
    let mut db=Client::connect(config.database_url(),NoTls)?;
    let mut tx=db.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let m=read_manifest(&mut tx,family_ref)?;
    require_operator_scope(&mut tx,&m)?;
    let family=read_family_on_client(&mut tx,&m)?;
    if family.superseded_by.is_some(){return Err(RelationalFamilyError::ChangedReplay);}
    let protection=operator_protection_on_tx(&mut tx,&family)?;
    let result=compare_operator_formal_export(&protection,original)?;
    tx.commit()?;Ok(result)
}

#[cfg(test)]
#[test]
fn independent_operator_export_rejects_missing_and_changed_original_rows(){
    use serde_json::json;
    let g=json!([{"obligation_ref":"global","is_open":true}]);
    let f=json!({"formal_store_present":true,"obligation_store_present":true,
        "demands":[{"demand_ref":"d"}],"obligations":[],"route_pointers":[],
        "evidence_pointers":[],"payment_pointers":[]});
    let body=json!({"consumer_ref":"c","family_ref":"f","consumer_formal_frontier":f,
        "global_formal_open_owner_commitment":{"complete_open_owner_scan":true,"count":1,
            "digest":context_digest("slr.global-formal-open-obligations.v1",&g).unwrap()}});
    let p=json!({"inventory":body,"protection_sha256":context_digest("slr.operator-protection-inventory.v1",&body).unwrap()});
    let mut original=json!({"schema":"slr.independent-operator-formal-protection.v1",
        "consumer_ref":"c","scope_matches_candidate_budget":true,"demands":[{"demand_ref":"d"}],
        "obligations":[],"route_pointers":[],"evidence_pointers":[],"payment_pointers":[],
        "global_open_obligations":g});
    assert!(compare_operator_formal_export(&p,&original).is_ok());
    original["demands"]=json!([]);
    assert!(compare_operator_formal_export(&p,&original).is_err());
    original["demands"]=json!([{"demand_ref":"d"}]);
    original["global_open_obligations"][0]["is_open"]=json!(false);
    assert!(compare_operator_formal_export(&p,&original).is_err());
}

fn operator_history_validate(archive:&serde_json::Value,expected:&str,family_ref:&str)
    ->Result<(),RelationalFamilyError>{
    let bad=||RelationalFamilyError::ChangedReplay;
    if archive["schema"]!="slr.operator-history.v1"||archive["family_ref"]!=family_ref
        ||archive["family"]["family_ref"]!=family_ref||archive["historical_authority_reactivated"]!=false
        ||archive["promotion_authorized"]!=false
        ||context_digest("slr.operator-history.v1",archive)?!=expected{return Err(bad());}
    let protection=&archive["protection"];
    if protection["inventory"]["family_ref"]!=family_ref||
        protection["protection_sha256"]!=context_digest("slr.operator-protection-inventory.v1",&protection["inventory"])?{
        return Err(bad());
    }
    let w=&archive["operator_workbench"];
    if !w.is_null()&&(w["workbench"]["family_ref"]!=family_ref||
        w["workbench_sha256"]!=context_digest("slr.operator-family-workbench.v1",&w["workbench"])?){
        return Err(bad());
    }
    Ok(())
}

fn archive_operator_history_on_tx(tx:&mut postgres::Transaction<'_>,family:&PersistedRelationalFamily,
    workbench:Option<&serde_json::Value>,operation:&str,event:&str)
    ->Result<String,RelationalFamilyError>{
    use serde_json::json;
    let protection=operator_protection_on_tx(tx,family)?;
    let archive=json!({"schema":"slr.operator-history.v1","family_ref":family.family_ref,
        "family":family,"protection":protection,"operator_workbench":workbench,
        "historical_authority_reactivated":false,"promotion_authorized":false});
    let digest=context_digest("slr.operator-history.v1",&archive)?;
    operator_history_validate(&archive,&digest,&family.family_ref)?;
    let body=serde_json::to_string(&archive)?;
    if body.len()>OPERATOR_ARCHIVE_MAX_BYTES{return Err(RelationalFamilyError::ChangedReplay);}
    tx.batch_execute(OPERATOR_HISTORY_SQL)?;
    tx.execute("INSERT INTO semantic.itir_relational_operator_history(archive_sha256,family_ref,packet_json)
        VALUES($1,$2,$3) ON CONFLICT(archive_sha256) DO NOTHING",&[&digest,&family.family_ref,&body])?;
    let row=tx.query_one("SELECT family_ref,packet_json FROM semantic.itir_relational_operator_history
        WHERE archive_sha256=$1",&[&digest])?;
    if row.get::<_,String>(0)!=family.family_ref||row.get::<_,String>(1)!=body{return Err(RelationalFamilyError::ChangedReplay);}
    // Events are scoped to the actual pre-state digest. An idempotent
    // repeat cannot overwrite a prior event's archived pre-state.
    let event_ref=context_digest("slr.operator-publication-event.v1",&json!([operation,event,&family.family_ref,&digest]))?;
    tx.execute("INSERT INTO semantic.itir_relational_operator_publication(event_ref,archive_sha256,operation_ref,source_event_ref,family_ref)
        VALUES($1,$2,$3,$4,$5) ON CONFLICT(event_ref) DO NOTHING",&[&event_ref,&digest,&operation,&event,&family.family_ref])?;
    let row=tx.query_one("SELECT archive_sha256,operation_ref,source_event_ref,family_ref FROM semantic.itir_relational_operator_publication WHERE event_ref=$1",&[&event_ref])?;
    if row.get::<_,String>(0)!=digest||row.get::<_,String>(1)!=operation||row.get::<_,String>(2)!=event||row.get::<_,String>(3)!=family.family_ref{return Err(RelationalFamilyError::ChangedReplay);}
    Ok(digest)
}

/// Explicit operator checkpoint against the currently displayed workbench.
/// No caller-supplied snapshot body; exact original owners reread.
pub fn archive_operator_workbench(config:&DatabaseConfig,family_ref:&str,query:&str,
    requests:&[ViewPairEvidence],expected:&str)->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::json;
    let mut connection=Client::connect(config.database_url(),NoTls)?;
    let mut tx=connection.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE; SET LOCAL statement_timeout='90000ms'; SET LOCAL lock_timeout='5000ms'")?;
    tx.query_one("SELECT family_ref FROM semantic.itir_relational_family WHERE family_ref=$1 FOR UPDATE",&[&family_ref])?;
    let workbench=operator_family_workbench_on_tx(&mut tx,family_ref,query,requests)?;
    if workbench["workbench_sha256"]!=expected{return Err(RelationalFamilyError::ChangedReplay);}
    let m=read_manifest(&mut tx,family_ref)?;
    let family=read_family_on_client(&mut tx,&m)?;
    let digest=archive_operator_history_on_tx(&mut tx,&family,Some(&workbench),"operator_checkpoint",expected)?;
    tx.commit()?;
    Ok(json!({"archive_sha256":digest,"family_ref":family_ref,"workbench_sha256":expected,
        "historical_authority_reactivated":false,"promotion_authorized":false,"writes_database":true}))
}

/// Read a historical packet by its exact family and content digest without
/// replaying mutable review rows or requiring the family to be active.
/// This is the existing local operator trust boundary, not an access grant.
pub fn reopen_operator_history(config:&DatabaseConfig,family_ref:&str,digest:&str)
    ->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::{json,Value};
    let mut connection=Client::connect(config.database_url(),NoTls)?;
    let mut tx=connection.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let scope=read_manifest(&mut tx,family_ref)?;
    require_operator_scope(&mut tx,&scope)?;
    let row=tx.query_opt("SELECT packet_json FROM semantic.itir_relational_operator_history
        WHERE archive_sha256=$1 AND family_ref=$2 AND octet_length(packet_json)<=$3",
        &[&digest,&family_ref,&(OPERATOR_ARCHIVE_MAX_BYTES as i64)])?.ok_or(RelationalFamilyError::ChangedReplay)?;
    let body:String=row.get(0);
    let archive:Value=serde_json::from_str(&body)?;
    operator_history_validate(&archive,digest,family_ref)?;
    tx.commit()?;
    Ok(json!({"archive_sha256":digest,"archive":archive,"exact_archived_readback":true,
        "current_frontier_checked":false,"historical_authority_reactivated":false,
        "promotion_authorized":false,"writes_database":false}))
}


/// Bounded historical event navigation. The returned digest is a locator,
/// not authority; reopen_operator_history verifies the actual archived body.
pub fn list_operator_history(config:&DatabaseConfig,family_ref:&str,after:&str,limit:usize)
    ->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::json;
    if !(1..=100).contains(&limit)||after.len()>71{return Err(RelationalFamilyError::ChangedReplay);}
    let mut connection=Client::connect(config.database_url(),NoTls)?;
    let mut tx=connection.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let scope=read_manifest(&mut tx,family_ref)?;
    require_operator_scope(&mut tx,&scope)?;
    let installed:bool=tx.query_one("SELECT to_regclass('semantic.itir_relational_operator_publication') IS NOT NULL",&[])?.get(0);
    let mut entries=Vec::new();
    if installed{
        let rows=tx.query("SELECT event_ref,archive_sha256,operation_ref,source_event_ref
            FROM semantic.itir_relational_operator_publication WHERE family_ref=$1 AND event_ref COLLATE \"C\">$2 COLLATE \"C\"
            ORDER BY event_ref COLLATE \"C\" LIMIT $3",&[&family_ref,&after,&((limit+1) as i64)])?;
        for row in rows{
            let event:String=row.get(0);let digest:String=row.get(1);let operation:String=row.get(2);let original:String=row.get(3);
            if context_digest("slr.operator-publication-event.v1",&json!([operation,original,family_ref,digest]))?!=event{
                return Err(RelationalFamilyError::ChangedReplay);}
            entries.push(json!({"event_ref":event,"archive_sha256":digest,"operation_ref":operation,"source_event_ref":original}));
        }
    }
    let more=entries.len()>limit;
    entries.truncate(limit);
    let next=if more{entries.last().and_then(|r|r["event_ref"].as_str()).map(str::to_owned)}else{None};
    tx.commit()?;
    Ok(json!({"schema":"slr.operator-history-index.v1","family_ref":family_ref,"history_owner_installed":installed,
        "entries":entries,"next_after":next,"historical_authority_reactivated":false,"promotion_authorized":false,"writes_database":false}))
}

#[cfg(test)]
#[test]
fn historical_operator_archive_rejects_payload_and_scope_tampering(){
    use serde_json::json;
    let inventory=json!({"family_ref":"f","review_items":{"r":{"current_status":"pending"}}});
    let protection=json!({"inventory":inventory,"protection_sha256":context_digest("slr.operator-protection-inventory.v1",&inventory).unwrap()});
    let a=json!({"schema":"slr.operator-history.v1","family_ref":"f","family":{"family_ref":"f"},
        "protection":protection,"operator_workbench":null,"historical_authority_reactivated":false,"promotion_authorized":false});
    let d=context_digest("slr.operator-history.v1",&a).unwrap();
    assert!(operator_history_validate(&a,&d,"f").is_ok());
    assert!(operator_history_validate(&a,&d,"other").is_err());
    let mut b=a.clone();b["protection"]["inventory"]["review_items"]["r"]["current_status"]=json!("accepted");
    assert!(operator_history_validate(&b,&d,"f").is_err());
    let d2=context_digest("slr.operator-history.v1",&b).unwrap();
    assert!(operator_history_validate(&b,&d2,"f").is_err());
}


const FAMILY_LINEAGE_SQL:&str=r#"
CREATE TABLE IF NOT EXISTS semantic.itir_relational_family (
  family_ref TEXT PRIMARY KEY,
  packet_sha256 TEXT NOT NULL,
  packet_json TEXT NOT NULL,
  candidate_only BOOLEAN NOT NULL CHECK(candidate_only),
  creates_semantic_authority BOOLEAN NOT NULL CHECK(NOT creates_semantic_authority)
);
CREATE TABLE IF NOT EXISTS semantic.itir_relational_family_revision (
  transition_ref TEXT PRIMARY KEY,
  old_family_ref TEXT NOT NULL REFERENCES semantic.itir_relational_family(family_ref),
  new_family_ref TEXT NOT NULL REFERENCES semantic.itir_relational_family(family_ref),
  review_item_ref TEXT NOT NULL REFERENCES semantic.review_item(review_item_ref),
  packet_sha256 TEXT NOT NULL,
  packet_json TEXT NOT NULL,
  CHECK(old_family_ref<>new_family_ref)
);
CREATE TABLE IF NOT EXISTS semantic.itir_relational_family_successor (
  old_family_ref TEXT PRIMARY KEY REFERENCES semantic.itir_relational_family(family_ref),
  transition_ref TEXT NOT NULL UNIQUE REFERENCES semantic.itir_relational_family_revision(transition_ref),
  new_family_ref TEXT NOT NULL REFERENCES semantic.itir_relational_family(family_ref),
  CHECK(old_family_ref<>new_family_ref)
);
"#;

#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
struct FamilyMember{
    selector_ref:String,observation_ref:String,source_revision_ref:String,
}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
struct FamilyManifest{
    schema:String,family_ref:String,consumer_ref:String,access_constraint_ref:String,
    members:Vec<FamilyMember>,comparison_refs:Vec<String>,
}
fn digest_bytes(bytes:&[u8])->String{format!("sha256:{:x}",Sha256::digest(bytes))}
fn family_manifest(projection:&RelationalFamilyProjection,access:&str)
    ->Result<FamilyManifest,RelationalFamilyError>{
    let mut members=projection.sources.iter().map(|s|FamilyMember{
        selector_ref:s.selector_ref.clone(),observation_ref:s.observation.observation_ref.clone(),
        source_revision_ref:s.observation.source_revision_ref.clone(),
    }).collect::<Vec<_>>();
    members.sort_by(|a,b|a.selector_ref.cmp(&b.selector_ref));
    let mut comparison_refs=projection.directed_comparisons.iter()
        .map(|p|p.comparison.comparison_ref.clone()).collect::<Vec<_>>();
    comparison_refs.sort();
    let mut m=FamilyManifest{
        schema:"itir.relational-family-manifest.v1".into(),family_ref:String::new(),
        consumer_ref:projection.consumer_ref.clone(),access_constraint_ref:access.into(),
        members,comparison_refs,
    };
    m.family_ref=format!("relational-family:{}",digest_bytes(&serde_json::to_vec(&m)?));
    Ok(m)
}

fn operator_role_name(prefix:&str,coordinate:&str)->String{
    let hash=digest_bytes(coordinate.as_bytes());
    format!("slr_{}_{}",prefix,&hash[7..55])
}
fn require_operator_scope(tx:&mut postgres::Transaction<'_>,m:&FamilyManifest)
    ->Result<(),RelationalFamilyError>{
    for role in [operator_role_name("scope",&m.access_constraint_ref),operator_role_name("consumer",&m.consumer_ref)]{
        let allowed:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM pg_roles
            WHERE rolname=$1 AND pg_has_role(session_user,oid,'MEMBER'))",&[&role])?.get(0);
        if !allowed{return Err(RelationalFamilyError::OperatorScopeRequired);}
    }
    Ok(())
}
/// Administrative discovery only; no access is granted by this function.
pub fn operator_access_role_names(access:&str,consumer:&str)->Result<serde_json::Value,RelationalFamilyError>{
    if access.trim().is_empty()||consumer.trim().is_empty(){return Err(RelationalFamilyError::MissingAccessConstraint);}
    Ok(serde_json::json!({"scope_role":operator_role_name("scope",access),
        "consumer_role":operator_role_name("consumer",consumer),"creates_access_authority":false}))
}

fn read_manifest(client:&mut impl GenericClient,family_ref:&str)
    ->Result<FamilyManifest,RelationalFamilyError>{
    let row=client.query_opt(
        "SELECT packet_sha256,packet_json,candidate_only,creates_semantic_authority
         FROM semantic.itir_relational_family WHERE family_ref=$1",&[&family_ref])?
        .ok_or(RelationalFamilyError::MissingFamily)?;
    let body:String=row.get(1);
    let m:FamilyManifest=serde_json::from_str(&body)?;
    let mut blank=m.clone();blank.family_ref.clear();
    if !row.get::<_,bool>(2)||row.get::<_,bool>(3)
        ||row.get::<_,String>(0)!=digest_bytes(body.as_bytes())
        ||m.family_ref!=family_ref
        ||m.family_ref!=format!("relational-family:{}",digest_bytes(&serde_json::to_vec(&blank)?)){
        return Err(RelationalFamilyError::ChangedReplay);
    }
    Ok(m)
}
fn successor(client:&mut impl GenericClient,family_ref:&str)
    ->Result<Option<String>,RelationalFamilyError>{
    let row=client.query_opt(
        "SELECT s.new_family_ref,r.old_family_ref,r.new_family_ref
         FROM semantic.itir_relational_family_successor s
         JOIN semantic.itir_relational_family_revision r ON r.transition_ref=s.transition_ref
         WHERE s.old_family_ref=$1",&[&family_ref])?;
    if let Some(row)=row{
        let new:String=row.get(0);
        if row.get::<_,String>(1)!=family_ref||row.get::<_,String>(2)!=new{
            return Err(RelationalFamilyError::ChangedReplay);
        }
        Ok(Some(new))
    }else{Ok(None)}
}
fn ensure_family_schema(client:&mut impl GenericClient)->Result<(),RelationalFamilyError>{
    client.batch_execute(RELATIONAL_COMPARISON_SQL)?;
    client.batch_execute(INVESTIGATION_ACQUISITION_SQL)?;
    install_review_workstation_on_client(client)?;
    client.batch_execute(FAMILY_LINEAGE_SQL)?;
    Ok(())
}
fn current_projection(client:&mut impl GenericClient,consumer_ref:&str,
    access:&str,selector_refs:&[String])
    ->Result<(RelationalConsumer,RelationalFamilyProjection),RelationalFamilyError>{
    if !(2..=10).contains(&selector_refs.len())
        ||selector_refs.iter().collect::<BTreeSet<_>>().len()!=selector_refs.len(){
        return Err(RelationalFamilyError::InvalidFamily);
    }
    if access.trim().is_empty(){return Err(RelationalFamilyError::MissingAccessConstraint);}
    let mut ordered=selector_refs.to_vec();ordered.sort();
    let (consumer,selectors)=load_relational_selection_on_client(client,consumer_ref,&ordered)?;
    let sources=selectors.iter().map(|s|Ok(SelectedRelationalSource{
        selector_ref:s.selector_ref.clone(),observation:checked_observation(client,s)?,
    })).collect::<Result<Vec<_>,RelationalFamilyError>>()?;
    let projection=project_relational_family(&sources,&consumer,access)?;
    Ok((consumer,projection))
}

fn inspect_review(client:&mut impl GenericClient,item:&ReviewItem)
    ->Result<ReviewItem,RelationalFamilyError>{
    let expected=canonical_review_item_for_persistence(item.clone());
    let actual=load_review_item_with_client(client,&expected.review_item_ref)?
        .ok_or(RelationalFamilyError::ChangedReplay)?;
    if !same_review_projection_shape(&expected,&actual){return Err(RelationalFamilyError::ChangedReplay);}
    Ok(actual)
}

fn materialize_family(client:&mut impl GenericClient,consumer:&RelationalConsumer,
    projection:RelationalFamilyProjection,access:&str,publish:bool)
    ->Result<PersistedRelationalFamily,RelationalFamilyError>{
    let manifest=family_manifest(&projection,access)?;
    let by_selector=projection.sources.iter().map(|s|(s.selector_ref.as_str(),&s.observation))
        .collect::<BTreeMap<_,_>>();
    let mut digests=RelationalSourceDigests::new(client)?;
    let mut durable_comparisons=Vec::with_capacity(projection.directed_comparisons.len());
    let mut ordered_pairs=projection.directed_comparisons.iter().collect::<Vec<_>>();
    ordered_pairs.sort_by(|a,b|a.comparison.comparison_ref.cmp(&b.comparison.comparison_ref));
    for pair in ordered_pairs{
        let left=by_selector[pair.left_selector_ref.as_str()];
        let right=by_selector[pair.right_selector_ref.as_str()];
        let row=if publish{
            persist_relational_comparison_on_client(client,&mut digests,left,right,consumer,
                STRICT_RELATIONAL_INTERLINGUA_SCHEMA)?
        }else{
            load_relational_comparison_on_client(client,&mut digests,&pair.comparison.comparison_ref)?
                .ok_or(RelationalFamilyError::ChangedReplay)?
        };
        if row.comparison!=pair.comparison||row.left!=*left||row.right!=*right||row.consumer!=*consumer{
            return Err(RelationalFamilyError::ChangedReplay);
        }
        durable_comparisons.push(row);
    }
    let parents=durable_comparisons.iter().map(|p|(p.comparison.comparison_ref.as_str(),p))
        .collect::<BTreeMap<_,_>>();
    let mut durable_acquisition_queues=Vec::new();
    let mut residual_review_items=Vec::new();
    let mut acquisition_lifecycles=Vec::new();
    let mut demands=projection.acquisition_demands.iter().collect::<Vec<_>>();
    demands.sort_by(|a,b|a.obligation.obligation_ref.cmp(&b.obligation.obligation_ref));
    for demand in demands{
        let parent=parents.get(demand.obligation.comparison_ref.as_str())
            .ok_or(RelationalFamilyError::ChangedReplay)?;
        let queue=if publish{
            ensure_acquisition_obligation_on_client(client,&demand.obligation,parent)?
        }else{
            load_acquisition_queue_rows(client,&demand.obligation.obligation_ref)?
                .ok_or(RelationalFamilyError::ChangedReplay)?
        };
        if queue.obligation!=demand.obligation{return Err(RelationalFamilyError::ChangedReplay);}
        acquisition_lifecycles.push(load_acquisition_lifecycle_on_client(client,&queue)?);
        durable_acquisition_queues.push(queue);
        let expected=residual_review_item(demand,&consumer.consumer_ref);
        let item=if publish{persist_review_projection_on_tx(client,&expected)?}
            else{inspect_review(client,&expected)?};
        residual_review_items.push(FamilyReviewProjection{
            review_item_ref:item.review_item_ref,obligation_ref:demand.obligation.obligation_ref.clone(),
            comparison_ref:demand.obligation.comparison_ref.clone(),
            current_status:review_status_tag(item.current_status).into(),
            exact_residuals:demand.exact_residuals.clone(),
            source_revision_refs:demand.obligation.source_revision_refs.clone(),
            consumer_ref:consumer.consumer_ref.clone(),candidate_only:true,
        });
    }
    if publish{
        let body=serde_json::to_string(&manifest)?;
        client.execute(
            "INSERT INTO semantic.itir_relational_family(family_ref,packet_sha256,packet_json,
             candidate_only,creates_semantic_authority) VALUES($1,$2,$3,TRUE,FALSE)
             ON CONFLICT(family_ref) DO NOTHING",
            &[&manifest.family_ref,&digest_bytes(body.as_bytes()),&body])?;
    }
    if read_manifest(client,&manifest.family_ref)?!=manifest{
        return Err(RelationalFamilyError::ChangedReplay);
    }
    let superseded_by=successor(client,&manifest.family_ref)?;
    let prepared_revision_refs=client.query("SELECT transition_ref FROM semantic.itir_relational_family_revision WHERE new_family_ref=$1 ORDER BY transition_ref", &[&manifest.family_ref])?.into_iter().map(|r|r.get::<_,String>(0)).collect();
    let published_parent_transition_refs=client.query("SELECT transition_ref FROM semantic.itir_relational_family_successor WHERE new_family_ref=$1 ORDER BY transition_ref", &[&manifest.family_ref])?.into_iter().map(|r|r.get::<_,String>(0)).collect();
    Ok(PersistedRelationalFamily{
        family_ref:manifest.family_ref,superseded_by,prepared_revision_refs,published_parent_transition_refs,projection,durable_comparisons,
        durable_acquisition_queues,residual_review_items,acquisition_lifecycles,
        creates_access_authority:false,applies_external_edit:false,
    })
}

pub fn run_persisted_relational_family(
    config:&DatabaseConfig,consumer_ref:&str,access_constraint_ref:&str,selector_refs:&[String],
)->Result<PersistedRelationalFamily,RelationalFamilyError>{
    let mut connection=Client::connect(config.database_url(),NoTls)?;
    let mut tx=connection.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ; SET LOCAL statement_timeout='90000ms'; SET LOCAL lock_timeout='5000ms'")?;
    ensure_family_schema(&mut tx)?;
    let (consumer,projection)=current_projection(&mut tx,consumer_ref,access_constraint_ref,selector_refs)?;
    let result=materialize_family(&mut tx,&consumer,projection,access_constraint_ref,true)?;
    tx.commit()?;
    Ok(result)
}
fn read_family_on_client(client:&mut impl GenericClient,m:&FamilyManifest)
    ->Result<PersistedRelationalFamily,RelationalFamilyError>{
    let refs=m.members.iter().map(|x|x.selector_ref.clone()).collect::<Vec<_>>();
    let (consumer,projection)=current_projection(client,&m.consumer_ref,&m.access_constraint_ref,&refs)?;
    if family_manifest(&projection,&m.access_constraint_ref)?!=*m{
        return Err(RelationalFamilyError::ChangedReplay);
    }
    materialize_family(client,&consumer,projection,&m.access_constraint_ref,false)
}
/// Reopen exact native source selection, full consumer, comparison/INV and
/// S29 rows in one read-only snapshot. Changed source/contract fails closed.
pub fn inspect_persisted_relational_family(config:&DatabaseConfig,family_ref:&str)
    ->Result<PersistedRelationalFamily,RelationalFamilyError>{
    let mut connection=Client::connect(config.database_url(),NoTls)?;
    let mut tx=connection.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let m=read_manifest(&mut tx,family_ref)?;
    let result=read_family_on_client(&mut tx,&m)?;
    tx.commit()?;
    Ok(result)
}



/// Native, read-only corpus for local research; never fetch outside sources
/// or accept caller-supplied source text. Both selected revisions survive
/// even when they share a canonical document ID or digest.
pub fn inspect_family_local_corpus(config:&DatabaseConfig,family_ref:&str)
    ->Result<(PersistedRelationalFamily,Vec<(crate::PersistedGenericSourceContent,String)>),RelationalFamilyError>{
    let mut connection=Client::connect(config.database_url(),NoTls)?;
    let mut tx=connection.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let m=read_manifest(&mut tx,family_ref)?;
    let family=read_family_on_client(&mut tx,&m)?;
    let mut corpus=Vec::new();
    for s in &family.projection.sources{
        let (source,text)=crate::generic_source_content_store::load_generic_text_source_on_client(
            &mut tx,&s.observation.source_revision_ref).map_err(PersistedRelationalObservationError::from)?;
        if !s.observation.provenance_refs.contains(&source.content_digest_ref){
            return Err(RelationalFamilyError::ChangedReplay);
        }
        corpus.push((source,text));
    }
    tx.commit()?;
    Ok((family,corpus))
}

/// Recorded syntax is a separate bounded consumer, never a semantic
/// alignment licence. Verify the candidate key against its checked owner
/// rather than treating arbitrary suffixes or provenance refs as digests.
fn checked_recorded_key(o:&RelationalObservation,value:&str)->Option<String>{
    let owner=o.parser_or_producer_ref.strip_prefix("db-parser:")?;
    let suffix=format!(":{}",o.source_span_ref);
    let run=owner.strip_suffix(suffix.as_str())?;
    if !run.starts_with("parser-run:") {return None;}
    let prefix=format!("candidate-pnf-db:{owner}:");
    let token=value.strip_prefix(prefix.as_str())?;
    let mut parts=token.split(':');
    let ordinal=parts.next()?.parse::<u32>().ok()?;
    let start=parts.next()?.parse::<u64>().ok()?;
    let end=parts.next()?.parse::<u64>().ok()?;
    if parts.next().is_some()||end<=start{return None;}
    let (_,region)=o.source_span_ref.rsplit_once(":sentence:")?;
    let (sentence,span)=region.split_once(':')?;
    let sentence=sentence.parse::<u64>().ok()?;
    let (lo,hi)=span.split_once('-')?;
    let (lo,hi)=(lo.parse::<u64>().ok()?,hi.parse::<u64>().ok()?);
    if lo>start||end>hi{return None;}
    Some(format!("{sentence}:{lo}-{hi}:{ordinal}:{start}:{end}"))
}

fn recorded_syntax_chart(o:&RelationalObservation)->Option<BTreeMap<(String,String,u32,String),String>>{
    let mut chart=BTreeMap::new();
    for coord in observed_coordinates(o).into_iter().filter(|c|c.axis=="predicate"||c.axis=="role"){
        let key=checked_recorded_key(o,&coord.value_ref)?;
        if chart.insert((coord.axis,coord.slot,coord.occurrence,key),coord.value_ref).is_some(){
            return None;
        }
    }
    if chart.len()!=1+o.role_bindings.len(){return None;}
    Some(chart)
}

/// Compare the selected checked predicate and all direct recorded role
/// occurrences. Both complete finite charts must be covered; a complete
/// anchor-only transport cannot conceal extra coordinates in another chart.
fn recorded_syntax_pair(left:&SelectedRelationalSource,right:&SelectedRelationalSource,
    left_digest:&str,right_digest:&str)->serde_json::Value{
    use serde_json::json;
    let base=json!({"left_selector_ref":left.selector_ref,"right_selector_ref":right.selector_ref,
        "left_source_revision_ref":left.observation.source_revision_ref,
        "right_source_revision_ref":right.observation.source_revision_ref,
        "left_content_digest":left_digest,"right_content_digest":right_digest});
    let mut out=base;
    let same=left_digest==right_digest&&!left_digest.is_empty();
    let charts=recorded_syntax_chart(&left.observation).zip(recorded_syntax_chart(&right.observation));
    let Some((a,b))=charts.filter(|_|same) else {
        out["status"]=json!(if same{"invalid_checked_coordinate"}else{"different_source_content"});
        out["recorded_answer_equal"]=serde_json::Value::Null;
        return out;
    };
    let common:Vec<_>=a.iter().filter_map(|(key,value)|b.get(key).map(|other|
        json!({"coordinate":key,"left_original":value,"right_original":other}))).collect();
    let left_only:Vec<_>=a.iter().filter(|(key,_)|!b.contains_key(*key))
        .map(|(key,v)|json!({"coordinate":key,"original":v})).collect();
    let right_only:Vec<_>=b.iter().filter(|(key,_)|!a.contains_key(*key))
        .map(|(key,v)|json!({"coordinate":key,"original":v})).collect();
    let equal=left_only.is_empty()&&right_only.is_empty();
    out["status"]=json!(if equal{"equal_recorded_syntax"}else{"different_recorded_syntax"});
    out["left_count"]=json!(a.len());out["right_count"]=json!(b.len());
    out["common"]=json!(common);out["left_only"]=json!(left_only);out["right_only"]=json!(right_only);
    out["recorded_answer_equal"]=json!(equal);
    out
}

/// Read the real family and original generic source content digests within
/// one read-only snapshot. No caller-supplied digest, semantic witness or
/// review receipt can be used to pay the bounded recorded-syntax query.
pub fn inspect_recorded_family_parity(config:&DatabaseConfig,family_ref:&str)
    ->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::json;
    use sensiblaw_core::canonical_evidence::ConsumerAdequacyReceipt;
    let mut connection=Client::connect(config.database_url(),NoTls)?;
    let mut tx=connection.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let m=read_manifest(&mut tx,family_ref)?;
    let family=read_family_on_client(&mut tx,&m)?;
    let mut digests=BTreeMap::new();
    for s in &family.projection.sources{
        let (source,_)=crate::generic_source_content_store::load_generic_text_source_on_client(
            &mut tx,&s.observation.source_revision_ref)
            .map_err(PersistedRelationalObservationError::from)?;
        if !s.observation.provenance_refs.contains(&source.content_digest_ref){
            return Err(RelationalFamilyError::ChangedReplay);
        }
        digests.insert(s.selector_ref.clone(),source.content_digest_ref);
    }
    let sources=&family.projection.sources;
    let query_family="query-family:checked-selected-predicate-direct-role-coordinates:v1";
    let bounded_consumer=format!("consumer:recorded-syntax:{family_ref}");
    let mut pairs=Vec::new();
    for (i,left) in sources.iter().enumerate(){
        for right in sources.iter().skip(i+1){
            pairs.push(recorded_syntax_pair(left,right,&digests[&left.selector_ref],&digests[&right.selector_ref]));
        }
    }
    let equal=family.superseded_by.is_none()&&!pairs.is_empty()&&pairs.iter()
        .all(|p|p["recorded_answer_equal"]==true);
    // The exact chart comparison is its own inspectable finite witness.
    // Use the existing adequacy constructor for this declared observed query
    // only. Do not issue RepresentationParityReceipt without actual review.
    let evidence_ref=format!("recorded-syntax-factorisation:{}",digest_bytes(&serde_json::to_vec(&pairs)?));
    let mut adequacy=Vec::new();
    if equal{
        for s in sources{
            let a=ConsumerAdequacyReceipt::new(&s.observation.observation_ref,&bounded_consumer,
                query_family,&evidence_ref,[evidence_ref.as_str()],true,true,None)
                .map_err(|_|RelationalFamilyError::ChangedReplay)?;
            adequacy.push(json!({"representation_ref":a.representation_ref,"consumer_ref":a.consumer_ref,
                "query_family_ref":a.query_family_ref,"admissibility_receipt_ref":a.admissibility_receipt_ref,
                "factorisation_receipt_refs":a.factorisation_receipt_refs,"admissible":a.admissible,
                "consumer_adequate":a.consumer_adequate}));
        }
    }
    tx.commit()?;
    Ok(json!({"schema":"slr.recorded-family-parity.v1","family_ref":family_ref,
        "consumer_ref":bounded_consumer,"query_family_ref":query_family,
        "original_semantic_consumer_ref":family.projection.consumer_ref,
        "superseded_by":family.superseded_by,"pairs":pairs,"all_recorded_answers_equal":equal,
        "factorisation_evidence_ref":evidence_ref,"recorded_consumer_adequacy":adequacy,
        "reviewed_representation_parity_paid":false,"formal_consumer_equivalence_paid":false,
        "semantic_residuals_retained":family.projection.directed_comparisons.iter().map(|p|p.comparison.residuals.len()).sum::<usize>(),
        "candidate_only":true,"source_independence_paid":false,"world_truth_paid":false,"writes_database":false}))
}

#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
pub struct FamilyRevisionTransition{
    pub schema:String,
    pub transition_ref:String,
    pub old_family_ref:String,
    pub new_family_ref:String,
    pub old_selector_ref:String,
    pub new_selector_ref:String,
    pub old_source_revision_ref:String,
    pub new_source_revision_ref:String,
    pub retained_comparison_refs:Vec<String>,
    pub retired_family_comparison_refs:Vec<String>,
    pub new_comparison_refs:Vec<String>,
    pub review_item_ref:String,
    pub candidate_only:bool,
    pub creates_semantic_authority:bool,
}
fn revision_transition(old:&FamilyManifest,new:&FamilyManifest,old_selector:&str,new_selector:&str)
    ->Result<FamilyRevisionTransition,RelationalFamilyError>{
    let a=old.members.iter().find(|s|s.selector_ref==old_selector)
        .ok_or(RelationalFamilyError::InvalidTransition)?;
    let b=new.members.iter().find(|s|s.selector_ref==new_selector)
        .ok_or(RelationalFamilyError::InvalidTransition)?;
    if old.family_ref==new.family_ref||old.consumer_ref!=new.consumer_ref
        ||old.access_constraint_ref!=new.access_constraint_ref
        ||a.source_revision_ref==b.source_revision_ref
        ||old_selector==new_selector
        ||old.members.iter().filter(|s|s.selector_ref!=old_selector).collect::<Vec<_>>()
            !=new.members.iter().filter(|s|s.selector_ref!=new_selector).collect::<Vec<_>>(){
        return Err(RelationalFamilyError::InvalidTransition);
    }
    let x=old.comparison_refs.iter().cloned().collect::<BTreeSet<_>>();
    let y=new.comparison_refs.iter().cloned().collect::<BTreeSet<_>>();
    let n=old.members.len();
    let mut t=FamilyRevisionTransition{
        schema:"itir.relational-family-revision.v1".into(),transition_ref:String::new(),
        old_family_ref:old.family_ref.clone(),new_family_ref:new.family_ref.clone(),
        old_selector_ref:old_selector.into(),new_selector_ref:new_selector.into(),
        old_source_revision_ref:a.source_revision_ref.clone(),new_source_revision_ref:b.source_revision_ref.clone(),
        retained_comparison_refs:x.intersection(&y).cloned().collect(),
        retired_family_comparison_refs:x.difference(&y).cloned().collect(),
        new_comparison_refs:y.difference(&x).cloned().collect(),
        review_item_ref:String::new(),candidate_only:true,creates_semantic_authority:false,
    };
    if n<2||t.retained_comparison_refs.len()!=(n-1)*(n-2)
        ||t.retired_family_comparison_refs.len()!=2*(n-1)||t.new_comparison_refs.len()!=2*(n-1){
        return Err(RelationalFamilyError::InvalidTransition);
    }
    t.transition_ref=format!("relational-family-revision:{}",digest_bytes(&serde_json::to_vec(&t)?));
    t.review_item_ref=format!("review-item:{}",t.transition_ref);
    Ok(t)
}
fn transition_review(t:&FamilyRevisionTransition,consumer:&str)->ReviewItem{
    ReviewItem{
        review_item_ref:t.review_item_ref.clone(),semantic_ref:t.transition_ref.clone(),
        item_kind:ReviewItemKind::SourceCorrespondence,
        reason:"Review a replacement of one selected source revision; not a same-entity or truth assertion".into(),
        provenance_refs:vec![t.old_family_ref.clone(),t.new_family_ref.clone()],
        source_refs:vec![t.old_source_revision_ref.clone(),t.new_source_revision_ref.clone()],
        current_status:ReviewStatus::Pending,
        available_actions:vec![ReviewAction::Accept,ReviewAction::Reject,ReviewAction::Abstain,ReviewAction::OpenSource],
        affected_consumer_refs:vec![consumer.into()],candidate_only:true,creates_semantic_authority:false,
        applicability_promoted:false,claim_truth_promoted:false,
    }
}
fn read_transition(client:&mut impl GenericClient,transition_ref:&str)
    ->Result<FamilyRevisionTransition,RelationalFamilyError>{
    let row=client.query_opt(
        "SELECT old_family_ref,new_family_ref,review_item_ref,packet_sha256,packet_json
         FROM semantic.itir_relational_family_revision WHERE transition_ref=$1",&[&transition_ref])?
        .ok_or(RelationalFamilyError::MissingFamily)?;
    let body:String=row.get(4);
    let t:FamilyRevisionTransition=serde_json::from_str(&body)?;
    if row.get::<_,String>(3)!=digest_bytes(body.as_bytes())||t.transition_ref!=transition_ref
        ||t.old_family_ref!=row.get::<_,String>(0)||t.new_family_ref!=row.get::<_,String>(1)
        ||t.review_item_ref!=row.get::<_,String>(2){
        return Err(RelationalFamilyError::ChangedReplay);
    }
    let old=read_manifest(client,&t.old_family_ref)?;
    let new=read_manifest(client,&t.new_family_ref)?;
    if t!=revision_transition(&old,&new,&t.old_selector_ref,&t.new_selector_ref)?{
        return Err(RelationalFamilyError::ChangedReplay);
    }
    Ok(t)
}
/// Prepare a candidate child from one changed selector. Exact unaffected
/// pair refs survive; old family remains live until explicit S29 review.
pub fn prepare_relational_family_revision(config:&DatabaseConfig,family_ref:&str,
    old_selector:&str,new_selector:&str)->Result<FamilyRevisionTransition,RelationalFamilyError>{
    let mut connection=Client::connect(config.database_url(),NoTls)?;
    let mut tx=connection.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ; SET LOCAL statement_timeout='90000ms'; SET LOCAL lock_timeout='5000ms'")?;
    let t=prepare_relational_family_revision_on_tx(&mut tx,family_ref,old_selector,new_selector)?;
    tx.commit()?;
    Ok(t)
}
fn prepare_relational_family_revision_on_tx(tx:&mut postgres::Transaction<'_>,family_ref:&str,
    old_selector:&str,new_selector:&str)->Result<FamilyRevisionTransition,RelationalFamilyError>{
    let old=read_manifest(tx,family_ref)?;
    if successor(tx,family_ref)?.is_some(){return Err(RelationalFamilyError::InvalidTransition);}
    read_family_on_client(tx,&old)?;
    let mut selectors=old.members.iter().map(|s|s.selector_ref.clone()).collect::<Vec<_>>();
    let slot=selectors.iter_mut().find(|s|s.as_str()==old_selector)
        .ok_or(RelationalFamilyError::InvalidTransition)?;
    *slot=new_selector.into();
    let (consumer,projection)=current_projection(tx,&old.consumer_ref,&old.access_constraint_ref,&selectors)?;
    let new=family_manifest(&projection,&old.access_constraint_ref)?;
    let t=revision_transition(&old,&new,old_selector,new_selector)?;
    materialize_family(tx,&consumer,projection,&old.access_constraint_ref,true)?;
    if successor(tx,&new.family_ref)?.is_some(){return Err(RelationalFamilyError::InvalidTransition);}
    persist_review_projection_on_tx(tx,&transition_review(&t,&old.consumer_ref))?;
    let body=serde_json::to_string(&t)?;
    tx.execute(
        "INSERT INTO semantic.itir_relational_family_revision
         (transition_ref,old_family_ref,new_family_ref,review_item_ref,packet_sha256,packet_json)
         VALUES($1,$2,$3,$4,$5,$6) ON CONFLICT(transition_ref) DO NOTHING",
        &[&t.transition_ref,&t.old_family_ref,&t.new_family_ref,&t.review_item_ref,&digest_bytes(body.as_bytes()),&body])?;
    if read_transition(tx,&t.transition_ref)?!=t{return Err(RelationalFamilyError::ChangedReplay);}
    Ok(t)
}

/// Reentry is distinct from dispatch and identity payment. Reopen existing
/// owners in one snapshot; require an actual acquired revision and receipt,
/// an executable nominated route, an exact GOV declaration and an owned
/// affected selector. No caller-supplied source bytes, graph or answer.
fn acquired_route_declaration_matches(access:crate::AccessDisposition,governance:crate::GovernanceAccessState,
    authority:Option<&str>,controls:&[String],evidence:&[String],constraint:&str,route:&str,receipt:&str)->bool{
    use crate::{AccessDisposition,GovernanceAccessState};
    let declared=match (access,governance){
        (AccessDisposition::Public,GovernanceAccessState::Public)=>true,
        (AccessDisposition::Authorized,GovernanceAccessState::Authorized)=>authority
            .is_some_and(|r|!r.trim().is_empty()&&evidence.iter().any(|e|e==r)),
        _=>false,
    };
    declared&&[constraint,route,receipt].iter().all(|s|!s.trim().is_empty())&&
        controls.iter().any(|s|s==constraint)&&evidence.iter().any(|s|s==route)&&
        evidence.iter().any(|s|s==receipt)
}
fn acquisition_reentry_binding(
    tx:&mut postgres::Transaction<'_>,family_ref:&str,obligation_ref:&str,route_ref:&str,
    governance_ref:&str,old_selector:&str,new_selector:&str,
)->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::json;
    use crate::RecordAvailability;
    let bad=||RelationalFamilyError::AcquisitionReentryBinding;
    let manifest=read_manifest(tx,family_ref)?;
    let family=read_family_on_client(tx,&manifest)?;
    if family.superseded_by.is_some()||old_selector==new_selector{return Err(bad());}
    let queues=family.durable_acquisition_queues.iter().filter(|q|q.obligation.obligation_ref==obligation_ref).collect::<Vec<_>>();
    if queues.len()!=1{return Err(bad());}
    let queue=queues[0];
    let routes=queue.routes.iter().filter(|r|r.route_ref==route_ref).collect::<Vec<_>>();
    if routes.len()!=1||!queue.priority.executable_frontier_route_refs.iter().any(|r|r==route_ref){return Err(bad());}
    let route=routes[0];
    let lifecycle=family.acquisition_lifecycles.iter().find(|l|l.obligation_ref==obligation_ref).ok_or_else(bad)?;
    let update=lifecycle.terminal_update.as_ref().ok_or_else(bad)?;
    let reopening=lifecycle.reopening.as_ref().ok_or_else(bad)?;
    if lifecycle.effective_availability!=RecordAvailability::Present||
        update.after!=RecordAvailability::Present||update.before!=RecordAvailability::NotLocated||
        update.obligation_ref!=obligation_ref||reopening.creates_semantic_authority{return Err(bad());}
    let revision=update.acquired_source_revision_ref.as_deref().ok_or_else(bad)?;
    if reopening.changed_source_revision_ref!=revision||manifest.members.iter().any(|m|m.source_revision_ref==revision){
        return Err(bad());
    }
    let pair=family.projection.directed_comparisons.iter().find(|p|p.comparison.comparison_ref==queue.obligation.comparison_ref).ok_or_else(bad)?;
    if pair.left_selector_ref!=old_selector&&pair.right_selector_ref!=old_selector{return Err(bad());}
    let affected=reopening.directly_affected_refs.iter().chain(&reopening.transitively_affected_refs)
        .map(String::as_str).collect::<BTreeSet<_>>();
    if !affected.contains(obligation_ref)||!affected.contains(pair.comparison.comparison_ref.as_str())||
        reopening.unrelated_refs_not_reopened.iter().any(|r|affected.contains(r.as_str())){return Err(bad());}
    let governance=crate::workbench_projection::governance_control_case_store::load_inv_governance_for_queue_on_client(tx,governance_ref,queue)?;
    if !acquired_route_declaration_matches(route.access_disposition,governance.access_state,
        route.authority_receipt_ref.as_deref(),&governance.control_refs,&governance.evidence_refs,
        &queue.obligation.authority_or_access_constraint_ref,route_ref,&update.acquisition_receipt_ref){return Err(bad());}
    let (source,_)=crate::generic_source_content_store::load_generic_text_source_on_client(tx,revision)
        .map_err(|_|bad())?;
    if source.acquisition_receipt_ref!=update.acquisition_receipt_ref||
        source.source_revision_ref!=revision||!source.candidate_only||source.creates_semantic_authority||
        source.applicability_promoted||source.claim_truth_promoted{return Err(bad());}
    let mut refs=manifest.members.iter().map(|m|m.selector_ref.clone()).collect::<Vec<_>>();
    let slot=refs.iter_mut().find(|r|r.as_str()==old_selector).ok_or_else(bad)?;
    *slot=new_selector.into();
    let (_,child)=current_projection(tx,&manifest.consumer_ref,&manifest.access_constraint_ref,&refs)?;
    let selected=child.sources.iter().find(|s|s.selector_ref==new_selector).ok_or_else(bad)?;
    if selected.observation.source_revision_ref!=revision||
        !selected.observation.provenance_refs.contains(&source.content_digest_ref)||
        !selected.observation.provenance_refs.contains(&source.acquisition_receipt_ref){return Err(bad());}
    let child_manifest=family_manifest(&child,&manifest.access_constraint_ref)?;
    let transition=revision_transition(&manifest,&child_manifest,old_selector,new_selector)?;
    let binding=json!({"schema":"slr.acquired-family-reentry-binding.v1","family_ref":family_ref,
        "consumer_ref":manifest.consumer_ref,"obligation":queue.obligation,"route":route,
        "governance_declaration":governance,"acquisition_update":update,"reopening":reopening,
        "source":{"revision":source.source_revision_ref,"source_ref":source.source_ref,
            "document_ref":source.document_ref,"content_digest_ref":source.content_digest_ref,
            "acquisition_receipt_ref":source.acquisition_receipt_ref,"provider_ref":source.provider_ref},
        "replacement_observation":selected,"proposed_transition":transition,
        "candidate_only":true,"access_authority_verified":false,"identity_paid":false,
        "formal_consumer_equivalence_paid":false,"world_truth_paid":false});
    let hash=digest_bytes(&serde_json::to_vec(&binding)?);
    Ok(json!({"schema":"slr.acquired-family-reentry-preflight.v1","binding_digest":hash,
        "binding":binding,"requires_transition_review":true,"writes_database":false}))
}
pub fn inspect_acquired_family_reentry(config:&DatabaseConfig,family_ref:&str,obligation_ref:&str,
    route_ref:&str,governance_ref:&str,old_selector:&str,new_selector:&str)
    ->Result<serde_json::Value,RelationalFamilyError>{
    let mut connection=Client::connect(config.database_url(),NoTls)?;
    let mut tx=connection.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let value=acquisition_reentry_binding(&mut tx,family_ref,obligation_ref,route_ref,governance_ref,old_selector,new_selector)?;
    tx.commit()?;
    Ok(value)
}
/// Prepare, do not publish, the exact candidate child. Freshly reopen the
/// bound source, GOV, INV and REL observations before any mutation. Existing
/// S29 transition review remains the publication owner.
pub fn prepare_acquired_family_reentry(config:&DatabaseConfig,family_ref:&str,obligation_ref:&str,
    route_ref:&str,governance_ref:&str,old_selector:&str,new_selector:&str,expected:&str)
    ->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::json;
    let mut connection=Client::connect(config.database_url(),NoTls)?;
    let mut tx=connection.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE; SET LOCAL statement_timeout='90000ms'; SET LOCAL lock_timeout='5000ms'")?;
    let preflight=acquisition_reentry_binding(&mut tx,family_ref,obligation_ref,route_ref,governance_ref,old_selector,new_selector)?;
    if preflight["binding_digest"]!=expected{return Err(RelationalFamilyError::ChangedReplay);}
    let transition=prepare_relational_family_revision_on_tx(&mut tx,family_ref,old_selector,new_selector)?;
    if serde_json::to_value(&transition)?!=preflight["binding"]["proposed_transition"]{return Err(RelationalFamilyError::ChangedReplay);}
    // Retain this additional review coordinate in the existing S29 owner.
    // It describes the acquisition evidence, not permission or semantic truth.
    let evidence_item=ReviewItem{
        review_item_ref:format!("review-item:acquired-reentry:{expected}"),
        semantic_ref:format!("acquired-reentry:{expected}"),item_kind:ReviewItemKind::SourceCorrespondence,
        reason:"Inspect acquired evidence and its exact candidate replacement; no identity or access authority inferred".into(),
        provenance_refs:vec![obligation_ref.into(),route_ref.into(),governance_ref.into(),
            transition.transition_ref.clone(),expected.into()],
        source_refs:vec![transition.old_source_revision_ref.clone(),transition.new_source_revision_ref.clone()],
        current_status:ReviewStatus::Pending,
        available_actions:vec![ReviewAction::Accept,ReviewAction::Reject,ReviewAction::Abstain,ReviewAction::OpenSource],
        affected_consumer_refs:vec![preflight["binding"]["consumer_ref"].as_str().ok_or(RelationalFamilyError::AcquisitionReentryBinding)?.into()],
        candidate_only:true,creates_semantic_authority:false,applicability_promoted:false,claim_truth_promoted:false,
    };
    let review=persist_review_projection_on_tx(&mut tx,&evidence_item)?;
    tx.commit()?;
    Ok(json!({"schema":"slr.acquired-family-reentry-prepared.v1","preflight":preflight,
        "transition":transition,"acquisition_evidence_review_item_ref":review.review_item_ref,
        "requires_transition_review":true,"publishes_revision":false,"executes_acquisition":false,
        "access_authority_verified":false,"identity_paid":false,"formal_consumer_equivalence_paid":false,
        "world_truth_paid":false,"candidate_only":true,"writes_database":true}))
}


/// Acquisition availability is a distinct proposition from the meaning of
/// the acquired source. Bind the existing provider replay envelope to the
/// actual durable source revision and exact INV/GOV owner before recording
/// a present record. No caller-provided graph, semantic answer or route grant.
fn family_acquisition_arrival_on_tx(tx:&mut postgres::Transaction<'_>,family_ref:&str,obligation_ref:&str,
    executable_route_ref:&str,governance_ref:&str,source_revision:&str,replay:&serde_json::Value,
    expected:Option<&str>,commit:bool)->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::json;
    use crate::{AcquisitionUpdate,RecordAvailability};
    let bad=||RelationalFamilyError::AcquisitionReentryBinding;
    let manifest=read_manifest(tx,family_ref)?;
    let family=read_family_on_client(tx,&manifest)?;
    if family.superseded_by.is_some()||manifest.members.iter().any(|m|m.source_revision_ref==source_revision){return Err(bad());}
    let queue=family.durable_acquisition_queues.iter().find(|q|q.obligation.obligation_ref==obligation_ref).ok_or_else(bad)?;
    let route=queue.routes.iter().find(|r|r.route_ref==executable_route_ref).ok_or_else(bad)?;
    let raw=&replay["replay"];
    let hash=digest_bytes(&serde_json::to_vec(raw)?);
    let receipt=format!("acquisition:gwb-family-name:{hash}");
    if replay["acquisition_receipt_ref"]!=receipt||replay["candidate_only"]!=true||replay["writes_database"]!=false||
        raw["schema"]!="slr.family-name-acquisition-replay.v2"||raw["family_ref"]!=family_ref||
        raw["obligation_ref"]!=obligation_ref||raw["raw_manifestation_replay_checked"]!=true||
        raw["network_origin_authenticated"]!=false||raw["access_authority_verified"]!=false||
        raw["candidate_only"]!=true||raw["identity_paid"]!=false||raw["world_truth_paid"]!=false||
        raw["declared_access_scope"]!=queue.obligation.authority_or_access_constraint_ref{return Err(bad());}
    // The executable route must be the original route or a separately
    // authorized immutable derivative of that exact demand/genealogy.
    let original=queue.routes.iter().find(|r|raw["route_ref"]==r.route_ref).ok_or_else(bad)?;
    if original.source_locator_ref!=route.source_locator_ref||
        original.provenance_genealogy_ref!=route.provenance_genealogy_ref||
        raw["demand"]["demand_ref"]!=route.source_locator_ref||
        !queue.priority.executable_frontier_route_refs.iter().any(|r|r==executable_route_ref){
        return Err(bad());
    }
    let governance=crate::workbench_projection::governance_control_case_store::load_inv_governance_for_queue_on_client(tx,governance_ref,queue)?;
    if !acquired_route_declaration_matches(route.access_disposition,governance.access_state,
        route.authority_receipt_ref.as_deref(),&governance.control_refs,&governance.evidence_refs,
        &queue.obligation.authority_or_access_constraint_ref,executable_route_ref,&receipt)||
        !governance.evidence_refs.contains(&original.route_ref){return Err(bad());}
    let (source,text)=crate::generic_source_content_store::load_generic_text_source_on_client(tx,source_revision).map_err(|_|bad())?;
    if source.source_revision_ref!=source_revision||source.acquisition_receipt_ref!=receipt||
        source.source_ref!=raw["source_ref"].as_str().ok_or_else(bad)?||
        source.provider_ref!=raw["provider_ref"].as_str().ok_or_else(bad)?||
        source.source_family_ref!="wiki"||source.content_digest_ref!=raw["canonical_prose_digest_ref"].as_str().ok_or_else(bad)?||
        source.content_digest_ref!=digest_bytes(text.as_bytes())||
        !source.candidate_only||source.creates_semantic_authority||source.applicability_promoted||source.claim_truth_promoted{
        return Err(bad());
    }
    let update=AcquisitionUpdate{obligation_ref:obligation_ref.into(),before:RecordAvailability::NotLocated,
        after:RecordAvailability::Present,acquired_source_revision_ref:Some(source_revision.into()),acquisition_receipt_ref:receipt.clone()};
    let life=family.acquisition_lifecycles.iter().find(|l|l.obligation_ref==obligation_ref).ok_or_else(bad)?;
    if life.terminal_update.as_ref().is_some_and(|u|u!=&update){return Err(bad());}
    // The raw replay must retain the exact original nomination inverse,
    // not just a caller-provided demand ID that happens to match a route.
    // Empty pair evidence deliberately makes this a recorded-coordinate
    // check, independent of any meaning-level referee.
    let closure=family_closure_on_tx(tx,family_ref,"query:family-arrival:original-nomination:v2",&[],false,None)?;
    let nomination=&raw["original_nomination_binding"];
    let checked=check_blocked_name_nomination_with_terminal(&closure,nomination,original,Some(&update))?;
    if checked!=queue.obligation{return Err(bad());}
    let demand=verify_selected_name_demand_on_tx(tx,&closure,nomination,original)?;
    if demand!=raw["demand"]{return Err(bad());}
    // Reopen the affected directed comparison and exact reciprocal coordinate
    // orbits. Do not retire either original selection or any other pair.
    let orbits=reciprocal_residual_orbits(&family)?;
    let mut affected_comparisons=BTreeSet::from([queue.obligation.comparison_ref.clone()]);
    for o in &orbits{
        let members=o["members"].as_array().ok_or_else(bad)?;
        if members.iter().any(|m|m["obligation"]["obligation_ref"]==obligation_ref){
            for m in members{
                affected_comparisons.insert(m["comparison_ref"].as_str().ok_or_else(bad)?.to_owned());
            }
        }
    }
    let mut graph=BTreeSet::<(String,String)>::new();
    let mut universe=BTreeSet::new();
    for p in &family.projection.directed_comparisons{
        let c=&p.comparison.comparison_ref;
        universe.insert(c.clone());
        if affected_comparisons.contains(c){graph.insert((source_revision.into(),c.clone()));}
    }
    for d in &family.projection.acquisition_demands{
        universe.insert(d.obligation.obligation_ref.clone());
        graph.insert((d.obligation.comparison_ref.clone(),d.obligation.obligation_ref.clone()));
    }
    let edges=graph.into_iter().collect::<Vec<_>>();
    let universe=universe.into_iter().collect::<Vec<_>>();
    let graph_ref=format!("family-arrival-graph:{}",digest_bytes(&serde_json::to_vec(&(&manifest.family_ref,&edges,&universe))?));
    let reopening=selective_reopening(source_revision,&graph_ref,&edges,&universe)?;
    let binding=json!({"family_ref":family_ref,"consumer_ref":manifest.consumer_ref,"obligation":queue.obligation,
        "original_route":original,"executable_route":route,"governance_declaration":governance,
        "source_revision_ref":source_revision,"source_content_digest_ref":source.content_digest_ref,
        "provider_replay_ref":receipt,"original_nomination_binding":nomination,
        "original_name_producer_reopened":true,
        "update":update,"reopening":reopening,"dependency_graph_ref":graph_ref,
        "candidate_only":true,"access_authority_verified":false,"network_origin_authenticated":false,
        "identity_paid":false,"world_truth_paid":false});
    let binding_digest=digest_bytes(&serde_json::to_vec(&binding)?);
    if let Some(expected)=expected{if expected!=binding_digest{return Err(RelationalFamilyError::ChangedReplay);}}
    if commit{
        if expected.is_none(){return Err(bad());}
        let recorded=crate::investigation_acquisition_store::persist_acquisition_update_on_tx(tx,&update,&graph_ref,&edges,&universe)?;
        if recorded.as_ref()!=Some(&reopening){return Err(RelationalFamilyError::ChangedReplay);}
        let item=ReviewItem{review_item_ref:format!("review-item:family-arrival:{binding_digest}"),
            semantic_ref:format!("family-arrival:{binding_digest}"),item_kind:ReviewItemKind::ResearchAcquisition,
            reason:"Review exact arrived source evidence; no identity or authority inferred".into(),
            provenance_refs:vec![family_ref.into(),obligation_ref.into(),original.route_ref.clone(),executable_route_ref.into(),
                governance_ref.into(),receipt,binding_digest.clone()],
            source_refs:std::iter::once(source_revision.to_owned()).chain(queue.obligation.source_revision_refs.iter().cloned()).collect(),
            current_status:ReviewStatus::Pending,available_actions:vec![ReviewAction::Accept,ReviewAction::Reject,ReviewAction::Abstain,ReviewAction::OpenSource],
            affected_consumer_refs:vec![manifest.consumer_ref.clone()],candidate_only:true,creates_semantic_authority:false,
            applicability_promoted:false,claim_truth_promoted:false};
        persist_review_projection_on_tx(tx,&item)?;
    }
    Ok(json!({"schema":"slr.family-acquisition-arrival.v1","binding_digest":binding_digest,"binding":binding,
        "acquisition_recorded":commit,"record_availability_only":true,"original_sources_retained":true,
        "candidate_only":true,"semantic_residual_paid":false,"identity_paid":false,"world_truth_paid":false,
        "writes_database":commit}))
}
pub fn record_family_acquisition_arrival(config:&DatabaseConfig,family_ref:&str,obligation_ref:&str,
    route_ref:&str,governance_ref:&str,source_revision:&str,replay:&serde_json::Value,
    expected:Option<&str>,commit:bool)->Result<serde_json::Value,RelationalFamilyError>{
    let mut client=Client::connect(config.database_url(),NoTls)?;
    let mut tx=client.transaction()?;
    if commit{tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE; SET LOCAL statement_timeout='90000ms'; SET LOCAL lock_timeout='5000ms'")?;}
    else{tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE READ ONLY; SET LOCAL statement_timeout='90000ms'")?;}
    let packet=family_acquisition_arrival_on_tx(&mut tx,family_ref,obligation_ref,route_ref,governance_ref,source_revision,replay,expected,commit)?;
    tx.commit()?;
    Ok(packet)
}
/// Restriction of an acquired-source extension must be the exact original
/// directed family, not just an equal number of comparison references.
/// Global meet/synthesis may change; original observations, directed signed
/// comparisons and their acquisition residual occurrences may not.
fn verify_acquired_extension_restriction(
    parent:&RelationalFamilyProjection, child:&RelationalFamilyProjection, added:&str,
)->Result<(),RelationalFamilyError>{
    let bad=||RelationalFamilyError::ChangedReplay;
    let n=parent.sources.len();
    if child.consumer_ref!=parent.consumer_ref || child.sources.len()!=n+1 ||
        parent.sources.iter().any(|s|s.selector_ref==added) ||
        child.sources.iter().filter(|s|s.selector_ref==added).count()!=1 ||
        !parent.sources.iter().all(|s|child.sources.contains(s)) {
        return Err(bad());
    }
    let old=parent.sources.iter().map(|s|s.selector_ref.as_str()).collect::<BTreeSet<_>>();
    let restricted=child.directed_comparisons.iter().filter(|p|
        old.contains(p.left_selector_ref.as_str()) && old.contains(p.right_selector_ref.as_str())
    ).collect::<Vec<_>>();
    if restricted.len()!=parent.directed_comparisons.len() ||
        !parent.directed_comparisons.iter().all(|p|restricted.iter().filter(|q|**q==p).count()==1) {
        return Err(bad());
    }
    let star=child.directed_comparisons.iter().filter(|p|
        p.left_selector_ref==added || p.right_selector_ref==added
    ).collect::<Vec<_>>();
    if star.len()!=2*n || child.directed_comparisons.len()!=restricted.len()+star.len() ||
        !old.iter().all(|s|
            star.iter().filter(|p|p.left_selector_ref.as_str()==*s && p.right_selector_ref==added).count()==1 &&
            star.iter().filter(|p|p.right_selector_ref.as_str()==*s && p.left_selector_ref==added).count()==1
        ) { return Err(bad()); }
    let old_refs=parent.directed_comparisons.iter().map(|p|p.comparison.comparison_ref.as_str()).collect::<BTreeSet<_>>();
    let retained=child.acquisition_demands.iter().filter(|d|old_refs.contains(d.obligation.comparison_ref.as_str())).collect::<Vec<_>>();
    if retained.len()!=parent.acquisition_demands.len() ||
        !parent.acquisition_demands.iter().all(|d|retained.iter().filter(|r|**r==d).count()==1) {
        return Err(bad());
    }
    Ok(())
}

/// An acquired third source is an additional view, not a replacement
/// revision of either original. Keep all original comparisons and build
/// exactly the new directed star, through the existing family owner.
pub fn prepare_acquired_family_extension(config:&DatabaseConfig,family_ref:&str,obligation_ref:&str,
    new_selector:&str,expected:Option<&str>,commit:bool)->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::json;
    let bad=||RelationalFamilyError::AcquisitionReentryBinding;
    let mut client=Client::connect(config.database_url(),NoTls)?;
    let mut tx=client.transaction()?;
    if commit{tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE; SET LOCAL statement_timeout='90000ms'; SET LOCAL lock_timeout='5000ms'")?;}
    else{tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE READ ONLY; SET LOCAL statement_timeout='90000ms'")?;}
    let parent=read_manifest(&mut tx,family_ref)?;
    let original=read_family_on_client(&mut tx,&parent)?;
    if original.superseded_by.is_some()||parent.members.len()>=10||parent.members.iter().any(|m|m.selector_ref==new_selector){return Err(bad());}
    let life=original.acquisition_lifecycles.iter().find(|l|l.obligation_ref==obligation_ref).ok_or_else(bad)?;
    let update=life.terminal_update.as_ref().ok_or_else(bad)?;
    let reopening=life.reopening.as_ref().ok_or_else(bad)?;
    if life.effective_availability!=crate::RecordAvailability::Present||reopening.creates_semantic_authority{return Err(bad());}
    let revision=update.acquired_source_revision_ref.as_deref().ok_or_else(bad)?;
    let (source,_)=crate::generic_source_content_store::load_generic_text_source_on_client(&mut tx,revision).map_err(|_|bad())?;
    if source.acquisition_receipt_ref!=update.acquisition_receipt_ref||source.source_revision_ref!=revision{return Err(bad());}
    let refs=parent.members.iter().map(|m|m.selector_ref.clone()).chain(std::iter::once(new_selector.into())).collect::<Vec<_>>();
    let (consumer,projection)=current_projection(&mut tx,&parent.consumer_ref,&parent.access_constraint_ref,&refs)?;
    verify_acquired_extension_restriction(&original.projection,&projection,new_selector)?;
    let new=family_manifest(&projection,&parent.access_constraint_ref)?;
    let selector=projection.sources.iter().find(|s|s.selector_ref==new_selector).ok_or_else(bad)?;
    if selector.observation.source_revision_ref!=revision||
        !selector.observation.provenance_refs.contains(&source.acquisition_receipt_ref)||
        !selector.observation.provenance_refs.contains(&source.content_digest_ref){return Err(bad());}
    let before=parent.comparison_refs.iter().cloned().collect::<BTreeSet<_>>();
    let after=new.comparison_refs.iter().cloned().collect::<BTreeSet<_>>();
    if !before.is_subset(&after)||after.len()-before.len()!=2*parent.members.len()||
        !parent.members.iter().all(|m|new.members.contains(m))||
        new.members.len()!=parent.members.len()+1{return Err(bad());}
    let binding=json!({"parent_family_ref":family_ref,"extended_family_ref":new.family_ref,
        "consumer_ref":parent.consumer_ref,"obligation_ref":obligation_ref,"acquisition_update":update,
        "reopening":reopening,"new_selector_ref":new_selector,"new_source_revision_ref":revision,
        "retained_comparison_refs":before,"new_comparison_refs":after.difference(&before).collect::<Vec<_>>(),
        "original_members_retained":true,"original_family_retired":false,
        "exact_original_directed_restriction_checked":true,
        "transfers_prior_pair_licences":false,"candidate_only":true,"identity_paid":false,"world_truth_paid":false});
    let digest=digest_bytes(&serde_json::to_vec(&binding)?);
    if let Some(expected)=expected{if expected!=digest{return Err(RelationalFamilyError::ChangedReplay);}}
    let item=ReviewItem{review_item_ref:format!("review-item:family-extension:{digest}"),
        semantic_ref:format!("family-extension:{digest}"),item_kind:ReviewItemKind::SourceCorrespondence,
        reason:"Review an additional acquired source view; original selections and all old pairs remain retained".into(),
        provenance_refs:vec![family_ref.into(),new.family_ref.clone(),obligation_ref.into(),update.acquisition_receipt_ref.clone(),digest.clone()],
        source_refs:refs.iter().filter_map(|s|projection.sources.iter().find(|x|&x.selector_ref==s).map(|x|x.observation.source_revision_ref.clone())).collect(),
        current_status:ReviewStatus::Pending,available_actions:vec![ReviewAction::Accept,ReviewAction::Reject,ReviewAction::Abstain,ReviewAction::OpenSource],
        affected_consumer_refs:vec![parent.consumer_ref.clone()],candidate_only:true,creates_semantic_authority:false,
        applicability_promoted:false,claim_truth_promoted:false};
    let prepared=if commit{
        if expected.is_none(){return Err(bad());}
        let child=materialize_family(&mut tx,&consumer,projection,&parent.access_constraint_ref,true)?;
        if child.family_ref!=new.family_ref||child.superseded_by.is_some(){return Err(bad());}
        verify_acquired_extension_restriction(&original.projection,&child.projection,new_selector)?;
        // The existing pair owners are shared with the child. Check their
        // durable records and acquisition/review lifecycle, not a new copy.
        if !original.durable_comparisons.iter().all(|p|child.durable_comparisons.contains(p)) ||
            !original.durable_acquisition_queues.iter().all(|p|child.durable_acquisition_queues.contains(p)) ||
            !original.acquisition_lifecycles.iter().all(|p|child.acquisition_lifecycles.contains(p)) ||
            !original.residual_review_items.iter().all(|p|child.residual_review_items.contains(p)) {
            return Err(RelationalFamilyError::ChangedReplay);
        }
        Some(persist_review_projection_on_tx(&mut tx,&item)?)
    }else{load_review_item_with_client(&mut tx,&item.review_item_ref)?};
    let status=if let Some(r)=prepared{
        if !same_review_projection_shape(&canonical_review_item_for_persistence(item.clone()),&r){return Err(bad());}
        review_status_tag(r.current_status)
    }else{"not_prepared"};
    let result=json!({"schema":"slr.acquired-family-extension.v1","binding_digest":digest,"binding":binding,
        "review_item_ref":item.review_item_ref,"review_status":status,"requires_candidate_review":true,
        "publishes_or_supersedes_original_family":false,"candidate_only":true,"world_truth_paid":false,"writes_database":commit});
    tx.commit()?;
    Ok(result)
}

/// A local S29 candidate review can retire an old *family selection*,
/// without deleting any source, pair, evidence, or governed L3 derivation.

/// Exact candidate-publication frontier, including all original protection
/// owners, both immutable families, and the actual S29 review history.
/// This is not a new legal authority or a complete global registry.
fn revision_publication_frontier_on_tx(tx:&mut postgres::Transaction<'_>,t:&FamilyRevisionTransition,
    old:&PersistedRelationalFamily,new:&PersistedRelationalFamily)
    ->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::json;
    let old_protection=operator_protection_on_tx(tx,old)?;
    let new_protection=operator_protection_on_tx(tx,new)?;
    let body=json!({"schema":"slr.family-publication-frontier.v1","transition":t,
        "old_family":old,"new_family":new,"old_protection":old_protection,
        "new_protection":new_protection,"promotion_authorized":false});
    let digest=context_digest("slr.family-publication-frontier.v1",&body)?;
    Ok(json!({"frontier":body,"frontier_sha256":digest,"writes_database":false}))
}

pub fn inspect_family_publication_frontier(config:&DatabaseConfig,transition:&str)
    ->Result<serde_json::Value,RelationalFamilyError>{
    let mut db=Client::connect(config.database_url(),NoTls)?;
    let mut tx=db.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let t=read_transition(&mut tx,transition)?;
    let old=read_manifest(&mut tx,&t.old_family_ref)?;
    let new=read_manifest(&mut tx,&t.new_family_ref)?;
    require_operator_scope(&mut tx,&old)?;
    require_operator_scope(&mut tx,&new)?;
    let old=read_family_on_client(&mut tx,&old)?;
    let new=read_family_on_client(&mut tx,&new)?;
    let result=revision_publication_frontier_on_tx(&mut tx,&t,&old,&new)?;
    tx.commit()?;Ok(result)
}

pub fn publish_guarded_family_revision(config:&DatabaseConfig,transition:&str,expected:&str)
    ->Result<FamilyRevisionTransition,RelationalFamilyError>{
    publish_relational_family_revision_inner(config,transition,Some(expected))
}

pub fn publish_relational_family_revision(config:&DatabaseConfig,transition_ref:&str)
    ->Result<FamilyRevisionTransition,RelationalFamilyError>{
    publish_relational_family_revision_inner(config,transition_ref,None)
}

fn publish_relational_family_revision_inner(config:&DatabaseConfig,transition_ref:&str,expected:Option<&str>)
    ->Result<FamilyRevisionTransition,RelationalFamilyError>{
    let mut connection=Client::connect(config.database_url(),NoTls)?;
    let mut tx=connection.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE; SET LOCAL statement_timeout='90000ms'; SET LOCAL lock_timeout='5000ms'")?;
    let t=read_transition(&mut tx,transition_ref)?;
    // Stable row locks; both the parent and child must remain unsuperseded,
    // except an exact replay of this same accepted transition.
    let mut keys=vec![t.old_family_ref.clone(),t.new_family_ref.clone()];keys.sort();
    for k in keys{tx.query_one("SELECT family_ref FROM semantic.itir_relational_family WHERE family_ref=$1 FOR UPDATE",&[&k])?;}
    let old=read_manifest(&mut tx,&t.old_family_ref)?;
    let new=read_manifest(&mut tx,&t.new_family_ref)?;
    require_operator_scope(&mut tx,&old)?;
    require_operator_scope(&mut tx,&new)?;
    tx.query_one("SELECT review_item_ref FROM semantic.review_item WHERE review_item_ref=$1 FOR UPDATE",&[&t.review_item_ref])?;
    let item=inspect_review(&mut tx,&transition_review(&t,&old.consumer_ref))?;
    if item.current_status!=ReviewStatus::Accepted{return Err(RelationalFamilyError::ReviewRequired);}
    // Accepted status must have an actual non-promoting S29 command receipt.
    let accepted=tx.query_one(
        "SELECT EXISTS(SELECT 1 FROM semantic.review_receipt WHERE review_item_ref=$1
          AND semantic_ref=$2 AND action_ref='accept' AND effect_ref='status_changed'
          AND effect_value_ref='accepted' AND candidate_only AND NOT creates_semantic_authority
          AND NOT applicability_promoted AND NOT claim_truth_promoted)",&[&t.review_item_ref,&t.transition_ref])?
        .get::<_,bool>(0);
    if !accepted{return Err(RelationalFamilyError::ReviewRequired);}
    let old_family=read_family_on_client(&mut tx,&old)?;
    let new_family=read_family_on_client(&mut tx,&new)?;
    if let Some(next)=successor(&mut tx,&t.old_family_ref)?{
        if next!=t.new_family_ref{return Err(RelationalFamilyError::InvalidTransition);}
        let prior:String=tx.query_one("SELECT transition_ref FROM semantic.itir_relational_family_successor WHERE old_family_ref=$1",&[&t.old_family_ref])?.get(0);
        if prior!=t.transition_ref{return Err(RelationalFamilyError::InvalidTransition);}
        tx.commit()?;return Ok(t);
    }
    if successor(&mut tx,&t.new_family_ref)?.is_some(){return Err(RelationalFamilyError::InvalidTransition);}
    // New guarded callers must bind the complete observed prestate.
    // Preserve the legacy candidate publication API for existing callers;
    // it still performs mandatory preservation, not optimistic CAS.
    let expected=expected.ok_or(RelationalFamilyError::GuardRequired)?;
    let actual=revision_publication_frontier_on_tx(&mut tx,&t,&old_family,&new_family)?;
    if actual["frontier_sha256"]!=expected{return Err(RelationalFamilyError::ChangedReplay);}
    // Mandatory historical preservation at the original publication owner,
    // on the same transaction as the successor write and review gate.
    archive_operator_history_on_tx(&mut tx,&old_family,None,"family_revision_before",&t.transition_ref)?;
    archive_operator_history_on_tx(&mut tx,&new_family,None,"family_revision_candidate",&t.transition_ref)?;
    tx.execute("INSERT INTO semantic.itir_relational_family_successor
      (old_family_ref,transition_ref,new_family_ref) VALUES($1,$2,$3)",
        &[&t.old_family_ref,&t.transition_ref,&t.new_family_ref])?;
    if successor(&mut tx,&t.old_family_ref)?.as_deref()!=Some(t.new_family_ref.as_str()){
        return Err(RelationalFamilyError::ChangedReplay);
    }
    tx.commit()?;
    Ok(t)
}

/// Load the exact prepared candidate review coordinate for existing S29 UI.
pub fn inspect_relational_family_revision(config:&DatabaseConfig,transition_ref:&str)
    ->Result<FamilyRevisionTransition,RelationalFamilyError>{
    let mut connection=Client::connect(config.database_url(),NoTls)?;
    let mut tx=connection.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let t=read_transition(&mut tx,transition_ref)?;
    tx.commit()?;
    Ok(t)
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{RelationalSourceFamily,ObservationContext,LicensedAlignment,AlignmentDirection,
        ComparisonFinding,ResidualKind};
    fn source(id:&str,predicate:&str,polarity:Polarity)->SelectedRelationalSource{
        SelectedRelationalSource{selector_ref:format!("selector:{id}"),observation:RelationalObservation{
            observation_ref:format!("obs:{id}"),source_revision_ref:format!("rev:{id}"),
            source_family:RelationalSourceFamily::Wikipedia,source_span_ref:format!("span:{id}"),
            parser_or_producer_ref:"parser".into(),predicate_candidate_ref:predicate.into(),
            role_bindings:vec![],role_type_hypotheses:vec![],context:ObservationContext::default(),
            candidate_type_refs:vec![],provenance_refs:vec![format!("prov:{id}")],native_metadata_refs:vec![],
            polarity,candidate_only:true,creates_semantic_authority:false,claim_truth_promoted:false}}
    }
    fn consumer()->RelationalConsumer{
        RelationalConsumer{consumer_ref:"query".into(),permitted_source_families:vec![RelationalSourceFamily::Wikipedia],
            required_roles:vec![],required_role_types:vec![],compare_scope:false,compare_time:false,
            compare_modality:false,compare_quantifier:false,compare_attribution:false,compare_ontology:false,
            compare_language:false,predicate_alignments:vec![],role_alignments:vec![],filler_alignments:vec![],type_alignments:vec![]}
    }
    #[test]
    fn blocked_nomination_rejects_forged_digest_and_authority(){
        use serde_json::json;
        use crate::{AcquisitionRouteCandidate,AccessDisposition,EvidenceIndependence,DuplicateRelation};
        let binding=json!({"family_ref":"f","consumer_ref":"q","obligation_ref":"o","demand_ref":"d"});
        let closure=json!({"family_ref":"f","consumer_ref":"q","sources":[],"review_rows":[]});
        let hash=format!("{:x}",Sha256::digest(serde_json::to_vec(&binding).unwrap()));
        let mut route=AcquisitionRouteCandidate{
            route_ref:format!("route:gwb-family-name:sha256:{hash}"),obligation_ref:"o".into(),
            route_description:"candidate".into(),source_locator_ref:"d".into(),
            access_disposition:AccessDisposition::RequiresAuthorization,authority_receipt_ref:None,
            provenance_genealogy_ref:format!("source-demand-binding:sha256:{hash}"),
            independence:EvidenceIndependence::Unknown,independence_receipt_ref:None,
            duplicate_relation:DuplicateRelation::Unknown,information_gain:0,dependency_closure_impact:0,
            residual_coverage:0,provenance_novelty:0,acquisition_cost:1,
            axis_estimation_receipt_ref:format!("unestimated-gwb-lookup:sha256:{hash}"),
            candidate_only:true,creates_acquisition_authority:false};
        assert!(check_blocked_name_nomination(&closure,&binding,&route).is_err()); // no original witness
        route.access_disposition=AccessDisposition::Public;
        assert!(check_blocked_name_nomination(&closure,&binding,&route).is_err());
        route.route_ref="forged".into();
        assert!(check_blocked_name_nomination(&closure,&binding,&route).is_err());
    }
    #[test]
    fn acquired_extension_restricts_to_original_signed_pairs_and_demands(){
        let q=consumer();
        let a=source("a","p",Polarity::Supports);
        let b=source("b","different",Polarity::Counters);
        let d=source("d","p",Polarity::Undetermined);
        let old=project_relational_family(&[a.clone(),b.clone()],&q,"review").unwrap();
        let child=project_relational_family(&[d,a,b],&q,"review").unwrap();
        assert!(verify_acquired_extension_restriction(&old,&child,"selector:d").is_ok());
        let mut changed=child.clone();
        let pair=changed.directed_comparisons.iter_mut().find(|p|
            p.left_selector_ref=="selector:a" && p.right_selector_ref=="selector:b").unwrap();
        pair.source_polarity_class=SourcePolarityClass::BothUnknown;
        assert!(verify_acquired_extension_restriction(&old,&changed,"selector:d").is_err());
        let mut missing=child.clone();
        missing.directed_comparisons.retain(|p|!(p.left_selector_ref=="selector:d" && p.right_selector_ref=="selector:a"));
        assert!(verify_acquired_extension_restriction(&old,&missing,"selector:d").is_err());
        let mut altered=child.clone();
        altered.sources.iter_mut().find(|s|s.selector_ref=="selector:a").unwrap().observation.polarity=Polarity::Undetermined;
        assert!(verify_acquired_extension_restriction(&old,&altered,"selector:d").is_err());
        if let Some(demand)=old.acquisition_demands.first(){
            let mut omitted=child.clone();
            omitted.acquisition_demands.retain(|d|d.obligation.obligation_ref!=demand.obligation.obligation_ref);
            assert!(verify_acquired_extension_restriction(&old,&omitted,"selector:d").is_err());
        }
    }
    #[test]
    fn one_revision_replacement_preserves_exact_unaffected_pairs(){
        let a=source("a","p",Polarity::Supports);
        let b=source("b","p",Polarity::Supports);
        let c=source("c","p",Polarity::Counters);
        let d=source("d","p",Polarity::Undetermined);
        let q=consumer();
        let old=family_manifest(&project_relational_family(&[a,b.clone(),c.clone()],&q,"review").unwrap(),"review").unwrap();
        let new=family_manifest(&project_relational_family(&[b,c,d],&q,"review").unwrap(),"review").unwrap();
        let t=revision_transition(&old,&new,"selector:a","selector:d").unwrap();
        assert_eq!(t.retained_comparison_refs.len(),2);
        assert_eq!(t.retired_family_comparison_refs.len(),4);
        assert_eq!(t.new_comparison_refs.len(),4);
        assert!(!t.creates_semantic_authority);
        assert!(revision_transition(&old,&new,"selector:b","selector:d").is_err());
    }
    #[test]
    fn observed_meet_retains_all_incidence_and_never_forges_synthesis(){
        let mut a=source("a","p",Polarity::Supports);
        let mut b=source("b","p",Polarity::Counters);
        a.observation.context.time_ref=Some("t1".into());
        b.observation.context.time_ref=Some("t2".into());
        let q=consumer();
        let result=project_relational_family(&[a,b],&q,"review").unwrap();
        let common=result.observed_coordinate_meet.iter().find(|r|r.coordinate.axis=="predicate").unwrap();
        assert_eq!(common.present_in,vec!["selector:a","selector:b"]);
        assert!(common.not_recorded_in.is_empty());
        let diff=result.observed_coordinate_meet.iter().find(|r|r.coordinate.value_ref=="t1").unwrap();
        assert_eq!(diff.present_in,vec!["selector:a"]);
        assert_eq!(diff.not_recorded_in,vec!["selector:b"]);
        assert_eq!(result.source_sign_ledger.len(),2);
        assert!(result.synthesis_candidates.iter().all(|r|r.selected_synthesis_sign.is_none()
            &&r.possible_synthesis_signs==[-1,0,1]&&r.requires_independent_interaction_witness));
        assert!(!result.formal_consumer_equivalence_paid);
    }
    #[test]
    fn all_nine_source_states_roundtrip(){
        for a in [Polarity::Counters,Polarity::Undetermined,Polarity::Supports]{
            for b in [Polarity::Counters,Polarity::Undetermined,Polarity::Supports]{
                assert_eq!(source_polarity_pair(classify_source_polarity(a,b)),(a,b));
            }
        }
    }
    #[test]
    fn directional_licence_does_not_pay_reverse_or_unrelated_pairs(){
        let a=source("a","p",Polarity::Supports);
        let b=source("b","q",Polarity::Supports);
        let c=source("c","r",Polarity::Counters);
        let mut q=consumer();
        q.predicate_alignments.push(LicensedAlignment{left_ref:"p".into(),right_ref:"q".into(),
            witness_ref:"w".into(),licence_ref:"licence".into(),consumer_ref:q.consumer_ref.clone(),
            direction:AlignmentDirection::LeftToRight});
        let result=project_relational_family(&[a,b,c],&q,"public-review").unwrap();
        assert_eq!(result.directed_comparisons.len(),6);
        let get=|l:&str,r:&str| result.directed_comparisons.iter().find(|p|
            p.left_selector_ref==l&&p.right_selector_ref==r).unwrap();
        assert_eq!(get("selector:a","selector:b").comparison.finding,ComparisonFinding::LicensedCompatible);
        assert_eq!(get("selector:b","selector:a").comparison.finding,ComparisonFinding::MissingTypedMeet);
        assert_eq!(get("selector:a","selector:c").source_polarity_class,SourcePolarityClass::PositiveToNegative);
        let other=get("selector:b","selector:c").comparison.comparison_ref.clone();
        assert!(result.potential_reopening_by_source[0].unrelated_refs_not_reopened.contains(&other));
        assert!(!result.formal_consumer_equivalence_paid);
    }
    #[test]
    fn declared_transport_requires_direct_bijective_cross_chart_evidence(){
        let a=source("a","p",Polarity::Supports);
        let b=source("b","q",Polarity::Counters);
        let c=source("c","r",Polarity::Undetermined);
        let mut q=consumer();
        for (left,right) in [("p","q"),("p","r")]{
            q.predicate_alignments.push(LicensedAlignment{left_ref:left.into(),right_ref:right.into(),
                witness_ref:format!("w:{left}:{right}"),licence_ref:"declared".into(),
                consumer_ref:q.consumer_ref.clone(),direction:AlignmentDirection::Symmetric});
        }
        let first=project_relational_family(&[a.clone(),b.clone(),c.clone()],&q,"review").unwrap();
        let row=&first.declared_transport_meet.rows[0];
        assert!(!row.complete_declared_coordinate_transport);
        assert!(row.holds.contains(&"missing_direct_cross_chart_transport".into()));
        q.predicate_alignments.push(LicensedAlignment{left_ref:"q".into(),right_ref:"r".into(),
            witness_ref:"w:q:r".into(),licence_ref:"declared".into(),consumer_ref:q.consumer_ref.clone(),
            direction:AlignmentDirection::Symmetric});
        let next=project_relational_family(&[a,b,c],&q,"review").unwrap();
        assert!(next.declared_transport_meet.rows[0].complete_declared_coordinate_transport);
        assert_eq!(next.declared_transport_meet.rows[0].matches.len(),6);
        assert!(!next.declared_transport_meet.formal_preservation_paid);
    }
    #[test]
    fn native_run_specific_refs_match_only_through_shared_source_coordinates(){
        let mut a=source("a","candidate-pnf-db:parser-run:run-a:document-region:source-revision:rev-a:sentence:1000:10-20:8:12:20",Polarity::Supports);
        let mut b=source("b","candidate-pnf-db:parser-run:run-b:document-region:source-revision:rev-b:sentence:1000:10-20:8:12:20",Polarity::Supports);
        a.observation.provenance_refs=vec!["sha256:shared-content".into()];
        b.observation.provenance_refs=vec!["sha256:shared-content".into()];
        let q=consumer();
        let result=project_relational_family(&[a,b],&q,"coordinate-review").unwrap();
        let row=result.declared_transport_meet.rows.iter()
            .find(|r|r.anchor_coordinate.axis=="predicate").unwrap();
        assert!(row.complete_declared_coordinate_transport);
        assert!(row.holds.is_empty());

        let mut c=source("c","candidate-pnf-db:parser-run:run-c:document-region:source-revision:rev-c:sentence:1000:10-20:8:13:20",Polarity::Supports);
        c.observation.provenance_refs=vec!["sha256:shared-content".into()];
        let unmatched=project_relational_family(&[source("a","candidate-pnf-db:parser-run:run-a:document-region:source-revision:rev-a:sentence:1000:10-20:8:12:20",Polarity::Supports),c],&q,"coordinate-review").unwrap();
        let row=unmatched.declared_transport_meet.rows.iter()
            .find(|r|r.anchor_coordinate.axis=="predicate").unwrap();
        assert!(!row.complete_declared_coordinate_transport);
        assert!(row.holds.contains(&"missing_bidirectional_coordinate".into()));
    }
    #[test]
    fn grouped_residuals_and_missing_context_survive(){
        let mut a=source("a","p",Polarity::Undetermined);
        let mut b=source("b","p",Polarity::Undetermined);
        a.observation.candidate_type_refs=vec!["type:A".into(),"type:B".into()];
        b.observation.candidate_type_refs=vec!["type:C".into()];
        let mut q=consumer();q.compare_time=true;
        let result=project_relational_family(&[a.clone(),b],&q,"review").unwrap();
        assert_eq!(result.directed_comparisons[0].unobserved_required_context_axes,vec!["time"]);
        assert!(result.acquisition_demands.iter().any(|d|d.obligation.residual_obligation_ref=="consumer:context-unobserved:time"));
        assert!(result.acquisition_demands.iter().any(|d|d.exact_residuals.len()==3
            &&d.exact_residuals.iter().all(|r|r.kind==ResidualKind::UnalignedType)));
        assert!(project_relational_family(&[a.clone(),a],&q,"review").is_err());
    }
}


/// Query the exact selected source inventory, not all possible readings.
/// The coordinate retains role and occurrence; no referent alias is inferred.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecordedParticipantAnswer {
    pub selector_ref: String,
    pub observation_ref: String,
    pub revision_ref: String,
    pub predicate_candidate_ref: String,
    pub coordinate: ObservedCoordinate,
}

pub fn recorded_participant_query(
    family: &PersistedRelationalFamily, filler_ref: &str,
) -> serde_json::Value {
    let answers: Vec<RecordedParticipantAnswer> = family.projection.sources.iter()
        .flat_map(|s| s.observation.role_bindings.iter().filter_map(move |r| {
            if r.filler_candidate_ref != filler_ref { return None; }
            Some(RecordedParticipantAnswer {
                selector_ref: s.selector_ref.clone(),
                observation_ref: s.observation.observation_ref.clone(),
                revision_ref: s.observation.source_revision_ref.clone(),
                predicate_candidate_ref: s.observation.predicate_candidate_ref.clone(),
                coordinate: ObservedCoordinate {
                    axis: "role".into(), slot: r.role_ref.clone(),
                    occurrence: r.occurrence, value_ref: r.filler_candidate_ref.clone(),
                },
            })
        })).collect();
    serde_json::json!({
        "schema": "slr.recorded-participant-query.v1",
        "family_ref": family.family_ref,
        "consumer_ref": family.projection.consumer_ref,
        "filler_ref": filler_ref,
        "answers": answers,
        "selected_source_count": family.projection.sources.len(),
        "all_live_semantic_readings_covered": false,
        "governed_identity_paid": false,
        "world_truth_paid": false
    })
}


/// Preserve both directional comparisons and their residuals for a selected
/// source pair. A polarity conflict is not an established contradiction
/// until semantic correspondence and context have independently been paid.
pub fn recorded_reciprocal_query(
    family: &PersistedRelationalFamily, left: &str, right: &str,
) -> Result<serde_json::Value, RelationalFamilyError> {
    if left == right { return Err(RelationalFamilyError::InvalidSelector); }
    let p = &family.projection;
    let a = p.sources.iter().find(|s| s.selector_ref == left)
        .ok_or(RelationalFamilyError::InvalidSelector)?;
    let b = p.sources.iter().find(|s| s.selector_ref == right)
        .ok_or(RelationalFamilyError::InvalidSelector)?;
    let f = p.directed_comparisons.iter().find(|c|
        c.left_selector_ref == left && c.right_selector_ref == right)
        .ok_or(RelationalFamilyError::ChangedReplay)?;
    let r = p.directed_comparisons.iter().find(|c|
        c.left_selector_ref == right && c.right_selector_ref == left)
        .ok_or(RelationalFamilyError::ChangedReplay)?;
    Ok(serde_json::json!({
        "schema": "slr.recorded-reciprocal-query.v1",
        "family_ref": family.family_ref,
        "consumer_ref": p.consumer_ref,
        "left": a, "right": b, "forward": f, "backward": r,
        "source_polarity_pair": [a.observation.polarity, b.observation.polarity],
        "all_live_semantic_readings_covered": false,
        "semantic_equivalence_paid": false,
        "world_truth_paid": false
    }))
}


/// Exact binding of a bounded semantic answer to the existing native source
/// pair. The independently issued referee receipt, not caller JSON, supplies
/// the answer and confirms the actual scoped theorem. This read-only weld
/// does not create an admission path or a new proof store.
pub(crate) fn reciprocal_proof_binding(
    family:&PersistedRelationalFamily,left:&str,right:&str,query:&str,
    statement_digest:&str,evidence_ref:&str,answer:&serde_json::Value,
)->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::json;
    if query.trim().is_empty()||statement_digest.trim().is_empty()||evidence_ref.trim().is_empty()
        ||answer.is_null()||family.superseded_by.is_some(){
        return Err(RelationalFamilyError::ReciprocalProofBinding);
    }
    let recorded=recorded_reciprocal_query(family,left,right)?;
    let p=&family.projection;
    let a=p.sources.iter().find(|s|s.selector_ref==left).ok_or(RelationalFamilyError::InvalidSelector)?;
    let b=p.sources.iter().find(|s|s.selector_ref==right).ok_or(RelationalFamilyError::InvalidSelector)?;
    Ok(json!({
        "schema":"slr-reciprocal-source-query-binding-v1",
        "proof_scope":"bounded-source-proposition",
        "family_ref":family.family_ref,"consumer_ref":p.consumer_ref,"query_ref":query,
        "left_selector_ref":left,"right_selector_ref":right,
        "left_source_revision_ref":a.observation.source_revision_ref,
        "right_source_revision_ref":b.observation.source_revision_ref,
        "left_observation_ref":a.observation.observation_ref,
        "right_observation_ref":b.observation.observation_ref,
        "left_observation_sha256":digest_bytes(&serde_json::to_vec(&a.observation)?),
        "right_observation_sha256":digest_bytes(&serde_json::to_vec(&b.observation)?),
        "forward_comparison_ref":recorded["forward"]["comparison"]["comparison_ref"],
        "backward_comparison_ref":recorded["backward"]["comparison"]["comparison_ref"],
        "statement_digest":statement_digest,"evidence_ref":evidence_ref,
        "answer_sha256":digest_bytes(&serde_json::to_vec(answer)?)
    }))
}

/// Prepare the exact binding expected by the existing independent referee.
/// This is caller-supplied CANDIDATE answer data, never a proof or payment.
pub fn prepare_reciprocal_referee_binding(
    config:&DatabaseConfig,family_ref:&str,left:&str,right:&str,query:&str,
    statement_digest:&str,evidence_ref:&str,answer:&serde_json::Value,
)->Result<serde_json::Value,RelationalFamilyError>{
    let family=inspect_persisted_relational_family(config,family_ref)?;
    signed_view_answer(answer,query)?;
    let binding=reciprocal_proof_binding(&family,left,right,query,statement_digest,evidence_ref,answer)?;
    Ok(serde_json::json!({"schema":"slr.reciprocal-referee-binding-candidate.v1",
        "proposed_binding":binding,"proposed_answer":answer,"candidate_only":true,
        "formal_premise_paid":false,"world_truth_paid":false,"writes_database":false}))
}

/// Reopen current native family and the existing independently authenticated
/// formal evidence in ONE serializable read-only transaction. The exact
/// domain binding is issued by the trusted referee for the same pair/query.
/// A checked generic theorem, historical proof or differently scoped answer
/// cannot pay this query. The existing family lineage is the currentness gate.

/// Read the current exact formal demand via its original owner; this does
/// not pay the demand or issue a referee receipt.
pub fn read_reciprocal_formal_demand(config:&DatabaseConfig,demand_ref:&str,
    binding:&serde_json::Value)->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::json;
    let mut connection=Client::connect(config.database_url(),NoTls)?;
    let mut tx=connection.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let d=sensiblaw_formal_proof_bridge::load_open_demand_tx(&mut tx,demand_ref)?;
    d.validate()?;
    if binding["schema"]!="slr-reciprocal-source-query-binding-v1"
        ||binding["statement_digest"]!=d.statement_digest||binding["consumer_ref"]!=d.consumer_ref
        ||d.target_prover!="lean"||d.statement_language!="lean4"&&d.statement_language!="lean"
        ||!["left_source_revision_ref","right_source_revision_ref"].iter().all(|k|
            binding[*k].as_str().is_some_and(|r|d.source_revision_refs.iter().any(|s|s==r))){
        return Err(RelationalFamilyError::ReciprocalProofBinding);
    }
    let result=json!({"demand_ref":d.demand_ref,"obligation_ref":d.obligation_ref,"consumer_ref":d.consumer_ref,
        "pnf_revision_ref":d.pnf_revision_ref,"residual_ref":d.residual_ref,"proposition_ref":d.proposition_ref,
        "statement_digest":d.statement_digest,"statement_language":d.statement_language,"target_prover":d.target_prover,
        "da51_address":d.da51_address,"source_revisions":d.source_revision_refs,
        "result_kind":d.requested_result_kind,"dependent_refs":d.dependent_refs});
    tx.commit()?;Ok(result)
}


/** Consumer-side payment of a receipt already issued by the independent
 * referee role. No caller answer, theorem digest or receipt body accepted.
 * Current native family binding and formal payment share the transaction. */
/// Compatibility symbol; new payments must use the guarded original receiver.
pub fn pay_authenticated_reciprocal_query(_config:&DatabaseConfig,_family_ref:&str,
    _left:&str,_right:&str,_query:&str,_evidence_ref:&str,
    _locator:&sensiblaw_formal_proof_bridge::RefereeReceiptLocator)
    ->Result<serde_json::Value,RelationalFamilyError>{
    Err(RelationalFamilyError::GuardRequired)
}

/// Guard the scoped operator frontier in the actual original payment
/// transaction. Other callers retain their original API; this is not yet
/// a universal/global referee protection protocol.
pub fn pay_guarded_operator_reciprocal_query(config:&DatabaseConfig,family_ref:&str,
    left:&str,right:&str,query:&str,evidence_ref:&str,
    locator:&sensiblaw_formal_proof_bridge::RefereeReceiptLocator,
    requests:&[ViewPairEvidence],expected_workbench:&str)
    ->Result<serde_json::Value,RelationalFamilyError>{
    let mut connection=Client::connect(config.database_url(),NoTls)?;
    let mut tx=connection.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE; SET LOCAL statement_timeout='90000ms'; SET LOCAL lock_timeout='5000ms'")?;
    tx.query_one("SELECT family_ref FROM semantic.itir_relational_family WHERE family_ref=$1 FOR UPDATE",&[&family_ref])?;
    let before=operator_family_workbench_on_tx(&mut tx,family_ref,query,requests)?;
    if before["workbench_sha256"]!=expected_workbench{return Err(RelationalFamilyError::ChangedReplay);}
    let m=read_manifest(&mut tx,family_ref)?;
    let family=read_family_on_client(&mut tx,&m)?;
    // Typed source-pair receipts require the whole original cohort plan and
    // checked-product readback, not the legacy single-pair payment entrance.
    let referee:serde_json::Value=serde_json::from_str(&sensiblaw_formal_proof_bridge::read_source_bound_referee_receipt(&mut tx,locator)?)?;
    if referee["slr_premise_binding"]["obligation_ref"].as_str().is_some_and(|v|v.starts_with("source-pair-obligation:")){
        return Err(RelationalFamilyError::GuardRequired);
    }
    let archive=archive_operator_history_on_tx(&mut tx,&family,Some(&before),"guarded_reciprocal_pre_payment",evidence_ref)?;
    let payment=pay_authenticated_reciprocal_for_family_on_tx(&mut tx,&family,left,right,query,evidence_ref,locator)?;
    let result=serde_json::json!({"schema":"slr.guarded-operator-reciprocal-payment.v1","archive_sha256":archive,
        "checked_pre_payment_workbench_sha256":expected_workbench,"same_serializable_transaction":true,
        "payment":payment,"global_protection_inventory_complete":false,"creates_legal_authority":false,"world_truth_paid":false});
    tx.commit()?;Ok(result)
}

fn pay_authenticated_reciprocal_for_family_on_tx(tx:&mut postgres::Transaction<'_>,family:&PersistedRelationalFamily,left:&str,right:&str,
    query:&str,evidence_ref:&str,locator:&sensiblaw_formal_proof_bridge::RefereeReceiptLocator)
    ->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::{json,Value};
    use sensiblaw_formal_proof_bridge::{read_source_bound_referee_receipt,FormalEvidenceReceiptInput,persist_authenticated_formal_evidence_tx};
    let family_ref=&family.family_ref;
    let referee:Value=serde_json::from_str(&read_source_bound_referee_receipt(tx,locator)?)?;
    let p=&referee["slr_premise_binding"];
    let answer=&referee["slr_reciprocal_query_answer"];
    signed_view_answer(answer,query)?;
    let field=|k:&str|p[k].as_str().filter(|v|!v.is_empty()).map(str::to_owned).ok_or(RelationalFamilyError::ReciprocalProofBinding);
    let statement=field("statement_digest")?;
    let binding=reciprocal_proof_binding(family,left,right,query,&statement,evidence_ref,answer)?;
    if binding!=referee["slr_reciprocal_query_binding"]||field("evidence_ref")?!=evidence_ref{
        return Err(RelationalFamilyError::ReciprocalProofBinding);
    }
    let da51_address=if p["da51_address"].is_null(){None}else{Some(field("da51_address")?)};
    let dependencies=p["dependencies"].as_array().ok_or(RelationalFamilyError::ReciprocalProofBinding)?
        .iter().map(|v|v.as_str().map(str::to_owned).ok_or(RelationalFamilyError::ReciprocalProofBinding)).collect::<Result<Vec<_>,_>>()?;
    let evidence=FormalEvidenceReceiptInput{
        evidence_ref:evidence_ref.to_owned(),demand_ref:field("demand_ref")?,obligation_ref:field("obligation_ref")?,
        da51_address,producer:field("producer")?,artifact_ref:field("artifact_ref")?,artifact_digest:field("artifact_digest")?,
        statement_digest:statement,checker:field("checker")?,checker_revision:field("checker_revision")?,
        source_revision:field("source_revision")?,result_kind:field("result_kind")?,
        certification_state:"kernel-certified".into(),dependencies,establishes_formal_premise:true,
        creates_legal_authority:false,applicability_promoted:false,claim_truth_promoted:false};
    let payment=persist_authenticated_formal_evidence_tx(tx,&evidence,locator)?;
    // Reopen through the same authenticated receiver before committing.
    let readback=authenticated_reciprocal_on_tx(tx,family,left,right,query,evidence_ref,locator)?;
    let result=json!({"schema":"slr.authenticated-reciprocal-payment.v1","family_ref":family_ref,
        "query_ref":query,"evidence_ref":evidence_ref,"formal_premise_paid":payment.payment().formal_premise_paid,
        "reopen_refs":payment.payment().reopen_refs,"authenticated_pair":readback,
        "creates_semantic_authority":false,"creates_legal_authority":false,"world_truth_paid":false,
        "writes_database":true});
    Ok(result)
}

pub fn read_authenticated_reciprocal_query(
    config:&DatabaseConfig,family_ref:&str,left:&str,right:&str,query:&str,
    evidence_ref:&str,locator:&sensiblaw_formal_proof_bridge::RefereeReceiptLocator,
)->Result<serde_json::Value,RelationalFamilyError>{
    let mut connection=Client::connect(config.database_url(),NoTls)?;
    let mut tx=connection.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let manifest=read_manifest(&mut tx,family_ref)?;
    let family=read_family_on_client(&mut tx,&manifest)?;
    let result=authenticated_reciprocal_on_tx(&mut tx,&family,left,right,query,evidence_ref,locator)?;
    tx.commit()?;
    Ok(result)
}

fn authenticated_reciprocal_on_tx(
    tx:&mut postgres::Transaction<'_>,family:&PersistedRelationalFamily,
    left:&str,right:&str,query:&str,evidence_ref:&str,
    locator:&sensiblaw_formal_proof_bridge::RefereeReceiptLocator,
)->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::{json,Value};
    use sensiblaw_formal_proof_bridge::{reopen_authenticated_formal_evidence_tx,
        read_source_bound_referee_receipt};
    let family_ref=&family.family_ref;
    let recorded=recorded_reciprocal_query(family,left,right)?;
    let checked=reopen_authenticated_formal_evidence_tx(tx,evidence_ref,locator)?;
    let payment=checked.payment();
    let referee:Value=serde_json::from_str(&read_source_bound_referee_receipt(tx,locator)?)?;
    let answer=referee.get("slr_reciprocal_query_answer").ok_or(RelationalFamilyError::ReciprocalProofBinding)?;
    let binding=reciprocal_proof_binding(family,left,right,query,&payment.statement_digest,evidence_ref,answer)?;
    let premise=&referee["slr_premise_binding"];
    let revisions=premise["source_revisions"].as_array().ok_or(RelationalFamilyError::ReciprocalProofBinding)?;
    if referee["slr_reciprocal_query_binding"]!=binding
        ||premise["consumer_ref"]!=family.projection.consumer_ref
        ||!revisions.contains(&binding["left_source_revision_ref"])
        ||!revisions.contains(&binding["right_source_revision_ref"])
        ||!payment.formal_premise_paid||payment.creates_legal_authority
        ||payment.applicability_promoted||payment.claim_truth_promoted{
        return Err(RelationalFamilyError::ReciprocalProofBinding);
    }
    let authenticated_formal_premise=json!({
        "demand_ref":payment.demand_ref,
        "obligation_ref":payment.obligation_ref,
        "evidence_ref":payment.evidence_ref,
        "statement_digest":payment.statement_digest,
        "formal_premise_paid":payment.formal_premise_paid,
        "reopen_refs":payment.reopen_refs,
        "creates_legal_authority":payment.creates_legal_authority,
        "applicability_promoted":payment.applicability_promoted,
        "claim_truth_promoted":payment.claim_truth_promoted
    });
    let result=json!({
        "schema":"slr.authenticated-bounded-reciprocal-query.v1",
        "family_ref":family_ref,"query_ref":query,"binding":binding,
        "answer":answer,"recorded_comparison":recorded,
        "authenticated_formal_premise":authenticated_formal_premise,"proof_scope":"bounded-source-proposition",
        "creates_semantic_authority":false,"all_live_semantic_readings_covered":false,
        "governed_identity_paid":false,"world_truth_paid":false,
        "writes_database":false
    });
    Ok(result)
}



// Concrete source preparation for the original positive office specimen.
// All proof sources are candidates until an independent issuer regenerates
// the readset, checks the actual declarations and binds a registered demand.
// No receipt, evidence reference or formal statement digest is fabricated.
fn gwb_office_source_module(edition:&str,text:&str)->Result<(String,String),RelationalFamilyError>{
    let module=match edition{"en"=>"GwbOfficePinnedEn","simple"=>"GwbOfficePinnedSimple",
        "es"=>"GwbOfficePinnedEs",_=>return Err(RelationalFamilyError::ReciprocalProofBinding)};
    // Lean and JSON share the escaping of these supported control characters.
    // Refuse other control codes instead of emitting guessed Lean syntax.
    if text.len()>2*1024*1024||text.chars().any(|c|c.is_control()&&!matches!(c,'\n'|'\r'|'\t')){
        return Err(RelationalFamilyError::ReciprocalProofBinding);}
    let literal=serde_json::to_string(text)?;
    let source=format!(r#"import RequestProject.Slr.GwbMultilingualOffice
namespace SlrGeneratedGwbOffice
open Wikidata.Slr.GwbMultilingualOffice
def {edition}Source : Source := (.{edition}, {literal})
set_option maxRecDepth 100000 in
theorem {edition}Lead : {edition}Source.2.startsWith (lead {edition}Source.1) = true := by decide
set_option maxRecDepth 100000 in
theorem {edition}Predicate : predicateMatches {edition}Source = true := by decide
end SlrGeneratedGwbOffice
#print axioms SlrGeneratedGwbOffice.{edition}Lead
#print axioms SlrGeneratedGwbOffice.{edition}Predicate
"#);
    Ok((module.into(),source))
}

fn gwb_office_pair_source(left:&str,right:&str,lane:&str,left_module:&str,right_module:&str)
    ->Result<(String,String,String),RelationalFamilyError>{
    if left==right||![left,right].iter().all(|e|matches!(*e,"en"|"simple"|"es")){
        return Err(RelationalFamilyError::ReciprocalProofBinding);}
    let q=match lane{"year_support"=>"years","day_support"=>"days",
        _=>return Err(RelationalFamilyError::ReciprocalProofBinding)};
    let theorem=format!("pair_{left}_{right}_{q}");
    let module=format!("GwbOfficePair_{left}_{right}_{q}");
    let support=|e:&str|if q=="years"||e=="es"{"some (support .positive)"}else{"none"};
    let l=support(left);let r=support(right);
    let source=format!(r#"import {left_module}
import {right_module}
namespace SlrGeneratedGwbOffice
open Wikidata.Slr.GwbMultilingualOffice Wikidata.Slr.WorldSemanticFibre
theorem {theorem} :
    (attachedAnswer {left}Source (OfficeConsumer.{q}).query,
     attachedAnswer {right}Source (OfficeConsumer.{q}).query) = ({l}, {r}) := by
  change _ = (expectedSupport .{left} .{q}, expectedSupport .{right} .{q})
  exact exactPairAnswer {left}Source {right}Source .{q} {left}Lead {right}Lead {left}Predicate {right}Predicate
end SlrGeneratedGwbOffice
#print axioms SlrGeneratedGwbOffice.{theorem}
"#);
    Ok((module,format!("SlrGeneratedGwbOffice.{theorem}"),source))
}

/// Reopen the exact positive family and canonical original bytes in one
/// serializable read-only cut. Emit three reusable source witness modules
/// and six direct theorem modules, not a second semantic parser or issuer.
pub fn prepare_gwb_office_pair_proof_sources(config:&DatabaseConfig,family_ref:&str)
    ->Result<serde_json::Value,RelationalFamilyError>{
    let mut db=Client::connect(config.database_url(),NoTls)?;
    let mut tx=db.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE READ ONLY; SET LOCAL statement_timeout='75000ms'")?;
    let result=prepare_gwb_office_pair_proof_sources_on_tx(&mut tx,family_ref)?;
    tx.commit()?;Ok(result)
}
fn prepare_gwb_office_pair_proof_sources_on_tx(tx:&mut postgres::Transaction<'_>,family_ref:&str)
    ->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::{json,Value};
    let bad=||RelationalFamilyError::ReciprocalProofBinding;
    let cohort:Value=serde_json::from_str(include_str!("../../../artifacts/gwb/multiview-native/gwb-office-query-candidate-cohort-v1.json"))?;
    let plan:Value=serde_json::from_str(include_str!("../../../artifacts/gwb/multiview-native/gwb-product-consumer-plan-v1.json"))?;
    let pins=cohort["views"].as_array().ok_or_else(bad)?;
    if pins.len()!=3{return Err(bad());}
    let manifest=read_manifest(tx,family_ref)?;
    require_operator_scope(tx,&manifest)?;
    let family=read_family_on_client(tx,&manifest)?;
    if family.superseded_by.is_some()||family.projection.sources.len()!=3
        ||family.projection.directed_comparisons.len()!=6
        ||plan["consumer_ref"]!=family.projection.consumer_ref{return Err(bad());}
    let mut modules=Vec::new();let mut views=BTreeMap::<String,Value>::new();
    let field=|v:&Value,k:&str|v[k].as_str().filter(|x|!x.is_empty()).map(str::to_owned)
        .ok_or_else(bad);
    for pin in pins{
        let edition=field(pin,"edition")?;let revision=field(pin,"source_revision_ref")?;
        let parser=field(pin,"parser_run_ref")?;let literal=field(pin,"predicate")?;
        let sha=format!("sha256:{}",field(pin,"source_sha256")?);
        let span=pin["predicate_span"].as_array().filter(|s|s.len()==2).ok_or_else(bad)?;
        let a=span[0].as_u64().and_then(|n|usize::try_from(n).ok()).ok_or_else(bad)?;
        let b=span[1].as_u64().and_then(|n|usize::try_from(n).ok()).ok_or_else(bad)?;
        if a>=b||b>4096{return Err(bad());}
        let selected=family.projection.sources.iter().filter(|s|s.observation.source_revision_ref==revision)
            .collect::<Vec<_>>();
        if selected.len()!=1{return Err(bad());}
        let selected=selected[0];let o=&selected.observation;
        let metadata=format!("syntax:predicate-span:{a}:{b}");
        if o.parser_or_producer_ref!=format!("db-parser:{parser}:{}",o.source_span_ref)
            ||!o.provenance_refs.contains(&sha)||!o.native_metadata_refs.contains(&metadata){
            return Err(bad());}
        let batch_ref:String=tx.query_one("SELECT batch_ref FROM acceptance.observation_selector
            WHERE selector_ref=$1 AND kind_ref='candidate_pnf' AND batch_ref IS NOT NULL",
            &[&selected.selector_ref])?.get(0);
        let (stored,text)=crate::generic_source_content_store::load_generic_text_source_on_client(tx,&revision)
            .map_err(PersistedRelationalObservationError::from)?;
        if stored.content_digest_ref!=sha||digest_bytes(text.as_bytes())!=sha
            ||text.chars().skip(a).take(b-a).collect::<String>()!=literal{
            return Err(bad());}
        let (module,source)=gwb_office_source_module(&edition,&text)?;
        let source_digest=digest_bytes(source.as_bytes());
        modules.push(json!({"module":module,"source":source,"source_sha256":source_digest,
            "dependencies":["RequestProject.Slr.GwbMultilingualOffice"],"kind":"original_source_witness"}));
        let view=json!({"edition":edition,"selector_ref":selected.selector_ref,"source_revision_ref":revision,
            "canonical_source_digest":sha,"parser_run_ref":parser,"predicate_span":span,"batch_ref":batch_ref,
            "predicate":literal,"observation_ref":o.observation_ref,
            "observation_sha256":digest_bytes(&serde_json::to_vec(o)?),"module":module,
            "source_module_sha256":source_digest});
        if views.insert(edition,view).is_some(){return Err(bad());}
    }
    if views.keys().map(String::as_str).collect::<Vec<_>>()!=vec!["en","es","simple"]{return Err(bad());}
    let mut pairs=Vec::new();
    for lane in ["year_support","day_support"]{
        let query=field(&plan["queries"][lane],"query_ref")?;
        // Keep the actual selector orientation deterministic; no pair derives
        // its answer from a previously accepted edge or transitive closure.
        let mut selected=views.iter().collect::<Vec<_>>();
        selected.sort_by_key(|(_,v)|v["selector_ref"].as_str().unwrap_or("").to_owned());
        for i in 0..selected.len(){for j in i+1..selected.len(){
            let (left,l)=selected[i];let (right,r)=selected[j];
            let lsel=field(l,"selector_ref")?;let rsel=field(r,"selector_ref")?;
            let lm=field(l,"module")?;let rm=field(r,"module")?;
            let recorded=recorded_reciprocal_query(&family,&lsel,&rsel)?;
            let (module,theorem,source)=gwb_office_pair_source(left,right,lane,&lm,&rm)?;
            let source_digest=digest_bytes(source.as_bytes());
            modules.push(json!({"module":module,"source":source,"source_sha256":source_digest,
                "dependencies":[lm,rm],"kind":"direct_pair_theorem"}));
            let support=|e:&str|if lane=="year_support"||e=="es"{json!({"positive":true,"negative":false})}else{Value::Null};
            let answer=json!({"schema":"slr.signed-view-query-answer.v1","query_ref":query,
                "left_support":support(left),"right_support":support(right)});
            signed_view_answer(&answer,&query)?;
            pairs.push(json!({"query_ref":query,"left":l,"right":r,
                "forward_comparison_ref":recorded["forward"]["comparison"]["comparison_ref"],
                "backward_comparison_ref":recorded["backward"]["comparison"]["comparison_ref"],
                "candidate_answer":answer,"theorem":theorem,"module":module,
                "lean_source_sha256":source_digest,"formal_demand_registered":false,
                "independent_kernel_checked":false,"formal_premise_paid":false}));
        }}
    }
    let bundle_digest=digest_bytes(&serde_json::to_vec(&json!({"family_ref":family_ref,
        "consumer_ref":family.projection.consumer_ref,"views":views,"pairs":pairs,"modules":modules}))?);
    Ok(json!({"schema":"slr.gwb-office-pair-proof-source-bundle.v1","family_ref":family_ref,
        "consumer_ref":family.projection.consumer_ref,"views":views,"pairs":pairs,"modules":modules,
        "bundle_sha256":bundle_digest,"same_source_snapshot":true,"candidate_only":true,
        "independent_kernel_checked":false,"formal_premise_paid":false,
        "writes_database":false,"world_truth_paid":false}))
}

#[cfg(test)]
#[test]
fn gwb_office_pair_source_keeps_unavailable_distinct(){
    let (_,_,day)=gwb_office_pair_source("en","es","day_support","GwbOfficePinnedEn","GwbOfficePinnedEs").unwrap();
    assert!(day.contains("= (none, some (support .positive))"));
    assert!(day.contains("exactPairAnswer enSource esSource .days"));
    let (_,_,year)=gwb_office_pair_source("en","simple","year_support","GwbOfficePinnedEn","GwbOfficePinnedSimple").unwrap();
    assert!(year.contains("= (some (support .positive), some (support .positive))"));
    assert!(!year.contains("native_decide"));
    assert!(gwb_office_source_module("en","\u{0}").is_err());
    assert!(gwb_office_pair_source("en","en","year_support","A","A").is_err());
}


 // Lower the freshly reopened native source bundle to the existing
 // content-addressed JMD source DAG without touching source text literals.
 // This is preparation only: no registration, receipt, or proof payment.
 pub fn prepare_gwb_office_factored_candidate(config:&DatabaseConfig,family:&str,head:&str)
     ->Result<(BTreeMap<String,String>,serde_json::Value),RelationalFamilyError>{
     let original=prepare_gwb_office_pair_proof_sources(config,family)?;
     lower_gwb_office_factored_candidate(&original,head)
 }

 fn lower_gwb_office_factored_candidate(original:&serde_json::Value,head:&str)
     ->Result<(BTreeMap<String,String>,serde_json::Value),RelationalFamilyError>{
     use serde_json::{json,Value};
     let bad=||RelationalFamilyError::ReciprocalProofBinding;
     if head.len()!=40||!head.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))
         ||original["schema"]!="slr.gwb-office-pair-proof-source-bundle.v1"
         ||original["same_source_snapshot"]!=true||original["candidate_only"]!=true
         ||original["formal_premise_paid"]!=false{return Err(bad());}
     let field=|v:&Value,k:&str|v[k].as_str().filter(|s|!s.is_empty()).map(str::to_owned).ok_or_else(bad);
     let modules=original["modules"].as_array().ok_or_else(bad)?;
     let pairs=original["pairs"].as_array().ok_or_else(bad)?;
     if modules.len()!=9||pairs.len()!=6{return Err(bad());}
     let mut sources=BTreeMap::<String,String>::new();
     let mut names=BTreeMap::<String,String>::new();
     let mut nodes=BTreeMap::<String,Value>::new();
     let mut leaves=BTreeMap::<String,Value>::new();
     let mut order=Vec::new();let mut covered=BTreeSet::new();let mut total=0usize;
     for m in modules{
         let name=field(m,"module")?;let raw=field(m,"source")?;
         let digest=field(m,"source_sha256")?;
         if digest!=digest_bytes(raw.as_bytes())||names.contains_key(&name){return Err(bad());}
         let deps=m["dependencies"].as_array().ok_or_else(bad)?;
         let mut rest=raw.as_str();let mut prefix=String::new();let mut requires=Vec::new();
         let mut theorem=None;let mut expected_type=None;let mut original_pair=None;
         let kind=match m["kind"].as_str(){
             Some("original_source_witness")=>{
                 if names.len()>=3||deps.len()!=1||deps[0]!="RequestProject.Slr.GwbMultilingualOffice"
                     ||!matches!(name.as_str(),"GwbOfficePinnedEn"|"GwbOfficePinnedEs"|"GwbOfficePinnedSimple"){
                     return Err(bad());}
                 let import="import RequestProject.Slr.GwbMultilingualOffice\n";
                 rest=rest.strip_prefix(import).ok_or_else(bad)?;prefix.push_str(import);
                 "shared_import"
             },
             Some("direct_pair_theorem")=>{
                 if names.len()<3||deps.len()!=2||deps[0]==deps[1]{return Err(bad());}
                 let matching=pairs.iter().filter(|p|p["module"]==name).collect::<Vec<_>>();
                 if matching.len()!=1{return Err(bad());}
                 let p=matching[0];
                 if p["lean_source_sha256"]!=digest||p["formal_demand_registered"]!=false
                     ||p["independent_kernel_checked"]!=false||p["formal_premise_paid"]!=false{return Err(bad());}
                 let l=field(&p["left"],"edition")?;let r=field(&p["right"],"edition")?;
                 let lm=field(&p["left"],"module")?;let rm=field(&p["right"],"module")?;
                 let t=field(p,"theorem")?;
                 let (lane,q)=if t.ends_with("_years"){("year_support","years")}
                     else if t.ends_with("_days"){("day_support","days")}else{return Err(bad());};
                 // Reuse the original exact source constructor to verify the
                 // entire source body and theorem identity before lowering.
                 let (expected_module,expected_theorem,expected_source)=gwb_office_pair_source(&l,&r,lane,&lm,&rm)?;
                 if name!=expected_module||t!=expected_theorem||raw!=expected_source{return Err(bad());}
                 let support=|e:&str|if q=="years"||e=="es"{"some (support .positive)"}else{"none"};
                 let ty=format!("(attachedAnswer {l}Source (OfficeConsumer.{q}).query, attachedAnswer {r}Source (OfficeConsumer.{q}).query) = ({}, {})",support(&l),support(&r));
                 for (d,side) in deps.iter().zip([lm,rm]){
                     let dep=d.as_str().ok_or_else(bad)?;
                     if dep!=side{return Err(bad());}
                     let h=names.get(dep).ok_or_else(bad)?;
                     if nodes[h]["kind"]!="shared_import"{return Err(bad());}
                     rest=rest.strip_prefix(format!("import {dep}\n").as_str()).ok_or_else(bad)?;
                     prefix.push_str(&format!("import Jmd_{h}\n"));requires.push(h.clone());
                 }
                 let orientation=if l<r{(l,r)}else{(r,l)};
                 if !covered.insert((lane,orientation)){return Err(bad());}
                 theorem=Some(t);expected_type=Some(ty);original_pair=Some(p.clone());
                 "premise"
             },
             _=>return Err(bad())
         };
         let source=format!("{prefix}-- original golden owner {head}\n{rest}");
         let hash=digest_bytes(source.as_bytes());
         let h=hash.strip_prefix("sha256:").ok_or_else(bad)?.to_owned();
         total=total.checked_add(source.len()).ok_or_else(bad)?;
         if total>64*1024*1024||sources.contains_key(&h){return Err(bad());}
         if let (Some(t),Some(ty),Some(pair))=(&theorem,&expected_type,&original_pair){
             // Canonical Lean proposition bytes (not a proof log or caller
             // JSON). Exact witness module digests and golden owner are
             // included, so the statement cannot detach from its source.
             let preimage=format!("{prefix}-- original golden owner {head}\nopen Wikidata.Slr.GwbMultilingualOffice Wikidata.Slr.WorldSemanticFibre SlrGeneratedGwbOffice\ndef slrPairStatement : Prop := {ty}\n");
             let statement_digest=digest_bytes(preimage.as_bytes());
             leaves.insert(h.clone(),json!({"theorem":t,"expected_lean_type":ty,
                 "statement_preimage":preimage,"statement_digest":statement_digest,
                 "original_source_sha256":digest,"pair":pair}));
         }
         nodes.insert(h.clone(),json!({"module":format!("Jmd_{h}"),"source_sha256":h,
             "kind":kind,"requires":requires,"theorem":theorem,"original_source_sha256":digest,"kernel_checked":false}));
         sources.insert(h.clone(),source);names.insert(name,h.clone());order.push(h);
     }
     if leaves.len()!=6||covered.len()!=6{return Err(bad());}
     let dag=json!({"schema":"slr.jmd-factored-source-dag.v1","nodes":nodes,"topological_order":order,
         "statement_leaves":{},"generated_source_bytes":total,"kernel_checked":false});
     Ok((sources,json!({"schema":"slr.jmd-gwb-office-candidate-batch.v1","golden_head":head,
         "family_ref":original["family_ref"],"consumer_ref":original["consumer_ref"],
         "original_bundle_sha256":original["bundle_sha256"],"factored_source_dag":dag,
         "pair_leaves":leaves,"candidate_only":true,"kernel_checked":false,
         "formal_demand_registered":false,"proof_payment_created":false})))
 }

 #[cfg(test)]
 #[test]
 fn gwb_office_factored_dag_shares_three_witnesses_and_preserves_literals(){
     use serde_json::json;
     let mut modules=Vec::new();let mut pairs=Vec::new();let mut names=BTreeMap::new();
     for edition in ["en","simple","es"]{
         let (module,source)=gwb_office_source_module(edition,"import GwbOfficePinnedEn\noriginal text").unwrap();
         let digest=digest_bytes(source.as_bytes());
         modules.push(json!({"module":module,"source":source,"source_sha256":digest,
             "dependencies":["RequestProject.Slr.GwbMultilingualOffice"],"kind":"original_source_witness"}));
         names.insert(edition,module);
     }
     for lane in ["year_support","day_support"]{
         for (l,r) in [("en","simple"),("en","es"),("simple","es")]{
             let lm=&names[l];let rm=&names[r];
             let (module,theorem,source)=gwb_office_pair_source(l,r,lane,lm,rm).unwrap();
             let digest=digest_bytes(source.as_bytes());
             modules.push(json!({"module":module,"source":source,"source_sha256":digest,
                 "dependencies":[lm,rm],"kind":"direct_pair_theorem"}));
             pairs.push(json!({"module":module,"theorem":theorem,"lean_source_sha256":digest,
                 "left":{"edition":l,"module":lm},"right":{"edition":r,"module":rm},
                 "formal_demand_registered":false,"independent_kernel_checked":false,"formal_premise_paid":false}));
         }
     }
     let original=json!({"schema":"slr.gwb-office-pair-proof-source-bundle.v1",
         "same_source_snapshot":true,"candidate_only":true,"formal_premise_paid":false,
         "family_ref":"fixture","consumer_ref":"fixture","bundle_sha256":"fixture",
         "modules":modules,"pairs":pairs});
     let head="a".repeat(40);
     let (sources,manifest)=lower_gwb_office_factored_candidate(&original,&head).unwrap();
     assert_eq!(sources.len(),9);
     assert_eq!(manifest["pair_leaves"].as_object().unwrap().len(),6);
     assert_eq!(sources.values().filter(|s|s.contains("import GwbOfficePinnedEn\\noriginal text")).count(),3);
     let dag=&manifest["factored_source_dag"];
     assert_eq!(dag["nodes"].as_object().unwrap().values().filter(|n|n["kind"]=="shared_import").count(),3);
     for (h,source) in &sources{
         assert_eq!(digest_bytes(source.as_bytes()),format!("sha256:{h}"));
     }
     let mut changed=original;
     changed["modules"][3]["dependencies"][0]=json!("foreign");
     assert!(lower_gwb_office_factored_candidate(&changed,&head).is_err());
 }


 /// Explicit schema migration; run through the original database
 /// administrator, never through the protected issuer's append role.
 pub fn install_gwb_office_pair_anchor_schema(config:&DatabaseConfig)->Result<(),String>{
     let mut db=Client::connect(config.database_url(),NoTls).map_err(|e|e.to_string())?;
     let mut tx=db.transaction().map_err(|e|e.to_string())?;
     tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(|e|e.to_string())?;
     tx.batch_execute(sensiblaw_formal_proof_bridge::SOURCE_PAIR_ANCHOR_SQL).map_err(|e|e.to_string())?;
     tx.commit().map_err(|e|e.to_string())
 }
 fn gwb_field(v:&serde_json::Value,k:&str)->Result<String,String>{
     v[k].as_str().filter(|s|!s.is_empty()).map(str::to_owned).ok_or_else(||format!("missing GWB coordinate {k}"))
 }
 fn gwb_pair_anchor(manifest:&serde_json::Value,leaf:&serde_json::Value)
     ->Result<sensiblaw_formal_proof_bridge::FormalSourcePairAnchor,String>{
     use sensiblaw_formal_proof_bridge::FormalSourcePairAnchor;
     let p=&leaf["pair"];let l=&p["left"];let r=&p["right"];
     Ok(FormalSourcePairAnchor{family_ref:gwb_field(manifest,"family_ref")?,consumer_ref:gwb_field(manifest,"consumer_ref")?,
         query_ref:gwb_field(p,"query_ref")?,left_selector_ref:gwb_field(l,"selector_ref")?,
         right_selector_ref:gwb_field(r,"selector_ref")?,forward_ref:gwb_field(p,"forward_comparison_ref")?,
         backward_ref:gwb_field(p,"backward_comparison_ref")?,left_batch_ref:gwb_field(l,"batch_ref")?,
         right_batch_ref:gwb_field(r,"batch_ref")?,left_revision_ref:gwb_field(l,"source_revision_ref")?,
         right_revision_ref:gwb_field(r,"source_revision_ref")?,statement_digest:gwb_field(leaf,"statement_digest")?})
 }
 /// Register all six exact current direct pair demands and canonical Lean
 /// proposition preimages in a single serializable transaction. Nothing
 /// is paid or independently issued by the runtime.
 pub fn register_gwb_office_pair_demands(config:&DatabaseConfig,family:&str,head:&str)
     ->Result<serde_json::Value,String>{
     use serde_json::json;
     use sensiblaw_formal_proof_bridge::persist_source_pair_demand_tx;
     let mut db=Client::connect(config.database_url(),NoTls).map_err(|e|e.to_string())?;
     let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::Serializable).start().map_err(|e|e.to_string())?;
     tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(|e|e.to_string())?;
     tx.query_one("SELECT family_ref FROM semantic.itir_relational_family WHERE family_ref=$1 FOR UPDATE",&[&family]).map_err(|e|e.to_string())?;
     let original=prepare_gwb_office_pair_proof_sources_on_tx(&mut tx,family).map_err(|e|e.to_string())?;
     let (_,manifest)=lower_gwb_office_factored_candidate(&original,head).map_err(|e|e.to_string())?;
     let leaves=manifest["pair_leaves"].as_object().ok_or("missing original pair leaves")?;
     if leaves.len()!=6{return Err("incomplete original pair cohort".into());}
     let mut registered=Vec::new();
     for (h,leaf) in leaves{
         let a=gwb_pair_anchor(&manifest,leaf)?;
         let preimage=gwb_field(leaf,"statement_preimage")?;
         let demand=persist_source_pair_demand_tx(&mut tx,&a).map_err(|e|e.to_string())?;
         crate::proposition_rows::retain_tx(&mut tx,&demand,preimage.as_bytes())?;
         registered.push(json!({"leaf_source_sha256":h,"query_ref":a.query_ref,
             "left_selector_ref":a.left_selector_ref,"right_selector_ref":a.right_selector_ref,
             "demand_ref":demand.demand_ref,"obligation_ref":demand.obligation_ref,
             "statement_digest":demand.statement_digest,"source_revision_refs":demand.source_revision_refs,
             "formal_premise_paid":false}));
     }
     tx.commit().map_err(|e|e.to_string())?;
     Ok(json!({"schema":"slr.gwb-office-direct-pair-registration.v1","family_ref":family,
         "golden_head":head,"registered":registered,"same_serializable_transaction":true,
         "candidate_only":true,"independent_receipt_issued":false,"proof_payment_created":false}))
 }

 /// Independent source and registered demand regeneration in ONE snapshot.
 /// Mathematical product keys exclude family and consumer so unchanged
 /// source-pair theorems may be reused; the application binds exact scope.
 pub(crate) fn prepare_registered_gwb_office_pairs_on_tx(tx:&mut postgres::Transaction<'_>,family:&str,head:&str)
     ->Result<(BTreeMap<String,String>,serde_json::Value),String>{
     use serde_json::{json,Value};
     use sensiblaw_formal_proof_bridge::{load_open_demand_tx,read_source_pair_anchor_tx};
     let original=prepare_gwb_office_pair_proof_sources_on_tx(tx,family).map_err(|e|e.to_string())?;
     let (sources,mut manifest)=lower_gwb_office_factored_candidate(&original,head).map_err(|e|e.to_string())?;
     let leaves=manifest["pair_leaves"].as_object().ok_or("missing pair leaves")?;
     let mut requests=Vec::new();let mut applications=BTreeMap::<String,Value>::new();
     for (h,leaf) in leaves{
         let a=gwb_pair_anchor(&manifest,leaf)?;let expected=a.demand().map_err(|e|e.to_string())?;
         let d=load_open_demand_tx(tx,&expected.demand_ref).map_err(|e|e.to_string())?;
         if d!=expected||read_source_pair_anchor_tx(tx,&d).map_err(|e|e.to_string())?!=a{
             return Err("foreign registered GWB direct pair demand".into());}
         let candidate=json!({"schema":"slr.jmd-mathematical-candidate-product.v1",
             "domain":"gwb-original-multilingual-office-pair",
             "coordinates":{"golden_head":head,"statement_digest":d.statement_digest,
                 "theorem":leaf["theorem"],"lean_source_sha256":h,
                 "source_witnesses":manifest["factored_source_dag"]["nodes"][h]["requires"]}});
         let work=d.obligation_ref.clone();
         let preimage=serde_json::to_vec(&json!({"schema":"slr.gwb-pair-application-readset.v1",
             "family_ref":family,"query_ref":a.query_ref,"left":leaf["pair"]["left"],"right":leaf["pair"]["right"],
             "forward":a.forward_ref,"backward":a.backward_ref,"answer":leaf["pair"]["candidate_answer"],
             "demand_ref":d.demand_ref,"candidate":candidate})).map_err(|e|e.to_string())?;
         let readset=format!("{:x}",Sha256::digest(&preimage));
         requests.push((d.demand_ref.clone(),d.statement_digest.clone()));
         applications.insert(h.clone(),json!({"work_ref":work,"demand_ref":d.demand_ref,
             "statement_digest":d.statement_digest,"preparation_readset_sha256":readset,"candidate":candidate}));
     }
     let consumer=gwb_field(&manifest,"consumer_ref")?;
     let retained=crate::proposition_rows::load_formal_proposition_preimages_tx(tx,&consumer,"lean4",&requests)?;
     for (h,leaf) in leaves{
         let demand=gwb_field(&applications[h],"demand_ref")?;
         let preimage=gwb_field(leaf,"statement_preimage")?;
         if retained.get(&demand).and_then(|v|v.as_deref())!=Some(preimage.as_bytes()){
             return Err("missing or changed registered GWB Lean statement bytes".into());}
     }
     manifest["registered_applications"]=json!(applications);
     manifest["formal_demand_registered"]=json!(true);
     Ok((sources,manifest))
 }
 pub fn prepare_registered_gwb_office_pairs(config:&DatabaseConfig,family:&str,head:&str)
     ->Result<(BTreeMap<String,String>,serde_json::Value),String>{
     let mut db=Client::connect(config.database_url(),NoTls).map_err(|e|e.to_string())?;
     let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::Serializable).read_only(true).start().map_err(|e|e.to_string())?;
     tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(|e|e.to_string())?;
     let result=prepare_registered_gwb_office_pairs_on_tx(&mut tx,family,head)?;
     tx.commit().map_err(|e|e.to_string())?;Ok(result)
 }


 /// Protected pair receipt issuance through the SAME checked product and
 /// canonical compiled byte owner as indexed JMD. The runtime role cannot
 /// reach this append boundary; no caller-provided receipt or demand accepted.
 /// Every selected leaf is rebound to the exact current family/statement
 /// in the same serializable write transaction. A failed member rolls back.
 pub fn issue_native_gwb_pair_applications(config:&DatabaseConfig,family:&str,head:&str,
     expected:&serde_json::Value,products:&BTreeMap<String,serde_json::Value>,
     compiled:&BTreeMap<String,BTreeMap<String,Vec<u8>>>)
     ->Result<serde_json::Value,String>{
     use serde_json::json;
     use crate::source_report_registered_work::{require_jmd_issuer,issue_checked_application_on_tx};
     use sensiblaw_formal_proof_bridge::load_open_demand_tx;
     if products.is_empty()||products.len()>6||compiled.keys().any(|h|!products.contains_key(h)){
         return Err("invalid selected GWB checked product set".into());}
     let mut db=Client::connect(config.database_url(),NoTls).map_err(|e|e.to_string())?;
     let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::Serializable).start().map_err(|e|e.to_string())?;
     tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(|e|e.to_string())?;
     require_jmd_issuer(&mut tx)?;
     let (_,current)=prepare_registered_gwb_office_pairs_on_tx(&mut tx,family,head)?;
     if current!=*expected{return Err("held_changed_gwb_pair_preparation".into());}
     let original_manifest=read_manifest(&mut tx,family).map_err(|e|e.to_string())?;
     let original_family=read_family_on_client(&mut tx,&original_manifest).map_err(|e|e.to_string())?;
     let applications=current["registered_applications"].as_object().ok_or("missing GWB registered applications")?;
     let leaves=current["pair_leaves"].as_object().ok_or("missing GWB original leaves")?;
     let mut receipts=Vec::new();
     for (h,product) in products{
         let a=applications.get(h).ok_or("unregistered GWB checked leaf")?;
         let l=leaves.get(h).ok_or("unregistered GWB original leaf")?;
         let d=load_open_demand_tx(&mut tx,&gwb_field(a,"demand_ref")?).map_err(|e|e.to_string())?;
         let work=gwb_field(a,"work_ref")?;let readset=gwb_field(a,"preparation_readset_sha256")?;
         let candidate=&a["candidate"];
         let required=current["factored_source_dag"]["nodes"][h]["requires"].as_array().ok_or("missing GWB source witness dependencies")?;
         let inventory=product["compiled_module_content"].as_object().ok_or("missing checked GWB module inventory")?;
         if product["leaf_source_sha256"]!=h.as_str()||product["checker_digest"]!=product["nix_environment_sha256"]
             ||required.len()!=2||required.iter().any(|v|v.as_str().is_none_or(|k|!inventory.contains_key(k)))
             ||!inventory.contains_key(h){
             return Err("foreign GWB checked source closure".into());}
         let result=issue_checked_application_on_tx(&mut tx,&d,head,&work,&readset,candidate,product,
             compiled.get(h),&d.source_revision_refs[0],Some((&original_family,&l["pair"])))?;
         receipts.push(json!({"leaf_source_sha256":h,"query_ref":l["pair"]["query_ref"],
             "left_selector_ref":l["pair"]["left"]["selector_ref"],"right_selector_ref":l["pair"]["right"]["selector_ref"],
             "receipt":result}));
     }
     tx.commit().map_err(|e|e.to_string())?;
     Ok(json!({"schema":"slr.gwb-office-independent-pair-issuance.v1","family_ref":family,
         "receipts":receipts,"same_serializable_transaction":true,"proof_payment_created":false}))
 }


 /// Exact registered cohort admission plan. Every selected receipt is
 /// rediscovered from the protected owner and checked against its original
 /// mathematical product, application readset and native reciprocal binding.
 /// Missing or ambiguous receipt is a hold, never negative support.
 fn gwb_office_pair_payment_plan_on_tx(tx:&mut postgres::Transaction<'_>,family:&str,head:&str)
     ->Result<(PersistedRelationalFamily,serde_json::Value,BTreeMap<String,serde_json::Value>),String>{
     use serde_json::{json,Value};
     use sensiblaw_formal_proof_bridge::{discover_authenticated_formal_evidence_tx,read_source_bound_referee_receipt};
     use crate::source_report_registered_work::validate_checked_product;
     let (_,manifest)=prepare_registered_gwb_office_pairs_on_tx(tx,family,head)?;
     let fm=read_manifest(tx,family).map_err(|e|e.to_string())?;
     let f=read_family_on_client(tx,&fm).map_err(|e|e.to_string())?;
     let leaves=manifest["pair_leaves"].as_object().ok_or("missing GWB original leaves")?;
     let apps=manifest["registered_applications"].as_object().ok_or("missing registered GWB applications")?;
     let mut pairs=Vec::new();let mut paid_by_query=BTreeMap::<String,Vec<ViewPairEvidence>>::new();
     let mut all_by_query=BTreeMap::<String,Vec<ViewPairEvidence>>::new();let mut held=0usize;let mut paid=0usize;
     for (h,l) in leaves{
         let a=apps.get(h).ok_or("missing original registered GWB application")?;
         let p=&l["pair"];let query=gwb_field(p,"query_ref")?;
         let left=gwb_field(&p["left"],"selector_ref")?;let right=gwb_field(&p["right"],"selector_ref")?;
         let demand=gwb_field(a,"demand_ref")?;let statement=gwb_field(a,"statement_digest")?;
         paid_by_query.entry(query.clone()).or_default();all_by_query.entry(query.clone()).or_default();
         let Some((e,locator))=discover_authenticated_formal_evidence_tx(tx,&demand).map_err(|e|e.to_string())? else{
             held+=1;pairs.push(json!({"leaf_source_sha256":h,"query_ref":query,"demand_ref":demand,
                 "status":"held_missing_independent_receipt","locator":null}));continue;
         };
         let raw:Value=serde_json::from_str(&read_source_bound_referee_receipt(tx,&locator).map_err(|e|e.to_string())?)
             .map_err(|e|e.to_string())?;
         let answer=&p["candidate_answer"];
         let binding=reciprocal_proof_binding(&f,&left,&right,&query,&statement,&e.evidence_ref,answer).map_err(|e|e.to_string())?;
         if raw["slr_reciprocal_query_binding"]!=binding||raw["slr_reciprocal_query_answer"]!=*answer||locator.sha!=head{
             return Err("foreign GWB independent pair binding".into());}
         let checked=gwb_field(&raw["slr_checked_product_binding"],"checked_product_sha256")?;
         validate_checked_product(&raw,&a["candidate"],&checked,&gwb_field(a,"work_ref")?,
             &gwb_field(a,"preparation_readset_sha256")?,&demand,&statement,&e.artifact_digest)?;
         let loc=ViewPairEvidence{left_selector_ref:left.clone(),right_selector_ref:right.clone(),
             evidence_ref:e.evidence_ref.clone(),repo:locator.repo.clone(),sha:locator.sha.clone(),path:locator.path.clone(),
             canonical_thread_id:locator.canonical_thread_id.clone()};
         let is_paid:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM formal_bridge.payment WHERE evidence_ref=$1)",&[&e.evidence_ref]).map_err(|e|e.to_string())?.get(0);
         if is_paid{
             authenticated_reciprocal_on_tx(tx,&f,&left,&right,&query,&e.evidence_ref,&locator).map_err(|e|e.to_string())?;
             paid+=1;paid_by_query.get_mut(&query).ok_or("missing GWB query")?.push(loc.clone());
         }
         all_by_query.get_mut(&query).ok_or("missing GWB query")?.push(loc.clone());
         pairs.push(json!({"leaf_source_sha256":h,"query_ref":query,"demand_ref":demand,
             "status":if is_paid{"authenticated_current_payment"}else{"pending_guarded_payment"},
             "locator":loc,"checked_product_sha256":checked}));
     }
     if pairs.len()!=6||all_by_query.len()!=2{return Err("incomplete GWB original query inventory".into());}
     let mut workbenches=BTreeMap::<String,Value>::new();
     let mut query_guards=BTreeMap::<String,Value>::new();
     for (query,locators) in &paid_by_query{
         let view=operator_family_workbench_on_tx(tx,family,query,locators).map_err(|e|e.to_string())?;
         query_guards.insert(query.clone(),json!({"workbench_sha256":view["workbench_sha256"],
             "paid_locators":locators,"available_locators":all_by_query[query]}));
         workbenches.insert(query.clone(),view);
     }
     let plan=json!({"schema":"slr.gwb-office-pair-payment-plan.v1","family_ref":family,"golden_head":head,
         "bundle_sha256":manifest["original_bundle_sha256"],"registered_count":6,
         "authenticated_paid_count":paid,"held_missing_count":held,"pending_count":6-paid-held,
         "pairs":pairs,"query_guards":query_guards,"all_six_independent_receipts_present":held==0,
         "candidate_only":true,"world_truth_paid":false,"writes_database":false});
     let digest=context_digest("slr.gwb-office-pair-payment-plan.v1",&plan).map_err(|e|e.to_string())?;
     Ok((f,json!({"plan":plan,"plan_sha256":digest}),workbenches))
 }
 pub fn inspect_gwb_office_pair_payment_plan(config:&DatabaseConfig,family:&str,head:&str)
     ->Result<serde_json::Value,String>{
     let mut db=Client::connect(config.database_url(),NoTls).map_err(|e|e.to_string())?;
     let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::Serializable).read_only(true).start().map_err(|e|e.to_string())?;
     tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(|e|e.to_string())?;
     let (_,plan,_)=gwb_office_pair_payment_plan_on_tx(&mut tx,family,head)?;
     tx.commit().map_err(|e|e.to_string())?;Ok(plan)
 }
 /// Consumer-only whole original cohort payment, guarded by the current
 /// exact plan. Archive the original query workbenches, pay through the
 /// existing authenticated receiver and reenter both affected signed
 /// query frontiers in ONE serializable transaction.
 pub fn pay_gwb_office_pair_cohort(config:&DatabaseConfig,family:&str,head:&str,expected:&str)
     ->Result<serde_json::Value,String>{
     use serde_json::{json,Value};
     use sensiblaw_formal_proof_bridge::RefereeReceiptLocator;
     let mut db=Client::connect(config.database_url(),NoTls).map_err(|e|e.to_string())?;
     let mut tx=db.build_transaction().isolation_level(postgres::IsolationLevel::Serializable).start().map_err(|e|e.to_string())?;
     tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(|e|e.to_string())?;
     tx.query_one("SELECT family_ref FROM semantic.itir_relational_family WHERE family_ref=$1 FOR UPDATE",&[&family]).map_err(|e|e.to_string())?;
     let (f,guard,views)=gwb_office_pair_payment_plan_on_tx(&mut tx,family,head)?;
     if guard["plan_sha256"]!=expected{return Err("held_changed_gwb_payment_plan".into());}
     let plan=&guard["plan"];
     if plan["all_six_independent_receipts_present"]!=true{
         tx.rollback().map_err(|e|e.to_string())?;
         return Ok(json!({"status":"held_incomplete_independent_pair_cohort","guard":guard,"writes_database":false}));
     }
     if plan["authenticated_paid_count"]==6{
         tx.rollback().map_err(|e|e.to_string())?;
         return Ok(json!({"schema":"slr.gwb-office-guarded-pair-cohort-payment.v1","status":"already_paid_current_cohort",
             "family_ref":family,"guard":guard,"new_payment_count":0,"query_frontiers":views,
             "all_six_formal_premises_paid":true,"writes_database":false,"world_truth_paid":false}));
     }
     let query_guards=plan["query_guards"].as_object().ok_or("missing GWB query guards")?;
     let mut archives=BTreeMap::new();
     for (query,view) in &views{
         archives.insert(query.clone(),archive_operator_history_on_tx(&mut tx,&f,Some(view),
             "guarded_gwb_pair_cohort_pre_payment",expected).map_err(|e|e.to_string())?);
     }
     let mut payments=Vec::new();let mut affected=BTreeSet::<String>::new();
     for row in plan["pairs"].as_array().ok_or("missing guarded GWB pair inventory")?{
         if row["status"]=="authenticated_current_payment"{continue;}
         if row["status"]!="pending_guarded_payment"{return Err("foreign GWB payment disposition".into());}
         let loc:ViewPairEvidence=serde_json::from_value(row["locator"].clone()).map_err(|e|e.to_string())?;
         let locator=RefereeReceiptLocator{repo:loc.repo,sha:loc.sha,path:loc.path,canonical_thread_id:loc.canonical_thread_id};
         let payment=pay_authenticated_reciprocal_for_family_on_tx(&mut tx,&f,&loc.left_selector_ref,&loc.right_selector_ref,
             &gwb_field(row,"query_ref")?,&loc.evidence_ref,&locator).map_err(|e|e.to_string())?;
         if payment["formal_premise_paid"]!=true{return Err("unpaid original GWB formal premise".into());}
         for v in payment["reopen_refs"].as_array().ok_or("missing formal affected refs")?{
             affected.insert(v.as_str().ok_or("invalid formal affected ref")?.to_owned());
         }
         payments.push(payment);
     }
     // Current query reentry is the original signed family workbench, not
     // an invented numeric wake or transitive cross-language licence.
     let mut after=BTreeMap::<String,Value>::new();
     for (query,g) in query_guards{
         let locators:Vec<ViewPairEvidence>=serde_json::from_value(g["available_locators"].clone()).map_err(|e|e.to_string())?;
         if locators.len()!=3{return Err("incomplete direct GWB query coverage".into());}
         let view=operator_family_workbench_on_tx(&mut tx,family,query,&locators).map_err(|e|e.to_string())?;
         after.insert(query.clone(),view);
     }
     let new_count=payments.len();
     if plan["authenticated_paid_count"].as_u64().ok_or("invalid prior paid count")?+new_count as u64!=6{
         return Err("incomplete original GWB paid cohort".into());}
     tx.commit().map_err(|e|e.to_string())?;
     Ok(json!({"schema":"slr.gwb-office-guarded-pair-cohort-payment.v1","status":"current_direct_pair_cohort_paid",
         "family_ref":family,"guard_sha256":expected,"pre_payment_archives":archives,"payments":payments,
         "new_payment_count":new_count,"all_six_formal_premises_paid":true,"affected_refs":affected,
         "query_frontiers":after,"both_affected_queries_reentered":true,"same_serializable_transaction":true,
         "global_frontier_complete":false,"creates_semantic_authority":false,"world_truth_paid":false,"writes_database":true}))
 }

/// Discover only exact independently issued direct pair receipts for a
/// current family. Receipt existence is not consumer payment; the original
/// guarded receiver must still consume an independently checked open demand.
/// Never infer a missing pair or copy the controlled evaluation's signs.
pub fn discover_reciprocal_referee_pairs(config:&DatabaseConfig,family_ref:&str,query:&str)
    ->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::{json,Value};
    use sensiblaw_formal_proof_bridge::{RefereeReceiptLocator,read_source_bound_referee_receipt,
        discover_authenticated_formal_evidence_tx,load_open_demand_tx};
    if family_ref.trim().is_empty()||query.trim().is_empty()||query.len()>2048{
        return Err(RelationalFamilyError::ReciprocalProofBinding);}
    let mut db=Client::connect(config.database_url(),NoTls)?;
    let mut tx=db.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE READ ONLY; SET LOCAL statement_timeout='75000ms'")?;
    let manifest=read_manifest(&mut tx,family_ref)?;
    let family=read_family_on_client(&mut tx,&manifest)?;
    if family.superseded_by.is_some(){return Err(RelationalFamilyError::ChangedReplay);}
    require_operator_scope(&mut tx,&manifest)?;
    let selectors=family.projection.sources.iter().map(|s|s.selector_ref.as_str()).collect::<BTreeSet<_>>();
    let rows=tx.query("SELECT r.repo,r.sha,r.path,r.canonical_thread_id
      FROM formal.referee_receipt r
      WHERE r.receipt_json @> jsonb_build_object('status','verified','kernel_handoff_eligible',true,
        'authority_kind','isolated_kernel_check','candidate_only',false,'establishes_proof',true,
        'slr_reciprocal_query_binding',jsonb_build_object('schema','slr-reciprocal-source-query-binding-v1',
          'family_ref',$1::text,'consumer_ref',$2::text,'query_ref',$3::text))
      ORDER BY r.repo,r.sha,r.path,r.canonical_thread_id LIMIT 91",
      &[&family_ref,&family.projection.consumer_ref,&query])?;
    if rows.len()>90{return Err(RelationalFamilyError::ReciprocalProofBinding);}
    let mut candidates=BTreeMap::<(String,String),Vec<(ViewPairEvidence,Value)>>::new();
    for row in rows{
        let locator=RefereeReceiptLocator{repo:row.get(0),sha:row.get(1),path:row.get(2),canonical_thread_id:row.get(3)};
        let receipt:Value=serde_json::from_str(&read_source_bound_referee_receipt(&mut tx,&locator)?)?;
        let binding=&receipt["slr_reciprocal_query_binding"];let premise=&receipt["slr_premise_binding"];
        let field=|v:&Value,k:&str|v[k].as_str().filter(|x|!x.is_empty()).map(str::to_owned)
            .ok_or(RelationalFamilyError::ReciprocalProofBinding);
        let left=field(binding,"left_selector_ref")?;let right=field(binding,"right_selector_ref")?;
        if left==right||!selectors.contains(left.as_str())||!selectors.contains(right.as_str()){
            return Err(RelationalFamilyError::ReciprocalProofBinding);}
        let evidence=field(premise,"evidence_ref")?;let statement=field(premise,"statement_digest")?;
        let answer=&receipt["slr_reciprocal_query_answer"];signed_view_answer(answer,query)?;
        if reciprocal_proof_binding(&family,&left,&right,query,&statement,&evidence,answer)?!=*binding{
            return Err(RelationalFamilyError::ReciprocalProofBinding);}
        let demand=field(premise,"demand_ref")?;
        let paid:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM formal_bridge.payment WHERE evidence_ref=$1)",&[&evidence])?.get(0);
        let proof=if paid{
            authenticated_reciprocal_on_tx(&mut tx,&family,&left,&right,query,&evidence,&locator)?;
            json!({"status":"authenticated_current_payment","formal_premise_paid":true})
        }else{
            // The original formal owner verifies exact demand and the
            // independent referee receipt; a generic source-only theorem
            // or another pair's theorem cannot be consumed here.
            let open=load_open_demand_tx(&mut tx,&demand)?;
            if open.target_prover!="lean"||!matches!(open.statement_language.as_str(),"lean"|"lean4")
                ||open.consumer_ref!=family.projection.consumer_ref||open.statement_digest!=statement
                ||!["left_source_revision_ref","right_source_revision_ref"].iter().all(|k|
                    binding[*k].as_str().is_some_and(|r|open.source_revision_refs.iter().any(|s|s==r))){
                return Err(RelationalFamilyError::ReciprocalProofBinding);}
            let Some((input,selected))=discover_authenticated_formal_evidence_tx(&mut tx,&demand)? else{
                return Err(RelationalFamilyError::ReciprocalProofBinding);};
            if input.evidence_ref!=evidence||selected!=locator{return Err(RelationalFamilyError::ReciprocalProofBinding);}
            json!({"status":"independently_issued_pending_guarded_payment","formal_premise_paid":false,"demand_ref":demand})
        };
        let key=if left<right{(left.clone(),right.clone())}else{(right.clone(),left.clone())};
        candidates.entry(key).or_default().push((ViewPairEvidence{
            left_selector_ref:left,right_selector_ref:right,evidence_ref:evidence,
            repo:locator.repo,sha:locator.sha,path:locator.path,canonical_thread_id:locator.canonical_thread_id},proof));
    }
    let mut pairs=Vec::new();let mut paid_locators=Vec::new();let mut pending_locators=Vec::new();let mut used=BTreeSet::new();
    for &left in &selectors{for &right in &selectors{
        if left>=right{continue;}
        let key=(left.to_owned(),right.to_owned());
        let mut found=candidates.remove(&key).unwrap_or_default();
        let (status,locator)=match found.len(){
            0=>("held_missing_independent_receipt",Value::Null),
            1=>{
                let (loc,proof)=found.pop().ok_or(RelationalFamilyError::ReciprocalProofBinding)?;
                if !used.insert(loc.evidence_ref.clone()){return Err(RelationalFamilyError::ReciprocalProofBinding);}
                let value=serde_json::to_value(loc)?;
                if proof["formal_premise_paid"]==true{
                    paid_locators.push(value.clone());("authenticated_current_payment",value)
                }else{pending_locators.push(value.clone());("independently_issued_pending_guarded_payment",value)}
            },
            _=>("held_ambiguous_independent_receipts",Value::Null)
        };
        pairs.push(json!({"left_selector_ref":left,"right_selector_ref":right,"status":status,"locator":locator}));
    }}
    if !candidates.is_empty(){return Err(RelationalFamilyError::ReciprocalProofBinding);}
    Ok({
        let value=json!({"schema":"slr.reciprocal-referee-discovery.v1","family_ref":family_ref,
            "consumer_ref":family.projection.consumer_ref,"query_ref":query,"pair_count":pairs.len(),"pairs":pairs,
            "paid_locators":paid_locators,"pending_guarded_payment_locators":pending_locators,
            "shared_read_only_transaction":true,"writes_database":false,"derives_transitive_licences":false,
            "creates_semantic_authority":false,"world_truth_paid":false});
        tx.commit()?;value
    })
}

/// The referee owns the signed pair answer. A caller supplies coordinates
/// only, never signs, a coverage assertion, or a theorem result.
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ViewPairEvidence {
    pub left_selector_ref:String,
    pub right_selector_ref:String,
    pub evidence_ref:String,
    pub repo:String,
    pub sha:String,
    pub path:String,
    pub canonical_thread_id:String,
}

#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct SignedViewSupport { positive:bool, negative:bool }

impl SignedViewSupport {
    // Independent evidence axes, not a net sum. (true,true) is not
    // identical to (false,false), and unavailable remains Option::None.
    fn delta_to(self,other:Self)->[Trit;2]{
        [Trit::membership_delta(self.positive,other.positive),
         Trit::membership_delta(self.negative,other.negative)]
    }
    fn from_delta_pole(delta:[Trit;2],pole:Trit)->Self{
        Self{positive:delta[0]==pole,negative:delta[1]==pole}
    }
    fn empty(self)->bool{!self.positive&&!self.negative}
}

#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
struct SignedViewAnswer {
    schema:String,query_ref:String,
    left_support:Option<SignedViewSupport>,
    right_support:Option<SignedViewSupport>,
}
fn signed_view_answer(raw:&serde_json::Value,query:&str)->Result<SignedViewAnswer,RelationalFamilyError>{
    // Option fields must be present even when explicitly unavailable.
    if raw.get("left_support").is_none()||raw.get("right_support").is_none(){
        return Err(RelationalFamilyError::ReciprocalProofBinding);
    }
    let answer:SignedViewAnswer=serde_json::from_value(raw.clone())?;
    if answer.schema!="slr.signed-view-query-answer.v1"||answer.query_ref!=query{
        return Err(RelationalFamilyError::ReciprocalProofBinding);
    }
    Ok(answer)
}

fn signed_pair_delta(left:Option<SignedViewSupport>,right:Option<SignedViewSupport>)->serde_json::Value{
    use serde_json::json;
    match (left,right){
        (Some(l),Some(r))=>{
            let delta=l.delta_to(r);
            let lost=SignedViewSupport::from_delta_pole(delta,Trit::Neg);
            let gained=SignedViewSupport::from_delta_pole(delta,Trit::Pos);
            json!({"status":if lost.empty()&&gained.empty(){"preserved"}else{"different"},
                "left_support":l,"right_support":r,"lost":lost,"gained":gained,
                "opposed_signs":(l.positive&&r.negative)||(l.negative&&r.positive),
                "bounded_signed_support_equal":l==r})
        },
        _=>json!({"status":"unavailable_answer","left_support":left,"right_support":right,
            "lost":null,"gained":null,"opposed_signs":null,"bounded_signed_support_equal":null})
    }
}

/// Reopen one current native family and the exact independently authenticated
/// pair receipts under the same read-only transaction. All unordered pairs
/// remain eligible; missing pair evidence stays held (even on a connected
/// proof graph). Never infer a pair licence by transitivity or source identity.
/// Only the bounded signed answer is compared, not all-language coverage.

/// Consumer-scoped finite review geometry. A reciprocal orbit is a
/// partition of original directed residual occurrences, not a semantic
/// equivalence class. Directional/nonmatching residuals stay singleton.
fn reciprocal_residual_orbits(family:&PersistedRelationalFamily)->Result<Vec<serde_json::Value>,RelationalFamilyError>{
    use serde_json::{json,Value};
    let mut cells=BTreeMap::<String,Vec<Value>>::new();
    let mut count=0usize;
    for pair in &family.projection.directed_comparisons{
        for (ordinal,residual) in pair.comparison.residuals.iter().enumerate(){
            let forward=pair.left_selector_ref<pair.right_selector_ref;
            let (a,b,l,r)=if forward{(&pair.left_selector_ref,&pair.right_selector_ref,&residual.left_ref,&residual.right_ref)}
                else{(&pair.right_selector_ref,&pair.left_selector_ref,&residual.right_ref,&residual.left_ref)};
            // Keep obligation kind and exact role/context discriminator in
            // the key; never quotient two merely similar missing factors.
            let key=digest_bytes(&serde_json::to_vec(&(a,b,&residual.kind,l,r,&residual.obligation_ref))?);
            let residual_ref=format!("residual:relational:{}",digest_bytes(&serde_json::to_vec(&(&pair.comparison.comparison_ref,ordinal,residual))?));
            let demand=family.projection.acquisition_demands.iter().find(|d|
                d.obligation.comparison_ref==pair.comparison.comparison_ref&&
                d.obligation.residual_obligation_ref==residual.obligation_ref&&d.exact_residuals.contains(residual))
                .ok_or(RelationalFamilyError::ChangedReplay)?;
            let review=family.residual_review_items.iter().find(|r|r.obligation_ref==demand.obligation.obligation_ref)
                .ok_or(RelationalFamilyError::ChangedReplay)?;
            let life=family.acquisition_lifecycles.iter().find(|l|l.obligation_ref==demand.obligation.obligation_ref)
                .ok_or(RelationalFamilyError::ChangedReplay)?;
            cells.entry(key).or_default().push(json!({"residual_ref":residual_ref,
                "comparison_ref":pair.comparison.comparison_ref,"ordinal":ordinal,"forward":forward,
                "left_selector_ref":pair.left_selector_ref,"right_selector_ref":pair.right_selector_ref,
                "exact_residual":residual,"obligation":demand.obligation,"research_review":review,
                "lifecycle":life,"residual_paid":false}));
            count+=1;
        }
    }
    let mut out=Vec::new();
    for (key,mut members) in cells{
        members.sort_by_key(|r|(r["forward"].as_bool().unwrap_or(false),r["ordinal"].as_u64().unwrap_or(0)));
        // Multiple residual occurrences with the same orientation are not
        // a bijection. Keep the entire underidentified fibre.
        let f=members.iter().filter(|r|r["forward"]==true).count();
        let b=members.len()-f;
        let status=match(f,b){(1,1)=>"exact_reverse_coordinate_pair",(1,0)|(0,1)=>"directional_singleton",_=>"ambiguous_multiplicity"};
        let orbit_ref=format!("residual-orbit:{}",digest_bytes(&serde_json::to_vec(&(&family.family_ref,&key))?));
        out.push(json!({"orbit_ref":orbit_ref,"coordinate_key":key,"members":members,
            "forward_count":f,"backward_count":b,"coordinate_status":status,
            "semantic_equivalence_paid":false,"residual_paid":false}));
    }
    if out.iter().map(|r|r["members"].as_array().map_or(0,Vec::len)).sum::<usize>()!=count{
        return Err(RelationalFamilyError::ChangedReplay);
    }
    Ok(out)
}
/// Reopen exact S29 item and its immutable accepted/rejected history. The
/// candidate review concerns this finite orbit only, not the truth of a
/// proposition, a QID admission or permission to omit source material.
fn orbit_review_item(family:&PersistedRelationalFamily,orbit:&serde_json::Value)->Result<ReviewItem,RelationalFamilyError>{
    let orbit_ref=orbit["orbit_ref"].as_str().ok_or(RelationalFamilyError::ChangedReplay)?;
    let members=orbit["members"].as_array().ok_or(RelationalFamilyError::ChangedReplay)?;
    let mut provenance=vec![family.family_ref.clone(),orbit_ref.into()];
    let mut source_refs=BTreeSet::new();
    for m in members{
        for k in ["residual_ref","comparison_ref"]{
            provenance.push(m[k].as_str().ok_or(RelationalFamilyError::ChangedReplay)?.into());
        }
        let o:AcquisitionObligation=serde_json::from_value(m["obligation"].clone())?;
        provenance.push(o.obligation_ref);
        source_refs.extend(o.source_revision_refs);
    }
    provenance.sort();provenance.dedup();
    Ok(ReviewItem{review_item_ref:format!("review-item:{orbit_ref}"),semantic_ref:orbit_ref.into(),
        item_kind:ReviewItemKind::SourceCorrespondence,
        reason:"Review the exact residual-coordinate correspondence hypothesis; acceptance is not semantic or identity payment".into(),
        provenance_refs:provenance,source_refs:source_refs.into_iter().collect(),
        current_status:ReviewStatus::Pending,available_actions:vec![ReviewAction::Accept,ReviewAction::Reject,ReviewAction::Abstain,ReviewAction::OpenSource],
        affected_consumer_refs:vec![family.projection.consumer_ref.clone()],candidate_only:true,
        creates_semantic_authority:false,applicability_promoted:false,claim_truth_promoted:false})
}
fn orbit_review_history(tx:&mut impl GenericClient,item:&ReviewItem)->Result<Vec<serde_json::Value>,RelationalFamilyError>{
    use serde_json::json;
    let rows=tx.query("SELECT command_ref,reviewer_ref,action_ref,effect_ref,effect_value_ref,semantic_ref,
        candidate_only,creates_semantic_authority,applicability_promoted,claim_truth_promoted
        FROM semantic.review_receipt WHERE review_item_ref=$1 ORDER BY command_ref",&[&item.review_item_ref])?;
    let mut result=Vec::new();
    for row in rows{
        if row.get::<_,String>(5)!=item.semantic_ref||!row.get::<_,bool>(6)||
            row.get::<_,bool>(7)||row.get::<_,bool>(8)||row.get::<_,bool>(9){return Err(RelationalFamilyError::ChangedReplay);}
        result.push(json!({"command_ref":row.get::<_,String>(0),"reviewer_ref":row.get::<_,String>(1),
            "action":row.get::<_,String>(2),"effect":row.get::<_,String>(3),
            "effect_value":row.get::<_,Option<String>>(4)}));
    }
    Ok(result)
}
/// One endpoint-oriented closure packet over the existing REL, INV, S29,
/// PNF and authenticated reciprocal query owners. No caller evidence body
/// or source literal can enter this readback.
pub fn inspect_family_closure(config:&DatabaseConfig,family_ref:&str,query:&str,
    requests:&[ViewPairEvidence],prepare_reviews:bool,expected:Option<&str>)
    ->Result<serde_json::Value,RelationalFamilyError>{
    let mut connection=Client::connect(config.database_url(),NoTls)?;
    let mut tx=connection.transaction()?;
    if prepare_reviews{
        tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE; SET LOCAL statement_timeout='90000ms'; SET LOCAL lock_timeout='5000ms'")?;
    }else{
        tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    }
    let packet=family_closure_on_tx(&mut tx,family_ref,query,requests,prepare_reviews,expected)?;
    tx.commit()?;
    Ok(packet)
}

fn family_closure_on_tx(tx:&mut postgres::Transaction<'_>,family_ref:&str,query:&str,
    requests:&[ViewPairEvidence],prepare_reviews:bool,expected:Option<&str>)
    ->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::{json,Value};
    let (family,cohort)=read_view_cohort_snapshot_on_tx(&mut *tx,family_ref,query,requests)?;
    if family.superseded_by.is_some(){return Err(RelationalFamilyError::ChangedReplay);}
    let manifest=read_manifest(&mut *tx,family_ref)?;
    let orbits=reciprocal_residual_orbits(&family)?;
    let scope=digest_bytes(&serde_json::to_vec(&(&manifest,query,requests,&orbits,&cohort))?);
    if prepare_reviews&&expected!=Some(scope.as_str()){return Err(RelationalFamilyError::ChangedReplay);}
    let mut review_rows=Vec::new();
    let mut protected=Vec::new();
    let mut original_sources=Vec::new();
    // Exact source-region and factor inverse, using the native selector's
    // parser batch, not guessed factor IDs from a string or numeric chart.
    let refs=manifest.members.iter().map(|s|s.selector_ref.clone()).collect::<Vec<_>>();
    let (_,selectors)=load_relational_selection_on_client(&mut *tx,&manifest.consumer_ref,&refs)?;
    for selector in &selectors{
        let source=family.projection.sources.iter().find(|s|s.selector_ref==selector.selector_ref)
            .ok_or(RelationalFamilyError::ChangedReplay)?;
        let obs=&source.observation;
        let mut factors=Vec::new();
        let mut source_region=Value::Null;
        if let Some(batch_ref)=selector.batch_ref.as_deref(){
            let batch=crate::candidate_pnf_store::load_candidate_pnf_batch_with_client(&mut *tx,batch_ref)
                .map_err(|_|RelationalFamilyError::ChangedReplay)?.ok_or(RelationalFamilyError::ChangedReplay)?;
            if !batch.candidate_only||batch.semantic_admission_paid||batch.claim_truth_paid||
                batch.exact_span_ref!=obs.source_span_ref||batch.parser_receipt_ref!=obs.parser_or_producer_ref{
                return Err(RelationalFamilyError::ChangedReplay);
            }
            let (stored,text)=crate::generic_source_content_store::load_generic_text_source_on_client(&mut *tx,&obs.source_revision_ref)
                .map_err(|_|RelationalFamilyError::ChangedReplay)?;
            let chars=text.chars().collect::<Vec<_>>();
            let selected=BTreeSet::from_iter(std::iter::once(obs.predicate_candidate_ref.as_str())
                .chain(obs.role_bindings.iter().map(|r|r.filler_candidate_ref.as_str())));
            let mut seen=BTreeSet::new();
            for f in &batch.factors{
                let a=f.source_start_char as usize;let b=f.source_end_char as usize;
                if !f.candidate_only||a>=b||b>chars.len()||chars[a..b].iter().collect::<String>()!=f.surface||
                    !seen.insert(f.candidate_ref.as_str()){return Err(RelationalFamilyError::ChangedReplay);}
                factors.push(json!({"factor_ref":f.candidate_ref,"span":[a,b],"literal":f.surface,"lemma":f.lemma,
                    "original_coarse_role":format!("{:?}",f.role),"dependency":f.dependency_ref,
                    "selected_head_or_child":selected.contains(f.candidate_ref.as_str())}));
            }
            if !selected.is_subset(&seen){return Err(RelationalFamilyError::ChangedReplay);}
            let parser=obs.parser_or_producer_ref.strip_prefix("db-parser:")
                .and_then(|p|p.strip_suffix(&format!(":{}",obs.source_span_ref)))
                .filter(|s|!s.is_empty()).ok_or(RelationalFamilyError::ChangedReplay)?;
            source_region=json!({"revision":obs.source_revision_ref,"region_ref":obs.source_span_ref,
                "parser_run_ref":parser,"content_digest_ref":stored.content_digest_ref,
                "acquisition_receipt_ref":stored.acquisition_receipt_ref,"batch_ref":batch_ref});
        }
        let related=orbits.iter().filter(|o|o["members"].as_array().is_some_and(|m|m.iter().any(|r|
            r["left_selector_ref"]==selector.selector_ref||r["right_selector_ref"]==selector.selector_ref)))
            .map(|o|o["orbit_ref"].clone()).collect::<Vec<_>>();
        let formal=cohort["pairs"].as_array().ok_or(RelationalFamilyError::ChangedReplay)?.iter()
            .filter(|p|!p["authenticated_pair"].is_null()&&
                (p["left_selector_ref"]==selector.selector_ref||p["right_selector_ref"]==selector.selector_ref))
            .map(|p|p["authenticated_pair"].clone()).collect::<Vec<_>>();
        protected.push(json!({"selector_ref":selector.selector_ref,"source_revision_ref":obs.source_revision_ref,
            "source_span_ref":obs.source_span_ref,"source_region":source_region,"orbit_refs":related,
            "authenticated_pair_evidence":formal,"formal_protection_joined":!formal.is_empty(),
            "protect_from_omission":true,"semantic_omission_authorized":false}));
        original_sources.push(json!({"selector_ref":selector.selector_ref,"observation":obs,"original_batch_factors":factors,
            "source_region":source_region,"non_pnf_source_inverse_retained":selector.batch_ref.is_none()}));
    }
    for orbit in &orbits{
        let expected_item=orbit_review_item(&family,orbit)?;
        let item=if prepare_reviews{
            Some(persist_review_projection_on_tx(&mut *tx,&expected_item)?)
        }else{
            load_review_item_with_client(&mut *tx,&expected_item.review_item_ref)?
        };
        let (status,history)=if let Some(item)=item{
            if !same_review_projection_shape(&canonical_review_item_for_persistence(expected_item.clone()),&item){
                return Err(RelationalFamilyError::ChangedReplay);
            }
            (review_status_tag(item.current_status),orbit_review_history(&mut *tx,&item)?)
        }else{("not_prepared",Vec::new())};
        review_rows.push(json!({"orbit":orbit,"review_item_ref":expected_item.review_item_ref,
            "review_status":status,"review_history":history,
            "identity_paid":false,"semantic_residual_paid":false}));
    }
    // All source regions are protected regardless of review status. The
    // formal join is explicit and only bounded to supplied authenticated pairs.
    let packet=json!({"schema":"slr.family-closure.v1","family_ref":family_ref,"consumer_ref":manifest.consumer_ref,
        "query_ref":query,"scope_digest":scope,"residual_occurrence_count":orbits.iter().map(|o|o["members"].as_array().map_or(0,Vec::len)).sum::<usize>(),
        "orbit_count":orbits.len(),"review_rows":review_rows,"sources":original_sources,
        "protected_source_regions":protected,"authenticated_cohort":cohort,
        "all_recorded_residuals_retained":true,"all_source_occurrences_protected_from_omission":true,
        "semantic_omission_count":0,"candidate_only":true,"identity_paid":false,
        "formal_consumer_equivalence_paid":false,"world_truth_paid":false,
        "creates_access_authority":false,"writes_database":prepare_reviews});
    Ok(packet)
}


/// Operator projection over the existing authenticated pair cohort and
/// original family closure. Mary fact-review and comparative media coverage
/// are consumer views, not new canonical fact stores. Never infer a denial
/// from missing coverage, or a publication's politics from the proposition.
fn operator_pair_coverage(cohort:&serde_json::Value,selectors:&BTreeSet<String>)
    ->Result<Vec<serde_json::Value>,RelationalFamilyError>{
    use serde_json::{json,Value};
    let bad=||RelationalFamilyError::ChangedReplay;
    let mut seen=BTreeSet::new();
    let mut out=Vec::new();
    for p in cohort["pairs"].as_array().ok_or_else(bad)?{
        let l=p["left_selector_ref"].as_str().ok_or_else(bad)?;
        let r=p["right_selector_ref"].as_str().ok_or_else(bad)?;
        if l>=r||!selectors.contains(l)||!selectors.contains(r)||!seen.insert((l,r)){return Err(bad());}
        let forward=&p["forward"];let backward=&p["backward"];
        let status=forward["status"].as_str().ok_or_else(bad)?;
        if backward["status"]!=status||forward["left_support"]!=backward["right_support"]
            ||forward["right_support"]!=backward["left_support"]{return Err(bad());}
        let classify=|support:&Value|->Result<&'static str,RelationalFamilyError>{
            if support.is_null(){return Ok("unavailable");}
            let pos=support["positive"].as_bool().ok_or_else(bad)?;
            let neg=support["negative"].as_bool().ok_or_else(bad)?;
            Ok(match(pos,neg){(true,true)=>"both_supported",(true,false)=>"positive_only",
                (false,true)=>"negative_only",(false,false)=>"checked_zero"})
        };
        let (left,right,kind)=match status{
            "missing_authenticated_pair"=>{
                if !p["authenticated_pair"].is_null()||!forward["left_support"].is_null()||!forward["right_support"].is_null(){return Err(bad());}
                ("unlicensed","unlicensed","licence_required")
            },
            "unavailable_answer"=>{
                if p["authenticated_pair"].is_null(){return Err(bad());}
                let l=classify(&forward["left_support"])?;let r=classify(&forward["right_support"])?;
                if l!="unavailable"&&r!="unavailable"{return Err(bad());}
                (l,r,"answer_unavailable")
            },
            "preserved"|"different"=>{
                if p["authenticated_pair"].is_null(){return Err(bad());}
                let l=classify(&forward["left_support"])?;let r=classify(&forward["right_support"])?;
                if l=="unavailable"||r=="unavailable"||(l==r)!=(status=="preserved")
                    ||forward["lost"]!=backward["gained"]||forward["gained"]!=backward["lost"]{return Err(bad());}
                let kind=if status=="preserved"{"bounded_support_preserved"}
                    else if forward["opposed_signs"]==true{"opposed_recorded_support"}
                    else{"bounded_support_asymmetry"};
                (l,r,kind)
            },
            _=>return Err(bad())
        };
        out.push(json!({"pair_ref":p["pair_ref"],"left_selector_ref":l,"right_selector_ref":r,
            "left_support_state":left,"right_support_state":right,"comparison_state":kind,
            "forward_comparison_ref":p["forward_comparison_ref"],"backward_comparison_ref":p["backward_comparison_ref"],
            "forward":forward,"backward":backward,
            "coverage_omission_established":false,"publisher_bias_inferred":false,
            "source_independence_paid":false}));
    }
    let n=selectors.len();
    if seen.len()!=n.saturating_mul(n.saturating_sub(1))/2{return Err(bad());}
    Ok(out)
}


/// The existing canonical source owner establishes byte identity, not
/// editorial identity. Group only exact recorded coordinates; preserve
/// every selector in the inverse. Missing coordinates are never grouped.
fn operator_genealogy_groups(rows:&[serde_json::Value])->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::json;
    let bad=||RelationalFamilyError::ChangedReplay;
    let mut seen=BTreeSet::new();
    let mut groups=BTreeMap::<(&str,String),Vec<String>>::new();
    let mut unbound=Vec::new();
    for row in rows{
        let selector=row["selector_ref"].as_str().ok_or_else(bad)?;
        if !seen.insert(selector){return Err(bad());}
        if row["status"]=="source_owner_unbound"{unbound.push(selector);continue;}
        if row["status"]!="canonical_bytes_reverified"{return Err(bad());}
        for (kind,key) in [("source_revision","source_revision_ref"),("source","source_ref"),
            ("canonical_bytes","content_digest_ref"),("acquisition_receipt","acquisition_receipt_ref"),
            ("provider","provider_ref")]{
            let v=row["canonical_source"][key].as_str().filter(|s|!s.is_empty()).ok_or_else(bad)?;
            groups.entry((kind,v.to_owned())).or_default().push(selector.to_owned());
        }
        if let Some(raw)=row["opening"]["raw_sha256"].as_str(){
            if raw.is_empty(){return Err(bad());}
            groups.entry(("recorded_raw_archive_digest",raw.to_owned())).or_default().push(selector.to_owned());
        }
    }
    Ok(json!({"coordinate_groups":groups.into_iter().map(|((kind,value),mut selectors)|{
        selectors.sort();
        json!({"coordinate_kind":kind,"coordinate_ref":value,"selector_refs":selectors})
    }).collect::<Vec<_>>(),"unbound_selector_refs":unbound,"source_independence_paid":false,
    "syndication_direction_paid":false,"publisher_ownership_paid":false,"publisher_bias_paid":false}))
}

fn operator_source_genealogy(tx:&mut postgres::Transaction<'_>,sources:&[serde_json::Value])
    ->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::{json,Value};
    use crate::generic_source_content_store::{load_generic_text_source_on_client,generic_opening_digest,
        canonical_opened_source_revision_ref};
    let bad=||RelationalFamilyError::ChangedReplay;
    let opening_exists:bool=tx.query_one("SELECT to_regclass('ingest.generic_source_opening') IS NOT NULL",&[])?.get(0);
    let generic_exists:bool=tx.query_one("SELECT to_regclass('ingest.generic_source_revision') IS NOT NULL",&[])?.get(0);
    let mut cache=BTreeMap::<String,Value>::new();
    let mut out=Vec::new();
    for item in sources{
        let selector=item["selector_ref"].as_str().ok_or_else(bad)?;
        let rev=item["observation"]["source_revision_ref"].as_str().ok_or_else(bad)?;
        if !cache.contains_key(rev){
            let exists=if generic_exists{tx.query_one("SELECT EXISTS(SELECT 1 FROM ingest.generic_source_revision WHERE source_revision_ref=$1)",&[&rev])?.get::<_,bool>(0)}else{false};
            let v=if !exists{
                json!({"status":"source_owner_unbound","source_revision_ref":rev})
            }else{
                let (source,text)=load_generic_text_source_on_client(tx,rev).map_err(PersistedRelationalObservationError::from)?;
                let opening=if opening_exists{
                    match tx.query_opt("SELECT opening_digest,opening_receipt FROM ingest.generic_source_opening WHERE source_revision_ref=$1",&[&rev])?{
                        None=>Value::Null,
                        Some(r)=>{
                            let digest:String=r.get(0);let body:Value=r.get(1);
                            if generic_opening_digest(&body).map_err(PersistedRelationalObservationError::from)?!=digest
                                ||body["canonical_sha256"]!=source.content_digest_ref
                                ||body["canonical_utf8_bytes"].as_u64()!=Some(text.len() as u64)
                                ||canonical_opened_source_revision_ref(&source.source_ref,&source.provider_ref,&source.acquisition_receipt_ref,&body)
                                    .map_err(PersistedRelationalObservationError::from)?!=rev{return Err(bad());}
                            body
                        }
                    }
                }else{Value::Null};
                json!({"status":"canonical_bytes_reverified","canonical_source":source,"opening":opening,
                    "raw_archive_bytes_reverified":false})
            };
            cache.insert(rev.to_owned(),v);
        }
        let mut row=cache.get(rev).ok_or_else(bad)?.clone();
        if row["status"]=="canonical_bytes_reverified"{
            // A revision ID is not sufficient: the PNF source-region owner
            // or original observation provenance must bind the digest.
            let digest=&row["canonical_source"]["content_digest_ref"];
            let provenance=item["observation"]["provenance_refs"].as_array().ok_or_else(bad)?;
            if item["source_region"]["content_digest_ref"]!=*digest&&!provenance.contains(digest){
                row["status"]=json!("source_owner_unbound");
                row["reason"]=json!("observation_digest_binding_unavailable");
            }
        }
        row["selector_ref"]=json!(selector);
        row["source_revision_ref"]=json!(rev);
        out.push(row);
    }
    let groups=operator_genealogy_groups(&out)?;
    Ok(json!({"sources":out,"groups":groups,"editorial_genealogy_complete":false,
        "publication_count_is_independent_witness_count":false}))
}

#[cfg(test)]
#[test]
fn operator_genealogy_retains_duplicate_content_and_unknown_source(){
    use serde_json::json;
    let a=json!({"status":"canonical_bytes_reverified","selector_ref":"a","canonical_source":{
        "source_revision_ref":"r1","source_ref":"s1","content_digest_ref":"d","acquisition_receipt_ref":"q1","provider_ref":"p"}});
    let mut b=a.clone();b["selector_ref"]=json!("b");b["canonical_source"]["source_revision_ref"]=json!("r2");
    b["canonical_source"]["source_ref"]=json!("s2");b["canonical_source"]["acquisition_receipt_ref"]=json!("q2");
    let u=json!({"status":"source_owner_unbound","selector_ref":"c"});
    let result=operator_genealogy_groups(&[a.clone(),b,u]).unwrap();
    let groups=result["coordinate_groups"].as_array().unwrap();
    let g=groups.iter().find(|g|g["coordinate_kind"]=="canonical_bytes").unwrap();
    assert_eq!(g["selector_refs"],json!(["a","b"]));
    assert_eq!(result["unbound_selector_refs"],json!(["c"]));
    assert_eq!(result["source_independence_paid"],false);
    assert!(operator_genealogy_groups(&[a.clone(),a]).is_err());
}


/// Acceptance reads actual persisted source bytes, original factors,
/// reviewed closure and authenticated pair answers through the existing
/// workbench. This checks a declared source-pinned slice, not corpus truth.
pub fn inspect_operator_workload_acceptance(config:&DatabaseConfig,family:&str,query:&str,
    requests:&[ViewPairEvidence],expected_sources:&BTreeMap<String,String>)
    ->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::{json,Value};
    let mut db=Client::connect(config.database_url(),NoTls)?;
    let mut tx=db.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let packet=operator_family_workbench_on_tx(&mut tx,family,query,requests)?;
    let w=&packet["workbench"];
    let bad=||RelationalFamilyError::ChangedReplay;
    let sources=w["source_views"].as_array().ok_or_else(bad)?;
    let mut actual=BTreeMap::new();
    let mut exact_regions=0usize;
    for row in sources{
        let selector=row["selector_ref"].as_str().ok_or_else(bad)?;
        let revision=row["source_revision_ref"].as_str().ok_or_else(bad)?;
        if actual.insert(selector.to_owned(),revision.to_owned()).is_some(){return Err(bad());}
        if !row["source_region"].is_null(){exact_regions+=1;}
    }
    if &actual!=expected_sources{return Err(bad());}
    let closure=&w["original_family_closure"];
    if closure["all_recorded_residuals_retained"]!=true||
        closure["all_source_occurrences_protected_from_omission"]!=true||
        closure["semantic_omission_count"]!=0{return Err(bad());}
    let pairs=w["pair_coverage"].as_array().ok_or_else(bad)?;
    let mut nonvacuous=Vec::new();let mut held=Vec::new();let mut zero=Vec::new();
    for p in pairs{
        let state=p["comparison_state"].as_str().ok_or_else(bad)?;
        let support=|k:&str|matches!(p[k].as_str(),Some("positive_only"|"negative_only"|"both_supported"));
        match state{
            "licence_required"|"answer_unavailable"=>held.push(p.clone()),
            "bounded_support_preserved"|"bounded_support_asymmetry"|"opposed_recorded_support"=>{
                if support("left_support_state")||support("right_support_state"){nonvacuous.push(p.clone());}
                else{zero.push(p.clone());}
            },
            _=>return Err(bad())
        }
    }
    let genealogy=w["source_genealogy"]["sources"].as_array().ok_or_else(bad)?;
    let exact_bytes=genealogy.iter().filter(|r|r["status"]=="canonical_bytes_reverified").count();
    let protection=&w["protected_inventory"]["inventory"];
    let formal_present=protection["consumer_formal_frontier"]["formal_store_present"]==true
        &&protection["consumer_formal_frontier"]["obligation_store_present"]==true;
    let global_present=protection["global_formal_open_owner_commitment"]["complete_open_owner_scan"]==true;
    let observed=json!({"schema":"slr.operator-workload-acceptance.v1","family_ref":family,"query_ref":query,
        "source_pins":actual,"source_count":sources.len(),"exact_source_region_count":exact_regions,
        "canonical_byte_reverified_count":exact_bytes,"recorded_pair_count":pairs.len(),
        "nonvacuous_authenticated_pairs":nonvacuous,"checked_zero_pairs":zero,"held_pairs":held,
        "all_source_pins_match":true,"original_residuals_retained":true,
        "formal_owner_present":formal_present,"global_formal_owner_scan_present":global_present,
        "declared_slice_ready_for_operator_review":exact_regions==sources.len()&&exact_bytes==sources.len()
            &&formal_present&&global_present&&!nonvacuous.is_empty(),
        "workbench":packet,"full_workload_acceptance_paid":false,"coverage_omission_established":false,
        "publication_authorized":false,"world_truth_paid":false,"writes_database":false});
    tx.commit()?;Ok(observed)
}

/// One bounded source-centric workbench. Original protected source regions,
/// typed observations, review history and exact pair support remain in the
/// existing family closure. No view can accept a caller-supplied proof answer.
pub fn inspect_operator_family_workbench(config:&DatabaseConfig,family_ref:&str,query:&str,
    requests:&[ViewPairEvidence])->Result<serde_json::Value,RelationalFamilyError>{
    let mut connection=Client::connect(config.database_url(),NoTls)?;
    let mut tx=connection.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let result=operator_family_workbench_on_tx(&mut tx,family_ref,query,requests)?;
    tx.commit()?;
    Ok(result)
}

fn operator_family_workbench_on_tx(tx:&mut postgres::Transaction<'_>,family_ref:&str,query:&str,
    requests:&[ViewPairEvidence])->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::json;
    let scope=read_manifest(tx,family_ref)?;
    require_operator_scope(tx,&scope)?;
    let closure=family_closure_on_tx(tx,family_ref,query,requests,false,None)?;
    let bad=||RelationalFamilyError::ChangedReplay;
    let genealogy=operator_source_genealogy(tx,closure["sources"].as_array().ok_or_else(bad)?)?;
    // Reuse the signed query frontier; the capsule's current digest binds
    // all original source, acquisition and review coordinates, not a count.
    let manifest=read_manifest(tx,family_ref)?;
    let family=read_family_on_client(tx,&manifest)?;
    let capsule=context_capsule(&family,&closure["authenticated_cohort"],requests)?;
    let digest=capsule["capsule_digest"].as_str().ok_or_else(bad)?;
    let signed_frontier=signed_query_frontier_projection(family_ref,query,digest,&capsule["capsule"],&closure["authenticated_cohort"])?;
    let protection=operator_protection_on_tx(tx,&family)?;
    let mut selector_refs=BTreeSet::new();
    let mut time_index=BTreeMap::<String,Vec<String>>::new();
    let mut undated=Vec::new();
    let mut source_views=Vec::new();
    for s in closure["sources"].as_array().ok_or_else(bad)?{
        let selector=s["selector_ref"].as_str().ok_or_else(bad)?;
        if !selector_refs.insert(selector.to_owned()){return Err(bad());}
        let o=&s["observation"];
        let revision=o["source_revision_ref"].as_str().ok_or_else(bad)?;
        let span=o["source_span_ref"].as_str().ok_or_else(bad)?;
        let time=&o["context"]["time_ref"];
        match time.as_str().filter(|s|!s.is_empty()){
            Some(t)=>time_index.entry(t.to_owned()).or_default().push(selector.to_owned()),
            None=>undated.push(selector.to_owned())
        }
        source_views.push(json!({"selector_ref":selector,"source_revision_ref":revision,"source_span_ref":span,
            "source_family":o["source_family"],"observation_ref":o["observation_ref"],"provenance_refs":o["provenance_refs"],
            "predicate_candidate_ref":o["predicate_candidate_ref"],"role_bindings":o["role_bindings"],
            "role_type_hypotheses":o["role_type_hypotheses"],"candidate_type_refs":o["candidate_type_refs"],
            "context":o["context"],"polarity":o["polarity"],"source_region":s["source_region"],
            "claim_authority_promoted":false,"publisher_ownership_metadata":null,"publisher_bias_metadata":null}));
    }
    let pair_coverage=operator_pair_coverage(&closure["authenticated_cohort"],&selector_refs)?;
    let mut review_index=BTreeMap::<String,Vec<String>>::new();
    let mut seen_review=BTreeSet::new();
    for row in closure["review_rows"].as_array().ok_or_else(bad)?{
        let status=row["review_status"].as_str().ok_or_else(bad)?;
        let id=row["review_item_ref"].as_str().ok_or_else(bad)?;
        if !seen_review.insert(id){return Err(bad());}
        review_index.entry(status.to_owned()).or_default().push(id.to_owned());
    }
    // Time references are opaque typed coordinates. Lexical sort does not
    // establish chronology; distinguish missing coordinates without inventing
    // dates or promoting chronology into causation.
    let view=json!({"schema":"slr.operator-family-workbench.v1","family_ref":family_ref,"query_ref":query,
        "consumer_ref":closure["consumer_ref"],"scope_digest":closure["scope_digest"],
        "source_views":source_views,"time_coordinate_index":time_index,"without_time_coordinate":undated,
        "chronological_order_paid":false,"pair_coverage":pair_coverage,"review_status_index":review_index,
        "original_family_closure":closure,
        "source_genealogy":genealogy,"query_context_capsule":capsule,"signed_query_frontier":signed_frontier,
        "protected_inventory":protection,
        "selected_observation_scope_only":true,"outside_cohort_unsearched":true,
        "publisher_ownership_inventory_paid":false,"publisher_bias_inventory_paid":false,
        "source_independence_paid":false,"coverage_omission_established":false,
        "operator_review_required":true,"legal_sufficiency_paid":false,
        "world_truth_paid":false,"creates_semantic_authority":false,"writes_database":false});
    let digest=context_digest("slr.operator-family-workbench.v1",&view)?;
    Ok(json!({"workbench":view,"workbench_sha256":digest}))
}

#[cfg(test)]
#[test]
fn operator_coverage_does_not_convert_unknown_into_denial(){
    use serde_json::json;
    let selectors=BTreeSet::from(["a".to_owned(),"b".to_owned()]);
    let missing=json!({"status":"missing_authenticated_pair","left_support":null,"right_support":null});
    let c=json!({"pairs":[{"left_selector_ref":"a","right_selector_ref":"b","authenticated_pair":null,
        "forward":missing,"backward":missing}]});
    let out=operator_pair_coverage(&c,&selectors).unwrap();
    assert_eq!(out[0]["left_support_state"],"unlicensed");
    assert_eq!(out[0]["coverage_omission_established"],false);
    let zero=Some(SignedViewSupport{positive:false,negative:false});
    let both=Some(SignedViewSupport{positive:true,negative:true});
    let c=json!({"pairs":[{"left_selector_ref":"a","right_selector_ref":"b","authenticated_pair":{},
        "forward":signed_pair_delta(zero,both),"backward":signed_pair_delta(both,zero)}]});
    let out=operator_pair_coverage(&c,&selectors).unwrap();
    assert_eq!(out[0]["left_support_state"],"checked_zero");
    assert_eq!(out[0]["right_support_state"],"both_supported");
    assert_eq!(out[0]["comparison_state"],"bounded_support_asymmetry");
    let mut bad=c.clone();bad["pairs"][0]["backward"]["left_support"]=json!(null);
    assert!(operator_pair_coverage(&bad,&selectors).is_err());
    assert!(operator_pair_coverage(&json!({"pairs":[]}),&selectors).is_err());
}

pub fn family_name_participant_role(role:&str)->bool{
    matches!(role,"syntax:nsubj"|"syntax:nsubjpass"|"syntax:nsubj:pass"|"syntax:obj"|
        "syntax:dobj"|"syntax:iobj"|"syntax:pobj"|"syntax:agent"|"syntax:obl:agent"|"syntax:obl"|"syntax:nmod")
}
pub fn family_name_contains_factor(d:&serde_json::Value,f:&serde_json::Value,region:&serde_json::Value)->Result<bool,String>{
    let c=&d["original_coordinate"];
    if c["source_revision_ref"]!=region["revision"]||c["parser_run_ref"]!=region["parser_run_ref"]||
        c["original_region_ref"]!=region["region_ref"]{return Ok(false);}
    if d["candidate_only"]!=true||d["identity_paid"]!=false||d["creates_acquisition_authority"]!=false||
        d["provider_acquisition_executed"]!=false||d["page_search_candidate"]!=true{return Ok(false);}
    let n=|v:&serde_json::Value|v.as_u64().ok_or("invalid source coordinate".to_owned());
    let a=n(&c["span"][0])?;let b=n(&c["span"][1])?;
    let x=n(&f["span"][0])?;let y=n(&f["span"][1])?;
    let literal=c["literal"].as_str().ok_or("missing name literal")?;
    if a>=b||x>=y||literal.chars().count() as u64!=b-a||d["candidate_search_literal"]!=literal{
        return Err("invalid name/factor coordinate".into());
    }
    if !(a<=x&&y<=b){return Ok(false);}
    let exact=literal.chars().skip((x-a) as usize).take((y-x) as usize).collect::<String>();
    if f["literal"]!=exact{return Err("source name/factor inverse disagrees".into());}
    Ok(true)
}

fn check_blocked_name_nomination(
    closure:&serde_json::Value,binding:&serde_json::Value,route:&crate::AcquisitionRouteCandidate,
)->Result<AcquisitionObligation,RelationalFamilyError>{
    check_blocked_name_nomination_with_terminal(closure,binding,route,None)
}
/// Arrival may replay its own exact terminal update; nomination never may.
fn check_blocked_name_nomination_with_terminal(
    closure:&serde_json::Value,binding:&serde_json::Value,route:&crate::AcquisitionRouteCandidate,
    exact_arrival:Option<&crate::AcquisitionUpdate>,
)->Result<AcquisitionObligation,RelationalFamilyError>{
    use serde_json::Value;
    let terminal=exact_arrival.map(serde_json::to_value).transpose()?;
    let bad=||RelationalFamilyError::AcquisitionReentryBinding;
    let hash=format!("{:x}",Sha256::digest(serde_json::to_vec(binding)?));
    if binding["family_ref"]!=closure["family_ref"] || binding["consumer_ref"]!=closure["consumer_ref"] ||
        binding["obligation_ref"]!=route.obligation_ref || binding["demand_ref"]!=route.source_locator_ref ||
        route.route_ref!=format!("route:gwb-family-name:sha256:{hash}") ||
        route.provenance_genealogy_ref!=format!("source-demand-binding:sha256:{hash}") ||
        route.axis_estimation_receipt_ref!=format!("unestimated-gwb-lookup:sha256:{hash}") ||
        route.access_disposition!=crate::AccessDisposition::RequiresAuthorization ||
        route.authority_receipt_ref.is_some() || route.independence!=crate::EvidenceIndependence::Unknown ||
        route.independence_receipt_ref.is_some() || route.duplicate_relation!=crate::DuplicateRelation::Unknown ||
        route.information_gain!=0 || route.dependency_closure_impact!=0 ||
        route.residual_coverage!=0 || route.provenance_novelty!=0 || route.acquisition_cost!=1 ||
        !route.candidate_only || route.creates_acquisition_authority {
        return Err(bad());
    }
    let selector=binding["selector_ref"].as_str().ok_or_else(bad)?;
    let source=closure["sources"].as_array().ok_or_else(bad)?.iter()
        .find(|s|s["selector_ref"]==selector).ok_or_else(bad)?;
    let roles=source["observation"]["role_bindings"].as_array().ok_or_else(bad)?;
    let factors=source["original_batch_factors"].as_array().ok_or_else(bad)?;
    let witnesses=binding["witnesses"].as_array().filter(|w|!w.is_empty()).ok_or_else(bad)?;
    let mut obligation:Option<AcquisitionObligation>=None;
    let mut seen=BTreeSet::new();
    for w in witnesses{
        if !seen.insert(serde_json::to_string(w)?){return Err(bad());}
        let role=&w["original_role"];
        let factor=&w["original_factor"];
        if !roles.contains(role) || !factors.contains(factor) ||
            !role["role_ref"].as_str().is_some_and(family_name_participant_role) ||
            factor["selected_head_or_child"]!=true ||
            role["filler_candidate_ref"]!=factor["factor_ref"]{return Err(bad());}
        let rr=w["residual_ref"].as_str().ok_or_else(bad)?;
        let mut matches=closure["review_rows"].as_array().ok_or_else(bad)?.iter()
            .filter_map(|r|r["orbit"]["members"].as_array()).flatten().filter(|r|r["residual_ref"]==rr);
        let r=matches.next().ok_or_else(bad)?;
        if matches.next().is_some() || r["comparison_ref"]!=w["comparison_ref"] ||
            r["exact_residual"]!=w["exact_residual"] || r["exact_residual"]["kind"]!="unaligned_role_filler" ||
            (r["lifecycle"]["terminal_update"]!=Value::Null &&
                terminal.as_ref()!=Some(&r["lifecycle"]["terminal_update"])) ||
            r["obligation"]["obligation_ref"]!=route.obligation_ref ||
            !((r["left_selector_ref"]==selector && r["exact_residual"]["left_ref"]==factor["factor_ref"]) ||
              (r["right_selector_ref"]==selector && r["exact_residual"]["right_ref"]==factor["factor_ref"])){
            return Err(bad());
        }
        let current:AcquisitionObligation=serde_json::from_value(r["obligation"].clone())?;
        if obligation.as_ref().is_some_and(|o|o!=&current){return Err(bad());}
        obligation=Some(current);
    }
    obligation.ok_or_else(bad)
}

/// Reopen the original source-name producer inside the same transaction.
/// The caller's selected candidate ID or literal is not a producer receipt.
fn verify_selected_name_demand_on_tx(tx:&mut postgres::Transaction<'_>,closure:&serde_json::Value,
    binding:&serde_json::Value,route:&crate::AcquisitionRouteCandidate,
)->Result<serde_json::Value,RelationalFamilyError>{
    let bad=||RelationalFamilyError::AcquisitionReentryBinding;
    let selector=binding["selector_ref"].as_str().ok_or_else(bad)?;
    let source=closure["sources"].as_array().ok_or_else(bad)?.iter()
        .find(|s|s["selector_ref"]==selector).ok_or_else(bad)?;
    let region=&source["source_region"];
    let revision=region["revision"].as_str().ok_or_else(bad)?;
    let parser=region["parser_run_ref"].as_str().ok_or_else(bad)?;
    let consumer=closure["consumer_ref"].as_str().ok_or_else(bad)?;
    let region_ref=region["region_ref"].as_str().ok_or_else(bad)?;
    let names=crate::numeric_pnf_identity_audit::inspect_original_region_name_demands_on_client(
        tx,revision,parser,consumer,region_ref).map_err(|_|bad())?;
    let sha=names["source_sha256"].as_str().ok_or_else(bad)?;
    if names["schema"]!="slr.original-source-name-demands.v1" ||
        names["candidate_only"]!=true || names["source_revision_ref"]!=revision ||
        names["parser_run_ref"]!=parser || names["consumer_ref"]!=consumer ||
        region["content_digest_ref"]!=format!("sha256:{sha}"){return Err(bad());}
    let mut matches=names["demands"].as_array().ok_or_else(bad)?.iter()
        .filter(|d|d["demand_ref"]==route.source_locator_ref);
    let demand=matches.next().ok_or_else(bad)?;
    if matches.next().is_some() || demand["original_coordinate"]!=binding["original_coordinate"] ||
        demand["candidate_search_literal"].as_str().is_none_or(|s|s.trim().is_empty()||s.chars().count()>256){
        return Err(bad());
    }
    for w in binding["witnesses"].as_array().ok_or_else(bad)?{
        if !family_name_contains_factor(demand,&w["original_factor"],region).map_err(|_|bad())?{
            return Err(bad());
        }
    }
    Ok(demand.clone())
}

/// Final atomic publication of a BLOCKED nomination. Independently reopen
/// the selected name producer, original family/residual/factor witnesses
/// and unchanged closure packet, then append to the existing INV queue.
/// No provider call or grant.
pub fn publish_blocked_family_name_nomination(
    config:&DatabaseConfig,family_ref:&str,query:&str,requests:&[ViewPairEvidence],
    expected_closure_digest:&str,binding:&serde_json::Value,route:&crate::AcquisitionRouteCandidate,
)->Result<crate::DurableAcquisitionQueue,RelationalFamilyError>{
    let mut client=Client::connect(config.database_url(),NoTls)?;
    let mut tx=client.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE; SET LOCAL statement_timeout='90000ms'; SET LOCAL lock_timeout='5000ms'")?;
    let closure=family_closure_on_tx(&mut tx,family_ref,query,requests,false,None)?;
    if digest_bytes(&serde_json::to_vec(&closure)?)!=expected_closure_digest{
        return Err(RelationalFamilyError::ChangedReplay);
    }
    let obligation=check_blocked_name_nomination(&closure,binding,route)?;
    verify_selected_name_demand_on_tx(&mut tx,&closure,binding,route)?;
    let queue=crate::investigation_acquisition_store::append_blocked_candidate_on_tx(&mut tx,&obligation,route)?;
    tx.commit()?;
    Ok(queue)
}

pub fn read_authenticated_view_cohort(config:&DatabaseConfig,family_ref:&str,query:&str,
    requests:&[ViewPairEvidence])->Result<serde_json::Value,RelationalFamilyError>{
    read_view_cohort_snapshot(config,family_ref,query,requests).map(|(_,cohort)|cohort)
}

fn read_view_cohort_snapshot(config:&DatabaseConfig,family_ref:&str,query:&str,
    requests:&[ViewPairEvidence])->Result<(PersistedRelationalFamily,serde_json::Value),RelationalFamilyError>{
    let mut connection=Client::connect(config.database_url(),NoTls)?;
    let mut tx=connection.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let result=read_view_cohort_snapshot_on_tx(&mut tx,family_ref,query,requests)?;
    tx.commit()?;
    Ok(result)
}

fn read_view_cohort_snapshot_on_tx(tx:&mut postgres::Transaction<'_>,family_ref:&str,query:&str,
    requests:&[ViewPairEvidence])->Result<(PersistedRelationalFamily,serde_json::Value),RelationalFamilyError>{
    use serde_json::{json,Value};
    let valid=|s:&str|!s.trim().is_empty()&&s.len()<=2048&&!s.contains('\0');
    if !valid(family_ref)||!valid(query)||requests.len()>45{
        return Err(RelationalFamilyError::ReciprocalProofBinding);
    }
    let manifest=read_manifest(tx,family_ref)?;
    let family=read_family_on_client(tx,&manifest)?;
    if family.superseded_by.is_some(){return Err(RelationalFamilyError::ChangedReplay);}
    let selectors:BTreeSet<_>=family.projection.sources.iter().map(|s|s.selector_ref.as_str()).collect();
    let mut evidence=BTreeMap::new();
    let mut evidence_ids=BTreeSet::new();
    // Validate entire request before any referee reopens.
    for req in requests{
        let l=req.left_selector_ref.as_str();let r=req.right_selector_ref.as_str();
        if l==r||!selectors.contains(l)||!selectors.contains(r)
            ||[req.evidence_ref.as_str(),&req.repo,&req.sha,&req.path,&req.canonical_thread_id]
                .iter().any(|s|!valid(s))
            ||!evidence_ids.insert(req.evidence_ref.as_str()){
            return Err(RelationalFamilyError::ReciprocalProofBinding);
        }
        let key=if l<r{(l,r)}else{(r,l)};
        if evidence.insert(key,req).is_some(){return Err(RelationalFamilyError::ReciprocalProofBinding);}
    }
    let mut rows=Vec::<Value>::new();
    let mut seen=BTreeMap::<&str,Option<SignedViewSupport>>::new();
    let mut inconsistent=BTreeSet::new();
    let mut authenticated=0usize;
    let mut available=0usize;
    let mut equal=0usize;
    let mut pair_refs=BTreeSet::new();
    for &l in &selectors{
        for &r in &selectors{
            if l>=r{continue;}
            let recorded=recorded_reciprocal_query(&family,l,r)?;
            let pair_ref=digest_bytes(&serde_json::to_vec(&(family_ref,query,l,r))?);
            pair_refs.insert(pair_ref.clone());
            let forward_ref=recorded["forward"]["comparison"]["comparison_ref"].clone();
            let backward_ref=recorded["backward"]["comparison"]["comparison_ref"].clone();
            let (forward,backward,proof)=if let Some(req)=evidence.get(&(l,r)){
                let locator=sensiblaw_formal_proof_bridge::RefereeReceiptLocator{
                    repo:req.repo.clone(),sha:req.sha.clone(),path:req.path.clone(),
                    canonical_thread_id:req.canonical_thread_id.clone()};
                let proof=authenticated_reciprocal_on_tx(tx,&family,&req.left_selector_ref,
                    &req.right_selector_ref,query,&req.evidence_ref,&locator)?;
                let answer=signed_view_answer(&proof["answer"],query)?;
                let (a,b)=if req.left_selector_ref==l{(answer.left_support,answer.right_support)}
                    else{(answer.right_support,answer.left_support)};
                for (selector,answer) in [(l,a),(r,b)]{
                    if let Some(prior)=seen.insert(selector,answer){
                        if prior!=answer{inconsistent.insert(selector);}
                    }
                }
                authenticated+=1;
                if let (Some(a),Some(b))=(a,b){available+=1;if a==b{equal+=1;}}
                (signed_pair_delta(a,b),signed_pair_delta(b,a),proof)
            }else{
                let held=json!({"status":"missing_authenticated_pair","left_support":null,"right_support":null,
                    "lost":null,"gained":null,"opposed_signs":null,"bounded_signed_support_equal":null});
                (held.clone(),held,Value::Null)
            };
            rows.push(json!({"pair_ref":pair_ref,"left_selector_ref":l,"right_selector_ref":r,
                "forward_comparison_ref":forward_ref,"backward_comparison_ref":backward_ref,
                "forward":forward,"backward":backward,"authenticated_pair":proof,
                "source_independence_paid":false,"residual_paid":false}));
        }
    }
    let total=pair_refs.len();
    let all_equal=total>0&&equal==total&&inconsistent.is_empty();
    let result=json!({"schema":"slr.authenticated-view-cohort.v1","family_ref":family_ref,
        "consumer_ref":family.projection.consumer_ref,"query_ref":query,"selector_refs":selectors,
        "pairs":rows,"pair_count":total,"authenticated_pair_count":authenticated,
        "available_pair_count":available,"equal_support_pair_count":equal,
        "inconsistent_selector_refs":inconsistent,"all_pairs_bounded_signed_support_equal":all_equal,
        "shared_transaction_snapshot":true,"derives_transitive_licences":false,
        "formal_consumer_equivalence_paid":false,"all_live_semantic_readings_covered":false,
        "creates_semantic_authority":false,"source_independence_paid":false,
        "world_truth_paid":false,"writes_database":false});
    Ok((family,result))
}


/// Canonical length-prefixed domain-separated digest. Sort object keys
/// recursively even when serde_json is compiled with preserve_order.
pub(crate) fn context_digest(domain:&str,value:&serde_json::Value)->Result<String,RelationalFamilyError>{
    fn canonical(v:&serde_json::Value)->serde_json::Value{
        use serde_json::Value;
        match v{
            Value::Object(m)=>{
                let ordered:BTreeMap<_,_>=m.iter().map(|(k,v)|(k.clone(),canonical(v))).collect();
                Value::Object(ordered.into_iter().collect())
            },
            Value::Array(a)=>Value::Array(a.iter().map(canonical).collect()),
            _=>v.clone()
        }
    }
    let bytes=serde_json::to_vec(&canonical(value))?;
    let mut h=Sha256::new();
    h.update((domain.len() as u64).to_be_bytes());h.update(domain.as_bytes());
    h.update((bytes.len() as u64).to_be_bytes());h.update(bytes);
    Ok(format!("sha256:{:x}",h.finalize()))
}

/// A query-scoped, noncanonical projection over the existing native family
/// and authenticated cohort. No new state store or lossy claim promotion.
/// All exact residuals, review/lifecycle coordinates and source context
/// remain inline; the large original observations, route bodies and proof
/// readbacks remain in the canonical owners and are replay-bound by digest.
fn context_capsule(family:&PersistedRelationalFamily,cohort:&serde_json::Value,
    requests:&[ViewPairEvidence])->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::{json,Value};
    let full=json!({"family":family,"cohort":cohort});
    let family_json=&full["family"];
    let family_digest=context_digest("slr.context.family.v1",family_json)?;
    let full_digest=context_digest("slr.context.full.v1",&full)?;
    let sources=family.projection.sources.iter().map(|s|{
        let o=serde_json::to_value(&s.observation)?;
        Ok(json!({"selector_ref":s.selector_ref,"observation_ref":s.observation.observation_ref,
            "source_revision_ref":s.observation.source_revision_ref,"source_family":o["source_family"],
            "source_span_ref":s.observation.source_span_ref,"parser_or_producer_ref":s.observation.parser_or_producer_ref,
            "predicate_candidate_ref":s.observation.predicate_candidate_ref,"context":o["context"],"polarity":o["polarity"],"provenance_refs":o["provenance_refs"],
            "observation_digest":context_digest("slr.context.observation.v1",&o)?}))
    }).collect::<Result<Vec<Value>,RelationalFamilyError>>()?;
    let mut residuals=Vec::new();
    for pair in &family.projection.directed_comparisons{
        for (ordinal,r) in pair.comparison.residuals.iter().enumerate(){
            let inverse=serde_json::to_value(r)?;
            let demands:Vec<_>=family.projection.acquisition_demands.iter().filter(|d|
                d.obligation.comparison_ref==pair.comparison.comparison_ref&&d.exact_residuals.contains(r))
                .map(|d|d.obligation.obligation_ref.as_str()).collect();
            if demands.len()!=1{return Err(RelationalFamilyError::ChangedReplay);}
            // Same occurrence identity as the existing investigation frontier.
            let ref_id=format!("residual:relational:{}",digest_bytes(&serde_json::to_vec(&(&pair.comparison.comparison_ref,ordinal,r))?));
            residuals.push(json!({"residual_ref":ref_id,
                "comparison_ref":pair.comparison.comparison_ref,"ordinal":ordinal,
                "left_selector_ref":pair.left_selector_ref,"right_selector_ref":pair.right_selector_ref,
                "exact_residual":inverse,"acquisition_obligation_ref":demands[0]}));
        }
    }
    let reviews=family.residual_review_items.iter().map(|r|json!({
        "review_item_ref":r.review_item_ref,"obligation_ref":r.obligation_ref,
        "comparison_ref":r.comparison_ref,"current_status":r.current_status,
        "source_revision_refs":r.source_revision_refs})).collect::<Vec<_>>();
    let lifecycles=family.acquisition_lifecycles.iter().map(|l|json!({
        "obligation_ref":l.obligation_ref,"effective_availability":l.effective_availability,
        "terminal_update":l.terminal_update,"reopening":l.reopening,
        "effective_executable_frontier_route_refs":l.effective_executable_frontier_route_refs
    })).collect::<Vec<_>>();
    let queues=family.durable_acquisition_queues.iter().map(|q|{
        let queue_digest=context_digest("slr.context.queue.v1",&serde_json::to_value(q)?)?;
        Ok(json!({
            "obligation_ref":q.obligation.obligation_ref,
            "route_refs":q.routes.iter().map(|r|r.route_ref.as_str()).collect::<Vec<_>>(),
            "queue_digest":queue_digest
        }))
    }).collect::<Result<Vec<_>,RelationalFamilyError>>()?;
    let mut pairs=Vec::new();
    for pair in cohort["pairs"].as_array().ok_or(RelationalFamilyError::ChangedReplay)?{
        let proof=&pair["authenticated_pair"];
        pairs.push(json!({"pair_ref":pair["pair_ref"],"left_selector_ref":pair["left_selector_ref"],
            "right_selector_ref":pair["right_selector_ref"],"forward_comparison_ref":pair["forward_comparison_ref"],
            "backward_comparison_ref":pair["backward_comparison_ref"],"forward":pair["forward"],"backward":pair["backward"],
            "proof_binding":proof["binding"],"formal_premise":proof["authenticated_formal_premise"],
            "proof_readback_digest":if proof.is_null(){None}else{Some(context_digest("slr.context.proof.v1",proof)?)},
            "residual_paid":false,"source_independence_paid":false}));
    }
    // Preserve exact locator inputs so expansion does not rely on memory
    // or on selecting an arbitrary referee record. Sort independent pairs.
    let mut locators=requests.to_vec();
    locators.sort_by(|a,b|(&a.left_selector_ref,&a.right_selector_ref).cmp(&(&b.left_selector_ref,&b.right_selector_ref)));
    let locators=locators.iter().map(|r|json!({"left_selector_ref":r.left_selector_ref,
        "right_selector_ref":r.right_selector_ref,"evidence_ref":r.evidence_ref,"repo":r.repo,
        "sha":r.sha,"path":r.path,"canonical_thread_id":r.canonical_thread_id})).collect::<Vec<_>>();
    let body=json!({"schema":"slr.query-context-capsule.v1","family_ref":family.family_ref,
        "consumer_ref":family.projection.consumer_ref,"query_ref":cohort["query_ref"],
        "family_digest":family_digest,"full_readback_digest":full_digest,
        "sources":sources,"pairs":pairs,"residuals":residuals,"reviews":reviews,
        "lifecycles":lifecycles,"queues":queues,
        "prepared_revision_refs":family.prepared_revision_refs,
        "published_parent_transition_refs":family.published_parent_transition_refs,
        "inconsistent_selector_refs":cohort["inconsistent_selector_refs"],
        "all_pairs_bounded_signed_support_equal":cohort["all_pairs_bounded_signed_support_equal"],
        "pair_evidence":locators,
        "loss_profile":{"omitted_inline":["full_observation_payloads","full_comparison_and_transport_payloads",
            "full_acquisition_route_bodies","full_review_and_lifecycle_payloads","full_referee_readbacks",
            "full_reopening_cones_and_synthesis_candidates"],
            "canonical_owners_retained":true,"omission_implies_irrelevance":false,
            "expansion_requires_exact_current_replay":true},
        "noncanonical":true,"query_scoped":true,"shared_transaction_snapshot":true,
        "creates_semantic_authority":false,"world_truth_paid":false,"writes_database":false});
    let digest=context_digest("slr.context.capsule.v1",&body)?;
    let full_bytes=serde_json::to_vec(&full)?.len();
    let capsule_bytes=serde_json::to_vec(&body)?.len();
    Ok(json!({"schema":"slr.query-context-capsule-envelope.v1","capsule_digest":digest,
        "capsule":body,"full_readback_json_bytes":full_bytes,"capsule_body_json_bytes":capsule_bytes,
        "body_smaller_than_full_readback":capsule_bytes<full_bytes,
        "measurement":"compact JSON byte length, not tokens or wire compression",
        "creates_semantic_authority":false,"writes_database":false}))
}

/// Read or expand a capsule in a single current family/referee snapshot.
/// Expected digest is mandatory for expansion; stale review, changed
/// residuals, source or evidence cause a hold, not a historical rewrite.
pub fn read_query_context_capsule(config:&DatabaseConfig,family_ref:&str,query:&str,
    requests:&[ViewPairEvidence],expected_digest:Option<&str>)
    ->Result<serde_json::Value,RelationalFamilyError>{
    let (family,cohort)=read_view_cohort_snapshot(config,family_ref,query,requests)?;
    let capsule=context_capsule(&family,&cohort,requests)?;
    if let Some(expected)=expected_digest{
        if capsule["capsule_digest"]!=expected{return Err(RelationalFamilyError::ChangedReplay);}
        Ok(serde_json::json!({"schema":"slr.query-context-expanded.v1",
            "capsule_digest":expected,"capsule_envelope":capsule,"family":family,"cohort":cohort,
            "exact_current_replay":true,"creates_semantic_authority":false,"writes_database":false}))
    }else{Ok(capsule)}
}


/// Re-open the exact current capsule before projecting query-specific proof
/// debt. The stable pair ref is already query/family scoped; retain the
/// original comparison coordinates and existing structural residuals.
/// Nothing here pays, schedules or applies an acquisition.
pub fn read_signed_query_frontier(config:&DatabaseConfig,family_ref:&str,query:&str,
    requests:&[ViewPairEvidence],expected_digest:&str)
    ->Result<serde_json::Value,RelationalFamilyError>{
    let (family,cohort)=read_view_cohort_snapshot(config,family_ref,query,requests)?;
    let capsule=context_capsule(&family,&cohort,requests)?;
    if capsule["capsule_digest"]!=expected_digest{return Err(RelationalFamilyError::ChangedReplay);}
    signed_query_frontier_projection(family_ref,query,expected_digest,&capsule["capsule"],&cohort)
}
fn signed_query_frontier_projection(family_ref:&str,query:&str,expected_digest:&str,
    cap:&serde_json::Value,cohort:&serde_json::Value)->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::{json,Value};
    let mut obligations=Vec::new();
    for pair in cohort["pairs"].as_array().ok_or(RelationalFamilyError::ChangedReplay)?{
        let f=&pair["forward"];
        let status=f["status"].as_str().ok_or(RelationalFamilyError::ChangedReplay)?;
        let reason=if status=="missing_authenticated_pair"{
            "independent_pair_evidence_required"
        }else if status=="unavailable_answer"{
            "source_consumer_coverage_required"
        }else if f["bounded_signed_support_equal"]==true{
            continue
        }else if f["bounded_signed_support_equal"]==false{
            "signed_support_discriminator_required"
        }else{return Err(RelationalFamilyError::ChangedReplay)};
        let residuals=cap["residuals"].as_array().ok_or(RelationalFamilyError::ChangedReplay)?
            .iter().filter(|r|r["comparison_ref"]==pair["forward_comparison_ref"]||
                                r["comparison_ref"]==pair["backward_comparison_ref"])
            .map(|r|r["residual_ref"].clone()).collect::<Vec<Value>>();
        let id=context_digest("slr.signed.query.debt.v1",&json!([family_ref,query,pair["pair_ref"],reason]))?;
        obligations.push(json!({"obligation_ref":id,"reason":reason,
            "pair_ref":pair["pair_ref"],"left_selector_ref":pair["left_selector_ref"],
            "right_selector_ref":pair["right_selector_ref"],
            "forward_comparison_ref":pair["forward_comparison_ref"],
            "backward_comparison_ref":pair["backward_comparison_ref"],
            "forward":f,"backward":pair["backward"],"existing_residual_refs":residuals,
            "requires_reviewed_reentry":true,"candidate_only":true,"paid":false}));
    }
    for selector in cohort["inconsistent_selector_refs"].as_array().ok_or(RelationalFamilyError::ChangedReplay)?{
        let id=context_digest("slr.signed.query.debt.v1",&json!([family_ref,query,selector,"inconsistent_selector"]))?;
        obligations.push(json!({"obligation_ref":id,"reason":"inconsistent_selector_answer",
            "selector_ref":selector,"requires_reviewed_reentry":true,"candidate_only":true,"paid":false}));
    }
    Ok(json!({"schema":"slr.signed-query-frontier.v1","family_ref":family_ref,"query_ref":query,
        "capsule_digest":expected_digest,"consumer_ref":cohort["consumer_ref"],"obligations":obligations,
        "structural_residuals":cap["residuals"],"existing_queues":cap["queues"],
        "exact_current_replay":true,"candidate_only":true,
        "formal_consumer_equivalence_paid":false,"world_truth_paid":false,
        "writes_database":false,"executes_acquisition":false}))
}


/** Reopen an actual published S29 replacement, current child family, authenticated
 *  query and exact capsule in ONE serializable read-only transaction.
 *  A retained structural comparison is not a transferable proof licence:
 *  all proof pairs are independently rebound to the child family. */

/** Prepare a repair only against an exact CURRENT signed query debt and an
 * already acquired native replacement selector. Same transaction as the
 * canonical candidate revision constructor. No review acceptance, provider
 * execution, payment or publication is inferred from the proposed repair. */
pub fn prepare_signed_query_repair(config:&DatabaseConfig,family_ref:&str,query:&str,
    requests:&[ViewPairEvidence],expected_digest:&str,obligation_ref:&str,
    old_selector:&str,new_selector:&str)->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::json;
    let mut connection=Client::connect(config.database_url(),NoTls)?;
    let mut tx=connection.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE; SET LOCAL statement_timeout='90000ms'; SET LOCAL lock_timeout='5000ms'")?;
    let (family,cohort)=read_view_cohort_snapshot_on_tx(&mut tx,family_ref,query,requests)?;
    let capsule=context_capsule(&family,&cohort,requests)?;
    if capsule["capsule_digest"]!=expected_digest{return Err(RelationalFamilyError::ChangedReplay);}
    let frontier=signed_query_frontier_projection(family_ref,query,expected_digest,&capsule["capsule"],&cohort)?;
    let rows=frontier["obligations"].as_array().ok_or(RelationalFamilyError::ChangedReplay)?;
    let matching:Vec<_>=rows.iter().filter(|r|r["obligation_ref"]==obligation_ref).collect();
    if matching.len()!=1{return Err(RelationalFamilyError::InvalidTransition);}
    let debt=matching[0];
    if debt["reason"]=="independent_pair_evidence_required"{
        // Missing independent proof cannot be repaired by swapping sources.
        return Err(RelationalFamilyError::ReciprocalProofBinding);
    }
    let selected=debt["selector_ref"]==old_selector||
        debt["left_selector_ref"]==old_selector||debt["right_selector_ref"]==old_selector;
    if !selected||old_selector==new_selector{return Err(RelationalFamilyError::InvalidTransition);}
    // For a coverage hold, only replace a side whose bounded answer is
    // unavailable. A known answer on the other side is not the debt.
    if debt["reason"]=="source_consumer_coverage_required"{
        let missing=(debt["left_selector_ref"]==old_selector&&debt["forward"]["left_support"].is_null())||
            (debt["right_selector_ref"]==old_selector&&debt["forward"]["right_support"].is_null());
        if !missing{return Err(RelationalFamilyError::InvalidTransition);}
    }
    let transition=prepare_relational_family_revision_on_tx(&mut tx,family_ref,old_selector,new_selector)?;
    let receipt=json!({"schema":"slr.signed-query-repair-preparation.v1",
        "parent_capsule_digest":expected_digest,"query_ref":query,"triggering_obligation":debt,
        "transition":transition,"candidate_only":true,"requires_review":true,
        "publishes_revision":false,"executes_acquisition":false,"formal_premise_paid":false,
        "world_truth_paid":false,"writes_database":true});
    tx.commit()?;
    Ok(receipt)
}

pub fn read_reviewed_signed_reentry(config:&DatabaseConfig,transition_ref:&str,query:&str,
    requests:&[ViewPairEvidence],expected_digest:&str)
    ->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::json;
    let mut connection=Client::connect(config.database_url(),NoTls)?;
    let mut tx=connection.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let t=read_transition(&mut tx,transition_ref)?;
    let old=read_manifest(&mut tx,&t.old_family_ref)?;
    let new=read_manifest(&mut tx,&t.new_family_ref)?;
    if revision_transition(&old,&new,&t.old_selector_ref,&t.new_selector_ref)?!=t{
        return Err(RelationalFamilyError::ChangedReplay);
    }
    let publication=tx.query_opt("SELECT transition_ref,new_family_ref FROM semantic.itir_relational_family_successor WHERE old_family_ref=$1",&[&t.old_family_ref])?
        .ok_or(RelationalFamilyError::ReviewRequired)?;
    if publication.get::<_,String>(0)!=t.transition_ref||publication.get::<_,String>(1)!=t.new_family_ref{
        return Err(RelationalFamilyError::InvalidTransition);
    }
    let item=inspect_review(&mut tx,&transition_review(&t,&old.consumer_ref))?;
    let accepted=tx.query_one(
        "SELECT EXISTS(SELECT 1 FROM semantic.review_receipt WHERE review_item_ref=$1
          AND semantic_ref=$2 AND action_ref='accept' AND effect_ref='status_changed'
          AND effect_value_ref='accepted' AND candidate_only AND NOT creates_semantic_authority
          AND NOT applicability_promoted AND NOT claim_truth_promoted)",&[&t.review_item_ref,&t.transition_ref])?.get::<_,bool>(0);
    if item.current_status!=ReviewStatus::Accepted||!accepted{return Err(RelationalFamilyError::ReviewRequired);}
    let old_family=read_family_on_client(&mut tx,&old)?;
    let (family,cohort)=read_view_cohort_snapshot_on_tx(&mut tx,&t.new_family_ref,query,requests)?;
    if !family.published_parent_transition_refs.contains(&t.transition_ref)
        ||old_family.superseded_by.as_deref()!=Some(t.new_family_ref.as_str()){
        return Err(RelationalFamilyError::ChangedReplay);
    }
    let capsule=context_capsule(&family,&cohort,requests)?;
    if capsule["capsule_digest"]!=expected_digest{return Err(RelationalFamilyError::ChangedReplay);}
    let frontier=signed_query_frontier_projection(&t.new_family_ref,query,expected_digest,&capsule["capsule"],&cohort)?;
    let mut affected=Vec::new();
    let mut retained=Vec::new();
    for pair in cohort["pairs"].as_array().ok_or(RelationalFamilyError::ChangedReplay)?{
        let changed=pair["left_selector_ref"]==t.new_selector_ref||pair["right_selector_ref"]==t.new_selector_ref;
        let keys=[pair["forward_comparison_ref"].as_str().ok_or(RelationalFamilyError::ChangedReplay)?,
            pair["backward_comparison_ref"].as_str().ok_or(RelationalFamilyError::ChangedReplay)?];
        let expected=if changed{&t.new_comparison_refs}else{&t.retained_comparison_refs};
        if !keys.iter().all(|k|expected.iter().any(|v|v.as_str()==*k)){
            return Err(RelationalFamilyError::ChangedReplay);
        }
        if changed{affected.push(pair["pair_ref"].clone());}else{retained.push(pair["pair_ref"].clone());}
    }
    let result=json!({"schema":"slr.reviewed-signed-reentry.v1","transition":t,
        "frontier":frontier,"affected_pair_refs":affected,"retained_structural_pair_refs":retained,
        "native_reopening_by_source":family.projection.potential_reopening_by_source,
        "shared_transaction_snapshot":true,"accepted_published_review_reopened":true,
        "transfers_prior_pair_licences":false,"candidate_only":true,
        "formal_consumer_equivalence_paid":false,"world_truth_paid":false,
        "writes_database":false,"executes_acquisition":false});
    tx.commit()?;
    Ok(result)
}

#[cfg(test)]
mod query_context_digest_tests{
    use super::*;
    use serde_json::json;
    #[test]
    fn canonical_digest_order_and_domain_separation(){
        let a=json!({"b":1,"a":{"z":2,"x":3}});
        let b=json!({"a":{"x":3,"z":2},"b":1});
        assert_eq!(context_digest("capsule",&a).unwrap(),context_digest("capsule",&b).unwrap());
        assert_ne!(context_digest("capsule",&a).unwrap(),context_digest("full",&a).unwrap());
        assert_ne!(context_digest("capsule",&a).unwrap(),context_digest("capsule",&json!({"b":2,"a":{"z":2,"x":3}})).unwrap());
        assert_ne!(context_digest("capsule",&json!([1,2])).unwrap(),context_digest("capsule",&json!([2,1])).unwrap());
    }
}

#[cfg(test)]
mod signed_view_cohort_tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn signed_delta_exhaustive_and_reciprocal(){
        let mut values=vec![None];
        for p in [false,true]{for n in [false,true]{
            values.push(Some(SignedViewSupport{positive:p,negative:n}));
        }}
        for &a in &values{for &b in &values{
            let f=signed_pair_delta(a,b);let r=signed_pair_delta(b,a);
            assert_eq!(f["lost"],r["gained"]);assert_eq!(f["gained"],r["lost"]);
            match (a,b){
                (Some(a),Some(b))=>assert_eq!(f["bounded_signed_support_equal"],a==b),
                _=>{assert!(f["bounded_signed_support_equal"].is_null());assert_eq!(f["status"],"unavailable_answer");}
            }
        }}
    }
    #[test]
    fn answer_requires_explicit_missingness_and_exact_query(){
        let good=json!({"schema":"slr.signed-view-query-answer.v1","query_ref":"q",
            "left_support":{"positive":true,"negative":true},"right_support":null});
        assert!(signed_view_answer(&good,"q").is_ok());
        assert!(signed_view_answer(&good,"foreign").is_err());
        let mut missing=good.clone();missing.as_object_mut().unwrap().remove("right_support");
        assert!(signed_view_answer(&missing,"q").is_err());
        let mut fake=good.clone();fake["left_support"]["world_truth_paid"]=json!(true);
        assert!(signed_view_answer(&fake,"q").is_err());
    }
}

/// Bind the exact candidate receipt and one original predicate/query to the
/// independently issued bounded answer. Receipt digest is over the complete
/// reconstructed native JSON, including outside-model and residual lanes.
fn source_semantic_proof_binding(receipt:&serde_json::Value,revision:&str,
    observation:&str,consumer:&str,query:&str,statement_digest:&str,evidence_ref:&str,
    answer:&serde_json::Value)->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::json;
    if [revision,observation,consumer,query,statement_digest,evidence_ref].iter()
        .any(|s|s.trim().is_empty()) || answer.is_null()
        ||receipt["schema"]!="slr.source-semantic-candidate-fragments.v1"
        ||receipt["original_transport"]["source_coordinate_meet"]["source_revision_ref"]!=revision{
        return Err(RelationalFamilyError::ReciprocalProofBinding);
    }
    let rows=receipt["rows"].as_array().ok_or(RelationalFamilyError::ReciprocalProofBinding)?;
    let mut selected=rows.iter().filter(|r|
        r["original_predicate_transport"]["checked_observation"]["observation_ref"]==observation);
    let row=selected.next().ok_or(RelationalFamilyError::ReciprocalProofBinding)?;
    if selected.next().is_some(){return Err(RelationalFamilyError::ReciprocalProofBinding);}
    Ok(json!({"schema":"slr-source-semantic-query-binding-v1",
        "proof_scope":"bounded-source-predicate-query","source_revision_ref":revision,
        "observation_ref":observation,"consumer_ref":consumer,"query_ref":query,
        "candidate_receipt_sha256":digest_bytes(&serde_json::to_vec(receipt)?),
        "predicate_row_sha256":digest_bytes(&serde_json::to_vec(row)?),
        "statement_digest":statement_digest,"evidence_ref":evidence_ref,
        "answer_sha256":digest_bytes(&serde_json::to_vec(answer)?)}))
}

/// Reopen immutable source candidate receipt, then existing formal evidence.
/// The source producers use independent read snapshots: this is a bounded
/// historical source answer, not a current shared authority snapshot or a
/// durable semantic admission. Referee must issue the exact domain binding.
pub fn read_authenticated_source_semantic_query(
    config:&DatabaseConfig,revision:&str,batches:&[String],run:&str,doc:&str,
    snapshot:&str,digest:&str,observation:&str,consumer:&str,query:&str,
    evidence_ref:&str,locator:&sensiblaw_formal_proof_bridge::RefereeReceiptLocator,
)->Result<serde_json::Value,RelationalFamilyError>{
    use serde_json::{json,Value};
    use sensiblaw_formal_proof_bridge::{reopen_authenticated_formal_evidence_tx,
        read_source_bound_referee_receipt};
    let receipt=crate::read_article_semantic_candidates(config,revision,batches,run,doc,snapshot,digest)?;
    let mut connection=Client::connect(config.database_url(),NoTls)?;
    let mut tx=connection.transaction()?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE READ ONLY; SET LOCAL statement_timeout='90000ms'")?;
    let checked=reopen_authenticated_formal_evidence_tx(&mut tx,evidence_ref,locator)?;
    let payment=checked.payment();
    let referee:Value=serde_json::from_str(&read_source_bound_referee_receipt(&mut tx,locator)?)?;
    let answer=referee.get("slr_source_semantic_query_answer").ok_or(RelationalFamilyError::ReciprocalProofBinding)?;
    let binding=source_semantic_proof_binding(&receipt,revision,observation,consumer,query,
        &payment.statement_digest,evidence_ref,answer)?;
    let premise=&referee["slr_premise_binding"];
    let revisions=premise["source_revisions"].as_array().ok_or(RelationalFamilyError::ReciprocalProofBinding)?;
    if referee["slr_source_semantic_query_binding"]!=binding
        ||premise["consumer_ref"]!=consumer
        ||!revisions.contains(&json!(revision))
        ||!payment.formal_premise_paid||payment.creates_legal_authority
        ||payment.applicability_promoted||payment.claim_truth_promoted{
        return Err(RelationalFamilyError::ReciprocalProofBinding);
    }
    let result=json!({"schema":"slr.authenticated-bounded-source-semantic-query.v1",
        "binding":binding,"answer":answer,"candidate_receipt":receipt,
        "formal_premise_paid":true,"reopen_refs":payment.reopen_refs,
        "common_current_authority_snapshot":false,"creates_semantic_authority":false,
        "all_live_semantic_readings_covered":false,"governed_identity_paid":false,
        "world_truth_paid":false,"writes_database":false});
    tx.commit()?;
    Ok(result)
}

#[cfg(test)]
mod source_semantic_binding_tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn exact_predicate_and_answer_binding_changes_on_residual_or_answer_change(){
        let receipt=json!({"schema":"slr.source-semantic-candidate-fragments.v1",
            "original_transport":{"source_coordinate_meet":{"source_revision_ref":"rev"}},
            "rows":[{"original_predicate_transport":{"checked_observation":{"observation_ref":"obs"}},
                "outside_model_possible":true}]});
        let bind=|r:&serde_json::Value,a:&serde_json::Value|
            source_semantic_proof_binding(r,"rev","obs","consumer","query","stmt","ev",a).unwrap();
        let a=json!({"sign":0});
        let baseline=bind(&receipt,&a);
        assert_ne!(baseline,bind(&receipt,&json!({"sign":1})));
        let mut changed=receipt.clone();
        changed["rows"][0]["outside_model_possible"]=json!(false);
        assert_ne!(baseline,bind(&changed,&a));
        assert!(source_semantic_proof_binding(&receipt,"rev","foreign","consumer","query","stmt","ev",&a).is_err());
    }
}

#[cfg(test)]
mod recorded_syntax_parity_tests{
    use super::*;
    use crate::relational_interlingua::{ObservationContext,RoleBinding};
    fn source(id:&str,extra:bool)->SelectedRelationalSource{
        let span=format!("document-region:source-revision:{id}:sentence:1:0-20");
        let owner=format!("parser-run:{id}:{span}");
        let candidate=|tail:&str|format!("candidate-pnf-db:{owner}:{tail}");
        let mut roles=vec![RoleBinding{role_ref:"syntax:nsubj".into(),
            filler_candidate_ref:candidate("0:0:3"),occurrence:0}];
        if extra{roles.push(RoleBinding{role_ref:"syntax:dobj".into(),
            filler_candidate_ref:candidate("2:9:12"),occurrence:0});}
        SelectedRelationalSource{selector_ref:format!("selector:{id}"),observation:RelationalObservation{
            observation_ref:format!("obs:{id}"),source_revision_ref:format!("source-revision:{id}"),
            source_family:crate::RelationalSourceFamily::Other,source_span_ref:span,
            parser_or_producer_ref:format!("db-parser:{owner}"),predicate_candidate_ref:candidate("1:4:8"),
            role_bindings:roles,role_type_hypotheses:vec![],context:ObservationContext::default(),
            candidate_type_refs:vec![],provenance_refs:vec![],native_metadata_refs:vec![],
            polarity:Polarity::Undetermined,candidate_only:true,creates_semantic_authority:false,
            claim_truth_promoted:false}}
    }
    #[test]
    fn recorded_query_preserves_inverse_and_rejects_extra_right_member(){
        let a=source("a",false);let b=source("b",false);
        let equal=recorded_syntax_pair(&a,&b,"digest","digest");
        assert_eq!(equal["recorded_answer_equal"],true);
        assert_eq!(equal["common"].as_array().unwrap().len(),2);
        let more=recorded_syntax_pair(&a,&source("b",true),"digest","digest");
        assert_eq!(more["recorded_answer_equal"],false);
        assert_eq!(more["right_only"].as_array().unwrap().len(),1);
        let foreign=recorded_syntax_pair(&a,&b,"digest","different");
        assert!(foreign["recorded_answer_equal"].is_null());
        let mut forged=b;forged.observation.predicate_candidate_ref=a.observation.predicate_candidate_ref.clone();
        assert_eq!(recorded_syntax_pair(&a,&forged,"digest","digest")["status"],"invalid_checked_coordinate");
    }
}

#[cfg(test)]
mod acquired_reentry_binding_tests{
    use super::*;
    use crate::{AccessDisposition as A,GovernanceAccessState as G};
    #[test]
    fn foreign_or_blocked_acquisition_declaration_is_not_a_reentry_binding(){
        let controls=vec!["scope".to_owned()];
        let evidence=vec!["route".to_owned(),"receipt".to_owned(),"authority".to_owned()];
        let check=|access,gov,authority,route,receipt|
            acquired_route_declaration_matches(access,gov,authority,&controls,&evidence,"scope",route,receipt);
        assert!(check(A::Public,G::Public,None,"route","receipt"));
        assert!(check(A::Authorized,G::Authorized,Some("authority"),"route","receipt"));
        assert!(!check(A::RequiresAuthorization,G::Authorized,Some("authority"),"route","receipt"));
        assert!(!check(A::Authorized,G::Authorized,None,"route","receipt"));
        assert!(!check(A::Authorized,G::Authorized,Some("foreign"),"route","receipt"));
        assert!(!check(A::Public,G::Public,None,"foreign","receipt"));
        assert!(!check(A::Public,G::Public,None,"route","foreign"));
    }
}
