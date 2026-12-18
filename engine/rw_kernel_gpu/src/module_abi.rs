//! Narrow C ABI shared with the DXR and future OptiX DLL plugins.
//! Fixed-width members, caller-owned memory, zero opaque COM pointers at this boundary.
//! The ABI is usable by any native host; it has no Tauri/WebView2 types.

pub const GPU_ABI_VERSION: u32 = 1;
pub const GPU_CAP_DEVICE: u32 = 1;
pub const GPU_CAP_DXR: u32 = 2;
pub const GPU_CAP_BLAS_TLAS: u32 = 4;
pub const GPU_CAP_RENDER_FRAME: u32 = 8;
pub const GPU_CAP_OPTIX: u32 = 16;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct GpuProbeV1 {
    pub size: u32,
    pub abi_version: u32,
    pub capability_flags: u32,
    pub dxr_tier: u32,
    pub dedicated_video_memory: u64,
    pub adapter_luid_low: u32,
    pub adapter_luid_high: i32,
    pub adapter_name_utf16: [u16; 128],
    pub diagnostic_ascii: [u8; 256],
}
impl Default for GpuProbeV1 {
    fn default() -> Self {
        Self {size: std::mem::size_of::<Self>() as u32, abi_version: GPU_ABI_VERSION,
            capability_flags: 0, dxr_tier: 0, dedicated_video_memory: 0,
            adapter_luid_low: 0, adapter_luid_high: 0,
            adapter_name_utf16: [0; 128], diagnostic_ascii: [0; 256]}
    }
}
impl GpuProbeV1 {
    pub fn adapter_name(&self) -> String {
        let len = self.adapter_name_utf16.iter().position(|&x|x==0).unwrap_or(128);
        String::from_utf16_lossy(&self.adapter_name_utf16[..len])
    }
    pub fn diagnostic(&self) -> String {
        let len = self.diagnostic_ascii.iter().position(|&x|x==0).unwrap_or(256);
        String::from_utf8_lossy(&self.diagnostic_ascii[..len]).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn c_abi_size_is_stable() {
        assert_eq!(std::mem::size_of::<GpuProbeV1>(), 544);
        assert_eq!(std::mem::align_of::<GpuProbeV1>(), 8);
        assert_eq!(GpuProbeV1::default().abi_version, 1);
    }
}
