//! Physical charts of DASHI's native balanced ternary carrier.
//! Ports DASHI.Algebra.Trit, DASHI.Codec.BalancedTritBitFibre and
//! DASHI.Codec.VerifiedFiniteTritCoder (chboishabba/dashi_agda).
//! A geometric sign is not logical negation, truth or semantic admission.
//! Missing coordinate is Option<Trit>; zero is a present value.
#[derive(Debug,Clone,Copy,PartialEq,Eq,PartialOrd,Ord)]
#[repr(i8)]
pub enum Trit { Neg=-1, Zero=0, Pos=1 }
impl Trit {
    pub const ALL:[Self;3]=[Self::Neg,Self::Zero,Self::Pos];
    pub const fn value(self)->i8{self as i8}
    pub const fn from_value(value:i8)->Option<Self>{
        match value{-1=>Some(Self::Neg),0=>Some(Self::Zero),1=>Some(Self::Pos),_=>None}
    }
    pub const fn inv(self)->Self{match self{Self::Neg=>Self::Pos,Self::Zero=>Self::Zero,Self::Pos=>Self::Neg}}
    /// Fine directed membership residual. On ONE coordinate old,new in
    /// {0,1}, delta is new-old. This is not subtraction of arbitrary trits.
    pub const fn membership_delta(old:bool,new:bool)->Self{
        match (old,new){(true,false)=>Self::Neg,(false,true)=>Self::Pos,_=>Self::Zero}
    }
    pub const fn apply_membership(self,old:bool)->Option<bool>{
        match (self,old){(Self::Neg,true)=>Some(false),(Self::Pos,false)=>Some(true),
            (Self::Zero,b)=>Some(b),_=>None}
    }
    /// Explicit SQL nullable-boolean chart, only inside a declared
    /// present geometric coordinate. Outer absence MUST be separate.
    /// Matches the proposed true=+1,false=-1,NULL=0 mapping.
    pub const fn to_nullable_bool(self)->Option<bool>{
        match self{Self::Neg=>Some(false),Self::Zero=>None,Self::Pos=>Some(true)}
    }
    pub const fn from_nullable_bool(x:Option<bool>)->Self{
        match x{Some(false)=>Self::Neg,None=>Self::Zero,Some(true)=>Self::Pos}
    }
    /// DASHI VerifiedFiniteTritCoder code: 00,01,10; 11 reserved.
    pub const fn word2(self)->u8{(self.value()+1) as u8}
    pub const fn from_word2(x:u8)->Option<Self>{match x{0=>Some(Self::Neg),1=>Some(Self::Zero),2=>Some(Self::Pos),_=>None}}
}

/// Canonical support/sign stream. LSB first, exactly one support bit
/// per declared coordinate and one negative sign bit per nonzero trit.
/// All padding bits zero; size supplied by the existing indexed universe.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct TritFibre {pub len:usize,pub support:Vec<u8>,pub negative:Vec<u8>}
fn bytes(n:usize)->usize{n/8+usize::from(n%8!=0)}
fn bit(v:&[u8],i:usize)->bool{v[i/8]&(1<<(i%8))!=0}
fn put(v:&mut [u8],i:usize){v[i/8]|=1<<(i%8);}
fn canonical_bits(v:&[u8],n:usize)->bool{
    v.len()==bytes(n)&&(n%8==0||v.last().is_some_and(|b|*b>>(n%8)==0))
}
impl TritFibre{
    pub fn encode(word:&[Trit])->Self{
        let count=word.iter().filter(|t|**t!=Trit::Zero).count();
        let mut out=Self{len:word.len(),support:vec![0;bytes(word.len())],negative:vec![0;bytes(count)]};
        let mut j=0;
        for (i,t) in word.iter().enumerate(){
            if *t!=Trit::Zero{put(&mut out.support,i);if *t==Trit::Neg{put(&mut out.negative,j);}j+=1;}
        }out
    }
    pub fn decode(&self)->Option<Vec<Trit>>{
        if !canonical_bits(&self.support,self.len){return None;}
        let count=self.support.iter().map(|b|b.count_ones() as usize).sum();
        if !canonical_bits(&self.negative,count){return None;}
        let mut j=0;
        Some((0..self.len).map(|i|if !bit(&self.support,i){Trit::Zero}else{
            let t=if bit(&self.negative,j){Trit::Neg}else{Trit::Pos};j+=1;t
        }).collect())
    }
}

