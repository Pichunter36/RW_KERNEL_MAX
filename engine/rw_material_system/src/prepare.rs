//! First executable typed input subset. Deliberately not a complete OpenPBR
//! material: no implicit defaults or BSDF evaluation before NodeDef pin.
use crate::{diagnostic, metric_uv};
use crate::contracts::{Diagnostic, Material, MaterialInput, PinnedTextureRef, Texture};
use crate::contracts::prepared::*;
use crate::resources::{TextureLease, TextureResourceProvider, resolve_texture_dependencies};
use crate::texture::decode_texture;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

fn fail(path:&str, msg:&str)->Diagnostic { diagnostic("MATERIAL_PREPARE_INVALID",path,msg) }
fn semantic(name:&str)->Option<InputSemantic> {crate::surface_profile::existing_input_semantic(name)}
fn components(s:InputSemantic)->usize { if s==InputSemantic::Scalar {1}else{3} }
fn vector(v:&Value,n:usize,path:&str)->Result<[f32;3],Diagnostic> {
    let mut out=[0.0;3];
    let parse=|x:&Value| x.as_f64().filter(|x|x.is_finite()&&x.abs()<=f32::MAX as f64).map(|x|x as f32).ok_or_else(||fail(path,"Expected finite number"));
    if n==1 {out[0]=parse(v)?;}
    else {let a=v.as_array().filter(|a|a.len()==n).ok_or_else(||fail(path,"Expected exact vector arity"))?;for i in 0..n{out[i]=parse(&a[i])?;}}
    Ok(out)
}
fn domain(name:&str,s:InputSemantic,v:[f32;3])->Result<[f32;3],Diagnostic> {
    if s==InputSemantic::TangentNormal {return normalize(v,name);}
    let max=if name=="emission_color"{f32::MAX}else{1.0};
    if v[..components(s)].iter().any(|x|!x.is_finite()||*x<0.0||*x>max){return Err(fail(name,"Input is outside its supported domain"));}
    Ok(v)
}
fn normalize(v:[f32;3],name:&str)->Result<[f32;3],Diagnostic>{
    let len=v.iter().map(|x|f64::from(*x)*f64::from(*x)).sum::<f64>().sqrt();
    if !len.is_finite()||len<1e-8 {return Err(fail(name,"Degenerate normal"));}
    Ok(v.map(|x|(f64::from(x)/len) as f32))
}
fn sampler(v:Option<&Value>,path:&str)->Result<[AddressMode;2],Diagnostic>{
    let Some(v)=v else{return Ok([AddressMode::Repeat;2])};
    let o=v.as_object().ok_or_else(||fail(path,"Expected sampler object"))?;
    if o.keys().any(|k|!matches!(k.as_str(),"wrapU"|"wrapV"|"min"|"mag"|"anisotropy")) || o.get("min").is_some_and(|v|v.as_str()!=Some("linear-mipmap-linear")) || o.get("mag").is_some_and(|v|v.as_str()!=Some("linear")) || o.get("anisotropy").is_some_and(|v|v.as_u64()!=Some(1)) {return Err(fail(path,"Only bilinear/trilinear isotropic sampler is executable"));}
    let wrap=|k:&str|->Result<AddressMode,Diagnostic>{match o.get(k){None=>Ok(AddressMode::Repeat),Some(v)=>match v.as_str(){Some("repeat")=>Ok(AddressMode::Repeat),Some("clamp")=>Ok(AddressMode::Clamp),Some("mirror")=>Ok(AddressMode::Mirror),_=>Err(fail(path,"Unsupported wrap mode"))}}};
    Ok([wrap("wrapU")?,wrap("wrapV")?])
}
/// Import metadata from static PNG header; full decoder validates pixels and CRC.
/// No path access or project mutation. Caller provides explicit color interpretation.
pub fn inspect_png(bytes:&[u8],image_entry:&str,color_encoding:&str,max_working_bytes:usize)->Result<Texture,Diagnostic>{
    if bytes.len()<33||!bytes.starts_with(b"\x89PNG\r\n\x1a\n")||&bytes[8..16]!=b"\0\0\0\x0dIHDR" {return Err(fail("imageEntry","Invalid PNG header"));}
    let width=u32::from_be_bytes(bytes[16..20].try_into().unwrap());
    let height=u32::from_be_bytes(bytes[20..24].try_into().unwrap());
    let bit_depth=bytes[24];
    let channels=match bytes[25]{0=>1,2=>3,4=>2,6=>4,_=>return Err(fail("imageEntry","Unsupported PNG storage"))};
    let t=Texture{contract:"rw.texture/1.0".into(),kind:"image2d".into(),image_entry:image_entry.into(),encoding:"png".into(),width,height,channels,bit_depth,color_encoding:color_encoding.into(),alpha_semantics:if matches!(channels,2|4){"straight"}else{"none"}.into(),orientation:"top-left".into(),extensions:BTreeMap::new()};
    crate::texture::decode_png(bytes,&t,max_working_bytes)?;
    Ok(t)
}
fn image_key(lease:&TextureLease)->Result<String,Diagnostic>{
    let descriptor=serde_json::to_vec(lease.metadata()).map_err(|e|fail("texture",&e.to_string()))?;
    let mut h=Sha256::new();h.update(b"rw.prepared-image/1\0linear-rgba32f-area-mips\0");h.update(lease.entry_sha256().as_bytes());h.update(descriptor);Ok(format!("{:x}",h.finalize()))
}
fn channel_map(v:&str,semantic:InputSemantic,meta:&Texture,name:&str)->Result<[u8;3],Diagnostic>{
    let mut channels=[0u8;3];
    if v.len()!=components(semantic){return Err(fail(name,"Wrong swizzle arity"));}
    if semantic==InputSemantic::TangentNormal && (v!="rgb"||meta.channels<3||meta.color_encoding!="data") {return Err(fail(name,"Normal map requires data RGB +Y"));}
    if semantic==InputSemantic::Color && (meta.color_encoding=="data"||v.contains('a')) {return Err(fail(name,"Color map must be explicitly color encoded RGB"));}
    if semantic==InputSemantic::Scalar&&meta.color_encoding!="data"{return Err(fail(name,"Scalar map must be data encoded"));}
    for (i,c) in v.bytes().enumerate(){channels[i]=match c{b'r'=>0,b'g'=>1,b'b'=>2,b'a' if matches!(meta.channels,2|4)=>3,_=>return Err(fail(name,"Invalid swizzle channel"))};}
    Ok(channels)
}
/// Resolve pinned resources and prepare only the declared input subset. Caller
/// has already resolved binding overrides. The budget bounds retained mips plus
/// the decoder's next working set (encoded bytes have a separate budget).
pub fn prepare_inputs(m:&Material,provider:&dyn TextureResourceProvider,max_encoded_bytes:usize,max_decoded_bytes:usize)->Result<PreparedInputs,Diagnostic>{
    if m.contract!="rw.material/1.0"||m.model!="openpbr_surface"||m.model_version!="1.1.2"||m.profile!="rw.openpbr.surface/1"||m.working_color_space!="linear-srgb"||m.material_id.is_empty()||m.inputs.is_empty()||m.inputs.len()>6||!m.extensions.is_empty(){return Err(fail("profile","Unsupported partial OpenPBR input preparation profile"));}
    // Fail before materializing bytes for unknown input kinds and unused resources.
    let mut parsed=Vec::new();let mut used=BTreeMap::<String,PinnedTextureRef>::new();
    for (name,value) in &m.inputs{
        let sem=semantic(name).ok_or_else(||fail(name,"Input not implemented"))?;
        let input:MaterialInput=serde_json::from_value(value.clone()).map_err(|e|fail(name,&e.to_string()))?;
        match &input{
            MaterialInput::Constant{value}=>{if sem==InputSemantic::TangentNormal{return Err(fail(name,"Normal input requires typed texture"));}domain(name,sem,vector(value,components(sem),name)?)?;},
            MaterialInput::Texture{texture_key,..}=>{let r: PinnedTextureRef=serde_json::from_value(m.textures.get(texture_key).ok_or_else(||fail(name,"Missing texture slot"))?.clone()).map_err(|e|fail(name,&e.to_string()))?;used.insert(texture_key.clone(),r);},
            _=>return Err(fail(name,"Graph execution unavailable")),
        }
        parsed.push((name,sem,input));
    }
    if used.len()!=m.textures.len(){return Err(fail("textures","Unused dependencies are not executable in this subset"));}
    let leases=resolve_texture_dependencies(m,provider,max_encoded_bytes)?;
    let mut images=Vec::<PreparedImage>::new();let mut indexes=BTreeMap::<String,usize>::new();let mut retained=0usize;let mut inputs=Vec::new();
    for (name,sem,input) in parsed {
        let value=match input {
            MaterialInput::Constant{value}=>PreparedValue::Constant(domain(name,sem,vector(&value,components(sem),name)?)?),
            MaterialInput::Texture{texture_key,channels,mapping_slot,factor,bias,sampler:sm}=>{
                let lease=leases.get(&texture_key).ok_or_else(||fail(name,"Missing pinned lease"))?;
                let swizzle=channel_map(&channels,sem,lease.metadata(),name)?;
                if sem==InputSemantic::TangentNormal&&(factor.is_some()||bias.is_some()){return Err(fail(name,"Normal map does not accept ordinary factor/bias"));}
                let f=match factor {Some(v)=>vector(&v,components(sem),name)?,None=>[1.0;3]};
                let b=match bias {Some(v)=>vector(&v,components(sem),name)?,None=>[0.0;3]};
                if sem!=InputSemantic::TangentNormal{
                    let max=if name=="emission_color"{f32::MAX}else{1.0};
                    for c in 0..components(sem){let a=b[c];let end=f[c]+a;if !end.is_finite()||a.min(end)<0.0||a.max(end)>max{return Err(fail(name,"Factor/bias exceeds supported input domain"));}}
                }
                let map=m.mappings.get(&mapping_slot).ok_or_else(||fail(name,"Missing mapping slot"))?;
                let translation=metric_uv(map,[0.0,0.0])?;
                // Form affine matrix directly to avoid cancellation at huge offsets.
                let size=map.repeat_size_m.ok_or_else(||fail(name,"Missing repeat size"))?;let (sin,cos)=map.rotation_rad.unwrap_or(0.0).sin_cos();
                let matrix_direct=[[cos/size[0],-sin/size[0]],[sin/size[1],cos/size[1]]];
                if matrix_direct.iter().flatten().any(|v|!v.is_finite()){return Err(fail(name,"Invalid affine transform"));}
                let wrap=sampler(sm.as_ref(),name)?;
                let key=image_key(lease)?;
                let image_index=if let Some(i)=indexes.get(&key){*i}else{
                    let remaining=max_decoded_bytes.checked_sub(retained).ok_or_else(||fail(name,"Decoded budget exhausted"))?;
                    let levels=decode_texture(lease,remaining)?.into_mip_chain(remaining)?.into_prepared();
                    let size=levels.iter().try_fold(0usize,|sum,m|m.pixels.len().checked_mul(16).and_then(|n|sum.checked_add(n))).ok_or_else(||fail(name,"Mip byte overflow"))?;
                    retained=retained.checked_add(size).filter(|n|*n<=max_decoded_bytes).ok_or_else(||fail(name,"Decoded budget exhausted"))?;
                    let i=images.len();images.push(PreparedImage{identity:key.clone(),interpretation:if lease.metadata().color_encoding=="data"{TextureInterpretation::Data}else{TextureInterpretation::LinearColor},levels});indexes.insert(key,i);i
                };
                PreparedValue::Map(PreparedMap{image_index,uv_set:map.uv_set.unwrap(),matrix:matrix_direct,translation,wrap,channels:swizzle,factor:f,bias:b})
            }
            _=>unreachable!(),
        };
        inputs.push(PreparedInput{name:name.clone(),semantic:sem,value});
    }
    let mut h=Sha256::new();h.update(b"rw.prepared-inputs/1\0");h.update(serde_json::to_vec(m).map_err(|e|fail("material",&e.to_string()))?);h.update(leases.fingerprint().as_bytes());
    Ok(PreparedInputs{material_id:m.material_id.clone(),fingerprint:format!("{:x}",h.finalize()),images,inputs})
}

