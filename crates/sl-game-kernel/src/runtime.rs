//! Single resident chess session: rule transition, exact search identity,
//! predecessor-bound frame and native spatial/nonlocal observer.
//! Search nodes retain the original material/checkmate evaluator; attack
//! overlays do not silently alter its semantics. Graph payload admission is separate from physical process allocation.
use crate::{dag::{Dag,Limits,Stop,ResourceConfig},frame::{Frame,Delta,Snapshot},history::{Action,HistoryChess,Session},
    view::{BoardView,Refresh},render_stage::{Staging,Ticket}};
use chess::MoveGen;
pub struct Transition{
    pub frame:Frame,pub delta:Delta,pub refresh:Refresh,
    pub search_reused:bool,pub resident_nodes:usize,
}
#[derive(Clone)]
enum Applied{Rule(Action),Dead(crate::dead_board::DeadReceipt)}
pub struct Runtime{
    session:Session,actions:Vec<Applied>,dag:Dag<HistoryChess>,view:BoardView,
    frame:Frame,depth:u16,staging:Staging,
}
impl Runtime{
    pub fn new(state:HistoryChess,stream:[u8;16],depth:u16)->Result<Self,String>{
        Self::with_limits(state,stream,depth,Limits::default())
    }
    pub fn with_limits(state:HistoryChess,stream:[u8;16],depth:u16,limits:Limits)->Result<Self,String>{
        Self::with_resources(state,stream,depth,limits,ResourceConfig::default())
    }
    pub fn with_resources(state:HistoryChess,stream:[u8;16],depth:u16,limits:Limits,resources:ResourceConfig)->Result<Self,String>{
        let frame=Frame::initial(stream,Snapshot::chess(&state));
        let mut view=BoardView::new();view.accept(frame.clone())?;
        let dag=Dag::with_resources(state.clone(),depth,limits,resources)?;
        Ok(Self{session:Session::new(state),actions:vec![],dag,view,frame,depth,staging:Staging::new(resources.external_reserved)})
    }
    pub fn state(&self)->&HistoryChess{self.session.current()}
    pub fn frame(&self)->&Frame{&self.frame}
    pub fn view(&self)->&BoardView{&self.view}
    pub fn dag(&self)->&Dag<HistoryChess>{&self.dag}
    pub fn refine(&mut self,budget:u64)->Stop{self.dag.refine(budget)}
    pub fn configure_scratch(&mut self,bytes:usize){self.dag.configure_scratch(bytes);}
    pub fn stage_checkpoint(&mut self)->Result<Ticket,String>{self.staging.checkpoint(&mut self.dag,&self.frame)}
    pub fn stage_transition(&mut self,t:&Transition)->Result<Ticket,String>{
        if t.frame!=self.frame{return Err("transition is not current".into());}
        self.staging.delta(&mut self.dag,&t.delta)
    }
    pub fn staged_bytes(&self,t:Ticket)->Option<&[u8]>{self.staging.bytes(t)}
    pub fn staged_payload(&self)->usize{self.staging.pending_bytes()}
    pub fn complete_staging(&mut self,t:Ticket)->Result<(),String>{self.staging.complete(&mut self.dag,t)}
    pub fn set_horizon(&mut self,depth:u16)->Result<(),String>{
        self.dag.reroot(self.session.current().clone(),depth)?;self.depth=depth;Ok(())
    }
    fn publish(&mut self)->Result<Transition,String>{
        let frame=self.frame.next(Snapshot::chess(self.session.current())).ok_or("sequence overflow")?;
        let delta=Delta::between(&self.frame,&frame).map_err(|e|e.to_string())?;
        // Verify the actual wire residual's reconstructed successor before
        // changing the observer or search root.
        let reconstructed=delta.reconstruct(&self.frame).map_err(|e|e.to_string())?;
        if reconstructed!=frame{return Err("delta reconstruction mismatch".into());}
        self.view.validate(&reconstructed)?;
        let before=self.dag.meter().reused;
        self.dag.reroot(self.session.current().clone(),self.depth)?;
        // All fallible admission checks passed; no observer mutation on refusal.
        let refresh=self.view.accept(reconstructed).expect("prevalidated frame");
        let search_reused=self.dag.meter().reused>before;
        self.frame=frame.clone();
        Ok(Transition{frame,delta,refresh,search_reused,resident_nodes:self.dag.resident_nodes()})
    }
    pub fn apply(&mut self,action:Action)->Result<Transition,String>{
        self.session.apply(action)?;
        match self.publish(){
            Ok(t)=>{self.actions.push(Applied::Rule(action));Ok(t)}
            Err(e)=>{assert!(self.session.undo());Err(e)}
        }
    }
    pub fn admit_dead_wire<R:std::io::Read>(&mut self,wire:&mut R,work:usize)->Result<Transition,String>{
        use crate::dead_board::{receive_certificate,Verified};
        match receive_certificate(wire,self.state().board(),work).map_err(|e|e.to_string())?{
            Verified::Dead(receipt)=>self.admit_dead(receipt),
            Verified::MatePossible=>Err("positive mating line is not dead adjudication".into()),
        }
    }
    pub fn admit_dead(&mut self,receipt:crate::dead_board::DeadReceipt)->Result<Transition,String>{
        self.session.admit_dead(&receipt)?;
        match self.publish(){
            Ok(t)=>{self.actions.push(Applied::Dead(receipt));Ok(t)}
            Err(e)=>{assert!(self.session.undo());Err(e)}
        }
    }
    pub fn play_uci(&mut self,uci:&str)->Result<Transition,String>{
        let m=MoveGen::new_legal(self.state().board()).find(|m|m.to_string()==uci)
            .ok_or("illegal UCI move")?;
        self.apply(Action::Move(m))
    }
    pub fn undo(&mut self)->Result<Transition,String>{
        let action=self.actions.last().ok_or("cannot undo initial state")?.clone();
        assert!(self.session.undo());
        match self.publish(){
            Ok(t)=>{self.actions.pop();Ok(t)}
            Err(e)=>{match action{Applied::Rule(a)=>self.session.apply(a),Applied::Dead(r)=>self.session.admit_dead(&r)}.expect("restore previous admitted action");Err(e)}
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
        r.set_horizon(1).unwrap();
        let t=r.play_uci("e2e4").unwrap();
        assert!(t.search_reused);assert_eq!(t.refresh.cells_updated,2);
        assert!(r.view().dense_matches());
        assert_eq!(t.delta.encoded_len(),129);
        let t=r.undo().unwrap();assert!(t.search_reused);
        assert_eq!(r.state().state_key(),&start);assert_eq!(t.delta.encoded_len(),61);
        r.set_horizon(2).unwrap();assert_eq!(r.dag().bounds(),value);
        let seq=r.frame().seq;assert!(r.play_uci("e2e5").is_err());
        assert_eq!(r.frame().seq,seq);assert_eq!(r.state().state_key(),&start);
    }
    #[test]fn payload_refusal_does_not_publish_or_advance_session(){
        let initial=HistoryChess::start();
        let cap=Dag::new(initial.clone(),1).payload().total();
        let mut r=Runtime::with_resources(initial,[6;16],1,Limits::default(),
            ResourceConfig{payload_cap:cap,external_reserved:0}).unwrap();
        let before=r.state().state_key().clone();let frame=r.frame().clone();
        assert!(r.play_uci("e2e4").is_err());
        assert_eq!(r.state().state_key(),&before);assert_eq!(r.frame(),&frame);
        assert_eq!(r.view().current(),Some(&frame));assert!(r.view().dense_matches());
        assert_eq!(r.dag().resident_nodes(),1);
    }
    #[test]fn native_staging_survives_moves_until_ack(){
        let mut r=Runtime::new(HistoryChess::start(),[8;16],1).unwrap();
        let a=r.stage_checkpoint().unwrap();
        let t=r.play_uci("e2e4").unwrap();
        let b=r.stage_transition(&t).unwrap();
        assert_eq!(r.staged_bytes(a).unwrap().len(),197);
        assert_eq!(r.staged_bytes(b).unwrap().len(),129);
        assert_eq!(r.dag().payload().reserved,r.staged_payload());
        r.complete_staging(b).unwrap();
        assert!(r.staged_bytes(a).is_some());assert!(r.staged_bytes(b).is_none());
        assert!(r.complete_staging(b).is_err());
        r.complete_staging(a).unwrap();assert_eq!(r.dag().payload().reserved,0);
    }
    #[test]fn verified_dead_position_is_reversible_metadata(){
        use crate::{dead_board::{decide,receive_dead,Outcome},history::End};
        let state=HistoryChess::from_fen("4k3/8/8/p1p1p1p1/PpPpPpPp/1P1P1P1P/8/4K3 w - - 0 1").unwrap();
        let mut r=Runtime::new(state,[7;16],1).unwrap();
        assert_eq!(r.state().end(),None);
        let before=r.state().state_key().clone();
        let outcome=decide(*r.state().board(),2000,2000).0;
        let mut wire=vec![];crate::dead_board::write_certificate(&mut wire,r.state().board(),&outcome).unwrap();
        let Outcome::Dead(c)=outcome else{panic!("closure missing");};
        let receipt=receive_dead(r.state().board(),&c).unwrap();
        let frame=r.frame().clone();assert!(r.admit_dead_wire(&mut wire.as_slice(),1).is_err());assert_eq!(r.frame(),&frame);
        let t=r.admit_dead_wire(&mut wire.as_slice(),10000).unwrap();
        assert_eq!(r.state().end(),Some(End::DeadPosition));assert_eq!(t.frame.snapshot.outcome,4);
        assert_eq!(t.refresh.cells_updated,0);assert_eq!(t.delta.encoded_len(),59);
        r.refine(1);assert_eq!(r.dag().bounds(),crate::Interval::exact(0));
        assert!(r.play_uci("e1e2").is_err());
        r.undo().unwrap();assert_eq!(r.state().state_key(),&before);assert_eq!(r.state().end(),None);
        r.play_uci("e1e2").unwrap();assert!(r.admit_dead(receipt).is_err());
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
