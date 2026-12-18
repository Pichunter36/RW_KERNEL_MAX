//! SC-0b: strict semantic masks through real planner and PNG encoding.
use rw_texture_engine::{parse_recipe,parse_instance,prepare,generate,generate_encoded,ClippingPolicy,ResourceRef,Plan,Result};
use serde_json::{json,Value};
fn plan(r:&Value)->Result<Plan>{
 let pin=json!({"scope":"SELF","resourceUid":"mask_fixture","acceptedRevision":1});
 let reference:ResourceRef=serde_json::from_value(pin.clone()).unwrap();
 let i=json!({"schema":"rw.texture.instance/0.1","recipeRef":pin,"overrides":{},"seed":0,"tileSizeMm":[100,100],"bake":{"width":32,"height":32,"profile":"rw.pt.cpu.preview/1","outputs":["result"]}});
 prepare(&parse_recipe(&r.to_string())?,&parse_instance(&i.to_string())?,&reference)
}
fn fixture(op:&str)->Value {json!({"schema":"rw.texture.recipe/0.2","domain":"texture2d","id":"mask_fixture","tile":{"defaultSizeMm":[100,100],"boundary":"clamp"},"parameters":[],"dependencies":{},"nodes":[{"id":"a","op":"mask.constant@1","inputs":{"value":{"value":0.7}}},{"id":"b","op":"mask.constant@1","inputs":{"value":{"value":0.5}}},{"id":"result","op":op,"inputs":{"a":{"node":"a","port":"out"},"b":{"node":"b","port":"out"}}}],"outputs":[{"id":"result","semantic":"mask","encoding":"data8.r","source":{"node":"result","port":"out"}}]})}
#[test] fn soft_mask_math_and_direct_png(){
 for (op,want) in [("mask.union@1",0.7),("mask.intersection@1",0.5),("mask.difference@1",0.2),("mask.xor@1",0.2),("mask.multiply@1",0.35),("mask.add@1",1.)] {
  let r=fixture(op);let p=plan(&r).unwrap();let d=generate(&p,||false).unwrap();assert_eq!(d.outputs[0].field_type,"F.mask");assert!(d.outputs[0].pixels.iter().all(|p|(p[0]-want).abs()<1e-6));
  assert!(generate_encoded(&p,ClippingPolicy::Reject,||false).unwrap().outputs[0].channels.iter().all(|c|c.clipped==0));
 }
}
#[test] fn explicit_conversion_and_strict_schema(){
 let mut r=fixture("mask.union@1");r["nodes"][0]["op"]=json!("field.constant.float@1");assert_eq!(plan(&r).unwrap_err().code,"PT_TYPE");
 r["nodes"].as_array_mut().unwrap().push(json!({"id":"convert","op":"mask.fromScalar@1","inputs":{"source":{"node":"a","port":"out"}}}));r["nodes"][2]["inputs"]["a"]=json!({"node":"convert","port":"out"});r["nodes"][0]["inputs"]["value"]=json!({"value":2.});let p=plan(&r).unwrap();assert_eq!(generate(&p,||false).unwrap().outputs[0].pixels[0][0],1.);
 r["outputs"][0]["semantic"]=json!("data");assert_eq!(plan(&r).unwrap_err().code,"PT_TYPE");r["outputs"][0]["semantic"]=json!("mask");r["schema"]=json!("rw.texture.recipe/0.1");assert_eq!(plan(&r).unwrap_err().code,"PT_SCHEMA");
 let mut r=fixture("mask.union@1");r["nodes"][0]["inputs"]["value"]=json!({"value":1.1});assert_eq!(plan(&r).unwrap_err().code,"PT_RANGE");
}
