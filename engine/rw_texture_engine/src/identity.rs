//! Versioned local semantic identity. No provider resolution or persistent cache.
//! Canonical typed binary64 number representation avoids platform-dependent decimal formatting.
use crate::contract::{Recipe,Instance,Input,Link};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};

pub(crate) fn sha256(bytes:&[u8])->String {format!("{:x}",Sha256::digest(bytes))}
/// Canonical tagged tree: unambiguous types, fixed big-endian number bits, sorted UTF-8 keys.
/// This is the local identity v1, NOT the final RFC 8785 publication format.
fn feed(h:&mut Sha256,v:&Value){
    fn length(h:&mut Sha256,n:usize){h.update((n as u64).to_be_bytes());}
    fn string(h:&mut Sha256,s:&str){length(h,s.len());h.update(s.as_bytes());}
    match v {
        Value::Null=>h.update(b"n"),
        Value::Bool(b)=>h.update(if *b {b"t"}else{b"f"}),
        Value::Number(n)=>{h.update(b"d");let f=n.as_f64().expect("validated finite number");h.update(if f==0. {0u64}else{f.to_bits()}.to_be_bytes());},
        Value::String(s)=>{h.update(b"s");string(h,s);},
        Value::Array(a)=>{h.update(b"a");length(h,a.len());for v in a{feed(h,v);}},
        Value::Object(o)=>{h.update(b"o");length(h,o.len());let mut keys:Vec<_>=o.keys().collect();keys.sort();for k in keys{string(h,k);feed(h,o.get(k).expect("present key"));}},
    }
}
pub(crate) fn engine_source_sha256()->String {
    static HASH:std::sync::OnceLock<String>=std::sync::OnceLock::new();
    HASH.get_or_init(||{
    let mut h=Sha256::new();
    for bytes in [include_bytes!("contract.rs").as_slice(),include_bytes!("authoring.rs").as_slice(),include_bytes!("registry.rs").as_slice(),include_bytes!("plan.rs").as_slice(),include_bytes!("evaluate.rs").as_slice(),include_bytes!("ops.rs").as_slice(),include_bytes!("surface_shape.rs").as_slice(),include_bytes!("surface_shape_ops.rs").as_slice(),include_bytes!("surface_array.rs").as_slice(),include_bytes!("surface_mask.rs").as_slice(),include_bytes!("surface_distance.rs").as_slice(),include_bytes!("surface_profile.rs").as_slice(),include_bytes!("height_metadata.rs").as_slice(),include_bytes!("composite.rs").as_slice(),include_bytes!("system_library.rs").as_slice(),include_bytes!("../resources/RW_PROCEDURAL_TEXTURE_NODE_REGISTRY_0_2.json").as_slice(),include_bytes!("ops/rng.rs").as_slice(),include_bytes!("ops/microstructure.rs").as_slice(),include_bytes!("ops/periodic_surface.rs").as_slice(),include_bytes!("ops/advanced.rs").as_slice(),include_bytes!("encode.rs").as_slice(),include_bytes!("field_admission.rs").as_slice(),include_bytes!("identity.rs").as_slice(),include_bytes!("image_sample.rs").as_slice(),include_bytes!("image_edit.rs").as_slice(),include_bytes!("../Cargo.toml").as_slice()] {
        h.update((bytes.len() as u64).to_be_bytes());h.update(bytes);
    }
    feed(&mut h,&crate::authoring::semantic_metadata_identity());
    format!("{:x}",h.finalize())
    }).clone()
}
pub(crate) fn hash_value(domain:&[u8],value:&Value)->String{let mut h=Sha256::new();h.update(domain);feed(&mut h,value);format!("{:x}",h.finalize())}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct SemanticIdentity {pub scheme:&'static str,pub recipe_sha256:String,pub generation_sha256:String}
fn source(l:&Link)->Value{let mut v=json!({"node":l.node,"port":l.port});if let Some(c)=&l.conversion{v["conversion"]=json!(c);}v}
/// Called only after successful graph validation; dependency-free profile.
pub(crate) fn identify(recipe:&Recipe,instance:&Instance,images:&std::collections::BTreeMap<String,crate::ResolvedImage>)->SemanticIdentity {
    let mut parameters:Vec<_>=recipe.parameters.iter().collect();parameters.sort_by(|a,b|a.id.cmp(&b.id));
    let mut nodes:Vec<_>=recipe.nodes.iter().collect();nodes.sort_by(|a,b|a.id.cmp(&b.id));
    let mut outputs:Vec<_>=recipe.outputs.iter().collect();outputs.sort_by(|a,b|a.id.cmp(&b.id));
    let params:Vec<_>=parameters.iter().map(|p|json!({"id":p.id,"type":p.ty,"default":p.default,"min":p.min,"max":p.max,"values":p.values,"unit":p.unit})).collect();
    let nodes:Vec<_>=nodes.iter().map(|n|{
        let inputs:serde_json::Map<String,Value>=n.inputs.iter().map(|(k,v)|(k.clone(),match v {
            Input::Literal{value}=>json!({"value":value}),Input::Param{param}=>json!({"param":param}),
            Input::Edge{node,port,conversion,..}=>{let mut v=json!({"node":node,"port":port});if let Some(c)=conversion{v["conversion"]=json!(c);}v},Input::Dependency{dependency}=>json!({"dependency":dependency}),
        })).collect();json!({"id":n.id,"op":n.op,"inputs":inputs})
    }).collect();
    let outputs:Vec<_>=outputs.iter().map(|s|json!({"id":s.id,"semantic":s.semantic,"encoding":s.encoding,"source":source(&s.source)})).collect();
    let dependencies:serde_json::Map<String,Value>=recipe.dependencies.iter().map(|(k,d)|(k.clone(),json!({"kind":d.kind,"scope":d.r#ref.scope,"resourceUid":d.r#ref.resource_uid,"acceptedRevision":d.r#ref.accepted_revision,"libraryUid":d.r#ref.library_uid,"pngSha256":images.get(k).map(|i|&i.sha256),"semantic":images.get(k).map(|i|&i.semantic),"imageOperations":d.image_operations}))).collect();
    let mut graph=json!({"schema":recipe.schema,"domain":recipe.domain,"id":recipe.id,"tile":{"defaultSizeMm":recipe.tile.default_size_mm,"boundary":recipe.tile.boundary},"parameters":params,"nodes":nodes,"outputs":outputs,"dependencies":dependencies});
    if !recipe.composite_inputs.is_empty(){let mut ports=recipe.composite_inputs.iter().collect::<Vec<_>>();ports.sort_by(|a,b|a.id.cmp(&b.id));graph["compositeInputs"]=json!(ports.iter().map(|p|json!({"id":p.id,"type":p.ty,"target":{"node":p.target.node,"port":p.target.port}})).collect::<Vec<_>>());}
    if !recipe.composite_exports.is_empty(){let mut ports=recipe.composite_exports.iter().collect::<Vec<_>>();ports.sort_by(|a,b|a.id.cmp(&b.id));graph["compositeExports"]=json!(ports.iter().map(|p|json!({"id":p.id,"type":p.ty,"source":source(&p.source)})).collect::<Vec<_>>());}
    let recipe_sha256=hash_value(b"rw.pt.recipe.local/1",&graph);
    let effective:serde_json::Map<String,Value>=parameters.iter().map(|p|(p.id.clone(),instance.overrides.get(&p.id).unwrap_or(&p.default).clone())).collect();
    let mut requested=instance.bake.outputs.clone();requested.sort();
    let generation=json!({"recipe":recipe_sha256,"effective":effective,"seed":instance.seed,"tileSizeMm":instance.tile_size_mm,"width":instance.bake.width,"height":instance.bake.height,"outputs":requested,"profile":instance.bake.profile,"engine":"rw.pt.cpu.core/3","encoder":"rw.pt.png/1","engineSource":engine_source_sha256(),"registry":sha256(include_bytes!("../resources/RW_PROCEDURAL_TEXTURE_NODE_REGISTRY_0_2.json")),"arch":std::env::consts::ARCH,"os":std::env::consts::OS});
    SemanticIdentity{scheme:"rw.pt.semantic.local/1",recipe_sha256,generation_sha256:hash_value(b"rw.pt.generation.local/1",&generation)}
}
