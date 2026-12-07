//! History-aware analysis adapter. Position identity is structural, not a hash.
//! FEN-only imports retain known halfmove counters but do not invent earlier repetitions.
//! Full FIDE dead-position detection and arbiter/tournament events remain out of scope.
use chess::{Board,BoardStatus,ChessMove,Color,MoveGen,Piece,ALL_SQUARES};
use crate::{Game,LIMIT,chess_adapter::Chess};
use std::str::FromStr;
use std::collections::BTreeMap;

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
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Action{Move(ChessMove),ClaimNow,ClaimByMove(ChessMove)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum End{WhiteMate,BlackMate,Stalemate,DeadMaterial,Fivefold,SeventyFiveMove,Claimed}
#[derive(Clone,Debug,PartialEq,Eq,Hash)]
pub struct StateKey{
    pub history:Vec<PositionKey>,pub halfmove:u32,pub fullmove:u32,
    pub complete_history:bool,pub claimed:bool,
}
/// Consumer-specific search quotient. Chronological order is retained in
/// StateKey for replay; repetition counts suffice for this evaluator's future
/// claim/automatic-draw transitions. Rule/evaluator identity is fixed by type.
#[derive(Clone,Debug,PartialEq,Eq,Hash)]
pub struct SearchKey{
    current:PositionKey, counts:Vec<(PositionKey,u32)>, halfmove:u32,
    complete_history:bool, claimed:bool,
}
#[derive(Clone)]
pub struct HistoryChess{board:Board,key:StateKey,counts:BTreeMap<PositionKey,u32>}
impl HistoryChess{
    pub fn start()->Self{
        let mut s=Self::from_fen(START_FEN).expect("canonical initial position");
        s.key.complete_history=true;s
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
        let counts=BTreeMap::from([(p.clone(),1)]);
        Ok(Self{board,key:StateKey{history:vec![p],halfmove,
            fullmove,complete_history:false,claimed:false},counts})
    }
    pub fn board(&self)->&Board{&self.board}
    pub fn state_key(&self)->&StateKey{&self.key}
    pub fn current(&self)->&PositionKey{self.key.history.last().expect("nonempty history")}
    pub fn search_key(&self)->SearchKey{
        SearchKey{current:self.current().clone(),counts:self.counts.iter().map(|(p,n)|(p.clone(),*n)).collect(),
            halfmove:self.key.halfmove,complete_history:self.key.complete_history,claimed:self.key.claimed}
    }
    pub fn repetitions(&self)->usize{self.counts.get(self.current()).copied().unwrap_or(0) as usize}
    pub fn end(&self)->Option<End>{
        // Mate takes precedence over automatic move-count adjudication.
        match self.board.status(){
            BoardStatus::Checkmate=>return Some(if self.board.side_to_move()==Color::White{End::BlackMate}else{End::WhiteMate}),
            BoardStatus::Stalemate=>return Some(End::Stalemate),
            BoardStatus::Ongoing=>{}
        }
        if self.key.claimed{return Some(End::Claimed);}
        if dead_material(&self.board){return Some(End::DeadMaterial);}
        if self.repetitions()>=5{return Some(End::Fivefold);}
        if self.key.halfmove>=150{return Some(End::SeventyFiveMove);}
        None
    }
    fn claim_condition(&self)->bool{self.repetitions()>=3||self.key.halfmove>=100}
    pub fn can_claim(&self)->bool{self.end().is_none()&&self.claim_condition()}
    fn move_effect(&self,m:ChessMove)->(Board,PositionKey,u32){
        let reset=self.board.piece_on(m.get_source())==Some(Piece::Pawn) ||
            self.board.piece_on(m.get_dest()).is_some();
        let board=self.board.make_move_new(m);
        let p=position_key(&board);
        let half=if reset{0}else{self.key.halfmove+1};
        (board,p,half)
    }
    fn claim_by(&self,p:&PositionKey,half:u32)->bool{
        half>=100 || self.counts.get(p).copied().unwrap_or(0)>=2
    }
    fn apply_in_place(&mut self,a:Action)->Result<(),String>{
        if self.end().is_some(){return Err("terminal game".into());}
        match a{
            Action::ClaimNow if self.claim_condition()=>{self.key.claimed=true;Ok(())}
            Action::Move(m)|Action::ClaimByMove(m)=>{
                if !MoveGen::new_legal(&self.board).any(|legal|legal==m){
                    return Err("illegal move".into());
                }
                let (board,p,half)=self.move_effect(m);
                if matches!(a,Action::ClaimByMove(_)){
                    if !self.claim_by(&p,half){return Err("intended move does not support claim".into());}
                    self.key.claimed=true;return Ok(());
                }
                self.key.halfmove=half;
                if self.board.side_to_move()==Color::Black{self.key.fullmove+=1;}
                self.board=board;
                *self.counts.entry(p.clone()).or_default()+=1;
                self.key.history.push(p);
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
        if self.claim_condition(){out.push(Action::ClaimNow);}
        for m in MoveGen::new_legal(&self.board){
            out.push(Action::Move(m));
            if !self.claim_condition() && (self.key.halfmove>=99 ||
                self.key.history.len()>=4) && {let (_,p,half)=self.move_effect(m);self.claim_by(&p,half)}{
                out.push(Action::ClaimByMove(m));
            }
        }
        out
    }
    fn successor(&self,m:&Action)->Self{self.try_action(*m).expect("generated legal action")}
}
/// Constant-size inverse receipt plus one appended history coordinate.
struct Undo{board:Board,half:u32,full:u32,claimed:bool,len:usize}
pub struct Session{state:HistoryChess,undo:Vec<Undo>}
impl Session{
    pub fn new(s:HistoryChess)->Self{Self{state:s,undo:vec![]}}
    pub fn current(&self)->&HistoryChess{&self.state}
    pub fn apply(&mut self,a:Action)->Result<(),String>{
        let old=Undo{board:self.state.board,half:self.state.key.halfmove,
            full:self.state.key.fullmove,claimed:self.state.key.claimed,len:self.state.key.history.len()};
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
        if self.state.key.history.len()>old.len{
            assert_eq!(self.state.key.history.len(),old.len+1);
            let p=self.state.key.history.pop().unwrap();
            let n=self.state.counts.get_mut(&p).expect("count index");
            *n-=1;if *n==0{self.state.counts.remove(&p);}
        }
        self.state.board=old.board;self.state.key.halfmove=old.half;
        self.state.key.fullmove=old.full;self.state.key.claimed=old.claimed;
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
            let mut expected=BTreeMap::new();
            for p in &s.key.history{*expected.entry(p.clone()).or_insert(0u32)+=1;}
            assert_eq!(s.counts,expected);
        }
        for _ in 0..3{for m in CYCLE{s.uci(m).unwrap();check(s.current());}}
        s.apply(Action::ClaimNow).unwrap();check(s.current());
        while s.undo(){check(s.current());}
        assert_eq!(s.current().state_key(),HistoryChess::start().state_key());
    }
    #[test]fn unknown_history_and_failed_move(){
        let mut s=Session::new(HistoryChess::from_fen(START_FEN).unwrap());
        assert!(!s.current().state_key().complete_history);
        let key=s.current().state_key().clone();
        assert!(s.uci("e2e5").is_err());assert_eq!(s.current().state_key(),&key);
    }
}
