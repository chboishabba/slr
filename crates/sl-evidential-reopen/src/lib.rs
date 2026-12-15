//! Evidential-PNF handoff and sparse consumer reopening for SensibLaw.
//!
//! This crate is store-neutral and I/O-free.  It preserves two mature SensibLaw
//! contracts without importing the Python/PostgreSQL runtime:
//!
//! 1. parser/numeric PNF is a source-anchored computational observation, not
//!    semantic correspondence, world truth or cross-document identity authority;
//! 2. new evidence wakes only consumer/query/policy fibres that explicitly
//!    registered reverse dependencies on changed source coordinates.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const EVIDENTIAL_BRIDGE_SCHEMA: &str = "sl.evidential_pnf_bridge.v0_1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidentialBridgeReceipt {
    pub schema_version: &'static str,
    pub run_ref: String,
    pub document_ref: String,
    pub canonical_text_sha256: String,
    pub parser_contract_ref: String,
    pub numeric_pnf_compiler_contract_ref: String,
    pub graph_ref: String,
    pub residual_demand_refs: Vec<String>,
    pub representation: String,
    pub world_resolution_deferred: bool,
    pub cross_document_identity_closed: bool,
    pub legacy_document_materialisation: bool,
    pub parser_observation_is_semantic_authority: bool,
    pub semantic_correspondence_required: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgeError {
    WorldResolutionNotDeferred,
    CrossDocumentIdentityClaimedClosed,
    LegacyMaterialisationRequired,
    EmptyRequiredReference,
    EmptyResidualReference,
}

