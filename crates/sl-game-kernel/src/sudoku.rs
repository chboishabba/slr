//! Sudoku as a maximizing finite constraint game. +1=solution, -1=dead end.
//! An existential value is not a uniqueness certificate.
use crate::Game;
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Sudoku([u8;81]);
impl Sudoku{
    pub fn new(cells:[u8;81])->Option<Self>{
        if cells.iter().any(|v|*v>9){return None;}
        let s=Self(cells);
        for i in 0..81 {
            if cells[i]!=0 && (s.allowed(i)&(1<<cells[i]))==0 {return None;}
        }
        Some(s)
    }
    pub fn cells(&self)->&[u8;81]{&self.0}
    fn allowed(&self,i:usize)->u16{
        let (r,c)=(i/9,i%9);let mut mask=0x3fe;
        for j in 0..81 {
            if i!=j && (j/9==r || j%9==c || (j/27==r/3 && (j%9)/3==c/3)) {
                mask&=!(1u16<<self.0[j]);
            }
        }
        mask
    }
    fn branch(&self)->Option<(usize,u16)>{
        (0..81).filter(|i|self.0[*i]==0).map(|i|(i,self.allowed(i)))
          .min_by_key(|(_,m)|m.count_ones())
    }
}
impl Game for Sudoku{
    type Move=(usize,u8);
    fn score_limit(&self)->i32{1}
    fn maximizing(&self)->bool{true}
    fn terminal(&self)->Option<i32>{
        match self.branch(){None=>Some(1),Some((_,0))=>Some(-1),_=>None}
    }
    fn evaluate(&self)->i32{0}
    fn moves(&self)->Vec<Self::Move>{
        match self.branch(){None=>vec![],Some((i,m))=>(1u8..=9).filter(|d|m&(1u16<<*d)!=0).map(|d|(i,d)).collect()}
    }
    fn successor(&self,m:&Self::Move)->Self{
        let (i,d)=*m;
        assert!(i<81 && self.0[i]==0 && (1..=9).contains(&d) && self.allowed(i)&(1u16<<d)!=0);
        let mut s=self.clone();s.0[i]=d;s
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn almost_solved(){
        let mut a=[0;81];for i in 0..81{a[i]=((i/9*3+i/27+i%9)%9+1) as u8;}
        let expected=a[80];a[80]=0;
        let s=Sudoku::new(a).unwrap();
        assert_eq!(s.moves(),vec![(80,expected)]);
        let r=crate::analyze(&s,1,2);
        assert_eq!(r.bounds,crate::Interval::exact(1));assert_eq!(r.certified,Some(0));
        assert_eq!(s.successor(&(80,expected)).terminal(),Some(1));
        a[0]=a[1];assert!(Sudoku::new(a).is_none());
    }
}
