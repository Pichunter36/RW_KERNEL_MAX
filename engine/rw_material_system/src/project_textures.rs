//! Project-local, immutable PNG assets. This storage adapter is independent of
//! Tauri/Pilot and is not a global resource-registry implementation.
use crate::{diagnostic, contracts::{Diagnostic, Material, Mapping, Texture, PinnedTextureRef, ResourceScope}, resources::{TexturePayload, TextureResourceProvider}, prepare::{inspect_png,prepare_inputs}};
use crate::contracts::prepared::PreparedInputs;
use base64::{Engine as _,engine::general_purpose::STANDARD};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::{collections::{BTreeMap,BTreeSet},sync::Arc};
pub const MAX_ENCODED_BYTES:usize=256*1024;
pub const MAX_PROJECT_BYTES:usize=512*1024;
pub const MAX_EXTENT:u32=1024;
const MAX_WORKING:usize=96*1024*1024;
fn fail(s:&str)->Diagnostic{diagnostic("PROJECT_TEXTURE_INVALID","textureDrafts",s)}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ProjectTextureAsset {pub id:String,pub image_sha256:String,pub descriptor:Texture,
    #[serde(default,skip_serializing_if="Option::is_none",deserialize_with="deserialize_png_source")]
    pub data_base64:Option<String>,
    #[serde(default,skip_serializing_if="Option::is_none",deserialize_with="deserialize_workspace_source")]
    pub workspace_source:Option<WorkspaceTextureSource>,
    #[serde(default,skip_serializing_if="Option::is_none",deserialize_with="deserialize_png_source")]
    pub library_follow:Option<String>,
    #[serde(default,skip_serializing_if="Option::is_none",deserialize_with="deserialize_png_source")]
    pub display_name:Option<String>,
    #[serde(default,skip_serializing_if="Option::is_none",deserialize_with="deserialize_png_source")]
    pub folder_id:Option<String>}
