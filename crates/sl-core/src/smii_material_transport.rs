//! Diagnostic material-coordinate acquisition. A nearest surface point is
//! not an anatomical correspondence or production authorization.
//! Proof owner: DASHI.Geometry.SeaMeInItMaterialFibreExact (9b97f223).
pub type Vec3 = [f64; 3];
pub type Face = [usize; 3];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side { Direct, Reflected }
#[derive(Clone, Copy, Debug)]
pub struct MaterialPoint {
    pub face: usize,
    pub weights: Vec3,
    pub local_residual: Vec3,
    pub sample: usize,
    pub side: Side,
}
impl MaterialPoint {
    /// Rechart under ordered triangle (a,b,c) -> (a,c,b).
    /// The normal reverses; both the anchor and lifted point are unchanged
    /// when evaluated on the reordered face. Side/sample identity survives.
    pub fn reverse_chart(self) -> Self {
        Self {
            face:self.face,
            weights:[self.weights[0],self.weights[2],self.weights[1]],
            local_residual:[self.local_residual[1],self.local_residual[0],-self.local_residual[2]],
            sample:self.sample,
            side:match self.side {Side::Direct=>Side::Reflected,Side::Reflected=>Side::Direct},
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error { NonFinite, InvalidFace, DegenerateFace, InvalidWeights, Empty, Budget, TopologyMismatch }
fn add(a: Vec3, b: Vec3) -> Vec3 { [a[0]+b[0],a[1]+b[1],a[2]+b[2]] }
fn sub(a: Vec3, b: Vec3) -> Vec3 { [a[0]-b[0],a[1]-b[1],a[2]-b[2]] }
fn mul(a: Vec3, s: f64) -> Vec3 { [a[0]*s,a[1]*s,a[2]*s] }
fn dot(a: Vec3,b: Vec3) -> f64 { a[0]*b[0]+a[1]*b[1]+a[2]*b[2] }
fn cross(a: Vec3,b: Vec3) -> Vec3 { [a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]] }
fn finite(a: Vec3) -> bool { a.iter().all(|v| v.is_finite()) }
fn checked(a: Vec3) -> Result<Vec3, Error> { if finite(a) { Ok(a) } else { Err(Error::NonFinite) } }
fn norm(a: Vec3) -> f64 { dot(a,a).sqrt() }
#[derive(Clone, Copy)]
struct Triangle { a: Vec3, b: Vec3, c: Vec3, e: Vec3, f: Vec3, n: Vec3, ee: f64, ef: f64, ff: f64, det: f64 }
impl Triangle {
    fn new(a: Vec3,b: Vec3,c: Vec3) -> Result<Self,Error> {
        checked(a)?; checked(b)?; checked(c)?;
        let e=sub(b,a); let f=sub(c,a); let cr=cross(e,f);
        let ee=dot(e,e); let ef=dot(e,f); let ff=dot(f,f); let det=dot(cr,cr);
        if ![ee,ef,ff,det].iter().all(|x| x.is_finite()) { return Err(Error::NonFinite); }
        if ee<=0.0 || ff<=0.0 || det<=1e-24*ee*ff { return Err(Error::DegenerateFace); }
        let n=checked(mul(cr,1.0/det.sqrt()))?;
        Ok(Self{a,b,c,e,f,n,ee,ef,ff,det})
    }
    fn coefficients(&self, p: Vec3) -> Result<Vec3,Error> {
        let u=dot(p,self.e); let v=dot(p,self.f);
        checked([(self.ff*u-self.ef*v)/self.det,(self.ee*v-self.ef*u)/self.det,dot(p,self.n)])
    }
    fn at(&self, w: Vec3) -> Vec3 {
        add(self.a,add(mul(self.e,w[1]),mul(self.f,w[2])))
    }
    fn closest(&self,p: Vec3) -> Result<(Vec3,f64),Error> {
        let q=self.coefficients(sub(p,self.a))?;
        let w=[1.0-q[0]-q[1],q[0],q[1]];
        if w.iter().all(|x| *x>=0.0) { return Ok((w,norm(sub(p,self.at(w))))); }
        let mut best=([0.0;3],f64::INFINITY);
        let vs=[self.a,self.b,self.c];
        for (i,j) in [(0,1),(1,2),(2,0)] {
            let d=sub(vs[j],vs[i]); let den=dot(d,d);
            if den<=0.0 || !den.is_finite() { return Err(Error::DegenerateFace); }
            let t=(dot(sub(p,vs[i]),d)/den).clamp(0.0,1.0);
            let mut w=[0.0;3]; w[i]=1.0-t; w[j]=t;
            let dist=norm(sub(p,self.at(w)));
            if dist<best.1 { best=(w,dist); }
        }
        if best.1.is_finite() { Ok(best) } else { Err(Error::NonFinite) }
    }
    fn encode(&self, p: Vec3, face: usize, w: Vec3, sample: usize, side: Side) -> Result<MaterialPoint,Error> {
        let local_residual=self.coefficients(sub(p,self.at(w)))?;
        Ok(MaterialPoint{face,weights:w,local_residual,sample,side})
    }
    fn reopen(&self,p: MaterialPoint) -> Result<Vec3,Error> {
        let w=p.weights;
        if !finite(w) || w.iter().any(|x| *x<0.0 || *x>1.0) || (w.iter().sum::<f64>()-1.0).abs()>1e-12 {
            return Err(Error::InvalidWeights);
        }
        checked(p.local_residual)?;
        checked(add(self.at(w),add(add(mul(self.e,p.local_residual[0]),mul(self.f,p.local_residual[1])),mul(self.n,p.local_residual[2]))))
    }
}
#[derive(Debug, Clone, Copy)]
pub struct ShapeSummary {
    pub area: f64,
    pub centroid: Vec3,
    pub covariance: [[f64;3];3],
    pub covariance_trace: f64,
    pub trace_ratio: f64,
    pub signed_volume: f64,
    pub non_two_incident_edges: usize,
    pub span: Vec3,
}
pub struct Surface { faces: Vec<Face>, triangles: Vec<Triangle> }
impl Surface {
    pub fn new(vertices: &[Vec3],faces: &[Face]) -> Result<Self,Error> {
        if vertices.is_empty() || faces.is_empty() { return Err(Error::Empty); }
        if vertices.iter().any(|v| !finite(*v)) { return Err(Error::NonFinite); }
        let mut triangles=Vec::with_capacity(faces.len());
        for &[a,b,c] in faces {
            let get=|i:usize| vertices.get(i).copied().ok_or(Error::InvalidFace);
            triangles.push(Triangle::new(get(a)?,get(b)?,get(c)?)?);
        }
        Ok(Self{faces:faces.to_vec(),triangles})
    }
    /// Triangle-area integrated shape, independent of vertex sampling density.
    /// Trace ratio is similarity invariant; a difference is a discriminator,
    /// never an anatomical classifier. Signed volume is an algebraic moment.
    pub fn shape(&self) -> Result<ShapeSummary,Error> {
        let origin=self.triangles.first().ok_or(Error::Empty)?.a;
        let mut area=0.0;
        let mut volume=0.0;
        let mut first=[0.0;3];
        let mut second=[[0.0;3];3];
        let mut lo=[f64::INFINITY;3];
        let mut hi=[f64::NEG_INFINITY;3];
        for t in &self.triangles {
            let [a,b,c]=[sub(t.a,origin),sub(t.b,origin),sub(t.c,origin)];
            let s=add(add(a,b),c);
            let w=0.5*t.det.sqrt();
            area+=w;
            volume+=dot(a,cross(b,c))/6.0;
            for i in 0..3 {
                first[i]+=w*s[i]/3.0;
                for v in [a,b,c] {
                    lo[i]=lo[i].min(v[i]); hi[i]=hi[i].max(v[i]);
                }
                for j in 0..3 {
                    second[i][j]+=w*(s[i]*s[j]+a[i]*a[j]+b[i]*b[j]+c[i]*c[j])/12.0;
                }
            }
        }
        if !area.is_finite() || area<=0.0 || !volume.is_finite() { return Err(Error::NonFinite); }
        let centre=checked(mul(first,1.0/area))?;
        let covariance: [[f64;3];3]=std::array::from_fn(|i|std::array::from_fn(|j|second[i][j]/area-centre[i]*centre[j]));
        let trace=(0..3).map(|i|covariance[i][i]).sum::<f64>();
        if !trace.is_finite() || trace<=0.0 { return Err(Error::NonFinite); }
        let trace_ratio=covariance.iter().flatten().map(|x| (x/trace).powi(2)).sum::<f64>();
        if !trace_ratio.is_finite() { return Err(Error::NonFinite); }
        let mut incidence=std::collections::BTreeMap::new();
        for &[a,b,c] in &self.faces {
            for (u,v) in [(a,b),(b,c),(c,a)] {
                *incidence.entry((u.min(v),u.max(v))).or_insert(0usize)+=1;
            }
        }
        Ok(ShapeSummary{area,centroid:checked(add(origin,centre))?,covariance,
            covariance_trace:trace,trace_ratio,signed_volume:volume,
            non_two_incident_edges:incidence.values().filter(|n| **n!=2).count(),
            span:checked(sub(hi,lo))?})
    }
    /// Explicit bounded exhaustive acquisition; ties retain lowest face index.
    /// No claim of anatomical or material alignment.
    pub fn acquire(&self, samples: &[Vec3], budget: usize) -> Result<Vec<(MaterialPoint,f64)>,Error> {
        if samples.is_empty() { return Err(Error::Empty); }
        if samples.len().checked_mul(self.triangles.len()).ok_or(Error::Budget)? > budget { return Err(Error::Budget); }
        let mut out=Vec::with_capacity(samples.len());
        for (id,&p) in samples.iter().enumerate() {
            checked(p)?;
            let mut best=None;
            let mut best_dist=f64::INFINITY;
            for (i,t) in self.triangles.iter().enumerate() {
                let (w,d)=t.closest(p)?;
                if d<best_dist { best_dist=d; best=Some((i,w)); }
            }
            let (i,w)=best.ok_or(Error::NonFinite)?;
            out.push((self.triangles[i].encode(p,i,w,id,Side::Direct)?,best_dist));
        }
        Ok(out)
    }
    /// Reconstruct in the same geometric frame; numerical error is measured
    /// independently from distance to the surface.
    pub fn reopen(&self,p: MaterialPoint) -> Result<Vec3,Error> {
        self.triangles.get(p.face).ok_or(Error::InvalidFace)?.reopen(p)
    }
    pub fn anchor(&self,p: MaterialPoint) -> Result<Vec3,Error> {
        let mut anchor=p; anchor.local_residual=[0.0;3]; self.reopen(anchor)
    }
    /// Only same ordered connectivity is admitted for this local-frame
    /// transport. This is NOT proof of a globally injective deformation.
    pub fn transport_to(&self,target:&Surface,p:MaterialPoint) -> Result<Vec3,Error> {
        if self.faces!=target.faces { return Err(Error::TopologyMismatch); }
        target.reopen(p)
    }
    /// A straight anchor segment is contained in the same closed triangle.
    /// Other face combinations need an explicit surface path and seam weld.
    pub fn same_face_segment(&self,a:MaterialPoint,b:MaterialPoint) -> Result<bool,Error> {
        self.anchor(a)?; self.anchor(b)?;
        Ok(a.face==b.face)
    }
}
pub fn distance(a:Vec3,b:Vec3) -> Result<f64,Error> {
    let d=norm(sub(a,b)); if d.is_finite() { Ok(d) } else { Err(Error::NonFinite) }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn mesh(v:&[Vec3]) -> Surface { Surface::new(v,&[[0,1,2]]).unwrap() }
    fn close(a:Vec3,b:Vec3) { assert!(distance(a,b).unwrap()<1e-10); }
    #[test] fn nearest_vertex_collision_preserves_distinct_material_points() {
        let s=mesh(&[[0.,0.,0.],[1.,0.,0.],[0.,1.,0.]]);
        let points=[[0.1,0.1,0.],[0.2,0.1,0.]];
        let a=s.acquire(&points,2).unwrap();
        assert_ne!(a[0].0.weights,a[1].0.weights);
        for (i,(p,d)) in a.into_iter().enumerate() { assert!(d<1e-10); close(s.reopen(p).unwrap(),points[i]); }
    }
    #[test] fn off_surface_residual_is_not_surface_fit() {
        let s=mesh(&[[0.,0.,0.],[1.,0.,0.],[0.,1.,0.]]);
        let p=[1.2,0.2,0.3]; let (a,d)=s.acquire(&[p],1).unwrap()[0];
        assert!(d>0.3); close(s.reopen(a).unwrap(),p);
        assert!(distance(s.anchor(a).unwrap(),p).unwrap()>0.3);
    }
    #[test] fn affine_tangent_and_normal_transport() {
        let s=mesh(&[[0.,0.,0.],[1.,0.,0.],[0.,1.,0.]]);
        let t=mesh(&[[2.,3.,4.],[4.,3.,4.],[3.,6.,4.]]);
        let (p,_)=s.acquire(&[[0.2,0.3,0.4]],1).unwrap()[0];
        close(s.transport_to(&t,p).unwrap(),[2.7,3.9,4.4]);
        close(t.transport_to(&s,p).unwrap(),[0.2,0.3,0.4]);
    }
    #[test] fn area_moment_discriminates_shape_not_similarity() {
        let s=mesh(&[[0.,0.,0.],[1.,0.,0.],[0.,1.,0.]]);
        let t=mesh(&[[4.,3.,2.],[4.,6.,2.],[1.,3.,2.]]);
        let u=mesh(&[[0.,0.,0.],[4.,0.,0.],[0.,1.,0.]]);
        let a=s.shape().unwrap(); let b=t.shape().unwrap(); let c=u.shape().unwrap();
        assert!((b.area/a.area-9.0).abs()<1e-12);
        assert!((a.trace_ratio-b.trace_ratio).abs()<1e-12);
        assert!((a.trace_ratio-c.trace_ratio).abs()>0.1);
        assert_eq!(a.non_two_incident_edges,3);
    }
    #[test] fn reversed_chart_preserves_lifted_point() {
        let v=[[0.,0.,0.],[1.,0.,0.],[0.,1.,0.]];
        let s=mesh(&v);
        let t=Surface::new(&v,&[[0,2,1]]).unwrap();
        let p=s.acquire(&[[1.2,0.2,0.3]],1).unwrap()[0].0;
        let q=p.reverse_chart();
        close(s.anchor(p).unwrap(),t.anchor(q).unwrap());
        close(s.reopen(p).unwrap(),t.reopen(q).unwrap());
        assert_eq!(q.side,Side::Reflected);
        assert_eq!(q.reverse_chart().weights,p.weights);
        assert_eq!(q.reverse_chart().local_residual,p.local_residual);
    }
    #[test] fn malformed_and_budget_refused() {
        assert!(matches!(Surface::new(&[[0.;3];3],&[[0,1,2]]),Err(Error::DegenerateFace)));
        let s=mesh(&[[0.,0.,0.],[1.,0.,0.],[0.,1.,0.]]);
        assert_eq!(s.acquire(&[[0.;3]],0).unwrap_err(),Error::Budget);
        assert_eq!(s.acquire(&[[f64::NAN,0.,0.]],1).unwrap_err(),Error::NonFinite);
        let mut p=s.acquire(&[[0.;3]],1).unwrap()[0].0; p.weights=[2.,0.,0.];
        assert_eq!(s.reopen(p).unwrap_err(),Error::InvalidWeights);
        let t=Surface::new(&[[0.,0.,0.],[1.,0.,0.],[0.,1.,0.]],&[[0,2,1]]).unwrap();
        assert_eq!(s.transport_to(&t,p).unwrap_err(),Error::TopologyMismatch);
    }
}
