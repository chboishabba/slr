//! Single resident chess session: rule transition, exact search identity,
//! predecessor-bound frame and native spatial/nonlocal observer.
//! Search nodes retain the original material/checkmate evaluator; attack
//! overlays do not silently alter its semantics. Arena reclamation is open.
use crate::{dag::{Dag,Limits,Stop},frame::{Frame,Delta,Snapshot},history::{Action,HistoryChess,Session},
    view::{BoardView,Refresh}};
use chess::MoveGen;
pub struct Transition{
    pub frame:Frame,pub delta:Delta,pub refresh:Refresh,
    pub search_reused:bool,pub resident_nodes:usize,
}
pub struct Runtime{
    session:Session,actions:Vec<Action>,dag:Dag<HistoryChess>,view:BoardView,
    frame:Frame,depth:u16,
}
impl Runtime{
    pub fn new(state:HistoryChess,stream:[u8;16],depth:u16)->Result<Self,String>{
        Self::with_limits(state,stream,depth,Limits::default())
    }
    pub fn with_limits(state:HistoryChess,stream:[u8;16],depth:u16,limits:Limits)->Result<Self,String>{
        let frame=Frame::initial(stream,Snapshot::chess(&state));
        let mut view=BoardView::new();view.accept(frame.clone())?;
        let dag=Dag::with_limits(state.clone(),depth,limits)?;
        Ok(Self{session:Session::new(state),actions:vec![],dag,view,frame,depth})
    }
    pub fn state(&self)->&HistoryChess{self.session.current()}
    pub fn frame(&self)->&Frame{&self.frame}
    pub fn view(&self)->&BoardView{&self.view}
    pub fn dag(&self)->&Dag<HistoryChess>{&self.dag}
    pub fn refine(&mut self,budget:u64)->Stop{self.dag.refine(budget)}
    pub fn set_horizon(&mut self,depth:u16){
        self.depth=depth;self.dag.reroot(self.session.current().clone(),depth);
    }
    fn publish(&mut self)->Result<Transition,String>{
        let frame=self.frame.next(Snapshot::chess(self.session.current())).ok_or("sequence overflow")?;
        let delta=Delta::between(&self.frame,&frame).map_err(|e|e.to_string())?;
        // Verify the actual wire residual's reconstructed successor before
        // changing the observer or search root.
        let reconstructed=delta.reconstruct(&self.frame).map_err(|e|e.to_string())?;
        if reconstructed!=frame{return Err("delta reconstruction mismatch".into());}
        let refresh=self.view.accept(reconstructed)?;
        let before=self.dag.meter().reused;
        self.dag.reroot(self.session.current().clone(),self.depth);
        let search_reused=self.dag.meter().reused>before;
        self.frame=frame.clone();
        Ok(Transition{frame,delta,refresh,search_reused,resident_nodes:self.dag.resident_nodes()})
    }
    pub fn apply(&mut self,action:Action)->Result<Transition,String>{
        self.session.apply(action)?;
        match self.publish(){
            Ok(t)=>{self.actions.push(action);Ok(t)}
            Err(e)=>{assert!(self.session.undo());Err(e)}
        }
    }
    pub fn play_uci(&mut self,uci:&str)->Result<Transition,String>{
        let m=MoveGen::new_legal(self.state().board()).find(|m|m.to_string()==uci)
            .ok_or("illegal UCI move")?;
        self.apply(Action::Move(m))
    }
    pub fn undo(&mut self)->Result<Transition,String>{
        let action=*self.actions.last().ok_or("cannot undo initial state")?;
        assert!(self.session.undo());
        match self.publish(){
            Ok(t)=>{self.actions.pop();Ok(t)}
            Err(e)=>{self.session.apply(action).expect("restore previous admitted action");Err(e)}
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn move_reopens_exact_child_and_undo_reuses_root(){
        let mut r=Runtime::new(HistoryChess::start(),[3;16],2).unwrap();
        let start=r.state().state_key().clone();r.refine(10000);
        let value=r.dag().bounds();assert!(value.is_exact());
        // Root child was acquired at horizon 1, not 2.
        r.set_horizon(1);
        let t=r.play_uci("e2e4").unwrap();
        assert!(t.search_reused);assert_eq!(t.refresh.cells_updated,2);
        assert!(r.view().dense_matches());
        assert_eq!(t.delta.encoded_len(),129);
        let t=r.undo().unwrap();assert!(t.search_reused);
        assert_eq!(r.state().state_key(),&start);assert_eq!(t.delta.encoded_len(),61);
        r.set_horizon(2);assert_eq!(r.dag().bounds(),value);
        let seq=r.frame().seq;assert!(r.play_uci("e2e5").is_err());
        assert_eq!(r.frame().seq,seq);assert_eq!(r.state().state_key(),&start);
    }
    #[test]fn claim_only_reopens_metadata(){
        let state=HistoryChess::from_fen("4k3/8/8/8/8/8/8/R3K3 w - - 100 51").unwrap();
        let mut r=Runtime::new(state,[4;16],1).unwrap();
        let t=r.apply(Action::ClaimNow).unwrap();
        assert_eq!(t.refresh.cells_updated,0);assert_eq!(t.refresh.attacks_reopened,0);
        assert!(t.refresh.metadata_changed);assert_eq!(t.delta.encoded_len(),59);
        assert!(r.undo().is_ok());assert!(r.view().dense_matches());
    }
}