/// Exact authoring origin, not a Pilot Resource reference. Runtime asset is a
/// verified materialization; document persistence omits its derived PNG bytes.
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct WorkspaceTextureSource {pub bundle_key:String,pub output:String,pub semantic:String,pub encoding:String}
fn deserialize_png_source<'de,D:serde::Deserializer<'de>>(d:D)->Result<Option<String>,D::Error>{String::deserialize(d).map(Some)}
fn deserialize_workspace_source<'de,D:serde::Deserializer<'de>>(d:D)->Result<Option<WorkspaceTextureSource>,D::Error>{WorkspaceTextureSource::deserialize(d).map(Some)}
/// Original imported PNG metadata, separate from generated output encodings.
/// Shared interpretation for source receipts and the compiler lease descriptor.
pub fn imported_png_format(semantic:&str,encoding:&str)->Option<(&'static str,u8,u8)> {
    let color=match semantic {"importColor"=>"srgb","importData"=>"data",_=>return None};
    let (depth,channels)=encoding.strip_prefix("png")?.split_once(".c")?;
    let depth=match depth{"8"=>8,"16"=>16,_=>return None};
    let channels=match channels{"1"=>1,"2"=>2,"3"=>3,"4"=>4,_=>return None};
    Some((color,channels,depth))
}
pub fn imported_png_allows(semantic:&str,encoding:&str,input:&str,channels:&str)->bool {
    let Some((color,count,_))=imported_png_format(semantic,encoding) else{return false};
    match input {
        "base_color"|"emission_color"=>color=="srgb"&&channels=="rgb",
        "geometry_normal"=>color=="data"&&count>=3&&channels=="rgb",
        "base_metalness"|"specular_roughness"|"coat_weight"=>color=="data"&&match channels{"r"=>true,"g"|"b"=>count>=3,"a"=>matches!(count,2|4),_=>false},
        _=>false,
    }
}
impl WorkspaceTextureSource {
    pub fn allows(&self,input:&str,channels:&str)->bool{
        crate::source_system::supports_material_input(&self.semantic,&self.encoding,input,channels)
    }
    fn format(&self)->Result<(&'static str,u8,u8),Diagnostic>{
        let mut output=self.output.bytes();
        if self.bundle_key.len()!=64||!self.bundle_key.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))||self.output.len()>64||!output.next().is_some_and(|b|b.is_ascii_alphabetic())||!output.all(|b|b.is_ascii_alphanumeric()||b"_.-".contains(&b)){return Err(fail("Invalid workspace source identity"));}
        if let Some(fmt)=imported_png_format(&self.semantic,&self.encoding){return Ok(fmt);}
        match (self.semantic.as_str(),self.encoding.as_str()){
            ("baseColor"|"color"|"emissionColor","srgb8.rgb")=>Ok(("srgb",3,8)),
            ("colorAlpha","srgb8.rgba")=>Ok(("srgb",4,8)),
            ("normalTS","normal8.rgb")|("packedData","data8.rgb")=>Ok(("data",3,8)),
            ("roughness"|"metalness"|"coat"|"data","data8.r")=>Ok(("data",1,8)),
            _=>Err(fail("Unsupported workspace source semantic/encoding")),
        }
    }
    /// Logical scene asset ID, independent of the current immutable source.
    /// Source integrity is checked separately using the full canonical receipt.
    pub fn accepts_logical_id(&self,id:&str)->bool{
        let Ok((color,_,_))=self.format() else{return false};
        let Some(token)=id.strip_prefix("texw_").and_then(|v|v.strip_suffix(if color=="srgb"{"_srgb"}else{"_data"})) else{return false};
        token.len()==64&&token.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))
    }
    /// Structural receipt admission only. A matching shape or logical ID is
    /// not proof of authorization or equality to the referenced resource.
    pub fn validate_receipt(&self,id:&str,image_sha256:&str,t:&Texture)->Result<(),Diagnostic>{
        let (color,channels,depth)=self.format()?;
        crate::validate_texture_metadata(t)?;
        if !self.accepts_logical_id(id)||image_sha256.len()!=64||!image_sha256.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))||t.width>4096||t.height>4096||t.image_entry!="image.png"||t.encoding!="png"||t.color_encoding!=color||t.channels!=channels||t.bit_depth!=depth||t.alpha_semantics!=(if matches!(channels,2|4){"straight"}else{"none"}){return Err(fail("Workspace source receipt invalid"));}
        Ok(())
    }
    pub fn asset_id(&self)->Result<String,Diagnostic>{
        let (color,_,_)=self.format()?;
        let mut digest=Sha256::new();digest.update(b"rw.workspace.texture/1\0");digest.update(self.bundle_key.as_bytes());digest.update(b"\0");digest.update(self.output.as_bytes());
        Ok(format!("texw_{:x}_{color}",digest.finalize()))
    }
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ProjectTextureBinding {pub material_id:String,pub input:String,pub asset_id:String,pub channels:String,pub repeat_mm:f64,
    #[serde(default,skip_serializing_if="Option::is_none",deserialize_with="deserialize_repeat_v")]
    pub repeat_v_mm:Option<f64>,
    #[serde(default,skip_serializing_if="Option::is_none",deserialize_with="deserialize_mapping_set")]
    pub mapping_set:Option<String>,
    #[serde(default,skip_serializing_if="Option::is_none",deserialize_with="deserialize_value_transform")]
    pub value_transform:Option<TextureValueTransform>,
    #[serde(default,skip_serializing_if="Option::is_none",deserialize_with="deserialize_normal_strength")]
    pub normal_strength:Option<f64>,
    #[serde(default,skip_serializing_if="Option::is_none",deserialize_with="deserialize_uv_transform")]
    pub uv_transform:Option<TextureUvTransform>,
    #[serde(default,skip_serializing_if="Option::is_none",deserialize_with="deserialize_address_mode")]
    pub address_mode:Option<TextureAddressMode>}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="lowercase")]
