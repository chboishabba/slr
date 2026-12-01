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
