//! Candidate-only Karp signed cut, adapted from the golden Agda owners
//! Karp21FiniteWeightedMaxCutVerifierExact, Karp21SignedLaplacianCutExact,
//! Karp21SSPTernaryMaskedCutExact. Original weighted MAX CUT: Karp (1972).
//! This is a bounded finite solver, not a polynomial optimality claim.
//! Source edge direction and identity remain intact; this consumer evaluates
//! their undirected crossing contribution. No semantic or dispatch authority.
use std::collections::BTreeSet;

pub const MAX_VERTICES: usize = 64;
pub const MAX_EDGES: usize = 4096;
pub const MAX_NODES: u64 = 65_536;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceEdge {
    pub source_ref: String,
    pub from: usize,
    pub to: usize,
    pub weight: i64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Graph {
    revision: String,
    vertices: Vec<String>,
    edges: Vec<SourceEdge>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MaskEnergy {
    pub induced: i128,
    pub bleed: i128,
    pub total: i128,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CutReceipt {
    pub revision: String,
    pub labels: Vec<bool>,
    pub score: i128,
    pub upper_bound: i128,
    pub visited_nodes: u64,
    pub optimal: bool,
}
impl Graph {
    pub fn new(revision: String, vertices: Vec<String>, edges: Vec<SourceEdge>) -> Result<Self, &'static str> {
        if revision.trim().is_empty() || vertices.len() > MAX_VERTICES || edges.len() > MAX_EDGES {
            return Err("missing revision or graph capacity exceeded");
        }
        let mut vertex_refs = BTreeSet::new();
        for v in &vertices {
            if v.trim().is_empty() || !vertex_refs.insert(v.as_str()) {
                return Err("empty or duplicate vertex reference");
            }
        }
        let mut edge_refs = BTreeSet::new();
        for e in &edges {
            if e.source_ref.trim().is_empty() || !edge_refs.insert(e.source_ref.as_str()) {
                return Err("empty or duplicate edge source reference");
            }
            if e.from >= vertices.len() || e.to >= vertices.len() || e.from == e.to {
                return Err("invalid edge endpoints");
            }
        }
        // Distinct source edges may share endpoints: retain their multiplicity,
        // including opposing signs. Never silently deduplicate by endpoint.
        Ok(Self { revision, vertices, edges })
    }
    pub fn revision(&self) -> &str { &self.revision }
    pub fn vertices(&self) -> &[String] { &self.vertices }
    pub fn edges(&self) -> &[SourceEdge] { &self.edges }
    pub fn score(&self, labels: &[bool]) -> Result<i128, &'static str> {
        if labels.len() != self.vertices.len() { return Err("wrong label count"); }
        Ok(self.edges.iter().filter(|e| labels[e.from] != labels[e.to])
            .map(|e| i128::from(e.weight)).sum())
    }
    pub fn verifies_threshold(&self, labels: &[bool], threshold: i128) -> Result<bool, &'static str> {
        if threshold <= 0 { return Err("Karp decision threshold must be positive"); }
        Ok(self.score(labels)? >= threshold)
    }
    pub fn mask_energy(&self, labels: &[i8]) -> Result<MaskEnergy, &'static str> {
        if labels.len() != self.vertices.len() || labels.iter().any(|x| !matches!(*x, -1 | 0 | 1)) {
            return Err("invalid ternary labels");
        }
        let mut induced = 0i128;
        let mut bleed = 0i128;
        for e in &self.edges {
            let a = i128::from(labels[e.from]);
            let b = i128::from(labels[e.to]);
            let energy = i128::from(e.weight) * (a-b) * (a-b);
            if a != 0 && b != 0 { induced += energy; } else { bleed += energy; }
        }
        Ok(MaskEnergy { induced, bleed, total: induced + bleed })
    }
    /// Exact local coordinate delta, retaining signed edges and source identity.
    /// Returns score(after flip)-score(before); independent of other components.
    pub fn flip_delta(&self, labels: &[bool], vertex: usize) -> Result<i128, &'static str> {
        if labels.len() != self.vertices.len() || vertex >= labels.len() {
            return Err("invalid flip coordinate");
        }
        Ok(self.edges.iter().filter(|e| e.from == vertex || e.to == vertex)
            .map(|e| if labels[e.from] == labels[e.to] { i128::from(e.weight) }
                 else { -i128::from(e.weight) }).sum())
    }
    /// Upper envelope over completions of a fixed prefix. Each unsettled edge
    /// can contribute at most max(0,w), regardless of its correlations.
    fn prefix_upper(&self, labels: &[bool], fixed: usize) -> i128 {
        self.edges.iter().map(|e| {
            let w = i128::from(e.weight);
            if e.from < fixed && e.to < fixed {
                if labels[e.from] != labels[e.to] { w } else { 0 }
            } else { w.max(0) }
        }).sum()
    }
    /// Deterministic bounded branch-and-bound. All-false is a feasible score 0.
    /// Global flip symmetry allows fixing vertex 0 false for nonempty graphs.
    /// When budget runs out, retain an upper bound for every skipped subtree.
    pub fn solve(&self, node_budget: u64) -> Result<CutReceipt, &'static str> {
        if node_budget == 0 || node_budget > MAX_NODES { return Err("invalid node budget"); }
        let n = self.vertices.len();
        let mut state = Search {
            labels: vec![false; n], best: vec![false; n], score: 0,
            nodes: 0, budget: node_budget, skipped_upper: 0,
        };
        state.visit(self, if n == 0 { 0 } else { 1 });
        let upper_bound = state.score.max(state.skipped_upper);
        debug_assert_eq!(self.score(&state.best), Ok(state.score));
        Ok(CutReceipt { revision: self.revision.clone(), labels: state.best,
            score: state.score, upper_bound, visited_nodes: state.nodes,
            optimal: upper_bound == state.score })
    }
}
struct Search {
    labels: Vec<bool>,
    best: Vec<bool>,
    score: i128,
    nodes: u64,
    budget: u64,
    skipped_upper: i128,
}
impl Search {
    fn visit(&mut self, graph: &Graph, fixed: usize) {
        let upper = graph.prefix_upper(&self.labels, fixed);
        if upper <= self.score { return; }
        if self.nodes >= self.budget {
            self.skipped_upper = self.skipped_upper.max(upper);
            return;
        }
        self.nodes += 1;
        if fixed == self.labels.len() {
            self.score = upper;
            self.best.clone_from(&self.labels);
            return;
        }
        self.labels[fixed] = false;
        self.visit(graph, fixed + 1);
        self.labels[fixed] = true;
        self.visit(graph, fixed + 1);
        self.labels[fixed] = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn graph(n: usize, es: &[(usize, usize, i64)]) -> Graph {
        Graph::new("fixture:rev1".into(), (0..n).map(|i| format!("v{i}")).collect(),
            es.iter().enumerate().map(|(i,&(from,to,weight))| SourceEdge {
                source_ref: format!("e{i}"), from,to,weight
            }).collect()).unwrap()
    }
    fn oracle(g: &Graph) -> i128 {
        (0..(1u64 << g.vertices().len())).map(|mask| {
            g.edges().iter().map(|e| {
                let a = (mask >> e.from) & 1;
                let b = (mask >> e.to) & 1;
                i128::from(e.weight) * i128::from(a ^ b)
            }).sum::<i128>()
        }).max().unwrap()
    }
    #[test]
    fn canonical_pnf_and_zero_bleed() {
        let g = graph(3, &[(0,1,1),(1,2,3),(2,0,-9)]);
        let r = g.solve(MAX_NODES).unwrap();
        assert_eq!((r.score,r.upper_bound,r.optimal),(4,4,true));
        assert_eq!(g.score(&r.labels), Ok(4));
        assert_eq!(g.mask_energy(&[1,-1,1]).unwrap().total,16);
        let m = g.mask_energy(&[1,0,1]).unwrap();
        assert_eq!((m.induced,m.bleed,m.total),(0,4,4));
        assert_eq!(g.mask_energy(&[1,1,0]).unwrap().bleed,-6);
        assert_eq!(g.verifies_threshold(&r.labels,4),Ok(true));
        assert_eq!(g.verifies_threshold(&r.labels,5),Ok(false));
        assert!(g.verifies_threshold(&r.labels,0).is_err());
    }
    #[test]
    fn all_negative_and_odd_cycle() {
        let n = graph(2,&[(0,1,-9)]).solve(1).unwrap();
        assert_eq!((n.score,n.upper_bound,n.optimal),(0,0,true));
        let g = graph(3,&[(0,1,1),(1,2,1),(0,2,1)]);
        let r = g.solve(MAX_NODES).unwrap();
        assert_eq!((r.score,r.upper_bound,r.optimal),(2,2,true));
        let r = g.solve(1).unwrap();
        assert!(r.score <= 2 && 2 <= r.upper_bound && !r.optimal);
    }
    #[test]
    fn exhaustive_signed_k4_with_bounded_receipts_and_flip() {
        let pairs = [(0,1),(0,2),(0,3),(1,2),(1,3),(2,3)];
        for mut code in 0..729 {
            let es: Vec<_> = pairs.iter().map(|&(u,v)| {
                let w = (code % 3) as i64 - 1; code /= 3; (u,v,w)
            }).collect();
            let g = graph(4,&es);
            let opt = oracle(&g);
            for budget in [1,2,4,16,MAX_NODES] {
                let r = g.solve(budget).unwrap();
                assert_eq!(g.score(&r.labels),Ok(r.score));
                assert!(r.score <= opt && opt <= r.upper_bound);
                assert!(r.visited_nodes <= budget);
                if r.optimal { assert_eq!(r.score,opt); }
                if budget == MAX_NODES { assert!(r.optimal); }
                let trits: Vec<_> = r.labels.iter().map(|&b| if b {1} else {-1}).collect();
                assert_eq!(g.mask_energy(&trits).unwrap().total,4*r.score);
                for v in 0..4 {
                    let mut changed=r.labels.clone(); changed[v]=!changed[v];
                    assert_eq!(g.flip_delta(&r.labels,v).unwrap(),g.score(&changed).unwrap()-r.score);
                }
            }
        }
    }
    #[test]
    fn source_multiplicity_and_validation() {
        let g=graph(2,&[(0,1,i64::MAX),(1,0,i64::MIN)]);
        assert_eq!(g.score(&[false,true]),Ok(-1));
        assert_eq!(g.solve(1).unwrap().score,0);
        let mut es=g.edges().to_vec(); es[1].source_ref=es[0].source_ref.clone();
        assert!(Graph::new("r".into(),g.vertices().to_vec(),es).is_err());
        assert!(g.score(&[true]).is_err());
        assert!(g.mask_energy(&[2,0]).is_err());
        assert!(g.solve(0).is_err());
    }
}
