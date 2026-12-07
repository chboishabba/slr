//! Persistent, action-oriented, horizon-indexed acquisition DAG.
//! Unlike value-only symmetry memoization, keys must preserve action labels.
//! Parent propagation uses a decreasing horizon on every edge (acyclic).
use crate::{Game,Interval,history::{HistoryChess,SearchKey},sudoku::Sudoku,go::{Go,GoKey}};
use std::{collections::{HashMap,VecDeque},hash::Hash};
pub trait DagGame:Game{
    type Key:Eq+Hash;
    fn action_key(&self)->Self::Key;
}
impl DagGame for HistoryChess{
    type Key=SearchKey;
    fn action_key(&self)->Self::Key{self.search_key()}
}
impl DagGame for Sudoku{
    type Key=[u8;81];
    fn action_key(&self)->Self::Key{*self.cells()}
}
impl DagGame for Go{
    type Key=GoKey;
    fn action_key(&self)->Self::Key{self.oriented_key()}
}
type Id=usize;
struct Node<G:DagGame>{
    state:G, depth:u16, bounds:Interval, parents:Vec<Id>,
    children:Option<Vec<(G::Move,Id)>>,
}
#[derive(Default,Debug)]
pub struct DagMeter{
    pub expansions:u64,pub generated:u64,pub intern_probes:u64,pub reused:u64,
    pub selection_edges:u64,pub propagation_edges:u64,pub recomputed:u64,
}
pub struct Dag<G:DagGame>{
    nodes:Vec<Node<G>>,index:HashMap<(G::Key,u16),Id>,root:Id,meter:DagMeter,
}
impl<G:DagGame> Dag<G>{
    pub fn new(state:G,depth:u16)->Self{
        let mut d=Self{nodes:vec![],index:HashMap::new(),root:0,meter:DagMeter::default()};
        d.root=d.intern(state,depth);d
    }
    fn intern(&mut self,state:G,depth:u16)->Id{
        self.meter.intern_probes+=1;
        let key=(state.action_key(),depth);
        if let Some(&id)=self.index.get(&key){
            self.meter.reused+=1;return id;
        }
        let id=self.nodes.len();let bounds=Interval::unknown(state.score_limit());
        self.nodes.push(Node{state,depth,bounds,parents:vec![],children:None});
        self.index.insert(key,id);id
    }
    /// Same-horizon acquisition is reused; a different horizon is a new query.
    /// The arena retains all acquired nodes; memory reclamation is a later gate.
    pub fn reroot(&mut self,state:G,depth:u16){self.root=self.intern(state,depth);}
    pub fn bounds(&self)->Interval{self.nodes[self.root].bounds}
    pub fn meter(&self)->&DagMeter{&self.meter}
    pub fn resident_nodes(&self)->usize{self.nodes.len()}
    pub fn alternatives(&self)->Vec<(&G::Move,Interval)>{
        self.nodes[self.root].children.as_ref().map(|edges|edges.iter()
            .map(|(m,id)|(m,self.nodes[*id].bounds)).collect()).unwrap_or_default()
    }
    pub fn certified(&self)->Option<&G::Move>{
        let max=self.nodes[self.root].state.maximizing();
        let edges=self.alternatives();
        edges.iter().enumerate().find(|(i,(_,a))|edges.iter().enumerate()
            .all(|(j,(_,b))|*i==j || if max{a.lower()>=b.upper()}else{a.upper()<=b.lower()}))
            .map(|(_, (m,_))|*m)
    }
    /// An acquired horizon/terminal representative, not a chronological replay.
    pub fn certified_leaf(&self)->Option<&G>{
        let mut id=self.root;
        loop{
            let n=&self.nodes[id];if !n.bounds.is_exact(){return None;}
            let Some(edges)=&n.children else{return Some(&n.state);};
            let max=n.state.maximizing();
            let (_,(_,c))=edges.iter().enumerate().find(|(i,(_,a))|{
                let v=self.nodes[*a].bounds;
                v.is_exact() && edges.iter().enumerate().all(|(j,(_,b))|{
                    let w=self.nodes[*b].bounds;*i==j ||
                        if max{v.lower()>=w.upper()}else{v.upper()<=w.lower()}
                })
            })?;
            id=*c;
        }
    }
    fn select(&mut self)->Option<Id>{
        let mut id=self.root;
        loop{
            let n=&self.nodes[id];
            if n.bounds.is_exact(){return None;}
            let Some(edges)=&n.children else{return Some(id);};
            let max=n.state.maximizing();self.meter.selection_edges+=edges.len() as u64;
            id=edges.iter().enumerate().filter(|(_,(_,c))|{
                let b=self.nodes[*c].bounds;
                !b.is_exact() && if max{b.upper()>=n.bounds.lower()}else{b.lower()<=n.bounds.upper()}
            }).max_by_key(|(i,(_,c))|{
                let b=self.nodes[*c].bounds;
                (if max{b.upper()}else{-b.lower()},std::cmp::Reverse(*i))
            }).map(|(_,(_,c))|*c).expect("nonexact aggregate has unresolved relevant child");
        }
    }
    fn aggregate(&mut self,id:Id)->bool{
        let n=&self.nodes[id];
        let Some(edges)=&n.children else{return false;};
        let max=n.state.maximizing();
        self.meter.recomputed+=1;self.meter.propagation_edges+=edges.len() as u64;
        let next=edges.iter().map(|(_,c)|self.nodes[*c].bounds)
            .reduce(|a,b|a.join(b,max)).expect("nonterminal state has alternatives");
        let old=n.bounds;
        assert!(old.lower()<=next.lower()&&next.upper()<=old.upper(),"nonmonotone refinement");
        self.nodes[id].bounds=next;old!=next
    }
    fn propagate(&mut self,id:Id){
        let mut q:VecDeque<Id>=self.nodes[id].parents.iter().copied().collect();
        while let Some(p)=q.pop_front(){
            if self.aggregate(p){q.extend(self.nodes[p].parents.iter().copied());}
        }
    }
    fn expand(&mut self,id:Id){
        self.meter.expansions+=1;
        let n=&self.nodes[id];
        if let Some(v)=n.state.terminal().or_else(||(n.depth==0).then(||n.state.evaluate())){
            assert!((n.bounds.lower()..=n.bounds.upper()).contains(&v));
            self.nodes[id].bounds=Interval::exact(v);self.propagate(id);return;
        }
        let depth=n.depth-1;let moves=n.state.moves();
        assert!(!moves.is_empty());self.meter.generated+=moves.len() as u64;
        let mut edges=Vec::with_capacity(moves.len());
        for m in moves{
            let state=self.nodes[id].state.successor(&m);
            assert_eq!(state.score_limit(),self.nodes[id].state.score_limit());
            let c=self.intern(state,depth);
            if !self.nodes[c].parents.contains(&id){self.nodes[c].parents.push(id);}
            edges.push((m,c));
        }
        self.nodes[id].children=Some(edges);
        if self.aggregate(id){self.propagate(id);}
    }
    pub fn refine(&mut self,additional_expansions:u64){
        for _ in 0..additional_expansions{
            let Some(id)=self.select() else{break;};self.expand(id);
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[derive(Clone,Copy)] struct Diamond(u8,i32,i32);
    impl Game for Diamond{
        type Move=u8;
        fn score_limit(&self)->i32{3}
        fn maximizing(&self)->bool{self.0!=1&&self.0!=2}
        fn terminal(&self)->Option<i32>{match self.0{3=>Some(self.1),4=>Some(self.2),_=>None}}
        fn evaluate(&self)->i32{0}
        fn moves(&self)->Vec<u8>{match self.0{0=>vec![1,2],1|2=>vec![3,4],_=>vec![]}}
        fn successor(&self,m:&u8)->Self{Self(*m,self.1,self.2)}
    }
    impl DagGame for Diamond{
        type Key=(u8,i32,i32);
        fn action_key(&self)->Self::Key{(self.0,self.1,self.2)}
    }
    #[test]fn shared_diamond_propagates_and_reuses(){
        for a in -3..=3{for b in -3..=3{
            let root=Diamond(0,a,b);let mut d=Dag::new(root,2);
            for _ in 0..5{
                let old=d.bounds();d.refine(1);let v=d.bounds();
                assert!(v.lower()>=old.lower()&&v.upper()<=old.upper());
                assert!(v.lower()<=a.min(b)&&a.min(b)<=v.upper());
            }
            assert_eq!(d.bounds(),Interval::exact(a.min(b)));
            assert!(d.certified().is_some());assert!(d.resident_nodes()<=5);
            d.reroot(root,2);let before=d.meter().expansions;d.refine(100);
            assert_eq!(d.meter().expansions,before);
        }}
    }
    #[test]fn chess_matches_baseline(){
        let s=HistoryChess::start();let baseline=crate::analyze(&s,2,10000);
        let mut d=Dag::new(s,2);d.refine(10000);
        assert!(baseline.bounds.is_exact());assert_eq!(d.bounds(),baseline.bounds);
    }
    #[test]fn go_action_keys_do_not_merge_rotations(){
        use crate::go::Move;
        let mut a=Go::new(2,0).unwrap();let mut b=a.clone();
        a.play(Move::Place(0)).unwrap();b.play(Move::Place(3)).unwrap();
        assert_eq!(a.canonical_key(),b.canonical_key());
        assert_ne!(a.action_key(),b.action_key());
        let expected=crate::analyze(&a,2,10000).bounds;
        let mut d=Dag::new(a,2);d.refine(10000);assert_eq!(d.bounds(),expected);
    }
}
