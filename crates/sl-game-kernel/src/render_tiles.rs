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


/// Go descriptor ABI DGR2. The original chess DGR1 is unchanged.
/// A tile consists of background, grid, stone and edge/stone flags.
/// Geometry stays in the native descriptor owner; GPU only rasterizes.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct GoTile{bg:u32,grid:u32,stone:u32,flags:u32}
fn go_desc(s:&crate::go_spectral::StrategicGo,p:usize)->GoTile{
    use crate::go::Color;
    let n=s.state().size();let x=p%n;let y=p/n;
    let h=s.field()[p];let d=(h.abs()*55/s.denominator()) as u32;
    let bg=if h>=0{rgb(205-d,165-d/2,103)}else{rgb(205,165+d/2,103+d)};
    let (stone,occupied)=match s.state().at(p){
        Some(Color::Black)=>(rgb(22,25,29),16),
        Some(Color::White)=>(rgb(248,244,229),16),
        None=>(0,0)
    };
    let flags=occupied|u32::from(x>0)|u32::from(x+1<n)*2|
        u32::from(y>0)*4|u32::from(y+1<n)*8;
    GoTile{bg,grid:rgb(90,64,37),stone,flags}
}
fn go_pixel(t:GoTile,x:usize,y:usize)->u32{
    let dx=2*x as i32-15;let dy=2*y as i32-15;
    if t.flags&16!=0&&dx*dx+dy*dy<=169{return t.stone;}
    let line=(y==7||y==8)&&((x<=8&&t.flags&1!=0)||(x>=7&&t.flags&2!=0))||
        (x==7||x==8)&&((y<=8&&t.flags&4!=0)||(y>=7&&t.flags&8!=0));
    if line{t.grid}else{t.bg}
}
fn go_render(pixels:&mut [u32],n:usize,i:usize,t:GoTile){
    let w=n*TILE;let x=i%n*TILE;let y=i/n*TILE;
    for dy in 0..TILE{for dx in 0..TILE{pixels[(y+dy)*w+x+dx]=go_pixel(t,dx,dy);}}
}
pub struct GoRaster{
    receiver:crate::go_runtime::GoReceiver,field:crate::go_spectral::StrategicGo,
    tiles:Vec<GoTile>,pixels:Vec<u32>,dirty:[u32;12],
}
impl GoRaster{
    pub fn new(receiver:crate::go_runtime::GoReceiver)->Self{
        let field=crate::go_spectral::StrategicGo::new(receiver.state().clone());
        let n=receiver.state().size();
        let tiles:Vec<_>=(0..n*n).map(|p|go_desc(&field,p)).collect();
        let mut pixels=vec![0;n*n*TILE*TILE];let mut dirty=[0;12];
        for (i,&t) in tiles.iter().enumerate(){go_render(&mut pixels,n,i,t);dirty[i/32]|=1<<(i%32);}
        Self{receiver,field,tiles,pixels,dirty}
    }
    pub fn accept(&mut self,e:crate::go_runtime::GoEvent)->Result<(),String>{
        // Only the replay receiver can advance the board. Preview the
        // rule successor, transport the signed heat delta, audit locality,
        // then commit atomically with raster publication.
        let proposal=self.receiver.preview(e)?;let n=proposal.state().size();
        let changed=proposal.dirty();
        let field=self.field.transport_to(proposal.state().clone(),changed)?;
        let mut dirty=[0u32;12];
        for i in 0..n*n{
            if changed.iter().any(|&p|(p%n).abs_diff(i%n)+(p/n).abs_diff(i/n)<=4){
                dirty[i/32]|=1<<(i%32);
            }
        }
        let next:Vec<_>=(0..n*n).map(|p|go_desc(&field,p)).collect();
        for i in 0..n*n{
            if next[i]!=self.tiles[i]&&dirty[i/32]&(1<<(i%32))==0{
                return Err("Go descriptor exceeds admitted heat support".into());
            }
        }
        // No fallible raster validation remains; commit the predecessor-
        // bound rule state before publishing the descriptor/pixel update.
        self.receiver.commit(proposal)?;
        for (i,&t) in next.iter().enumerate(){if dirty[i/32]&(1<<(i%32))!=0{
            go_render(&mut self.pixels,n,i,t);
        }}
        self.field=field;self.tiles=next;self.dirty=dirty;Ok(())
    }
    pub fn dense_matches(&self)->bool{
        let n=self.receiver.state().size();let mut pixels=vec![0;n*n*TILE*TILE];
        for (i,&t) in self.tiles.iter().enumerate(){go_render(&mut pixels,n,i,t);}
        pixels==self.pixels
    }
    /// DGR2: magic, seq u64, size u32, dirty 12*u32, n*n descriptors,
    /// n*n*256 reference pixels. All little endian. Fixture only.
    pub fn write_acceptance<W:Write>(&self,w:&mut W)->io::Result<()>{
        w.write_all(b"DGR2")?;w.write_all(&self.receiver.seq().to_le_bytes())?;
        w.write_all(&(self.receiver.state().size() as u32).to_le_bytes())?;
        for v in self.dirty{w.write_all(&v.to_le_bytes())?;}
        for t in &self.tiles{for v in [t.bg,t.grid,t.stone,t.flags]{w.write_all(&v.to_le_bytes())?;}}
        for &v in &self.pixels{w.write_all(&v.to_le_bytes())?;}Ok(())
    }
}
#[cfg(test)]
mod go_tests{
    use super::*;
    use crate::{go::Move,go_runtime::{GoRuntime,GoReceiver,GoAction},dag::{Limits,ResourceConfig}};
    #[test]fn wrong_delta_and_stale_event_do_not_publish(){
        let mut r=GoRuntime::new(3,1,[7;16],1,Limits::default(),ResourceConfig::default(),64).unwrap();
        let t=r.stage_checkpoint().unwrap();
        let recv=GoReceiver::read_checkpoint(&mut r.staged_bytes(t).unwrap()).unwrap();r.complete_staging(t).unwrap();
        let mut raster=GoRaster::new(recv);
        let e=r.apply(GoAction::Play(Move::Place(0))).unwrap();
        let before=raster.receiver.seq();let pixels=raster.pixels.clone();
        assert!(raster.field.transport_to(r.state().clone(),&[]).is_err());
        assert_eq!(before,raster.receiver.seq());assert_eq!(pixels,raster.pixels);
        raster.accept(e).unwrap();let after=raster.pixels.clone();
        assert!(raster.accept(e).is_err());assert_eq!(raster.receiver.seq(),1);assert_eq!(after,raster.pixels);
    }
    #[test]fn variable_board_capture_pass_and_undo_raster(){
        for n in [3,9,19]{
            let mut r=GoRuntime::new(n,1,[7;16],1,Limits::default(),ResourceConfig::default(),64).unwrap();
            let t=r.stage_checkpoint().unwrap();
            let recv=GoReceiver::read_checkpoint(&mut r.staged_bytes(t).unwrap()).unwrap();
            r.complete_staging(t).unwrap();
            let mut raster=GoRaster::new(recv);let initial=raster.pixels.clone();
            for m in [Move::Place(1),Move::Place(n+1),Move::Place(n),Move::Pass,
                Move::Place(n+2),Move::Pass,Move::Place(2*n+1)]{
                raster.accept(r.apply(GoAction::Play(m)).unwrap()).unwrap();
                assert!(raster.dense_matches());
                if m==Move::Pass{assert_eq!(raster.dirty,[0;12]);}
            }
            for _ in 0..7{raster.accept(r.apply(GoAction::Undo).unwrap()).unwrap();assert!(raster.dense_matches());}
            assert_eq!(initial,raster.pixels);
        }
    }
}
