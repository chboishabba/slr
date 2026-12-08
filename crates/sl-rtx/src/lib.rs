//! dashiRTX: conservative primary-ray support and persistent observer.
//! Integer predicates, floating output depth. No shadows, indirect transport,
//! camera rotation or physical GPU admission. Dense comparator is not runtime input.
use std::collections::{BTreeMap,BTreeSet};
pub mod virtual_geometry;
mod tile_index;

const MAX: i64 = 1_000_000;
const TILE: usize = 8;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Camera {
    pub origin: [i64; 3], pub focal: i64,
    pub cx: i64, pub cy: i64, pub width: usize, pub height: usize,
}
impl Camera {
    fn valid(self) -> bool {
        (1..=4096).contains(&self.width) && (1..=4096).contains(&self.height)
        && (1..=4096).contains(&self.focal)
        && (0..=4096).contains(&self.cx) && (0..=4096).contains(&self.cy)
        && self.origin.iter().all(|v| (-MAX..=MAX).contains(v))
    }
    fn ray(self, x: usize, y: usize) -> [i128; 3] {
        [x as i128-self.cx as i128, y as i128-self.cy as i128,self.focal as i128]
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sphere {
    pub id: u32, pub center: [i64;3], pub radius: i64, pub rgb: [u8;3],
}
impl Sphere {
    fn relative(self, c: Camera) -> [i128;3] {
        std::array::from_fn(|i|self.center[i] as i128-c.origin[i] as i128)
    }
    fn valid(self)->bool {
        (1..=MAX).contains(&self.radius) && self.center.iter().all(|v|(-MAX..=MAX).contains(v))
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Triangle{pub id:u32,pub vertices:[[i64;3];3],pub rgb:[u8;3]}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Primitive{Sphere(Sphere),Triangle(Triangle)}
impl Primitive{
    pub fn id(self)->u32{match self{Self::Sphere(s)=>s.id,Self::Triangle(t)=>t.id}}
    fn rgb(self)->[u8;3]{match self{Self::Sphere(s)=>s.rgb,Self::Triangle(t)=>t.rgb}}
    fn same_geometry(self,b:Self)->bool{match (self,b){
        (Self::Sphere(a),Self::Sphere(b))=>a.center==b.center&&a.radius==b.radius,
        (Self::Triangle(a),Self::Triangle(b))=>a.vertices==b.vertices,
        _=>false,
    }}
    fn valid(self)->bool{match self{
        Self::Sphere(s)=>s.valid(),
        Self::Triangle(t)=>{
            if !t.vertices.iter().flatten().all(|v|(-MAX..=MAX).contains(v)){return false;}
            let p=t.vertices.map(|v|v.map(|x|x as i128));
            cross(sub(p[1],p[0]),sub(p[2],p[0]))!=[0;3]
        }
    }}
    fn bounds(self,c:Camera)->([i128;3],[i128;3]){match self{
        Self::Sphere(s)=>{let p=s.relative(c);let r=s.radius as i128;(p.map(|x|x-r),p.map(|x|x+r))}
        Self::Triangle(t)=>{
            let p=t.vertices.map(|v|std::array::from_fn::<_,3,_>(|i|v[i] as i128-c.origin[i] as i128));
            (std::array::from_fn(|i|p[0][i].min(p[1][i]).min(p[2][i])),
             std::array::from_fn(|i|p[0][i].max(p[1][i]).max(p[2][i])))
        }
    }}
}
#[derive(Clone, Debug, Default)]
pub struct Scene(BTreeMap<u32,Primitive>);
/// Local owner transaction; not an externally supplied dirty-mask assertion.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Edit{Upsert(Primitive),Remove(u32)}
impl Edit{fn id(self)->u32{match self{Self::Upsert(p)=>p.id(),Self::Remove(id)=>id}}}
impl Scene {
    pub fn new(spheres: impl IntoIterator<Item=Sphere>)->Result<Self,&'static str>{
        Self::mixed(spheres.into_iter().map(Primitive::Sphere))
    }
    pub fn mixed(primitives:impl IntoIterator<Item=Primitive>)->Result<Self,&'static str>{
        let mut out=BTreeMap::new();
        for s in primitives {
            if !s.valid() || out.insert(s.id(),s).is_some() || out.len()>4096 {return Err("invalid primitive or scene");}
        }
        Ok(Self(out))
    }
    pub fn get(&self,id:u32)->Option<Primitive>{self.0.get(&id).copied()}
    pub fn len(&self)->usize{self.0.len()}
    pub fn is_empty(&self)->bool{self.0.is_empty()}
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {pub id:u32, pub axial_depth:f64, pub rgb:[u8;3]}
pub type Pixel=Option<Hit>;
fn dot(a:[i128;3],b:[i128;3])->i128 { (0..3).map(|i|a[i]*b[i]).sum() }
fn intersect_sphere(c:Camera,x:usize,y:usize,s:Sphere)->Pixel {
    let d=c.ray(x,y);let p=s.relative(c);
    let a=dot(d,d);let b=dot(d,p);let k=dot(p,p)-(s.radius as i128).pow(2);
    let disc=b*b-a*k;
    // Positive roots only. k>0 with b<=0 means both roots nonpositive.
    if disc<0 || (k>=0 && b<=0) {return None;}
    let q=b as f64+(disc as f64).sqrt();
    // For interior or surface origins use the exit root; avoid cancellation
    // for a near-boundary interior ray directed away from the centre.
    let t=if k>0 {k as f64/q}
        else if k<0 && b<0 {(-k) as f64/((disc as f64).sqrt()-b as f64)}
        else {q/a as f64};
    Some(Hit{id:s.id,axial_depth:t*c.focal as f64,rgb:s.rgb})
}
fn sub(a:[i128;3],b:[i128;3])->[i128;3]{std::array::from_fn(|i|a[i]-b[i])}
fn cross(a:[i128;3],b:[i128;3])->[i128;3]{
    [a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]
}
/// Two-sided Moller-Trumbore in exact signed integer predicates. Boundaries
/// included; degenerate triangles refused at input; coplanar rays are misses.
/// Only the reported depth is rounded. Deterministic tie is smaller ID.
fn intersect_triangle(c:Camera,x:usize,y:usize,s:Triangle)->Pixel{
    let p=s.vertices.map(|v|std::array::from_fn::<_,3,_>(|i|v[i] as i128-c.origin[i] as i128));
    let e1=sub(p[1],p[0]);let e2=sub(p[2],p[0]);let d=c.ray(x,y);
    let h=cross(d,e2);let mut det=dot(e1,h);
    if det==0{return None;}
    let a=p[0].map(|v|-v);let q=cross(a,e1);
    let mut u=dot(a,h);let mut v=dot(d,q);let mut t=dot(e2,q);
    if det<0{det=-det;u=-u;v=-v;t=-t;}
    if u<0||v<0||u+v>det||t<=0{return None;}
    // Parallel-to-image-plane triangles have exact integer axial depth.
    // Use the same canonical output as a whole-tile coverage certificate.
    let axial_depth=if p[0][2]==p[1][2]&&p[1][2]==p[2][2]{p[0][2] as f64}
        else{(t as f64/det as f64)*c.focal as f64};
    Some(Hit{id:s.id,axial_depth,rgb:s.rgb})
}
fn intersect(c:Camera,x:usize,y:usize,s:Primitive)->Pixel{match s{
    Primitive::Sphere(s)=>intersect_sphere(c,x,y,s),
    Primitive::Triangle(t)=>intersect_triangle(c,x,y,t),
}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Rect{pub x0:usize,pub x1:usize,pub y0:usize,pub y1:usize}
impl Rect {
    fn full(c:Camera)->Self{Self{x0:0,x1:c.width,y0:0,y1:c.height}}
    fn leaf(self)->bool{self.x1-self.x0<=TILE && self.y1-self.y0<=TILE}
    fn children(self)->impl Iterator<Item=Self>{
        let mx=self.x0+(self.x1-self.x0)/2;let my=self.y0+(self.y1-self.y0)/2;
        [(self.x0,mx,self.y0,my),(mx,self.x1,self.y0,my),
         (self.x0,mx,my,self.y1),(mx,self.x1,my,self.y1)].into_iter()
         .filter(|&(a,b,c,d)|a<b&&c<d).map(|(x0,x1,y0,y1)|Self{x0,x1,y0,y1})
    }
}
/// Exact necessary condition for a positive ray/primitive intersection in rect.
/// Each primitive is contained in its AABB; positive z allows division-free
/// cone-plane tests. Near-plane crossing conservatively reopens all directions.
fn support(c:Camera,r:Rect,s:Primitive)->bool {
    let (pmin,pmax)=s.bounds(c);
    let zl=pmin[2];let zh=pmax[2];
    if zh<=0{return false;} if zl<=0{return true;}
    let f=c.focal as i128;
    let overlaps=|axis:usize,lo:i128,hi:i128|{
        let min_l=(lo*zl).min(lo*zh);
        let max_h=(hi*zl).max(hi*zh);
        f*pmax[axis]>=min_l && f*pmin[axis]<=max_h
    };
    overlaps(0,r.x0 as i128-c.cx as i128,r.x1 as i128-1-c.cx as i128)
    && overlaps(1,r.y0 as i128-c.cy as i128,r.y1 as i128-1-c.cy as i128)
}
/// Exact coarse tile admission for a single candidate constant-depth
/// triangle. A projected triangle is convex: all four integer-pixel
/// rectangle corners inside its closed halfplanes imply every pixel inside.
/// No approximate mesh proxy and no claim when another candidate competes.
fn uniform_tile_hit(c:Camera,r:Rect,p:Primitive)->Pixel{
    let Primitive::Triangle(t)=p else{return None;};
    let z=(t.vertices[0][2]-c.origin[2]) as i128;
    if z<=0||t.vertices.iter().any(|v|(v[2]-c.origin[2]) as i128!=z){return None;}
    let f=c.focal as i128;
    let v=t.vertices.map(|v|[(v[0]-c.origin[0]) as i128*f,(v[1]-c.origin[1]) as i128*f]);
    let edge=|a:[i128;2],b:[i128;2],p:[i128;2]|(b[0]-a[0])*(p[1]-a[1])-(b[1]-a[1])*(p[0]-a[0]);
    let orient=edge(v[0],v[1],v[2]);if orient==0{return None;}
    for x in [r.x0,r.x1-1]{for y in [r.y0,r.y1-1]{
        let q=[(x as i128-c.cx as i128)*z,(y as i128-c.cy as i128)*z];
        for i in 0..3{let e=edge(v[i],v[(i+1)%3],q);
            if (orient>0&&e<0)||(orient<0&&e>0){return None;}}
    }}
    Some(Hit{id:t.id,axial_depth:z as f64,rgb:t.rgb})
}
#[derive(Clone,Copy,Debug,Default)]
pub struct Work {
    pub scene_records:u64,pub nodes:u64,pub support_tests:u64,
    pub ray_tests:u64,pub pixel_writes:u64,pub dirty_leaves:u64,
    pub winner_reuses:u64,pub winner_reacquisitions:u64,
    pub transported_pixels:u64,
    pub index_tests:u64,pub indexed_tiles:u64,pub index_fallbacks:u64,
    pub coarse_tests:u64,pub coarse_tiles:u64,pub coarse_pixels:u64,
}
fn nearest(c:Camera,x:usize,y:usize,ss:&[&Primitive],w:&mut Work)->Pixel{
    extend_nearest(c,x,y,ss,None,w)
}
fn extend_nearest(c:Camera,x:usize,y:usize,ss:&[&Primitive],mut best:Pixel,w:&mut Work)->Pixel{
    for &s in ss {
        w.ray_tests+=1;
        if let Some(h)=intersect(c,x,y,*s) {
            if best.map_or(true,|b|h.axial_depth<b.axial_depth ||
                (h.axial_depth==b.axial_depth && h.id<b.id)){best=Some(h);}
        }
    }
    best
}
fn filtered<'a>(c:Camera,r:Rect,ss:&[&'a Primitive],w:&mut Work)->Vec<&'a Primitive>{
    ss.iter().copied().filter(|s|{w.support_tests+=1;support(c,r,**s)}).collect()
}
struct Changes<'a>{scene:&'a Scene,geometry:BTreeSet<u32>}
fn fill_uniform(c:Camera,r:Rect,candidates:&[&Primitive],pixels:&mut[Pixel],w:&mut Work,patches:&mut Vec<Rect>)->bool{
    let [p]=candidates else{return false;};w.coarse_tests+=1;
    let Some(hit)=uniform_tile_hit(c,r,**p) else{return false;};
    let count=((r.x1-r.x0)*(r.y1-r.y0)) as u64;
    for y in r.y0..r.y1{pixels[y*c.width+r.x0..y*c.width+r.x1].fill(Some(hit));}
    patches.push(r);w.coarse_tiles+=1;w.coarse_pixels+=count;w.pixel_writes+=count;w.dirty_leaves+=1;true
}
fn render_leaf(c:Camera,r:Rect,candidates:&[&Primitive],change:Option<&Changes<'_>>,pixels:&mut[Pixel],w:&mut Work,patches:&mut Vec<Rect>){
    if fill_uniform(c,r,candidates,pixels,w,patches){return;}
    w.dirty_leaves+=1;patches.push(r);
    let new_geometry:Vec<_>=change.map_or_else(Vec::new,|d|candidates.iter().copied()
        .filter(|s|d.geometry.contains(&s.id())).collect());
    for y in r.y0..r.y1 {for x in r.x0..r.x1{
        let i=y*c.width+x;
        let value=match change{
            Some(d) if !pixels[i].is_some_and(|h|d.geometry.contains(&h.id))=>{
                let seed=pixels[i].map(|mut h|{h.rgb=d.scene.0[&h.id].rgb();h});
                w.winner_reuses+=1;extend_nearest(c,x,y,&new_geometry,seed,w)
            }
            Some(_)=>{w.winner_reacquisitions+=1;nearest(c,x,y,candidates,w)}
            None=>nearest(c,x,y,candidates,w),
        };
        pixels[i]=value;w.pixel_writes+=1;
    }}
}
fn render(c:Camera,r:Rect,all:&[&Primitive],dirty:&[&Primitive],change:Option<&Changes<'_>>,pixels:&mut[Pixel],w:&mut Work,patches:&mut Vec<Rect>){
    w.nodes+=1;
    let changed=if change.is_none(){Vec::new()}else{filtered(c,r,dirty,w)};
    if change.is_some()&&changed.is_empty(){return;}
    let candidates=filtered(c,r,all,w);
    if candidates.is_empty()||r.leaf(){
        render_leaf(c,r,&candidates,change,pixels,w,patches);
    }else if !fill_uniform(c,r,&candidates,pixels,w,patches){
        for child in r.children(){render(c,child,&candidates,&changed,change,pixels,w,patches);}
    }
}
/// Scene ownership is local. Update compares complete old/new records rather
/// than trusting an externally supplied dirty mask. Pixel output is resident.
pub struct Frame{camera:Camera,scene:Scene,pixels:Vec<Pixel>,delta:FrameDelta,index:Option<tile_index::Index>}
/// Local, producer-owned delta. Not a network authentication mechanism.
/// A shift is applied first, followed by replacement rectangles from the new
/// frame. Rectangles partition the actually recomputed regions.
#[derive(Clone,Debug)]
pub struct FrameDelta{
    pub owner:u64,pub seq:u64,pub parent:Option<u64>,
    pub shift:Option<(i64,i64)>,pub patches:Vec<Rect>,
}
static NEXT_OWNER:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);

