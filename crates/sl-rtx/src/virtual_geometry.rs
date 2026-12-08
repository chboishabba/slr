//! Virtual rank-3 radix geometry. Shared grammar, implicit placements.
//! Closed axis-aligned solid cubes, camera outside root, RGB+axial depth
//! observer; fine leaf identity is not an output. No GPU or lighting claim.
use super::{Camera,Frame,Hit,Pixel,Rect,MAX};
use std::cmp::Ordering;
use std::collections::BTreeMap;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Node{Empty,Solid([u8;3]),Branch([u32;27])}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Bounds{pub lo:[i64;3],pub hi:[i64;3]}
impl Bounds{
    fn child(self,i:usize)->Self{
        let side=(self.hi[0]-self.lo[0])/3;
        let digits=[i%3,(i/3)%3,i/9];
        let lo=std::array::from_fn(|a|self.lo[a]+side*digits[a] as i64);
        Self{lo,hi:lo.map(|x|x+side)}
    }
    fn contains(self,p:[i64;3])->bool{(0..3).all(|a|self.lo[a]<=p[a]&&p[a]<=self.hi[a])}
}
#[derive(Clone,Copy,Debug)]
struct Rat{n:i128,d:i128}
impl Rat{
    fn new(n:i128,d:i128)->Self{if d<0{Self{n:-n,d:-d}}else{Self{n,d}}}
    fn cmp(self,b:Self)->Ordering{(self.n*b.d).cmp(&(b.n*self.d))}
    fn min(self,b:Self)->Self{if self.cmp(b).is_gt(){b}else{self}}
    fn max(self,b:Self)->Self{if self.cmp(b).is_lt(){b}else{self}}
    fn depth(self,c:Camera)->f64{
        // Convert the same rational to the same rounded axial output even
        // when subdivision represents it with different denominators.
        let mut a=self.n*c.focal as i128;let mut b=self.d;
        let (mut x,mut y)=(a.abs(),b);
        while y!=0{let z=x%y;x=y;y=z;}
        a/=x;b/=x;a as f64/b as f64
    }
}
#[derive(Clone,Copy,Debug)]
struct VHit{t:Rat,rgb:[u8;3]}
fn nearer(a:Option<VHit>,b:Option<VHit>)->Option<VHit>{
    match (a,b){(None,b)=>b,(a,None)=>a,(Some(a),Some(b))=>Some(if b.t.cmp(a.t).is_lt(){b}else{a})}
}
fn entry(c:Camera,x:usize,y:usize,b:Bounds)->Option<Rat>{
    let d=c.ray(x,y);let mut lo=Rat::new(0,1);let mut hi:Option<Rat>=None;
    for a in 0..3{
        let l=(b.lo[a]-c.origin[a]) as i128;let h=(b.hi[a]-c.origin[a]) as i128;
        if d[a]==0{if l>0||h<0{return None;}continue;}
        let p=Rat::new(l,d[a]);let q=Rat::new(h,d[a]);
        lo=lo.max(p.min(q));let upper=p.max(q);hi=Some(hi.map_or(upper,|v|v.min(upper)));
    }
    if lo.n<=0||hi.map_or(true,|v|lo.cmp(v).is_gt()){None}else{Some(lo)}
}
fn support(c:Camera,r:Rect,b:Bounds)->bool{
    let l:[i128;3]=std::array::from_fn(|a|(b.lo[a]-c.origin[a]) as i128);
    let h:[i128;3]=std::array::from_fn(|a|(b.hi[a]-c.origin[a]) as i128);
    if h[2]<=0{return false;}if l[2]<=0{return true;}
    let f=c.focal as i128;
    let axis=|a:usize,u:i128,v:i128|f*h[a]>=(u*l[2]).min(u*h[2])&&f*l[a]<=(v*l[2]).max(v*h[2]);
    axis(0,r.x0 as i128-c.cx as i128,r.x1 as i128-1-c.cx as i128)
       &&axis(1,r.y0 as i128-c.cy as i128,r.y1 as i128-1-c.cy as i128)
}
// Every ray in the tile enters the same front face. No approximate proxy.
fn front_cover(c:Camera,r:Rect,b:Bounds)->Option<Rat>{
    let z=(b.lo[2]-c.origin[2]) as i128;if z<=0{return None;}
    let f=c.focal as i128;
    let axis=|a:usize,u:i128,v:i128|
        (b.lo[a]-c.origin[a]) as i128*f<=u*z&&v*z<=(b.hi[a]-c.origin[a]) as i128*f;
    if axis(0,r.x0 as i128-c.cx as i128,r.x1 as i128-1-c.cx as i128)
       &&axis(1,r.y0 as i128-c.cy as i128,r.y1 as i128-1-c.cy as i128){Some(Rat::new(z,f))}else{None}
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Meter{pub node_tests:u64,pub culled:u64,pub solid_accepts:u64,pub tile_accepts:u64,pub ray_queries:u64,pub unresolved_pixels:u64}
struct Budget{left:u64,m:Meter}
impl Budget{fn pay(&mut self)->bool{if self.left==0{return false;}self.left-=1;self.m.node_tests+=1;true}}
#[derive(Clone,Debug)]
pub struct Geometry{nodes:Vec<Node>,occupied:Vec<u32>,palettes:Vec<Option<Palette>>,root:u32,bounds:Bounds,depth:u8,id:u32}
#[derive(Clone,Copy,Debug)]
struct Palette{lo:[u8;3],hi:[u8;3]}
impl Palette{
    fn point(rgb:[u8;3])->Self{Self{lo:rgb,hi:rgb}}
    fn union(self,b:Self)->Self{Self{lo:std::array::from_fn(|i|self.lo[i].min(b.lo[i])),
        hi:std::array::from_fn(|i|self.hi[i].max(b.hi[i]))}}
    fn sample(self)->([u8;3],u8){
        let rgb=std::array::from_fn(|i|((self.lo[i] as u16+self.hi[i] as u16)/2) as u8);
        let error=(0..3).map(|i|self.hi[i]-rgb[i]).max().unwrap();
        (rgb,error)
    }
}
fn union_palette(a:Option<Palette>,b:Option<Palette>)->Option<Palette>{
    match(a,b){(None,b)=>b,(a,None)=>a,(Some(a),Some(b))=>Some(a.union(b))}
}
impl Geometry{
    /// Backward-only DAG. Canonicalize homogeneous empty or solid siblings.
    pub fn new(mut nodes:Vec<Node>,root:u32,bounds:Bounds,depth:u8,id:u32)->Result<Self,&'static str>{
        if nodes.is_empty()||nodes.len()>1_000_000||root as usize>=nodes.len()||depth>12{return Err("invalid grammar");}
        let side=bounds.hi[0].checked_sub(bounds.lo[0]).ok_or("bounds overflow")?;
        let scale=3i64.pow(depth as u32);
        if side<=0||side%scale!=0||(0..3).any(|a|!(-MAX..=MAX).contains(&bounds.lo[a])||
            !(-MAX..=MAX).contains(&bounds.hi[a])||bounds.hi[a].checked_sub(bounds.lo[a])!=Some(side)){return Err("invalid radix cube");}
        let mut heights=Vec::<u8>::with_capacity(nodes.len());
        for i in 0..nodes.len(){
            let h=match nodes[i]{
                Node::Empty|Node::Solid(_)=>0,
                Node::Branch(cs)=>{
                    if cs.iter().any(|&x|x as usize>=i){return Err("cyclic/forward grammar edge");}
                    let first=nodes[cs[0] as usize];
                    if !matches!(first,Node::Branch(_))&&cs.iter().all(|&x|nodes[x as usize]==first){nodes[i]=first;0}
                    else{cs.iter().map(|&x|heights[x as usize]).max().unwrap().checked_add(1).ok_or("grammar height")?}
                }
            };heights.push(h);
        }
        if heights[root as usize]>depth{return Err("placement depth insufficient");}
        // Exact packed support over the 27 ternary child slots; no assumption
        // that a nonempty child is visible or a SWAR codec proves visibility.
        let occupied=nodes.iter().map(|n|match n{
            Node::Branch(cs)=>cs.iter().enumerate().fold(0u32,|m,(i,&id)|
                if nodes[id as usize]==Node::Empty{m}else{m|(1u32<<i)}),
            _=>0,
        }).collect();
        let mut palettes:Vec<Option<Palette>>=Vec::with_capacity(nodes.len());
        for n in &nodes{
            palettes.push(match n{
                Node::Empty=>None,Node::Solid(rgb)=>Some(Palette::point(*rgb)),
                Node::Branch(cs)=>cs.iter().fold(None,|p,&id|union_palette(p,palettes[id as usize])),
            });
        }
        Ok(Self{nodes,occupied,palettes,root,bounds,depth,id})
    }
    pub fn menger(bounds:Bounds,depth:u8,id:u32,rgb:[u8;3])->Result<Self,&'static str>{
        if depth>12{return Err("depth");}
        let mut nodes=vec![Node::Empty,Node::Solid(rgb)];
        for d in 0..depth{
            let child=d as u32+1;
            nodes.push(Node::Branch(std::array::from_fn(|i|
                if [i%3,(i/3)%3,i/9].iter().filter(|&&v|v==1).count()>=2{0}else{child})));
        }
        Self::new(nodes,depth as u32+1,bounds,depth,id)
    }
    pub fn node_count(&self)->usize{self.nodes.len()}
    pub fn depth(&self)->u8{self.depth}
    fn tile(&self,c:Camera,r:Rect,n:u32,b:Bounds,w:&mut Budget)->Option<Option<VHit>>{
        if !w.pay(){return None;}
        let node=self.nodes[n as usize];
        if node==Node::Empty||!support(c,r,b){w.m.culled+=1;return Some(None);}
        match node{
            Node::Empty=>Some(None),
            Node::Solid(rgb)=>front_cover(c,r,b).map(|t|{w.m.solid_accepts+=1;Some(VHit{t,rgb})}),
            Node::Branch(cs)=>{
                let mut best=None;
                let mut mask=self.occupied[n as usize];
                while mask!=0{let i=mask.trailing_zeros() as usize;mask&=mask-1;
                    best=nearer(best,self.tile(c,r,cs[i],b.child(i),w)?);}
                Some(best)
            }
        }
    }
    // Depth-first increasing radix address; later prefix loses equal-depth tie.
    // Suspended terminal rays retain the actual pending prefixes and winner.
    fn ray_resume(&self,c:Camera,x:usize,y:usize,task:&mut RayTask,w:&mut Budget)->bool{
        while !task.stack.is_empty(){
            if !w.pay(){return false;}
            let (n,b)=task.stack.pop().expect("pending prefix");
            let node=self.nodes[n as usize];
            if node==Node::Empty{w.m.culled+=1;continue;}
            let Some(t)=entry(c,x,y,b)else{w.m.culled+=1;continue;};
            if task.best.is_some_and(|v|!t.cmp(v.t).is_lt()){w.m.culled+=1;continue;}
            match node{
                Node::Empty=>{},
                Node::Solid(rgb)=>{task.best=Some(VHit{t,rgb});w.m.solid_accepts+=1;},
                Node::Branch(cs)=>{
                    let mut mask=self.occupied[n as usize];
                    // Push in reverse, pop in ascending address order.
                    while mask!=0{let i=(31-mask.leading_zeros()) as usize;mask&=!(1u32<<i);
                        task.stack.push((cs[i],b.child(i)));}
                }
            }
        }true
    }
    fn pixel(&self,c:Camera,v:Option<VHit>)->Pixel{v.map(|h|Hit{id:self.id,axial_depth:h.t.depth(c),rgb:h.rgb})}
    fn region(&self,c:Camera,r:Rect,w:&mut Budget,out:&mut Vec<Patch>,pending:&mut BTreeMap<(usize,usize),RayTask>){
        if w.left==0{out.push(Patch{rect:r,sample:Sample::Unresolved});return;}
        if r.x1-r.x0==1&&r.y1-r.y0==1{
            w.m.ray_queries+=1;
            let key=(r.x0,r.y0);
            let task=pending.entry(key).or_insert_with(||RayTask{stack:vec![(self.root,self.bounds)],best:None});
            let sample=if self.ray_resume(c,r.x0,r.y0,task,w){
                let best=pending.remove(&key).expect("completed ray").best;
                Sample::Known(self.pixel(c,best))
            }else{Sample::Unresolved};
            out.push(Patch{rect:r,sample});return;
        }
        if let Some(v)=self.tile(c,r,self.root,self.bounds,w){
            w.m.tile_accepts+=1;out.push(Patch{rect:r,sample:Sample::Known(self.pixel(c,v))});return;
        }
        for child in r.children(){self.region(c,child,w,out,pending);}
    }
    // A conservative envelope for the RGB-only observer. Every possible
    // winning colour is in the union of supported child palettes; include
    // background unless an actual solid covers the entire tile.
    // If the budget cuts the scan, return the full root palette + background.
    fn colour_envelope(&self,c:Camera,r:Rect,bg:[u8;3],w:&mut Budget)->Option<Palette>{
        if !w.pay(){return None;}
        let background=Palette::point(bg);let n=self.root as usize;
        if !support(c,r,self.bounds){w.m.culled+=1;return Some(background);}
        let whole=union_palette(self.palettes[n],Some(background)).unwrap();
        match self.nodes[n]{
            Node::Empty=>Some(background),
            Node::Solid(rgb)=>if front_cover(c,r,self.bounds).is_some(){
                Some(Palette::point(rgb))
            }else{Some(whole)},
            Node::Branch(cs)=>{
                let mut palette=None;let mut covered=false;let mut mask=self.occupied[n];
                while mask!=0{
                    if !w.pay(){return Some(whole);}
                    let i=mask.trailing_zeros() as usize;mask&=mask-1;
                    let b=self.bounds.child(i);let child=cs[i] as usize;
                    if !support(c,r,b){w.m.culled+=1;continue;}
                    palette=union_palette(palette,self.palettes[child]);
                    if matches!(self.nodes[child],Node::Solid(_))&&front_cover(c,r,b).is_some(){covered=true;}
                }
                if !covered{palette=union_palette(palette,Some(background));}
                Some(palette.unwrap_or(background))
            }
        }
    }
    fn colour_region(&self,c:Camera,r:Rect,bg:[u8;3],epsilon:u8,w:&mut Budget,
        out:&mut Vec<ColourPatch>,pending:&mut BTreeMap<(usize,usize),RayTask>){
        if w.left==0{out.push(ColourPatch{rect:r,sample:ColourSample::Unresolved});return;}
        if r.x1-r.x0==1&&r.y1-r.y0==1{
            w.m.ray_queries+=1;let key=(r.x0,r.y0);
            let task=pending.entry(key).or_insert_with(||RayTask{stack:vec![(self.root,self.bounds)],best:None});
            let sample=if self.ray_resume(c,r.x0,r.y0,task,w){
                let best=pending.remove(&key).expect("completed ray").best;
                ColourSample::Admitted{rgb:best.map_or(bg,|v|v.rgb),max_error:0}
            }else{ColourSample::Unresolved};
            out.push(ColourPatch{rect:r,sample});return;
        }
        if let Some(p)=self.colour_envelope(c,r,bg,w){
            let (rgb,max_error)=p.sample();
            if max_error<=epsilon{w.m.tile_accepts+=1;out.push(ColourPatch{rect:r,sample:ColourSample::Admitted{rgb,max_error}});return;}
        }
        for child in r.children(){self.colour_region(c,child,bg,epsilon,w,out,pending);}
    }
    /// RGB-only observer: L-infinity error per channel in the declared
    /// constant-colour scene with fixed background. No depth/identity claim,
    /// no compositing into an exact visibility buffer.
    pub fn colour_frontier(&self,camera:Camera,background:[u8;3],epsilon:u8)->Result<ColourFrontier<'_>,&'static str>{
        if !camera.valid()||self.bounds.contains(camera.origin){return Err("invalid or inside camera");}
        Ok(ColourFrontier{g:self,camera,background,epsilon,patches:vec![ColourPatch{
            rect:Rect::full(camera),sample:ColourSample::Unresolved}],pending:BTreeMap::new()})
    }
    pub fn frontier(&self,camera:Camera)->Result<Frontier<'_>,&'static str>{
        if !camera.valid()||self.bounds.contains(camera.origin){return Err("invalid or inside camera");}
        Ok(Frontier{g:self,camera,patches:vec![Patch{rect:Rect::full(camera),sample:Sample::Unresolved}],pending:BTreeMap::new()})
    }
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub enum Sample{Known(Pixel),Unresolved}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Patch{pub rect:Rect,pub sample:Sample}
struct RayTask{stack:Vec<(u32,Bounds)>,best:Option<VHit>}
pub struct Frontier<'a>{g:&'a Geometry,camera:Camera,patches:Vec<Patch>,pending:BTreeMap<(usize,usize),RayTask>}
impl Frontier<'_>{
    pub fn patches(&self)->&[Patch]{&self.patches}
    /// Known patches retained; terminal ray stacks resume without restarting.
    /// Budget is node tests, not wall-time or physical memory.
    pub fn refine(&mut self,budget:u64)->Meter{
        let mut w=Budget{left:budget,m:Meter::default()};let mut next=Vec::new();
        for p in self.patches.drain(..){
            if p.sample==Sample::Unresolved&&w.left>0{self.g.region(self.camera,p.rect,&mut w,&mut next,&mut self.pending);}
            else{next.push(p);}
        }
        w.m.unresolved_pixels=next.iter().filter(|p|p.sample==Sample::Unresolved)
            .map(|p|((p.rect.x1-p.rect.x0)*(p.rect.y1-p.rect.y0)) as u64).sum();
        self.patches=next;w.m
    }
    /// Explicit dense presentation with optional existing triangle/sphere frame.
    /// Root ID reserved and distinct; unknown is never converted to miss.
    pub fn composite(&self,base:Option<&Frame>)->Result<Vec<Sample>,&'static str>{
        if let Some(f)=base{if f.camera!=self.camera||f.scene.get(self.g.id).is_some(){return Err("camera or root ID mismatch");}}
        let mut out=vec![Sample::Unresolved;self.camera.width*self.camera.height];
        for p in &self.patches{for y in p.rect.y0..p.rect.y1{for x in p.rect.x0..p.rect.x1{
            let i=y*self.camera.width+x;
            out[i]=match p.sample{
                Sample::Unresolved=>Sample::Unresolved,
                Sample::Known(v)=>{
                    let b=base.and_then(|f|f.pixels()[i]);
                    Sample::Known(match(v,b){(None,b)=>b,(v,None)=>v,(Some(a),Some(b))=>Some(
                        if a.axial_depth<b.axial_depth||(a.axial_depth==b.axial_depth&&a.id<b.id){a}else{b})})
                }
            };
        }}}
        Ok(out)
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum ColourSample{Admitted{rgb:[u8;3],max_error:u8},Unresolved}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct ColourPatch{pub rect:Rect,pub sample:ColourSample}
pub struct ColourFrontier<'a>{g:&'a Geometry,camera:Camera,background:[u8;3],epsilon:u8,
    patches:Vec<ColourPatch>,pending:BTreeMap<(usize,usize),RayTask>}
