//! Signed original E8 ramified history, not prime-census admission.
//! Donors: T5E8RamifiedHistoryExact 88b4128f, T5E8NormalizerHistoryExact
//! 2990316f, GeometricFourierRamifiedDigitInductionExact cb1d0586.
//! Original root basis is the metric crosswalk, NOT raw decodeZ of census.
pub type RootVector = [i128;8];
pub type Digit = [u8;4];
pub const MAX_DEPTH:usize=64;
type Mat=[[i8;8];8];
const SMITH:Mat=[[1,0,0,0,0,-1,0,0],[1,0,0,0,0,-2,1,0],[0,1,0,0,0,0,-1,-1],[0,1,0,0,0,0,-2,-1],[0,0,1,0,-1,0,0,-1],[0,0,1,0,-2,1,0,-1],[0,0,0,1,-1,0,-1,0],[0,0,0,1,-2,0,-1,1]];
const UNSMITH:Mat=[[2,-1,1,-1,0,0,0,0],[1,-1,3,-2,1,-1,-1,1],[2,-2,2,-2,3,-2,-1,1],[1,-1,2,-2,1,-1,1,0],[1,-1,1,-1,1,-1,0,0],[1,-1,1,-1,0,0,0,0],[0,0,1,-1,0,0,0,0],[1,-1,1,-1,1,-1,-1,1]];
// S X S^-1 in literal donor Smith chart; A,B,N,A^-1,B^-1.
const ACT:[Mat;5]=[
[[1,0,0,0,0,0,0,0],[0,1,0,0,0,0,0,0],[0,0,1,0,0,0,0,0],[0,0,0,1,0,0,0,0],[-2,1,1,0,1,-1,-1,1],[-3,1,0,1,3,-2,-3,2],[0,0,-1,1,1,-1,0,0],[0,0,-3,2,3,-2,0,0]],
[[0,0,1,0,0,0,0,0],[0,0,0,1,0,0,0,0],[2,-1,0,0,1,0,-1,0],[3,-1,0,0,0,1,0,-1],[1,0,0,0,0,0,0,0],[0,1,0,0,0,0,0,0],[1,0,0,0,0,0,1,-1],[0,1,0,0,0,0,3,-2]],
[[0,0,0,0,-2,1,0,0],[0,0,0,0,-3,2,0,0],[0,0,-2,1,0,0,1,-1],[0,0,-3,2,0,0,0,-1],[-2,1,0,0,0,0,0,0],[-3,2,0,0,0,0,0,0],[0,0,0,0,0,0,-1,0],[0,0,0,0,0,0,-3,1]],
[[1,0,0,0,0,0,0,0],[0,1,0,0,0,0,0,0],[0,0,1,0,0,0,0,0],[0,0,0,1,0,0,0,0],[0,0,1,0,0,0,-2,1],[0,0,0,1,0,0,-3,1],[1,-1,-1,1,2,-1,-2,1],[3,-2,-3,2,3,-1,-3,1]],
[[0,0,0,0,1,0,0,0],[0,0,0,0,0,1,0,0],[1,0,0,0,0,0,0,0],[0,1,0,0,0,0,0,0],[0,0,1,0,0,0,-2,1],[0,0,0,1,0,0,-3,1],[0,0,0,0,2,-1,-2,1],[0,0,0,0,3,-1,-3,1]]];
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Actor{CentralA,CentralB,Normalizer,InverseA,InverseB,InverseN}
impl Actor{
    fn index(self)->usize{match self{Self::CentralA=>0,Self::CentralB=>1,Self::Normalizer|Self::InverseN=>2,Self::InverseA=>3,Self::InverseB=>4}}
    pub fn inverse(self)->Self{match self{Self::CentralA=>Self::InverseA,Self::CentralB=>Self::InverseB,Self::Normalizer=>Self::InverseN,Self::InverseA=>Self::CentralA,Self::InverseB=>Self::CentralB,Self::InverseN=>Self::Normalizer}}
    fn reversing(self)->bool{matches!(self,Self::Normalizer|Self::InverseN)}
}
fn mv(m:&Mat,x:RootVector)->Option<RootVector>{
    let mut out=[0i128;8];
    for i in 0..8{for j in 0..8{out[i]=out[i].checked_add(x[j].checked_mul(i128::from(m[i][j]))?)?;}}
    Some(out)
}
fn add(x:RootVector,y:RootVector)->Option<RootVector>{let mut z=[0;8];for i in 0..8{z[i]=x[i].checked_add(y[i])?;}Some(z)}
fn lift(d:Digit)->RootVector{std::array::from_fn(|i|i128::from(d[i/2]))}
fn lam(x:RootVector)->Option<RootVector>{
    let mut z=[0;8];for i in (0..8).step_by(2){z[i]=x[i+1];z[i+1]=x[i+1].checked_sub(x[i])?.checked_mul(3)?;}Some(z)
}
fn twist(x:RootVector)->Option<RootVector>{
    // T=2I-L=-W^2; T^6=I, in the original Smith chart.
    let mut z=[0;8];for i in (0..8).step_by(2){z[i]=x[i].checked_mul(2)?.checked_sub(x[i+1])?;z[i+1]=x[i].checked_mul(3)?.checked_sub(x[i+1])?;}Some(z)
}
fn at(a:Actor,x:RootVector,depth:usize)->Option<RootVector>{
    let mut y=mv(&ACT[a.index()],x)?;
    if a.reversing(){for _ in 0..depth%6{y=twist(y)?;}}Some(y)
}
fn split(x:RootVector)->Option<(Digit,RootVector)>{
    let mut d=[0;4];let mut q=[0;8];
    for i in 0..4{let a=x[2*i];let b=x[2*i+1];let t=b.rem_euclid(3);d[i]=t as u8;
        q[2*i+1]=a.checked_sub(t)?;q[2*i]=q[2*i+1].checked_sub(b.div_euclid(3))?;}
    Some((d,q))
}
fn carry(a:Actor,ds:&[Digit])->Option<(Vec<Digit>,RootVector)>{
    if ds.len()>MAX_DEPTH||ds.iter().flatten().any(|&d|d>=3){return None;}
    let mut c=[0;8];let mut out=Vec::with_capacity(ds.len());
    for (i,&d) in ds.iter().enumerate(){let (e,next)=split(add(c,at(a,lift(d),i)?)?)?;out.push(e);c=next;}
    Some((out,c))
}
/// Quotient-only action; cannot recover the omitted fine tail or census.
pub fn transport_prefix(a:Actor,ds:&[Digit])->Option<Vec<Digit>>{Some(carry(a,ds)?.0)}
/// Exact signed root-lattice chart, with arbitrary retained integer tail.
/// Private fields prevent invalid digits. No source or prime authority.
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct RamifiedHistory{digits:Vec<Digit>,tail:RootVector}
impl RamifiedHistory{
    pub fn from_root(x:RootVector,depth:usize)->Option<Self>{
        if depth>MAX_DEPTH{return None;}
        let mut tail=mv(&SMITH,x)?;let mut digits=Vec::with_capacity(depth);
        for _ in 0..depth{let(d,t)=split(tail)?;digits.push(d);tail=t;}
        Some(Self{digits,tail})
    }
    pub fn digits(&self)->&[Digit]{&self.digits}
    /// Fine tail in original Smith coordinates, NOT original root basis.
    pub fn smith_tail(&self)->RootVector{self.tail}
    pub fn root_coordinates(&self)->Option<RootVector>{
        let mut x=self.tail;
        for &d in self.digits.iter().rev(){x=add(lift(d),lam(x)?)?;}
        mv(&UNSMITH,x)
    }
    /// Exact streaming carry transport; retains tail, not a digitwise
    /// permutation. Refuses overflow without mutating source history.
    pub fn transport(&self,a:Actor)->Option<Self>{
        let (digits,c)=carry(a,&self.digits)?;
        let tail=add(c,at(a,self.tail,self.digits.len())?)?;
        Some(Self{digits,tail})
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    const ACTORS:[Actor;6]=[Actor::CentralA,Actor::CentralB,Actor::Normalizer,Actor::InverseA,Actor::InverseB,Actor::InverseN];
    #[test]fn history_and_actor(){
        let x=[-99,21,0,17,-3,1,1024,-999];
        for n in [0,1,2,3,6,12,24,64]{
            let h=RamifiedHistory::from_root(x,n).unwrap();
            assert_eq!(h.root_coordinates(),Some(x));
            for a in ACTORS{
                let y=h.transport(a).unwrap();
                let direct=mv(&UNSMITH,at(a,mv(&SMITH,x).unwrap(),0).unwrap()).unwrap();
                assert_eq!(y,RamifiedHistory::from_root(direct,n).unwrap());
                assert_eq!(y.transport(a.inverse()).unwrap(),h);
                assert_eq!(transport_prefix(a,h.digits()).unwrap(),y.digits().to_vec());
                assert_eq!(transport_prefix(a,&h.digits()[..n/2]).unwrap(),y.digits()[..n/2].to_vec());
            }
        }
        assert!(RamifiedHistory::from_root(x,MAX_DEPTH+1).is_none());
        assert!(RamifiedHistory::from_root([i128::MIN;8],1).is_none());
        assert!(transport_prefix(Actor::CentralA,&[[3,0,0,0]]).is_none());
    }
    #[test]fn quotient_81(){
        for a in ACTORS{let mut seen=std::collections::BTreeSet::new();
            for i in 0..81u8{let d=[i%3,(i/3)%3,(i/9)%3,i/27];seen.insert(transport_prefix(a,&[d]).unwrap()[0]);}
            assert_eq!(seen.len(),81);
        }
    }
}
