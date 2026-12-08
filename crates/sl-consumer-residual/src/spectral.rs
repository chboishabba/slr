//! Numerical consumer residual on the already-admitted orthonormal
//! real Fourier-pair carrier. Not a semantic/authority receipt.
//! Johl Brown / DASHI, ChatGPT-assisted; classical Cauchy–Schwarz.
type R<T> = Result<T, &'static str>;
#[derive(Debug,Clone,Copy,PartialEq)]
pub struct Cut {
    pub pairs_per_block: usize,
    pub score: f64,
    pub omitted_state_energy_upper: f64,
    pub omitted_covector_energy_upper: f64,
    pub acquisition_error_upper: f64,
    pub total_error_upper: f64,
}
fn finite(x:f64)->R<f64>{if x.is_finite(){Ok(x)}else{Err("nonfinite arithmetic")}}
fn up(x:f64)->R<f64>{
    finite(x)?;
    if x==0.0 {return Ok(f64::from_bits(1))}
    finite(f64::from_bits(if x>0.0{x.to_bits()+1}else{x.to_bits()-1}))
}
fn down(x:f64)->R<f64>{Ok(-up(-x)?)}
fn add_up(a:f64,b:f64)->R<f64>{if a==0.0&&b==0.0{Ok(0.0)}else{up(a+b)}}
fn mul_up(a:f64,b:f64)->R<f64>{if a==0.0||b==0.0{Ok(0.0)}else{up(a*b)}}
fn sqrt_upper(x:f64)->R<f64>{
    if x==0.0{return Ok(0.0)}
    // Scale subnormal energies exactly into the normal range before
    // checking the downward square; otherwise one subnormal ulp can
    // dwarf several ulps of its square root.
    if x<f64::MIN_POSITIVE {
        return up(sqrt_upper(x*18014398509481984.0)?/134217728.0);
    }
    let mut y=up(x.sqrt())?;
    // Certify by downward-rounded square, rather than trusting sqrt alone.
    for _ in 0..4 {if down(y*y)? >= x {return Ok(y)} y=up(y)?;}
    Err("cannot certify square-root upper bound")
}
fn retained(i:usize,p:usize)->bool{(i%8)/2<p}
/// Certifies the exact-real linear functional on the REPRESENTED binary64
/// coefficients. No claim about upstream basis rounding or model evolution.
/// Both full arrays are read to establish the certificate; no sparse sensor
/// acquisition, training-path or speedup claim. Bound is outward rounded
/// assuming ordinary IEEE-754 round-to-nearest operations (no fast-math).
pub fn certify_pairs(x:&[f64],w:&[f64],tolerance:f64)->R<Option<Cut>>{
    if x.is_empty() || x.len()!=w.len() || x.len()%8!=0 ||
       !tolerance.is_finite() || tolerance<0.0 ||
       x.iter().chain(w).any(|v|!v.is_finite()) {return Err("invalid spectral packet")}
    for p in 0..=4 {
        let(mut ex,mut ew,mut lo,mut hi,mut score)=(0.0,0.0,0.0,0.0,0.0);
        for (i,(&a,&b)) in x.iter().zip(w).enumerate() {
            if retained(i,p){
                if a==0.0||b==0.0{continue}
                let m=finite(a*b)?;
                lo=down(lo+down(m)?)?;hi=up(hi+up(m)?)?;
                score=finite(score+m)?;
            }else{
                ex=add_up(ex,mul_up(a.abs(),a.abs())?)?;
                ew=add_up(ew,mul_up(b.abs(),b.abs())?)?;
            }
        }
        let rounding=if lo==hi&&hi==score{0.0}else{up((hi-score).max(score-lo).max(0.0))?};
        let tail=mul_up(sqrt_upper(ex)?,sqrt_upper(ew)?)?;
        let error=add_up(rounding,tail)?;
        if error<=tolerance {return Ok(Some(Cut{pairs_per_block:p,score,
            omitted_state_energy_upper:ex,omitted_covector_energy_upper:ew,
            acquisition_error_upper:rounding,total_error_upper:error}))}
    }
    Ok(None)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn exact_pair_admission(){
        let x=[1.,2.,0.,0.,0.,0.,0.,0.];let w=[3.,4.,1.,2.,3.,4.,5.,6.];
        let c=certify_pairs(&x,&w,1e-10).unwrap().unwrap();
        assert_eq!(c.pairs_per_block,1);assert_eq!(c.score,11.);
        assert_eq!(c.omitted_state_energy_upper,0.);
        assert!(c.total_error_upper<1e-10);
    }
    #[test] fn retained_rounding_and_tail_are_paid(){
        let x=[1.,-2.,3.,-4.,5.,-6.,7.,-8.];let w=[1.;8];
        for t in [100.,10.,1.,1e-9] {
            let c=certify_pairs(&x,&w,t).unwrap().unwrap();
            assert!((c.score+4.).abs()<=c.total_error_upper);
            assert!(c.total_error_upper<=t);
        }
        assert!(certify_pairs(&x,&w,0.).unwrap().is_none());
    }
    #[test] fn invalid_and_underflow(){
        assert!(certify_pairs(&[f64::NAN;8],&[1.;8],1.).is_err());
        assert!(certify_pairs(&[1.;7],&[1.;7],1.).is_err());
        assert!(certify_pairs(&[f64::MAX;8],&[1.;8],1.).is_err());
        let c=certify_pairs(&[f64::from_bits(1);8],&[1.;8],1.).unwrap().unwrap();
        assert!(c.total_error_upper>0.);
    }
}

/// Generation-bound sparse numerical consumer certificates.
pub mod persistent;
