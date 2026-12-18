//! GPU-owned staging compiler for the portable material SDK. No active D3D12
//! allocation or shader binding yet. RGBA32F, D3D12 copy footprint alignment.
use rw_material_contracts::prepared::*;
use std::collections::BTreeSet;

#[derive(Clone,Debug,PartialEq,Eq)]
pub struct MipFootprint {pub width:u32,pub height:u32,pub offset:usize,pub row_pitch:usize,pub row_bytes:usize}
#[derive(Clone,Debug)]
pub struct TextureUpload {pub identity:String,pub interpretation:TextureInterpretation,pub levels:Vec<MipFootprint>,pub bytes:Vec<u8>}
#[derive(Clone,Debug)]
pub struct GpuMapInput {pub image_index:u32,pub uv_set:u32,pub matrix:[[f32;2];2],pub translation:[f32;2],pub wrap:[AddressMode;2],pub channels:[u8;3],pub factor:[f32;3],pub bias:[f32;3]}
#[derive(Clone,Debug)]
pub enum GpuInputValue {Constant([f32;3]),Map(GpuMapInput)}
#[derive(Clone,Debug)]
pub struct GpuInput {pub name:String,pub semantic:InputSemantic,pub value:GpuInputValue}
#[derive(Clone,Debug)]
pub struct MaterialTexturePacket {pub material_id:String,pub fingerprint:String,pub images:Vec<TextureUpload>,pub inputs:Vec<GpuInput>}
fn align(v:usize,a:usize)->Result<usize,&'static str>{v.checked_add(a-1).map(|v|v&!(a-1)).ok_or("RW_GPU_TEXTURE_SIZE_OVERFLOW")}
fn valid_hash(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_hexdigit()&&!b.is_ascii_uppercase())}
fn narrow(v:f64)->Result<f32,&'static str>{let x=v as f32;if !x.is_finite()||(v!=0.0&&x==0.0){Err("RW_GPU_TEXTURE_MAPPING_RANGE")}else{Ok(x)}}
fn check_input(i:&PreparedInput,images:&[PreparedImage])->Result<GpuInput,&'static str>{
    let sem=match i.name.as_str(){"base_color"|"emission_color"=>InputSemantic::Color,"base_metalness"|"specular_roughness"|"coat_weight"=>InputSemantic::Scalar,"geometry_normal"=>InputSemantic::TangentNormal,_=>return Err("RW_GPU_TEXTURE_INPUT_UNSUPPORTED")};
    if sem!=i.semantic{return Err("RW_GPU_TEXTURE_INPUT_SEMANTIC");}
    let n=if sem==InputSemantic::Scalar{1}else{3};
    let max=if i.name=="emission_color"{f32::MAX}else{1.0};
    let value=match &i.value{
        PreparedValue::Constant(v)=>{
            if sem==InputSemantic::TangentNormal||v[..n].iter().any(|x|!x.is_finite()||*x<0.0||*x>max){return Err("RW_GPU_TEXTURE_CONSTANT_INVALID");}
            GpuInputValue::Constant(*v)
        }
        PreparedValue::Map(m)=>{
            if m.image_index>=images.len()||m.channels[..n].iter().any(|&c|c>3)||m.factor.iter().chain(m.bias.iter()).any(|x|!x.is_finite()){return Err("RW_GPU_TEXTURE_MAP_INVALID");}
            let expected=if sem==InputSemantic::Color{TextureInterpretation::LinearColor}else{TextureInterpretation::Data};
            if images[m.image_index].interpretation!=expected{return Err("RW_GPU_TEXTURE_INTERPRETATION_INVALID");}
            if sem==InputSemantic::TangentNormal&&(m.channels!=[0,1,2]||m.factor!=[1.0;3]||m.bias!=[0.0;3]){return Err("RW_GPU_TEXTURE_NORMAL_INVALID");}
            if sem!=InputSemantic::TangentNormal {
                // Conservative bound across all normalized texels, including mips.
                for c in 0..n {let a=m.bias[c];let b=m.factor[c]+a;if !b.is_finite()||a.min(b)<0.0||a.max(b)>max{return Err("RW_GPU_TEXTURE_FACTOR_DOMAIN");}}
            }
            let matrix=[[narrow(m.matrix[0][0])?,narrow(m.matrix[0][1])?],[narrow(m.matrix[1][0])?,narrow(m.matrix[1][1])?]];
            let det=f64::from(matrix[0][0])*f64::from(matrix[1][1])-f64::from(matrix[0][1])*f64::from(matrix[1][0]);
            if det==0.0||!det.is_finite(){return Err("RW_GPU_TEXTURE_MAPPING_SINGULAR");}
            let translation=[narrow(m.translation[0])?,narrow(m.translation[1])?];
            GpuInputValue::Map(GpuMapInput{image_index:u32::try_from(m.image_index).map_err(|_|"RW_GPU_TEXTURE_INDEX_RANGE")?,uv_set:m.uv_set,matrix,translation,wrap:m.wrap,channels:m.channels,factor:m.factor,bias:m.bias})
        }
    };
    Ok(GpuInput{name:i.name.clone(),semantic:sem,value})
}
/// Validates the complete packet and total upload budget before any staging
/// allocations. Each texture gets its own copy buffer; padding is zeroed.
/// The native owner must still compare the actual GetCopyableFootprints and
/// own resource creation, descriptor views, state transitions and fence life.
pub fn compile_texture_packet(src:&PreparedInputs,max_upload_bytes:usize)->Result<MaterialTexturePacket,&'static str>{
    if src.material_id.is_empty()||!valid_hash(&src.fingerprint)||src.images.len()>6||src.inputs.is_empty()||src.inputs.len()>6{return Err("RW_GPU_TEXTURE_PACKET_INVALID");}
    let mut names=BTreeSet::new();let mut used=BTreeSet::new();let mut inputs=Vec::new();
    for i in &src.inputs{
        if !names.insert(i.name.as_str()){return Err("RW_GPU_TEXTURE_INPUT_DUPLICATE");}
        if let PreparedValue::Map(m)=&i.value{used.insert(m.image_index);}
        inputs.push(check_input(i,&src.images)?);
    }
    if used.len()!=src.images.len(){return Err("RW_GPU_TEXTURE_UNUSED_IMAGE");}
    let mut seen=BTreeSet::new();let mut layouts=Vec::new();let mut total=0usize;
    for image in &src.images{
        if !valid_hash(&image.identity)||!seen.insert(image.identity.as_str())||image.levels.is_empty()||image.levels.len()>15{return Err("RW_GPU_TEXTURE_IMAGE_INVALID");}
        let mut w=image.levels[0].width;let mut h=image.levels[0].height;
        if w==0||h==0||w>16384||h>16384{return Err("RW_GPU_TEXTURE_EXTENT_INVALID");}
        let mut size=0usize;let mut fps=Vec::new();
        for (index,l) in image.levels.iter().enumerate(){
            let count=(w as usize).checked_mul(h as usize).ok_or("RW_GPU_TEXTURE_SIZE_OVERFLOW")?;
            if l.width!=w||l.height!=h||l.pixels.len()!=count{return Err("RW_GPU_TEXTURE_MIP_LAYOUT");}
            if l.pixels.iter().flatten().any(|x|!x.is_finite()||*x<0.0||*x>1.0){return Err("RW_GPU_TEXTURE_TEXEL_RANGE");}
            let row_bytes=(w as usize).checked_mul(16).ok_or("RW_GPU_TEXTURE_SIZE_OVERFLOW")?;
            let row_pitch=align(row_bytes,256)?;let offset=align(size,512)?;
            size=offset.checked_add(row_pitch.checked_mul(h as usize).ok_or("RW_GPU_TEXTURE_SIZE_OVERFLOW")?).ok_or("RW_GPU_TEXTURE_SIZE_OVERFLOW")?;
            fps.push(MipFootprint{width:w,height:h,offset,row_pitch,row_bytes});
            if w==1&&h==1 {if index+1!=image.levels.len(){return Err("RW_GPU_TEXTURE_MIP_LAYOUT");}}
            else if index+1==image.levels.len(){return Err("RW_GPU_TEXTURE_MIP_INCOMPLETE");}
            w=(w/2).max(1);h=(h/2).max(1);
        }
        total=total.checked_add(size).filter(|n|*n<=max_upload_bytes).ok_or("RW_GPU_TEXTURE_UPLOAD_BUDGET")?;
        layouts.push((fps,size));
    }
    let mut images=Vec::new();
    for (image,(levels,size)) in src.images.iter().zip(layouts){
        let mut bytes=Vec::new();bytes.try_reserve_exact(size).map_err(|_|"RW_GPU_TEXTURE_ALLOCATION_FAILED")?;bytes.resize(size,0);
        for (m,f) in image.levels.iter().zip(&levels){
            for (y,row) in m.pixels.chunks_exact(m.width as usize).enumerate(){
                for (x,rgba) in row.iter().enumerate(){for (c,v) in rgba.iter().enumerate(){
                    let at=f.offset+y*f.row_pitch+x*16+c*4;bytes[at..at+4].copy_from_slice(&v.to_le_bytes());
                }}
            }
        }
        images.push(TextureUpload{identity:image.identity.clone(),interpretation:image.interpretation,levels,bytes});
    }
    Ok(MaterialTexturePacket{material_id:src.material_id.clone(),fingerprint:src.fingerprint.clone(),images,inputs})
}
