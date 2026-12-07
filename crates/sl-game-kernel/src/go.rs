//! Go rules kernel: area score, positional superko, no suicide, pass exempt.
//! Two passes end play; score the board as played (no dead-stone adjudication).
use crate::Game;
use std::sync::Arc;

#[derive(Clone,Copy,Debug,PartialEq,Eq,Default)]
struct Bits([u64;6]);
impl Bits {
    fn has(self,p:usize)->bool { self.0[p/64] & (1u64<<(p%64)) != 0 }
    fn add(&mut self,p:usize) { self.0[p/64] |= 1u64<<(p%64); }
    fn remove(&mut self,p:usize) { self.0[p/64] &= !(1u64<<(p%64)); }
    fn count(self)->i32 { self.0.iter().map(|w|w.count_ones() as i32).sum() }
    fn first(self)->Option<usize> { self.0.iter().enumerate().find(|(_,w)|**w!=0).map(|(i,w)|64*i+w.trailing_zeros() as usize) }
    fn union(self,b:Self)->Self { Self(std::array::from_fn(|i|self.0[i]|b.0[i])) }
    fn minus(self,b:Self)->Self { Self(std::array::from_fn(|i|self.0[i]&!b.0[i])) }
    fn empty(self)->bool {self.first().is_none()}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Color { Black, White }
impl Color { fn other(self)->Self {match self {Self::Black=>Self::White,Self::White=>Self::Black}} }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Move { Place(usize), Pass }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error { Size, Komi, Terminal, OutOfBounds, Occupied, Suicide, Repetition, WrongReceipt }
#[derive(Clone,Copy,Debug,PartialEq,Eq,Default)]
struct Board { black:Bits, white:Bits }
impl Board {
    fn stones(self,c:Color)->Bits {match c {Color::Black=>self.black,Color::White=>self.white}}
    fn stones_mut(&mut self,c:Color)->&mut Bits {match c {Color::Black=>&mut self.black,Color::White=>&mut self.white}}
    fn occupied(self)->Bits {self.black.union(self.white)}
}
fn neighbors(n:usize,p:usize)->impl Iterator<Item=usize>{
    let x=p%n;let y=p/n;
    [if x>0{Some(p-1)}else{None},if x+1<n{Some(p+1)}else{None},
     if y>0{Some(p-n)}else{None},if y+1<n{Some(p+n)}else{None}].into_iter().flatten()
}
fn component(n:usize,allowed:Bits,p:usize)->Bits{
    let mut seen=Bits::default();let mut pending=Bits::default();
    seen.add(p);pending.add(p);
    while let Some(i)=pending.first(){pending.remove(i);
        for j in neighbors(n,i){if allowed.has(j)&&!seen.has(j){seen.add(j);pending.add(j);}}
    }
    seen
}
fn boundary(n:usize,g:Bits)->Bits{
    let mut work=g;let mut out=Bits::default();
    while let Some(p)=work.first(){work.remove(p);for j in neighbors(n,p){out.add(j);}}
    out.minus(g)
}
fn liberties(n:usize,b:Board,g:Bits)->Bits{boundary(n,g).minus(b.occupied())}
#[derive(Debug)]
struct History { board:Board, previous:Option<Arc<History>> }
impl History {
    fn contains(&self,b:Board)->bool{
        let mut h=Some(self);
        while let Some(node)=h{if node.board==b{return true;}h=node.previous.as_deref();}
        false
    }
}
#[derive(Clone,Debug)]
pub struct Go { n:usize, board:Board, turn:Color, passes:u8, komi2:i32, history:Arc<History> }
/// Opaque exact inverse delta. The receiver checks the successor and lineage
/// before consuming this receipt. A pass does not append repetition history.
#[derive(Debug)]
pub struct Receipt {
    mv:Move, captured:Bits, old_passes:u8, old_history:Arc<History>,
    after_history:Arc<History>, after_board:Board, after_turn:Color,
    after_passes:u8,n:usize,komi2:i32,
}
impl Go {
    pub fn new(n:usize,komi2:i32)->Result<Self,Error>{
        if !(2..=19).contains(&n){return Err(Error::Size);}
        if !(-100..=100).contains(&komi2){return Err(Error::Komi);}
        let board=Board::default();
        Ok(Self{n,board,turn:Color::Black,passes:0,komi2,history:Arc::new(History{board,previous:None})})
    }
    pub fn size(&self)->usize{self.n}
    pub fn turn(&self)->Color{self.turn}
    pub fn consecutive_passes(&self)->u8{self.passes}
    pub fn at(&self,p:usize)->Option<Color>{
        if p>=self.n*self.n{return None;}
        if self.board.black.has(p){Some(Color::Black)}else if self.board.white.has(p){Some(Color::White)}else{None}
    }
    pub fn group_liberties(&self,p:usize)->Option<i32>{
        let c=self.at(p)?;Some(liberties(self.n,self.board,component(self.n,self.board.stones(c),p)).count())
    }
    fn candidate(&self,m:Move)->Result<(Board,Bits),Error>{
        if self.passes>=2{return Err(Error::Terminal);}
        let Move::Place(p)=m else{return Ok((self.board,Bits::default()));};
        if p>=self.n*self.n{return Err(Error::OutOfBounds);}
        if self.board.occupied().has(p){return Err(Error::Occupied);}
        let mut b=self.board;b.stones_mut(self.turn).add(p);
        let enemy=self.turn.other();let mut captured=Bits::default();
        // Collect each incident enemy component before removing any of them.
        for q in neighbors(self.n,p){
            if b.stones(enemy).has(q)&&!captured.has(q){
                let g=component(self.n,b.stones(enemy),q);
                if liberties(self.n,b,g).empty(){captured=captured.union(g);}
            }
        }
        *b.stones_mut(enemy)=b.stones(enemy).minus(captured);
        let own=component(self.n,b.stones(self.turn),p);
        if liberties(self.n,b,own).empty(){return Err(Error::Suicide);}
        if self.history.contains(b){return Err(Error::Repetition);}
        Ok((b,captured))
    }
    pub fn play(&mut self,m:Move)->Result<Receipt,Error>{
        let (b,captured)=self.candidate(m)?;
        let old_history=self.history.clone();let old_passes=self.passes;
        self.board=b;self.turn=self.turn.other();
        match m{
            Move::Pass=>self.passes+=1,
            Move::Place(_)=>{self.passes=0;self.history=Arc::new(History{board:b,previous:Some(old_history.clone())});}
        }
        Ok(Receipt{mv:m,captured,old_passes,old_history,after_history:self.history.clone(),
            after_board:b,after_turn:self.turn,after_passes:self.passes,n:self.n,komi2:self.komi2})
    }
    pub fn reopen(&mut self,r:Receipt)->Result<(),Error>{
        if self.n!=r.n||self.komi2!=r.komi2||self.board!=r.after_board||self.turn!=r.after_turn||
            self.passes!=r.after_passes||!Arc::ptr_eq(&self.history,&r.after_history){return Err(Error::WrongReceipt);}
        let mover=self.turn.other();
        if let Move::Place(p)=r.mv{
            self.board.stones_mut(mover).remove(p);
            *self.board.stones_mut(self.turn)=self.board.stones(self.turn).union(r.captured);
        }
        self.turn=mover;self.passes=r.old_passes;self.history=r.old_history;
        Ok(())
    }
    /// Twice the black-minus-white area score, minus twice komi.
    /// Empty components touching both colors or neither are neutral.
    pub fn area_score2(&self)->i32{
        let b=self.board;let mut empty=Bits::default();
        for p in 0..self.n*self.n{if !b.occupied().has(p){empty.add(p);}}
        let mut score=b.black.count()-b.white.count();
        while let Some(p)=empty.first(){
            let region=component(self.n,empty,p);empty=empty.minus(region);
            let border=boundary(self.n,region);
            let black=border.minus(b.black)!=border;
            let white=border.minus(b.white)!=border;
            if black&&!white{score+=region.count();}else if white&&!black{score-=region.count();}
        }
        2*score-self.komi2
    }
}
impl Game for Go {
    type Move=Move;
    fn score_limit(&self)->i32{2*(self.n*self.n) as i32+self.komi2.abs()}
    fn maximizing(&self)->bool{self.turn==Color::Black}
    fn terminal(&self)->Option<i32>{(self.passes>=2).then(||self.area_score2())}
    // Intentionally weak, bounded nonterminal estimator; NOT certified territory.
    fn evaluate(&self)->i32{2*(self.board.black.count()-self.board.white.count())-self.komi2}
    fn moves(&self)->Vec<Move>{
        if self.passes>=2{return vec![];}
        (0..self.n*self.n).map(Move::Place).filter(|m|self.candidate(*m).is_ok()).chain(std::iter::once(Move::Pass)).collect()
    }
    fn successor(&self,m:&Move)->Self{let mut s=self.clone();s.play(*m).expect("legal move");s}
}
#[cfg(test)]
mod tests{
    use super::*;
    fn fixture(n:usize,black:&[usize],white:&[usize],turn:Color)->Go{
        let mut s=Go::new(n,0).unwrap();
        for &p in black{s.board.black.add(p);}
        for &p in white{s.board.white.add(p);}
        s.turn=turn;s.history=Arc::new(History{board:s.board,previous:None});s
    }
    #[test] fn capture_and_reopen(){
        let mut s=fixture(3,&[1,3,5],&[4],Color::Black);
        let old=s.clone();assert_eq!(s.group_liberties(4),Some(1));
        let r=s.play(Move::Place(7)).unwrap();assert_eq!(s.at(4),None);
        assert_eq!(s.group_liberties(7),Some(3));s.reopen(r).unwrap();
        assert_eq!(s.board,old.board);assert_eq!(s.turn,old.turn);
        assert!(Arc::ptr_eq(&s.history,&old.history));
    }
    #[test] fn ko_and_pass_exemption(){
        let mut s=fixture(5,&[7,11,17],&[12,8,14,18],Color::Black);
        let r=s.play(Move::Place(13)).unwrap();
        assert_eq!(s.at(12),None);assert_eq!(s.group_liberties(13),Some(1));
        assert_eq!(s.play(Move::Place(12)).unwrap_err(),Error::Repetition);
        let p=s.play(Move::Pass).unwrap();let q=s.play(Move::Pass).unwrap();
        assert!(s.terminal().is_some());assert!(s.moves().is_empty());
        s.reopen(q).unwrap();s.reopen(p).unwrap();s.reopen(r).unwrap();
        assert_eq!(s.at(12),Some(Color::White));
    }
    #[test] fn suicide_is_atomic(){
        let mut s=fixture(3,&[1,3,5,7],&[],Color::White);let old=s.clone();
        assert_eq!(s.play(Move::Place(4)).unwrap_err(),Error::Suicide);
        assert_eq!(s.board,old.board);assert_eq!(s.turn,old.turn);
        assert!(Arc::ptr_eq(&s.history,&old.history));
    }
    #[test] fn scoring_and_edges(){
        let s=fixture(3,&[1,3,5,7],&[],Color::Black);assert_eq!(s.area_score2(),18);
        let t=fixture(3,&[0],&[8],Color::Black);assert_eq!(t.area_score2(),0);
        assert_eq!(neighbors(3,2).collect::<Vec<_>>(),vec![1,5]);
        assert_eq!(Go::new(19,15).unwrap().moves().len(),362);
    }
    #[test] fn foreign_receipt_refused(){
        let mut a=Go::new(3,0).unwrap();let mut b=Go::new(3,0).unwrap();
        let r=a.play(Move::Place(0)).unwrap();b.play(Move::Place(0)).unwrap();
        assert_eq!(b.reopen(r),Err(Error::WrongReceipt));
    }
    #[test] fn reachable_history_collision(){
        let mut a=Go::new(2,0).unwrap();let mut b=Go::new(2,0).unwrap();
        for m in [Move::Pass,Move::Place(1)]{a.play(m).unwrap();}
        for m in [Move::Place(0),Move::Place(1),Move::Place(2),Move::Pass,Move::Place(3),Move::Place(1)]{b.play(m).unwrap();}
        assert_eq!(a.board,b.board);assert_eq!(a.turn,b.turn);assert_eq!(a.passes,b.passes);
        assert!(a.play(Move::Place(0)).is_ok());
        assert_eq!(b.play(Move::Place(0)).unwrap_err(),Error::Repetition);
    }
    #[test] fn retained_frontier_weld(){
        let s=Go::new(2,1).unwrap();let exact=crate::analyze(&s,3,10000);
        let mut f=crate::frontier::Frontier::new(s,3);f.refine(10000);
        assert!(exact.bounds.is_exact());assert_eq!(f.bounds(),exact.bounds);
        assert!(f.certified().is_some());
    }
}