/// Dense radix-3 rank chart: five trits per byte, least-significant
/// coordinate first. Last block uses its actual width (no implicit trits).
/// Digits are t+1. This is a physical chart, not an arithmetic engine.
pub fn pack_rank5(word:&[Trit])->Vec<u8>{
    word.chunks(5).map(|chunk|{
        chunk.iter().rev().fold(0u8,|v,t|3*v+t.word2())
    }).collect()
}
pub fn unpack_rank5(len:usize,packed:&[u8])->Option<Vec<Trit>>{
    if packed.len()!=len/5+usize::from(len%5!=0){return None;}
    let mut out=Vec::new();
    for &b in packed{
        let width=(len-out.len()).min(5);
        let mut value=b;
        for _ in 0..width{
            out.push(Trit::from_word2(value%3)?);value/=3;
        }
        if value!=0{return None;}
    }
    Some(out)
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn trit_charts_and_all_membership_transitions(){
        for t in Trit::ALL{
            assert_eq!(Trit::from_nullable_bool(t.to_nullable_bool()),t);
            assert_eq!(Trit::from_word2(t.word2()),Some(t));
            assert_eq!(t.inv().inv(),t);
        }
        assert_eq!(Trit::from_word2(3),None);
        assert_eq!(Trit::from_value(2),None);
        for a in [false,true]{for b in [false,true]{
            let t=Trit::membership_delta(a,b);
            assert_eq!(t.apply_membership(a),Some(b));
            assert_eq!(t.inv(),Trit::membership_delta(b,a));
        }}
        assert_eq!(Trit::Pos.apply_membership(true),None);
        assert_eq!(Trit::Neg.apply_membership(false),None);
    }
    #[test]
    fn all_rank5_words_and_invalid_tail(){
        for n in 0..=7{
            for mut rank in 0..3usize.pow(n as u32){
                let word=(0..n).map(|_|{let t=Trit::ALL[rank%3];rank/=3;t}).collect::<Vec<_>>();
                let fibre=TritFibre::encode(&word);
                assert_eq!(fibre.decode(),Some(word.clone()));
                let dense=pack_rank5(&word);
                assert_eq!(unpack_rank5(n,&dense),Some(word));
            }
        }
        for b in 243..=255{assert!(unpack_rank5(5,&[b]).is_none());}
        assert!(unpack_rank5(1,&[3]).is_none());
        assert!(unpack_rank5(0,&[0]).is_none());
        let mut invalid=TritFibre::encode(&[Trit::Zero]);invalid.support[0]=128;
        assert!(invalid.decode().is_none());
        let mut invalid=TritFibre::encode(&[Trit::Neg]);invalid.negative[0]=129;
        assert!(invalid.decode().is_none());
    }
}

