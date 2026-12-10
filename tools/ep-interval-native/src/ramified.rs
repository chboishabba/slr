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


// Literal all-augmentation crosswalk. z=3*metric root, not a new metric.
// A=K F_coeff; B=3 F_full^-1[:,1:] J^-1 (old exact metric crosswalk).
// BA=9I-11^T, AB=9I, A1=0, 1^T B=0.
const CENSUS_A:[[i8;9];8]=[[-2,-2,-2,4,1,1,1,-2,1],[-5,-5,-2,7,1,4,1,-2,1],[-5,-8,-2,10,1,7,1,-5,1],[-4,-7,-1,8,2,5,-1,-4,2],[-4,-4,-1,5,2,5,-1,-4,2],[-2,-2,-2,4,1,4,-2,-2,1],[-1,-1,-1,2,2,2,-1,-1,-1],[-3,-3,0,6,0,3,0,-3,0]];
const CENSUS_B:[[i8;8];9]=[[1,-3,2,1,-2,1,0,-1],[1,0,-1,-2,1,1,0,2],[-2,0,-1,1,1,-2,0,2],[1,0,-1,1,-2,1,0,2],[1,0,-1,1,1,-2,3,-1],[-2,0,2,-2,1,1,0,-1],[1,0,2,-2,1,-2,0,-1],[-2,3,-1,1,-2,1,0,-1],[1,0,-1,1,1,1,-3,-1]];
fn population_numerators(mass:u64,z:RootVector)->Option<[i128;9]>{
    let mut n=[i128::from(mass);9];
    for i in 0..9{for j in 0..8{
        n[i]=n[i].checked_add(z[j].checked_mul(i128::from(CENSUS_B[i][j]))?)?;
    }}
    Some(n)
}
/// Which original root scale is carried by a quotient prefix.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum CensusScale{IntegralRoot,TripleRoot}
/// A prefix decides only integer compatibility, not nonnegativity or
/// original prime evidence. Integral roots need two digits per block;
/// triple roots need four. Short or malformed prefixes are refused.
pub fn census_prefix_integral(mass:u64,scale:CensusScale,digits:&[Digit])->Option<bool>{
    let n=match scale{CensusScale::IntegralRoot=>2,CensusScale::TripleRoot=>4};
    if digits.len()<n||digits.len()>MAX_DEPTH||digits.iter().flatten().any(|&d|d>=3){return None;}
    let p=RamifiedHistory{digits:digits[..n].to_vec(),tail:[0;8]};
    let mut z=p.root_coordinates()?;
    if scale==CensusScale::IntegralRoot{
        for x in &mut z{*x=x.checked_mul(3)?;}
    }
    Some(population_numerators(mass,z)?.iter().all(|x|x%9==0))
}
/// A SINGLE original actor on a source-admitted nine-bin census.
/// All six numerator matrices are 1 mod 3 entrywise. For incompatible
/// masses no integer output exists. For M=0 mod 3, the original
/// integral metric root's first two layers suffice. This shortcut
/// is NOT valid on an arbitrary already-transformed signed observation.
pub(crate) fn source_actor_integral(mass:u64,root:Option<RootVector>,a:Actor)->Option<bool>{
    if mass%3!=0{return Some(false);}
    let h=RamifiedHistory::from_root(root?,2)?;
    let d=transport_prefix(a,h.digits())?;
    census_prefix_integral(mass,CensusScale::IntegralRoot,&d)
}
/// Exact algebraic view of an admitted source, at every augmentation.
/// The private constructor is used by the original scoped section.
/// Signed actor outputs are observations, never new admitted sections.
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct ScaledCensusObservation{mass:u64,nonunit:u64,history:RamifiedHistory}
impl ScaledCensusObservation{
    pub(crate) fn from_counts(h:[u64;10],depth:usize)->Option<Self>{
        let mass=h[..9].iter().try_fold(0u64,|a,&b|a.checked_add(b))?;
        mass.checked_add(h[9])?;
        let mut z=[0i128;8];
        for i in 0..8{for j in 0..9{
            z[i]=z[i].checked_add(i128::from(CENSUS_A[i][j]).checked_mul(i128::from(h[j]))?)?;
        }}
        let history=RamifiedHistory::from_root(z,depth)?;
        Some(Self{mass,nonunit:h[9],history})
    }
    pub fn mass(&self)->u64{self.mass}
    pub fn nonunit_mass(&self)->u64{self.nonunit}
    /// This history is of THREE TIMES the original metric root.
    pub fn history(&self)->&RamifiedHistory{&self.history}
    pub fn numerators(&self)->Option<[i128;9]>{
        population_numerators(self.mass,self.history.root_coordinates()?)
    }
    /// Algebraic bins only. Neither these nor integer compatibility
    /// provide an exhausted prime receipt or authority to relabel source.
    pub fn nonnegative_bins(&self)->Option<[u64;10]>{
        let n=self.numerators()?;
        let mut h=[0u64;10];h[9]=self.nonunit;
        for i in 0..9{if n[i]%9!=0{return None;}h[i]=u64::try_from(n[i]/9).ok()?;}
        if h[..9].iter().try_fold(0u64,|a,&b|a.checked_add(b))?!=self.mass{return None;}
        Some(h)
    }
    pub fn transport(&self,a:Actor)->Option<Self>{
        Some(Self{mass:self.mass,nonunit:self.nonunit,history:self.history.transport(a)?})
    }
}
#[cfg(test)]
mod census_tests{
    use super::*;
    use crate::character_witness::{JointLedger,normalizer_numerators};
    #[test]fn all_mass_inverse_and_old_actor_parity(){
        let actors=[Actor::CentralA,Actor::CentralB,Actor::Normalizer,Actor::InverseA,Actor::InverseB,Actor::InverseN];
        for i in 0..9{for mass in 0..=9{
            let mut h=[0u64;10];h[i]=mass;h[9]=2;
            let v=ScaledCensusObservation::from_counts(h,4).unwrap();
            assert_eq!(v.nonnegative_bins(),Some(h));
            assert_eq!(census_prefix_integral(mass,CensusScale::TripleRoot,v.history().digits()),Some(true));
            let z=v.history().root_coordinates().unwrap();
            let ledger=JointLedger::from_counts(h).unwrap();
            if mass%3==0{assert_eq!(Some(z.map(|x|x/3)),ledger.metric_e8_coordinates());}
            else{assert!(ledger.metric_e8_coordinates().is_none());assert!(z.iter().any(|x|x%3!=0));}
            for (j,&a) in actors.iter().enumerate(){
                let y=v.transport(a).unwrap();
                let n=y.numerators().unwrap();
                assert_eq!(Some(n),normalizer_numerators(h,j%3,j>=3));
                assert_eq!(source_actor_integral(mass,ledger.metric_e8_coordinates(),a),Some(n.iter().all(|x|x%9==0)));
                assert_eq!(y.transport(a.inverse()).unwrap(),v);
                assert_eq!(census_prefix_integral(mass,CensusScale::TripleRoot,y.history().digits()),Some(n.iter().all(|x|x%9==0)));
            }
        }}
    }
    #[test]fn same_mass_source_prefix_collision(){
        let h0=[1,1,1,1,1,1,1,1,1,0];
        let h1=[1,0,2,0,2,1,2,1,0,0];
        let r0=JointLedger::from_counts(h0).unwrap().metric_e8_coordinates();
        let r1=JointLedger::from_counts(h1).unwrap().metric_e8_coordinates();
        assert_eq!(r0,Some([0;8]));
        assert_eq!(r1,Some([-1,-1,-1,-1,-1,-2,0,-1]));
        let d0=RamifiedHistory::from_root(r0.unwrap(),1).unwrap();
        let d1=RamifiedHistory::from_root(r1.unwrap(),1).unwrap();
        assert_eq!(d0.digits(),d1.digits());
        assert_eq!(source_actor_integral(9,r0,Actor::CentralA),Some(true));
        assert_eq!(source_actor_integral(9,r1,Actor::CentralA),Some(false));
        assert_eq!(normalizer_numerators(h1,0,false),Some([12,3,12,12,12,3,12,21,-6]));
    }
    #[test]fn prefix_depth_is_sharp(){
        let zero=RamifiedHistory::from_root([0;8],4).unwrap();
        let r=RamifiedHistory::from_root([2,1,2,1,1,1,0,1],4).unwrap();
        let z=RamifiedHistory::from_root([3,6,12,6,6,6,0,6],4).unwrap();
        assert_eq!(r.digits()[..1],zero.digits()[..1]);
        assert_eq!(z.digits()[..3],zero.digits()[..3]);
        assert_eq!(census_prefix_integral(0,CensusScale::IntegralRoot,&r.digits()[..1]),None);
        assert_eq!(census_prefix_integral(0,CensusScale::IntegralRoot,r.digits()),Some(false));
        assert_eq!(census_prefix_integral(0,CensusScale::TripleRoot,&z.digits()[..3]),None);
        assert_eq!(census_prefix_integral(0,CensusScale::TripleRoot,z.digits()),Some(false));
        assert_eq!(census_prefix_integral(0,CensusScale::TripleRoot,zero.digits()),Some(true));
    }
}
