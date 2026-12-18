//! Physical range for direct height.encode outputs. No inferred units after scalar processing.
use crate::contract::{error,number,Input,Recipe,Result};
use serde::{Deserialize,Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
pub const HEIGHT_RANGE_KEYWORD:&str="RWPhysicalHeight";
#[derive(Debug,Clone,Copy,PartialEq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct HeightRange { pub min_mm:f32,pub max_mm:f32 }
impl HeightRange {
    pub fn valid(self)->bool{(-100000.0..=100000.0).contains(&self.min_mm)&&(-100000.0..=100000.0).contains(&self.max_mm)&&self.max_mm-self.min_mm>=0.001}
    pub(crate) fn png_text(self)->String{serde_json::to_string(&self).expect("finite validated range")}
}
/// Reconstruct only from literal or effective U.float parameter of the direct encoder.
/// Full graph validation remains the Planner's responsibility.
pub fn recipe_height_range(recipe:&Recipe,overrides:&BTreeMap<String,Value>,output:&str)->Result<Option<HeightRange>>{
    let fail=||error("PT_RANGE","/outputs","invalid physical height range metadata");
    let o=recipe.outputs.iter().find(|o|o.id==output).ok_or_else(fail)?;
    if o.semantic!="height"||o.source.port!="out"{return Ok(None);}
    let n=recipe.nodes.iter().find(|n|n.id==o.source.node).ok_or_else(fail)?;
    if n.op!="height.encode@1"{return Ok(None);}
    let resolve=|key:&str|->Result<f32>{let v=match n.inputs.get(key).ok_or_else(fail)?{
        Input::Literal{value}=>value,
        Input::Param{param}=>{let p=recipe.parameters.iter().find(|p|p.id==*param&&p.ty=="U.float").ok_or_else(fail)?;overrides.get(param).unwrap_or(&p.default)},
        _=>return Err(fail()),
    };number(v).ok_or_else(fail)};
    let range=HeightRange{min_mm:resolve("minHeightMm")?,max_mm:resolve("maxHeightMm")?};
    if !range.valid(){return Err(fail());}Ok(Some(range))
}
/// Inspect uncompressed tEXt before IDAT. PNG hash is checked independently by bundle/staging.
/// No arbitrary decompression; duplicate/invalid range chunks rejected. Generated encoder emits before IDAT.
pub fn png_height_range(bytes:&[u8])->Result<Option<HeightRange>>{
    let fail=||error("PT_ENCODE","/outputs","invalid physical height PNG metadata");
    if bytes.get(..8)!=Some(&[137,80,78,71,13,10,26,10][..]){return Err(fail());}
    let mut at=8usize;let mut found=None;
    while at<bytes.len(){let head=bytes.get(at..at+8).ok_or_else(fail)?;let len=u32::from_be_bytes(head[..4].try_into().unwrap()) as usize;
        let end=at.checked_add(12).and_then(|v|v.checked_add(len)).filter(|&v|v<=bytes.len()).ok_or_else(fail)?;
        let kind=&head[4..8];if kind==b"IDAT"{return Ok(found);}
        if kind==b"tEXt" {let data=&bytes[at+8..end-4];if let Some(value)=data.strip_prefix(b"RWPhysicalHeight\0"){
            if found.is_some()||value.len()>128{return Err(fail());}
            // Verify CRC of this small chunk; no new dependency.
            let mut crc=0xffffffffu32;for &b in &bytes[at+4..end-4]{crc^=u32::from(b);for _ in 0..8{crc=(crc>>1)^(0xedb88320u32 & (0u32.wrapping_sub(crc&1)));}}
            if !crc!=u32::from_be_bytes(bytes[end-4..end].try_into().unwrap()){return Err(fail());}
            let range:HeightRange=serde_json::from_slice(value).map_err(|_|fail())?;if !range.valid(){return Err(fail());}found=Some(range);
        }}
        at=end;if at>1024*1024{return Err(fail());}
    }Err(fail())
}
