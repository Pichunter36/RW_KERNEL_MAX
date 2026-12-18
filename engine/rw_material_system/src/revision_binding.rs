//! PT.3C.1: renderer-neutral candidate for a revision-backed material input.
//! Not admitted into Appearance until the Host and all render paths support it.
use crate::{contracts::{Diagnostic,Material,Mapping,PinnedTextureRef,Texture},contracts::prepared::PreparedInputs,diagnostic,prepare::prepare_inputs,resources::{validate_pinned_texture_ref,TexturePayload,TextureResourceProvider}};
use serde::{Deserialize,Serialize};
use serde_json::json;
use std::collections::BTreeMap;

pub const CONTRACT:&str="rw.material.textureReference/0.1";
const ENCODED_BUDGET:usize=80*1024*1024;
const DECODED_BUDGET:usize=512*1024*1024;
fn fail(message:&str)->Diagnostic{diagnostic("MATERIAL_TEXTURE_REFERENCE_INVALID","textureReference",message)}
fn hash(s:&str)->bool{s.strip_prefix("sha256:").is_some_and(|v|v.len()==64&&v.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)))}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct RevisionTextureBinding{
    pub contract:String,
    pub reference:PinnedTextureRef,
    pub content_hash:String,
    pub png_sha256:String,
    pub input:String,
    pub semantic:String,
    pub encoding:String,
    pub channels:String,
    pub width:u32,
    pub height:u32,
    pub repeat_size_mm:[f64;2],
}
impl RevisionTextureBinding{
    pub fn descriptor(&self)->Result<Texture,Diagnostic>{
        validate_pinned_texture_ref(&self.reference)?;
        if self.contract!=CONTRACT||!hash(&self.content_hash)||!hash(&self.png_sha256)||self.width==0||self.height==0||self.width>4096||self.height>4096||!self.repeat_size_mm.iter().all(|v|v.is_finite()&&(0.1..=100000.0).contains(v)){return Err(fail("Invalid revision, hashes, extent or physical size"));}
        let s=self.semantic.as_str();let c=self.channels.as_str();
        if let Some((color,channels,depth))=crate::project_textures::imported_png_format(s,&self.encoding){
            if !crate::project_textures::imported_png_allows(s,&self.encoding,&self.input,c){return Err(fail("Imported input semantic or channel mismatch"));}
            return Ok(Texture{contract:"rw.texture/1.0".into(),kind:"image2d".into(),image_entry:"build/image.png".into(),encoding:"png".into(),width:self.width,height:self.height,channels,bit_depth:depth,color_encoding:color.into(),alpha_semantics:if matches!(channels,2|4){"straight"}else{"none"}.into(),orientation:"top-left".into(),extensions:BTreeMap::new()});
        }
        let valid=match self.input.as_str(){
            "base_color"=>matches!(s,"baseColor"|"color"|"colorAlpha")&&c=="rgb",
            "emission_color"=>matches!(s,"emissionColor"|"color"|"colorAlpha")&&c=="rgb",
            "geometry_normal"=>s=="normalTS"&&c=="rgb",
            "specular_roughness"=>matches!(s,"roughness"|"data"|"packedData"),
            "base_metalness"=>matches!(s,"metalness"|"data"|"packedData"),
            "coat_weight"=>matches!(s,"coat"|"data"|"packedData"),
            _=>false,
        };
        if !valid{return Err(fail("Input semantic or channel mismatch"));}
        let (channels,color)=match (s,self.encoding.as_str()){
            ("baseColor"|"emissionColor"|"color","srgb8.rgb")=>(3,"srgb"),
            ("colorAlpha","srgb8.rgba")=>(4,"srgb"),
            ("normalTS","normal8.rgb")=>(3,"data"),
            ("roughness"|"metalness"|"coat"|"data","data8.r") if c=="r"=>(1,"data"),
            ("packedData","data8.rgb") if matches!(c,"r"|"g"|"b")=>(3,"data"),
            _=>return Err(fail("Unsupported encoding or channel")),
        };
        Ok(Texture{contract:"rw.texture/1.0".into(),kind:"image2d".into(),image_entry:"build/image.png".into(),encoding:"png".into(),width:self.width,height:self.height,channels,bit_depth:8,color_encoding:color.into(),alpha_semantics:if channels==4{"straight"}else{"none"}.into(),orientation:"top-left".into(),extensions:BTreeMap::new()})
    }
    /// Existing input preparation and lease validation are the only decoder and mapping path.
    pub fn prepare(&self,provider:&dyn TextureResourceProvider)->Result<PreparedInputs,Diagnostic>{
        let descriptor=self.descriptor()?;
        let checked=CheckedProvider{binding:self,descriptor,provider};
        let m=Material{contract:"rw.material/1.0".into(),material_id:"user:reference-check".into(),name:"Revision-backed input".into(),model:"openpbr_surface".into(),model_version:"1.1.2".into(),profile:"rw.openpbr.surface/1".into(),working_color_space:"linear-srgb".into(),inputs:BTreeMap::from([(self.input.clone(),json!({"kind":"texture","textureKey":"image","channels":self.channels,"mappingSlot":"uv"}))]),textures:BTreeMap::from([("image".into(),json!(self.reference))]),mappings:BTreeMap::from([("uv".into(),Mapping{contract:"rw.mapping/1.0".into(),mode:"uv".into(),space:"uv".into(),uv_set:Some(0),uv_domain:Some("metric-m".into()),repeat_size_m:Some(self.repeat_size_mm.map(|v|v/1000.0)),offset_m:Some([0.0,0.0]),rotation_rad:Some(0.0),extensions:BTreeMap::new()})]),extensions:BTreeMap::new()};
        prepare_inputs(&m,&checked,ENCODED_BUDGET,DECODED_BUDGET)
    }
}
struct CheckedProvider<'a>{binding:&'a RevisionTextureBinding,descriptor:Texture,provider:&'a dyn TextureResourceProvider}
impl TextureResourceProvider for CheckedProvider<'_>{
    fn resolve_texture(&self,r:&PinnedTextureRef,max:usize)->Result<TexturePayload,Diagnostic>{
        if r!=&self.binding.reference{return Err(fail("Unexpected reference"));}
        let p=self.provider.resolve_texture(r,max)?;
        if &p.reference!=r||p.descriptor_content_hash!=self.binding.content_hash||p.image_sha256.as_str()!=&self.binding.png_sha256[7..]||p.metadata!=self.descriptor{return Err(fail("Provider returned different pinned content or metadata"));}
        Ok(p)
    }
}
