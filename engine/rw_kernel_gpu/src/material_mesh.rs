//! Explicit render-only mesh expansion at UV/normal seams. No mutation of
//! authoring geometry. Per-triangle tangent reference, NOT MikkTSpace smoothing.
use crate::texture_input::GpuMapInput;
#[derive(Clone,Copy,Debug)]
pub struct MaterialVertex {pub position_mm:[f32;3],pub normal:[f32;3],pub uv_metric:[f32;2],pub tangent:[f32;4]}
#[derive(Debug)]
pub struct MaterialMesh {pub vertices:Vec<MaterialVertex>}
fn sub(a:[f64;3],b:[f64;3])->[f64;3]{std::array::from_fn(|i|a[i]-b[i])}
fn dot(a:[f64;3],b:[f64;3])->f64{(0..3).map(|i|a[i]*b[i]).sum()}
fn cross(a:[f64;3],b:[f64;3])->[f64;3]{[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
fn unit(v:[f64;3])->Result<[f64;3],&'static str>{let scale=v.iter().fold(0.0f64,|a,b|a.max(b.abs()));if !scale.is_finite()||scale==0.0{return Err("RW_GPU_MATERIAL_DEGENERATE_FRAME");}let q=v.map(|x|x/scale);let len=dot(q,q).sqrt();if !len.is_finite()||len==0.0{return Err("RW_GPU_MATERIAL_DEGENERATE_FRAME");}Ok(q.map(|x|x/len))}
fn narrow<const N:usize>(v:[f64;N])->Result<[f32;N],&'static str>{let a=v.map(|x|x as f32);if a.iter().any(|x|!x.is_finite()){Err("RW_GPU_MATERIAL_VERTEX_RANGE")}else{Ok(a)}}
/// Metric planar UV with explicit orthonormal axes in object-space millimetres.
/// A 1000 mm displacement along U/V is 1 metric UV unit. No hidden projection.
pub fn planar_metric_uv(position_mm:[f64;3],origin_mm:[f64;3],u_axis:[f64;3],v_axis:[f64;3])->Result<[f64;2],&'static str>{
    if position_mm.iter().chain(origin_mm.iter()).chain(u_axis.iter()).chain(v_axis.iter()).any(|x|!x.is_finite())||(dot(u_axis,u_axis)-1.0).abs()>1e-8||(dot(v_axis,v_axis)-1.0).abs()>1e-8||dot(u_axis,v_axis).abs()>1e-8{return Err("RW_GPU_MATERIAL_PLANAR_FRAME_INVALID");}
    let delta=sub(position_mm,origin_mm);let result=[dot(delta,u_axis)*0.001,dot(delta,v_axis)*0.001];if result.iter().any(|v|!v.is_finite()){return Err("RW_GPU_MATERIAL_PLANAR_FRAME_INVALID");}Ok(result)
}
/// Inputs: triangle indices, matching per-corner geometric/render normals and
/// explicit metric UV. The normal-map mapping must match the supplied UV set.
/// Output is non-indexed, triangle order and corner identity are preserved.
/// Tangents use mapped UV derivatives, so rotation and mirror sign are explicit.
pub fn prepare_material_mesh(positions_mm:&[[f64;3]],indices:&[u32],corner_normals:&[[f64;3]],corner_uv:&[[f64;2]],uv_set:u32,map:&GpuMapInput,max_vertex_bytes:usize)->Result<MaterialMesh,&'static str>{
    if indices.is_empty()||indices.len()%3!=0||corner_normals.len()!=indices.len()||corner_uv.len()!=indices.len()||map.uv_set!=uv_set||indices.iter().any(|&i|i as usize>=positions_mm.len())||indices.len().checked_mul(std::mem::size_of::<MaterialVertex>()).filter(|n|*n<=max_vertex_bytes).is_none(){return Err("RW_GPU_MATERIAL_MESH_INVALID");}
    let mut vertices=Vec::new();vertices.try_reserve_exact(indices.len()).map_err(|_|"RW_GPU_MATERIAL_MESH_ALLOCATION")?;
    for tri in 0..indices.len()/3{
        let k=tri*3;let p=[positions_mm[indices[k] as usize],positions_mm[indices[k+1] as usize],positions_mm[indices[k+2] as usize]];
        let q=[corner_uv[k],corner_uv[k+1],corner_uv[k+2]];
        if p.iter().flatten().chain(q.iter().flatten()).any(|x|!x.is_finite()){return Err("RW_GPU_MATERIAL_VERTEX_RANGE");}
        // Use the actual narrowed positions/UV that the future GPU will see.
        // Reject a triangle or chart that collapses at f32 precision.
        let p32=[narrow(p[0])?,narrow(p[1])?,narrow(p[2])?];let q32=[narrow(q[0])?,narrow(q[1])?,narrow(q[2])?];
        let p=p32.map(|v|v.map(f64::from));let q=q32.map(|v|v.map(f64::from));
        let e1=sub(p[1],p[0]);let e2=sub(p[2],p[0]);let face=unit(cross(e1,e2))?;
        let delta=|a:usize|{let d=[q[a][0]-q[0][0],q[a][1]-q[0][1]];[f64::from(map.matrix[0][0])*d[0]+f64::from(map.matrix[0][1])*d[1],f64::from(map.matrix[1][0])*d[0]+f64::from(map.matrix[1][1])*d[1]]};
        let a=delta(1);let b=delta(2);let det=a[0]*b[1]-a[1]*b[0];
        if !det.is_finite()||det==0.0{return Err("RW_GPU_MATERIAL_DEGENERATE_UV");}
        let t=unit(std::array::from_fn(|i|(e1[i]*b[1]-e2[i]*a[1])/det))?;
        let bit=unit(std::array::from_fn(|i|(e2[i]*a[0]-e1[i]*b[0])/det))?;
        for j in 0..3{
            let n=unit(corner_normals[k+j])?;
            if dot(n,face)<=0.0{return Err("RW_GPU_MATERIAL_NORMAL_HEMISPHERE");}
            let ortho=unit(std::array::from_fn(|i|t[i]-n[i]*dot(n,t)))?;
            let handed=dot(cross(n,ortho),bit);if !handed.is_finite()||handed.abs()<1e-8{return Err("RW_GPU_MATERIAL_DEGENERATE_FRAME");}
            vertices.push(MaterialVertex{position_mm:p32[j],normal:narrow(n)?,uv_metric:q32[j],tangent:[ortho[0] as f32,ortho[1] as f32,ortho[2] as f32,if handed<0.0{-1.0}else{1.0}]});
        }
    }
    Ok(MaterialMesh{vertices})
}
