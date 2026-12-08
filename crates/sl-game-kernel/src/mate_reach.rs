//! Cooperative checkmate reachability in the declared automatic-draw model.
//! This is not minimax and not the fast insufficient-material heuristic.
//! A complete negative query certifies no mate in this model; a stopped query
//! is unresolved. Optional claims cannot create a mate and are omitted.
use crate::{Game,dag::DagGame,history::{HistoryChess,Action,End,SearchKey},
    resources::Allocation,resource_graph::ResourceNode};
#[derive(Clone)]
pub struct MateReach{state:HistoryChess}
impl MateReach{
    pub fn new(state:HistoryChess)->Self{Self{state}}
    pub fn state(&self)->&HistoryChess{&self.state}
    /// Upper bound on all remaining plies before a mandatory termination.
    /// Each pawn move consumes at least one unit of remaining advance;
    /// every capture consumes one nonking piece. Between reset moves the
    /// 150-halfmove rule supplies a finite bound. Overcounting is safe.
    pub fn horizon(&self)->Result<u16,&'static str>{
        let mut resets=0usize;
        for (i,&p) in self.state.current().0[..64].iter().enumerate(){
            match p{0|6|12=>{},1=>resets+=1+7-i/8,7=>resets+=1+i/8,_=>resets+=1}
        }
        let bound=(resets+1).checked_mul(150).ok_or("horizon overflow")?;
        u16::try_from(bound).map_err(|_|"cooperative horizon outside u16")
    }
}
impl Game for MateReach{
    type Move=Action;
    fn score_limit(&self)->i32{1}
    fn maximizing(&self)->bool{true}
    fn terminal(&self)->Option<i32>{self.state.end().map(|e|match e{
        End::WhiteMate|End::BlackMate=>1,_=>-1
    })}
    // A negative at a shorter horizon means only no mate within that
    // horizon; the caller must use the complete horizon to decide absence.
    fn evaluate(&self)->i32{-1}
    fn moves(&self)->Vec<Action>{self.state.moves().into_iter().filter(|m|matches!(m,Action::Move(_))).collect()}
    fn successor(&self,m:&Action)->Self{assert!(matches!(m,Action::Move(_)));Self::new(self.state.successor(m))}
}
impl DagGame for MateReach{
    type Key=SearchKey;
    fn action_key(&self)->SearchKey{self.state.search_key()}
    fn allocations(&self)->Vec<Allocation>{self.state.allocations()}
    fn resource_roots(&self)->Vec<&dyn ResourceNode>{self.state.resource_roots()}
    fn local_payload(&self)->usize{self.state.replay_payload()}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn finite_rule_horizon_and_controls(){
        use crate::{dag::{Dag,Stop},Interval};
        let s=MateReach::new(HistoryChess::start());assert!(s.horizon().unwrap()>1000);
        let dead=MateReach::new(HistoryChess::from_fen("4k3/8/8/8/8/8/8/4K3 w - - 0 1").unwrap());
        let h=dead.horizon().unwrap();let mut d=Dag::new(dead,h);
        assert_eq!(d.refine(1),Stop::Exact);assert_eq!(d.bounds(),Interval::exact(-1));
        let live=MateReach::new(HistoryChess::from_fen("7k/5Q2/6K1/8/8/8/8/8 w - - 0 1").unwrap());
        let mut d=Dag::new(live,1);assert_eq!(d.refine(1000),Stop::Exact);assert_eq!(d.bounds(),Interval::exact(1));
    }
    #[test]fn reset_measure_decreases_on_pawn_and_capture(){
        let a=MateReach::new(HistoryChess::start());
        let b=MateReach::new(a.state.try_uci("e2e4").unwrap());assert!(b.horizon().unwrap()<a.horizon().unwrap());
        let a=MateReach::new(HistoryChess::from_fen("4k3/8/8/8/8/1p6/2P5/4K3 w - - 0 1").unwrap());
        let b=MateReach::new(a.state.try_uci("c2b3").unwrap());assert!(b.horizon().unwrap()<a.horizon().unwrap());
    }
}
