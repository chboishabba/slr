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
/// Exact pair-preserving signed permutation of the represented lanes.
/// Each entry maps a destination lane to a source lane (low 3 bits),
/// with sign flip in bit 3. The same action applies to every block and
/// both represented arrays. This is not arbitrary C30 complex rotation.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct PairActor([u8;8]);
impl PairActor {
    pub fn new(lanes:[u8;8])->R<Self>{
        let mut seen=0u8;
        for &v in &lanes{
            if v>=16{return Err("invalid actor lane")}
            let bit=1u8<<(v&7);
            if seen&bit!=0{return Err("duplicate actor lane")}
            seen|=bit;
        }
        for p in 0..4{
            if (lanes[2*p]&7)/2!=(lanes[2*p+1]&7)/2{return Err("actor splits sector")}
        }
        Ok(Self(lanes))
    }
    pub const IDENTITY:Self=Self([0,1,2,3,4,5,6,7]);
    pub const QUARTER:Self=Self([9,0,11,2,13,4,15,6]);
    pub const ANTIPODAL:Self=Self([8,9,10,11,12,13,14,15]);
    pub const CONJUGATE:Self=Self([0,9,2,11,4,13,6,15]);
    /// Apply self then after. All signs are bit flips, no floating arithmetic.
    pub fn then(self,after:Self)->Self{
        Self(std::array::from_fn(|i|self.0[(after.0[i]&7) as usize]^(after.0[i]&8)))
    }
    pub fn inverse(self)->Self{
        let mut a=[0;8];
        for (i,&v) in self.0.iter().enumerate(){a[(v&7) as usize]=(i as u8)|(v&8)}
        Self(a)
    }
    fn canonical_sector(self,p:usize)->usize{((self.0[2*p]&7)/2) as usize}
    fn logical_sector(self,p:usize)->usize{self.inverse().canonical_sector(p)}
    fn sign(v:f64,lane:u8)->f64{f64::from_bits(v.to_bits()^(((lane&8) as u64)<<60))}
    /// Invert the current view on a complete logical sector packet.
    fn canonical_packet(self,p:usize,x:&[f64])->Vec<f64>{
        let a=self.0[2*p];let b=self.0[2*p+1];
        x.chunks_exact(2).flat_map(|v|{
            let mut y=[0.;2];
            y[(a&1) as usize]=Self::sign(v[0],a);
            y[(b&1) as usize]=Self::sign(v[1],b);
            y
        }).collect()
    }
}
use std::sync::Arc;
/// Authoritative immutable represented packets. Canonical commitments stay
/// attached to bytes, not logical lane names. The view is a small exact actor.
/// Pure transport shares every packet; a paid replacement shares untouched
/// packets. No external unchanged claim, no arbitrary learned-change inference.
#[derive(Debug,Clone)]
pub struct OwnedSnapshot {
    certificate: Certificate,
    x: [Arc<Vec<f64>>;4],
    w: [Arc<Vec<f64>>;4],
    view: PairActor,
}
impl OwnedSnapshot {
    pub fn issue(generation:Generation,x:Vec<f64>,w:Vec<f64>)->R<Self>{
        let certificate=Certificate::issue(generation,&x,&w)?;
        Ok(Self{certificate,x:std::array::from_fn(|p|Arc::new(packet(&x,p))),
            w:std::array::from_fn(|p|Arc::new(packet(&w,p))),view:PairActor::IDENTITY})
    }
    pub fn generation(&self)->&Generation{self.certificate.generation()}
    pub fn view(&self)->PairActor{self.view}
    /// New generation is the result of the actor command on this owner.
    /// Both counters advance conservatively. Source and chart remain fixed.
    /// No new represented coefficients, energy arithmetic or rehashing.
    pub fn transport(&self,previous:&Generation,next:Generation,actor:PairActor)->R<Self>{
        if previous!=self.generation(){return Err("stale transport predecessor")}
        if next.source!=previous.source||next.chart!=previous.chart||
            next.state<=previous.state||next.covector<=previous.covector{
            return Err("invalid transport generation")
        }
        let mut successor=self.clone();
        successor.certificate.generation=next;
        successor.view=self.view.then(actor);
        Ok(successor)
    }
    /// Full external snapshot path (still pays every input byte). Input is
    /// in current logical view. Delegate to the same owned sector writer.
    pub fn advance(&self,previous:&Generation,next:Generation,x:Vec<f64>,w:Vec<f64>)->R<(Self,[bool;4])>{
        if x.len()!=self.certificate.width||w.len()!=self.certificate.width{
            return Err("invalid owned replacement")
        }
        self.replace_sectors(previous,next,(0..4).map(|p|(p,packet(&x,p),packet(&w,p))).collect())
    }
    /// Actual write transaction, NOT a claimed sparse description of an
    /// independently mutated external source. Only listed logical sectors
    /// may be changed; every other owned packet is structurally retained.
    /// Return dirty mask in logical coordinates. No predecessor mutation.
    pub fn replace_sectors(&self,previous:&Generation,next:Generation,
        replacements:Vec<(usize,Vec<f64>,Vec<f64>)>)->R<(Self,[bool;4])>{
        if previous!=self.generation(){return Err("stale owned predecessor")}
        if next.source!=previous.source||next.chart!=previous.chart||
           next.state<previous.state||next.covector<previous.covector||
           (next.state==previous.state&&next.covector==previous.covector){
            return Err("invalid owned generation")
        }
        let mut x=self.x.clone();let mut w=self.w.clone();
        let mut seen=[false;4];let mut logical=[false;4];let mut changed=[false;4];
        let(mut state_changed,mut covector_changed)=(false,false);
        for (p,a,b) in replacements{
            if p>=4||seen[p]{return Err("invalid or duplicate replacement sector")}
            seen[p]=true;
            if a.len()!=self.certificate.width/4||b.len()!=self.certificate.width/4||
                a.iter().chain(&b).any(|v|!v.is_finite()){return Err("invalid owned replacement")}
            let q=self.view.canonical_sector(p);
            let a=self.view.canonical_packet(p,&a);let b=self.view.canonical_packet(p,&b);
            let dx=a.iter().zip(self.x[q].iter()).any(|(a,b)|a.to_bits()!=b.to_bits());
            let dw=b.iter().zip(self.w[q].iter()).any(|(a,b)|a.to_bits()!=b.to_bits());
            state_changed|=dx;covector_changed|=dw;
            logical[p]=dx||dw;changed[q]=logical[p];
            if dx{x[q]=Arc::new(a)} if dw{w[q]=Arc::new(b)}
        }
        if (state_changed&&next.state==previous.state)||
           (covector_changed&&next.covector==previous.covector){
            return Err("owned bytes changed without corresponding generation")
        }
        let certificate=self.certificate.advance(previous,next,changed,|p|
            Ok((x[p].as_ref().clone(),w[p].as_ref().clone())))?;
        Ok((Self{certificate,x,w,view:self.view},logical))
    }
    /// Query canonical packets under canonical commitments. Simultaneous
    /// orthogonal transport preserves the exact real dot product and sector
    /// bounds. Only the reported sector labels need moving into the view.
    pub fn evaluate(&self,current:&Generation,tolerance:f64)->R<Option<Decision>>{
        self.certificate.evaluate(current,tolerance,|p|
            Ok((self.x[p].as_ref().clone(),self.w[p].as_ref().clone())))
            .map(|d|d.map(|mut d|{
                for p in &mut d.opened{*p=self.view.logical_sector(*p)}
                d
            }))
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

    #[test] fn exact_transport_and_sparse_owned_write(){
        let g=generation();let x=vec![1.,2.,0.,0.,3.,4.,0.,0.];let w=vec![1.;8];
        let c=OwnedSnapshot::issue(g.clone(),x,w).unwrap();
        assert_eq!(PairActor::QUARTER.then(PairActor::QUARTER),PairActor::ANTIPODAL);
        assert_eq!(PairActor::QUARTER.then(PairActor::inverse(PairActor::QUARTER)),PairActor::IDENTITY);
        assert!(PairActor::new([0,2,1,3,4,5,6,7]).is_err());
        assert!(PairActor::new([0,0,2,3,4,5,6,7]).is_err());
        let actor=PairActor::new([13,4,2,3,9,0,6,7]).unwrap();
        let mut n=g.clone();n.state+=1;n.covector+=1;
        let d=c.transport(&g,n.clone(),actor).unwrap();
        for p in 0..4{
            assert!(Arc::ptr_eq(&c.x[p],&d.x[p])&&Arc::ptr_eq(&c.w[p],&d.w[p]));
            assert_eq!(c.certificate.sectors[p].commitment,d.certificate.sectors[p].commitment);
        }
        assert_eq!(d.evaluate(&n,1e-8).unwrap().unwrap().score,10.);
        assert!(d.evaluate(&g,1e9).is_err());
        let mut n2=n.clone();n2.state+=1;
        // Logical p0 = signed/swap of canonical p2; w stays [-1,1].
        let (e,dirty)=d.replace_sectors(&n,n2.clone(),vec![(0,vec![-7.,6.],vec![-1.,1.])]).unwrap();
        assert_eq!(dirty,[true,false,false,false]);
        assert_eq!(e.evaluate(&n2,1e-8).unwrap().unwrap().score,16.);
        assert!(Arc::ptr_eq(&d.x[0],&e.x[0]));
        assert!(!Arc::ptr_eq(&d.x[2],&e.x[2]));
        assert!(Arc::ptr_eq(&d.w[2],&e.w[2]));
        let mut n3=n2.clone();n3.state+=1;
        assert!(e.replace_sectors(&n2,n3.clone(),vec![(0,vec![-7.,6.],vec![1.,1.])]).is_err());
        assert!(e.replace_sectors(&n2,n3.clone(),vec![(0,vec![0.;2],vec![0.;2]),(0,vec![0.;2],vec![0.;2])]).is_err());
        let (f,mask)=e.advance(&n2,n3.clone(),vec![-7.,6.,0.,0.,-2.,1.,0.,0.],
            vec![-1.,1.,1.,1.,-1.,1.,1.,1.]).unwrap();
        assert_eq!(mask,[false;4]);assert_eq!(f.evaluate(&n3,1e-8).unwrap().unwrap().score,16.);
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


/// Least pair-aligned recurrent coordinate support for admitted signed actors.
/// The mask addresses logical sectors, not individual blocks. Whole conjugate
/// pairs are the existing storage unit. This is not general linear rank
/// minimization, an inferred model action, or a statistical MP decision.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct FuturePairCut {
    pub mandatory_mask:u8,
    pub retained_mask:u8,
    pub backward_rounds:u8,
}
impl FuturePairCut {
    /// Forward action restricted to the retained logical pairs. Each tuple
    /// records (destination sector, source sector, original signed lanes).
    pub fn restricted_actor(&self,actor:PairActor)->R<Vec<(usize,usize,[u8;2])>>{
        let mut out=Vec::new();
        for p in 0..4 {
            if self.retained_mask&(1<<p)==0 {continue}
            let q=actor.canonical_sector(p);
            if self.retained_mask&(1<<q)==0{return Err("actor escapes future cut")}
            out.push((p,q,[actor.0[2*p],actor.0[2*p+1]]));
        }
        Ok(out)
    }
}
/// One forward/backward word on the same immutable source generation.
#[derive(Debug,Clone,PartialEq)]
pub struct FuturePairReplay {
    pub cut:FuturePairCut,
    pub forward:Vec<(usize,Vec<f64>)>,
    pub backward:Vec<(usize,Vec<f64>)>,
}
impl OwnedSnapshot {
    /// Read exact owned covector support (both signs, every block), then
    /// pull demanded pairs back under each original destination-to-source
    /// actor. A nonzero represented coefficient is mandatory even if its
    /// energy is small; +/- zero are both the exact real zero.
    /// Budget refusal never mutates owner or silently drops requirements.
    pub fn future_pair_cut(&self,current:&Generation,actors:&[PairActor],
        pair_budget:u8)->R<Option<FuturePairCut>>{
        if current!=self.generation(){return Err("stale future cut generation")}
        if pair_budget>4||actors.len()>256{return Err("invalid future cut budget")}
        let mut mandatory=0u8;
        for p in 0..4{
            let q=self.view.canonical_sector(p);
            if self.w[q].iter().any(|&v|v!=0.0){mandatory|=1<<p;}
        }
        let mut retained=mandatory;
        let mut rounds=0;
        loop{
            let mut next=retained;
            for &actor in actors{
                for p in 0..4{
                    if retained&(1<<p)!=0{next|=1<<actor.canonical_sector(p);}
                }
            }
            if next==retained{break}
            retained=next;rounds+=1;
        }
        if retained.count_ones()>u32::from(pair_budget){return Ok(None)}
        let cut=FuturePairCut{mandatory_mask:mandatory,retained_mask:retained,backward_rounds:rounds};
        for &actor in actors{cut.restricted_actor(actor)?;}
        Ok(Some(cut))
    }

