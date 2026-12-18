//! Renderer-neutral binary RGBA frame transport, RW_GPU_FRAME_BINARY_0.1.
//! No Tauri, D3D12, Windows or editor-specific types are referenced here.
//! Packet = magic[8] + metadata_len(u32 little-endian) + rgba_len(u32 LE)
//!        + JSON metadata (bounded, excludes pixel array) + raw RGBA8 bytes.
use serde::{Serialize,Deserialize};
use crate::progressive_session::{GpuSessionFrame,GpuFrameTrace};

pub const BINARY_FRAME_MAGIC:&[u8;8]=b"RWGPFRM1";
pub const BINARY_FRAME_CONTRACT:&str="rw.kernel.gpu.frame-binary/1";
pub const MAX_BINARY_METADATA_BYTES:usize=16_384;

#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct BinaryFrameMetadata {
    pub contract:String,
    pub frame_contract:String,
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
    pub shading_mode:String,
    pub trace:GpuFrameTrace,
}
impl BinaryFrameMetadata {
    pub fn from_frame(f:&GpuSessionFrame)->Self{
        Self{contract:BINARY_FRAME_CONTRACT.into(),frame_contract:f.contract.into(),
            backend_id:f.backend_id.clone(),generation:f.generation,
            document_revision:f.document_revision,width:f.width,height:f.height,
            samples:f.samples,target_samples:f.target_samples,completed:f.completed,
            fence_completed_value:f.fence_completed_value,scene_builds:f.scene_builds,
            blas_built:f.blas_built,tlas_builds:f.tlas_builds,
            diagnostic:f.diagnostic.clone(),shading_mode:f.shading_mode.into(),
            trace:f.trace.clone()}
    }
    pub fn validate(&self,pixel_len:usize)->Result<(),String>{
        let expected=u64::from(self.width)*u64::from(self.height)*4;
        if self.contract!=BINARY_FRAME_CONTRACT||self.frame_contract!="rw.kernel.gpu.session-frame/1"
            ||self.width==0||self.height==0||self.width>2048||self.height>2048
            ||expected>8_294_400||expected!=pixel_len as u64||self.backend_id.is_empty()
            ||self.generation==0||self.samples==0||self.target_samples==0
            ||self.samples>self.target_samples||self.target_samples>32{
            return Err("RW_GPU_BINARY_FRAME_METADATA_INVALID".into());
        }
        Ok(())
    }
}
/// Called by host adapters only at the presentation boundary. The renderer is
/// oblivious to whether the bytes travel via Tauri IPC, socket, file or stream.
pub fn encode_binary_frame(frame:&GpuSessionFrame)->Result<Vec<u8>,String>{
    let meta=BinaryFrameMetadata::from_frame(frame);
    meta.validate(frame.rgba8.len())?;
    let metadata=serde_json::to_vec(&meta).map_err(|_|"RW_GPU_BINARY_FRAME_METADATA_ENCODE")?;
    if metadata.len()>MAX_BINARY_METADATA_BYTES{return Err("RW_GPU_BINARY_FRAME_METADATA_TOO_LARGE".into());}
    let rgba_len=u32::try_from(frame.rgba8.len()).map_err(|_|"RW_GPU_BINARY_FRAME_OVERFLOW")?;
    let metadata_len=u32::try_from(metadata.len()).map_err(|_|"RW_GPU_BINARY_FRAME_OVERFLOW")?;
    let mut out=Vec::with_capacity(16+metadata.len()+frame.rgba8.len());
    out.extend_from_slice(BINARY_FRAME_MAGIC);
    out.extend_from_slice(&metadata_len.to_le_bytes());
    out.extend_from_slice(&rgba_len.to_le_bytes());
    out.extend_from_slice(&metadata);
    out.extend_from_slice(&frame.rgba8);
    Ok(out)
}
/// Independent validator for fixtures, other clients and byte-level regression.
pub fn decode_binary_frame(data:&[u8])->Result<(BinaryFrameMetadata,&[u8]),String>{
    if data.len()<16||&data[..8]!=BINARY_FRAME_MAGIC{return Err("RW_GPU_BINARY_FRAME_HEADER_INVALID".into());}
    let meta_len=u32::from_le_bytes(data[8..12].try_into().map_err(|_|"RW_GPU_BINARY_FRAME_HEADER_INVALID")?) as usize;
    let rgba_len=u32::from_le_bytes(data[12..16].try_into().map_err(|_|"RW_GPU_BINARY_FRAME_HEADER_INVALID")?) as usize;
    if meta_len==0||meta_len>MAX_BINARY_METADATA_BYTES||data.len()!=16usize.saturating_add(meta_len).saturating_add(rgba_len){
        return Err("RW_GPU_BINARY_FRAME_LENGTH_INVALID".into());
    }
    let meta:BinaryFrameMetadata=serde_json::from_slice(&data[16..16+meta_len])
        .map_err(|_|"RW_GPU_BINARY_FRAME_METADATA_DECODE")?;
    meta.validate(rgba_len)?;
    Ok((meta,&data[16+meta_len..]))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]fn frame_binary_roundtrip_and_length_rejection(){
        let f=GpuSessionFrame{contract:"rw.kernel.gpu.session-frame/1",backend_id:"dxr".into(),
            generation:1,document_revision:2,width:2,height:1,samples:1,target_samples:16,
            completed:false,fence_completed_value:1,scene_builds:1,blas_built:1,tlas_builds:1,
            diagnostic:"OK".into(),shading_mode:"pbr-lights",rgba8:vec![1,2,3,255,4,5,6,255],
            trace:GpuFrameTrace::default()};
        let bytes=encode_binary_frame(&f).unwrap();
        let (metadata,pixels)=decode_binary_frame(&bytes).unwrap();
        assert_eq!(metadata.width,2);assert_eq!(pixels,&f.rgba8);
        let mut bad=bytes.clone();bad[12]=0;
        assert!(decode_binary_frame(&bad).is_err());
        assert!(decode_binary_frame(&bytes[..bytes.len()-1]).is_err());
    }
}
