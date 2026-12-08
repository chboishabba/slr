//! Shared finite-horizon adversarial / constraint reasoning kernel.
//! All intervals refer to the declared evaluator and horizon, not true game value.
pub mod chess_adapter;
pub mod chess_geometry;
pub mod chess_proof;
pub mod mate_reach;
pub mod dead_board;
pub mod uci;
pub mod sudoku;
pub mod frontier;
pub mod dag;
pub mod resources;
pub mod resource_graph;
pub mod history;
mod counts;
pub mod frame;
pub mod memo;
pub mod view;
pub mod attack;
pub mod runtime;
pub mod render_stage;
pub mod render_tiles;
pub mod go;
pub mod go_runtime;
pub mod go_spectral;
pub mod go_protocol;
pub mod go_proof;
pub mod go_oracle;

pub const LIMIT: i32 = 1_000_000;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interval { lo: i32, hi: i32 }
impl Interval {
    pub const BINARY: Self = Self {lo:0,hi:1};
    pub const UNKNOWN: Self = Self { lo: -LIMIT, hi: LIMIT };
    pub fn unknown(limit:i32)->Self {
        assert!((1..=LIMIT).contains(&limit)); Self{lo:-limit,hi:limit}
    }
    pub fn exact(v: i32) -> Self {
        assert!((-LIMIT..=LIMIT).contains(&v), "score outside declared range");
        Self { lo: v, hi: v }
    }
    pub fn lower(self) -> i32 { self.lo }
    pub fn upper(self) -> i32 { self.hi }
    pub fn is_exact(self) -> bool { self.lo == self.hi }
    fn join(self, b: Self, max: bool) -> Self {
        if max { Self {lo:self.lo.max(b.lo),hi:self.hi.max(b.hi)} }
        else { Self {lo:self.lo.min(b.lo),hi:self.hi.min(b.hi)} }
    }
}
/// Contract: children exhaust the alternatives (unless terminal), and all
/// scores lie within LIMIT. Max/min are in a single fixed payoff perspective.
pub trait Game: Sized {
    type Move: Clone;
    // Uniform score bound over every descendant of this game instance.
    fn score_limit(&self)->i32 { LIMIT }
    /// Uniform admissible value range over every descendant of the query.
    fn score_range(&self)->Interval{Interval::unknown(self.score_limit())}
    fn maximizing(&self) -> bool;
    fn terminal(&self) -> Option<i32>;
    fn evaluate(&self) -> i32;
    fn moves(&self) -> Vec<Self::Move>;
    fn successor(&self, m: &Self::Move) -> Self;
}
#[derive(Default, Debug)]
pub struct Meter { pub visited: u64, pub generated: u64, pub deferred: u64 }
fn visit<G: Game>(s: &G, depth: u16, budget: u64, meter: &mut Meter) -> Interval {
    if meter.visited >= budget {
        meter.deferred += 1;
        return s.score_range();
    }
    meter.visited += 1;
    if let Some(v) = s.terminal() { assert!((-s.score_limit()..=s.score_limit()).contains(&v)); return Interval::exact(v); }
    if depth == 0 { let v=s.evaluate(); assert!((-s.score_limit()..=s.score_limit()).contains(&v)); return Interval::exact(v); }
    let moves = s.moves();
    meter.generated += moves.len() as u64;
    let mut out = None::<Interval>;
    for m in moves {
        let b = if meter.visited >= budget {
            meter.deferred += 1; s.score_range()
        } else { visit(&s.successor(&m), depth-1, budget, meter) };
        out = Some(match out { Some(a) => a.join(b,s.maximizing()), None => b });
    }
    out.expect("nonterminal game state requires alternatives")
}
pub struct Report<M> {
    pub bounds: Interval,
    pub alternatives: Vec<(M,Interval)>,
    /// A best action at this horizon (ties permitted); absent if not certified.
    pub certified: Option<usize>,
    pub meter: Meter,
}
pub fn analyze<G: Game>(s: &G, depth: u16, budget: u64) -> Report<G::Move> {
    let mut meter = Meter::default();
    let mut alternatives = Vec::new();
    if budget == 0 || depth == 0 || s.terminal().is_some() {
        let bounds = visit(s,depth,budget,&mut meter);
        return Report { bounds, alternatives, certified:None, meter };
    }
    meter.visited = 1;
    let moves = s.moves();
    meter.generated = moves.len() as u64;
    for m in moves {
        let b = if meter.visited >= budget {
            meter.deferred += 1; s.score_range()
        } else { visit(&s.successor(&m),depth-1,budget,&mut meter) };
        alternatives.push((m,b));
    }
    let max = s.maximizing();
    let bounds = alternatives.iter().map(|(_,b)|*b)
        .reduce(|a,b|a.join(b,max)).expect("nonterminal state without moves");
    let certified = alternatives.iter().enumerate().position(|(i,(_,a))|
        alternatives.iter().enumerate().all(|(j,(_,b))| i==j ||
            if max {a.lo>=b.hi} else {a.hi<=b.lo}));
    Report { bounds, alternatives, certified, meter }
}

