//! Strict bounded text ABI, f64 inputs and outputs as exact hex bits.
use std::io::{self,Read};
use sensiblaw_consumer_residual::spectral::certify_pairs;
fn bits(s:&str)->Result<f64,String>{
    if s.len()!=16{return Err("expected 16 hex digits".into())}
    Ok(f64::from_bits(u64::from_str_radix(s,16).map_err(|_|"invalid bits")?))
}
fn main()->Result<(),String>{
    let mut text=String::new();
    io::stdin().take(16*1024*1024+1).read_to_string(&mut text).map_err(|e|e.to_string())?;
    if text.len()>16*1024*1024{return Err("packet too large".into())}
    let mut s=text.split_whitespace();
    if s.next()!=Some("SL-SPECTRAL-PAIR-V1"){return Err("schema mismatch".into())}
    let count:usize=s.next().ok_or("count")?.parse().map_err(|_|"count")?;
    let n:usize=s.next().ok_or("width")?.parse().map_err(|_|"width")?;
    let tol=bits(s.next().ok_or("tolerance")?)?;
    if count==0||n==0||n%8!=0||count.checked_mul(n).ok_or("size overflow")?>400000{return Err("packet shape".into())}
    let mut outputs=Vec::with_capacity(count);
    for _ in 0..count{
        let x=(0..n).map(|_|bits(s.next().ok_or("missing x")?)).collect::<Result<Vec<_>,String>>()?;
        let w=(0..n).map(|_|bits(s.next().ok_or("missing w")?)).collect::<Result<Vec<_>,String>>()?;
        outputs.push(certify_pairs(&x,&w,tol).map_err(str::to_string)?);
    }
    if s.next().is_some(){return Err("trailing input".into())}
    println!("SL-SPECTRAL-PAIR-V1 {}",count);
    for o in outputs {match o{
        None=>println!("REFUSE"),
        Some(c)=>println!("PASS {} {:016x} {:016x} {:016x} {:016x} {:016x}",c.pairs_per_block,c.score.to_bits(),
            c.omitted_state_energy_upper.to_bits(),c.omitted_covector_energy_upper.to_bits(),
            c.acquisition_error_upper.to_bits(),c.total_error_upper.to_bits()),
    }}
    Ok(())
}
