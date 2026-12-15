//! Candidate-only, source-invertible cross-entity routing for an existing proof frontier.
//! Golden: DASHI.Core.DiscriminatorSynthesisExact, ActiveBidiDiscriminatorLoopExact,
//! ConsumerDescentMinimalObserverExact; JMD/Lean FiniteConsumerCertificate.
//! Routes nominate acquisition, not identity, truth, semantic payment or closure.
use crate::frontier::{ProofResidual, ResidualStatus};
use crate::world_observation::{attach_source_name_event_incidence, native_predicate_name_join_input, FreshnessStatus,
    GetterBackend, ProvenanceClass, RetrievalStatus, WorldObservation};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum NodeKind { Event, Mention, Entity, Article, Other }

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct Node { pub kind: NodeKind, pub reference: String }

impl Node {
    pub fn coordinate(&self) -> String { format!("{:?}:{}", self.kind, self.reference) }
    pub fn event(revision: &str, relation: &str) -> Self {
        Self { kind: NodeKind::Event, reference: json!([revision, relation]).to_string() }
    }
    fn is_target(&self) -> bool {
        matches!(self.kind, NodeKind::Mention | NodeKind::Entity | NodeKind::Article)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Association {
    pub left: Node,
    pub right: Node,
    pub observation: WorldObservation,
    pub original: Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RouteError {
    InvalidAssociation, ConflictingObservation, InvalidAnchor, DuplicateResidual,
    InvalidNativeIncidence, InvalidReading,
}

impl Association {
    fn valid(&self) -> bool {
        !self.left.reference.trim().is_empty() && !self.right.reference.trim().is_empty()
            && self.left != self.right && !self.original.is_null()
            && self.observation.validate().is_ok()
            && self.observation.retrieval_status == RetrievalStatus::Retrieved
            && self.observation.object_ref == self.left.coordinate()
            && self.observation.value_ref == self.right.coordinate()
    }
}

/// Adapt the existing exact native participant/name inverse, not a new name parser.
/// Relation occurrence IDs are source-scoped. Containing full-name alternatives
/// remain separate nodes; an event incidence is not a cross-source event match.
/// No QID or page title is guessed here. The existing governed identity provider
/// may later add an explicit candidate association to an entity/page node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeNameEventInventory {
    /// Includes names without participant incidence; breadth is independent of gaps.
    pub breadth_roots: Vec<Node>,
    pub original_names: Vec<Value>,
    pub associations: Vec<Association>,
}

/// Single-source entry; no synthetic cross-source comparison is required.
pub fn native_predicate_name_inventory(native:&Value,names:&Value)
    ->Result<NativeNameEventInventory,RouteError>{
    let input=native_predicate_name_join_input(native,names)
        .map_err(|_|RouteError::InvalidNativeIncidence)?;
    native_name_event_inventory(&input,names)
}

pub fn native_name_event_associations(overlap: &Value, names: &Value)
    -> Result<Vec<Association>, RouteError>
{
    Ok(native_name_event_inventory(overlap, names)?.associations)
}

pub fn native_name_event_inventory(overlap: &Value, names: &Value)
    -> Result<NativeNameEventInventory, RouteError>
{
    let bad = || RouteError::InvalidNativeIncidence;
    let panel = attach_source_name_event_incidence(overlap, names).map_err(|_| bad())?;
    let revision = panel["source_revision_ref"].as_str().ok_or_else(bad)?;
    let digest = panel["source_sha256"].as_str().ok_or_else(bad)?;
    if revision.trim().is_empty() || digest.len() != 64
        || !digest.bytes().all(|b| b.is_ascii_hexdigit()) { return Err(bad()); }
    let atoms = overlap["book_participant_entity_demands"].as_array().ok_or_else(bad)?;
    let mut out = Vec::new();
    let mut breadth_roots = Vec::new();
    let original_names = names["demands"].as_array().ok_or_else(bad)?.clone();
    for name in panel["names"].as_array().ok_or_else(bad)? {
        let demand = name["demand_ref"].as_str().ok_or_else(bad)?;
        if demand.trim().is_empty() { return Err(bad()); }
        let right = Node { kind: NodeKind::Mention, reference: demand.to_owned() };
        breadth_roots.push(right.clone());
        for idx in name["participant_atom_indices"].as_array().ok_or_else(bad)? {
            let i = usize::try_from(idx.as_u64().ok_or_else(bad)?).map_err(|_| bad())?;
            let atom = atoms.get(i).ok_or_else(bad)?;
            let atom_ref = atom["demand_ref"].as_str().ok_or_else(bad)?;
            for (j, role) in atom["incident_relations"].as_array().ok_or_else(bad)?.iter().enumerate() {
                let relation = role["relation_ref"].as_str().ok_or_else(bad)?;
                if relation.trim().is_empty() || role["role_inverse"].is_null() { return Err(bad()); }
                let left = Node::event(revision, relation);
                let observation = WorldObservation {
                    request_ref: json!(["native-name-event", revision, demand, atom_ref, j]).to_string(),
                    object_ref: left.coordinate(), relation_ref: "candidate:participant-name-incidence".into(),
                    source_ref: revision.to_owned(), source_revision_ref: revision.to_owned(),
                    content_digest_ref: format!("sha256:{digest}"), value_ref: right.coordinate(),
                    retrieval_status: RetrievalStatus::Retrieved, freshness_status: FreshnessStatus::Unknown,
                    provenance_class: ProvenanceClass::DigestPinnedExternalSource,
                    backend: GetterBackend::SlrNative, candidate_only: true,
                    creates_semantic_authority: false, claim_truth_promoted: false,
                };
                out.push(Association { left, right: right.clone(), observation,
                    original: json!({"name":name,"participant_atom":atom,"incident_relation":role}) });
            }
        }
    }
    breadth_roots.sort();
    breadth_roots.dedup();
    Ok(NativeNameEventInventory { breadth_roots, original_names, associations: out })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    pub nodes: Vec<Node>,
    /// Exact ordered original-observation references; orientation is in nodes.
    pub observation_refs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GapRoute {
    pub residual_ref: String,
    pub proposition_ref: String,
    pub producer_class_ref: String,
    pub jurisdiction_ref: Option<String>,
    pub authority_requirement_ref: Option<String>,
    pub route: Route,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetRoute {
    pub target: Node,
    pub breadth: Option<Route>,
    pub gaps: Vec<GapRoute>,
}

impl TargetRoute {
    /// Priority signal only: not expected or actual proof reduction.
    pub fn distinct_gap_count(&self) -> usize {
        self.gaps.iter().map(|g| &g.residual_ref).collect::<BTreeSet<_>>().len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutePlan {
    pub targets: Vec<TargetRoute>,
    pub open_gaps_without_anchor: Vec<String>,
    pub anchored_gaps_without_target: Vec<String>,
    pub max_graph_hops: usize,
    /// Full inverse ledger, including alternative incidence not on the selected shortest paths.
    pub original_associations: Vec<Association>,
}

impl RoutePlan {
    pub const fn creates_semantic_payment(&self) -> bool { false }
}

/// Selection intentionally has no full-inventory field. Only plan() is
/// the original complete export contract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteSelectionPlan {
    pub targets: Vec<TargetRoute>,
    pub open_gaps_without_anchor: Vec<String>,
    pub anchored_gaps_without_target: Vec<String>,
    pub max_graph_hops: usize,
}
impl RouteSelectionPlan {
    pub const fn creates_semantic_payment(&self) -> bool { false }
}

fn event_pair(node:&Node)->Option<(String,String)>{
    let parts:Vec<String>=serde_json::from_str(&node.reference).ok()?;
    let [revision,relation]:[String;2]=parts.try_into().ok()?;
    Some((revision,relation))
}

#[derive(Debug, Clone)]
pub struct GapWorldGraph {
    associations: BTreeMap<String, Association>,
    adjacency: BTreeMap<Node, BTreeSet<(Node, String)>>,
    coordinate_index: BTreeMap<String, Node>,
    event_index: BTreeMap<(String,String),BTreeSet<Node>>,
    malformed_event: bool,
}

impl GapWorldGraph {
    pub fn original_associations(&self) -> impl Iterator<Item=&Association> { self.associations.values() }
    /// Append observations while preserving all existing original inverse rows.
    pub fn extended(&self, rows: impl IntoIterator<Item=Association>) -> Result<Self, RouteError> {
        let mut next=self.clone();
        next.append_checked(rows)?;
        Ok(next)
    }

    /// Validate the entire incoming delta before changing any index. Replay
    /// of an exact request_ref is a no-op; conflicts leave every index intact.
    /// Work visits only incoming associations and their endpoint postings.
    pub fn append_checked(&mut self, rows: impl IntoIterator<Item=Association>)
        -> Result<usize,RouteError>{
        let pending=self.checked_pending(rows)?;
        let inserted=pending.len();
        for (key,row) in pending{self.insert_checked(key,row);}
        Ok(inserted)
    }

    /// Validate before the original PG transaction commits, without mutating
    /// the local compatibility mirror or cloning its existing world.
    pub fn check_append(&self,rows:&[Association])->Result<(),RouteError>{
        self.checked_pending(rows.iter().cloned()).map(|_|())
    }

    fn checked_pending(&self,rows:impl IntoIterator<Item=Association>)
        ->Result<BTreeMap<String,Association>,RouteError>{
        let mut pending=BTreeMap::<String,Association>::new();
        for row in rows{
            if !row.valid(){return Err(RouteError::InvalidAssociation);}
            let key=row.observation.request_ref.clone();
            if let Some(old)=self.associations.get(&key).or_else(||pending.get(&key)){
                if old!=&row{return Err(RouteError::ConflictingObservation);}
            }else{pending.insert(key,row);}
        }
        Ok(pending)
    }

    fn insert_checked(&mut self,key:String,row:Association){
            for (from,to) in [(&row.left,&row.right),(&row.right,&row.left)]{
                if !self.coordinate_index.contains_key(&from.coordinate()){
                    self.coordinate_index.insert(from.coordinate(),from.clone());
                    if from.kind==NodeKind::Event{
                        if let Some(pair)=event_pair(from){
                            self.event_index.entry(pair).or_default().insert(from.clone());
                        }else{self.malformed_event=true;}
                    }
                }
                self.adjacency.entry(from.clone()).or_default().insert((to.clone(),key.clone()));
            }
            self.associations.insert(key,row);
    }

    // Independent full rebuild retained as reference and initial reopen.
    pub fn from_associations(rows: impl IntoIterator<Item=Association>) -> Result<Self, RouteError> {
        let mut associations = BTreeMap::<String, Association>::new();
        for row in rows {
            if !row.valid() { return Err(RouteError::InvalidAssociation); }
            let key = row.observation.request_ref.clone();
            if let Some(old) = associations.get(&key) {
                if old != &row { return Err(RouteError::ConflictingObservation); }
                continue;
            }
            associations.insert(key, row);
        }
        let mut adjacency = BTreeMap::<Node, BTreeSet<(Node,String)>>::new();
        for (key,row) in &associations {
            adjacency.entry(row.left.clone()).or_default().insert((row.right.clone(),key.clone()));
            adjacency.entry(row.right.clone()).or_default().insert((row.left.clone(),key.clone()));
        }
        let coordinate_index=adjacency.keys().map(|n|(n.coordinate(),n.clone())).collect();
        let mut event_index=BTreeMap::<(String,String),BTreeSet<Node>>::new();
        let mut malformed_event=false;
        for node in adjacency.keys().filter(|n|n.kind==NodeKind::Event){
            if let Some(pair)=event_pair(node){event_index.entry(pair).or_default().insert(node.clone());}
            else{malformed_event=true;}
        }
        Ok(Self { associations, adjacency, coordinate_index, event_index, malformed_event })
    }

    /// Bounded undirected *discovery* walk over exact incidences. Traversing
    /// backwards is not an inverse semantic relation. One deterministic
    /// shortest witness per root/target; all original incidences stay retained.
    fn paths(&self, root: &Node, max_hops: usize) -> BTreeMap<Node, Route> {
        let mut paths = BTreeMap::new();
        paths.insert(root.clone(), Route { nodes: vec![root.clone()], observation_refs: vec![] });
        let mut queue = VecDeque::from([root.clone()]);
        while let Some(node) = queue.pop_front() {
            let current = paths[&node].clone();
            if current.observation_refs.len() >= max_hops { continue; }
            for (next, edge) in self.adjacency.get(&node).into_iter().flatten() {
                if paths.contains_key(next) { continue; }
                let mut route = current.clone();
                route.nodes.push(next.clone());
                route.observation_refs.push(edge.clone());
                paths.insert(next.clone(), route);
                queue.push_back(next.clone());
            }
        }
        paths
    }

    /// Checks a route's exact original incidence inverse, including orientation
    /// and continuity. Does not license any relation composition as world truth.
    pub fn verify_route(&self, route: &Route, max_hops: usize) -> bool {
        if route.nodes.is_empty() || route.observation_refs.len() >= route.nodes.len()
            || route.observation_refs.len() != route.nodes.len()-1
            || route.observation_refs.len() > max_hops { return false; }
        route.nodes.iter().collect::<BTreeSet<_>>().len() == route.nodes.len()
            && route.nodes.windows(2).zip(&route.observation_refs).all(|(pair,key)| {
                self.associations.get(key).is_some_and(|edge|
                    (edge.left == pair[0] && edge.right == pair[1])
                    || (edge.right == pair[0] && edge.left == pair[1]))
            })
    }

    /// Independently bind the selected route back to the *live* residual;
    /// a structurally valid path for a different proposition is not a payment.
    pub fn verify_gap_route(&self, gap: &GapRoute, residual: &ProofResidual,
        target: &Node, max_hops: usize) -> bool
    {
        residual.status == ResidualStatus::Open
            && gap.residual_ref == residual.residual_ref
            && gap.proposition_ref == residual.proposition_ref
            && gap.producer_class_ref == residual.producer_class_ref
            && gap.jurisdiction_ref == residual.jurisdiction_ref
            && gap.authority_requirement_ref == residual.authority_requirement_ref
            && gap.route.nodes.first().is_some_and(|n|
                residual.dependency_refs.contains(&n.coordinate()))
            && gap.route.nodes.last() == Some(target)
            && target.is_target()
            && self.verify_route(&gap.route, max_hops)
    }

    /// One bounded routing wave. Page-acquisition depth k is a separate outer
    /// budget: ingest each newly acquired revision into the native PNF world,
    /// extend the association ledger, then replan against the live residuals.
    /// Breadth roots need not be gap anchors. Gap anchors must occur verbatim
    /// in the residual's dependency coordinates (Node::coordinate()).
    /// Already-read pages are not requested again, but remain traversable.
    pub fn plan(&self, breadth_roots: &[Node], residuals: &[ProofResidual],
        already_read: &BTreeSet<Node>, max_hops: usize) -> Result<RoutePlan, RouteError>
    {
        let selected=self.plan_selection(breadth_roots,residuals,already_read,max_hops)?;
        Ok(RoutePlan{targets:selected.targets,open_gaps_without_anchor:selected.open_gaps_without_anchor,
            anchored_gaps_without_target:selected.anchored_gaps_without_target,max_graph_hops:selected.max_graph_hops,
            original_associations:self.associations.values().cloned().collect()})
    }

    /// Selection-only view. Unlike plan(), this deliberately does not export
    /// the complete original ledger. Every returned route retains its exact
    /// observation references and is independently verifiable on this graph.
    pub fn plan_selection(&self, breadth_roots:&[Node], residuals:&[ProofResidual],
        already_read:&BTreeSet<Node>, max_hops:usize)->Result<RouteSelectionPlan,RouteError>{
        let mut targets = BTreeMap::<Node, TargetRoute>::new();
        let mut roots = breadth_roots.to_vec();
        roots.sort(); roots.dedup();
        for root in roots {
            if root.reference.trim().is_empty() { return Err(RouteError::InvalidAnchor); }
            for (node, route) in self.paths(&root, max_hops) {
                if !node.is_target() || already_read.contains(&node) { continue; }
                let target = targets.entry(node.clone()).or_insert_with(|| TargetRoute {
                    target: node, breadth: None, gaps: vec![],
                });
                if target.breadth.as_ref().map_or(true, |old|
                    (route.observation_refs.len(), &route.nodes, &route.observation_refs)
                    < (old.observation_refs.len(), &old.nodes, &old.observation_refs)) {
                    target.breadth = Some(route);
                }
            }
        }
        let mut residual_ids = BTreeSet::new();
        let mut missing = Vec::new();
        let mut empty = Vec::new();
        for residual in residuals {
            if !residual_ids.insert(&residual.residual_ref) { return Err(RouteError::DuplicateResidual); }
            if residual.status != ResidualStatus::Open { continue; }
            let anchors:BTreeSet<_>=residual.dependency_refs.iter()
                .filter_map(|coordinate|self.coordinate_index.get(coordinate).cloned()).collect();
            if anchors.is_empty() { missing.push(residual.residual_ref.clone()); continue; }
            let mut found = false;
            for anchor in anchors {
                for (node, route) in self.paths(&anchor, max_hops) {
                    if !node.is_target() || already_read.contains(&node) { continue; }
                    found = true;
                    let target = targets.entry(node.clone()).or_insert_with(|| TargetRoute {
                        target: node, breadth: None, gaps: vec![],
                    });
                    target.gaps.push(GapRoute {
                        residual_ref: residual.residual_ref.clone(),
                        proposition_ref: residual.proposition_ref.clone(),
                        producer_class_ref: residual.producer_class_ref.clone(),
                        jurisdiction_ref: residual.jurisdiction_ref.clone(),
                        authority_requirement_ref: residual.authority_requirement_ref.clone(),
                        route,
                    });
                }
            }
            if !found { empty.push(residual.residual_ref.clone()); }
        }
        let mut targets: Vec<_> = targets.into_values().collect();
        for target in &mut targets {
            target.gaps.sort_by(|a,b| a.residual_ref.cmp(&b.residual_ref)
                .then_with(|| a.route.nodes.cmp(&b.route.nodes))
                .then_with(|| a.route.observation_refs.cmp(&b.route.observation_refs)));
        }
        targets.sort_by(|a,b| b.distinct_gap_count().cmp(&a.distinct_gap_count())
            .then_with(|| a.target.cmp(&b.target)));
        missing.sort(); empty.sort();
        Ok(RouteSelectionPlan { targets, open_gaps_without_anchor: missing,
            anchored_gaps_without_target: empty, max_graph_hops: max_hops })
    }
}

/// Project exact original open-demand dependencies into native event coordinates.
/// Original residuals remain immutable; only the routing copy is extended.
/// A source-local relation ID is accepted only in an explicitly listed revision.
/// No closed obligation/payment pointer or similarity can manufacture an anchor.
fn registered_event_nodes(graph:&GapWorldGraph,d:&Value)->Result<BTreeSet<Node>,RouteError>{
    let bad=||RouteError::InvalidAnchor;
    let sources=d["source_revision_refs"].as_array().ok_or_else(bad)?;
    let deps=d["dependent_refs"].as_array().ok_or_else(bad)?;
    // Preserve original fail-closed malformed-event behaviour without
    // rescanning the world for every matching open demand.
    if graph.malformed_event{return Err(bad());}
    let mut matched=BTreeSet::new();
    for dep in deps.iter().filter_map(Value::as_str){
        if let Some(node)=graph.coordinate_index.get(dep).filter(|n|n.kind==NodeKind::Event){
            let (revision,_)=event_pair(node).ok_or_else(bad)?;
            if sources.contains(&json!(revision)){matched.insert(node.clone());}
        }
        // A bare relation ID only binds within one explicitly pinned
        // source. Index parsed pairs as well as exact coordinates to
        // retain historical noncanonical JSON spellings if present.
        if sources.len()==1{
            if let Some(source)=sources[0].as_str(){
                if let Some(nodes)=graph.event_index.get(&(source.to_owned(),dep.to_owned())){
                    matched.extend(nodes.iter().cloned());
                }
            }
        }
    }
    Ok(matched)
}

/// Live formal-registry projection. Unlike the historical route comparator,
/// a newly registered open demand does not need a matching archived residual.
/// Only original dependent event coordinates in a pinned source are admitted.
pub fn bind_live_formal_event_dependencies(graph:&GapWorldGraph,consumer:&str,formal:&Value)->Result<Value,RouteError>{
    let bad=||RouteError::InvalidAnchor;
    if formal["schema"]!="slr.source-report-observed-formal-frontier.v1"||
        formal["consumer_ref"]!=consumer||!formal["source_revision_ref"].is_null(){return Err(bad());}
    let open=formal["protected_open_obligation_refs"].as_array().ok_or_else(bad)?;
    let demands=formal["demands"].as_array().ok_or_else(bad)?;
    let mut bindings=Vec::new();let mut unbound=Vec::new();
    for d in demands{
        if !open.contains(&d["obligation_ref"]){continue;}
        if d["consumer_ref"]!=consumer||d["candidate_only"]!=true||
           ["demand_ref","residual_ref","proposition_ref"].iter().any(|k|d[*k].as_str().map_or(true,|s|s.trim().is_empty())){
            return Err(bad());}
        let matched=registered_event_nodes(graph,d)?;
        if matched.is_empty(){unbound.push(d["demand_ref"].clone());}
        for node in matched{
            let (revision,relation)=event_pair(&node).ok_or_else(bad)?;
            bindings.push(json!({"demand_ref":d["demand_ref"],"residual_ref":d["residual_ref"],
                "source_revision_ref":revision,"relation_ref":relation,"event_coordinate":node.coordinate()}));
        }
    }
    Ok(json!({"bindings":bindings,"unmatched_open_demands":unbound,
        "protected_open_obligation_refs":open,"live_registry_only":true,
        "candidate_only":true,"proof_payment_created":false}))
}

pub fn bind_original_event_dependencies(residuals:&[ProofResidual],graph:&GapWorldGraph,
    consumer:&str,formal:&Value)->Result<(Vec<ProofResidual>,Value),RouteError>{
    let bad=||RouteError::InvalidAnchor;
    if formal["schema"]!="slr.source-report-observed-formal-frontier.v1"||
        formal["consumer_ref"]!=consumer||!formal["source_revision_ref"].is_null(){
        return Err(bad());
    }
    let open=formal["protected_open_obligation_refs"].as_array().ok_or_else(bad)?;
    let demands=formal["demands"].as_array().ok_or_else(bad)?;
    let mut derived=residuals.to_vec();let mut bindings=Vec::new();let mut unbound=Vec::new();
    for d in demands{
        if !open.contains(&d["obligation_ref"]){continue;}
        if d["consumer_ref"]!=consumer||d["candidate_only"]!=true{return Err(bad());}
        let Some(r)=derived.iter_mut().find(|r|d["residual_ref"]==r.residual_ref&&d["proposition_ref"]==r.proposition_ref)
            else{unbound.push(d["demand_ref"].clone());continue;};
        if r.status!=ResidualStatus::Open{continue;}
        let matched=registered_event_nodes(graph,d)?;
        for node in matched{
            let (revision,relation)=event_pair(&node).ok_or_else(bad)?;
            let exact=node.coordinate();
            if !r.dependency_refs.contains(&exact){r.dependency_refs.push(exact.clone());}
            bindings.push(json!({"demand_ref":d["demand_ref"],"residual_ref":r.residual_ref,
                "source_revision_ref":revision,"relation_ref":relation,"event_coordinate":exact}));
        }
        r.dependency_refs.sort();r.dependency_refs.dedup();
    }
    Ok((derived,json!({"bindings":bindings,"unmatched_open_demands":unbound,
        "protected_open_obligation_refs":open,"candidate_only":true,"proof_payment_created":false})))
}

/// A finite live reading is supplied by the original proof consumer; neither
/// the router nor a provider is entitled to manufacture or remove readings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    pub reading_ref: String,
    pub answer_ref: String,
    pub candidate_observation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscriminatorCheck {
    pub separated_disagreement_pairs: Vec<(String,String)>,
    pub remaining_disagreement_pairs: Vec<(String,String)>,
    pub input_readings: usize,
    pub recorded_rows_constant: bool,
}

/// Exact finite counterexample accounting, as opposed to graph proximity.
/// Unknown measurements do not separate a pair. Empty input is not closure.
/// Even zero remaining pairs is conditional on complete live-fibre coverage
/// and checked outcomes; the original golden licence/referee still owns payment.
pub fn check_candidate_discriminator(readings: &[Reading]) -> Result<DiscriminatorCheck, RouteError> {
    let mut rows = readings.to_vec();
    rows.sort_by(|a,b| a.reading_ref.cmp(&b.reading_ref));
    if rows.is_empty() || rows.iter().any(|r| r.reading_ref.trim().is_empty()
        || r.answer_ref.trim().is_empty()
        || r.candidate_observation.as_ref().is_some_and(|s| s.trim().is_empty()))
        || rows.windows(2).any(|w| w[0].reading_ref == w[1].reading_ref) {
        return Err(RouteError::InvalidReading);
    }
    let mut separated = vec![];
    let mut remaining = vec![];
    for (i,a) in rows.iter().enumerate() {
        for b in &rows[i+1..] {
            if a.answer_ref == b.answer_ref { continue; }
            let pair = (a.reading_ref.clone(),b.reading_ref.clone());
            match (&a.candidate_observation,&b.candidate_observation) {
                (Some(x),Some(y)) if x != y => separated.push(pair),
                _ => remaining.push(pair),
            }
        }
    }
    Ok(DiscriminatorCheck { recorded_rows_constant: separated.is_empty() && remaining.is_empty(),
        separated_disagreement_pairs: separated, remaining_disagreement_pairs: remaining,
        input_readings: rows.len() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(kind:NodeKind, id:&str) -> Node { Node { kind, reference:id.into() } }
    fn edge(id:&str, left:Node, right:Node) -> Association {
        let observation = WorldObservation {
            request_ref:id.into(), object_ref:left.coordinate(), relation_ref:"fixture:incidence".into(),
            source_ref:"fixture".into(), source_revision_ref:"fixture:r1".into(),
            content_digest_ref:"sha256:fixture".into(), value_ref:right.coordinate(),
            retrieval_status:RetrievalStatus::Retrieved, freshness_status:FreshnessStatus::Unknown,
            provenance_class:ProvenanceClass::RevisionPinnedFixture, backend:GetterBackend::SlrNative,
            candidate_only:true, creates_semantic_authority:false, claim_truth_promoted:false,
        };
        Association {left,right,observation,original:json!({"fixture":id})}
    }
    #[test]
    fn original_open_demand_binds_only_exact_source_event(){
        let event=Node::event("rev:1","relation:9");
        let foreign=Node::event("rev:2","relation:9");
        let mention=node(NodeKind::Mention,"m");
        let graph=GapWorldGraph::from_associations([edge("a",event.clone(),mention.clone()),
            edge("b",foreign.clone(),mention)]).unwrap();
        let mut r=gap("r",&event);r.dependency_refs.clear();
        let demand=json!({"schema":"slr.source-report-observed-formal-frontier.v1","consumer_ref":"c",
            "source_revision_ref":null,"protected_open_obligation_refs":["o"],
            "demands":[{"demand_ref":"d","obligation_ref":"o","consumer_ref":"c","candidate_only":true,
                "residual_ref":r.residual_ref,"proposition_ref":r.proposition_ref,
                "source_revision_refs":["rev:1"],"dependent_refs":["relation:9"]}]});
        let (rows,audit)=bind_original_event_dependencies(&[r.clone()],&graph,"c",&demand).unwrap();
        assert_eq!(rows[0].dependency_refs,vec![event.coordinate()]);
        assert!(r.dependency_refs.is_empty());
        assert_eq!(audit["bindings"].as_array().unwrap().len(),1);
        let mut multi=demand.clone();multi["demands"][0]["source_revision_refs"]=json!(["rev:1","rev:2"]);
        assert!(bind_original_event_dependencies(&[r.clone()],&graph,"c",&multi).unwrap().0[0].dependency_refs.is_empty());
        let mut wrong=demand;wrong["demands"][0]["proposition_ref"]=json!("foreign");
        assert!(bind_original_event_dependencies(&[r],&graph,"c",&wrong).unwrap().0[0].dependency_refs.is_empty());
    }
    #[test]
    fn indexed_event_binding_keeps_exact_and_singleton_raw_legacy_coordinates(){
        let a=Node::event("rev","x");
        let legacy=Node{kind:NodeKind::Event,reference:r#"[ "rev", "x" ]"#.into()};
        let foreign=Node::event("other","x");
        let m=node(NodeKind::Mention,"m");
        let mut graph=GapWorldGraph::from_associations([edge("a",a.clone(),m.clone())]).unwrap();
        graph.append_checked([edge("legacy",legacy.clone(),m.clone()),edge("foreign",foreign,m.clone())]).unwrap();
        let mut r=gap("g",&a);r.dependency_refs.clear();
        let mut formal=json!({"schema":"slr.source-report-observed-formal-frontier.v1","consumer_ref":"c",
            "source_revision_ref":null,"protected_open_obligation_refs":["o"],
            "demands":[{"demand_ref":"d","obligation_ref":"o","consumer_ref":"c","candidate_only":true,
                "residual_ref":r.residual_ref,"proposition_ref":r.proposition_ref,
                "source_revision_refs":["rev"],"dependent_refs":["x",a.coordinate()]}]});
        let (rows,audit)=bind_original_event_dependencies(&[r.clone()],&graph,"c",&formal).unwrap();
        let mut expected=vec![a.coordinate(),legacy.coordinate()];expected.sort();
        assert_eq!(rows[0].dependency_refs,expected);
        assert_eq!(audit["bindings"].as_array().unwrap().len(),2);
        formal["demands"][0]["source_revision_refs"]=json!(["rev","other"]);
        assert_eq!(bind_original_event_dependencies(&[r.clone()],&graph,"c",&formal).unwrap().0[0].dependency_refs,vec![a.coordinate()]);
        graph.append_checked([edge("bad",node(NodeKind::Event,"bad-json"),m)]).unwrap();
        assert_eq!(bind_original_event_dependencies(&[r],&graph,"c",&formal),Err(RouteError::InvalidAnchor));
    }
    fn gap(id:&str, anchor:&Node) -> ProofResidual {
        ProofResidual { residual_ref:id.into(), proposition_ref:format!("prop:{id}"),
            producer_class_ref:"producer:source".into(), jurisdiction_ref:None,
            authority_requirement_ref:None, salience:1, dependency_refs:vec![anchor.coordinate()],
            status:ResidualStatus::Open }
    }

    #[test]
    fn bush_gap_routes_to_rice_and_powell_then_second_hop_sources() {
        // Synthetic regression only, not assertions about an actual historical event.
        let event=Node::event("bush:r1","gap-event");
        let rice=node(NodeKind::Entity,"rice"); let powell=node(NodeKind::Entity,"powell");
        let rp=node(NodeKind::Article,"rice-page"); let pp=node(NodeKind::Article,"powell-page");
        let other=node(NodeKind::Article,"unrelated-page");
        let root=node(NodeKind::Article,"bush-page");
        let graph=GapWorldGraph::from_associations([
            edge("1",root.clone(),event.clone()), edge("2",event.clone(),rice.clone()),
            edge("3",powell.clone(),event.clone()), edge("4",rice,rp.clone()),
            edge("5",powell,pp.clone()), edge("6",root.clone(),other.clone()),
        ]).unwrap();
        let read=BTreeSet::from([root.clone()]);
        let plan=graph.plan(&[root.clone()],&[gap("g",&event)],&read,2).unwrap();
        for page in [rp.clone(),pp.clone()] {
            let target=plan.targets.iter().find(|t| t.target==page).unwrap();
            assert_eq!(target.distinct_gap_count(),1);
            assert!(graph.verify_route(&target.gaps[0].route,2));
            assert_eq!(target.gaps[0].proposition_ref,"prop:g");
        }
        let shallow=graph.plan(&[],&[gap("g",&event)],&read,1).unwrap();
        assert!(!shallow.targets.iter().any(|t|t.target==rp || t.target==pp));
        assert!(plan.targets.iter().any(|t| t.target==other && t.gaps.is_empty()));
        assert!(!plan.creates_semantic_payment());
        assert_eq!(plan.original_associations.len(),6);
    }

    #[test]
    fn shared_sources_retain_all_gap_bindings_and_skip_read_pages() {
        let a=Node::event("a:r1","x"); let b=Node::event("b:r1","x");
        let p=node(NodeKind::Article,"shared");
        let graph=GapWorldGraph::from_associations([edge("a",a.clone(),p.clone()),edge("b",b.clone(),p.clone())]).unwrap();
        let residuals=[gap("a",&a),gap("b",&b)];
        let plan=graph.plan(&[],&residuals,&BTreeSet::new(),1).unwrap();
        assert_eq!(plan.targets[0].distinct_gap_count(),2);
        assert_eq!(graph.plan(&[],&residuals,&BTreeSet::from([p]),1).unwrap().anchored_gaps_without_target,vec!["a","b"]);
        let mut forged=plan.targets[0].gaps[0].route.clone();
        forged.observation_refs[0]="b".into();
        assert!(!graph.verify_route(&forged,1));
        let mut wrong=plan.targets[0].gaps[0].clone();
        assert!(graph.verify_gap_route(&wrong,&residuals[0],&plan.targets[0].target,1));
        wrong.proposition_ref="prop:other".into();
        assert!(!graph.verify_gap_route(&wrong,&residuals[0],&plan.targets[0].target,1));
    }

    #[test]
    fn closed_unbound_and_non_candidate_inputs_fail_closed() {
        let a=Node::event("a:r1","x"); let p=node(NodeKind::Article,"p");
        let mut invalid=edge("a",a.clone(),p.clone()); invalid.observation.claim_truth_promoted=true;
        assert!(GapWorldGraph::from_associations([invalid]).is_err());
        let graph=GapWorldGraph::from_associations([edge("a",a.clone(),p)]).unwrap();
        let mut closed=gap("closed",&a); closed.status=ResidualStatus::SatisfiedCandidate;
        let unbound=gap("unbound",&Node::event("other:r1","x"));
        let plan=graph.plan(&[],&[closed,unbound],&BTreeSet::new(),4).unwrap();
        assert!(plan.targets.is_empty());
        assert_eq!(plan.open_gaps_without_anchor,vec!["unbound"]);
    }

    #[test]
    fn checked_append_is_atomic_and_matches_independent_rebuild(){
        let a=Node::event("r","x");let b=node(NodeKind::Mention,"b");
        let c=node(NodeKind::Article,"c");let d=node(NodeKind::Article,"d");
        let initial=edge("a",a.clone(),b.clone());
        let additions=[edge("b",b.clone(),c.clone()),edge("c",a.clone(),d.clone()),
            edge("d",d.clone(),c.clone()),edge("e",b.clone(),c.clone())];
        for mask in 0..(1usize<<additions.len()){
            let chosen=additions.iter().enumerate().filter(|(i,_)|mask&(1<<i)!=0)
                .map(|(_,e)|e.clone()).collect::<Vec<_>>();
            let expected=GapWorldGraph::from_associations(std::iter::once(initial.clone()).chain(chosen.clone())).unwrap();
            let mut actual=GapWorldGraph::from_associations([initial.clone()]).unwrap();
            assert_eq!(actual.append_checked(chosen.iter().rev().cloned()).unwrap(),chosen.len());
            assert_eq!(actual.append_checked(chosen).unwrap(),0);
            assert_eq!(actual.associations,expected.associations);
            assert_eq!(actual.adjacency,expected.adjacency);
            assert_eq!(actual.coordinate_index,expected.coordinate_index);
            assert_eq!(actual.event_index,expected.event_index);
            assert_eq!(actual.malformed_event,expected.malformed_event);
            for hops in 0..5{
                let residuals=[gap("g",&a)];let read=BTreeSet::new();
                let full=expected.plan(&[],&residuals,&read,hops).unwrap();
                let selection=actual.plan_selection(&[],&residuals,&read,hops).unwrap();
                assert_eq!(selection.targets,full.targets);
                assert_eq!(selection.open_gaps_without_anchor,full.open_gaps_without_anchor);
                assert_eq!(selection.anchored_gaps_without_target,full.anchored_gaps_without_target);
                assert_eq!(selection.max_graph_hops,full.max_graph_hops);
                assert_eq!(actual.plan(&[],&residuals,&read,hops).unwrap(),full);
            }
            let before=actual.plan(&[],&[gap("g",&a)],&BTreeSet::new(),3).unwrap();
            let good=edge("new",a.clone(),c.clone());
            let conflict=edge("a",a.clone(),d.clone());
            assert_eq!(actual.append_checked([good.clone(),conflict]),Err(RouteError::ConflictingObservation));
            assert_eq!(actual.append_checked([good.clone(),edge("new",b.clone(),d.clone())]),Err(RouteError::ConflictingObservation));
            let mut invalid=edge("invalid",a.clone(),d.clone());invalid.original=Value::Null;
            assert_eq!(actual.append_checked([good,invalid]),Err(RouteError::InvalidAssociation));
            assert_eq!(actual.plan(&[],&[gap("g",&a)],&BTreeSet::new(),3).unwrap(),before);
        }
    }

    #[test]
    fn discriminator_does_not_close_whole_fibre_from_one_separated_pair() {
        let r=|id:&str,answer:&str,obs:Option<&str>| Reading {
            reading_ref:id.into(),answer_ref:answer.into(),candidate_observation:obs.map(str::to_owned),
        };
        let c=check_candidate_discriminator(&[r("a","yes",Some("1")),r("b","no",Some("2")),r("c","no",None)]).unwrap();
        assert_eq!(c.separated_disagreement_pairs.len(),1);
        assert_eq!(c.remaining_disagreement_pairs.len(),1);
        assert!(!c.recorded_rows_constant);
        assert!(check_candidate_discriminator(&[]).is_err());
    }
}
