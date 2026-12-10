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
// Four projective lines in the dual of F3^2, one representative
// per conjugate pair. Row-major joint phase label 3*i+j.
pub(crate) const LINES:[(usize,usize);4]=[(1,0),(0,1),(1,1),(1,2)];
fn line_phase(l:usize,i:usize,j:usize)->usize{
    (LINES[l].0*i+LINES[l].1*j)%3
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct JointLedger{mass:u64,blocks:[[i128;2];4],nonunit:u64}
impl JointLedger{
    pub(crate) fn from_counts(h:[u64;10])->Option<Self>{
        let mass=h[..9].iter().try_fold(0u64,|a,&b|a.checked_add(b))?;
        mass.checked_add(h[9])?;
        let mut blocks=[[0;2];4];
        for l in 0..4{
            let mut b=[0u64;3];
            for i in 0..3{for j in 0..3{b[line_phase(l,i,j)]+=h[3*i+j];}}
            blocks[l]=[i128::from(b[0])-i128::from(b[1]),i128::from(b[0])-i128::from(b[2])];
        }
        let ledger=Self{mass,blocks,nonunit:h[9]};
        if ledger.recover()?!=h{return None;}Some(ledger)
    }
    fn recover(self)->Option<[u64;10]>{
        self.mass.checked_add(self.nonunit)?;
        let mut b=[[0u64;4];4];
        for l in 0..4{
            b[l]=CubicLedger::from_coordinates(self.mass,self.blocks[l][0],self.blocks[l][1],self.nonunit)?.counts();
        }
        let mut h=[0u64;10];h[9]=self.nonunit;
        for i in 0..3{for j in 0..3{
            let sum=(0..4).map(|l|i128::from(b[l][line_phase(l,i,j)])).sum::<i128>();
            let n=sum-i128::from(self.mass);
            if n%3!=0{return None;}
            h[3*i+j]=u64::try_from(n/3).ok()?;
        }}
        if h[..9].iter().try_fold(0u64,|a,&b|a.checked_add(b))?!=self.mass{return None;}
        Some(h)
    }
    pub(crate) fn counts(self)->[u64;10]{self.recover().expect("private admitted joint ledger")}
    pub(crate) fn coordinates(self)->(u64,[[i128;2];4],u64){(self.mass,self.blocks,self.nonunit)}
    pub(crate) fn compose(self,r:Self)->Option<Self>{
        let a=self.counts();let b=r.counts();let mut h=[0;10];
        for i in 0..10{h[i]=a[i].checked_add(b[i])?;}
        Self::from_counts(h)
    }
    // Re-evaluate any of the nine joint characters at a certified root.
    pub(crate) fn evaluate(self,k:usize,t:usize,p:u64,z:u64)->Option<u64>{
        if k>=3||t>=3{return None;}
        if k==0&&t==0{return Some(self.mass%p);}
        for (l,&(a,b)) in LINES.iter().enumerate(){
            for sign in 1..=2{if (a*sign%3,b*sign%3)==(k,t){
                let [u,v]=self.blocks[l];
                let c=CubicLedger::from_coordinates(self.mass,u,v,self.nonunit)?;
                return Some((if sign==1{c}else{c.conjugate()}).evaluate(p,z));
            }}
        }None
    }
    // Coefficient chart of original E8 donor: four (a,b) pairs
    // with a=v,b=v-u. Literal decodeZ from pinned 50fbcea2,
    // T5E8DirectionalLatticeExact. Coordinate bridge, not an isometry.
    /// Divide the four Eisenstein coefficients by lambda=1-w only
    /// on the genuine mass-zero mod 3 fibre. This gives the ternary
    /// tetracode coordinates, not an unqualified E8 isometry.
    pub(crate) fn ramified_blocks(self)->Option<[[i128;2];4]>{
        if self.mass%3!=0{return None;}
        let mut out=[[0;2];4];
        for l in 0..4{
            let [u,v]=self.blocks[l];let a=v;let b=v-u;
            if (2*a-b)%3!=0||(a+b)%3!=0{return None;}
            out[l]=[(2*a-b)/3,(a+b)/3];
        }
        let c=out.map(|[a,b]|(a+b).rem_euclid(3));
        if c[2]!=(c[0]+c[1])%3||c[3]!=(c[0]+2*c[1])%3{return None;}
        Some(out)
    }
    /// Metric-compatible original E8 root-basis coordinates.
    /// K=3 P D^-2. The tetracode/ramification admission is retained.
    pub(crate) fn metric_e8_coordinates(self)->Option<[i128;8]>{
        self.ramified_blocks()?;
        const K:[[i8;8];8]=[[-2,2,1,-1,-1,1,0,0],[-4,4,1,-2,-1,1,-1,1],[-5,6,2,-4,-1,1,-1,1],[-4,5,1,-3,-1,1,0,1],[-3,4,0,-2,-1,1,0,0],[-2,3,0,-1,0,1,0,0],[-1,2,0,0,0,0,0,0],[-2,3,1,-2,-1,1,-1,1]];
        let mut f=[0i128;8];
        for l in 0..4{let [u,v]=self.blocks[l];f[2*l]=v;f[2*l+1]=v-u;}
        let mut out=[0i128;8];
        for i in 0..8{
            let n=(0..8).map(|j|i128::from(K[i][j])*f[j]).sum::<i128>();
            if n%3!=0{return None;}out[i]=n/3;
        }
        Some(out)
    }
    pub(crate) fn e8_coordinates(self)->[i128;8]{
        let mut x=[0;8];
        for l in 0..4{let [u,v]=self.blocks[l];x[2*l]=v;x[2*l+1]=v-u;}
        let [a,b,c,d,e,f,g,h]=x;
        [a-b-d,-b+c-2*d-f+h,-2*b-2*d+e-2*f+h,-b-2*d-f+g,
         -b-d-f,-b-d,-d,-b-d-f+h]
    }
}
// Exact numerator matrices 9U on the corrected metric crosswalk.
// Generated from the pinned original donor by check_joint_normalizer_reference.py.
// NOT a histogram admission or an action on prime labels.
pub(crate) const NORMALIZER_NUM:[[[i8;9];9];3]=[[[-2,4,7,1,-2,1,1,1,-2],[7,4,-2,1,-2,1,1,1,-2],[4,1,4,-2,4,-2,-2,-2,4],[1,-2,1,4,1,4,4,-5,1],[-2,4,-2,1,7,1,1,1,-2],[1,-2,1,4,1,4,-5,4,1],[1,-2,1,4,1,-5,4,4,1],[1,-2,1,-5,1,4,4,4,1],[-2,4,-2,1,-2,1,1,1,7]],[[-2,4,4,1,4,-5,1,1,1],[4,1,1,-2,1,1,-2,7,-2],[4,1,1,-2,1,1,-2,-2,7],[-2,-5,4,1,4,4,1,1,1],[-2,4,4,1,-5,4,1,1,1],[4,1,1,7,1,1,-2,-2,-2],[1,-2,-2,4,-2,-2,4,4,4],[4,1,1,-2,1,1,7,-2,-2],[-2,4,-5,1,4,4,1,1,1]],[[-2,1,1,-2,4,1,1,7,-2],[1,4,4,1,-2,-5,4,1,1],[1,4,-5,1,-2,4,4,1,1],[-2,1,1,7,4,1,1,-2,-2],[4,-2,-2,4,1,-2,-2,4,4],[1,-5,4,1,-2,4,4,1,1],[1,4,4,1,-2,4,-5,1,1],[7,1,1,-2,4,1,1,-2,-2],[-2,1,1,-2,4,1,1,-2,7]]];
pub(crate) fn normalizer_numerators(h:[u64;10],actor:usize,inverse:bool)->Option<[i128;9]>{
    let m=NORMALIZER_NUM.get(actor)?;
    let mut out=[0i128;9];
    for i in 0..9{for j in 0..9{
        let k=if inverse{m[j][i]}else{m[i][j]};
        out[i]+=i128::from(k)*i128::from(h[j]);
    }}
    Some(out)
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
    pub(crate) fn joint_labels(&self,k:u32,t:u32)->Option<Vec<u8>>{
        let a=self.cubic_labels(k)?;let b=self.cubic_labels(t)?;
        let mut seen=[false;9];let mut labels=Vec::with_capacity(self.q);
        for (i,j) in a.into_iter().zip(b){
            if i==3&&j==3{labels.push(9);}
            else if i<3&&j<3{let l=3*i+j;seen[l as usize]=true;labels.push(l);}
            else{return None;}
        }
        // Surjectivity excludes dependent pairs, even for empty bins.
        seen.into_iter().all(|x|x).then_some(labels)
    }
    pub(crate) fn joint_ledger(&self,bins:&[u64],k:u32,t:u32)->Option<(Vec<u8>,JointLedger)>{
        if bins.len()!=self.q{return None;}
        let labels=self.joint_labels(k,t)?;
        let mut h=[0u64;10];
        for (&l,&n) in labels.iter().zip(bins){h[l as usize]=h[l as usize].checked_add(n)?;}
        Some((labels,JointLedger::from_counts(h)?))
    }
    pub(crate) fn joint_evaluate(&self,k:u32,t:u32,labels:&[u8],ledger:JointLedger,a:usize,b:usize)->Option<u64>{
        if self.joint_labels(k,t)?.as_slice()!=labels{return None;}
        ledger.evaluate(a,b,self.p,self.powers[(self.order/3) as usize])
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
    fn joint_four_blocks_and_dependent_refusal(){
        let h=[1,2,3,4,5,6,7,8,9,10];
        let l=JointLedger::from_counts(h).unwrap();
        assert_eq!(l.counts(),h);
        assert!(l.ramified_blocks().is_some());
        assert!(l.metric_e8_coordinates().is_some());
        let z=JointLedger::from_counts([3,0,0,0,0,0,0,0,0,0]).unwrap().metric_e8_coordinates().unwrap();
        let norm=2*z.iter().map(|a|a*a).sum::<i128>()-2*[(0,1),(1,2),(2,3),(3,4),(4,5),(5,6),(2,7)].iter().map(|&(a,b)|z[a]*z[b]).sum::<i128>();
        assert_eq!(norm,8);
        assert!(JointLedger::from_counts([1,0,0,0,0,0,0,0,0,0]).unwrap().ramified_blocks().is_none());
        let w=Witness::new(63,73,6,9,vec![6,6],vec![29,10],
            (0..36).map(|i|mul(pow(29,i%6,63),pow(10,i/6,63),63) as u32).collect()).unwrap();
        assert!(w.joint_labels(2,4).is_none());
        let bins=(0..63).map(|i|i as u64%2).collect::<Vec<_>>();
        let (labels,j)=w.joint_ledger(&bins,2,12).unwrap();
        for a in 0..3{for b in 0..3{
            assert_eq!(w.joint_evaluate(2,12,&labels,j,a,b),w.direct(&bins,(2*a+12*b) as u32));
        }}
        assert_eq!(j.compose(j).unwrap().counts(),j.counts().map(|x|2*x));
        let [a,b,c,d,e,f,g,h]=l.e8_coordinates();
        let encoded=[a-f,-f+g,b-g-h,-g,c-e-h,-e+f,d-e-g,-e+h];
        let (_,blocks,_)=l.coordinates();
        for i in 0..4{assert_eq!([encoded[2*i],encoded[2*i+1]],[blocks[i][1],blocks[i][1]-blocks[i][0]]);}
    }
    #[test]
    fn normalizer_signed_not_census(){
        for (a,m) in NORMALIZER_NUM.iter().enumerate(){
            for i in 0..9{
                assert_eq!(m[i].iter().map(|&x|i32::from(x)).sum::<i32>(),9);
                for j in 0..9{
                    assert_eq!((0..9).map(|k|i32::from(m[i][k])*i32::from(m[j][k])).sum::<i32>(),if i==j{81}else{0});
                }
            }
            let h=[3,0,0,0,0,0,0,0,0,0];
            let y=normalizer_numerators(h,a,false).unwrap();
            assert_eq!(y.iter().sum::<i128>(),27);
            assert!(y.iter().any(|&x|x<0));
            assert!(y.iter().any(|&x|x%9!=0));
            let z=normalizer_numerators([1;10],a,true).unwrap();
            assert_eq!(z,[9;9]);
        }
    }
    #[test]
    fn metric_history_intertwines_signed_population(){
        use crate::ramified::{Actor,RamifiedHistory};
        let actors=[Actor::CentralA,Actor::CentralB,Actor::Normalizer,Actor::InverseA,Actor::InverseB,Actor::InverseN];
        // K=3PD^-2, independently applied to signed denominator-nine
        // populations. This checks the old signed path vs the new root path,
        // without attempting to re-admit the rational population.
        const K:[[i8;8];8]=[[-2,2,1,-1,-1,1,0,0],[-4,4,1,-2,-1,1,-1,1],[-5,6,2,-4,-1,1,-1,1],[-4,5,1,-3,-1,1,0,1],[-3,4,0,-2,-1,1,0,0],[-2,3,0,-1,0,1,0,0],[-1,2,0,0,0,0,0,0],[-2,3,1,-2,-1,1,-1,1]];
        for i in 0..9{
            let mut h=[0u64;10];h[i]=3;h[9]=7;
            let ledger=JointLedger::from_counts(h).unwrap();
            let root=ledger.metric_e8_coordinates().unwrap();
            let hist=RamifiedHistory::from_root(root,12).unwrap();
            for (j,&actor) in actors.iter().enumerate(){
                let y=normalizer_numerators(h,j%3,j>=3).unwrap();
                let mut f=[0i128;8];
                for l in 0..4{
                    let mut b=[0i128;3];
                    for x in 0..9{b[line_phase(l,x/3,x%3)]+=y[x];}
                    f[2*l]=b[0]-b[2];f[2*l+1]=b[1]-b[2];
                }
                let expected=hist.transport(actor).unwrap().root_coordinates().unwrap();
                for k in 0..8{
                    let n=(0..8).map(|l|i128::from(K[k][l])*f[l]).sum::<i128>();
                    assert_eq!(n,27*expected[k]);
                }
            }
            assert_eq!(ledger.counts(),h);
        }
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
