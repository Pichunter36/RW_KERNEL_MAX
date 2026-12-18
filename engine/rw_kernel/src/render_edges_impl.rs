//! RW_KERNEL II3-B2A: renderer-neutral, view-dependent DERIVED edge classes.
//!
//! No edge in this module is an authored CAD feature. In particular mesh-index
//! identities are NOT stable across a tessellation/parameter revision. Future
//! authored edge IDs must originate in semantic construction, not this code.
use std::collections::BTreeMap;

pub const WORKING_CREASE_DEGREES:f64=40.0;
pub const EDGE_BOUNDARY:u8=1;
pub const EDGE_NON_MANIFOLD:u8=2;
pub const EDGE_CREASE:u8=4;
pub const EDGE_SILHOUETTE:u8=8;
// Bound the view-mode derivation independently of the GPU rendering budget.
const MAX_INPUT_TRIANGLES:usize=150_000;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct DerivedEdge {pub vertices:[u32;2],pub classes:u8}

/// Column-major matrices in right-handed Z-up world millimetres.
/// The view-projection is the same one used by the native D3D raster.
#[derive(Clone,Copy,Debug)]
pub struct EdgeView {pub world_from_local:[f32;16],pub clip_from_world:[f32;16]}

#[derive(Clone,Copy)]
struct Incident {normal:[f64;3],facing:Option<bool>}

/// Uses winding in projected screen space, not a guessed camera position.
/// This supports BOTH orthographic and perspective cameras (also negative
/// determinant/mirrored instance transforms) without extending the frame ABI.
/// Triangles crossing/behind the near plane are deliberately not classified
/// as silhouettes: missing a temporary edge is safer than fabricating one.
fn projected_facing(tri:[[f64;3];3],view:&EdgeView)->Option<bool>{
    fn project(p:[f64;3],view:&EdgeView)->Option<[f64;2]>{
        let m=&view.world_from_local;
        let w=[m[0] as f64*p[0]+m[4] as f64*p[1]+m[8] as f64*p[2]+m[12] as f64,
               m[1] as f64*p[0]+m[5] as f64*p[1]+m[9] as f64*p[2]+m[13] as f64,
               m[2] as f64*p[0]+m[6] as f64*p[1]+m[10] as f64*p[2]+m[14] as f64];
        let c=&view.clip_from_world;
        let cx=c[0] as f64*w[0]+c[4] as f64*w[1]+c[8] as f64*w[2]+c[12] as f64;
        let cy=c[1] as f64*w[0]+c[5] as f64*w[1]+c[9] as f64*w[2]+c[13] as f64;
        let cw=c[3] as f64*w[0]+c[7] as f64*w[1]+c[11] as f64*w[2]+c[15] as f64;
        if !cw.is_finite()||cw<=1e-5 {return None;}
        let x=cx/cw;let y=cy/cw;
        if x.is_finite()&&y.is_finite(){Some([x,y])}else{None}
    }
    let a=project(tri[0],view)?;
    let b=project(tri[1],view)?;
    let c=project(tri[2],view)?;
    let area=(b[0]-a[0])*(c[1]-a[1])-(b[1]-a[1])*(c[0]-a[0]);
    // Projection can collapse edge-on faces to zero screen area.
    if !area.is_finite()||area.abs()<=1e-12 {None}else{Some(area>0.)}
}

/// Full derived edge taxonomy. Boundary, non-manifold and crease edges are
/// camera-independent. Silhouette requires a valid view and is recomputed for
/// each instance. No Document/History/mesh resources are modified.
pub fn classified_edges(vertices:&[[f32;3]],indices:&[u32],threshold_degrees:f64,
                         view:Option<&EdgeView>)->Result<Vec<DerivedEdge>,String>{
    if !threshold_degrees.is_finite()||threshold_degrees<=0.||threshold_degrees>=90.||
       indices.len()%3!=0||indices.len()/3>MAX_INPUT_TRIANGLES||
       vertices.iter().flatten().any(|v|!v.is_finite())||
       view.is_some_and(|v|v.world_from_local.iter().chain(v.clip_from_world.iter())
         .any(|x|!x.is_finite())) {
        return Err("RW_KERNEL_EDGE_INPUT_INVALID".into());
    }
    let cutoff=threshold_degrees.to_radians().cos();
    let mut adjacent:BTreeMap<(u32,u32),Vec<Incident>>=BTreeMap::new();
    for triangle in indices.chunks_exact(3){
        if triangle.iter().any(|&v|v as usize>=vertices.len())||
           triangle[0]==triangle[1]||triangle[1]==triangle[2]||triangle[2]==triangle[0]{
            return Err("RW_KERNEL_EDGE_TRIANGLE_INVALID".into());
        }
        let p=vertices[triangle[0] as usize].map(f64::from);
        let q=vertices[triangle[1] as usize].map(f64::from);
        let r=vertices[triangle[2] as usize].map(f64::from);
        let a=[q[0]-p[0],q[1]-p[1],q[2]-p[2]];
        let b=[r[0]-p[0],r[1]-p[1],r[2]-p[2]];
        let n=[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]];
        let length=(n[0]*n[0]+n[1]*n[1]+n[2]*n[2]).sqrt();
        if !length.is_finite()||length<=1e-18{return Err("RW_KERNEL_EDGE_DEGENERATE_FACE".into());}
        let incident=Incident{normal:n.map(|v|v/length),
            facing:view.and_then(|v|projected_facing([p,q,r],v))};
        for (i,j) in [(triangle[0],triangle[1]),(triangle[1],triangle[2]),(triangle[2],triangle[0])]{
            adjacent.entry((i.min(j),i.max(j))).or_default().push(incident);
        }
    }
    let mut output=Vec::new();
    for ((a,b),faces) in adjacent {
        let mut classes=if faces.len()==1{EDGE_BOUNDARY}
            else if faces.len()!=2{EDGE_NON_MANIFOLD}else{0};
        if faces.len()==2 {
            let dot=faces[0].normal[0]*faces[1].normal[0]
                   +faces[0].normal[1]*faces[1].normal[1]
                   +faces[0].normal[2]*faces[1].normal[2];
            // abs(dot) avoids a coplanar diagonal when face winding is reversed.
            if dot.abs()<cutoff {classes|=EDGE_CREASE;}
            // Restrict silhouette to consistently oriented adjacent faces.
            // Opposite winding on coplanar triangles must NOT create a seam.
            if dot> -cutoff && faces[0].facing.is_some() && faces[1].facing.is_some()
                && faces[0].facing!=faces[1].facing {
                classes|=EDGE_SILHOUETTE;
            }
        }
        if classes!=0{output.push(DerivedEdge{vertices:[a,b],classes});}
    }
    Ok(output)
}

/// Compatibility for B1 consumers. Only camera-independent edge classes;
/// triangulation diagonals remain suppressed exactly as before.
#[allow(dead_code)] // Public RW_KERNEL compatibility API and test use; Wry includes this implementation separately.
pub fn crease_edges(vertices:&[[f32;3]],indices:&[u32],threshold_degrees:f64)
 ->Result<Vec<[u32;2]>,String>{
    classified_edges(vertices,indices,threshold_degrees,None)
      .map(|edges|edges.into_iter().map(|e|e.vertices).collect())
}