pub enum TextureAddressMode{Clamp,Mirror}
impl TextureAddressMode{pub fn native_code(self)->u32{match self{Self::Clamp=>1,Self::Mirror=>2}}}
fn deserialize_repeat_v<'de,D:serde::Deserializer<'de>>(d:D)->Result<Option<f64>,D::Error>{f64::deserialize(d).map(Some)}
impl ProjectTextureBinding {
    pub fn repeat_v(&self)->f64{self.repeat_v_mm.unwrap_or(self.repeat_mm)}
    /// Same native mapping admission for persisted Workspace sources and
    /// transient direct/preview ingress, before any resource acquisition.
    pub fn validate_workspace_mapping(&self)->Result<(),Diagnostic>{
        if !self.repeat_mm.is_finite()||!(1.0..=10000.0).contains(&self.repeat_mm)||self.repeat_v_mm.is_some_and(|v|!v.is_finite()||!(1.0..=10000.0).contains(&v)||v==self.repeat_mm){return Err(fail("Invalid workspace binding or repeat size"));}
        validate_normal_strength(&self.input,self.normal_strength)?;
        if let Some(t)=self.uv_transform{t.validate()?;}
        if let Some(t)=self.value_transform{t.coefficients(&self.input)?;}
        if self.mapping_set.as_deref().is_some_and(|m|m!="shared"){return Err(fail("Invalid shared mapping parameters"));}
        Ok(())
    }
}
fn deserialize_address_mode<'de,D:serde::Deserializer<'de>>(d:D)->Result<Option<TextureAddressMode>,D::Error>{TextureAddressMode::deserialize(d).map(Some)}
#[derive(Clone,Copy,Debug,Default,PartialEq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct TextureUvTransform{pub rotation_deg:f64,pub offset_u:f64,pub offset_v:f64}
fn deserialize_uv_transform<'de,D:serde::Deserializer<'de>>(d:D)->Result<Option<TextureUvTransform>,D::Error>{TextureUvTransform::deserialize(d).map(Some)}
impl TextureUvTransform {
    pub fn validate(self)->Result<(),Diagnostic>{
        if !self.rotation_deg.is_finite()||self.rotation_deg.abs()>180.0||![self.offset_u,self.offset_v].iter().all(|v|v.is_finite()&&v.abs()<=1.0)||self==Self::default(){return Err(fail("Invalid or identity UV transform"));} Ok(())
    }
    // Canonical metric mapping adds offset before rotation. Convert from
    // authored post-rotation texture cycles using inverse rotation.
    pub fn metric_offset(self,repeat_m:f64)->[f64;2]{let (s,c)=self.rotation_deg.to_radians().sin_cos();[repeat_m*(c*self.offset_u+s*self.offset_v),repeat_m*(-s*self.offset_u+c*self.offset_v)]}
    /// S200: convert post-rotation cycle offsets for independent metric axes.
    /// Used by explicit project binding axes and CPU input inspection.
    pub fn metric_offset_axes(self,repeat_m:[f64;2])->Result<[f64;2],Diagnostic>{
        if !repeat_m.iter().all(|v|v.is_finite()&&(0.001..=10.0).contains(v)) {return Err(fail("Invalid axis repeat size"));}
        if self!=Self::default(){self.validate()?;}
        if repeat_m[0]==repeat_m[1]{return Ok(self.metric_offset(repeat_m[0]));}
        let (s,c)=self.rotation_deg.to_radians().sin_cos();
        let u=repeat_m[0]*self.offset_u;let v=repeat_m[1]*self.offset_v;
        Ok([c*u+s*v,-s*u+c*v])
    }
}
fn deserialize_normal_strength<'de,D:serde::Deserializer<'de>>(d:D)->Result<Option<f64>,D::Error>{f64::deserialize(d).map(Some)}
/// Absent is identity; stored identity and non-normal bindings are rejected.
pub fn validate_normal_strength(input:&str,strength:Option<f64>)->Result<(),Diagnostic>{
    if let Some(s)=strength{if input!="geometry_normal"||!s.is_finite()||!(0.0..1.0).contains(&s){return Err(fail("Invalid or identity normal strength"));}}
    Ok(())
}
#[derive(Clone,Copy,Debug,PartialEq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct TextureValueTransform {pub factor:f64,pub bias:f64,pub invert:bool}
fn deserialize_value_transform<'de,D:serde::Deserializer<'de>>(d:D)->Result<Option<TextureValueTransform>,D::Error>{TextureValueTransform::deserialize(d).map(Some)}
impl TextureValueTransform {
    pub fn coefficients(self,input:&str)->Result<(f32,f32),Diagnostic>{
        if !matches!(input,"base_color"|"base_metalness"|"specular_roughness"|"coat_weight"|"emission_color")||!self.factor.is_finite()||!self.bias.is_finite()||self.factor<0.0||self.bias<0.0||self.factor+self.bias>1.0||(self.factor==1.0&&self.bias==0.0&&!self.invert){return Err(fail("Invalid or identity map value transform"));}
        let f=self.factor as f32;let b=self.bias as f32;
        Ok(if self.invert{(-f,(self.factor+self.bias) as f32)}else{(f,b)})
    }
}
fn deserialize_mapping_set<'de,D:serde::Deserializer<'de>>(deserializer:D)->Result<Option<String>,D::Error>{String::deserialize(deserializer).map(Some)}
#[derive(Clone,Debug,Default,PartialEq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ProjectTextureDrafts {pub assets:Vec<ProjectTextureAsset>,pub bindings:Vec<ProjectTextureBinding>,
 #[serde(default,skip_serializing_if="Vec::is_empty")] pub scene_sets:Vec<String>}
