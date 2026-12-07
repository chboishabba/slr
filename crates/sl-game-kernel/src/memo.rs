//! Exact-result transpositions for the history-aware finite-horizon evaluator.
//! Cache lookup is charged as a visit; no hash-only equality or heuristic bound.
//! This is a reference memoized comparator, not yet the persistent Frontier's
//! shared DAG or an optimized incremental representation.
use crate::{Game,Interval,history::{HistoryChess,SearchKey},go::{Go,GoKey}};
use std::hash::Hash;
use std::collections::HashMap;
#[derive(Default,Debug)]
pub struct Stats{pub probes:u64,pub hits:u64,pub generated:u64,pub deferred:u64}
/// Implementations must provide a complete value identity under the fixed
/// terminal/leaf evaluator. Orientation may be quotiented for values only.
pub trait MemoGame:Game{
    type Key:Eq+Hash;
    fn value_key(&self)->Self::Key;
}
impl MemoGame for HistoryChess{
    type Key=SearchKey;
    fn value_key(&self)->Self::Key{self.search_key()}
}
impl MemoGame for Go{
    type Key=GoKey;
    fn value_key(&self)->Self::Key{self.canonical_key()}
}
pub struct ValueMemo<G:MemoGame>{values:HashMap<(G::Key,u16),i32>}
pub type Memo=ValueMemo<HistoryChess>;
pub type GoMemo=ValueMemo<Go>;
impl<G:MemoGame> Default for ValueMemo<G>{
    fn default()->Self{Self{values:HashMap::new()}}
}
impl<G:MemoGame> ValueMemo<G>{
    pub fn len(&self)->usize{self.values.len()}
    pub fn is_empty(&self)->bool{self.values.is_empty()}
    pub fn analyze(&mut self,s:&G,depth:u16,budget:u64)->(Interval,Stats){
        let mut stats=Stats::default();
        let value=self.visit(s,depth,budget,&mut stats);
        (value,stats)
    }
    fn visit(&mut self,s:&G,depth:u16,budget:u64,m:&mut Stats)->Interval{
        if m.probes>=budget{m.deferred+=1;return Interval::unknown(s.score_limit());}
        m.probes+=1;
        let k=(s.value_key(),depth);
        if let Some(v)=self.values.get(&k){m.hits+=1;return Interval::exact(*v);}
        let v=if let Some(v)=s.terminal(){Interval::exact(v)}
        else if depth==0{Interval::exact(s.evaluate())}
        else{
            let mut out=None::<Interval>;
            let max=s.maximizing();let moves=s.moves();m.generated+=moves.len() as u64;
            for action in moves{
                let b=if m.probes>=budget{m.deferred+=1;Interval::unknown(s.score_limit())}
                    else{self.visit(&s.successor(&action),depth-1,budget,m)};
                out=Some(match out{None=>b,Some(a)=>a.join(b,max)});
            }
            out.expect("nonterminal game has moves")
        };
        if v.is_exact(){self.values.insert(k,v.lower());}
        v
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    const A:[&str;4]=["g1f3","g8f6","f3g1","f6g8"];
    const B:[&str;4]=["b1c3","b8c6","c3b1","c6b8"];
    fn run(ms:impl Iterator<Item=&'static str>)->HistoryChess{
        let mut s=HistoryChess::start();for m in ms{s=s.try_uci(m).unwrap();}s
    }
    #[test]fn chronology_is_not_search_identity(){
        let a=run(A.into_iter().chain(B));let b=run(B.into_iter().chain(A));
        assert_ne!(a.state_key(),b.state_key());assert_eq!(a.search_key(),b.search_key());
        assert_eq!(a.moves(),b.moves());assert_eq!(a.repetitions(),3);
        for m in a.moves(){assert_eq!(a.successor(&m).search_key(),b.successor(&m).search_key());}
        let mut memo=Memo::default();let (v,_)=memo.analyze(&a,1,1000);
        assert!(v.is_exact());let (w,stats)=memo.analyze(&b,1,1);
        assert_eq!(v,w);assert_eq!(stats.hits,1);
        let (different_horizon,stats)=memo.analyze(&b,2,1);
        assert_eq!(stats.hits,0);assert_eq!(different_horizon,Interval::UNKNOWN);
    }
    #[test]fn go_value_symmetry_reuses_only_same_horizon(){
        use crate::go::{Go,Move};
        let mut a=Go::new(2,1).unwrap();let mut b=Go::new(2,1).unwrap();
        a.play(Move::Place(0)).unwrap();b.play(Move::Place(3)).unwrap();
        let mut memo=GoMemo::default();let (v,_)=memo.analyze(&a,3,10000);
        assert_eq!(v,crate::analyze(&a,3,10000).bounds);assert!(v.is_exact());
        let (w,stats)=memo.analyze(&b,3,1);assert_eq!(v,w);assert_eq!(stats.hits,1);
        let (_,stats)=memo.analyze(&b,4,1);assert_eq!(stats.hits,0);
        let mut c=Go::new(2,0).unwrap();let mut d=Go::new(2,0).unwrap();
        for m in [Move::Pass,Move::Place(1)]{c.play(m).unwrap();}
        for m in [Move::Place(0),Move::Place(1),Move::Place(2),Move::Pass,Move::Place(3),Move::Place(1)]{d.play(m).unwrap();}
        let mut memo=GoMemo::default();memo.analyze(&c,0,1);
        let (_,stats)=memo.analyze(&d,0,1);assert_eq!(stats.hits,0);
    }
    #[test]fn memo_never_promotes_budget_exhaustion(){
        let s=HistoryChess::start();let mut m=Memo::default();
        let (v,stats)=m.analyze(&s,2,1);
        assert_eq!(v,Interval::UNKNOWN);assert_eq!(stats.probes,1);assert!(m.is_empty());
        let (v,_)=m.analyze(&s,2,1000);assert!(v.is_exact());
        assert_eq!(v,crate::analyze(&s,2,1000).bounds);
    }
}
