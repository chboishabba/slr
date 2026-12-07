//! Reference adapter; history-dependent draws are deliberately not modeled.
//! Scope: legal-position transitions and finite-horizon material/checkmate value.
//! Rules dependency: jordanbray/chess 3.2.0, not an original DASHI move generator.
use chess::{Board,BoardStatus,ChessMove,Color,MoveGen,Piece};
use crate::{Game,LIMIT};
#[derive(Clone,Copy)]
pub struct Chess(pub Board);
impl Game for Chess {
    type Move=ChessMove;
    fn maximizing(&self)->bool{self.0.side_to_move()==Color::White}
    fn terminal(&self)->Option<i32>{
        match self.0.status(){
            BoardStatus::Ongoing=>None,
            BoardStatus::Stalemate=>Some(0),
            BoardStatus::Checkmate=>Some(if self.maximizing(){-LIMIT}else{LIMIT}),
        }
    }
    fn evaluate(&self)->i32{
        [(Piece::Pawn,100),(Piece::Knight,320),(Piece::Bishop,330),
         (Piece::Rook,500),(Piece::Queen,900)].iter().map(|(p,v)|{
            let bits=self.0.pieces(*p).0;
            let w=(bits&self.0.color_combined(Color::White).0).count_ones() as i32;
            let b=(bits&self.0.color_combined(Color::Black).0).count_ones() as i32;
            (w-b)* *v
         }).sum()
    }
    fn moves(&self)->Vec<ChessMove>{MoveGen::new_legal(&self.0).collect()}
    fn successor(&self,m:&ChessMove)->Self{Self(self.0.make_move_new(*m))}
}
pub fn perft(board:&Board,depth:u8)->u64{
    if depth==0{return 1;}
    MoveGen::new_legal(board).map(|m|perft(&board.make_move_new(m),depth-1)).sum()
}
#[cfg(test)]
mod tests{
    use super::*;
    use std::str::FromStr;
    #[test] fn start_perft(){
        let b=Board::default();
        for (d,n) in [1,20,400,8902,197281].into_iter().enumerate(){assert_eq!(perft(&b,d as u8),n);}
    }
    #[test] fn kiwipete(){
        let b=Board::from_str("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1").unwrap();
        for (d,n) in [1,48,2039,97862].into_iter().enumerate(){assert_eq!(perft(&b,d as u8),n);}
    }
    #[test] fn castling_projection_collision(){
        let a=Board::from_str("4k3/8/8/8/8/8/8/4K2R w K - 0 1").unwrap();
        let b=Board::from_str("4k3/8/8/8/8/8/8/4K2R w - - 0 1").unwrap();
        assert_eq!(a.combined(),b.combined());
        assert!(MoveGen::new_legal(&a).any(|m|m.to_string()=="e1g1"));
        assert!(!MoveGen::new_legal(&b).any(|m|m.to_string()=="e1g1"));
    }
}