fn interpretation(input:&str,channels:&str)->Result<&'static str,Diagnostic>{
    match input {
        "base_color"|"emission_color" if channels=="rgb"=>Ok("srgb"),
        "base_metalness"|"specular_roughness"|"coat_weight" if matches!(channels,"r"|"g"|"b"|"a")=>Ok("data"),
        "geometry_normal" if channels=="rgb"=>Ok("data"),
        _=>Err(fail("Unsupported map/channel")),
    }
}
fn decode_base64(s:&str)->Result<Vec<u8>,Diagnostic>{
    if s.is_empty()||s.len()>((MAX_ENCODED_BYTES+2)/3)*4{return Err(fail("PNG exceeds encoded budget"));}
    let bytes=STANDARD.decode(s).map_err(|_|fail("Invalid base64"))?;
    if bytes.is_empty()||bytes.len()>MAX_ENCODED_BYTES||STANDARD.encode(&bytes)!=s{return Err(fail("Noncanonical or oversized PNG"));}
    Ok(bytes)
}
fn asset_from_bytes(bytes:&[u8],color:&str)->Result<ProjectTextureAsset,Diagnostic>{
    if bytes.len()<33||bytes.len()>MAX_ENCODED_BYTES{return Err(fail("PNG size limit"));}
    let w=u32::from_be_bytes(bytes[16..20].try_into().unwrap());let h=u32::from_be_bytes(bytes[20..24].try_into().unwrap());
    if w==0||h==0||w>MAX_EXTENT||h>MAX_EXTENT{return Err(fail("PNG extent must be <=1024 per side"));}
    let hash=format!("{:x}",Sha256::digest(bytes));
    let id=format!("tex_{}_{}",hash,color);
    let descriptor=inspect_png(bytes,"image.png",color,MAX_WORKING)?;
    Ok(ProjectTextureAsset{id,image_sha256:hash,descriptor,data_base64:Some(STANDARD.encode(bytes)),workspace_source:None,library_follow:None,display_name:None,folder_id:None})
}
/// Construct a source-only receipt after the Host authenticates the bundle and
/// output. Decode one image for validation; never retain its PNG in Appearance.
pub fn workspace_asset_from_png(bytes:&[u8],source:&WorkspaceTextureSource)->Result<ProjectTextureAsset,Diagnostic>{
    let (color,channels,depth)=source.format()?;
    if bytes.len()<33||bytes.len()>80*1024*1024{return Err(fail("Workspace PNG encoded budget"));}
    let w=u32::from_be_bytes(bytes[16..20].try_into().unwrap());let h=u32::from_be_bytes(bytes[20..24].try_into().unwrap());
    if w==0||h==0||w>4096||h>4096{return Err(fail("Workspace extent must be <=4096 per side"));}
    let descriptor=inspect_png(bytes,"image.png",color,512*1024*1024)?;
    if descriptor.bit_depth!=depth||descriptor.channels!=channels{return Err(fail("Workspace PNG metadata mismatch"));}
    Ok(ProjectTextureAsset{id:source.asset_id()?,image_sha256:format!("{:x}",Sha256::digest(bytes)),descriptor,data_base64:None,workspace_source:Some(source.clone()),library_follow:None,display_name:None,folder_id:None})
}
/// Exact local imported PNG source for the common typed compiler. Not a Pilot resource.
pub fn imported_source_provider(asset:&ProjectTextureAsset)->Result<impl TextureResourceProvider,Diagnostic>{
    if asset.workspace_source.is_some(){return Err(fail("Expected imported PNG source"));}
    let bytes=decode_base64(asset.data_base64.as_deref().ok_or_else(||fail("Missing imported PNG"))?)?;
    if asset_from_bytes(&bytes,&asset.descriptor.color_encoding)?!=*asset{return Err(fail("Imported source receipt mismatch"));}
    Ok(LocalProvider{entries:BTreeMap::from([(asset.id.clone(),(asset.clone(),Arc::from(bytes)))])})
}
struct LocalProvider{entries:BTreeMap<String,(ProjectTextureAsset,Arc<[u8]>)>}
impl TextureResourceProvider for LocalProvider {
    fn resolve_texture(&self,r:&PinnedTextureRef,max:usize)->Result<TexturePayload,Diagnostic>{
        if r.scope!=ResourceScope::Self_||r.library_uid.is_some()||r.accepted_revision!=1{return Err(fail("Project asset revision mismatch"));}
        let (asset,bytes)=self.entries.get(&r.resource_uid).ok_or_else(||fail("Missing image asset"))?;
        if bytes.len()>max{return Err(fail("Encoded budget"));}
        Ok(TexturePayload{reference:r.clone(),descriptor_content_hash:asset.id.clone(),image_sha256:asset.image_sha256.clone(),metadata:asset.descriptor.clone(),bytes:Arc::clone(bytes)})
    }
}
fn prepare_group(material_id:&str,bindings:&[&ProjectTextureBinding],provider:&LocalProvider)->Result<PreparedInputs,Diagnostic>{
    let mut m=Material{contract:"rw.material/1.0".into(),material_id:material_id.into(),name:"Texture input draft".into(),model:"openpbr_surface".into(),model_version:"1.1.2".into(),profile:"rw.openpbr.surface/1".into(),working_color_space:"linear-srgb".into(),inputs:BTreeMap::new(),textures:BTreeMap::new(),mappings:BTreeMap::new(),extensions:BTreeMap::new()};
    for b in bindings {
        validate_normal_strength(&b.input,b.normal_strength)?;
        if let Some(t)=b.uv_transform{t.validate()?;}
        let color=interpretation(&b.input,&b.channels)?;
        let (asset,_)=provider.entries.get(&b.asset_id).ok_or_else(||fail("Missing image asset"))?;
        if asset.workspace_source.as_ref().is_some_and(|s|!s.allows(&b.input,&b.channels))||asset.descriptor.color_encoding!=color||!b.repeat_mm.is_finite()||!(1.0..=10000.0).contains(&b.repeat_mm){return Err(fail("Invalid map interpretation or repeat size"));}
        if b.repeat_v_mm.is_some_and(|v|!v.is_finite()||!(1.0..=10000.0).contains(&v)||v==b.repeat_mm){return Err(fail("Invalid or redundant Repeat V"));}
        let axes=[b.repeat_mm/1000.0,b.repeat_v()/1000.0];
        // One slot per asset, one metric mapping per input. Reuse of packed data
        // images across multiple scalar slots shares immutable resource bytes.
        m.textures.insert(b.asset_id.clone(),serde_json::json!({"scope":"SELF","resourceUid":b.asset_id,"acceptedRevision":1}));
        m.mappings.insert(b.input.clone(),Mapping{contract:"rw.mapping/1.0".into(),mode:"uv".into(),space:"uv".into(),uv_set:Some(0),uv_domain:Some("metric-m".into()),repeat_size_m:Some(axes),offset_m:Some(b.uv_transform.unwrap_or_default().metric_offset_axes(axes)?),rotation_rad:Some(b.uv_transform.unwrap_or_default().rotation_deg.to_radians()),extensions:BTreeMap::new()});
        let mut value=serde_json::json!({"kind":"texture","textureKey":b.asset_id,"channels":b.channels,"mappingSlot":b.input});
        if let Some(mode)=b.address_mode{value["sampler"]=serde_json::json!({"wrapU":mode,"wrapV":mode});}
        if let Some(t)=b.value_transform{let (f,bias)=t.coefficients(&b.input)?;if matches!(b.input.as_str(),"base_color"|"emission_color"){value["factor"]=serde_json::json!([f,f,f]);value["bias"]=serde_json::json!([bias,bias,bias]);}else{value["factor"]=serde_json::json!(f);value["bias"]=serde_json::json!(bias);}}
        if m.inputs.insert(b.input.clone(),value).is_some(){return Err(fail("Duplicate map slot"));}
    }
    prepare_inputs(&m,provider,MAX_PROJECT_BYTES,MAX_WORKING)
}
/// A genuine decoded/typed input, not a renderer capability. Returns prepared
/// data for the GPU staging compiler and the immutable project asset.
pub fn import_png(data:&str,input:&str,channels:&str,repeat_mm:f64)->Result<(ProjectTextureAsset,PreparedInputs),Diagnostic>{
    import_png_with_transform(data,input,channels,repeat_mm,None)
}
pub fn import_png_with_transform(data:&str,input:&str,channels:&str,repeat_mm:f64,value_transform:Option<TextureValueTransform>)->Result<(ProjectTextureAsset,PreparedInputs),Diagnostic>{
    import_png_with_mapping(data,input,channels,repeat_mm,value_transform,None)
}
pub fn import_png_with_mapping(data:&str,input:&str,channels:&str,repeat_mm:f64,value_transform:Option<TextureValueTransform>,uv_transform:Option<TextureUvTransform>)->Result<(ProjectTextureAsset,PreparedInputs),Diagnostic>{
    import_png_with_address(data,input,channels,repeat_mm,value_transform,uv_transform,None)
}
pub fn import_png_with_address(data:&str,input:&str,channels:&str,repeat_mm:f64,value_transform:Option<TextureValueTransform>,uv_transform:Option<TextureUvTransform>,address_mode:Option<TextureAddressMode>)->Result<(ProjectTextureAsset,PreparedInputs),Diagnostic>{
    import_png_with_axes(data,input,channels,repeat_mm,None,value_transform,uv_transform,address_mode)
}
pub fn import_png_with_axes(data:&str,input:&str,channels:&str,repeat_mm:f64,repeat_v_mm:Option<f64>,value_transform:Option<TextureValueTransform>,uv_transform:Option<TextureUvTransform>,address_mode:Option<TextureAddressMode>)->Result<(ProjectTextureAsset,PreparedInputs),Diagnostic>{
    let bytes=decode_base64(data)?;
    import_png_bytes_with_axes(&bytes,input,channels,repeat_mm,repeat_v_mm,value_transform,uv_transform,address_mode)
}
/// Exact verified workspace PNG -> the existing bounded scene asset. No resampling.
pub fn import_png_bytes_with_axes(bytes:&[u8],input:&str,channels:&str,repeat_mm:f64,repeat_v_mm:Option<f64>,value_transform:Option<TextureValueTransform>,uv_transform:Option<TextureUvTransform>,address_mode:Option<TextureAddressMode>)->Result<(ProjectTextureAsset,PreparedInputs),Diagnostic>{
    let asset=asset_from_bytes(bytes,interpretation(input,channels)?)?;
    let b=ProjectTextureBinding{material_id:"user:import".into(),input:input.into(),asset_id:asset.id.clone(),channels:channels.into(),repeat_mm,repeat_v_mm,mapping_set:None,value_transform,normal_strength:None,uv_transform,address_mode};
    let provider=LocalProvider{entries:BTreeMap::from([(asset.id.clone(),(asset.clone(),Arc::from(bytes)))])};
    let p=prepare_group(&b.material_id,&[&b],&provider)?;
    Ok((asset,p))
}
/// Validate all references, checksums and typed inputs on project load/save.
/// No GPU work, no access to filesystem, no implicit latest revision.
pub fn validate_project_drafts(d:&ProjectTextureDrafts,valid_users:&BTreeSet<String>)->Result<(),Diagnostic>{
    if !d.scene_sets.is_empty()||d.assets.iter().any(|a|a.workspace_source.is_some()){return Err(fail("Workspace source requires Appearance/0.15"));}
    if d.bindings.iter().any(|b|b.repeat_v_mm.is_some()){return Err(fail("Repeat V requires Appearance/0.14"));}
    if d.bindings.iter().any(|b|b.address_mode.is_some()){return Err(fail("Address mode requires Appearance/0.12"));}
    if d.bindings.iter().any(|b|b.uv_transform.is_some()){return Err(fail("UV transform requires Appearance/0.11"));}
    if d.bindings.iter().any(|b|b.normal_strength.is_some()){return Err(fail("Normal strength requires Appearance/0.10"));}
    if d.bindings.iter().any(|b|b.value_transform.is_some()){return Err(fail("Value transform requires Appearance/0.9"));}
    if d.bindings.iter().any(|b|b.mapping_set.is_some()){return Err(fail("Shared mapping requires Appearance/0.8"));}
    validate_project_texture_assets(d,valid_users,true)
}
/// V7 permits intentionally unused immutable project assets; V6 remains strict.
pub fn validate_project_texture_assets(d:&ProjectTextureDrafts,valid_users:&BTreeSet<String>,require_referenced:bool)->Result<(),Diagnostic>{
    if (d.assets.is_empty()&&d.scene_sets.is_empty())||d.assets.len()>1024||d.assets.iter().filter(|a|a.workspace_source.is_none()).count()>16||d.scene_sets.len()>1024||(require_referenced&&(!d.scene_sets.is_empty()||d.bindings.is_empty()))||d.bindings.len()>crate::generator_sources::MAX_CONNECTIONS{return Err(fail("Draft count limit"));}
    let hex64=|v:&str|v.len()==64&&v.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b));
    if d.scene_sets.iter().any(|k|!hex64(k))||d.scene_sets.iter().collect::<BTreeSet<_>>().len()!=d.scene_sets.len(){return Err(fail("Scene set identity invalid"));}
    let mut provider=LocalProvider{entries:BTreeMap::new()};let mut total=0usize;let mut pixels=0u64;
    let mut assets=BTreeMap::new();
    for asset in &d.assets {
        if assets.insert(asset.id.as_str(),asset).is_some(){return Err(fail("Duplicate asset"));}
        if asset.display_name.as_ref().is_some_and(|v|asset.workspace_source.is_none()||v.is_empty()||v.trim()!=v||v.encode_utf16().count()>160||v.chars().any(|c|c.is_control()))||asset.folder_id.as_ref().is_some_and(|v|asset.workspace_source.is_none()||!v.strip_prefix("folder_").is_some_and(hex64)){return Err(fail("Texture presentation invalid"));}
        if let Some(id)=&asset.library_follow{if asset.workspace_source.is_none()||!id.strip_prefix("library_").is_some_and(|v|v.len()==64&&v.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))){return Err(fail("Library follow identity invalid"));}}
        if let Some(source)=&asset.workspace_source{
            if asset.data_base64.is_some(){return Err(fail("Workspace source receipt invalid"));}
            source.validate_receipt(&asset.id,&asset.image_sha256,&asset.descriptor)?;
            // No local bytes and no CPU mip build. Host checks exact source at Save/Open;
            // renderer authenticates it again before compiler/CAS admission.
            continue;
        }
        let bytes=decode_base64(asset.data_base64.as_deref().ok_or_else(||fail("Missing imported PNG"))?)?;
        total=total.checked_add(bytes.len()).filter(|x|*x<=MAX_PROJECT_BYTES).ok_or_else(||fail("Project encoded budget"))?;
        let color=asset.descriptor.color_encoding.as_str();if !matches!(color,"srgb"|"data"){return Err(fail("Color encoding"));}
        let canonical=asset_from_bytes(&bytes,color)?;
        if canonical!=*asset{return Err(fail("Asset descriptor or hash mismatch"));}
        pixels+=u64::from(asset.descriptor.width)*u64::from(asset.descriptor.height);
        if pixels>2*1024*1024{return Err(fail("Project decoded pixel budget"));}
        if provider.entries.insert(asset.id.clone(),(asset.clone(),Arc::from(bytes))).is_some(){return Err(fail("Duplicate asset"));}
    }
    let mut used=BTreeSet::new();let mut groups:BTreeMap<&str,Vec<&ProjectTextureBinding>>=BTreeMap::new();
    let mut shared_repeats:BTreeMap<&str,(f64,f64,TextureUvTransform,Option<TextureAddressMode>)>=BTreeMap::new();
    let mut slots=BTreeSet::new();
    for b in &d.bindings {
        let asset=assets.get(b.asset_id.as_str()).ok_or_else(||fail("Unresolved draft binding"))?;
        if !valid_users.contains(&b.material_id)||!slots.insert((b.material_id.as_str(),b.input.as_str())){return Err(fail("Unresolved or duplicate draft binding"));}
        if let Some(s)=&asset.workspace_source{
            if !s.allows(&b.input,&b.channels){return Err(fail("Invalid workspace binding or repeat size"));}
            b.validate_workspace_mapping()?;
        }
        if let Some(mapping_set)=&b.mapping_set{
            if mapping_set!="shared"||!b.repeat_mm.is_finite()||shared_repeats.insert(b.material_id.as_str(),(b.repeat_mm,b.repeat_v(),b.uv_transform.unwrap_or_default(),b.address_mode)).is_some_and(|previous|previous!=(b.repeat_mm,b.repeat_v(),b.uv_transform.unwrap_or_default(),b.address_mode)){return Err(fail("Invalid shared mapping parameters"));}
        }
        used.insert(b.asset_id.as_str());if asset.workspace_source.is_none(){groups.entry(&b.material_id).or_default().push(b);}
    }
    if require_referenced&&used.len()!=assets.len(){return Err(fail("Unused asset"));}
    for (id,bs) in groups {prepare_group(id,&bs,&provider)?;}
    Ok(())
}

