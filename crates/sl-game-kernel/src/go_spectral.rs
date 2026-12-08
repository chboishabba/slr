//! Exact integer-scaled nonperiodic graph heat polynomial and sparse
//! signed-delta transport. Distinct finite-horizon leaf evaluator, not
//! a certified territory/true-game score or trained neural evaluator.
use crate::{Game,go::{Go,GoKey,Color,Move,Error},dag::DagGame,resources::Allocation,resource_graph::ResourceNode};
use std::sync::Arc;
const STEPS:usize=4;
const SCALE:i64=4096; // 8^4
fn neighbours(n:usize,p:usize)->impl Iterator<Item=usize>{
    let x=p%n;let y=p/n;
    [x.checked_sub(1).map(|_|p-1),(x+1<n).then_some(p+1),
        y.checked_sub(1).map(|_|p-n),(y+1<n).then_some(p+n)].into_iter().flatten()
}
fn sign(c:Option<Color>)->i64{match c{Some(Color::Black)=>1,Some(Color::White)=>-1,None=>0}}
fn stencil(n:usize,u:&[i64])->Vec<i64>{
    (0..n*n).map(|p|8*u[p]+neighbours(n,p).map(|q|u[q]-u[p]).sum::<i64>()).collect()
}
fn dense(n:usize,mut u:Vec<i64>)->Vec<i64>{
    for _ in 0..STEPS{u=stencil(n,&u);}u
}
#[derive(Debug)]
struct HeatKernel{n:usize,columns:Vec<Vec<(usize,i64)>>}
impl HeatKernel{
    fn new(n:usize)->Self{
        let columns=(0..n*n).map(|p|{
            let mut e=vec![0;n*n];e[p]=1;
            dense(n,e).into_iter().enumerate().filter(|(_,x)|*x!=0).collect()
        }).collect();
        Self{n,columns}
    }
}
impl ResourceNode for HeatKernel{
    fn allocation(&self)->Allocation{
        use std::mem::size_of;
        Allocation{address:self as *const Self as usize,bytes:size_of::<Self>()+
            self.columns.capacity()*size_of::<Vec<(usize,i64)>>()+
            self.columns.iter().map(|c|c.capacity()*size_of::<(usize,i64)>()).sum::<usize>()}
    }
    fn children<'a>(&'a self,_:&mut Vec<&'a dyn ResourceNode>){}
}
#[derive(Clone,Debug)]
pub struct StrategicGo{state:Go,field:[i64;361],kernel:Arc<HeatKernel>}
impl StrategicGo{
    pub fn new(state:Go)->Self{
        let kernel=Arc::new(HeatKernel::new(state.size()));Self::with_kernel(state,kernel)
    }
    fn with_kernel(state:Go,kernel:Arc<HeatKernel>)->Self{
        assert_eq!(state.size(),kernel.n);
        let n=state.size();let mut field=[0;361];
        field[..n*n].copy_from_slice(&dense(n,(0..n*n).map(|p|sign(state.at(p))).collect()));
        Self{state,field,kernel}
    }
    pub fn state(&self)->&Go{&self.state}
    pub fn field(&self)->&[i64]{&self.field[..self.state.size()*self.state.size()]}
    pub fn denominator(&self)->i64{SCALE}
    pub fn rebase(&self,state:Go)->Self{Self::with_kernel(state,self.kernel.clone())}
    /// Transport the field to an admitted rule successor (including undo).
    /// The complete signed dirty inventory is independently compared with
    /// the actual old/new cells before the sparse operator is applied.
    pub(crate) fn transport_to(&self,state:Go,changed:&[usize])->Result<Self,&'static str>{
        let n=self.state.size();
        if state.size()!=n||state.komi2()!=self.state.komi2(){return Err("Go spectral identity mismatch");}
        let actual:Vec<_>=(0..n*n).filter(|&p|self.state.at(p)!=state.at(p)).collect();
        if actual!=changed{return Err("incomplete or noncanonical Go signed delta");}
        Ok(self.apply_signed_delta(state,changed))
    }
    fn apply_signed_delta(&self,state:Go,changed:&[usize])->Self{
        let n=self.state.size();let mut field=self.field;
        for &p in changed{
            let d=sign(state.at(p))-sign(self.state.at(p));
            for &(q,w) in &self.kernel.columns[p]{field[q]+=d*w;}
        }
        let next=Self{state,field,kernel:self.kernel.clone()};
        debug_assert_eq!(next.field(),dense(n,(0..n*n).map(|p|sign(next.state.at(p))).collect()).as_slice());
        next
    }
    pub fn try_play(&self,m:Move)->Result<Self,Error>{
        let mut state=self.state.clone();let receipt=state.play(m)?;
        // A legal native receipt supplies exactly the signed cell support.
        Ok(self.apply_signed_delta(state,&receipt.changed_points()))
    }
    /// Explicit bounded heuristic: stones contribute +/-2 half-points;
    /// empty points contribute clipped signed heat, not ownership.
    /// Quantize only the final sum, preserving colour antisymmetry.
    pub fn strategic_value(&self)->i32{
        let mut scaled=0i64;
        for (p,&u) in self.field().iter().enumerate(){
            scaled+=match self.state.at(p){
                Some(c)=>2*SCALE*sign(Some(c)),
                None=>2*(4*u).clamp(-SCALE,SCALE)
            };
        }
        let v=(scaled/SCALE)as i32-self.state.komi2();
        assert!(v.abs()<=self.state.score_limit());v
    }
}
impl Game for StrategicGo{
    type Move=Move;
    fn score_limit(&self)->i32{self.state.score_limit()}
    fn maximizing(&self)->bool{self.state.maximizing()}
    fn terminal(&self)->Option<i32>{self.state.terminal()}
    fn evaluate(&self)->i32{self.strategic_value()}
    fn moves(&self)->Vec<Move>{self.state.moves()}
    fn successor(&self,m:&Move)->Self{self.try_play(*m).expect("legal move")}
}
impl DagGame for StrategicGo{
    type Key=GoKey;
    fn action_key(&self)->Self::Key{self.state.oriented_key()}
    fn allocations(&self)->Vec<Allocation>{let mut out=self.state.allocations();out.push(self.kernel.allocation());out}
    fn resource_roots(&self)->Vec<&dyn ResourceNode>{let mut out=self.state.resource_roots();out.push(self.kernel.as_ref());out}
    fn acquisition_priorities(&self,moves:&[Move])->Vec<i32>{self.state.geometry_priorities(moves)}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn sparse_signed_delta_matches_dense_and_score_range(){
        let mut s=StrategicGo::new(Go::new(3,1).unwrap());
        for m in [Move::Place(1),Move::Place(4),Move::Place(3),Move::Pass,Move::Place(5),Move::Pass,Move::Place(7)]{
            let next=s.try_play(m).unwrap();let reference=next.rebase(next.state.clone());
            assert_eq!(next.field(),reference.field());assert_eq!(next.evaluate(),reference.evaluate());
            assert!(next.field().iter().all(|v|v.abs()<=SCALE));s=next;
        }
        assert_eq!(s.state.at(4),None);
    }
    #[test]fn impulse_mass_and_support(){
        for n in 2..=19{let k=HeatKernel::new(n);
            for (p,c) in k.columns.iter().enumerate(){
                assert_eq!(c.iter().map(|(_,v)|v).sum::<i64>(),SCALE);
                assert!(c.iter().all(|(q,v)|*v>0&&p.abs_diff(*q)<=n*STEPS&&
                    (p%n).abs_diff(*q%n)+(p/n).abs_diff(*q/n)<=STEPS));
            }
        }
    }
}
