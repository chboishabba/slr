//! History-aware analysis adapter. Position identity is structural, not a hash.
//! FEN-only imports retain known halfmove counters but do not invent earlier repetitions.
//! Full FIDE dead-position detection and arbiter/tournament events remain out of scope.
use chess::{Board,BoardStatus,ChessMove,Color,MoveGen,Piece,ALL_SQUARES};
use crate::{Game,LIMIT,chess_adapter::Chess};
use std::str::FromStr;
use std::sync::{Arc,OnceLock};
use crate::counts::Counts;

pub const START_FEN:&str="rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
#[derive(Clone,Debug,PartialEq,Eq,PartialOrd,Ord,Hash)]
pub struct PositionKey(pub [u8;68]);
pub fn position_key(b:&Board)->PositionKey{
    let mut k=[0u8;68];
    for s in ALL_SQUARES {
        if let Some(p)=b.piece_on(s){
            let n=match p{Piece::Pawn=>1,Piece::Knight=>2,Piece::Bishop=>3,
                Piece::Rook=>4,Piece::Queen=>5,Piece::King=>6};
            k[s.to_index()]=n+if b.color_on(s)==Some(Color::Black){6}else{0};
        }
    }
    k[64]=if b.side_to_move()==Color::White{0}else{1};
    k[65]=b.castle_rights(Color::White).to_index() as u8;
    k[66]=b.castle_rights(Color::Black).to_index() as u8;
    // The library's EP square represents the vulnerable pawn. Repetition
    // identity requires a LEGAL capture, not merely a pseudo-legal EP flag.
    if b.en_passant().is_some(){
        for m in MoveGen::new_legal(b){
            if b.piece_on(m.get_source())==Some(Piece::Pawn) &&
                m.get_source().get_file()!=m.get_dest().get_file() &&
                b.piece_on(m.get_dest()).is_none(){
                k[67]=m.get_dest().to_index() as u8+1;break;
            }
        }
    }
    PositionKey(k)
}
/// Strictly increasing lexicographic progress for irreversible transitions.
/// Rights use the library's four-valued castle-rights bit encoding.
fn epoch_rank(p:&PositionKey)->(u32,u32,u32,u32){
    let mut pieces=0;let mut pawns=0;let mut advance=0;
    for (i,&x) in p.0[..64].iter().enumerate(){
        if x!=0{pieces+=1;}
        if x==1||x==7{pawns+=1;advance+=if x==1{(i/8)as u32}else{(7-i/8)as u32};}
    }
    (64-pieces,64-pawns,advance,4-p.0[65].count_ones()-p.0[66].count_ones())
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Action{Move(ChessMove),ClaimNow,ClaimByMove(ChessMove)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum End{WhiteMate,BlackMate,Stalemate,DeadMaterial,DeadPosition,Fivefold,SeventyFiveMove,Claimed}
#[derive(Clone,Debug,PartialEq,Eq,Hash)]
pub struct StateKey{
    pub history:Vec<PositionKey>,pub halfmove:u32,pub fullmove:u32,
    pub complete_history:bool,pub claimed:bool,pub dead_certified:bool,
}
/// Consumer-specific search quotient. Chronological order is retained in
/// StateKey for replay; active irreversible-epoch repetition counts suffice for this evaluator's future
/// claim/automatic-draw transitions. Rule/evaluator identity is fixed by type.
#[derive(Clone,Debug,PartialEq,Eq,Hash)]
pub struct SearchKey{
    current:PositionKey, counts:Counts, halfmove:u32,
    complete_history:bool, claimed:bool, dead_certified:bool,
}
struct HistoryNode{position:PositionKey,len:usize,previous:Option<Arc<HistoryNode>>}
impl crate::resource_graph::ResourceNode for HistoryNode{
    fn allocation(&self)->crate::resources::Allocation{
        crate::resources::Allocation{address:self as *const Self as usize,bytes:std::mem::size_of::<Self>()}
    }
    fn children<'a>(&'a self,out:&mut Vec<&'a dyn crate::resource_graph::ResourceNode>){
        if let Some(n)=&self.previous{out.push(n.as_ref());}
    }
}
pub struct HistoryChess{board:Board,history:Arc<HistoryNode>,counts:Counts,
    halfmove:u32,fullmove:u32,complete_history:bool,claimed:bool,dead_certified:bool,replay:OnceLock<StateKey>}
impl Clone for HistoryChess{
    fn clone(&self)->Self{Self{board:self.board,history:self.history.clone(),counts:self.counts.clone(),
        halfmove:self.halfmove,fullmove:self.fullmove,complete_history:self.complete_history,
        claimed:self.claimed,dead_certified:self.dead_certified,replay:OnceLock::new()}}
}
impl HistoryChess{
    pub fn start()->Self{
        let mut s=Self::from_fen(START_FEN).expect("canonical initial position");
        s.complete_history=true;s
    }
    pub fn from_fen(fen:&str)->Result<Self,String>{
        let fields:Vec<_>=fen.split_whitespace().collect();
        if fields.len()!=6{return Err("expected six FEN fields".into());}
        let board=Board::from_str(fen).map_err(|_|"invalid FEN")?;
        let halfmove:u32=fields[4].parse().map_err(|_|"invalid halfmove")?;
        let fullmove:u32=fields[5].parse().map_err(|_|"invalid fullmove")?;
        // Bound imported counters so legal transitions cannot overflow.
        if fullmove==0 || fullmove>1_000_000 || halfmove>150{
            return Err("FEN counters outside admitted analysis range".into());
        }
        let p=position_key(&board);
        let counts=Counts::default().increment(&p);
        Ok(Self{board,history:Arc::new(HistoryNode{position:p,len:1,previous:None}),counts,
            halfmove,fullmove,complete_history:false,claimed:false,dead_certified:false,replay:OnceLock::new()})
    }
    pub(crate) fn resource_roots(&self)->Vec<&dyn crate::resource_graph::ResourceNode>{
        let mut roots:Vec<&dyn crate::resource_graph::ResourceNode>=vec![self.history.as_ref()];
        self.counts.resource_roots(&mut roots);roots
    }
    pub(crate) fn allocations(&self)->Vec<crate::resources::Allocation>{
        let mut out=vec![];let mut h=Some(&self.history);
        while let Some(n)=h{
            out.push(crate::resources::Allocation{address:Arc::as_ptr(n) as usize,bytes:std::mem::size_of::<HistoryNode>()});
            h=n.previous.as_ref();
        }
        self.counts.allocations(&mut out);out
    }
    // Reserve the replay vector even when OnceLock has not materialized it.
    pub(crate) fn replay_payload(&self)->usize{
        self.history.len.saturating_mul(std::mem::size_of::<PositionKey>())
    }
    pub fn board(&self)->&Board{&self.board}
    /// Chronological snapshot is materialized only for replay/transport, not search.
    pub fn state_key(&self)->&StateKey{
        self.replay.get_or_init(||{
            let mut history=Vec::with_capacity(self.history.len);let mut p=Some(self.history.as_ref());
            while let Some(n)=p{history.push(n.position.clone());p=n.previous.as_deref();}
            history.reverse();
            StateKey{history,halfmove:self.halfmove,fullmove:self.fullmove,
                complete_history:self.complete_history,claimed:self.claimed,dead_certified:self.dead_certified}
        })
    }
    pub fn current(&self)->&PositionKey{&self.history.position}
    pub fn search_key(&self)->SearchKey{
        SearchKey{current:self.current().clone(),counts:self.counts.clone(),
            halfmove:self.halfmove,complete_history:self.complete_history,claimed:self.claimed,dead_certified:self.dead_certified}
    }
    /// Independent dense chronology/count audit. Every earlier epoch is
    /// separated by strict rank; compare active dictionary with a fresh
    /// frequency map and test absence of pre-epoch occurrences.
    pub fn audit_epoch(&self)->Result<usize,&'static str>{
        use std::collections::BTreeMap;
        let history=&self.state_key().history;
        let mut start=0;
        for (i,pair) in history.windows(2).enumerate(){
            let a=epoch_rank(&pair[0]);let b=epoch_rank(&pair[1]);
            if a>b{return Err("irreversible rank regressed");}
            if b>a{start=i+1;}
            for j in 65..67{
                if pair[1].0[j]&!pair[0].0[j]!=0{return Err("castle rights increased");}
            }
        }
        let mut counts=BTreeMap::new();
        for p in &history[start..]{*counts.entry(p.clone()).or_insert(0u32)+=1;}
        if self.counts.entries().map(|(k,v)|(k.clone(),v)).collect::<BTreeMap<_,_>>()!=counts{
            return Err("active count dictionary mismatch");
        }
        if history[..start].iter().any(|p|counts.contains_key(p)){return Err("pre-epoch position recurred");}
        if self.current()!=&position_key(&self.board){return Err("current board key mismatch");}
        Ok(history.len())
    }
    /// Actual one-step congruence control, not a universal proof of the
    /// library transition relation or of all reachable key pairs.
    pub fn audit_key_pair(&self,other:&Self)->Result<usize,&'static str>{
        if self.search_key()!=other.search_key(){return Err("different search keys");}
        if self.end()!=other.end()||self.evaluate()!=other.evaluate()||self.maximizing()!=other.maximizing(){
            return Err("query observation mismatch");
        }
        let a=self.moves();let b=other.moves();
        if a.len()!=b.len()||a.iter().any(|m|b.iter().filter(|n|*n==m).count()!=1){return Err("legal action mismatch");}
        for m in &a{if self.successor(m).search_key()!=other.successor(m).search_key(){return Err("successor key mismatch");}}
        Ok(a.len())
    }
    pub fn repetitions(&self)->usize{self.counts.get(self.current()) as usize}
    pub fn end(&self)->Option<End>{
        // Mate takes precedence over automatic move-count adjudication.
        match self.board.status(){
            BoardStatus::Checkmate=>return Some(if self.board.side_to_move()==Color::White{End::BlackMate}else{End::WhiteMate}),
            BoardStatus::Stalemate=>return Some(End::Stalemate),
            BoardStatus::Ongoing=>{}
        }
        if self.claimed{return Some(End::Claimed);}
        if dead_material(&self.board){return Some(End::DeadMaterial);}
        if self.dead_certified{return Some(End::DeadPosition);}
        if self.repetitions()>=5{return Some(End::Fivefold);}
        if self.halfmove>=150{return Some(End::SeventyFiveMove);}
        None
    }
    fn claim_condition(&self)->bool{self.repetitions()>=3||self.halfmove>=100}
    pub fn can_claim(&self)->bool{self.end().is_none()&&self.claim_condition()}
    fn move_effect(&self,m:ChessMove)->(Board,PositionKey,u32){
        let reset=self.board.piece_on(m.get_source())==Some(Piece::Pawn) ||
            self.board.piece_on(m.get_dest()).is_some();
        let board=self.board.make_move_new(m);
        let p=position_key(&board);
        let half=if reset{0}else{self.halfmove+1};
        (board,p,half)
    }
    fn claim_by(&self,p:&PositionKey,half:u32)->bool{
        half>=100 || self.counts.get(p)>=2
    }
    fn apply_in_place(&mut self,a:Action)->Result<(),String>{
        if self.end().is_some(){return Err("terminal game".into());}
        match a{
            Action::ClaimNow if self.claim_condition()=>{self.claimed=true;self.replay.take();Ok(())}
            Action::Move(m)|Action::ClaimByMove(m)=>{
                if !MoveGen::new_legal(&self.board).any(|legal|legal==m){
                    return Err("illegal move".into());
                }
                let (board,p,half)=self.move_effect(m);
                if matches!(a,Action::ClaimByMove(_)){
                    if !self.claim_by(&p,half){return Err("intended move does not support claim".into());}
                    self.claimed=true;self.replay.take();return Ok(());
                }
                // Pawn moves, captures and lost castling rights are irreversible
                // in structural repetition identity. Earlier positions cannot
                // occur again; retain them only in the replay chronology.
                let irreversible=half==0||self.current().0[65..67]!=p.0[65..67];
                debug_assert!(epoch_rank(self.current())<=epoch_rank(&p));
                debug_assert_eq!(irreversible,epoch_rank(self.current())<epoch_rank(&p));
                self.halfmove=half;
                if self.board.side_to_move()==Color::Black{self.fullmove+=1;}
                self.board=board;
                if irreversible{self.counts=Counts::default();}
                self.counts=self.counts.increment(&p);
                self.history=Arc::new(HistoryNode{position:p,len:self.history.len+1,previous:Some(self.history.clone())});
                self.replay.take();
                Ok(())
            }
            _=>Err("draw claim unavailable".into())
        }
    }
    pub fn try_action(&self,a:Action)->Result<Self,String>{
        let mut s=self.clone();s.apply_in_place(a)?;Ok(s)
    }
    pub fn try_uci(&self,uci:&str)->Result<Self,String>{
        let m=MoveGen::new_legal(&self.board).find(|m|m.to_string()==uci)
            .ok_or("illegal UCI move")?;
        self.try_action(Action::Move(m))
    }
}
fn dead_material(b:&Board)->bool{
    let mut minors=0;let mut bishops=0;let mut colors=0u8;
    for s in ALL_SQUARES{
        match b.piece_on(s){
            Some(Piece::Pawn|Piece::Rook|Piece::Queen)=>return false,
            Some(Piece::Knight)=>minors+=1,
            Some(Piece::Bishop)=>{minors+=1;bishops+=1;
                colors|=1<<((s.get_file().to_index()+s.get_rank().to_index())%2);}
            _=>{}
        }
    }
    minors<=1 || (minors==bishops && colors.count_ones()==1)
}
impl Game for HistoryChess{
    type Move=Action;
    fn maximizing(&self)->bool{self.board.side_to_move()==Color::White}
    fn terminal(&self)->Option<i32>{self.end().map(|e|match e{
        End::WhiteMate=>LIMIT,End::BlackMate=>-LIMIT,_=>0})}
    fn evaluate(&self)->i32{Chess(self.board).evaluate()}
    fn moves(&self)->Vec<Action>{
        if self.end().is_some(){return vec![];}
        let mut out=Vec::new();
        let claim_now=self.claim_condition();
        if claim_now{out.push(Action::ClaimNow);}
        let intended_possible=!claim_now&&(self.halfmove>=99||self.counts.has_repeat());
        for m in MoveGen::new_legal(&self.board){
            out.push(Action::Move(m));
            if intended_possible && {let (_,p,half)=self.move_effect(m);self.claim_by(&p,half)}{
                out.push(Action::ClaimByMove(m));
            }
        }
        out
    }
    fn successor(&self,m:&Action)->Self{self.try_action(*m).expect("generated legal action")}
}
/// Constant-size inverse receipt: retain previous history/count roots.
struct Undo{board:Board,half:u32,full:u32,claimed:bool,dead_certified:bool,history:Arc<HistoryNode>,counts:Counts}
pub struct Session{state:HistoryChess,undo:Vec<Undo>}
impl Session{
    pub fn new(s:HistoryChess)->Self{Self{state:s,undo:vec![]}}
    pub fn current(&self)->&HistoryChess{&self.state}
    fn checkpoint(&self)->Undo{
        Undo{board:self.state.board,half:self.state.halfmove,
            full:self.state.fullmove,claimed:self.state.claimed,dead_certified:self.state.dead_certified,history:self.state.history.clone(),counts:self.state.counts.clone()}
    }
    /// External adjudication is not a legal chess move. Only a verified,
    /// exact-board receipt can change this metadata; unresolved search cannot.
    pub fn admit_dead(&mut self,receipt:&crate::dead_board::DeadReceipt)->Result<(),String>{
        if self.state.end().is_some(){return Err("terminal game".into());}
        if !receipt.admits(&self.state.board){return Err("dead certificate board mismatch".into());}
        let old=self.checkpoint();self.state.dead_certified=true;self.state.replay.take();self.undo.push(old);Ok(())
    }
    pub fn apply(&mut self,a:Action)->Result<(),String>{
        let old=self.checkpoint();
        self.state.apply_in_place(a)?;
        self.undo.push(old);Ok(())
    }
    pub fn uci(&mut self,uci:&str)->Result<(),String>{
        let m=MoveGen::new_legal(&self.state.board).find(|m|m.to_string()==uci)
            .ok_or("illegal UCI move")?;
        self.apply(Action::Move(m))
    }
    pub fn undo(&mut self)->bool{
        let Some(old)=self.undo.pop()else{return false;};
        self.state.history=old.history;self.state.counts=old.counts;
        self.state.board=old.board;self.state.halfmove=old.half;
        self.state.fullmove=old.full;self.state.claimed=old.claimed;self.state.dead_certified=old.dead_certified;self.state.replay.take();
        debug_assert_eq!(self.state.current(),&position_key(&old.board));true
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    const CYCLE:[&str;4]=["g1f3","g8f6","f3g1","f6g8"];
    #[test]fn repetition_claim_and_undo(){
        let mut s=Session::new(HistoryChess::start());
        let root=s.current().state_key().clone();
        for _ in 0..2{for m in CYCLE{s.uci(m).unwrap();}}
        assert_eq!(s.current().repetitions(),3);
        assert_eq!(s.current().end(),None);
        let before=s.current().state_key().clone();
        s.apply(Action::ClaimNow).unwrap();
        assert_eq!(s.current().end(),Some(End::Claimed));
        assert!(s.undo());assert_eq!(s.current().state_key(),&before);
        for _ in 0..8{assert!(s.undo());}
        assert_eq!(s.current().state_key(),&root);assert!(!s.undo());
        for _ in 0..4{for m in CYCLE{s.uci(m).unwrap();}}
        assert_eq!(s.current().end(),Some(End::Fivefold));
    }
    #[test]fn intended_claim_not_played(){
        let mut s=HistoryChess::start();
        for m in CYCLE.into_iter().chain(CYCLE.into_iter().take(3)){s=s.try_uci(m).unwrap();}
        let a=s.moves().into_iter().find(|a|matches!(a,Action::ClaimByMove(m) if m.to_string()=="f6g8")).unwrap();
        let t=s.try_action(a).unwrap();
        assert_eq!(s.current(),t.current());assert_eq!(t.end(),Some(End::Claimed));
    }
    #[test]fn legal_ep_identity(){
        let a=HistoryChess::from_fen("k3r3/8/8/3pP3/8/8/8/4K3 w - d6 0 1").unwrap();
        let b=HistoryChess::from_fen("k3r3/8/8/3pP3/8/8/8/4K3 w - - 0 1").unwrap();
        assert_eq!(a.current(),b.current()); // pinned e5 pawn cannot capture EP
        let c=HistoryChess::from_fen("k7/8/8/3pP3/8/8/8/4K3 w - d6 0 1").unwrap();
        let d=HistoryChess::from_fen("k7/8/8/3pP3/8/8/8/4K3 w - - 0 1").unwrap();
        assert_ne!(c.current(),d.current());
        assert_eq!(c.try_uci("e5d6").unwrap().state_key().halfmove,0);
    }
    #[test]fn move_count_and_mate_precedence(){
        let s=HistoryChess::from_fen("4k3/8/8/8/8/8/8/R3K3 w - - 99 50").unwrap();
        assert!(!s.can_claim());
        assert!(s.try_uci("a1a2").unwrap().can_claim());
        let s=HistoryChess::from_fen("4k3/8/8/8/8/8/8/R3K3 w - - 149 75").unwrap();
        assert_eq!(s.try_uci("a1a2").unwrap().end(),Some(End::SeventyFiveMove));
        let s=HistoryChess::from_fen("7k/8/5KQ1/8/8/8/8/8 w - - 149 75").unwrap();
        assert_eq!(s.try_uci("g6g7").unwrap().end(),Some(End::WhiteMate));
    }
    #[test]fn special_move_roundtrip(){
        for (fen,m,changed) in [
            ("4k3/8/8/8/8/8/8/4K2R w K - 7 10","e1g1",4),
            ("k7/8/8/3pP3/8/8/8/4K3 w - d6 0 1","e5d6",3),
            ("4k3/P7/8/8/8/8/8/4K3 w - - 0 1","a7a8n",2)]{
            let mut s=Session::new(HistoryChess::from_fen(fen).unwrap());
            let old=s.current().state_key().clone();
            let old_board=*s.current().board();
            let old_s=crate::frame::Snapshot::chess(s.current());
            s.uci(m).unwrap();
            let new_s=crate::frame::Snapshot::chess(s.current());
            assert_eq!(crate::changed_mask(&old_s.squares,&new_s.squares).count_ones(),changed);
            assert!(s.undo());assert_eq!(s.current().state_key(),&old);
            assert_eq!(s.current().board(),&old_board);
        }
    }
    #[test]fn delta_counts_equal_dense_after_every_transition(){
        let mut s=Session::new(HistoryChess::start());
        fn check(s:&HistoryChess){
            let mut expected=std::collections::BTreeMap::new();
            for p in &s.state_key().history{*expected.entry(p.clone()).or_insert(0u32)+=1;}
            assert_eq!(s.counts.entries().map(|(p,n)|(p.clone(),n)).collect::<std::collections::BTreeMap<_,_>>(),expected);
        }
        for _ in 0..3{for m in CYCLE{s.uci(m).unwrap();check(s.current());}}
        s.apply(Action::ClaimNow).unwrap();check(s.current());
        while s.undo(){check(s.current());}
        assert_eq!(s.current().state_key(),HistoryChess::start().state_key());
    }
    #[test]fn history_roots_share_and_lazy_replay_isolated(){
        let a=HistoryChess::start();let b=a.try_uci("e2e4").unwrap();
        assert!(Arc::ptr_eq(b.history.previous.as_ref().unwrap(),&a.history));
        assert!(a.replay.get().is_none()&&b.replay.get().is_none());
        assert_eq!(b.state_key().history.len(),2);
        let c=b.clone();assert!(c.replay.get().is_none());
        assert!(Arc::ptr_eq(&c.history,&b.history));assert_eq!(b.search_key(),c.search_key());
        assert_eq!(a.state_key().history.len(),1);
        assert_eq!(c.state_key(),b.state_key());
    }
    #[test]fn epoch_rank_and_count_audit_on_legal_paths(){
        let mut seed=369u64;
        for _ in 0..32{
            let mut s=HistoryChess::start();
            for _ in 0..128{
                s.audit_epoch().unwrap();let moves=s.moves();if moves.is_empty(){break;}
                seed=seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                s=s.successor(&moves[seed as usize%moves.len()]);
            }
            s.audit_epoch().unwrap();
        }
    }
    #[test]fn irreversible_epoch_reopens_transposition(){
        let walk=|moves:&[&str]|{
            let mut s=HistoryChess::start();for m in moves{s=s.try_uci(m).unwrap();}s
        };
        let a=walk(&["g1f3","g8f6","b1c3","b8c6","e2e4","e7e5"]);
        let b=walk(&["b1c3","b8c6","g1f3","g8f6","e2e4","e7e5"]);
        assert_ne!(a.state_key(),b.state_key());
        assert_eq!(a.search_key(),b.search_key());
        assert!(a.audit_key_pair(&b).unwrap()>0);a.audit_epoch().unwrap();b.audit_epoch().unwrap();
        assert_eq!(a.counts.entries().count(),1);
        let mut s=Session::new(a.clone());
        for m in ["f3g1","f6g8","g1f3","g8f6"]{s.uci(m).unwrap();}
        assert_eq!(s.current().repetitions(),2);
        let dense=s.current().state_key().history.iter().filter(|p|*p==s.current().current()).count();
        assert_eq!(s.current().repetitions(),dense);
        for _ in 0..4{assert!(s.undo());}
        assert_eq!(s.current().search_key(),a.search_key());
        let c=HistoryChess::from_fen("4k3/8/8/8/8/8/8/4K2R w K - 0 1").unwrap();
        let d=c.try_uci("h1h2").unwrap();
        assert_eq!(d.counts.entries().count(),1);
        assert_eq!(d.state_key().history.len(),2);
    }
    #[test]fn unknown_history_and_failed_move(){
        let mut s=Session::new(HistoryChess::from_fen(START_FEN).unwrap());
        assert!(!s.current().state_key().complete_history);
        let key=s.current().state_key().clone();
        assert!(s.uci("e2e5").is_err());assert_eq!(s.current().state_key(),&key);
    }
}
