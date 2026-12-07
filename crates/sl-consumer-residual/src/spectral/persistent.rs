//! Persistent numerical residual authority for an immutable represented chart.
//! Johl Brown / DASHI, ChatGPT-assisted; classical Cauchy–Schwarz and SHA-256.
//! In-memory trusted issuance only, not a signed external receipt or GPU gate.
use super::{R,finite,up,down,add_up,mul_up,sqrt_upper};
use sha2::{Digest,Sha256};

#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Generation {
    pub source: [u8;32],
    pub chart: [u8;32],
    pub state: u64,
    pub covector: u64,
}
#[derive(Debug,Clone)]
struct Sector {
    ex: f64, ew: f64, error: f64, commitment: [u8;32],
    issued: Generation,
}
#[derive(Debug,Clone)]
pub struct Certificate {
    generation: Generation,
    width: usize,
    sectors: [Sector;4],
}
#[derive(Debug,Clone,PartialEq)]
pub struct Decision {
    pub score: f64,
    pub error_upper: f64,
    pub tail_upper: f64,
    pub opened: Vec<usize>,
    pub coefficient_pairs_read: usize,
}
fn digest(g:&Generation,width:usize,p:usize,x:&[f64],w:&[f64])->[u8;32] {
    let mut h=Sha256::new();
    h.update(b"DASHI/SLR/spectral-sector/v1");
    h.update(g.source);h.update(g.chart);
    h.update(g.state.to_le_bytes());h.update(g.covector.to_le_bytes());
    h.update((width as u64).to_le_bytes());h.update((p as u64).to_le_bytes());
    for a in x.iter().chain(w){h.update(a.to_bits().to_le_bytes())}
    h.finalize().into()
}
fn energy(x:&[f64])->R<f64>{
    x.iter().try_fold(0.,|s,&v|add_up(s,mul_up(v.abs(),v.abs())?))
}
fn packet(x:&[f64],p:usize)->Vec<f64>{
    x.chunks_exact(8).flat_map(|a|[a[2*p],a[2*p+1]]).collect()
}
impl Certificate {
    /// One full source read at issuance. No raw coefficient retained in certificate.
    /// Owner must advance the generation on any chart/source/weight/state change.
    pub fn issue(generation:Generation,x:&[f64],w:&[f64])->R<Self>{
        if x.is_empty()||x.len()!=w.len()||x.len()%8!=0||x.len()>400000||
           x.iter().chain(w).any(|v|!v.is_finite()){return Err("invalid source field")}
        let mut sectors=Vec::with_capacity(4);
        for p in 0..4{
            let a=packet(x,p);let b=packet(w,p);
            let ex=energy(&a)?;let ew=energy(&b)?;
            let error=mul_up(sqrt_upper(ex)?,sqrt_upper(ew)?)?;
            sectors.push(Sector{ex,ew,error,commitment:digest(&generation,x.len(),p,&a,&b),issued:generation.clone()});
        }
        let sectors=sectors.try_into().map_err(|_|"sector count")?;
        Ok(Self{generation,width:x.len(),sectors})
    }

    /// Owner-authorized sector replacement. A true mask entry requires a
    /// complete replacement pair; false is the owner's explicit assertion
    /// that BOTH represented arrays in that sector are byte-identical.
    /// Not a cryptographic proof of unchanged source, and never infer the
    /// mask from a norm, a gradient, or a sample. The source owner must
    /// atomically publish the new snapshot, generation and exact mask.
    /// Source/chart identity changes require a new issuance.
    /// Build a successor without mutating the predecessor on any refusal.
    pub fn advance<F>(&self,previous:&Generation,next:Generation,changed:[bool;4],mut replace:F)->R<Self>
    where F:FnMut(usize)->R<(Vec<f64>,Vec<f64>)>{
        if previous!=&self.generation{return Err("stale replacement predecessor")}
        if next.source!=previous.source||next.chart!=previous.chart||
            next.state<previous.state||next.covector<previous.covector||
            (next.state==previous.state&&next.covector==previous.covector){
            return Err("invalid replacement generation")
        }
        let mut sectors=self.sectors.clone();
        for p in 0..4{
            if !changed[p]{continue}
            let (x,w)=replace(p)?;
            if x.len()!=self.width/4||w.len()!=self.width/4||
                x.iter().chain(&w).any(|v|!v.is_finite()){
                return Err("invalid replacement sector")
            }
            let ex=energy(&x)?;let ew=energy(&w)?;
            let error=mul_up(sqrt_upper(ex)?,sqrt_upper(ew)?)?;
            sectors[p]=Sector{ex,ew,error,commitment:digest(&next,self.width,p,&x,&w),issued:next.clone()};
        }
        Ok(Self{generation:next,width:self.width,sectors})
    }

