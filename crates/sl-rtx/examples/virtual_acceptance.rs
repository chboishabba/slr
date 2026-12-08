use sl_rtx::{Camera,Frame,Scene,Primitive,Triangle};
use sl_rtx::virtual_geometry::{Bounds,Geometry,Node,Sample,ColourSample};
use std::time::Instant;
fn main(){
    let c=Camera{origin:[0;3],focal:90,cx:40,cy:30,width:81,height:61};
    let b=Bounds{lo:[-54,-54,108],hi:[54,54,216]};
    let solid=Geometry::new(vec![Node::Solid([1,2,3])],0,Bounds{lo:[-108,-108,108],hi:[108,108,324]},3,100).unwrap();
    let mut f=solid.frontier(c).unwrap();let start=Instant::now();let m=f.refine(1);
    assert_eq!((m.unresolved_pixels,m.ray_queries),(0,0));
    println!("solid: nodes={} patches={} elapsed_us={}",m.node_tests,f.patches().len(),start.elapsed().as_micros());
    let g=Geometry::menger(b,3,101,[100,110,120]).unwrap();
    let mut f=g.frontier(c).unwrap();let start=Instant::now();let mut total=0u64;let mut done=false;
    for _ in 0..4096{let m=f.refine(4096);total+=m.node_tests;if m.unresolved_pixels==0{done=true;break;}}
    assert!(done,"finite example budget exhausted");
    let acquisition=start.elapsed();
    let start=Instant::now();let reference=f.composite(None).unwrap();let present=start.elapsed();
    assert!(reference.iter().all(|p|matches!(p,Sample::Known(_))));
    println!("menger depth={} grammar={} implicit_cubes={} visits={} patches={} acquisition_us={} presentation_us={}",
        g.depth(),g.node_count(),20u64.pow(g.depth() as u32),total,f.patches().len(),acquisition.as_micros(),present.as_micros());
    let bg=[90,100,110];
    let mut colour=g.colour_frontier(c,bg,5).unwrap();
    let m=colour.refine(1);assert_eq!(m.unresolved_pixels,0);
    for p in colour.patches(){
        let ColourSample::Admitted{rgb,max_error}=p.sample else{panic!("unresolved");};
        for y in p.rect.y0..p.rect.y1{for x in p.rect.x0..p.rect.x1{
            let Sample::Known(v)=reference[y*c.width+x] else{panic!("reference");};
            let v=v.map_or(bg,|h|h.rgb);assert!((0..3).all(|i|rgb[i].abs_diff(v[i])<=max_error));
        }}
    }
    println!("bounded_rgb: nodes={} patches={} epsilon=5",m.node_tests,colour.patches().len());
    let scene=Scene::mixed([Primitive::Triangle(Triangle{id:1,vertices:[[-500,-500,90],[500,-500,90],[0,500,90]],rgb:[50,60,70]})]).unwrap();
    let (frame,w)=Frame::new(c,scene).unwrap();let mix=f.composite(Some(&frame)).unwrap();
    assert!(mix.iter().all(|p|matches!(p,Sample::Known(Some(h)) if h.id==1)));
    println!("triangle_coarse_pixels={} triangle_ray_tests={} index_tests={}",w.coarse_pixels,w.ray_tests,w.index_tests);
    println!("Finite constant-colour CPU observation; not physical lighting or GPU acceptance.");
}
