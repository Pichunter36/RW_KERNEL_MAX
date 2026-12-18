//! RW_KERNEL_GPU 0.7 — standalone persistent progressive v1 render session.
//! The native backend performs hardware tracing; this crate manages RGBA8
//! accumulation, camera updates and incremental GPU scene synchronization.
//! No editor, Tauri or WebView code. The v1 output remains RGBA8/CPU
//! accumulated; photoreal HDR/physical transport is a distinct 0.7 backend task.
use std::sync::Arc;
use std::time::Instant;
use rw_render_contracts::legacy_gpu_scene::{NativeRenderScene,NativeRenderAppearance};
use serde::{Serialize,Deserialize};
use crate::frame_render::{GpuCamera,GpuInstanceTransform};
use crate::GpuModuleRegistry;
use crate::frame_render::PersistentGpuScene;

pub const MAX_SESSION_SAMPLES:u32=32;
pub const DEFAULT_SESSION_SAMPLES:u32=16;

/// A renderer-neutral orbit view captured from the host viewport. Geometry
/// remains on the Rust side; the host sends only five scalar camera values.
#[derive(Debug,Clone,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct GpuOrbitView {
    pub yaw:f32, pub pitch:f32, pub zoom:f32, pub pan:[f32;2],
    pub projection:String, pub width:f32, pub height:f32,
}
impl GpuOrbitView {
    pub fn validate(&self)->Result<(),String>{
        if ![self.yaw,self.pitch,self.zoom,self.pan[0],self.pan[1],self.width,self.height]
            .iter().all(|v|v.is_finite())||
            self.width<1.0||self.height<1.0||self.width>16384.0||self.height>16384.0||
            (self.projection!="ortho"&&self.projection!="persp")||
            self.zoom<=0.0||self.zoom>1000.0||self.pitch.abs()>1.571 {
            return Err("RW_GPU_BEAUTY_CAMERA_VIEW_INVALID".into());
        }
        Ok(())
    }
}

fn orbit_camera(_scene:&NativeRenderScene,view:&GpuOrbitView)->Result<GpuCamera,String>{
    view.validate()?;
    // Exact counterpart of ui/viewport_projection.js. Native projection uses
    // the same pixels/unit at the focus plane as the WebGL Viewport.
    let (sy,cy)=view.yaw.sin_cos();let (sp,cp)=view.pitch.sin_cos();
    let right=[cy,-sy,0.0];
    let up=[sy*sp,cy*sp,cp];
    let depth=[sy*cp,cy*cp,-sp];
    let k=view.width.min(view.height)*0.018*view.zoom;
    if k<=0.0||!k.is_finite(){return Err("RW_GPU_BEAUTY_CAMERA_SCALE_INVALID".into());}
    let offset_x=view.pan[0]*view.width/(2.0*k);
    let offset_y=view.pan[1]*view.height/(2.0*k);
    let target:[f32;3]=std::array::from_fn(|i|-right[i]*offset_x-up[i]*offset_y);
    let orthographic=view.projection=="ortho";
    let distance=if orthographic{5000.0}else{view.height/(2.0*k*0.6)};
    // The screen-right/up basis has right x up == -depth; the camera eye
    // is at focus - depth * distance (not behind the observed geometry).
    let origin:[f32;3]=std::array::from_fn(|i|target[i]-depth[i]*distance);
    let half_span=view.height/(2.0*k);
    let camera_up:[f32;3]=if orthographic{up.map(|v|v*half_span)}else{up};
    let camera=GpuCamera{origin,target,up:camera_up,projection:if orthographic{1}else{0}};
    if !camera.valid(){return Err("RW_GPU_BEAUTY_CAMERA_NONFINITE".into());}
    Ok(camera)
}


/// CPU-side wall timings; `gpuCallWallMs` includes synchronous DXR dispatch,
/// fence wait and readback. Hardware GPU timestamps are NOT implied.
#[derive(Debug,Clone,Serialize,Deserialize,Default)]
#[serde(rename_all="camelCase")]
pub struct GpuFrameTrace {
    pub scene_open_ms:f64,
    pub gpu_call_wall_ms:f64,
    pub accumulation_ms:f64,
    pub image_ms:f64,
    /// True if HDR accumulation + display conversion run on the native GPU.
    #[serde(default)]
    pub gpu_accumulation:bool,
    pub total_ms:f64,
    pub batch_samples:u32,
    pub frame_bytes:usize,
}

