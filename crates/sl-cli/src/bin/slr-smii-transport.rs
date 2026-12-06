//! Native bidirectional SMII diagnostic. JSON ingress/egress only; all
//! geometric calculations are owned by sensiblaw-core.
use sensiblaw_core::smii_material_transport::{distance, Face, Side, Surface, Vec3};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::io::{self, Read};

#[derive(Deserialize)]
struct Mesh {
    artifact_sha256: String,
    vertices: Vec<Vec3>,
    faces: Vec<Face>,
    #[serde(default)]
    seam_edges: Vec<[usize; 2]>,
    seam_report_sha256: Option<String>,
}
#[derive(Deserialize)]
struct Input { a: Mesh, b: Mesh, max_pair_checks: usize }

fn direction(source: &Mesh, target: &Mesh, surface: &Surface, budget: usize) -> Result<Value,String> {
    let points=surface.acquire(&source.vertices,budget).map_err(|e|format!("{e:?}"))?;
    let mut mean=0.0;
    let mut max=0.0_f64;
    let mut reopen_max=0.0_f64;
    let mut nn_mean=0.0;
    let mut nn_max=0.0_f64;
    let mut nn_ids=Vec::with_capacity(points.len());
    let mut anchors=Vec::with_capacity(points.len());
    for (i,(p,d)) in points.iter().enumerate() {
        mean+=*d; max=max.max(*d);
        let original=source.vertices[i];
        let reopened=surface.reopen(*p).map_err(|e|format!("{e:?}"))?;
        reopen_max=reopen_max.max(distance(original,reopened).map_err(|e|format!("{e:?}"))?);
        let mut best=(usize::MAX,f64::INFINITY);
        for (j,v) in target.vertices.iter().enumerate() {
            let d=distance(original,*v).map_err(|e|format!("{e:?}"))?;
            if d<best.1 { best=(j,d); }
        }
        nn_ids.push(best.0); nn_mean+=best.1; nn_max=nn_max.max(best.1);
        let anchor=surface.anchor(*p).map_err(|e|format!("{e:?}"))?;
        anchors.push(json!({"sample":p.sample,"face":p.face,"weights":p.weights,
            "side":match p.side { Side::Direct=>"direct", Side::Reflected=>"reflected" },
            "local_residual":p.local_residual,"anchor":anchor,"distance":d}));
    }
    let unique=nn_ids.iter().copied().collect::<HashSet<_>>().len();
    let target_edges:HashSet<_>=target.faces.iter().flat_map(|f|[(f[0],f[1]),(f[1],f[2]),(f[2],f[0])])
        .map(|(a,b)|(a.min(b),a.max(b))).collect();
    let source_edges:HashSet<_>=source.faces.iter().flat_map(|f|[(f[0],f[1]),(f[1],f[2]),(f[2],f[0])])
        .map(|(a,b)|(a.min(b),a.max(b))).collect();
    let mut native_edges=0;
    let mut retained=HashSet::new();
    let mut same_face=0;
    let mut seams=Vec::new();
    for &[a,b] in &source.seam_edges {
        if a==b || a>=points.len() || b>=points.len() || !source_edges.contains(&(a.min(b),a.max(b))) {
            return Err("invalid source seam edge".into());
        }
        native_edges+=1;
        let (u,v)=(nn_ids[a],nn_ids[b]);
        if target_edges.contains(&(u.min(v),u.max(v))) { retained.insert((u.min(v),u.max(v))); }
        let contained=surface.same_face_segment(points[a].0,points[b].0).map_err(|e|format!("{e:?}"))?;
        if contained {same_face+=1;}
        seams.push(json!({"source_edge":[a,b],"same_face_anchor_segment":contained,
            "requires_surface_path":!contained}));
    }
    if ![mean,max,reopen_max,nn_mean,nn_max].iter().all(|x|x.is_finite()) {
        return Err("nonfinite aggregate".into());
    }
    Ok(json!({"source_sha256":source.artifact_sha256,"target_sha256":target.artifact_sha256,
        "source_seam_report_sha256":source.seam_report_sha256,
        "sample_count":points.len(),"mean_surface_distance":mean/points.len() as f64,
        "max_surface_distance":max,"max_same_frame_reopen_error":reopen_max,
        "nearest_vertex_mean_distance":nn_mean/points.len() as f64,
        "nearest_vertex_max_distance":nn_max,"nearest_vertex_unique":unique,
        "nearest_vertex_collision_ratio":1.0-unique as f64/points.len() as f64,
        "native_seam_edge_count":native_edges,"nn_retained_unique_mesh_edges":retained.len(),
        "same_face_anchor_segments":same_face,"unresolved_surface_paths":native_edges-same_face,
        "addresses":anchors,"seam_diagnostics":seams}))
}
fn run() -> Result<(),String> {
    const MAX_BYTES:u64=256*1024*1024;
    const MAX_PAIRS:usize=250_000_000;
    let mut bytes=Vec::new();
    io::stdin().lock().take(MAX_BYTES+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
    if bytes.len() as u64>MAX_BYTES { return Err("input too large".into()); }
    let input:Input=serde_json::from_slice(&bytes).map_err(|e|e.to_string())?;
    for m in [&input.a,&input.b] {
        if m.artifact_sha256.len()!=64 || !m.artifact_sha256.bytes().all(|b|b.is_ascii_hexdigit()) {
            return Err("invalid artifact hash".into());
        }
    }
    let a=&input.a; let b=&input.b;
    let ab=a.vertices.len().checked_mul(b.faces.len()).ok_or("pair budget overflow")?;
    let ba=b.vertices.len().checked_mul(a.faces.len()).ok_or("pair budget overflow")?;
    let nn=a.vertices.len().checked_mul(b.vertices.len()).and_then(|x|x.checked_mul(2)).ok_or("pair budget overflow")?;
    let total=ab.checked_add(ba).and_then(|x|x.checked_add(nn)).ok_or("pair budget overflow")?;
    if total>input.max_pair_checks.min(MAX_PAIRS) {return Err(format!("pair budget exceeded: {total}"));}
    let sa=Surface::new(&a.vertices,&a.faces).map_err(|e|format!("A: {e:?}"))?;
    let sb=Surface::new(&b.vertices,&b.faces).map_err(|e|format!("B: {e:?}"))?;
    let output=json!({"schema":"slr.smii.material_transport_diagnostic.v1",
        "promotion":0,"claim":"same-frame address reopening; not anatomical correspondence",
        "input_sha256":format!("{:x}",Sha256::digest(&bytes)),
        "pair_checks":total,"a_to_b":direction(a,b,&sb,ab)?,"b_to_a":direction(b,a,&sa,ba)?});
    serde_json::to_writer(io::stdout().lock(),&output).map_err(|e|e.to_string())
}
fn main() {
    if let Err(e)=run() {eprintln!("{e}"); std::process::exit(1);}
}
