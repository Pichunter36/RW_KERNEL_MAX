//! Stage I2: portable RenderSceneSnapshot + ViewportState -> raster draw packet.
//! This CPU adapter is editor-independent and D3D12-independent. The D3D12 plugin
//! maps the packet into its own provider-private fixed-width ABI on Windows.
//! No COM/Readback/UI/DocumentState types occur in this module.
use rw_render_contracts::wire::WireSceneSnapshot;
use rw_render_contracts::wire_interaction::WireViewportState;
use std::collections::HashMap;

pub const RASTER_INPUT_CONTRACT: &str = "rw.raster.input/0.8-i2";
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum RasterViewMode { Solid, TriangleWire, Depth }
impl RasterViewMode {
    pub fn parse(s: &str) -> Result<Self, &'static str> {
        match s {
            "solid" => Ok(Self::Solid),
            "triangle-wire" => Ok(Self::TriangleWire),
            "depth" => Ok(Self::Depth),
            _ => Err("RW_RASTER_MODE_UNSUPPORTED"),
        }
    }
}
#[derive(Debug,Clone)]
pub struct RasterMeshPacket { pub positions_xyz:Vec<f32>,pub indices:Vec<u32> }
#[derive(Debug,Clone)]
pub struct RasterInstancePacket {
    pub mesh_index:u32,
    pub model_column_major:[f32;16],
    pub base_rgba:[f32;4],
}
#[derive(Debug,Clone)]
pub struct RasterDrawPacket {
    pub scene_revision:u64,
    pub viewport_epoch:u64,
    pub width:u32,
    pub height:u32,
    pub mode:RasterViewMode,
    pub view_projection_column_major:[f32;16],
    pub meshes:Vec<RasterMeshPacket>,
    pub instances:Vec<RasterInstancePacket>,
}
fn finite32(v:f64)->Result<f32,&'static str>{
    if !v.is_finite()||v.abs()>f32::MAX as f64 {return Err("RW_RASTER_F32_RANGE_INVALID")}
    Ok(v as f32)
}
fn mat32(m:&[f64;16])->Result<[f32;16],&'static str>{
    let mut out=[0.;16];for (o,v) in out.iter_mut().zip(m.iter()){*o=finite32(*v)?;}Ok(out)
}
/// Column-major matrix product. Public Rust/JS scene wire also uses column-major.
fn multiply_column(a:&[f64;16],b:&[f64;16])->Result<[f32;16],&'static str>{
    let mut out=[0f32;16];
    for col in 0..4 {for row in 0..4 {
        let sum=(0..4).map(|k|a[k*4+row]*b[col*4+k]).sum::<f64>();
        out[col*4+row]=finite32(sum)?;
    }}
    Ok(out)
}
impl RasterDrawPacket {
    pub fn from_wire(scene:&WireSceneSnapshot,viewport:&WireViewportState,mode:RasterViewMode)
        -> Result<Self,&'static str> {
        scene.validate()?;
        viewport.validate()?;
        if (viewport.rect.width as u64)*(viewport.rect.height as u64)>16_777_216 {
            return Err("RW_RASTER_PIXEL_BUDGET");
        }
        let mut mesh_indices=HashMap::new();
        let mut meshes=Vec::with_capacity(scene.meshes.len());
        for (i,m) in scene.meshes.iter().enumerate(){
            if m.positions.is_empty()||m.indices.is_empty()||m.indices.len()%3!=0 {
                return Err("RW_RASTER_MESH_EMPTY");
            }
            mesh_indices.insert(m.id.as_str(),i as u32);
            meshes.push(RasterMeshPacket {
                positions_xyz:m.positions.iter().map(|v|finite32(*v)).collect::<Result<_,_>>()?,
                indices:m.indices.clone(),
            });
        }
        let material_lookup:HashMap<_,_>=scene.materials.iter()
            .map(|m|(m.id.as_str(),m.base_color)).collect();
        let mut instances=Vec::with_capacity(scene.instances.len());
        for inst in &scene.instances {
            let base_color=inst.material_id.as_ref()
                .and_then(|id|material_lookup.get(id.as_str()))
                .copied().unwrap_or([0.68,0.70,0.73,1.]);
            instances.push(RasterInstancePacket {
                mesh_index:*mesh_indices.get(inst.mesh_id.as_str())
                    .ok_or("RW_RASTER_INSTANCE_MESH_MISSING")?,
                model_column_major:mat32(&inst.transform)?,
                base_rgba:[finite32(base_color[0])?,finite32(base_color[1])?,
                           finite32(base_color[2])?,finite32(base_color[3])?],
            });
        }
        Ok(Self {
            scene_revision:scene.revision,viewport_epoch:viewport.epoch,
            width:viewport.rect.width,height:viewport.rect.height,mode,
            view_projection_column_major:multiply_column(
                &viewport.camera.projection,&viewport.camera.view)?,
            meshes,instances,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn scene()->WireSceneSnapshot {
        WireSceneSnapshot::parse_json(include_str!("../../../sdk/rw_render_contracts_0_8/fixtures/box_scene.json")).unwrap()
    }
    fn view()->WireViewportState {
        WireViewportState::parse_json(include_str!("../../../sdk/rw_render_contracts_0_8/fixtures/viewport_4k.json")).unwrap()
    }
    #[test] fn portable_box_4k_packet_does_not_reference_editor_or_d3d() {
        let p=RasterDrawPacket::from_wire(&scene(),&view(),RasterViewMode::Solid).unwrap();
        assert_eq!(p.width,3840);assert_eq!(p.height,2160);
        assert_eq!(p.meshes[0].positions_xyz.len(),24);
        assert_eq!(p.meshes[0].indices.len(),36);
        assert_eq!(p.instances[0].mesh_index,0);
        assert_eq!(p.instances[0].base_rgba,[0.65,0.67,0.70,1.0]);
    }
    #[test] fn matrix_product_is_column_major_projection_times_view() {
        let mut v=view();
        v.camera.view[12]=3.; // x translation in column-major view matrix
        v.camera.projection[0]=2.;
        let p=RasterDrawPacket::from_wire(&scene(),&v,RasterViewMode::Depth).unwrap();
        assert_eq!(p.view_projection_column_major[12],6.0);
        assert_eq!(p.view_projection_column_major[0],2.0);
    }
    #[test] fn rejects_non_f32_coordinates_and_unsupported_modes() {
        let mut s=scene();s.meshes[0].positions[0]=1e100;
        assert_eq!(RasterDrawPacket::from_wire(&s,&view(),RasterViewMode::Solid).unwrap_err(),
                   "RW_RASTER_F32_RANGE_INVALID");
        assert_eq!(RasterViewMode::parse("beauty"),Err("RW_RASTER_MODE_UNSUPPORTED"));
    }
    #[test] fn rejects_oversized_native_target_without_webgl_fallback() {
        let mut v=view();v.rect.width=8192;v.rect.height=8192;
        assert_eq!(RasterDrawPacket::from_wire(&scene(),&v,RasterViewMode::Solid).unwrap_err(),
                   "RW_RASTER_PIXEL_BUDGET");
    }
}