fn shift_overlap(pixels:&mut[Pixel],width:usize,height:usize,dx:i64,dy:i64)->Option<Rect>{
    let w=width as i64;let h=height as i64;
    if dx.abs()>=w || dy.abs()>=h{return None;}
    let x0=dx.max(0) as usize;let x1=(w+dx).min(w) as usize;
    let y0=dy.max(0) as usize;let y1=(h+dy).min(h) as usize;
    let sx0=(x0 as i64-dx) as usize;
    let n=x1-x0;
    for j in 0..(y1-y0){
        let y=if dy>0{y1-1-j}else{y0+j};
        let sy=(y as i64-dy) as usize;
        let src=sy*width+sx0;
        pixels.copy_within(src..src+n,y*width+x0);
    }
    Some(Rect{x0,x1,y0,y1})
}

/// Trusted in-process receiver. Checkpoint explicitly copies a full frame;
/// subsequent applications require the exact immediate predecessor and owner.
/// No hidden full-frame equality validation on the hot path.
pub struct ResidentView{owner:u64,seq:u64,width:usize,height:usize,pixels:Vec<Pixel>}
impl ResidentView{
    pub fn checkpoint(frame:&Frame)->Result<Self,&'static str>{
        let mut pixels=Vec::new();
        pixels.try_reserve_exact(frame.pixels.len()).map_err(|_|"view allocation")?;
        pixels.extend_from_slice(&frame.pixels);
        Ok(Self{owner:frame.delta.owner,seq:frame.delta.seq,width:frame.camera.width,height:frame.camera.height,pixels})
    }
    pub fn pixels(&self)->&[Pixel]{&self.pixels}
    pub fn apply(&mut self,frame:&Frame)->Result<u64,&'static str>{
        let d=&frame.delta;
        if d.owner!=self.owner || d.parent!=Some(self.seq) ||
            self.seq.checked_add(1)!=Some(d.seq) ||
            self.width!=frame.camera.width || self.height!=frame.camera.height{
            return Err("wrong owner, extent or predecessor; checkpoint required");
        }
        let mut copied=0u64;
        if let Some((dx,dy))=d.shift{
            let r=shift_overlap(&mut self.pixels,self.width,self.height,dx,dy).expect("producer admitted shift");
            copied+=((r.x1-r.x0)*(r.y1-r.y0)) as u64;
        }
        for r in &d.patches{
            for y in r.y0..r.y1{
                let start=y*self.width+r.x0;let end=y*self.width+r.x1;
                self.pixels[start..end].copy_from_slice(&frame.pixels[start..end]);
                copied+=(end-start) as u64;
            }
        }
        self.seq=d.seq;Ok(copied)
    }
}
impl Frame{
    pub fn new(camera:Camera,scene:Scene)->Result<(Self,Work),&'static str>{
        if !camera.valid(){return Err("invalid camera");}
        let n=camera.width*camera.height;
        let mut pixels=Vec::new();pixels.try_reserve_exact(n).map_err(|_|"frame allocation")?;
        pixels.resize(n,None);
        let mut w=Work{scene_records:scene.0.len() as u64,..Work::default()};
        use std::sync::atomic::Ordering::Relaxed;
        let owner=NEXT_OWNER.fetch_update(Relaxed,Relaxed,|n|n.checked_add(1)).map_err(|_|"frame owner exhausted")?;
        let mut delta=FrameDelta{owner,seq:0,parent:None,shift:None,patches:Vec::new()};
        let all:Vec<_>=scene.0.values().collect();
        render(camera,Rect::full(camera),&all,&[],None,&mut pixels,&mut w,&mut delta.patches);
        let index=tile_index::Index::build(camera,&scene,&mut w);
        Ok((Self{camera,scene,pixels,delta,index},w))
    }
    pub fn pixels(&self)->&[Pixel]{&self.pixels}
    pub fn delta(&self)->&FrameDelta{&self.delta}
    pub fn indexed_links(&self)->Option<usize>{self.index.as_ref().map(|i|i.links())}
    /// Exact integer principal-point shift with identical scene, origin and focal
    /// length. Overlap pixels have IDENTICAL rays; no interpolated reprojection.
    /// Return false if no overlap; caller performs normal full acquisition.
    fn shift_principal(&mut self,c:Camera,scene:&Scene,w:&mut Work)->bool{
        let dx=c.cx-self.camera.cx;let dy=c.cy-self.camera.cy;
        let Some(Rect{x0,x1,y0,y1})=shift_overlap(&mut self.pixels,c.width,c.height,dx,dy) else{return false;};
        self.delta.shift=Some((dx,dy));
        w.transported_pixels=((x1-x0)*(y1-y0)) as u64;
        w.pixel_writes+=w.transported_pixels;
        let all:Vec<_>=scene.0.values().collect();
        // Disjoint complement of the reused rectangle.
        for rect in [
            Rect{x0:0,x1:c.width,y0:0,y1:y0},
            Rect{x0:0,x1:c.width,y0:y1,y1:c.height},
            Rect{x0:0,x1:x0,y0,y1},
            Rect{x0:x1,x1:c.width,y0,y1},
        ]{
            if rect.x0<rect.x1 && rect.y0<rect.y1{
                render(c,rect,&all,&[],None,&mut self.pixels,w,&mut self.delta.patches);
            }
        }
        true
    }
    /// Apply an authoritative local scene transaction under the unchanged
    /// camera. Validate every edit before touching the frame. No scan of old
    /// and new snapshots; an admitted index eliminates the root scene scan.
    /// Allocation failure/panic is not a transactional recovery guarantee.
    pub fn edit(&mut self,edits:&[Edit])->Result<Work,&'static str>{
        if edits.len()>8192{return Err("too many edits");}
        let next=self.delta.seq.checked_add(1).ok_or("frame sequence exhausted")?;
        let mut seen=BTreeSet::new();let mut count=self.scene.len() as i64;
        let mut dirty=Vec::new();let mut geometry=BTreeSet::new();
        for &edit in edits{
            let id=edit.id();
            if !seen.insert(id){return Err("duplicate edit identity");}
            let old=self.scene.get(id);
            let new=match edit{
                Edit::Upsert(p)=>{if !p.valid(){return Err("invalid primitive");}Some(p)}
                Edit::Remove(_)=>{if old.is_none(){return Err("absent removal");}None}
            };
            count+=(new.is_some() as i64)-(old.is_some() as i64);
            if old!=new{
                if let Some(p)=old{dirty.push(p);}
                if let Some(p)=new{dirty.push(p);}
                if !matches!((old,new),(Some(a),Some(b)) if a.same_geometry(b)){geometry.insert(id);}
            }
        }
        if !(0..=4096).contains(&count){return Err("scene capacity");}
        // No fallible semantic checks remain. Primitive ownership is internal.
        for &edit in edits{match edit{
            Edit::Upsert(p)=>{self.scene.0.insert(p.id(),p);}
            Edit::Remove(id)=>{self.scene.0.remove(&id);}
        }}
        self.delta.parent=Some(self.delta.seq);self.delta.seq=next;
        self.delta.shift=None;self.delta.patches.clear();
        let mut w=Work{scene_records:edits.len() as u64,..Work::default()};
        if !dirty.is_empty(){
            let ids:BTreeSet<_>=dirty.iter().map(|p|p.id()).collect();
            let tiles=self.index.as_mut().and_then(|index|index.changed(self.camera,&self.scene,&ids,&geometry,&mut w));
            if let Some(tiles)=tiles{
                let index=self.index.as_ref().expect("admitted index");
                let change=Changes{scene:&self.scene,geometry};
                for t in tiles{
                    w.indexed_tiles+=1;
                    let candidates=index.candidates(t,&self.scene);
                    let r=index.rect(self.camera,t);
                    // The old/new index already admits this dirty tile and
                    // all current candidates. No per-tile scan of the edit set.
                    w.nodes+=1;
                    render_leaf(self.camera,r,&candidates,Some(&change),&mut self.pixels,&mut w,&mut self.delta.patches);
                }
            }else{
                self.index=None;w.index_fallbacks+=1;
                let all:Vec<_>=self.scene.0.values().collect();
                let dirty:Vec<_>=dirty.iter().collect();
                let change=Changes{scene:&self.scene,geometry};
                render(self.camera,Rect::full(self.camera),&all,&dirty,Some(&change),&mut self.pixels,&mut w,&mut self.delta.patches);
            }
        }
        Ok(w)
    }
    pub fn update(&mut self,camera:Camera,scene:Scene)->Result<Work,&'static str>{
        if !camera.valid() || camera.width!=self.camera.width || camera.height!=self.camera.height{
            return Err("invalid camera or extent change; create new frame");
        }
        if self.camera==camera{
            let compared=(self.scene.len()+scene.len()) as u64;
            let mut edits=Vec::new();
            for id in self.scene.0.keys(){if scene.get(*id).is_none(){edits.push(Edit::Remove(*id));}}
            for (id,p) in &scene.0{if self.scene.get(*id)!=Some(*p){edits.push(Edit::Upsert(*p));}}
            let mut w=self.edit(&edits)?;w.scene_records+=compared;return Ok(w);
        }
        let next=self.delta.seq.checked_add(1).ok_or("frame sequence exhausted")?;
        self.delta.parent=Some(self.delta.seq);self.delta.seq=next;
        self.delta.shift=None;self.delta.patches.clear();
        let mut w=Work{scene_records:(self.scene.0.len()+scene.0.len()) as u64,..Work::default()};
        let full=self.camera!=camera;
        if full && self.camera.origin==camera.origin && self.camera.focal==camera.focal
            && self.scene.0==scene.0 && self.shift_principal(camera,&scene,&mut w){
            self.index=tile_index::Index::build(camera,&scene,&mut w);
            self.camera=camera;self.scene=scene;return Ok(w);
        }
        let mut dirty=Vec::new();
        let mut geometry=BTreeSet::new();
        let same_geometry=|a:&Primitive,b:Option<&Primitive>|
            b.is_some_and(|b|a.same_geometry(*b));
        if !full {
            for (id,s) in &self.scene.0 {
                if scene.0.get(id)!=Some(s){dirty.push(s);}
                if !same_geometry(s,scene.0.get(id)){geometry.insert(*id);}
            }
            for (id,s) in &scene.0 {
                if self.scene.0.get(id)!=Some(s){dirty.push(s);}
                if !same_geometry(s,self.scene.0.get(id)){geometry.insert(*id);}
            }
        }
        if full || !dirty.is_empty(){
            let all:Vec<_>=scene.0.values().collect();
            let change=Changes{scene:&scene,geometry};
            render(camera,Rect::full(camera),&all,&dirty,(!full).then_some(&change),&mut self.pixels,&mut w,&mut self.delta.patches);
        }
        self.index=tile_index::Index::build(camera,&scene,&mut w);
        self.camera=camera;self.scene=scene;Ok(w)
    }
}
/// Matched all-primitives/all-pixels comparator; same finite arithmetic and
/// tie semantics. Not invoked by Frame::new/update.
pub fn dense(c:Camera,s:&Scene)->Result<(Vec<Pixel>,Work),&'static str>{
    if !c.valid(){return Err("invalid camera");}
    let all:Vec<_>=s.0.values().collect();
    let mut out=Vec::new();out.try_reserve_exact(c.width*c.height).map_err(|_|"allocation")?;
    let mut w=Work{scene_records:s.0.len() as u64,..Work::default()};
    for y in 0..c.height {for x in 0..c.width{
        out.push(nearest(c,x,y,&all,&mut w));w.pixel_writes+=1;
    }}
    Ok((out,w))
}
#[cfg(test)]
mod tests{
    use super::*;
    fn cam()->Camera{Camera{origin:[0;3],focal:64,cx:36,cy:25,width:73,height:51}}
    fn sphere(id:u32,x:i64,y:i64,z:i64,radius:i64)->Sphere{Sphere{id,center:[x,y,z],radius,rgb:[id as u8,23,91]}}
    #[test]fn support_never_drops_a_hit(){
        let c=cam();let r=Rect::full(c);
        for z in [-12,-1,0,1,4,17,80] {for x in [-20,-3,0,3,20] {for y in [-8,0,9] {
            for rad in [1,3,10] {
                let s=sphere(0,x,y,z,rad);
                for j in 0..c.height {for i in 0..c.width {
                    if intersect_sphere(c,i,j,s).is_some(){
                        assert!(support(c,r,Primitive::Sphere(s)));
                        assert!(support(c,Rect{x0:i,x1:i+1,y0:j,y1:j+1},Primitive::Sphere(s)));
                    }
                }}
            }
        }}}
    }
    #[test]fn old_new_support_and_camera_reopening(){
        let mut c=cam();
        let back=sphere(1,0,0,80,24);let mut front=sphere(2,-8,0,30,3);
        let mut s=Scene::new([back,front]).unwrap();let(mut f,w)=Frame::new(c,s.clone()).unwrap();
        let (d,dw)=dense(c,&s).unwrap();assert_eq!(f.pixels(),d.as_slice());assert!(w.ray_tests<dw.ray_tests);
        let w=f.update(c,s.clone()).unwrap();assert_eq!(w.ray_tests,0);assert_eq!(w.pixel_writes,0);
        for x in -8..=8 {
            front.center[0]=x;front.rgb=[x as u8,2,3];s=Scene::new([back,front]).unwrap();
            let w=f.update(c,s.clone()).unwrap();assert_eq!(f.pixels(),dense(c,&s).unwrap().0.as_slice());
            assert!(w.pixel_writes<(c.width*c.height) as u64);
        }
        for ss in [vec![back],vec![],vec![sphere(9,0,0,0,2)],vec![back,front]]{
            s=Scene::new(ss).unwrap();f.update(c,s.clone()).unwrap();assert_eq!(f.pixels(),dense(c,&s).unwrap().0.as_slice());
        }
        c.origin[0]=3;f.update(c,s.clone()).unwrap();assert_eq!(f.pixels(),dense(c,&s).unwrap().0.as_slice());
    }
    #[test]fn recolour_never_retraces_and_new_occluder_competes(){
        let c=cam();let back=sphere(1,0,0,80,24);
        let mut front=sphere(2,0,0,30,3);
        let(mut f,_)=Frame::new(c,Scene::new([back]).unwrap()).unwrap();
        let s=Scene::new([back,front]).unwrap();let w=f.update(c,s.clone()).unwrap();
        assert_eq!(w.winner_reacquisitions,0);assert!(w.winner_reuses>0);
        assert_eq!(f.pixels(),dense(c,&s).unwrap().0.as_slice());
        front.rgb=[0,255,0];let s=Scene::new([back,front]).unwrap();
        let w=f.update(c,s.clone()).unwrap();assert_eq!(w.ray_tests,0);
        assert_eq!(f.pixels(),dense(c,&s).unwrap().0.as_slice());
        let s=Scene::new([back]).unwrap();let w=f.update(c,s.clone()).unwrap();
        assert!(w.winner_reacquisitions>0);assert_eq!(f.pixels(),dense(c,&s).unwrap().0.as_slice());
    }
    #[test]fn principal_point_integer_shift_exact_ray_identity(){
        let mut c=cam();let s=Scene::new([sphere(1,0,0,80,24),sphere(2,4,3,25,4)]).unwrap();
        let(mut f,_)=Frame::new(c,s.clone()).unwrap();
        for (dx,dy) in [(1,2),(-3,-1),(3,0),(0,-2),(7,-4),(-8,5)]{
            c.cx+=dx;c.cy+=dy;
            let w=f.update(c,s.clone()).unwrap();
            assert_eq!(w.transported_pixels,((c.width as i64-dx.abs())*(c.height as i64-dy.abs())) as u64);
            assert_eq!(w.pixel_writes,(c.width*c.height) as u64);
            assert_eq!(f.pixels(),dense(c,&s).unwrap().0.as_slice());
        }
        c.cx=500;let w=f.update(c,s.clone()).unwrap();
        assert_eq!(w.transported_pixels,0);assert_eq!(f.pixels(),dense(c,&s).unwrap().0.as_slice());
    }
    #[test]fn local_delta_reconstructs_and_refuses_stale_or_wrong_owner(){
        let mut c=cam();let mut front=sphere(2,0,0,25,3);let back=sphere(1,0,0,80,24);
        let mut s=Scene::new([back,front]).unwrap();
        let(mut f,_)=Frame::new(c,s.clone()).unwrap();let mut v=ResidentView::checkpoint(&f).unwrap();
        for i in 0..12{
            if i%3==0{front.center[0]+=1;s=Scene::new([back,front]).unwrap();}
            else if i%3==1{c.cx+=1;c.cy-=1;}
            let w=f.update(c,s.clone()).unwrap();
            assert_eq!(v.apply(&f).unwrap(),w.pixel_writes);
            assert_eq!(v.pixels(),f.pixels());assert_eq!(v.pixels(),dense(c,&s).unwrap().0.as_slice());
            assert!(v.apply(&f).is_err());
        }
        let(g,_)=Frame::new(c,s.clone()).unwrap();assert!(v.apply(&g).is_err());
        f.update(c,s.clone()).unwrap();f.update(c,s.clone()).unwrap();assert!(v.apply(&f).is_err());
        v=ResidentView::checkpoint(&f).unwrap();assert_eq!(v.pixels(),f.pixels());
    }
    #[test]fn mixed_mesh_and_sphere_exact_hit_predicates(){
        let c=cam();let back=Primitive::Sphere(sphere(1,0,0,80,24));
        let mut t=Triangle{id:2,vertices:[[-3,-3,10],[3,-3,10],[0,3,10]],rgb:[99,22,11]};
        assert_eq!(intersect_triangle(c,36,25,t).unwrap().axial_depth,10.0);
        t.vertices.swap(1,2);assert_eq!(intersect_triangle(c,36,25,t).unwrap().axial_depth,10.0);
        let s=Scene::mixed([back,Primitive::Triangle(t)]).unwrap();
        let(mut f,_)=Frame::new(c,s.clone()).unwrap();assert_eq!(f.pixels(),dense(c,&s).unwrap().0.as_slice());
        for shift in 0..10{
            for v in &mut t.vertices{v[0]+=1;}
            if shift==6{t.vertices[0][2]=-4;} // near-plane crossing
            let s=Scene::mixed([back,Primitive::Triangle(t)]).unwrap();
            f.update(c,s.clone()).unwrap();assert_eq!(f.pixels(),dense(c,&s).unwrap().0.as_slice());
        }
        let s=Scene::mixed([back]).unwrap();f.update(c,s.clone()).unwrap();
        assert_eq!(f.pixels(),dense(c,&s).unwrap().0.as_slice());
        assert!(Scene::mixed([Primitive::Triangle(Triangle{id:9,vertices:[[1,1,1];3],rgb:[0;3]})]).is_err());
    }
    #[test]fn authoritative_edits_and_atomic_semantic_refusal(){
        let c=cam();let back=Primitive::Sphere(sphere(1,0,0,80,24));
        let front=Primitive::Sphere(sphere(2,0,0,30,3));
        let(mut f,_)=Frame::new(c,Scene::mixed([back]).unwrap()).unwrap();
        let mut v=ResidentView::checkpoint(&f).unwrap();
        let w=f.edit(&[Edit::Upsert(front)]).unwrap();assert_eq!(w.scene_records,1);
        v.apply(&f).unwrap();assert_eq!(v.pixels(),dense(c,&Scene::mixed([back,front]).unwrap()).unwrap().0.as_slice());
        let seq=f.delta().seq;let before=f.pixels().to_vec();
        assert!(f.edit(&[Edit::Remove(2),Edit::Remove(99)]).is_err());
        assert!(f.edit(&[Edit::Remove(2),Edit::Upsert(front)]).is_err());
        assert_eq!(f.delta().seq,seq);assert_eq!(f.pixels(),before.as_slice());
        f.edit(&[Edit::Remove(2)]).unwrap();v.apply(&f).unwrap();
        assert_eq!(v.pixels(),dense(c,&Scene::mixed([back]).unwrap()).unwrap().0.as_slice());
        let w=f.edit(&[]).unwrap();assert_eq!(w.pixel_writes,0);assert_eq!(v.apply(&f).unwrap(),0);
    }
    #[test]fn exact_whole_triangle_tile_admission(){
        let c=cam();let mut t=Triangle{id:1,vertices:[[-1000,-1000,100],[1000,-1000,100],[0,1000,100]],rgb:[3,4,5]};
        let s=Scene::mixed([Primitive::Triangle(t)]).unwrap();let(mut f,w)=Frame::new(c,s.clone()).unwrap();
        assert_eq!(w.ray_tests,0);assert_eq!(w.coarse_pixels,(c.width*c.height) as u64);
        assert_eq!(f.delta().patches.len(),1);assert_eq!(f.pixels(),dense(c,&s).unwrap().0.as_slice());
        t.vertices.swap(1,2);t.rgb=[2,3,4];
        f.edit(&[Edit::Upsert(Primitive::Triangle(t))]).unwrap();
        let s=Scene::mixed([Primitive::Triangle(t)]).unwrap();assert_eq!(f.pixels(),dense(c,&s).unwrap().0.as_slice());
    }
    #[test]fn finite_root_and_axial_depth(){
        let c=cam();let s=sphere(3,0,0,10,2);
        assert_eq!(intersect_sphere(c,36,25,s).unwrap().axial_depth,8.0);
        let inside=sphere(3,0,0,-1,2);assert_eq!(intersect_sphere(c,36,25,inside).unwrap().axial_depth,1.0);
        assert!(intersect_sphere(c,36,25,sphere(3,0,0,-10,2)).is_none());
    }
}