    pub fn generation(&self)->&Generation{&self.generation}
    pub fn energies(&self)->[(f64,f64);4]{
        std::array::from_fn(|p|(self.sectors[p].ex,self.sectors[p].ew))
    }
    /// Provider opens only requested paired sectors. Hash matches the issued
    /// source bytes; current generation is supplied by the authoritative owner,
    /// not inferred from the provider. Old certificates must be discarded on
    /// update. A dishonest owner can misstate currentness; not a signature.
    /// Carry-forward commitments bind the exact unchanged bytes to their
    /// original issuance generation, after trusted advance validation.
    /// At most four callbacks. No hidden read of unopened coefficients.
    pub fn evaluate<F>(&self,current:&Generation,tolerance:f64,mut open:F)->R<Option<Decision>>
    where F:FnMut(usize)->R<(Vec<f64>,Vec<f64>)>{
        if current!=&self.generation{return Err("stale spectral generation")}
        if !tolerance.is_finite()||tolerance<0.{return Err("invalid tolerance")}
        let(mut lo,mut hi,mut score)=(0.,0.,0.);
        let mut opened=Vec::with_capacity(4);
        let mut pending=[true;4];
        loop{
            let tail=(0..4).filter(|&p|pending[p]).try_fold(0.,|s,p|add_up(s,self.sectors[p].error))?;
            let rounding=if lo==hi&&hi==score{0.}else{up((hi-score).max(score-lo).max(0.))?};
            let error=add_up(rounding,tail)?;
            if error<=tolerance{return Ok(Some(Decision{score,error_upper:error,tail_upper:tail,
                 coefficient_pairs_read:opened.len()*(self.width/8),opened}))}
            if tail==0. {return Ok(None)}
            let Some(p)=(0..4).filter(|&p|pending[p]).max_by(|&a,&b|
                self.sectors[a].error.total_cmp(&self.sectors[b].error).then_with(||b.cmp(&a)))
                else{return Ok(None)};
            let (x,w)=open(p)?;
            if x.len()!=self.width/4||w.len()!=self.width/4||
                x.iter().chain(&w).any(|v|!v.is_finite())||
                digest(&self.sectors[p].issued,self.width,p,&x,&w)!=self.sectors[p].commitment{
                    return Err("spectral opening mismatch")
                }
            for (&a,&b) in x.iter().zip(&w){
                if a==0.||b==0.{continue}
                let m=finite(a*b)?;
                lo=down(lo+down(m)?)?;hi=up(hi+up(m)?)?;
                score=finite(score+m)?;
            }
            pending[p]=false;opened.push(p);
        }
    }
}
/// Optional source-owner path. Raw represented bits are retained in the owner,
/// NOT in Certificate. The full new snapshot is paid before deriving a dirty
/// mask, so this is exact byte comparison, not a hash-only unchanged claim,
/// gradient inference, or sparse upstream acquisition. No GPU residency claim.
#[derive(Debug,Clone)]
pub struct OwnedSnapshot {
    certificate: Certificate,
    x: Vec<f64>,
    w: Vec<f64>,
}
impl OwnedSnapshot {
    pub fn issue(generation:Generation,x:Vec<f64>,w:Vec<f64>)->R<Self>{
        let certificate=Certificate::issue(generation,&x,&w)?;
        Ok(Self{certificate,x,w})
    }
    pub fn generation(&self)->&Generation{self.certificate.generation()}
    /// Both old arrays are owned, immutable, and compared exactly to the new
    /// represented arrays. Separate counters must advance if their respective
    /// bytes change. Signed zeros count as changes. No mutation on refusal.
    pub fn advance(&self,previous:&Generation,next:Generation,x:Vec<f64>,w:Vec<f64>)->R<(Self,[bool;4])>{
        if previous!=self.generation(){return Err("stale owned predecessor")}
        if next.source!=previous.source||next.chart!=previous.chart||
           next.state<previous.state||next.covector<previous.covector||
           (next.state==previous.state&&next.covector==previous.covector){
            return Err("invalid owned generation")
        }
        if x.len()!=self.x.len()||w.len()!=self.w.len()||
           x.iter().chain(&w).any(|v|!v.is_finite()){return Err("invalid owned replacement")}
        let mut changed=[false;4];
        let(mut state_changed,mut covector_changed)=(false,false);
        for i in 0..x.len(){
            let dx=x[i].to_bits()!=self.x[i].to_bits();
            let dw=w[i].to_bits()!=self.w[i].to_bits();
            state_changed|=dx;covector_changed|=dw;
            changed[(i%8)/2]|=dx||dw;
        }
        if (state_changed&&next.state==previous.state)||
           (covector_changed&&next.covector==previous.covector){
            return Err("owned bytes changed without corresponding generation")
        }
        let certificate=self.certificate.advance(previous,next,changed,|p|
            Ok((packet(&x,p),packet(&w,p))))?;
        Ok((Self{certificate,x,w},changed))
    }
    /// Native acquisition is from the owned immutable represented snapshot.
    /// Only requested pairs are materialized for scoring. The earlier full
    /// snapshot read and bit comparisons are not hidden from accounting.
    pub fn evaluate(&self,current:&Generation,tolerance:f64)->R<Option<Decision>>{
        self.certificate.evaluate(current,tolerance,|p|
            Ok((packet(&self.x,p),packet(&self.w,p))))
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn generation()->Generation{Generation{source:[3;32],chart:[9;32],state:1,covector:2}}
    #[test] fn selective_opening_and_stale_refusal(){
        let g=generation();let x=[1.,2.,0.,0.,0.,0.,0.,0.];let w=[3.,4.,5.,6.,7.,8.,9.,10.];
        let c=Certificate::issue(g.clone(),&x,&w).unwrap();
        let mut seen=vec![];
        let d=c.evaluate(&g,1e-9,|p|{seen.push(p);Ok((packet(&x,p),packet(&w,p)))}).unwrap().unwrap();
        assert_eq!(seen,[0]);assert_eq!(d.score,11.);assert_eq!(d.coefficient_pairs_read,1);
        let mut stale=g.clone();stale.state+=1;
        assert!(c.evaluate(&stale,1.,|_|panic!("stale read")).is_err());
        assert!(c.evaluate(&g,1e-9,|p|{let mut a=packet(&x,p);a[0]+=1.;Ok((a,packet(&w,p)))}).is_err());
        assert!(c.evaluate(&g,1e6,|_|panic!("unnecessary read")).unwrap().unwrap().opened.is_empty());
    }
    #[test] fn nonprefix_and_orthogonal_support(){
        let g=generation();let x=[0.,0.,0.,0.,2.,3.,1.,1.];let w=[3.,4.,1.,1.,5.,7.,0.,0.];
        let c=Certificate::issue(g.clone(),&x,&w).unwrap();
        let d=c.evaluate(&g,1e-9,|p|Ok((packet(&x,p),packet(&w,p)))).unwrap().unwrap();
        assert_eq!(d.opened,[2]);assert_eq!(d.score,31.);
        assert!(c.evaluate(&g,0.,|p|Ok((packet(&x,p),packet(&w,p)))).unwrap().is_none());
    }

    #[test] fn owned_exact_dirty_and_independent_generations(){
        let g=generation();let x=vec![1.,2.,0.,0.,3.,4.,0.,0.];let w=vec![1.;8];
        let c=OwnedSnapshot::issue(g.clone(),x.clone(),w.clone()).unwrap();
        let mut y=x.clone();y[4]=6.;y[5]=7.;y[6]=-0.;
        let mut v=w.clone();v[2]=2.;
        let mut n=g.clone();n.state+=1;n.covector+=1;
        let (d,dirty)=c.advance(&g,n.clone(),y.clone(),v.clone()).unwrap();
        assert_eq!(dirty,[false,true,true,true]);
        assert_eq!(d.certificate.sectors[0].commitment,c.certificate.sectors[0].commitment);
        assert_eq!(d.certificate.sectors[0].issued,g);
        assert_eq!(d.evaluate(&n,1e-8).unwrap().unwrap().score,16.);
        assert!(d.evaluate(&g,1e9).is_err());
        let mut bad=g.clone();bad.state+=1;
        assert!(c.advance(&g,bad,y.clone(),v.clone()).is_err());
        let mut bad=g.clone();bad.covector+=1;
        assert!(c.advance(&g,bad,y.clone(),v.clone()).is_err());
        let mut next=n.clone();next.state+=1;
        let (e,mask)=d.advance(&n,next.clone(),y.clone(),v.clone()).unwrap();
        assert_eq!(mask,[false;4]);
        assert_eq!(e.evaluate(&next,1e9).unwrap().unwrap().opened.len(),0);
        let mut other=next.clone();other.chart=[0;32];other.state+=1;
        assert!(e.advance(&next,other,y.clone(),v.clone()).is_err());
        let mut bad=y;bad[0]=f64::NAN;
        let mut next2=next.clone();next2.state+=1;
        assert!(e.advance(&next,next2,bad,v).is_err());
        assert_eq!(c.evaluate(&g,1e-8).unwrap().unwrap().score,10.);
    }

    #[test] fn atomic_changed_sector_successor(){
        let g=generation();
        let x=[1.,2.,0.,0.,3.,4.,0.,0.];
        let w=[1.;8];
        let c=Certificate::issue(g.clone(),&x,&w).unwrap();
        let mut next=g.clone();next.state+=1;
        let mut replacement=x;replacement[4]=6.;replacement[5]=7.;
        let mut seen=vec![];
        let d=c.advance(&g,next.clone(),[false,false,true,false],|p|{
            seen.push(p);Ok((packet(&replacement,p),packet(&w,p)))
        }).unwrap();
        assert_eq!(seen,[2]);
        assert_eq!(d.energies()[0],c.energies()[0]);
        assert_ne!(d.energies()[2],c.energies()[2]);
        assert_eq!(d.sectors[0].commitment,c.sectors[0].commitment);
        assert_eq!(d.sectors[0].issued,g);
        let q=d.evaluate(&next,1e-8,|p|Ok((packet(&replacement,p),packet(&w,p)))).unwrap().unwrap();
        assert_eq!(q.score,16.);
        assert!(d.evaluate(&g,1e9,|_|panic!("stale query read")).is_err());
        assert!(c.evaluate(&next,1e9,|_|panic!("future query read")).is_err());
        assert!(d.evaluate(&next,1e-8,|p|Ok((packet(&x,p),packet(&w,p)))).is_err());
        let mut invalid=next.clone();invalid.chart=[0;32];
        assert!(c.advance(&g,invalid,[true;4],|_|panic!("invalid chart read")).is_err());
        assert!(c.advance(&g,next.clone(),[true,true,false,false],|p|if p==0{
            Ok((packet(&replacement,p),packet(&w,p)))
        }else{Err("missing changed sector")}).is_err());
        // Failure leaves the predecessor and its commitments intact.
        assert_eq!(c.evaluate(&g,1e-8,|p|Ok((packet(&x,p),packet(&w,p)))).unwrap().unwrap().score,10.);
    }
}
