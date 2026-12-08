//! Bounded bidirectional conservative incidence for fixed nonperiodic tiles.
//! The index is an optimization, never the source of visibility truth.
use super::{Camera,Primitive,Rect,Scene,Work,TILE,support};
use std::collections::{BTreeMap,BTreeSet};
const MAX_LINKS:usize=1_000_000;
pub(super) struct Index{
    cols:usize,rows:usize,by_tile:BTreeMap<usize,BTreeSet<u32>>,
    by_primitive:BTreeMap<u32,Vec<usize>>,links:usize,
}
impl Index{
    pub(super) fn links(&self)->usize{self.links}
    pub(super) fn rect(&self,c:Camera,t:usize)->Rect{
        let x=(t%self.cols)*TILE;let y=(t/self.cols)*TILE;
        Rect{x0:x,x1:(x+TILE).min(c.width),y0:y,y1:(y+TILE).min(c.height)}
    }
    // Recursively exclude projected groups of tiles; no full tile scan
    // for a localized primitive. Exact support monotone under subrectangles.
    fn cover(&self,c:Camera,p:Primitive,r:Rect,out:&mut Vec<usize>,limit:usize,w:&mut Work)->Option<()>{
        w.index_tests+=1;
        let pixels=Rect{x0:r.x0*TILE,x1:(r.x1*TILE).min(c.width),
                        y0:r.y0*TILE,y1:(r.y1*TILE).min(c.height)};
        if !support(c,pixels,p){return Some(());}
        if r.x1-r.x0==1&&r.y1-r.y0==1{
            if out.len()==limit{return None;}
            out.push(r.y0*self.cols+r.x0);
        }else{for child in r.children(){self.cover(c,p,child,out,limit,w)?;}}
        Some(())
    }
    fn insert(&mut self,c:Camera,p:Primitive,w:&mut Work)->Option<Vec<usize>>{
        let mut ts=Vec::new();
        self.cover(c,p,Rect{x0:0,x1:self.cols,y0:0,y1:self.rows},&mut ts,MAX_LINKS-self.links,w)?;
        for &t in &ts{self.by_tile.entry(t).or_default().insert(p.id());}
        self.links+=ts.len();self.by_primitive.insert(p.id(),ts.clone());Some(ts)
    }
    fn remove(&mut self,id:u32)->Vec<usize>{
        let ts=self.by_primitive.remove(&id).unwrap_or_default();
        for &t in &ts{
            let empty={let set=self.by_tile.get_mut(&t).expect("reverse link");assert!(set.remove(&id));set.is_empty()};
            if empty{self.by_tile.remove(&t);}
        }
        self.links-=ts.len();ts
    }
    pub(super) fn build(c:Camera,s:&Scene,w:&mut Work)->Option<Self>{
        let mut index=Self{cols:c.width.div_ceil(TILE),rows:c.height.div_ceil(TILE),
            by_tile:BTreeMap::new(),by_primitive:BTreeMap::new(),links:0};
        for &p in s.0.values(){if index.insert(c,p,w).is_none(){w.index_fallbacks+=1;return None;}}
        Some(index)
    }
    /// On capacity refusal the caller discards this entire partially modified
    /// index and runs the original exact fallback. No incomplete index reused.
    pub(super) fn changed(&mut self,c:Camera,s:&Scene,ids:&BTreeSet<u32>,geometry:&BTreeSet<u32>,w:&mut Work)->Option<BTreeSet<usize>>{
        let mut dirty=BTreeSet::new();
        for &id in ids{
            if geometry.contains(&id){
                dirty.extend(self.remove(id));
                if let Some(p)=s.get(id){dirty.extend(self.insert(c,p,w)?);}
            }else{
                dirty.extend(self.by_primitive.get(&id).into_iter().flatten().copied());
            }
        }
        Some(dirty)
    }
    pub(super) fn candidates<'a>(&self,t:usize,s:&'a Scene)->Vec<&'a Primitive>{
        self.by_tile.get(&t).into_iter().flatten().map(|id|s.0.get(id).expect("live primitive")).collect()
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::{Sphere,Edit,Frame,dense};
    #[test]fn exact_incidence_under_local_edits(){
        let c=Camera{origin:[0;3],focal:80,cx:31,cy:25,width:63,height:51};
        let mut p=Sphere{id:1,center:[-10,0,40],radius:3,rgb:[3,4,5]};
        let mut ps=vec![p];
        for i in 2..70{ps.push(Sphere{id:i,center:[(i as i64-35)*7,30,100],radius:1,rgb:[1;3]});}
        let mut scene=Scene::new(ps.iter().copied()).unwrap();let(mut frame,_)=Frame::new(c,scene.clone()).unwrap();
        assert!(frame.indexed_links().is_some());
        for x in -10..=10{
            p.center[0]=x;ps[0]=p;scene=Scene::new(ps.iter().copied()).unwrap();
            let w=frame.edit(&[Edit::Upsert(Primitive::Sphere(p))]).unwrap();
            assert_eq!(w.index_fallbacks,0);assert_eq!(w.scene_records,1);
            assert_eq!(frame.pixels(),dense(c,&scene).unwrap().0.as_slice());
        }
        frame.edit(&[Edit::Remove(1)]).unwrap();scene=Scene::new(ps[1..].iter().copied()).unwrap();
        assert_eq!(frame.pixels(),dense(c,&scene).unwrap().0.as_slice());
    }
}
