//! Independent literal finite character evaluation on the actual exported
//! CRT chart. No FFT, planner, prime discovery or new field authority.
//! Field primality is admitted by the original V3 certificate replay.
fn gcd(mut a:usize,mut b:usize)->usize{
    while b!=0{let r=a%b;a=b;b=r;}a
}
fn mul(a:u64,b:u64,p:u64)->u64{((a as u128*b as u128)%p as u128) as u64}
fn pow(mut a:u64,mut n:u64,p:u64)->u64{
    let mut r=1;
    while n!=0{if n&1!=0{r=mul(r,a,p);}a=mul(a,a,p);n>>=1;}
    r
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct Witness{
    q:usize,p:u64,order:u32,root:u64,
    radix:Vec<u32>,generators:Vec<u32>,residues:Vec<u32>,powers:Vec<u64>,
}
/// Exact integer C3 carrier, with separate nonunit mass. The two
/// differences are the existing pleccative synthesis chart (p-n,p-t).
/// Not a general histogram, field certificate, or ordered history.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct CubicLedger{mass:u64,u:i128,v:i128,nonunit:u64}
impl CubicLedger{
    pub(crate) fn from_counts(b:[u64;4])->Option<Self>{
        let mass=b[0].checked_add(b[1])?.checked_add(b[2])?;
        mass.checked_add(b[3])?;
        Self::from_coordinates(mass,i128::from(b[0])-i128::from(b[1]),
            i128::from(b[0])-i128::from(b[2]),b[3])
    }
    fn from_coordinates(mass:u64,u:i128,v:i128,nonunit:u64)->Option<Self>{
        mass.checked_add(nonunit)?;
        let n=i128::from(mass).checked_add(u)?.checked_add(v)?;
        if n%3!=0{return None;}
        let a=n/3;
        let b=a.checked_sub(u)?;
        let c=a.checked_sub(v)?;
        let (a,b,c)=(u64::try_from(a).ok()?,u64::try_from(b).ok()?,u64::try_from(c).ok()?);
        if a.checked_add(b)?.checked_add(c)?!=mass{return None;}
        Some(Self{mass,u,v,nonunit})
    }
    pub(crate) fn coordinates(self)->(u64,i128,i128,u64){(self.mass,self.u,self.v,self.nonunit)}
    pub(crate) fn counts(self)->[u64;4]{
        let a=(i128::from(self.mass)+self.u+self.v)/3;
        [a as u64,(a-self.u) as u64,(a-self.v) as u64,self.nonunit]
    }
    pub(crate) fn compose(self,right:Self)->Option<Self>{
        Self::from_coordinates(self.mass.checked_add(right.mass)?,
            self.u.checked_add(right.u)?,self.v.checked_add(right.v)?,
            self.nonunit.checked_add(right.nonunit)?)
    }
    pub(crate) fn conjugate(self)->Self{Self{u:self.v,v:self.u,..self}}
    // T(a+b*w)=(a-b,a); here a=v and b=v-u. The witness
    // supplies a certified field and its exact order-three root.
    fn evaluate(self,p:u64,z:u64)->u64{
        let p=i128::from(p);
        let a=self.v.rem_euclid(p) as u64;
        let b=(self.v-self.u).rem_euclid(p) as u64;
        ((u128::from(a)+u128::from(mul(b,z,p as u64)))%p as u128) as u64
    }
}
impl Witness{
    pub(crate) fn new(q:usize,p:u64,order:u32,root:u64,radix:Vec<u32>,
        generators:Vec<u32>,residues:Vec<u32>)->Option<Self>{
        if q==0||q>4096||p<3||order==0||order>4096||root==0||root>=p||
           (p-1)%u64::from(order)!=0||radix.len()!=generators.len()||radix.len()>16||
           residues.is_empty()||residues.len()>q{return None;}
        // Verify exact primary phase order, not merely root^order=1.
        let mut powers=Vec::with_capacity(order as usize);let mut x=1;
        for i in 0..order{
            if i!=0&&x==1{return None;}
            powers.push(x);x=mul(x,root,p);
        }
        if x!=1{return None;}
        let mut n=1usize;
        for (&m,&g) in radix.iter().zip(&generators){
            if m<2||order%m!=0||g as usize>=q||gcd(g as usize,q)!=1{return None;}
            n=n.checked_mul(m as usize)?;
            if n>q||pow(g as u64,m as u64,q as u64)!=1%q as u64{return None;}
        }
        if n!=residues.len(){return None;}
        let mut seen=vec![false;q];
        // Re-enumerate the literal mixed-radix product using modular
        // exponentiation, not the original iterative CRT chart builder.
        for (i,&a) in residues.iter().enumerate(){
            if a as usize>=q||seen[a as usize]||gcd(a as usize,q)!=1{return None;}
            let mut k=i;let mut v=1%q as u64;
            for (&m,&g) in radix.iter().zip(&generators){
                v=mul(v,pow(g as u64,(k%m as usize) as u64,q as u64),q as u64);
                k/=m as usize;
            }
            if k!=0||v!=a as u64{return None;}
            seen[a as usize]=true;
        }
        if (0..q).any(|a|seen[a]!=(gcd(a,q)==1)){return None;}
        Some(Self{q,p,order,root,radix,generators,residues,powers})
    }
    pub(crate) fn coordinates(&self)->(&[u32],&[u32],&[u32]){
        (&self.radix,&self.generators,&self.residues)
    }
    fn exponent(&self,i:usize,mode:u32)->u64{
        let(mut j,mut k,mut exponent)=(i as u64,u64::from(mode),0u64);
        for &m in &self.radix{
            let m=u64::from(m);
            exponent=(exponent+(u64::from(self.order)/m)*(j%m)*(k%m))%u64::from(self.order);
            j/=m;k/=m;
        }
        exponent
    }
    // Label each actual residue, not its local mixed-radix array index.
    // 3 is the separate nonunit fibre. Require exact character order 3.
    pub(crate) fn cubic_labels(&self,mode:u32)->Option<Vec<u8>>{
        if mode as usize>=self.residues.len()||self.order%3!=0{return None;}
        let step=u64::from(self.order/3);
        let mut labels=vec![3u8;self.q];let mut nontrivial=false;
        for (i,&a) in self.residues.iter().enumerate(){
            let e=self.exponent(i,mode);
            if e%step!=0{return None;}
            let phase=(e/step) as u8;
            nontrivial|=phase!=0;labels[a as usize]=phase;
        }
        nontrivial.then_some(labels)
    }
    pub(crate) fn cubic_ledger(&self,bins:&[u64],mode:u32)->Option<(Vec<u8>,CubicLedger)>{
        if bins.len()!=self.q{return None;}
        let labels=self.cubic_labels(mode)?;
        let mut counts=[0u64;4];
        for (&label,&n) in labels.iter().zip(bins){
            let i=label as usize;counts[i]=counts[i].checked_add(n)?;
        }
        Some((labels,CubicLedger::from_counts(counts)?))
    }
    pub(crate) fn cubic_evaluate(&self,mode:u32,labels:&[u8],ledger:CubicLedger)->Option<u64>{
        if self.cubic_labels(mode)?.as_slice()!=labels{return None;}
        Some(ledger.evaluate(self.p,self.powers[(self.order/3) as usize]))
    }
    pub(crate) fn direct(&self,bins:&[u64],mode:u32)->Option<u64>{
        if bins.len()!=self.q||mode as usize>=self.residues.len()||
            bins.iter().any(|&v|v>=self.p){return None;}
        let mut total=0u64;
        for (i,&a) in self.residues.iter().enumerate(){
            let exponent=self.exponent(i,mode);
            let term=mul(bins[a as usize],self.powers[exponent as usize],self.p);
            total=((total as u128+term as u128)%self.p as u128) as u64;
        }
        Some(total)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn exact_noncyclic_chart_and_phase_refusals(){
        // U(8)=C2 x C2, with actual CRT generator order 7,5.
        let w=Witness::new(8,17,2,16,vec![2,2],vec![7,5],vec![1,7,5,3]).unwrap();
        let h=[1,2,3,4,0,5,0,6];
        assert_eq!((0..4).map(|k|w.direct(&h,k).unwrap()).collect::<Vec<_>>(),vec![0,14,16,12]);
        let left=[1,2,3,0,0,0,0,6];let right=[0,0,0,4,0,5,0,0];
        for k in 0..4{
            assert_eq!((w.direct(&left,k).unwrap()+w.direct(&right,k).unwrap())%17,w.direct(&h,k).unwrap());
        }
        assert!(Witness::new(8,17,2,1,vec![2,2],vec![7,5],vec![1,7,5,3]).is_none());
        assert!(Witness::new(8,17,4,16,vec![2,2],vec![7,5],vec![1,7,5,3]).is_none());
        assert!(Witness::new(8,17,2,16,vec![2,2],vec![7,5],vec![1,5,7,3]).is_none());
        assert!(Witness::new(8,17,2,16,vec![2,2],vec![7,7],vec![1,7,7,1]).is_none());
        assert!(Witness::new(8,17,2,16,vec![2],vec![7],vec![1,7]).is_none());
        assert!(w.direct(&h,4).is_none());
    }
    #[test]
    fn cubic_ledger_reopens_and_retains_orientation(){
        let a=CubicLedger::from_counts([0,3,0,2]).unwrap();
        let b=CubicLedger::from_counts([2,0,1,2]).unwrap();
        assert_eq!(a.coordinates(),(3,-3,0,2));
        assert_eq!(a.evaluate(7,2),b.evaluate(7,2));
        assert_eq!((a.evaluate(13,3),b.evaluate(13,3)),(9,11));
        assert_eq!(a.conjugate().counts(),[0,0,3,2]);
        assert_eq!(a.conjugate().conjugate(),a);
        assert_eq!(a.compose(b).unwrap().counts(),[2,3,1,4]);
        assert!(CubicLedger::from_coordinates(3,1,0,0).is_none());
        assert!(CubicLedger::from_coordinates(0,3,0,0).is_none());
        assert!(CubicLedger::from_counts([u64::MAX,1,0,0]).is_none());
        assert_eq!(CubicLedger::from_counts([u64::MAX,0,0,0]).unwrap().counts(),[u64::MAX,0,0,0]);
        let old=Witness::new(7,7,6,3,vec![6],vec![3],vec![1,3,2,6,4,5]).unwrap();
        let new=Witness::new(7,13,6,4,vec![6],vec![3],vec![1,3,2,6,4,5]).unwrap();
        let h=[2,0,0,3,0,0,0];
        let (labels,ledger)=old.cubic_ledger(&h,2).unwrap();
        assert_eq!(ledger,a);
        assert_eq!(old.cubic_evaluate(2,&labels,ledger),old.direct(&h,2));
        assert_eq!(new.cubic_evaluate(2,&labels,ledger),new.direct(&h,2));
        assert_eq!(new.cubic_evaluate(4,&labels,ledger),None);
        assert!(old.cubic_labels(0).is_none());assert!(old.cubic_labels(1).is_none());
        let conjugate=labels.iter().map(|&x|match x{1=>2,2=>1,_=>x}).collect::<Vec<_>>();
        assert_eq!(new.cubic_evaluate(4,&conjugate,ledger.conjugate()),new.direct(&h,4));
    }
    #[test]
    fn trivial_chart_and_wide_modular_product(){
        let w=Witness::new(1,17,1,1,vec![],vec![],vec![0]).unwrap();
        assert_eq!(w.direct(&[16],0),Some(16));
        let p=18446744073709551557u64;
        assert_eq!(mul(p-1,p-1,p),1);
        let w=Witness::new(3,p,2,p-1,vec![2],vec![2],vec![1,2]).unwrap();
        assert_eq!(w.direct(&[0,p-1,p-2],1),Some(1));
    }
}
