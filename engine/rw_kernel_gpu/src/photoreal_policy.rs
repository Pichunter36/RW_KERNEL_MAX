//! RW_KERNEL_GPU 0.7 — public renderer-neutral photoreal quality/lifecycle vocabulary.
//! No RW_KERNEL_MAX, WebView, Tauri, D3D12, or private RW_KERNEL implementation.
//! This is an API foundation; it does not claim that the v1 DXR renderer already
//! implements HDR accumulation, denoising or full-resolution presentation.
use serde::{Deserialize,Serialize};

pub const PHOTOREAL_POLICY_CONTRACT:&str="rw.kernel.gpu.photoreal-policy/0.1";

#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="SCREAMING_SNAKE_CASE")]
pub enum PhotorealQuality { Interactive, Quality, Reference }

#[derive(Debug,Clone,Copy,PartialEq,Eq,Default,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct RenderEpochs {
    pub scene:u64,
    pub geometry:u64,
    pub transforms:u64,
    pub materials:u64,
    pub lights:u64,
    pub camera:u64,
    pub output:u64,
}
impl RenderEpochs {
    /// Geometry/transform deltas invalidate AS; camera and appearance do not.
    pub fn needs_geometry_build(self,older:Self)->bool {self.geometry!=older.geometry}
    pub fn needs_tlas_update(self,older:Self)->bool {
        self.geometry!=older.geometry || self.transforms!=older.transforms
    }
    pub fn needs_path_history_reset(self,older:Self)->bool {
        self.scene!=older.scene || self.geometry!=older.geometry ||
        self.transforms!=older.transforms || self.materials!=older.materials ||
        self.lights!=older.lights || self.camera!=older.camera ||
        self.output!=older.output
    }
}

#[derive(Debug,Clone,Copy,PartialEq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct PhotorealFramePolicy {
    pub quality:PhotorealQuality,
    pub render_width:u32,
    pub render_height:u32,
    pub output_width:u32,
    pub output_height:u32,
    pub max_paths_per_pixel:u32,
    pub max_scattering_events:u32,
    pub denoise:bool,
    pub upscale:bool,
    pub seed:u64,
}
impl PhotorealFramePolicy {
    pub fn validate(&self)->Result<(),&'static str>{
        let internal=u64::from(self.render_width)*u64::from(self.render_height);
        let output=u64::from(self.output_width)*u64::from(self.output_height);
        if self.render_width==0 || self.render_height==0 ||
            self.output_width==0 || self.output_height==0 ||
            self.render_width>8192 || self.render_height>8192 ||
            self.output_width>8192 || self.output_height>8192 ||
            internal>16_777_216 || output>16_777_216 ||
            self.max_paths_per_pixel==0 || self.max_paths_per_pixel>4096 ||
            self.max_scattering_events==0 || self.max_scattering_events>64 {
            return Err("RW_GPU_PHOTOREAL_POLICY_BUDGET_INVALID");
        }
        if self.render_width>self.output_width || self.render_height>self.output_height {
            return Err("RW_GPU_PHOTOREAL_RENDER_EXCEEDS_OUTPUT");
        }
        if self.upscale && internal==output {
            return Err("RW_GPU_PHOTOREAL_UPSCALE_UNNECESSARY");
        }
        if self.quality==PhotorealQuality::Reference && (self.denoise||self.upscale||internal!=output) {
            return Err("RW_GPU_PHOTOREAL_REFERENCE_MUST_BE_RAW");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn preserve_as_on_camera_material_light_and_output(){
        let before=RenderEpochs{scene:1,geometry:2,transforms:3,materials:4,lights:5,camera:6,output:7};
        let after=RenderEpochs{materials:5,lights:8,camera:9,output:10,..before};
        assert!(!after.needs_geometry_build(before));
        assert!(!after.needs_tlas_update(before));
        assert!(after.needs_path_history_reset(before));
        let transformed=RenderEpochs{transforms:4,..before};
        assert!(transformed.needs_tlas_update(before));
        assert!(!transformed.needs_geometry_build(before));
    }
    #[test] fn reference_never_denoises_or_upscales(){
        let mut p=PhotorealFramePolicy{quality:PhotorealQuality::Reference,render_width:640,
            render_height:480,output_width:640,output_height:480,max_paths_per_pixel:16,
            max_scattering_events:4,denoise:false,upscale:false,seed:17};
        assert_eq!(p.validate(),Ok(()));
        p.denoise=true;
        assert_eq!(p.validate(),Err("RW_GPU_PHOTOREAL_REFERENCE_MUST_BE_RAW"));
    }
}