/// Inspect a single tile of a prepared map in its declared input domain. This
/// is CPU input evaluation, not a lit sphere or a renderer capability.
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct TextureMapPreview {pub width:u32,pub height:u32,pub rgba_base64:String}
pub fn preview_map(data:&str,input:&str,channels:&str,repeat_mm:f64)->Result<TextureMapPreview,Diagnostic>{
    preview_map_with_transform(data,input,channels,repeat_mm,None)
}
pub fn preview_map_with_transform(data:&str,input:&str,channels:&str,repeat_mm:f64,value_transform:Option<TextureValueTransform>)->Result<TextureMapPreview,Diagnostic>{
    preview_map_with_options(data,input,channels,repeat_mm,value_transform,None)
}
/// The preview applies the same tangent XY scaling as the native staged mip
/// path, before normalization.
pub fn preview_map_with_options(data:&str,input:&str,channels:&str,repeat_mm:f64,value_transform:Option<TextureValueTransform>,normal_strength:Option<f64>)->Result<TextureMapPreview,Diagnostic>{
    preview_map_with_mapping(data,input,channels,repeat_mm,value_transform,normal_strength,None)
}
pub fn preview_map_with_mapping(data:&str,input:&str,channels:&str,repeat_mm:f64,value_transform:Option<TextureValueTransform>,normal_strength:Option<f64>,uv_transform:Option<TextureUvTransform>)->Result<TextureMapPreview,Diagnostic>{
    preview_map_with_address(data,input,channels,repeat_mm,value_transform,normal_strength,uv_transform,None)
}
pub fn preview_map_with_address(data:&str,input:&str,channels:&str,repeat_mm:f64,value_transform:Option<TextureValueTransform>,normal_strength:Option<f64>,uv_transform:Option<TextureUvTransform>,address_mode:Option<TextureAddressMode>)->Result<TextureMapPreview,Diagnostic>{
    preview_map_with_axes(data,input,channels,repeat_mm,None,value_transform,normal_strength,uv_transform,address_mode)
}
pub fn preview_map_with_axes(data:&str,input:&str,channels:&str,repeat_mm:f64,repeat_v_mm:Option<f64>,value_transform:Option<TextureValueTransform>,normal_strength:Option<f64>,uv_transform:Option<TextureUvTransform>,address_mode:Option<TextureAddressMode>)->Result<TextureMapPreview,Diagnostic>{
    validate_normal_strength(input,normal_strength)?;
    let (asset,p)=import_png_with_axes(data,input,channels,repeat_mm,repeat_v_mm,value_transform,uv_transform,address_mode)?;
    let n=96u32;let span=repeat_mm/1000.0;
    let (s,c)=uv_transform.unwrap_or_default().rotation_deg.to_radians().sin_cos();
    let w=f64::from(asset.descriptor.width);let h=f64::from(asset.descriptor.height);
    let ratio=repeat_mm/repeat_v_mm.unwrap_or(repeat_mm);
    let lod=((w*c).hypot(h*s*ratio).max((w*s).hypot(h*c*ratio))/f64::from(n)).log2().max(0.0);
    let mut rgba=Vec::with_capacity(n as usize*n as usize*4);
    let color=interpretation(input,channels)?;
    let quantize=|x:f32| (x.clamp(0.0,1.0)*255.0).round() as u8;
    let srgb=|x:f32| if x<=0.0031308 {12.92*x}else{1.055*x.powf(1.0/2.4)-0.055};
    for y in 0..n {for x in 0..n {
        let uv=[(f64::from(x)+0.5)*span/f64::from(n),(f64::from(y)+0.5)*span/f64::from(n)];
        let v=if let Some(s)=normal_strength{
            crate::prepare::sample_prepared_normal_with_strength(&p,input,0,uv,lod,s as f32)?
        }else{crate::prepare::sample_prepared_input(&p,input,0,uv,lod)?};
        let v=if color=="srgb"{v.map(srgb)}else if input=="geometry_normal"{v.map(|x|x*0.5+0.5)}else{[v[0];3]};
        rgba.extend_from_slice(&[quantize(v[0]),quantize(v[1]),quantize(v[2]),255]);
    }}
    Ok(TextureMapPreview{width:n,height:n,rgba_base64:STANDARD.encode(rgba)})
}