/// Evaluate one explicit prepared input at metric UV and explicit mip LOD. The
/// caller supplies the requested UV set. Result is linear color, scalar in X,
/// or a normalized tangent-space direction; no lighting/BSDF is evaluated.
pub fn sample_prepared_input(packet:&PreparedInputs,name:&str,uv_set:u32,uv_metric:[f64;2],lod:f64)->Result<[f32;3],Diagnostic>{
    sample_prepared_impl(packet,name,uv_set,uv_metric,lod,None)
}
/// Evaluate project-local strength without modifying canonical prepared inputs.
pub(crate) fn sample_prepared_normal_with_strength(packet:&PreparedInputs,name:&str,uv_set:u32,uv_metric:[f64;2],lod:f64,strength:f32)->Result<[f32;3],Diagnostic>{
    if name!="geometry_normal"||!strength.is_finite()||!(0.0..=1.0).contains(&strength){return Err(fail(name,"Invalid normal strength"));}
    sample_prepared_impl(packet,name,uv_set,uv_metric,lod,Some(strength))
}
fn sample_prepared_impl(packet:&PreparedInputs,name:&str,uv_set:u32,uv_metric:[f64;2],lod:f64,strength:Option<f32>)->Result<[f32;3],Diagnostic>{
    let input=packet.inputs.iter().find(|i|i.name==name).ok_or_else(||fail(name,"Input is not prepared"))?;
    if semantic(name)!=Some(input.semantic)||!lod.is_finite(){return Err(fail(name,"Invalid input or LOD"));}
    match &input.value {
        PreparedValue::Constant(v)=>domain(name,input.semantic,*v),
        PreparedValue::Map(m)=>{
            if m.uv_set!=uv_set||m.channels[..components(input.semantic)].iter().any(|&c|c>3){return Err(fail(name,"Invalid UV set or swizzle"));}
            let image=packet.images.get(m.image_index).filter(|i|!i.levels.is_empty()).ok_or_else(||fail(name,"Missing image"))?;
            let uv=std::array::from_fn(|i|m.matrix[i][0]*uv_metric[0]+m.matrix[i][1]*uv_metric[1]+m.translation[i]);
            let l=lod.clamp(0.0,(image.levels.len()-1) as f64);let lo=l.floor() as usize;let hi=(lo+1).min(image.levels.len()-1);
            let sample=|k:usize|{let p=&image.levels[k];crate::texture::sample_rgba(p.pixels.as_slice(),p.width,p.height,uv,m.wrap[0],m.wrap[1])};
            let a=sample(lo)?;let b=sample(hi)?;let t=(l-lo as f64) as f32;
            let mut v=[0.0f32;3];for c in 0..components(input.semantic){let k=m.channels[c] as usize;let x=a[k]+(b[k]-a[k])*t;v[c]=if input.semantic==InputSemantic::TangentNormal{2.0*x-1.0}else{x*m.factor[c]+m.bias[c]};}
            if input.semantic==InputSemantic::TangentNormal{for axis in 0..2{if m.wrap[axis]==AddressMode::Mirror && uv[axis].floor().rem_euclid(2.0)>=1.0{v[axis]=-v[axis];}}}
            if let Some(s)=strength{
                // Keep Z unmodified, scale XY before normalization. Match the
                // native shared frame's invalid/flat normal fallback.
                v[0]*=s;v[1]*=s;
                if v[2]<0.0||v.iter().map(|x|x*x).sum::<f32>()<1.0e-12||s==0.0{return Ok([0.0,0.0,1.0]);}
            }
            domain(name,input.semantic,v)
        }
    }
}
