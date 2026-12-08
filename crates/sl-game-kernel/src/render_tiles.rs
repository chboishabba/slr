//! Exact native raster consumer. Geometry descriptors are produced from the
//! already admitted BoardView; GPU receives only these descriptors and the
//! affected tile mask. No game semantics are reimplemented in renderer glue.
use crate::{frame::Frame,view::{BoardView,Refresh}};
use std::io::{self,Write};
pub const TILE:usize=16;
pub const WIDTH:usize=8*TILE;
pub const PIXELS:usize=WIDTH*WIDTH;
#[derive(Clone,Copy,Debug,PartialEq,Eq,Default)]
pub struct Tile{bg:u32,fg:u32,glyph:u64}
fn rgb(r:u32,g:u32,b:u32)->u32{r|(g<<8)|(b<<16)|0xff000000}
fn glyph(piece:u8)->u64{
    if piece==0{return 0;}
    let rows:[u8;7]=match (piece-1)%6{
        0=>[30,17,17,30,16,16,16], // P
        1=>[17,25,25,21,19,19,17], // N
        2=>[30,17,17,30,17,17,30], // B
        3=>[30,17,17,30,20,18,17], // R
        4=>[14,17,17,17,21,18,13], // Q
        _=>[17,18,20,24,20,18,17], // K
    };
    rows.into_iter().enumerate().fold(0,|a,(i,r)|a|((r as u64)<<(5*i)))
}
fn describe(i:usize,p:u8,white:u8,black:u8)->Tile{
    let light=(i%8+i/8)%2==1;
    let base=if light{190}else{105};
    let r=(base+9*u32::from(black.min(5))).min(255);
    let b=(base+9*u32::from(white.min(5))).min(255);
    Tile{bg:rgb(r,base,b),fg:if p<=6{rgb(250,250,245)}else{rgb(15,15,20)},glyph:glyph(p)}
}
fn pixel(t:Tile,x:usize,y:usize)->u32{
    // 5x7 glyph, doubled pixels, centered at (3,1).
    if (3..13).contains(&x)&&(1..15).contains(&y){
        let k=((y-1)/2)*5+4-(x-3)/2;
        if (t.glyph>>k)&1!=0{return t.fg;}
    }
    t.bg
}
fn render_tile(p:&mut [u32],i:usize,t:Tile){
    let x=(i%8)*TILE;let y=(7-i/8)*TILE;
    for dy in 0..TILE{for dx in 0..TILE{p[(y+dy)*WIDTH+x+dx]=pixel(t,dx,dy);}}
}
pub struct Raster{tiles:[Tile;64],pixels:Vec<u32>,seq:Option<u64>}
impl Raster{
    pub fn new()->Self{Self{tiles:[Tile::default();64],pixels:vec![0;PIXELS],seq:None}}
    fn descriptors(view:&BoardView,frame:&Frame)->[Tile;64]{
        let a=view.attack_counts();
        std::array::from_fn(|i|describe(i,frame.snapshot.squares[i],a[0][i],a[1][i]))
    }
    /// BoardView is the source owner. On a fresh raster paint all tiles.
    /// Verify the changed descriptor set is covered by the admitted observer
    /// mask; refuse omitted dependencies rather than hide them with a repaint.
    pub fn update(&mut self,view:&BoardView,receipt:&Refresh)->Result<u64,&'static str>{
        let frame=view.current().ok_or("no admitted frame")?;
        let dirty=match self.seq{None=>u64::MAX,Some(seq)=>{
            if seq.checked_add(1)!=Some(frame.seq){return Err("raster sequence mismatch");}
            frame.dirty|receipt.attack_targets_changed
        }};
        let next=Self::descriptors(view,frame);
        let actual=crate::changed_mask(&self.tiles,&next);
        if actual&!dirty!=0{return Err("raster observer omitted dependency");}
        for (i,&t) in next.iter().enumerate(){if dirty&(1u64<<i)!=0{render_tile(&mut self.pixels,i,t);}}
        self.tiles=next;self.seq=Some(frame.seq);Ok(dirty)
    }
    pub fn dense_matches(&self)->bool{
        let mut dense=vec![0;PIXELS];
        for (i,&t) in self.tiles.iter().enumerate(){render_tile(&mut dense,i,t);}
        self.pixels==dense
    }
    pub fn pixels(&self)->&[u32]{&self.pixels}
    /// Acceptance stream DGR1: seq, dirty, 64*4 u32 descriptors, dense
    /// reference pixels. Native expected image is part of the test fixture,
    /// not required production transport.
    pub fn write_acceptance<W:Write>(&self,w:&mut W,dirty:u64)->io::Result<()>{
        let seq=self.seq.ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"uninitialized raster"))?;
        w.write_all(b"DGR1")?;w.write_all(&seq.to_le_bytes())?;w.write_all(&dirty.to_le_bytes())?;
        for t in &self.tiles{for v in [t.bg,t.fg,t.glyph as u32,(t.glyph>>32)as u32]{w.write_all(&v.to_le_bytes())?;}}
        for &v in &self.pixels{w.write_all(&v.to_le_bytes())?;}Ok(())
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::{history::{HistoryChess,Session},frame::Snapshot};
    #[test]fn native_raster_replays_special_and_inverse_transitions(){
        let mut s=Session::new(HistoryChess::start());
        let mut f=Frame::initial([3;16],Snapshot::chess(s.current()));
        let mut v=BoardView::new();let mut r=Raster::new();
        let a=v.accept(f.clone()).unwrap();assert_eq!(r.update(&v,&a).unwrap(),u64::MAX);
        let first=r.pixels.clone();
        for m in ["e2e4","e7e5","g1f3","undo","undo","undo"]{
            if m=="undo"{assert!(s.undo());}else{s.uci(m).unwrap();}
            f=f.next(Snapshot::chess(s.current())).unwrap();
            let a=v.accept(f.clone()).unwrap();r.update(&v,&a).unwrap();assert!(r.dense_matches());
        }
        assert_eq!(r.pixels,first);
    }
}
