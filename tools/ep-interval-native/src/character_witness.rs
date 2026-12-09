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
    pub(crate) fn direct(&self,bins:&[u64],mode:u32)->Option<u64>{
        if bins.len()!=self.q||mode as usize>=self.residues.len()||
            bins.iter().any(|&v|v>=self.p){return None;}
        let mut total=0u64;
        for (i,&a) in self.residues.iter().enumerate(){
            let(mut j,mut k,mut exponent)=(i as u64,u64::from(mode),0u64);
            for &m in &self.radix{
                let m=u64::from(m);
                exponent=(exponent+(u64::from(self.order)/m)*(j%m)*(k%m))%u64::from(self.order);
                j/=m;k/=m;
            }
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
    fn trivial_chart_and_wide_modular_product(){
        let w=Witness::new(1,17,1,1,vec![],vec![],vec![0]).unwrap();
        assert_eq!(w.direct(&[16],0),Some(16));
        let p=18446744073709551557u64;
        assert_eq!(mul(p-1,p-1,p),1);
        let w=Witness::new(3,p,2,p-1,vec![2],vec![2],vec![1,2]).unwrap();
        assert_eq!(w.direct(&[0,p-1,p-2],1),Some(1));
    }
}
