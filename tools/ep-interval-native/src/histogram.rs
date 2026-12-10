//! Exact histogram admission from complete, independently replayed public intervals.
//! No transform or field certification: the existing V3 consumer retains that role.
use crate::{Int, journal::{Prefix, Scope, ReplayError}};
use num_integer::Integer;
use num_traits::ToPrimitive;

pub const MAX_MODULUS:usize=4096;
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Histogram { modulus:usize, lo:Int, hi:Int, bins:Vec<u64> }
impl Histogram {
    fn empty(modulus:usize,lo:&Int,hi:&Int)->Result<Self,ReplayError>{
        if modulus==0||modulus>MAX_MODULUS{return Err(ReplayError::Budget);}
        Scope::new(Int::from(modulus),Int::from(0),lo.clone(),hi.clone())?;
        Ok(Self{modulus,lo:lo.clone(),hi:hi.clone(),bins:vec![0;modulus]})
    }
    /// The unrestricted prefix must cover the same independent interval.
    pub fn unrestricted(modulus:usize,lo:&Int,hi:&Int,p:&Prefix)->Result<Self,ReplayError>{
        let mut h=Self::empty(modulus,lo,hi)?;
        if p.scope()!=&Scope::new(Int::from(1),Int::from(0),lo.clone(),hi.clone())?||!p.complete(){
            return Err(ReplayError::Scope);
        }
        let q=Int::from(modulus);
        for n in p.primes(){
            let a=n.mod_floor(&q).to_usize().ok_or(ReplayError::Scope)?;
            h.bins[a]+=1;
        }
        Ok(h)
    }
    /// All residues, including nonunits, must appear exactly once and be exhausted.
    pub fn residues(modulus:usize,lo:&Int,hi:&Int,ps:&[Prefix])->Result<Self,ReplayError>{
        let mut h=Self::empty(modulus,lo,hi)?;
        if ps.len()!=modulus{return Err(ReplayError::Scope);}
        let mut seen=vec![false;modulus];
        for p in ps{
            let s=p.scope();
            let a=s.residue().to_usize().ok_or(ReplayError::Scope)?;
            if a>=modulus||seen[a]||s.modulus()!=&Int::from(modulus)||s.lo()!=lo||s.hi()!=hi{
                return Err(ReplayError::Scope);
            }
            h.bins[a]=p.exact_count().ok_or(ReplayError::Sequence)? as u64;
            seen[a]=true;
        }
        Ok(h)
    }
    /// Exact adjacent-interval census, not addition of EP lower counts.
    /// Both operands were independently exhausted before admission.
    /// No prime or Fourier evaluation during this composition.
    pub fn compose(&self,right:&Self)->Result<Self,ReplayError>{
        if self.modulus!=right.modulus || self.hi!=right.lo{
            return Err(ReplayError::Scope);
        }
        let bins=self.bins.iter().zip(&right.bins).map(|(a,b)|
            a.checked_add(*b).ok_or(ReplayError::Budget))
            .collect::<Result<Vec<_>,_>>()?;
        Ok(Self{modulus:self.modulus,lo:self.lo.clone(),hi:right.hi.clone(),bins})
    }
    /// Compare a complete fold against independent caller scope.
    pub fn compose_chain(modulus:usize,lo:&Int,hi:&Int,sections:&[Self])
        ->Result<Self,ReplayError>{
        let mut it=sections.iter();
        let first=it.next().ok_or(ReplayError::Scope)?.clone();
        let result=it.try_fold(first,|a,b|a.compose(b))?;
        if result.modulus!=modulus || &result.lo!=lo || &result.hi!=hi{
            return Err(ReplayError::Scope);
        }
        Ok(result)
    }
    /// Exact divisor rechart from admitted INTEGER bins, not from a
    /// field coefficient or a unit-only spectrum. Scope is unchanged.
    /// A finer or unrelated modulus cannot be recovered from this carrier.
    pub fn coarsen(&self,q:usize)->Result<Self,ReplayError>{
        if q==0||self.modulus%q!=0{return Err(ReplayError::Scope);}
        let mut out=Self::empty(q,&self.lo,&self.hi)?;
        for (a,&n) in self.bins.iter().enumerate(){
            let i=a%q;
            out.bins[i]=out.bins[i].checked_add(n).ok_or(ReplayError::Budget)?;
        }
        Ok(out)
    }
    pub fn modulus(&self)->usize{self.modulus}
    pub fn interval(&self)->(&Int,&Int){(&self.lo,&self.hi)}
    pub fn bins(&self)->&[u64]{&self.bins}
}
