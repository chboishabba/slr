//! Proof-scoped local consumer of the existing DASHI V3 reference.
//! The backend selects/adopts its field once, and owns all graph roots.
//! Only private exhausted Histograms enter this safe Rust API. No raw
//! receipt, arbitrary field, serialized spectrum or claimed cursor admitted.
use crate::{Int,histogram::Histogram,journal::ReplayError,character_witness::{Witness,CubicLedger,JointLedger,normalizer_numerators}};
use std::{ffi::{c_int,c_uint,c_void},ptr::NonNull,marker::PhantomData,rc::Rc};

extern "C" {
    fn dashi_resident_open(q:c_uint,bound:u64,bins:*const u64,n:usize)->*mut c_void;
    fn dashi_resident_close(h:*mut c_void);
    fn dashi_resident_info(h:*const c_void,p:*mut u64,order:*mut c_uint,
        root:*mut u64,modes:*mut c_uint,generation:*mut usize)->c_int;
    fn dashi_resident_chart(h:*const c_void,axes:*mut c_uint,radix:*mut c_uint,
        generators:*mut c_uint,cap:usize,residues:*mut c_uint,n:usize)->c_int;
    fn dashi_resident_append(h:*mut c_void,bins:*const u64,n:usize)->c_int;
    fn dashi_resident_modes(h:*mut c_void,ks:*const c_uint,n:usize,
        out:*mut u64,cells:*mut usize,compiled:*mut usize,external:c_int)->c_int;
    fn dashi_resident_project(h:*mut c_void,q:c_uint,out:*mut u64,n:usize)->c_int;
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Error{Scope,Mass,Backend,Parity,Resource}
impl From<ReplayError> for Error{
    fn from(e:ReplayError)->Self{if e==ReplayError::Budget{Self::Resource}else{Self::Scope}}
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Chart{
    pub modulus:usize,pub prime:u64,pub phase_order:u32,pub phase_root:u64,pub modes:u32,
}
/// Immutable observation; old results do not silently acquire new scope.
/// Not an external proof token, and no cross-handle coefficient merge API.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Observation{
    pub chart:Chart,pub lo:Int,pub hi:Int,pub generation:usize,
    pub modes:Vec<u32>,pub values:Vec<u64>,
    pub newly_paid_cells:usize,pub compiled_cells:usize,
    pub local_signed_replay:bool,
    pub direct_character_checked:bool,
}
/// Consumer-specific, field-independent selected C3 fibre. Private
/// admission through an exhausted Histogram; not portable proof bytes.
/// Nonunit mass is retained, but its individual residue bins are not.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct CubicSection{modulus:usize,lo:Int,hi:Int,labels:Vec<u8>,ledger:CubicLedger}
impl CubicSection{
    pub fn modulus(&self)->usize{self.modulus}
    pub fn interval(&self)->(&Int,&Int){(&self.lo,&self.hi)}
    /// (unit mass, p-n, p-t, nonunit mass).
    pub fn coordinates(&self)->(u64,i128,i128,u64){self.ledger.coordinates()}
    pub fn phase_counts(&self)->[u64;4]{self.ledger.counts()}
    /// Residue-indexed 0,1,2 phase labels; 3 denotes nonunits.
    pub fn labels(&self)->&[u8]{&self.labels}
    pub fn compose(&self,right:&Self)->Result<Self,Error>{
        if self.modulus!=right.modulus||self.hi!=right.lo||self.labels!=right.labels{return Err(Error::Scope);}
        let ledger=self.ledger.compose(right.ledger).ok_or(Error::Mass)?;
        Ok(Self{modulus:self.modulus,lo:self.lo.clone(),hi:right.hi.clone(),
            labels:self.labels.clone(),ledger})
    }
    pub fn conjugate(&self)->Self{
        Self{modulus:self.modulus,lo:self.lo.clone(),hi:self.hi.clone(),
            labels:self.labels.iter().map(|&x|match x{1=>2,2=>1,_=>x}).collect(),
            ledger:self.ledger.conjugate()}
    }
}
/// Exact selected rank-two cubic quotient. All nine joint modes,
/// one augmentation and four oriented Eisenstein blocks; no history.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct JointCubicSection{modulus:usize,lo:Int,hi:Int,labels:Vec<u8>,ledger:JointLedger}
impl JointCubicSection{
    pub fn coordinates(&self)->(u64,[[i128;2];4],u64){self.ledger.coordinates()}
    pub fn phase_counts(&self)->[u64;10]{self.ledger.counts()}
    /// Original E8 module basis coordinates; not a metric isometry.
    pub fn e8_coordinates(&self)->[i128;8]{self.ledger.e8_coordinates()}
    /// Exact lambda-division and tetracode check on unit mass 0 mod 3.
    pub fn ramified_blocks(&self)->Option<[[i128;2];4]>{self.ledger.ramified_blocks()}
    /// Isometric original root-basis coordinates on the admitted glue fibre.
    pub fn metric_e8_coordinates(&self)->Option<[i128;8]>{self.ledger.metric_e8_coordinates()}
    /// Signed original E8 history on the admitted metric glue fibre.
    /// Scope, augmentation, labels and nonunit mass remain on this source
    /// section; the returned history cannot admit another census.
    pub fn ramified_history(&self,depth:usize)->Option<crate::ramified::RamifiedHistory>{
        crate::ramified::RamifiedHistory::from_root(self.metric_e8_coordinates()?,depth)
    }
    /// All-mass signed observation through three times the original metric
    /// root. No modulus, interval or label authority leaves this section.
    pub fn scaled_ramified_observation(&self,depth:usize)->Option<crate::ramified::ScaledCensusObservation>{
        crate::ramified::ScaledCensusObservation::from_counts(self.ledger.counts(),depth)
    }
    /// Integer compatibility for one original actor on this admitted
    /// source. Does not establish nonnegative bins or prime provenance.
    pub fn normalizer_integer_compatible(&self,actor:crate::ramified::Actor)->Option<bool>{
        let (mass,_,_)=self.ledger.coordinates();
        crate::ramified::source_actor_integral(mass,self.metric_e8_coordinates(),actor)
    }
    /// Signed rational algebraic observation, denominator 9, on the
    /// original metric E8 crosswalk. 0=A,1=B,2=reversing normalizer.
    /// Not admissible prime populations, even if entries happen to be
    /// nonnegative integers. The original scoped section remains intact.
    pub fn normalizer_observation(&self,actor:usize,inverse:bool)->Result<[i128;9],Error>{
        normalizer_numerators(self.ledger.counts(),actor,inverse).ok_or(Error::Scope)
    }
    /// Genuine linear change of basis on the two selected characters.
    /// Updates both the literal phase labels and corresponding counts.
    pub fn rechart(&self,m:[[u8;2];2])->Result<Self,Error>{
        if m.iter().flatten().any(|&x|x>=3)||
           (i16::from(m[0][0])*i16::from(m[1][1])-i16::from(m[0][1])*i16::from(m[1][0])).rem_euclid(3)==0{return Err(Error::Scope);}
        let map=|l:u8|->u8{
            if l==9{return 9;}
            let (x,y)=(l/3,l%3);
            3*((m[0][0]*x+m[0][1]*y)%3)+(m[1][0]*x+m[1][1]*y)%3
        };
        let old=self.ledger.counts();let mut h=[0u64;10];
        for i in 0..10{h[map(i as u8) as usize]=old[i];}
        Ok(Self{modulus:self.modulus,lo:self.lo.clone(),hi:self.hi.clone(),
            labels:self.labels.iter().map(|&l|map(l)).collect(),
            ledger:JointLedger::from_counts(h).ok_or(Error::Mass)?})
    }
    pub fn labels(&self)->&[u8]{&self.labels}
    pub fn interval(&self)->(&Int,&Int){(&self.lo,&self.hi)}
    pub fn compose(&self,r:&Self)->Result<Self,Error>{
        if self.modulus!=r.modulus||self.hi!=r.lo||self.labels!=r.labels{return Err(Error::Scope);}
        Ok(Self{modulus:self.modulus,lo:self.lo.clone(),hi:r.hi.clone(),labels:self.labels.clone(),
            ledger:self.ledger.compose(r.ledger).ok_or(Error::Mass)?})
    }
}
pub struct Resident{
    handle:NonNull<c_void>,chart:Chart,bound:u64,
    histogram:Histogram,generation:usize,witness:Witness,
    // Backend retained state is single-threaded.
    _local:PhantomData<Rc<()>>,
}
impl Drop for Resident{
    fn drop(&mut self){unsafe{dashi_resident_close(self.handle.as_ptr());}}
}
fn mass(h:&Histogram,bound:u64)->Result<(),Error>{
    let sum=h.bins().iter().try_fold(0u64,|a,&b|a.checked_add(b)).ok_or(Error::Mass)?;
    if sum>bound{Err(Error::Mass)}else{Ok(())}
}
impl Resident{
    pub fn open(h:Histogram,bound:u64)->Result<Self,Error>{
        mass(&h,bound)?;
        // SAFETY: owned immutable bins; C copies them before returning.
        let handle=NonNull::new(unsafe{dashi_resident_open(h.modulus() as u32,bound,h.bins().as_ptr(),h.bins().len())}).ok_or(Error::Backend)?;
        let(mut p,mut order,mut z,mut modes,mut gen)=(0,0,0,0,0);
        let ok=unsafe{dashi_resident_info(handle.as_ptr(),&mut p,&mut order,&mut z,&mut modes,&mut gen)};
        if ok!=1||p<=bound||p<3||order==0||order>4096||z==0||z>=p||
            modes==0||modes as usize>h.modulus()||gen!=0{
            unsafe{dashi_resident_close(handle.as_ptr());}
            return Err(Error::Backend);
        }
        let chart=Chart{modulus:h.modulus(),prime:p,phase_order:order,phase_root:z,modes};
        let(mut axes,mut radix,mut generators)=(0u32,[0u32;16],[0u32;16]);
        let mut residues=vec![0u32;modes as usize];
        let copied=unsafe{dashi_resident_chart(handle.as_ptr(),&mut axes,radix.as_mut_ptr(),
            generators.as_mut_ptr(),16,residues.as_mut_ptr(),residues.len())};
        let witness=if copied==1&&axes<=16{
            Witness::new(h.modulus(),p,order,z,radix[..axes as usize].to_vec(),
                generators[..axes as usize].to_vec(),residues)
        }else{None};
        let Some(witness)=witness else{
            unsafe{dashi_resident_close(handle.as_ptr());}
            return Err(Error::Parity);
        };
        Ok(Self{handle,chart,bound,histogram:h,generation:0,witness,_local:PhantomData})
    }
    pub fn chart(&self)->Chart{self.chart}
    /// Equality of the full ordered chart, not just prime/root metadata.
    pub fn same_chart(&self,other:&Self)->bool{
        self.chart==other.chart&&self.witness==other.witness
    }
    /// Immutable actual mixed-radix chart, for independent qualification.
    pub fn character_coordinates(&self)->(&[u32],&[u32],&[u32]){self.witness.coordinates()}
    pub fn histogram(&self)->&Histogram{&self.histogram}
    pub fn generation(&self)->usize{self.generation}
    /// Stage the exact scope/mass first. Backend append is transactional
    /// for histogram publication. Never select a fresh field on overflow.
    pub fn append(&mut self,right:&Histogram)->Result<(),Error>{
        if self.generation>=32{return Err(Error::Resource);}
        let next=self.histogram.compose(right)?;
        mass(&next,self.bound)?;
        let ok=unsafe{dashi_resident_append(self.handle.as_ptr(),right.bins().as_ptr(),right.bins().len())};
        if ok!=1{return Err(Error::Backend);}
        self.histogram=next;self.generation+=1;Ok(())
    }
    /// Explicitly reopen on the retained exact census. This is a NEW
    /// graph/field admission, not a transfer of old field coefficients.
    /// The old handle, roots and observations remain untouched on either
    /// success or failure. Local generation restarts at zero.
    /// Caller specifies target divisor, mass bound and TARGET-chart modes.
    pub fn reopen(&self,q:usize,bound:u64,ks:&[u32])->Result<(Self,Observation),Error>{
        Self::reopen_census(self.histogram.coarsen(q)?,bound,ks)
    }
    /// Explicit capacity/epoch renewal with an adjacent exhausted section.
    /// Compose at the original modulus before any divisor rechart.
    /// Ordinary append still refuses at the original mass/epoch limit.
    pub fn reopen_with(&self,right:&Histogram,q:usize,bound:u64,ks:&[u32])
        ->Result<(Self,Observation),Error>{
        let next=self.histogram.compose(right)?.coarsen(q)?;
        Self::reopen_census(next,bound,ks)
    }
    fn reopen_census(h:Histogram,bound:u64,ks:&[u32])->Result<(Self,Observation),Error>{
        // No old field, scalar or root enters the new backend.
        let mut next=Self::open(h,bound)?;
        let read=next.modes(ks,true)?;
        // Exact total mass includes the nonunit sideband.
        next.project(1)?;
        Ok((next,read))
    }
    /// Retain the exact three phase fibres of the requested cubic
    /// character, with no modular coefficient or backend root retained.
    pub fn cubic_section(&self,mode:u32)->Result<CubicSection,Error>{
        let (labels,ledger)=self.witness.cubic_ledger(self.histogram.bins(),mode).ok_or(Error::Scope)?;
        let (lo,hi)=self.histogram.interval();
        Ok(CubicSection{modulus:self.chart.modulus,lo:lo.clone(),hi:hi.clone(),labels,ledger})
    }
    /// Reobserve a scoped cubic section in this already admitted field.
    /// Match literal phase labels, not numeric mode IDs or merely order.
    /// This is exact arithmetic, not a signed V3 operation-graph receipt.
    pub fn evaluate_cubic(&self,mode:u32,section:&CubicSection)->Result<u64,Error>{
        let (lo,hi)=self.histogram.interval();
        if section.modulus!=self.chart.modulus||&section.lo!=lo||&section.hi!=hi{
            return Err(Error::Scope);
        }
        self.witness.cubic_evaluate(mode,&section.labels,section.ledger).ok_or(Error::Scope)
    }
    pub fn joint_cubic_section(&self,k:u32,t:u32)->Result<JointCubicSection,Error>{
        let (labels,ledger)=self.witness.joint_ledger(self.histogram.bins(),k,t).ok_or(Error::Scope)?;
        let (lo,hi)=self.histogram.interval();
        Ok(JointCubicSection{modulus:self.chart.modulus,lo:lo.clone(),hi:hi.clone(),labels,ledger})
    }
    pub fn evaluate_joint_cubic(&self,k:u32,t:u32,section:&JointCubicSection,a:usize,b:usize)->Result<u64,Error>{
        let (lo,hi)=self.histogram.interval();
        if section.modulus!=self.chart.modulus||&section.lo!=lo||&section.hi!=hi{return Err(Error::Scope);}
        self.witness.joint_evaluate(k,t,&section.labels,section.ledger,a,b).ok_or(Error::Scope)
    }
    /// Only the previously unpaid graph closure is evaluated. Optional
    /// exact V3 signed replay binds the compiled bytes and selected roots
    /// independently inside the original backend; no standalone semantic
    /// DFT certificate is claimed from the returned scalars. Signed replay
    /// also compares every requested mode to an independent literal sum.
    pub fn modes(&mut self,ks:&[u32],signed_replay:bool)->Result<Observation,Error>{
        if ks.is_empty()||ks.len()>4096||ks.iter().any(|&k|k>=self.chart.modes){
            return Err(Error::Scope);
        }
        let mut values=vec![0u64;ks.len()];let(mut cells,mut compiled)=(0,0);
        let ok=unsafe{dashi_resident_modes(self.handle.as_ptr(),ks.as_ptr(),ks.len(),
            values.as_mut_ptr(),&mut cells,&mut compiled,if signed_replay{1}else{0})};
        if ok!=1||values.iter().any(|&v|v>=self.chart.prime){return Err(Error::Backend);}
        if signed_replay&&ks.iter().zip(&values).any(|(&k,&v)|self.witness.direct(self.histogram.bins(),k)!=Some(v)){
            return Err(Error::Parity);
        }
        let (lo,hi)=self.histogram.interval();
        Ok(Observation{chart:self.chart,lo:lo.clone(),hi:hi.clone(),generation:self.generation,
            modes:ks.to_vec(),values,newly_paid_cells:cells,compiled_cells:compiled,local_signed_replay:signed_replay,direct_character_checked:signed_replay})
    }
    /// Original conductor projection plus separately retained nonunit bins.
    /// Compare the actual returned integers to independently folded bins.
    pub fn project(&mut self,q:usize)->Result<Vec<u64>,Error>{
        if q==0||self.chart.modulus%q!=0{return Err(Error::Scope);}
        let mut result=vec![0u64;q];
        let ok=unsafe{dashi_resident_project(self.handle.as_ptr(),q as u32,result.as_mut_ptr(),q)};
        if ok!=1{return Err(Error::Backend);}
        let mut expected=vec![0u64;q];
        for (a,&n) in self.histogram.bins().iter().enumerate(){
            expected[a%q]=expected[a%q].checked_add(n).ok_or(Error::Mass)?;
        }
        if result!=expected{return Err(Error::Parity);}
        Ok(result)
    }
}