/// A producer declares the COMPLETE query dependency set. The receiver
/// independently compares exact coordinate values, never trusting a dirty mask.
/// Cache identity includes query/evaluator/ruleset version via Q.
pub struct Observation<Q,T,A> { query:Q, deps:Vec<(usize,T)>, answer:A, width:usize }
impl<Q:Eq,T:Clone+Eq,A> Observation<Q,T,A> {
    pub fn record(query:Q,state:&[T],indices:&[usize],answer:A)->Option<Self>{
        let mut ids=indices.to_vec(); ids.sort_unstable(); ids.dedup();
        let deps=ids.into_iter().map(|i|state.get(i).cloned().map(|v|(i,v)))
            .collect::<Option<Vec<_>>>()?;
        Some(Self{query,deps,answer,width:state.len()})
    }
    pub fn retain(&self, query:&Q,state:&[T])->Option<&A>{
        if &self.query!=query || state.len()!=self.width {return None;}
        self.deps.iter().all(|(i,v)|state.get(*i)==Some(v)).then_some(&self.answer)
    }
}
/// dashiRTX binary spatial refinement: exact nonperiodic 8x8 block mask.
/// Coordinates use a1=0, h8=63. Spatial mask is NOT a proof of dependency adequacy.
pub fn quadrant_mask(x:u8,y:u8,size:u8)->Option<u64>{
    if !matches!(size,1|2|4|8) || x%size!=0 || y%size!=0 ||
       x>8-size || y>8-size {return None;}
    let mut mask=0;
    for r in y..y+size {for c in x..x+size {mask|=1u64<<(8*r+c);}}
    Some(mask)
}
pub fn changed_mask<T:Eq>(a:&[T;64],b:&[T;64])->u64 {
    (0..64).fold(0,|m,i|if a[i]!=b[i]{m|(1u64<<i)}else{m})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Clone)] struct Tree { max:bool, v:Option<i32>, children:Vec<Tree> }
    impl Game for Tree {
        type Move=usize;
        fn maximizing(&self)->bool{self.max}
        fn terminal(&self)->Option<i32>{self.v}
        fn evaluate(&self)->i32{0}
        fn moves(&self)->Vec<usize>{(0..self.children.len()).collect()}
        fn successor(&self,m:&usize)->Self{self.children[*m].clone()}
    }
    fn leaf(v:i32)->Tree{Tree{max:true,v:Some(v),children:vec![]}}
    fn node(max:bool,children:Vec<Tree>)->Tree{Tree{max,v:None,children}}
    #[test] fn all_budgets_preserve_exact_value(){
        for a in -2..=2 {for b in -2..=2 {for c in -2..=2 {for d in -2..=2 {
            let t=node(true,vec![node(false,vec![leaf(a),leaf(b)]),node(false,vec![leaf(c),leaf(d)])]);
            let v=a.min(b).max(c.min(d));
            for budget in 0..=7 {
                let r=analyze(&t,2,budget);
                assert!(r.bounds.lo<=v && v<=r.bounds.hi);
                assert!(r.meter.visited<=budget);
                if let Some(i)=r.certified {assert_eq!([a.min(b),c.min(d)][i],v);}
                if budget==7 {assert_eq!(r.bounds,Interval::exact(v)); assert!(r.certified.is_some());}
            }
        }}}}
    }
    #[test] fn omitted_dependency_countercontrol(){
        let old=[3,7,1]; let new=[3,7,0];
        let full=Observation::record("castle",&old,&[0,2],true).unwrap();
        assert_eq!(full.retain(&"castle",&new),None);
        assert_eq!(full.retain(&"castle",&[3,9,1]),Some(&true));
        assert_eq!(full.retain(&"other",&old),None);
        let bad=Observation::record("castle",&old,&[0],true).unwrap();
        assert_eq!(bad.retain(&"castle",&new),Some(&true)); // receiver can't prove producer adequacy
        assert!(Observation::record("x",&old,&[3],0).is_none());
    }
    #[test] fn quad_partition(){
        for size in [2u8,4,8] {
            for y in (0..8).step_by(size as usize) {for x in (0..8).step_by(size as usize) {
                let h=size/2;
                let children=[(x,y),(x+h,y),(x,y+h),(x+h,y+h)];
                let mut union=0;
                for (cx,cy) in children {let m=quadrant_mask(cx,cy,h).unwrap();assert_eq!(m&union,0);union|=m;}
                assert_eq!(union,quadrant_mask(x,y,size).unwrap());
            }}
        }
        assert_eq!(quadrant_mask(0,0,8),Some(u64::MAX));
        assert_eq!(quadrant_mask(7,7,1),Some(1u64<<63));
        let a=[0;64];let mut b=a;b[63]=1;b[0]=1;
        assert_eq!(changed_mask(&a,&b),1|(1u64<<63));
    }
}