/// Centered signed positional chart, little-endian, port of DASHI
/// Algebra/BalancedTernaryIntegerExact. A signed BIGINT fits 40 trits:
/// (3^40-1)/2 = 6078832729528464400 <= i64::MAX.
/// 41 do not fit. Arbitrarily long finite words use ordered 40-trit
/// limbs; these are not a single PostgreSQL BIGINT. Width is mandatory.
pub const BIGINT_TRITS:usize=40;
pub const BIGINT_MAX_BALANCED:i64=6_078_832_729_528_464_400;
fn block_count(len:usize)->usize{len/BIGINT_TRITS+usize::from(len%BIGINT_TRITS!=0)}
pub fn encode_centered_block(word:&[Trit])->Option<i64>{
    if word.len()>BIGINT_TRITS{return None;}
    word.iter().rev().try_fold(0i64,|a,t|a.checked_mul(3)?.checked_add(i64::from(t.value())))
}
/// Balanced Euclidean remainder. Avoid negating i64::MIN or adding to
/// the original value; quotient adjustment is safe even at extremes.
pub fn decode_centered_block(width:usize,mut value:i64)->Option<Vec<Trit>>{
    if width>BIGINT_TRITS{return None;}
    let mut out=Vec::with_capacity(width);
    for _ in 0..width{
        let q=value.div_euclid(3);
        match value.rem_euclid(3){
            0=>{out.push(Trit::Zero);value=q;}
            1=>{out.push(Trit::Pos);value=q;}
            2=>{out.push(Trit::Neg);value=q.checked_add(1)?;}
            _=>unreachable!(),
        }
    }
    if value==0{Some(out)}else{None}
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct CenteredBigintFibre{pub len:usize,pub limbs:Vec<i64>}
impl CenteredBigintFibre{
    pub fn encode(word:&[Trit])->Self{
        Self{len:word.len(),limbs:word.chunks(BIGINT_TRITS)
            .map(|w|encode_centered_block(w).expect("40-trit centered bound")).collect()}
    }
    pub fn decode(&self)->Option<Vec<Trit>>{
        if self.limbs.len()!=block_count(self.len){return None;}
        let mut out=Vec::new();
        for &value in &self.limbs{
            out.extend(decode_centered_block((self.len-out.len()).min(BIGINT_TRITS),value)?);
        }
        Some(out)
    }
    /// Exact decimal glyph chart of the integer limbs, not an alternative
    /// valuation or a decimal-fraction interpretation. Reject noncanonical
    /// lexical encodings including +1, -0 and leading zeros.
    pub fn decimal_limbs(&self)->Vec<String>{
        self.limbs.iter().map(i64::to_string).collect()
    }
    pub fn from_decimal_limbs(len:usize,glyphs:&[String])->Option<Self>{
        if glyphs.len()!=block_count(len){return None;}
        let limbs=glyphs.iter().map(|g|{
            let value=g.parse::<i64>().ok()?;
            if value.to_string()==*g{Some(value)}else{None}
        }).collect::<Option<Vec<_>>>()?;
        let out=Self{len,limbs};
        out.decode()?;
        Some(out)
    }
    /// Low-order restriction, i.e. the finite 3-adic cylinder. This
    /// retains the valuation origin, not the most significant digits.
    pub fn restrict(&self,depth:usize)->Option<Self>{
        if depth>self.len||self.limbs.len()!=block_count(self.len){return None;}
        // Validate the entire source before allowing a restriction.
        self.decode()?;
        let count=block_count(depth);
        let mut limbs=self.limbs[..count].to_vec();
        if depth%BIGINT_TRITS!=0{
            let last=count-1;
            let width=(self.len-last*BIGINT_TRITS).min(BIGINT_TRITS);
            let digits=decode_centered_block(width,limbs[last])?;
            limbs[last]=encode_centered_block(&digits[..depth%BIGINT_TRITS])?;
        }
        Some(Self{len:depth,limbs})
    }
    /// Direct valuation of the difference of two valid centered integer
    /// limb charts. Each block is a radix-3^40 digit. The first differing
    /// limb decides the valuation, since all later limbs are multiples
    /// of the next power of 3^40. i128 is needed for a difference of
    /// two extremal i64 limbs. Check all limbs even after a difference.
    pub fn difference_valuation(&self,other:&Self)->Option<FiniteValuation>{
        if self.len!=other.len||self.limbs.len()!=block_count(self.len)
            ||other.limbs.len()!=self.limbs.len(){return None;}
        let mut first=None;
        for (i,(&a,&b)) in self.limbs.iter().zip(&other.limbs).enumerate(){
            let width=(self.len-i*BIGINT_TRITS).min(BIGINT_TRITS);
            let bound=(3i128.pow(width as u32)-1)/2;
            if i128::from(a).abs()>bound||i128::from(b).abs()>bound{return None;}
            if first.is_none()&&a!=b{
                let mut d=i128::from(b)-i128::from(a);
                let mut k=0;
                while d%3==0{d/=3;k+=1;}
                if k>=width{return None;}
                first=Some(i*BIGINT_TRITS+k);
            }
        }
        Some(first.map_or(FiniteValuation::AtLeast(self.len),FiniteValuation::Exact))
    }
    pub fn antipode(&self)->Option<Self>{
        self.decode()?;
        Some(Self{len:self.len,limbs:self.limbs.iter().map(|x|-x).collect()})
    }
}
/// A finite prefix only witnesses valuation below its observed depth,
/// or a lower bound if every observed digit agrees. No infinite
/// valuation of unknown tails or decimal glyph prefix is inferred.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum FiniteValuation{Exact(usize),AtLeast(usize)}
pub fn finite_valuation3(left:&[Trit],right:&[Trit])->Option<FiniteValuation>{
    if left.len()!=right.len(){return None;}
    Some(match left.iter().zip(right).position(|(a,b)|a!=b){
        Some(k)=>FiniteValuation::Exact(k),None=>FiniteValuation::AtLeast(left.len())
    })
}
/// Reuse the native three-bit/two-trit noncentre orbit chart from
/// DASHI.ComputerScience.BinaryThreeBitTwoTritAntipodalCodecExact.
/// Center is not encoded; no general 9-to-8 compression claim.
pub fn encode_noncentre_pair(bits:u8)->Option<[Trit;2]>{
    if bits>=8{return None;}
    let rank=if bits<4{bits}else{bits+1};
    Some([Trit::from_word2(rank/3)?,Trit::from_word2(rank%3)?])
}
pub fn decode_noncentre_pair(pair:[Trit;2])->Option<u8>{
    let rank=3*pair[0].word2()+pair[1].word2();
    match rank{0..=3=>Some(rank),5..=8=>Some(rank-1),_=>None}
}

#[cfg(test)]
mod valuation_tests{
    use super::*;
    #[test]
    fn centered_integer_and_finite_cylinder_roundtrips(){
        for n in 0..=8{
            for mut rank in 0..3usize.pow(n as u32){
                let word=(0..n).map(|_|{let t=Trit::ALL[rank%3];rank/=3;t}).collect::<Vec<_>>();
                let chart=CenteredBigintFibre::encode(&word);
                assert_eq!(chart.decode(),Some(word.clone()));
                assert_eq!(CenteredBigintFibre::from_decimal_limbs(n,&chart.decimal_limbs()),Some(chart.clone()));
                let inverse=word.iter().map(|t|t.inv()).collect::<Vec<_>>();
                assert_eq!(chart.antipode(),Some(CenteredBigintFibre::encode(&inverse)));
                for k in 0..=n{
                    assert_eq!(chart.restrict(k),Some(CenteredBigintFibre::encode(&word[..k])));
                }
                assert_eq!(finite_valuation3(&word,&word),Some(FiniteValuation::AtLeast(n)));
            }
        }
        assert_eq!(encode_centered_block(&[Trit::Pos;40]),Some(BIGINT_MAX_BALANCED));
        assert_eq!(encode_centered_block(&[Trit::Neg;40]),Some(-BIGINT_MAX_BALANCED));
        assert_eq!(decode_centered_block(40,i64::MAX),None);
        assert_eq!(decode_centered_block(40,i64::MIN),None);
        assert_eq!(encode_centered_block(&[Trit::Pos;41]),None);
        assert_eq!(decode_centered_block(0,1),None);
        for len in [39,40,41,80,81,121]{
            let word=(0..len).map(|k|Trit::ALL[k%3]).collect::<Vec<_>>();
            let chart=CenteredBigintFibre::encode(&word);
            assert_eq!(chart.decode(),Some(word.clone()));
            for k in 0..=len{
                let restricted=chart.restrict(k).unwrap();
                assert_eq!(restricted.decode(),Some(word[..k].to_vec()));
                assert_eq!(restricted.restrict(k/2),chart.restrict(k/2));
            }
        }
        for glyph in ["01","+1","-0","1.0","9223372036854775808"]{
            assert!(CenteredBigintFibre::from_decimal_limbs(40,&[glyph.to_owned()]).is_none());
        }
        assert!(CenteredBigintFibre::from_decimal_limbs(1,&["2".to_owned()]).is_none());
    }
    #[test]
    fn valuation_matches_independent_integer_difference_and_orbit_inverse(){
        for x in -40i64..=40{for y in -40i64..=40{
            let a=decode_centered_block(4,x).unwrap();
            let b=decode_centered_block(4,y).unwrap();
            let mut d=(x-y).abs();
            let expected=if d==0{FiniteValuation::AtLeast(4)}else{
                let mut k=0;while d%3==0{d/=3;k+=1;}FiniteValuation::Exact(k)
            };
            assert_eq!(finite_valuation3(&a,&b),Some(expected));
            assert_eq!(CenteredBigintFibre::encode(&a).difference_valuation(&CenteredBigintFibre::encode(&b)),Some(expected));
        }}
        let a=vec![Trit::Neg;121];
        for k in 0..a.len(){
            let mut b=a.clone();b[k]=Trit::Pos;
            let x=CenteredBigintFibre::encode(&a);let y=CenteredBigintFibre::encode(&b);
            assert_eq!(x.difference_valuation(&y),Some(FiniteValuation::Exact(k)));
            assert_eq!(y.difference_valuation(&x),Some(FiniteValuation::Exact(k)));
            assert_eq!(x.restrict(k),y.restrict(k));
        }
        let invalid=CenteredBigintFibre{len:41,limbs:vec![1,2]};
        assert_eq!(invalid.difference_valuation(&invalid),None);
        for bits in 0..8{
            let pair=encode_noncentre_pair(bits).unwrap();
            assert_eq!(decode_noncentre_pair(pair),Some(bits));
            assert_eq!(encode_noncentre_pair(bits^7),Some(pair.map(Trit::inv)));
        }
        assert_eq!(decode_noncentre_pair([Trit::Zero;2]),None);
        assert_eq!(encode_noncentre_pair(8),None);
    }
}


// Additive readout of the SAME ordered fibre, not its positional integer.
// Source geometry: DASHI MinimalKernelAlgebra support/sign and
// PhaseEnrichedTrit; no evidence/truth authority is conferred by mass.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct TritMass {
    pub positive: usize,
    pub negative: usize,
    pub zero: usize,
}
impl TritMass {
    pub fn from_word(word: &[Trit]) -> Self {
        let mut out = Self { positive: 0, negative: 0, zero: 0 };
        for t in word {
            match t {
                Trit::Pos => out.positive += 1,
                Trit::Neg => out.negative += 1,
                Trit::Zero => out.zero += 1,
            }
        }
        out
    }
    /// Sign and unsigned magnitude avoid a signed machine-width cast.
    pub fn net(self) -> (Trit, usize) {
        use std::cmp::Ordering;
        match self.positive.cmp(&self.negative) {
            Ordering::Greater => (Trit::Pos, self.positive - self.negative),
            Ordering::Less => (Trit::Neg, self.negative - self.positive),
            Ordering::Equal => (Trit::Zero, 0),
        }
    }
    pub fn antipode(self) -> Self {
        Self { positive: self.negative, negative: self.positive, zero: self.zero }
    }
    /// Additive across disjoint concatenated coordinate inventories only.
    pub fn checked_concat(self, other: Self) -> Option<Self> {
        let out = Self {
            positive: self.positive.checked_add(other.positive)?,
            negative: self.negative.checked_add(other.negative)?,
            zero: self.zero.checked_add(other.zero)?,
        };
        out.positive.checked_add(out.negative)?.checked_add(out.zero)?;
        Some(out)
    }
}
impl TritFibre {
    /// Exact additive valuation directly from physical support/sign words.
    /// Keep the original fibre: these counts are not an inverse.
    pub fn mass(&self) -> Option<TritMass> {
        if !canonical_bits(&self.support, self.len) { return None; }
        let active: usize = self.support.iter().map(|b| b.count_ones() as usize).sum();
        if active > self.len || !canonical_bits(&self.negative, active) { return None; }
        let negative: usize = self.negative.iter().map(|b| b.count_ones() as usize).sum();
        Some(TritMass { positive: active - negative, negative, zero: self.len - active })
    }
}
#[cfg(test)]
mod additive_valuation_tests {
    use super::*;
    #[test]
    fn additive_and_positional_are_distinct_and_packed_mass_commutes() {
        use Trit::{Neg, Pos, Zero};
        assert_eq!(TritMass::from_word(&[Pos; 3]).net(), (Pos, 3));
        assert_eq!(encode_centered_block(&[Pos; 3]), Some(13));
        let a = TritMass::from_word(&[Pos, Zero, Neg]);
        let b = TritMass::from_word(&[Zero; 3]);
        assert_eq!(a.net(), b.net());
        assert_ne!(a, b);
        assert_eq!(a, TritMass::from_word(&[Neg, Zero, Pos]));
        assert_ne!(TritFibre::encode(&[Pos, Zero, Neg]), TritFibre::encode(&[Neg, Zero, Pos]));
        for n in 0..=7 {
            for mut rank in 0..3usize.pow(n as u32) {
                let word: Vec<_> = (0..n).map(|_| { let t = Trit::ALL[rank % 3]; rank /= 3; t }).collect();
                let mass = TritMass::from_word(&word);
                assert_eq!(TritFibre::encode(&word).mass(), Some(mass));
                let inverse: Vec<_> = word.iter().map(|t| t.inv()).collect();
                assert_eq!(TritMass::from_word(&inverse), mass.antipode());
                for k in 0..=n {
                    assert_eq!(TritMass::from_word(&word[..k]).checked_concat(TritMass::from_word(&word[k..])), Some(mass));
                }
            }
        }
        assert!(TritFibre { len: 1, support: vec![128], negative: vec![] }.mass().is_none());
        assert!(TritFibre { len: 1, support: vec![1], negative: vec![128] }.mass().is_none());
        assert!(TritMass { positive: usize::MAX, negative: 0, zero: 0 }
            .checked_concat(TritMass { positive: 0, negative: 0, zero: 1 }).is_none());
    }
}
