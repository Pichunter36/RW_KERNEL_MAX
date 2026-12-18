//! TX.4B strict RW DDS DX10 pair. No filesystem, cache, source admission, or GPU IO.
use crate::compiled_texture::{sha256, AlphaPolicy, ArtifactBudget, ArtifactDescriptor,
    CompileRequest, CompiledTextureArtifact, Hash256, DESCRIPTOR_VERSION};
use crate::typed_texture::{plan_layout, MipLayout, TextureFormat, TextureHeader, TextureResult, CARRIER_VERSION};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const DDS_HEADER_BYTES: usize = 148;
pub const MAX_SIDECAR_BYTES: usize = 32 * 1024;
pub const SIDECAR_CONTRACT: &str = "rw.texture.ddsArtifact/1";

/// DXGI wire values, NOT internal registry IDs. No typeless aliases.
pub fn dxgi_format(format: TextureFormat) -> u32 {
    use TextureFormat::*;
    match format {
        R8Unorm=>61, Rg8Unorm=>49, Rgba8Unorm=>28, Rgba8Srgb=>29,
        R16Unorm=>56, Rg16Unorm=>35, R16Float=>54, R32Float=>41,
        Rgba16Float=>10, Rgba32Float=>2, Bc4Unorm=>80, Bc5Unorm=>83,
        Bc7Unorm=>98, Bc7Srgb=>99,
    }
}
fn put(h: &mut [u8], offset: usize, value: u32) {
    h[offset..offset+4].copy_from_slice(&value.to_le_bytes());
}
fn header(req: &CompileRequest, mips: &[MipLayout]) -> TextureResult<[u8; DDS_HEADER_BYTES]> {
    let top = mips.first().ok_or("RW_TX_DDS_MIP_COUNT")?;
    let bc = req.format.block_extent() > 1;
    let mut h = [0; DDS_HEADER_BYTES];
    h[..4].copy_from_slice(b"DDS ");
    put(&mut h,4,124);
    // CAPS | HEIGHT | WIDTH | PIXELFORMAT, plus PITCH or LINEARSIZE.
    put(&mut h,8,0x1007 | (if bc {0x80000} else {8}) | (if mips.len()>1 {0x20000} else {0}));
    put(&mut h,12,req.height); put(&mut h,16,req.width);
    put(&mut h,20,u32::try_from(if bc {top.byte_count} else {top.row_bytes}).map_err(|_|"RW_TX_DDS_SIZE")?);
    put(&mut h,28,mips.len() as u32);
    put(&mut h,76,32); put(&mut h,80,4); h[84..88].copy_from_slice(b"DX10");
    put(&mut h,108,0x1000 | (if mips.len()>1 {0x400008} else {0}));
    put(&mut h,128,dxgi_format(req.format)); put(&mut h,132,3); // TEXTURE2D
    put(&mut h,140,1); // arraySize
    // None does NOT certify byte-exact opaque alpha (RC235 quality review).
    // Unknown avoids falsely advertising DDS_ALPHA_MODE_OPAQUE.
    put(&mut h,144,match req.alpha {AlphaPolicy::None=>0,AlphaPolicy::Straight|AlphaPolicy::Cutout=>1,AlphaPolicy::Data=>4});
    Ok(h)
}
fn hex(bytes: &[u8]) -> String {
    const HEX: &[u8;16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len()*2);
    for &b in bytes {out.push(HEX[(b>>4) as usize] as char);out.push(HEX[(b&15) as usize] as char);}
    out
}
fn dds_hash(header: &[u8], payload: &[u8]) -> Hash256 {
    let mut h = Sha256::new(); h.update(header);h.update(payload);h.finalize().into()
}
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
struct WireMip {
    level:u32, width:u32, height:u32, row_count:u32, offset:u64, row_bytes:u64, byte_count:u64,
}
impl From<&MipLayout> for WireMip {
    fn from(m:&MipLayout)->Self { Self{level:m.level,width:m.width,height:m.height,row_count:m.row_count,
        offset:m.offset,row_bytes:m.row_bytes,byte_count:m.byte_count} }
}
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
struct Sidecar {
    contract:String, descriptor_version:u32, carrier_version:u32, compile_key:String,
    canonical_request_hex:String, payload_sha256:String, dds_sha256:String,
    prepared_identity:String, width:u32, height:u32, format:u32, dxgi_format:u32,
    encoding:u32, semantic:u8, alpha_policy:u8, profile:u8, encoder_id:String,
    encoder_build_sha256:String, payload_bytes:u64, mips:Vec<WireMip>,
}
fn sidecar(req:&CompileRequest, mips:&[MipLayout], payload_len:u64, payload_sha:Hash256, dds_sha:Hash256)->TextureResult<Sidecar> {
    let canonical = req.canonical_bytes()?;
    Ok(Sidecar{contract:SIDECAR_CONTRACT.into(),descriptor_version:DESCRIPTOR_VERSION,carrier_version:CARRIER_VERSION,
        compile_key:hex(&sha256(&canonical)),canonical_request_hex:hex(&canonical),payload_sha256:hex(&payload_sha),dds_sha256:hex(&dds_sha),
        prepared_identity:hex(&req.prepared_identity),width:req.width,height:req.height,format:req.format as u32,
        dxgi_format:dxgi_format(req.format),encoding:req.encoding as u32,semantic:req.semantic as u8,alpha_policy:req.alpha as u8,
        profile:req.profile as u8,encoder_id:req.encoder.kind.id().into(),encoder_build_sha256:hex(&req.encoder.build_sha256),
        payload_bytes:payload_len,mips:mips.iter().map(WireMip::from).collect()})
}
/// Small owned header/metadata and borrowed payload, suitable for streaming to CAS later.
pub struct DdsArtifactView<'a> {
    pub header: [u8; DDS_HEADER_BYTES],
    pub payload: &'a [u8],
    pub sidecar_json: Vec<u8>,
}
pub fn encode_dds(artifact: &CompiledTextureArtifact) -> TextureResult<DdsArtifactView<'_>> {
    let req = artifact.request();let d = artifact.descriptor();let payload = artifact.payload();
    let h = header(req,&d.mips)?;
    let s = sidecar(req,&d.mips,d.header.payload_bytes,d.payload_sha256,dds_hash(&h,payload))?;
    let json = serde_json::to_vec_pretty(&s).map_err(|_|"RW_TX_DDS_SIDECAR_JSON")?;
    if json.len()>MAX_SIDECAR_BYTES {return Err("RW_TX_DDS_SIDECAR_SIZE");}
    Ok(DdsArtifactView{header:h,payload,sidecar_json:json})
}
/// Strictly read *our* canonical DDS pair against an independently supplied request.
/// No arbitrary DDS import. Bounds checked before hashing or moving payload.
/// Takes ownership of DDS bytes, strips the fixed prefix in-place, then delegates
/// semantic validation to TX.4A. The incoming Vec allocation is caller-owned.
pub fn decode_dds(request: CompileRequest, mut dds: Vec<u8>, metadata: &[u8], budget: ArtifactBudget) -> TextureResult<CompiledTextureArtifact> {
    request.compile_key()?;
    if metadata.len()>MAX_SIDECAR_BYTES {return Err("RW_TX_DDS_SIDECAR_SIZE");}
    let layout = plan_layout(request.format,request.width,request.height,budget.max_tight,budget.max_copy)?;
    let expected_len = usize::try_from(layout.tight_bytes).ok().and_then(|n|n.checked_add(DDS_HEADER_BYTES)).ok_or("RW_TX_DDS_SIZE")?;
    if dds.len()!=expected_len {return Err("RW_TX_DDS_SIZE");}
    let h = header(&request,&layout.mips)?;
    if dds[..DDS_HEADER_BYTES]!=h[..] {return Err("RW_TX_DDS_HEADER_MISMATCH");}
    let actual:Sidecar=serde_json::from_slice(metadata).map_err(|_|"RW_TX_DDS_SIDECAR_JSON")?;
    let payload_sha=sha256(&dds[DDS_HEADER_BYTES..]);
    let expected=sidecar(&request,&layout.mips,layout.tight_bytes,payload_sha,sha256(&dds))?;
    if actual!=expected {return Err("RW_TX_DDS_SIDECAR_MISMATCH");}
    let desc=ArtifactDescriptor{version:DESCRIPTOR_VERSION,compile_key:request.compile_key()?,payload_sha256:payload_sha,
        header:TextureHeader{version:CARRIER_VERSION,struct_size:72,format:request.format as u32,encoding:request.encoding as u32,
            width:request.width,height:request.height,mip_count:layout.mips.len() as u32,reserved:0,payload_bytes:layout.tight_bytes,
            source_identity:request.prepared_identity},mips:layout.mips};
    dds.copy_within(DDS_HEADER_BYTES..,0);dds.truncate(expected_len-DDS_HEADER_BYTES);
    CompiledTextureArtifact::from_verified_parts(request,desc,dds,budget)
}