impl EvidentialBridgeReceipt {
    // This constructor mirrors the complete receipt ABI: splitting it would
    // obscure which required boundary fields are supplied by the caller.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        run_ref: String,
        document_ref: String,
        canonical_text_sha256: String,
        parser_contract_ref: String,
        numeric_pnf_compiler_contract_ref: String,
        graph_ref: String,
        residual_demand_refs: Vec<String>,
        representation: String,
        world_resolution_deferred: bool,
        cross_document_identity_closed: bool,
        legacy_document_materialisation: bool,
    ) -> Result<Self, BridgeError> {
        if !world_resolution_deferred {
            return Err(BridgeError::WorldResolutionNotDeferred);
        }
        if cross_document_identity_closed {
            return Err(BridgeError::CrossDocumentIdentityClaimedClosed);
        }
        if legacy_document_materialisation {
            return Err(BridgeError::LegacyMaterialisationRequired);
        }
        if [
            &run_ref,
            &document_ref,
            &canonical_text_sha256,
            &parser_contract_ref,
            &numeric_pnf_compiler_contract_ref,
            &graph_ref,
            &representation,
        ]
        .iter()
        .any(|value| value.is_empty())
        {
            return Err(BridgeError::EmptyRequiredReference);
        }
        if residual_demand_refs.iter().any(String::is_empty) {
            return Err(BridgeError::EmptyResidualReference);
        }
        Ok(Self {
            schema_version: EVIDENTIAL_BRIDGE_SCHEMA,
            run_ref,
            document_ref,
            canonical_text_sha256,
            parser_contract_ref,
            numeric_pnf_compiler_contract_ref,
            graph_ref,
            residual_demand_refs,
            representation,
            world_resolution_deferred,
            cross_document_identity_closed,
            legacy_document_materialisation,
            parser_observation_is_semantic_authority: false,
            semantic_correspondence_required: true,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CorrespondenceStatus {
    Unreviewed,
    ReviewedSupported,
    ReviewedRejected,
    ReviewedAmbiguous,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewedCorrespondenceReceipt {
    pub bridge_document_ref: String,
    pub graph_ref: String,
    pub source_span_ref: String,
    pub proposition_ref: String,
    pub status: CorrespondenceStatus,
    pub reviewer_ref: String,
    pub evidence_refs: Vec<String>,
    pub world_truth_claimed: bool,
    pub legal_holding_claimed: bool,
}

impl ReviewedCorrespondenceReceipt {
    pub fn supported(
        bridge: &EvidentialBridgeReceipt,
        source_span_ref: String,
        proposition_ref: String,
        reviewer_ref: String,
        evidence_refs: Vec<String>,
    ) -> Self {
        Self {
            bridge_document_ref: bridge.document_ref.clone(),
            graph_ref: bridge.graph_ref.clone(),
            source_span_ref,
            proposition_ref,
            status: CorrespondenceStatus::ReviewedSupported,
            reviewer_ref,
            evidence_refs,
            world_truth_claimed: false,
            legal_holding_claimed: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SourceCoordinateKind {
    Evidence,
    SourceRegion,
    SourceInterface,
    Proposition,
    AuthorityReceipt,
    CounterfactualWorld,
    CounterfactualRelation,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SourceCoordinate {
    pub kind: SourceCoordinateKind,
    pub stable_ref: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ConsumerFibreKey {
    pub demand_ref: String,
    pub consumer_ref: String,
    pub query_ref: String,
    pub policy_ref: String,
}

/// One explicitly selected consumer/query/policy fibre. Demand identity
/// remains part of each original edge and is not deduplicated across it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsumerFibreScope {
    pub consumer_ref:String,
    pub query_ref:String,
    pub policy_ref:String,
}
impl ConsumerFibreScope {
    pub fn contains(&self,key:&ConsumerFibreKey)->bool{
        key.consumer_ref==self.consumer_ref && key.query_ref==self.query_ref && key.policy_ref==self.policy_ref
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReverseDependency {
    pub source: SourceCoordinate,
    pub consumer: ConsumerFibreKey,
    pub minimum_horizon: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct WakeRequest {
    pub consumer: ConsumerFibreKey,
    pub minimum_horizon: u8,
}

/// Compute only the consumer fibres whose declared reverse dependencies match
/// one of the changed coordinates.  Missing dependency == zero work.
pub fn sparse_wake(
    changed: &[SourceCoordinate],
    dependencies: &[ReverseDependency],
) -> Vec<WakeRequest> {
    let changed_set: BTreeSet<&SourceCoordinate> = changed.iter().collect();
    let mut wakes = BTreeSet::new();
    for dependency in dependencies {
        if changed_set.contains(&dependency.source) {
            wakes.insert(WakeRequest {
                consumer: dependency.consumer.clone(),
                minimum_horizon: dependency.minimum_horizon,
            });
        }
    }
    wakes.into_iter().collect()
}

/// Explicit output-coordinate incidence of a consumer evaluation. This
/// edge is not inferred from matching text, or from a proof's existence.
/// A wake nominates re-evaluation; it does not prove an output changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsumerOutputDependency {
    pub consumer: ConsumerFibreKey,
    pub output: SourceCoordinate,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AffectedClosure {
    pub coordinates: BTreeSet<SourceCoordinate>,
    pub wakes: Vec<WakeRequest>,
}
/// Compile the existing reverse dependencies once, then traverse only
/// reachable incidences. Retain horizons and full consumer scope; cycles
/// terminate. Closure is a conservative nomination, not proof invalidity.
#[derive(Debug, Default)]
pub struct SparseDependencyIndex {
    reverse: BTreeMap<SourceCoordinate,BTreeSet<WakeRequest>>,
    outputs: BTreeMap<ConsumerFibreKey,BTreeSet<SourceCoordinate>>,
}
impl SparseDependencyIndex {
    pub fn new(dependencies:&[ReverseDependency],outputs:&[ConsumerOutputDependency])->Self{
        let mut index=Self::default();
        for d in dependencies{
            index.reverse.entry(d.source.clone()).or_default().insert(WakeRequest{
                consumer:d.consumer.clone(),minimum_horizon:d.minimum_horizon});
        }
        for o in outputs{
            index.outputs.entry(o.consumer.clone()).or_default().insert(o.output.clone());
        }
        index
    }
    /// Scope both directions before constructing the index. A foreign
    /// consumer's output edge must not bridge two local source coordinates.
    /// The caller still owns authentication, source completeness and durable
    /// registration of the explicit typed input/output incidence.
    pub fn new_scoped(scope:&ConsumerFibreScope,dependencies:&[ReverseDependency],
        outputs:&[ConsumerOutputDependency])->Self{
        let mut index=Self::default();
        for d in dependencies.iter().filter(|d|scope.contains(&d.consumer)){
            index.reverse.entry(d.source.clone()).or_default().insert(WakeRequest{
                consumer:d.consumer.clone(),minimum_horizon:d.minimum_horizon});
        }
        for o in outputs.iter().filter(|o|scope.contains(&o.consumer)){
            index.outputs.entry(o.consumer.clone()).or_default().insert(o.output.clone());
        }
        index
    }
    /// Bounds are explicit; a partial traversal is never returned as complete.
    pub fn affected_closure(&self,changed:&[SourceCoordinate],max_incidence:usize)
        ->Result<AffectedClosure,&'static str>{
        let mut coordinates:BTreeSet<_>=changed.iter().cloned().collect();
        let mut pending:VecDeque<_>=coordinates.iter().cloned().collect();
        let mut wakes=BTreeSet::new();
        let mut expanded=BTreeSet::new();
        let mut work=coordinates.len();
        if work>max_incidence{return Err("affected closure incidence bound");}
        while let Some(source)=pending.pop_front(){
            if let Some(edges)=self.reverse.get(&source){
                for wake in edges{
                    work=work.checked_add(1).ok_or("affected closure incidence overflow")?;
                    if work>max_incidence{return Err("affected closure incidence bound");}
                    wakes.insert(wake.clone());
                    if expanded.insert(wake.consumer.clone()){
                        if let Some(outputs)=self.outputs.get(&wake.consumer){
                            for output in outputs{
                                work=work.checked_add(1).ok_or("affected closure incidence overflow")?;
                                if work>max_incidence{return Err("affected closure incidence bound");}
                                if coordinates.insert(output.clone()){pending.push_back(output.clone());}
                            }
                        }
                    }
                }
            }
        }
        Ok(AffectedClosure{coordinates,wakes:wakes.into_iter().collect()})
    }
}

#[cfg(test)]
#[test]
fn scoped_transitive_wake_filters_foreign_bridge_before_traversal(){
    let scope=ConsumerFibreScope{consumer_ref:"c".into(),query_ref:"q".into(),policy_ref:"p".into()};
    let c=|s:&str|ConsumerFibreKey{demand_ref:s.into(),consumer_ref:"c".into(),query_ref:"q".into(),policy_ref:"p".into()};
    let x=|s:&str|SourceCoordinate{kind:SourceCoordinateKind::Evidence,stable_ref:s.into()};
    let a=c("a");let b=c("b");let unrelated=c("unrelated");
    let mut foreign=c("foreign");foreign.policy_ref="other".into();
    let edge=|src:&str,consumer:&ConsumerFibreKey,horizon|ReverseDependency{source:x(src),
        consumer:consumer.clone(),minimum_horizon:horizon};
    let output=|consumer:&ConsumerFibreKey,src:&str|ConsumerOutputDependency{consumer:consumer.clone(),output:x(src)};
    let edges=vec![edge("seed",&a,3),edge("a",&b,6),edge("b",&a,9),
        edge("seed",&foreign,3),edge("foreign-output",&unrelated,3)];
    let outputs=vec![output(&a,"a"),output(&b,"b"),output(&foreign,"foreign-output")];
    let result=SparseDependencyIndex::new_scoped(&scope,&edges,&outputs).affected_closure(&[x("seed")],10).unwrap();
    assert_eq!(result.coordinates,BTreeSet::from([x("seed"),x("a"),x("b")]));
    assert_eq!(result.wakes.len(),3);
    assert!(!result.wakes.iter().any(|w|w.consumer==foreign||w.consumer==unrelated));
    assert!(SparseDependencyIndex::new_scoped(&scope,&edges,&outputs).affected_closure(&[x("seed")],2).is_err());
}
#[cfg(test)]
#[test]
fn transitive_sparse_wake_retains_scope_cycles_and_bounds(){
    let c=|s:&str|ConsumerFibreKey{demand_ref:s.into(),consumer_ref:s.into(),
        query_ref:"q".into(),policy_ref:"p".into()};
    let x=|s:&str|SourceCoordinate{kind:SourceCoordinateKind::Evidence,stable_ref:s.into()};
    let a=c("a");let b=c("b");let other=c("unrelated");
    let edges=vec![
        ReverseDependency{source:x("seed"),consumer:a.clone(),minimum_horizon:3},
        ReverseDependency{source:x("a-output"),consumer:b.clone(),minimum_horizon:6},
        ReverseDependency{source:x("b-output"),consumer:a.clone(),minimum_horizon:9},
        ReverseDependency{source:x("other"),consumer:other.clone(),minimum_horizon:6}];
    let outputs=vec![ConsumerOutputDependency{consumer:a.clone(),output:x("a-output")},
        ConsumerOutputDependency{consumer:b.clone(),output:x("b-output")}];
    let i=SparseDependencyIndex::new(&edges,&outputs);
    let r=i.affected_closure(&[x("seed")],20).unwrap();
    assert_eq!(r.coordinates,BTreeSet::from([x("seed"),x("a-output"),x("b-output")]));
    assert_eq!(r.wakes.len(),3);
    assert!(!r.wakes.iter().any(|w|w.consumer==other));
    assert!(i.affected_closure(&[x("seed")],2).is_err());
    assert!(i.affected_closure(&[x("missing")],20).unwrap().wakes.is_empty());
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Horizon {
    H3,
    H6,
    H9,
}

impl Horizon {
    pub const fn code(self) -> u8 {
        match self {
            Self::H3 => 3,
            Self::H6 => 6,
            Self::H9 => 9,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsumerResidualContract {
    pub consumer: ConsumerFibreKey,
    pub required_coordinates: Vec<SourceCoordinate>,
    pub minimum_horizon: Horizon,
}

pub fn dependencies_for(contract: &ConsumerResidualContract) -> Vec<ReverseDependency> {
    contract
        .required_coordinates
        .iter()
        .cloned()
        .map(|source| ReverseDependency {
            source,
            consumer: contract.consumer.clone(),
            minimum_horizon: contract.minimum_horizon.code(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bridge() -> EvidentialBridgeReceipt {
        EvidentialBridgeReceipt::new(
            "run:1".into(),
            "doc:1".into(),
            "sha256:abc".into(),
            "parser:v1".into(),
            "numeric-pnf:v1".into(),
            "graph:1".into(),
            vec!["residual:1".into()],
            "numeric-pnf".into(),
            true,
            false,
            false,
        )
        .unwrap()
    }

    #[test]
    fn parser_bridge_never_claims_semantic_authority() {
        let receipt = bridge();
        assert!(!receipt.parser_observation_is_semantic_authority);
        assert!(receipt.semantic_correspondence_required);
        assert!(receipt.world_resolution_deferred);
        assert!(!receipt.cross_document_identity_closed);
    }

    #[test]
    fn reviewed_correspondence_still_does_not_claim_world_truth_or_holding() {
        let receipt = ReviewedCorrespondenceReceipt::supported(
            &bridge(),
            "span:10-20".into(),
            "proposition:p".into(),
            "reviewer:r".into(),
            vec!["source:primary".into()],
        );
        assert_eq!(receipt.status, CorrespondenceStatus::ReviewedSupported);
        assert!(!receipt.world_truth_claimed);
        assert!(!receipt.legal_holding_claimed);
    }

    #[test]
    fn missing_reverse_dependency_means_zero_work_not_negative_evidence() {
        let changed = vec![SourceCoordinate {
            kind: SourceCoordinateKind::Evidence,
            stable_ref: "evidence:new".into(),
        }];
        assert!(sparse_wake(&changed, &[]).is_empty());
    }

    #[test]
    fn evidence_wakes_only_explicitly_dependent_consumer() {
        let source = SourceCoordinate {
            kind: SourceCoordinateKind::Evidence,
            stable_ref: "evidence:42".into(),
        };
        let interested = ConsumerFibreKey {
            demand_ref: "d:1".into(),
            consumer_ref: "consumer:factual-causation".into(),
            query_ref: "q:1".into(),
            policy_ref: "policy:1".into(),
        };
        let unrelated = ConsumerFibreKey {
            demand_ref: "d:2".into(),
            consumer_ref: "consumer:remedy".into(),
            query_ref: "q:2".into(),
            policy_ref: "policy:1".into(),
        };
        let dependencies = vec![
            ReverseDependency {
                source: source.clone(),
                consumer: interested.clone(),
                minimum_horizon: 6,
            },
            ReverseDependency {
                source: SourceCoordinate {
                    kind: SourceCoordinateKind::Evidence,
                    stable_ref: "evidence:other".into(),
                },
                consumer: unrelated,
                minimum_horizon: 9,
            },
        ];
        let wakes = sparse_wake(&[source], &dependencies);
        assert_eq!(wakes.len(), 1);
        assert_eq!(wakes[0].consumer, interested);
        assert_eq!(wakes[0].minimum_horizon, 6);
    }

    #[test]
    fn one_contract_compiles_to_exact_reverse_dependencies() {
        let contract = ConsumerResidualContract {
            consumer: ConsumerFibreKey {
                demand_ref: "d:cf".into(),
                consumer_ref: "consumer:liability".into(),
                query_ref: "q:liability".into(),
                policy_ref: "policy:au".into(),
            },
            required_coordinates: vec![
                SourceCoordinate {
                    kind: SourceCoordinateKind::AuthorityReceipt,
                    stable_ref: "authority:qld:s11".into(),
                },
                SourceCoordinate {
                    kind: SourceCoordinateKind::CounterfactualRelation,
                    stable_ref: "relation:corrected-conduct".into(),
                },
            ],
            minimum_horizon: Horizon::H6,
        };
        let dependencies = dependencies_for(&contract);
        assert_eq!(dependencies.len(), 2);
        assert!(dependencies.iter().all(|row| row.minimum_horizon == 6));
    }
}