impl ColourFrontier<'_>{
    pub fn patches(&self)->&[ColourPatch]{&self.patches}
    pub fn refine(&mut self,budget:u64)->Meter{
        let mut w=Budget{left:budget,m:Meter::default()};let mut next=Vec::new();
        for p in self.patches.drain(..){
            if p.sample==ColourSample::Unresolved&&w.left>0{
                self.g.colour_region(self.camera,p.rect,self.background,self.epsilon,&mut w,&mut next,&mut self.pending);
            }else{next.push(p);}
        }
        w.m.unresolved_pixels=next.iter().filter(|p|p.sample==ColourSample::Unresolved)
            .map(|p|((p.rect.x1-p.rect.x0)*(p.rect.y1-p.rect.y0)) as u64).sum();
        self.patches=next;w.m
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn camera()->Camera{Camera{origin:[0,0,0],focal:45,cx:20,cy:17,width:41,height:35}}
    fn bounds()->Bounds{Bounds{lo:[-27,-27,54],hi:[27,27,108]}}
    fn expand(g:&Geometry,n:u32,b:Bounds,out:&mut Vec<(Bounds,[u8;3])>){
        match g.nodes[n as usize]{Node::Empty=>{},Node::Solid(rgb)=>out.push((b,rgb)),
            Node::Branch(cs)=>for(i,c)in cs.into_iter().enumerate(){expand(g,c,b.child(i),out);}}
    }
    #[test]fn coarse_solid_exact_without_ray_queries(){
        let c=camera();let g=Geometry::new(vec![Node::Solid([1,2,3])],0,Bounds{lo:[-54,-54,54],hi:[54,54,162]},3,99).unwrap();
        let mut f=g.frontier(c).unwrap();let m=f.refine(1);
        assert_eq!((m.node_tests,m.ray_queries,m.unresolved_pixels),(1,0,0));assert_eq!(f.patches().len(),1);
        assert!(f.composite(None).unwrap().iter().all(|v|*v==Sample::Known(Some(Hit{id:99,axial_depth:54.,rgb:[1,2,3]}))));
    }
    #[test]fn compact_menger_vs_expanded_and_budget_refusal(){
        let c=camera();let g=Geometry::menger(bounds(),3,99,[2,3,4]).unwrap();assert_eq!(g.node_count(),5);
        let mut leaves=Vec::new();expand(&g,g.root,g.bounds,&mut leaves);assert_eq!(leaves.len(),8000);
        let mut f=g.frontier(c).unwrap();assert!(f.refine(1).unresolved_pixels>0);
        let known=f.patches().iter().filter(|p|p.sample!=Sample::Unresolved).copied().collect::<Vec<_>>();
        assert_eq!(f.refine(30_000_000).unresolved_pixels,0);for p in known{assert!(f.patches().contains(&p));}
        let out=f.composite(None).unwrap();
        for y in 0..c.height{for x in 0..c.width{
            let best=leaves.iter().fold(None,|acc,(b,rgb)|nearer(acc,entry(c,x,y,*b).map(|t|VHit{t,rgb:*rgb})));
            assert_eq!(out[y*c.width+x],Sample::Known(g.pixel(c,best)));
        }}
        assert_eq!(f.refine(100).node_tests,0);
    }
    #[test]fn one_node_budget_resumes_instead_of_restarting(){
        let mut c=camera();c.width=1;c.height=1;c.cx=0;c.cy=0;
        let g=Geometry::menger(bounds(),2,99,[2,3,4]).unwrap();
        let mut f=g.frontier(c).unwrap();let mut total=0;
        for _ in 0..10_000{let m=f.refine(1);total+=m.node_tests;
            if m.unresolved_pixels==0{break;}}
        let mut dense_budget=g.frontier(c).unwrap();let m=dense_budget.refine(10_000);
        assert_eq!(m.unresolved_pixels,0);assert_eq!(total,m.node_tests);
        assert_eq!(f.patches(),dense_budget.patches());
    }
    #[test]fn colour_only_coarse_admission_has_pointwise_bound(){
        let c=camera();let bg=[90,100,110];let g=Geometry::menger(bounds(),3,99,[100,110,120]).unwrap();
        let mut f=g.colour_frontier(c,bg,5).unwrap();let m=f.refine(1);
        assert_eq!(m.unresolved_pixels,0);assert_eq!(m.ray_queries,0);assert_eq!(f.patches().len(),1);
        let mut exact=g.frontier(c).unwrap();assert_eq!(exact.refine(30_000_000).unresolved_pixels,0);
        let out=exact.composite(None).unwrap();
        for p in f.patches(){
            let ColourSample::Admitted{rgb,max_error}=p.sample else{panic!("unresolved");};
            for y in p.rect.y0..p.rect.y1{for x in p.rect.x0..p.rect.x1{
                let Sample::Known(hit)=out[y*c.width+x] else{panic!("reference unresolved");};
                let truth=hit.map_or(bg,|v|v.rgb);
                assert!((0..3).all(|i|rgb[i].abs_diff(truth[i])<=max_error));
            }}
        }
        let mut zero=g.colour_frontier(c,bg,0).unwrap();assert_eq!(zero.refine(30_000_000).unresolved_pixels,0);
        for p in zero.patches(){
            let ColourSample::Admitted{rgb,max_error}=p.sample else{panic!("unresolved");};assert_eq!(max_error,0);
            for y in p.rect.y0..p.rect.y1{for x in p.rect.x0..p.rect.x1{
                let Sample::Known(hit)=out[y*c.width+x] else{panic!("reference unresolved");};
                assert_eq!(rgb,hit.map_or(bg,|v|v.rgb));
            }}
        }
    }
    #[test]fn grammar_refuses_cycles_and_inside_camera(){
        assert!(Geometry::new(vec![Node::Branch([0;27])],0,bounds(),3,1).is_err());
        let g=Geometry::menger(bounds(),3,99,[2,3,4]).unwrap();let mut c=camera();c.origin=[0,0,60];assert!(g.frontier(c).is_err());
    }
}
