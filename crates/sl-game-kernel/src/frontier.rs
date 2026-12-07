//! Retained, demand-driven finite-horizon minimax frontier.
//! Unknown subtrees carry the full declared interval, never an estimate.
//! One step expands one state; materialization of child states is separately counted.
use crate::{Game,Interval,Meter};
struct Node<G:Game>{
    state:G, depth:u16, bounds:Interval,
    children:Option<Vec<(G::Move,Node<G>)>>,
}
impl<G:Game> Node<G>{
    fn new(state:G,depth:u16)->Self{
        let bounds=Interval::unknown(state.score_limit());
        Self{state,depth,bounds,children:None}
    }
    fn step(&mut self,meter:&mut Meter)->bool{
        if self.bounds.is_exact(){return false;}
        let max=self.state.maximizing();
        if let Some(children)=self.children.as_mut(){
            // Exact children need no acquisition. A child outside the current
            // decision-relevant interval cannot change this node's value.
            let candidate=children.iter().enumerate()
                .filter(|(_,(_,c))|!c.bounds.is_exact() &&
                    if max {c.bounds.upper()>=self.bounds.lower()}
                    else {c.bounds.lower()<=self.bounds.upper()})
                .max_by_key(|(i,(_,c))|(
                    if max {c.bounds.upper()} else {-c.bounds.lower()},
                    std::cmp::Reverse(*i)))
                .map(|(i,_)|i);
            let Some(i)=candidate else{return false;};
            if !children[i].1.step(meter){return false;}
            self.bounds=children.iter().map(|(_,c)|c.bounds)
                .reduce(|a,b|a.join(b,max)).expect("expanded state has children");
            return true;
        }
        meter.visited+=1;
        if let Some(v)=self.state.terminal(){assert!((self.bounds.lower()..=self.bounds.upper()).contains(&v));self.bounds=Interval::exact(v);return true;}
        if self.depth==0{let v=self.state.evaluate();assert!((self.bounds.lower()..=self.bounds.upper()).contains(&v));self.bounds=Interval::exact(v);return true;}
        let moves=self.state.moves();
        assert!(!moves.is_empty(),"nonterminal state must have alternatives");
        meter.generated+=moves.len() as u64;
        self.children=Some(moves.into_iter().map(|m|{
            let state=self.state.successor(&m);
            assert_eq!(state.score_limit(),self.state.score_limit(),"game score range changed");
            (m,Node::new(state,self.depth-1))
        }).collect());
        true
    }
}
pub struct Frontier<G:Game>{root:Node<G>,meter:Meter}
impl<G:Game> Frontier<G>{
    pub fn new(state:G,depth:u16)->Self{
        Self{root:Node::new(state,depth),meter:Meter::default()}
    }
    pub fn refine(&mut self,additional_expansions:u64){
        for _ in 0..additional_expansions{
            if !self.root.step(&mut self.meter){break;}
        }
    }
    pub fn bounds(&self)->Interval{self.root.bounds}
    pub fn meter(&self)->&Meter{&self.meter}
    pub fn alternatives(&self)->Vec<(&G::Move,Interval)>{
        self.root.children.as_ref().map(|cs|cs.iter().map(|(m,c)|(m,c.bounds)).collect())
            .unwrap_or_default()
    }
    /// Follow certified decisions to an actually acquired terminal/horizon state.
    pub fn certified_leaf(&self)->Option<&G>{
        let mut n=&self.root;
        loop{
            if !n.bounds.is_exact(){return None;}
            let Some(cs)=n.children.as_ref() else{return Some(&n.state);};
            let max=n.state.maximizing();
            let (_,(_,child))=cs.iter().enumerate().find(|(i,(_,a))|
                cs.iter().enumerate().all(|(j,(_,b))| *i==j ||
                if max {a.bounds.lower()>=b.bounds.upper()}
                else {a.bounds.upper()<=b.bounds.lower()}))?;
            n=child;
        }
    }
    pub fn certified(&self)->Option<&G::Move>{
        let cs=self.root.children.as_ref()?;
        let max=self.root.state.maximizing();
        cs.iter().enumerate().find(|(i,(_,a))|cs.iter().enumerate().all(|(j,(_,b))|
            *i==j || if max {a.bounds.lower()>=b.bounds.upper()}
            else {a.bounds.upper()<=b.bounds.lower()})).map(|(_, (m,_))|m)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[derive(Clone)] struct T{max:bool,value:Option<i32>,children:Vec<T>}
    impl Game for T{
        type Move=usize;
        fn maximizing(&self)->bool{self.max}
        fn terminal(&self)->Option<i32>{self.value}
        fn evaluate(&self)->i32{0}
        fn moves(&self)->Vec<usize>{(0..self.children.len()).collect()}
        fn successor(&self,m:&usize)->Self{self.children[*m].clone()}
    }
    fn leaf(v:i32)->T{T{max:true,value:Some(v),children:vec![]}}
    fn node(max:bool,children:Vec<T>)->T{T{max,value:None,children}}
    #[test] fn every_small_tree_budget_and_polarity(){
        for max in [false,true] {for a in -2i32..=2 {for b in -2i32..=2 {
            for c in -2i32..=2 {for d in -2i32..=2 {
                let t=node(max,vec![node(!max,vec![leaf(a),leaf(b)]),
                    node(!max,vec![leaf(c),leaf(d)])]);
                let values=if max {[a.min(b),c.min(d)]}else{[a.max(b),c.max(d)]};
                let v=if max {values[0].max(values[1])}else{values[0].min(values[1])};
                let mut f=Frontier::new(t,2);let mut prior=f.bounds();
                for budget in 0..=7{
                    if budget>0{f.refine(1);}
                    let next=f.bounds();
                    assert!(prior.lower()<=next.lower() && next.upper()<=prior.upper());
                    assert!(next.lower()<=v && v<=next.upper());
                    assert!(f.meter().visited<=budget);
                    if let Some(i)=f.certified(){assert_eq!(values[*i],v);}
                    prior=next;
                }
                assert_eq!(f.bounds(),Interval::exact(v));assert!(f.certified().is_some());
            }}
        }}}
    }
    #[test] fn extreme_value_avoids_remaining_subtree(){
        let mut f=Frontier::new(node(true,vec![leaf(crate::LIMIT),leaf(0)]),1);
        f.refine(100);
        assert_eq!(f.meter().visited,2);
        assert_eq!(f.certified(),Some(&0));
    }
}
