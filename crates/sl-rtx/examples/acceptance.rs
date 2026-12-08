use sl_rtx::{Camera,Edit,Frame,Primitive,ResidentView,Scene,Sphere,Triangle,Work,dense};
use std::time::{Duration,Instant};

fn report(label:&str,c:Camera,s:&Scene,f:&Frame,v:&ResidentView,w:Work,elapsed:Duration){
    let start=Instant::now();
    let (reference,dw)=dense(c,s).expect("dense");
    let dense_elapsed=start.elapsed();
    assert_eq!(f.pixels(),reference.as_slice());
    assert_eq!(v.pixels(),reference.as_slice());
    let patched:usize=f.delta().patches.iter().map(|r|(r.x1-r.x0)*(r.y1-r.y0)).sum();
    println!("{label}: sparse+view_us={} dense_us={} primitive_tests={}/{} support_tests={} scene_records={} nodes={} writes={} patch_pixels={} transported={} reused={} reacquired={}",
        elapsed.as_micros(),dense_elapsed.as_micros(),w.ray_tests,dw.ray_tests,w.support_tests,
        w.scene_records,w.nodes,w.pixel_writes,patched,w.transported_pixels,w.winner_reuses,w.winner_reacquisitions);
    println!("  index_tests={} indexed_tiles={} index_fallbacks={} coarse_tests={} coarse_tiles={} coarse_pixels={}",w.index_tests,w.indexed_tiles,w.index_fallbacks,w.coarse_tests,w.coarse_tiles,w.coarse_pixels);
}
fn main(){
    let mut c=Camera{origin:[0;3],focal:320,cx:160,cy:100,width:320,height:200};
    let mut ps=Vec::new();
    for y in 0..6{for x in 0..8{
        let id=(y*8+x+1) as u32;
        ps.push(Primitive::Sphere(Sphere{id,center:[(x-4)*14,(y-3)*14,170],radius:5,rgb:[id as u8,100,40]}));
    }}
    let mut front=Triangle{id:100,vertices:[[-4,-4,60],[4,-4,60],[0,4,60]],rgb:[220,100,40]};
    ps.push(Primitive::Triangle(front));
    let mut scene=Scene::mixed(ps.iter().copied()).unwrap();
    let start=Instant::now();
    let (mut frame,w)=Frame::new(c,scene.clone()).unwrap();
    let mut view=ResidentView::checkpoint(&frame).unwrap();
    report("initial",c,&scene,&frame,&view,w,start.elapsed());
    let start=Instant::now();let w=frame.edit(&[]).unwrap();view.apply(&frame).unwrap();
    report("static",c,&scene,&frame,&view,w,start.elapsed());
    for label in ["move","recolour","delete"]{
        let edit=match label{
            "move"=>{for p in &mut front.vertices{p[0]+=2;}Edit::Upsert(Primitive::Triangle(front))}
            "recolour"=>{front.rgb=[100,220,40];Edit::Upsert(Primitive::Triangle(front))}
            _=>Edit::Remove(front.id),
        };
        match edit{
            Edit::Upsert(p)=>{let n=ps.iter().position(|x|x.id()==p.id()).unwrap();ps[n]=p;}
            Edit::Remove(id)=>{ps.retain(|p|p.id()!=id);}
        }
        scene=Scene::mixed(ps.iter().copied()).unwrap();
        let start=Instant::now();let w=frame.edit(&[edit]).unwrap();view.apply(&frame).unwrap();
        report(label,c,&scene,&frame,&view,w,start.elapsed());
    }
    c.cx+=3;c.cy-=2;
    let start=Instant::now();let w=frame.update(c,scene.clone()).unwrap();view.apply(&frame).unwrap();
    report("principal_shift",c,&scene,&frame,&view,w,start.elapsed());
    c.origin[0]+=1;
    let start=Instant::now();let w=frame.update(c,scene.clone()).unwrap();view.apply(&frame).unwrap();
    report("camera_translation",c,&scene,&frame,&view,w,start.elapsed());
    println!("Matched finite primary output only; no physical GPU or global illumination claim.");
}