    fn future_packets(mask:u8,view:PairActor,field:&[Arc<Vec<f64>>;4])->Vec<(usize,Vec<f64>)>{
        let mut out=Vec::new();
        for p in 0..4{
            if mask&(1<<p)==0{continue}
            let q=view.canonical_sector(p);
            let a=view.0[2*p];let b=view.0[2*p+1];
            let values=field[q].chunks_exact(2).flat_map(|v|
                [PairActor::sign(v[(a&1) as usize],a),
                 PairActor::sign(v[(b&1) as usize],b)]).collect();
            out.push((p,values));
        }
        out
    }
    /// Materialize only acquired logical state pairs from the original owner,
    /// preserving signs including signed zero. No other state reads.
    /// Recompute acquisition against current covector and actors.
    pub fn open_future_pairs(&self,current:&Generation,actors:&[PairActor],
        pair_budget:u8)->R<Option<(FuturePairCut,Vec<(usize,Vec<f64>)>)>>{
        let Some(cut)=self.future_pair_cut(current,actors,pair_budget)? else{return Ok(None)};
        let packets=Self::future_packets(cut.retained_mask,self.view,&self.x);
        Ok(Some((cut,packets)))
    }

    /// Actual fixed-chart state action, NOT simultaneous state/covector
    /// view transport. The word indexes the admitted action inventory.
    /// Produce final state packets and the terminal consumer pulled back
    /// to the initial state. Signed orthogonal actors give exact adjoints;
    /// no scalar accumulation, rounding or model-gradient claim.
    pub fn replay_future_word(&self,current:&Generation,actors:&[PairActor],
        word:&[usize],pair_budget:u8)->R<Option<FuturePairReplay>>{
        if word.len()>65536{return Err("future word budget")}
        let mut total=PairActor::IDENTITY;
        for &i in word{
            total=total.then(*actors.get(i).ok_or("unknown future action")?);
        }
        let Some(cut)=self.future_pair_cut(current,actors,pair_budget)? else{return Ok(None)};
        let forward=Self::future_packets(cut.retained_mask,self.view.then(total),&self.x);
        let backward=Self::future_packets(cut.retained_mask,self.view.then(total.inverse()),&self.w);
        Ok(Some(FuturePairReplay{cut,forward,backward}))
    }
}

#[cfg(test)]
mod future_pair_tests {
    use super::*;
    #[test]
    fn delayed_requirement_and_budget() {
        let g=Generation{source:[1;32],chart:[2;32],state:0,covector:0};
        let owner=OwnedSnapshot::issue(g.clone(),vec![1.,2.,3.,4.,5.,6.,7.,8.],
            vec![0.,0.,0.,0.,1e-100,0.,0.,-0.]).unwrap();
        let actor=PairActor::new([12,5,2,3,0,1,6,7]).unwrap();
        assert!(owner.future_pair_cut(&g,&[actor],1).unwrap().is_none());
        let (cut,opened)=owner.open_future_pairs(&g,&[actor],2).unwrap().unwrap();
        assert_eq!((cut.mandatory_mask,cut.retained_mask,cut.backward_rounds),(4,5,1));
        assert_eq!(opened,vec![(0,vec![1.,2.]),(2,vec![5.,6.])]);
        assert_eq!(cut.restricted_actor(actor).unwrap(),vec![(0,2,[12,5]),(2,0,[0,1])]);
        let mut next=g.clone();next.state=1;next.covector=1;
        let moved=owner.transport(&g,next.clone(),actor).unwrap();
        assert!(moved.future_pair_cut(&g,&[actor],2).is_err());
        let (cut,opened)=moved.open_future_pairs(&next,&[actor],2).unwrap().unwrap();
        assert_eq!(cut.mandatory_mask,1);
        assert_eq!(opened,vec![(0,vec![-5.,6.]),(2,vec![1.,2.])]);
    }
    #[test]
    fn closure_is_least_by_exhaustive_mask_referee() {
        let g=Generation{source:[1;32],chart:[2;32],state:0,covector:0};
        let actions=[PairActor::new([2,3,4,5,0,1,6,7]).unwrap(),
                     PairActor::new([0,1,2,3,6,7,4,5]).unwrap()];
        for seed in 0u8..16 {
            let w=(0..8).map(|i|if seed&(1<<(i/2))!=0{1.}else{0.}).collect();
            let o=OwnedSnapshot::issue(g.clone(),vec![1.;8],w).unwrap();
            let cut=o.future_pair_cut(&g,&actions,4).unwrap().unwrap();
            for m in 0u8..16{
                let closed=actions.iter().all(|&a|(0..4).all(|p|
                    m&(1<<p)==0||m&(1<<a.canonical_sector(p))!=0));
                if closed&&m&seed==seed{assert_eq!(m&cut.retained_mask,cut.retained_mask)}
            }
        }
    }
    #[test]
    fn fixed_consumer_word_replays_adjoint_not_view_transport(){
        let g=Generation{source:[1;32],chart:[2;32],state:0,covector:0};
        let o=OwnedSnapshot::issue(g.clone(),vec![1.,2.,3.,4.,5.,6.,7.,8.],
            vec![0.,0.,0.,0.,2.,-3.,0.,0.]).unwrap();
        let a=PairActor::new([12,5,2,3,0,1,6,7]).unwrap();
        let r=o.replay_future_word(&g,&[a],&[0],2).unwrap().unwrap();
        assert_eq!(r.forward,vec![(0,vec![-5.,6.]),(2,vec![1.,2.])]);
        assert_eq!(r.backward,vec![(0,vec![2.,-3.]),(2,vec![-0.,0.])]);
        assert_eq!(r.forward[1].1[0]*2.-r.forward[1].1[1]*3.,
            1.*r.backward[0].1[0]+2.*r.backward[0].1[1]);
        assert!(o.replay_future_word(&g,&[a],&[1],2).is_err());
        assert!(o.replay_future_word(&g,&[a],&[0],1).unwrap().is_none());
    }

}