#[derive(Debug,Clone,Serialize)]
#[serde(rename_all="camelCase")]
pub struct GpuSessionFrame {
    pub contract:&'static str,
    pub backend_id:String,
    pub generation:u64,
    pub document_revision:u64,
    pub width:u32,
    pub height:u32,
    pub samples:u32,
    pub target_samples:u32,
    pub completed:bool,
    pub fence_completed_value:u64,
    pub scene_builds:u32,
    pub blas_built:u32,
    pub tlas_builds:u32,
    pub diagnostic:String,
    pub shading_mode:&'static str,
    pub rgba8:Vec<u8>,
    pub trace:GpuFrameTrace,
}

pub struct GpuProgressiveSession {
    backend_id:String,
    scene:Arc<NativeRenderScene>,
    generation:u64,
    width:u32,
    height:u32,
    target_samples:u32,
    samples:u32,
    accum_rgb:Vec<u32>,
    gpu_scene:Option<PersistentGpuScene>,
    last_frame:Option<GpuSessionFrame>,
    appearance:Option<Arc<NativeRenderAppearance>>,
    beauty_view:Option<GpuOrbitView>,
    transform_revision:u64,
    // Cumulative resources built while this render session remains open.
    scene_build_total:u32,
    tlas_build_total:u32,
}
impl GpuProgressiveSession {
    pub fn new(backend_id:&str,scene:Arc<NativeRenderScene>,generation:u64,
        width:u32,height:u32,target_samples:u32)->Result<Self,String>{
        if backend_id.is_empty()||width==0||height==0||width>2048||height>2048||
            u64::from(width)*u64::from(height)>2_073_600||
            target_samples==0||target_samples>MAX_SESSION_SAMPLES||generation==0 {
            return Err("RW_GPU_SESSION_PARAMETERS_INVALID".into());
        }
        let _pixels=usize::try_from(u64::from(width)*u64::from(height))
            .map_err(|_|"RW_GPU_SESSION_SIZE_OVERFLOW")?;
        Ok(Self{backend_id:backend_id.into(),scene,generation,width,height,
            target_samples,samples:0,accum_rgb:Vec::new(),gpu_scene:None,last_frame:None,
            appearance:None,beauty_view:None,transform_revision:0,
            scene_build_total:0,tlas_build_total:0})
    }
    /// Same GPU scene, new output dimensions. Does not rebuild AS or RTPSO.
    pub fn resize_output(&mut self,width:u32,height:u32)->Result<bool,String>{
        if width==self.width&&height==self.height{return Ok(false);}
        if width==0||height==0||width>2048||height>2048||
            u64::from(width)*u64::from(height)>2_073_600 {
            return Err("RW_GPU_OUTPUT_RESOLUTION_LIMIT".into());
        }
        if let Some(gpu)=self.gpu_scene.as_mut(){gpu.resize_output(width,height)?;}
        self.width=width;self.height=height;
        self.accum_rgb.clear(); // allocated only for legacy v1 CPU fallback
        self.reset_accumulation();
        Ok(true)
    }
    pub fn document_revision(&self)->u64{self.scene.document_revision}
    pub fn generation(&self)->u64{self.generation}
    pub fn is_done(&self)->bool{self.samples>=self.target_samples}
    fn reset_accumulation(&mut self){
        self.samples=0;
        self.accum_rgb.fill(0);
        self.last_frame=None;
    }
    /// The shared RW appearance contract remains renderer-neutral. The GPU
    /// session owns a snapshot; changing it invalidates accumulated samples.
    pub fn set_appearance(&mut self,appearance:Arc<NativeRenderAppearance>)
        ->Result<(),String>{
        appearance.validate(&self.scene)?;appearance.reject_assigned_optics()?;
        if let Some(gpu)=self.gpu_scene.as_mut(){
            gpu.set_appearance(&self.scene,&appearance)?;
        }
        self.appearance=Some(appearance);
        self.reset_accumulation();
        Ok(())
    }
    pub fn shading_mode(&self)->&'static str {
        match self.appearance.as_ref().map(|p|p.lighting.mode.as_str()){
            Some("HDRI")=>"pbr-studio-hdr",Some("LIGHTS")=>"pbr-lights",_=>"debug"
        }
    }
    /// Only changes camera and resets temporal samples; no AS work.
    pub fn set_orbit_view(&mut self,view:GpuOrbitView)->Result<bool,String>{
        view.validate()?;
        let previous=self.beauty_view.as_ref();
        let changed=previous.map(|old|
            [old.yaw,old.pitch,old.zoom,old.pan[0],old.pan[1],old.width,old.height] !=
            [view.yaw,view.pitch,view.zoom,view.pan[0],view.pan[1],view.width,view.height] ||
            old.projection!=view.projection).unwrap_or(true);
        if changed {self.reset_accumulation();self.beauty_view=Some(view);}
        Ok(changed)
    }
    /// Synchronizes the authoritative document snapshot with the resident GPU.
    /// Identical topology and Mesh keys use transform-only TLAS rebuild.
    /// Geometry/topology changes close and reopen the persistent GPU scene.
    pub fn sync_scene(&mut self,next:Arc<NativeRenderScene>)->Result<&'static str,String>{
        if self.scene.document_revision==next.document_revision {return Ok("unchanged");}
        let same_topology=self.scene.meshes.len()==next.meshes.len()
            &&self.scene.meshes.iter().zip(next.meshes.iter()).all(|(a,b)|a.geometry_key==b.geometry_key)
            &&self.scene.instances.len()==next.instances.len()
            &&self.scene.instances.iter().zip(next.instances.iter()).all(|(a,b)|
                a.object_id==b.object_id&&a.geometry_key==b.geometry_key);
        let changed_transforms=same_topology&&self.scene.instances.iter().zip(next.instances.iter())
            .any(|(a,b)|a.world_transform!=b.world_transform);
        let changed_geometry=!same_topology;
        if let Some(appearance)=self.appearance.as_ref(){
            if appearance.validate(&next).is_err(){
                return Err("RW_GPU_BEAUTY_APPEARANCE_STALE".into());
            }
        }
        if changed_geometry {
            self.gpu_scene=None;
            self.transform_revision=0;
        }else if changed_transforms {
            if let Some(gpu)=self.gpu_scene.as_mut(){
                self.transform_revision=self.transform_revision.checked_add(1)
                    .ok_or("RW_GPU_TRANSFORM_REVISION_EXHAUSTED")?;
                let updates=next.instances.iter().enumerate().map(|(id,item)|
                    GpuInstanceTransform{instance_id:id as u32,world_transform:item.world_transform})
                    .collect::<Vec<_>>();
                gpu.update_instances(&updates,self.transform_revision)?;
                self.tlas_build_total+=1;
            }
        }
        self.scene=next;
        // Even a metadata-only Document revision must not call render_next on
        // a completed session; reset temporal accumulation without AS work.
        self.reset_accumulation();
        Ok(if changed_geometry{"geometry-reopen"}else if changed_transforms{"tlas-only"}else{"metadata-only"})
    }
    /// Render one sample without composing an intermediate display image.
    /// DXR v1 still reads back the sample, but the costly CPU RGBA8 composition
    /// happens exactly once at the end of the requested presentation batch.
    fn trace_one_sample(&mut self,registry:&GpuModuleRegistry)
        ->Result<(u64,u32,u32,u32,String,GpuFrameTrace),String>{
        if self.is_done(){return Err("RW_GPU_SESSION_ALREADY_COMPLETED".into());}
        let sample_start=Instant::now();
        let open_start=Instant::now();
        if self.gpu_scene.is_none() {
            let mut gpu=registry.open_persistent_scene(&self.backend_id,&self.scene,
                self.width,self.height)?;
            if let Some(appearance)=self.appearance.as_ref(){
                gpu.set_appearance(&self.scene,appearance)?;
            }
            self.gpu_scene=Some(gpu);
            self.scene_build_total+=1;
            self.tlas_build_total+=1;
        }
        let scene_open_ms=open_start.elapsed().as_secs_f64()*1000.0;
        let gpu=self.gpu_scene.as_mut().ok_or("RW_GPU_PERSISTENT_SCENE_UNAVAILABLE")?;
        let gpu_start=Instant::now();
        let next=if let Some(view)=self.beauty_view.as_ref(){
            let camera=orbit_camera(&self.scene,view)?;
            gpu.render_sample_with_camera(self.samples,&camera)?
        }else{gpu.render_sample(self.samples)?};
        let blas_built=gpu.blas_built();
        let scene_builds=if self.beauty_view.is_some(){self.scene_build_total}else{gpu.scene_builds()};
        let tlas_builds=if self.beauty_view.is_some(){self.tlas_build_total}else{scene_builds};
        let gpu_call_wall_ms=gpu_start.elapsed().as_secs_f64()*1000.0;
        let accumulation_start=Instant::now();
        self.add_sample(&next.rgba8)?;
        let accumulation_ms=accumulation_start.elapsed().as_secs_f64()*1000.0;
        let trace=GpuFrameTrace{scene_open_ms,gpu_call_wall_ms,accumulation_ms,image_ms:0.0,
            gpu_accumulation:false,
            total_ms:sample_start.elapsed().as_secs_f64()*1000.0,batch_samples:1,
            frame_bytes:usize::try_from(u64::from(self.width)*u64::from(self.height)*4).unwrap_or(0)};
        Ok((next.fence_completed_value,scene_builds,blas_built,tlas_builds,next.diagnostic,trace))
    }
    pub fn render_next(&mut self,registry:&GpuModuleRegistry)->Result<GpuSessionFrame,String>{
        self.render_batch(registry,1)
    }
    /// Only the final image of a batch is composed. Accumulation remains in
    /// the portable RW_KERNEL_GPU layer, independent of Tauri / WebView2.
    pub fn render_batch(&mut self,registry:&GpuModuleRegistry,budget:u32)
        ->Result<GpuSessionFrame,String>{
        if !(1..=4).contains(&budget){return Err("RW_GPU_BATCH_BUDGET_INVALID".into());}
        if self.is_done(){
            return self.last_frame.clone().ok_or_else(||"RW_GPU_SESSION_COMPLETED_FRAME_MISSING".into());
        }
        // GPU-native path: one submission, one fence, one final display frame.
        // Scene-linear HDR average is held in the DXR resident resource.
        // The existing CPU v1 fallback remains for old independent plugins.
        let step_begin=Instant::now();
        let open_begin=Instant::now();
        if self.gpu_scene.is_none(){
            let mut gpu=registry.open_persistent_scene(&self.backend_id,&self.scene,
                self.width,self.height)?;
            if let Some(appearance)=self.appearance.as_ref(){
                gpu.set_appearance(&self.scene,appearance)?;
            }
            self.gpu_scene=Some(gpu);
            self.scene_build_total+=1;
            self.tlas_build_total+=1;
        }
        let scene_open_ms=open_begin.elapsed().as_secs_f64()*1000.0;
        if self.gpu_scene.as_ref().is_some_and(|gpu|gpu.gpu_hdr_enabled()) {
            let start=Instant::now();
            let count=budget.min(self.target_samples-self.samples);
            let (next,blas_built)={
                let gpu=self.gpu_scene.as_mut().ok_or("RW_GPU_PERSISTENT_SCENE_UNAVAILABLE")?;
                let camera=if let Some(view)=self.beauty_view.as_ref(){
                    orbit_camera(&self.scene,view)?
                }else{gpu.camera()};
                let next=gpu.render_batch_with_camera(self.samples,count,&camera)?;
                (next,gpu.blas_built())
            };
            let gpu_call_wall_ms=start.elapsed().as_secs_f64()*1000.0;
            self.samples+=count;
            let image=next.rgba8;
            let frame=GpuSessionFrame{contract:"rw.kernel.gpu.session-frame/1",
                backend_id:self.backend_id.clone(),generation:self.generation,
                document_revision:self.scene.document_revision,width:self.width,height:self.height,
                samples:self.samples,target_samples:self.target_samples,
                completed:self.is_done(),fence_completed_value:next.fence_completed_value,
                scene_builds:self.scene_build_total,blas_built,
                tlas_builds:self.tlas_build_total,diagnostic:next.diagnostic,
                shading_mode:self.shading_mode(),rgba8:image,
                trace:GpuFrameTrace{scene_open_ms,gpu_call_wall_ms,
                    accumulation_ms:0.0,image_ms:0.0,gpu_accumulation:true,
                    total_ms:step_begin.elapsed().as_secs_f64()*1000.0,batch_samples:count,
                    frame_bytes:usize::try_from(u64::from(self.width)*u64::from(self.height)*4).unwrap_or(0)}};
            if frame.completed{self.last_frame=Some(frame.clone());}
            return Ok(frame);
        }
        let batch_start=Instant::now();
        let mut trace=GpuFrameTrace::default();
        let mut latest=None;
        for _ in 0..budget {
            if self.is_done(){break;}
            let (fence,scene_builds,blas_built,tlas_builds,diagnostic,item)=self.trace_one_sample(registry)?;
            trace.scene_open_ms+=item.scene_open_ms;
            trace.gpu_call_wall_ms+=item.gpu_call_wall_ms;
            trace.accumulation_ms+=item.accumulation_ms;
            trace.batch_samples+=1;
            trace.frame_bytes=item.frame_bytes;
            latest=Some((fence,scene_builds,blas_built,tlas_builds,diagnostic));
        }
        let (fence,scene_builds,blas_built,tlas_builds,diagnostic)=latest
            .ok_or("RW_GPU_BATCH_NO_FRAME")?;
        let image_start=Instant::now();
        let image=self.image();
        trace.image_ms=image_start.elapsed().as_secs_f64()*1000.0;
        trace.total_ms=batch_start.elapsed().as_secs_f64()*1000.0;
        let frame=GpuSessionFrame{contract:"rw.kernel.gpu.session-frame/1",
            backend_id:self.backend_id.clone(),generation:self.generation,
            document_revision:self.scene.document_revision,width:self.width,height:self.height,
            samples:self.samples,target_samples:self.target_samples,
            completed:self.is_done(),fence_completed_value:fence,
            scene_builds,blas_built,tlas_builds,diagnostic,
            shading_mode:self.shading_mode(),rgba8:image,trace};
        if frame.completed{self.last_frame=Some(frame.clone());}
        Ok(frame)
    }
    fn add_sample(&mut self,rgba8:&[u8])->Result<(),String>{
        if self.is_done(){return Err("RW_GPU_SESSION_ALREADY_COMPLETED".into());}
        let pixels=usize::try_from(u64::from(self.width)*u64::from(self.height))
            .map_err(|_|"RW_GPU_SESSION_SIZE_OVERFLOW")?;
        if rgba8.len()!=pixels*4 {
            return Err("RW_GPU_SESSION_SAMPLE_DIMENSIONS_INVALID".into());
        }
        if self.accum_rgb.is_empty(){self.accum_rgb=vec![0u32;pixels*3];}
        for (dst,src) in self.accum_rgb.chunks_exact_mut(3).zip(rgba8.chunks_exact(4)) {
            for c in 0..3 {dst[c]+=u32::from(src[c]);}
        }
        self.samples+=1;
        Ok(())
    }
    fn image(&self)->Vec<u8>{
        let mut pixels=vec![255u8;self.accum_rgb.len()/3*4];
        for (src,dst) in self.accum_rgb.chunks_exact(3).zip(pixels.chunks_exact_mut(4)) {
            for c in 0..3 {dst[c]=(src[c]/self.samples.max(1)) as u8;}
        }
        pixels
    }
}
#[cfg(test)]
mod tests {
 use super::*;
 fn scene()->Arc<NativeRenderScene>{Arc::new(NativeRenderScene{document_revision:3,
     meshes:vec![],instances:vec![],issues:vec![],geometry_bytes:0,triangle_count:0})}
 #[test] fn accumulation_is_bounded_and_deterministic(){
     let mut s=GpuProgressiveSession::new("dxr",scene(),7,2,1,2).unwrap();
     assert!(s.accum_rgb.is_empty(),"GPU path must not allocate a large CPU accumulator");
     s.add_sample(&[10,20,30,255,100,140,240,255]).unwrap();
     s.add_sample(&[30,40,50,255,200,160,80,255]).unwrap();
     assert!(s.is_done());
     assert_eq!(s.image(),vec![20,30,40,255,150,150,160,255]);
     assert!(s.add_sample(&[0u8;8]).is_err());
 }
 #[test] fn completed_frame_is_cached_and_reset_invalidates_it(){
     let mut s=GpuProgressiveSession::new("dxr",scene(),7,1,1,1).unwrap();
     s.add_sample(&[9,22,40,255]).unwrap();
     let final_frame=GpuSessionFrame{contract:"rw.kernel.gpu.session-frame/1",
         backend_id:"dxr".into(),generation:7,document_revision:3,width:1,height:1,
         samples:1,target_samples:1,completed:true,fence_completed_value:1,
         scene_builds:1,blas_built:1,tlas_builds:1,diagnostic:String::new(),
         shading_mode:"debug",rgba8:s.image(),trace:GpuFrameTrace::default()};
     s.last_frame=Some(final_frame.clone());
     assert_eq!(s.last_frame.as_ref().unwrap().rgba8,final_frame.rgba8);
     // A different view must invalidate the completed frame and start sampling again.
     let view=GpuOrbitView{yaw:0.1,pitch:0.2,zoom:1.0,pan:[0.0,0.0],
         projection:"ortho".into(),width:640.0,height:480.0};
     s.set_orbit_view(view).unwrap();
     assert!(!s.is_done());
     assert!(s.last_frame.is_none());
 }
 #[test] fn orbit_rejects_nonfinite(){
     let good=GpuOrbitView{yaw:0.62,pitch:0.55,zoom:1.0,pan:[0.0,0.0],projection:"ortho".into(),width:800.0,height:600.0};
     assert!(good.validate().is_ok());
     assert!(GpuOrbitView{zoom:f32::NAN,..good.clone()}.validate().is_err());
     assert!(GpuOrbitView{projection:"invalid".into(),..good}.validate().is_err());
 }
 #[test] fn reject_invalid_budget(){
     assert!(GpuProgressiveSession::new("dxr",scene(),1,320,240,33).is_err());
     assert!(GpuProgressiveSession::new("",scene(),1,320,240,8).is_err());
 }
}
