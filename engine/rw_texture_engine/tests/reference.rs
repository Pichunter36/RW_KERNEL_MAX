use rw_texture_engine::{parse_recipe,parse_instance,prepare,generate,describe_registry,ResourceRef,Plan};
use serde_json::{json,Value};
fn recipe()->Value{serde_json::from_str(include_str!("brick_recipe.json")).unwrap()}
fn reference()->ResourceRef{ResourceRef{scope:"SELF".into(),resource_uid:"res_brick_recipe_example".into(),accepted_revision:1,library_uid:None}}
fn instance(outputs:Vec<&str>)->Value{json!({"schema":"rw.texture.instance/0.1","recipeRef":{"scope":"SELF","resourceUid":"res_brick_recipe_example","acceptedRevision":1},"overrides":{},"seed":42,"tileSizeMm":[600,300],"bake":{"width":32,"height":16,"profile":"rw.pt.cpu.ref/1","outputs":outputs}})}
fn plan(r:&Value,i:&Value)->rw_texture_engine::Result<Plan>{prepare(&parse_recipe(&r.to_string())?,&parse_instance(&i.to_string())?,&reference())}
#[test]
fn brick_multi_output_and_determinism(){
 let r=recipe();let i=instance(vec!["baseColor","roughness","height","normal","mask"]);let p=plan(&r,&i).unwrap();assert_eq!(p.step_count(),10);let a=generate(&p,||false).unwrap();let b=generate(&p,||false).unwrap();assert_eq!((a.width,a.height),(32,16));assert_eq!(a.outputs.len(),5);for (x,y) in a.outputs.iter().zip(&b.outputs){assert_eq!(x.pixels,y.pixels);assert_eq!(x.pixels.len(),512);}
 assert_eq!(a.outputs[2].pixels,a.outputs[4].pixels);
 for n in a.outputs[3].pixels.iter(){assert!((n[0]*n[0]+n[1]*n[1]+n[2]*n[2]-1.).abs()<1e-5);assert!(n[2]>0.);}
 assert!(a.outputs[4].pixels.iter().any(|x|x[0]==1.));assert!(a.outputs[4].pixels.iter().any(|x|x[0]==0.));
 let mut shuffled=r.clone();shuffled["nodes"].as_array_mut().unwrap().reverse();shuffled["presentation"]=json!({"name":"Changed UI","nodePositions":{"uv":[12,34]}});let d=generate(&plan(&shuffled,&i).unwrap(),||false).unwrap();for (x,y) in a.outputs.iter().zip(&d.outputs){assert_eq!(x.pixels,y.pixels);}
}
#[test]
fn strict_grammar_types_cycles_and_budget(){
 let r=recipe();let i=instance(vec!["mask"]);
 assert!(parse_recipe(r#"{"schema":"a","schema":"b"}"#).is_err());assert!(parse_instance(&i.to_string().replace("\"seed\":42","\"seed\":null")).is_err());
 let mut bad=r.clone();bad["nodes"][1]["inputs"]["uv"]=json!({"node":"brick","port":"mask"});assert_eq!(plan(&bad,&i).unwrap_err().code,"PT_TYPE");
 let mut bad=r.clone();bad["nodes"].as_array_mut().unwrap().push(json!({"id":"loop","op":"math.abs@1","inputs":{"x":{"node":"loop","port":"out"}}}));assert_eq!(plan(&bad,&i).unwrap_err().code,"PT_CYCLE");
 let mut bad=r.clone();bad["nodes"][1]["inputs"]["mortar"]=json!({"param":"mortar","value":0.1});assert!(plan(&bad,&i).is_err());
 let mut bad=i.clone();bad["overrides"]=json!({"rows":7});assert!(plan(&r,&bad).is_err());
 let mut bad=i.clone();bad["bake"]["width"]=json!(4096);bad["bake"]["height"]=json!(4096);assert_eq!(plan(&r,&bad).unwrap_err().code,"PT_BUDGET");
 let mut bad=i.clone();bad["recipeRef"]["acceptedRevision"]=json!(2);assert_eq!(plan(&r,&bad).unwrap_err().code,"PT_DEPENDENCY");
 let p=plan(&r,&i).unwrap();assert_eq!(p.step_count(),2);let mut rows=0;assert_eq!(generate(&p,||{rows+=1;rows>2}).unwrap_err().code,"PT_CANCELLED");
}
fn minimal(nodes:Vec<Value>,out:&str,port:&str,semantic:&str,encoding:&str)->Value{json!({"schema":"rw.texture.recipe/0.2","domain":"texture2d","id":"fixture","tile":{"defaultSizeMm":[600,300],"boundary":"wrap"},"parameters":[],"dependencies":{},"nodes":nodes,"outputs":[{"id":"result","semantic":semantic,"source":{"node":out,"port":port},"encoding":encoding}]})}
fn node(id:&str,op:&str,inputs:Value)->Value{json!({"id":id,"op":op,"inputs":inputs})}
#[test]
fn checker_noise_and_numeric_reference(){
 let mut i=instance(vec!["result"]);i["bake"]["width"]=json!(4);i["bake"]["height"]=json!(4);
 let uv=node("uv","coord.uv@1",json!({}));let checker=node("p","pattern.checker@2",json!({"uv":{"node":"uv","port":"out"},"cells":{"value":[2,2]}}));let r=minimal(vec![uv.clone(),checker],"p","mask","mask","data8.r");let d=generate(&plan(&r,&i).unwrap(),||false).unwrap();assert_eq!(d.outputs[0].pixels.iter().map(|p|p[0]).collect::<Vec<_>>(),vec![0.,0.,1.,1.,0.,0.,1.,1.,1.,1.,0.,0.,1.,1.,0.,0.]);
 let n=node("noise","noise.value@1",json!({"uv":{"node":"uv","port":"out"},"cells":{"value":[2,2]},"seedOffset":{"value":0}}));let r=minimal(vec![uv,n],"noise","out","data","data8.r");let a=generate(&plan(&r,&i).unwrap(),||false).unwrap();i["seed"]=json!(43);let b=generate(&plan(&r,&i).unwrap(),||false).unwrap();assert_ne!(a.outputs[0].pixels,b.outputs[0].pixels);assert!(a.outputs[0].pixels.iter().all(|p|(0.0..=1.0).contains(&p[0])));
 let a=node("a","field.constant.float@1",json!({"value":{"value":1.}}));let b=node("b","field.constant.float@1",json!({"value":{"value":0.}}));let div=node("d","math.divide@1",json!({"a":{"node":"a","port":"out"},"b":{"node":"b","port":"out"}}));let r=minimal(vec![a,b,div],"d","out","data","data8.r");assert_eq!(generate(&plan(&r,&i).unwrap(),||false).unwrap_err().code,"PT_RANGE");
}
#[test]
fn runtime_capability_core_and_advanced(){let r=describe_registry();assert_eq!(r.len(),177);assert_eq!(r.iter().filter(|o|o.stage=="PT.1A").count(),36);assert_eq!(r.iter().filter(|o|o.stage=="PT.1B").count(),30);assert_eq!(r.iter().filter(|o|o.stage=="PT.3").count(),9);assert_eq!(r.iter().filter(|o|o.stage=="T5.B").count(),4);assert!(!r.iter().any(|o|o.id.starts_with("recipe.")));}

// One registry-driven functional smoke covers every implemented kernel/port, not a separate install gate per operation.
#[test]
fn dispatch_and_port_arity(){
 let i=instance(vec!["result"]);
 for op in describe_registry().into_iter().filter(|o|!o.id.starts_with("image.")){
  let mut nodes=vec![node("uv","coord.uv@1",json!({})),node("s","field.constant.float@1",json!({"value":{"value":0.5}})),node("c","field.constant.color3@1",json!({"value":{"value":[0.2,0.4,0.6]}})),node("rgba","field.constant.color4@1",json!({"value":{"value":[0.2,0.4,0.6,0.5]}})),node("data","field.constant.vec3@1",json!({"value":{"value":[0.1,0.2,0.3]}})),node("normal","normal.flat@1",json!({})),node("m","mask.constant@1",json!({"value":{"value":0.5}}))];
  let analytic=op.id.starts_with("maskShape.")||op.inputs.iter().chain(op.outputs.iter()).any(|p|matches!(p.ty.as_str(),"S.shape2"|"S.instances2"|"F.sdf2"|"F.id"));
  if analytic {nodes.push(node("shape","shape2.circle@1",json!({"centerMm":{"value":[0,0]},"radiusMm":{"value":10}})));nodes.push(node("distance","shape2.distance@1",json!({"shape":{"node":"shape","port":"shape"}})));}
  if op.id=="array.instanceData@2"||op.id.starts_with("instance."){nodes.push(node("array","array.linear@1",json!({"shape":{"node":"shape","port":"shape"},"arrayCount":{"value":2},"pitchOrExtentMm":{"value":12},"rotationDeg":{"value":0},"spacingMode":{"value":"pitch"},"alignment":{"value":"center"}})));if op.id.starts_with("instance."){nodes.push(node("ids","array.instanceData@2",json!({"instances":{"node":"array","port":"instances"},"seedOffset":{"value":0}})));}}
  if op.inputs.iter().any(|p|p.ty.as_str()=="F.height"){nodes.push(node("physical","height.fromScalar@1",json!({"source":{"node":"s","port":"out"},"amplitudeMm":{"value":2},"baseMm":{"value":0}})));}
  let mut inputs=serde_json::Map::new();
  for p in &op.inputs{let v=match p.ty.as_str(){
   "F.height"=>json!({"node":"physical","port":"height"}),"S.shape2"=>json!({"node":"shape","port":"shape"}),"S.instances2"=>json!({"node":"array","port":"instances"}),"F.id"=>json!({"node":"ids","port":"id"}),"F.sdf2"=>json!({"node":"distance","port":"sdf"}),"F.mask"=>json!({"node":"m","port":"out"}),"F.vec2"=>json!({"node":"uv","port":"out"}),"F.float"=>json!({"node":"s","port":"out"}),"F.color3"=>json!({"node":"c","port":"out"}),"F.color4"=>json!({"node":"rgba","port":"out"}),"F.vec3"=>json!({"node":"data","port":"out"}),"F.normalTS"=>json!({"node":"normal","port":"out"}),
   "U.bool"=>json!({"value":true}),"U.int"=>json!({"value":match p.id.as_str(){"seedOffset"=>0,"instanceId"=>1,"octaves"=>2,_=>4}}),"U.ivec2"=>json!({"value":[2,2]}),
   "U.float"=>json!({"value":match p.id.as_str(){"minHeightMm"|"low"|"inMin"|"outMin"|"rotationRad"|"black"|"outLow"=>0.0,"maxHeightMm"|"high"|"inMax"|"outMax"|"white"|"outHigh"=>1.0,"mortar"=>0.1,"radius"=>0.25,"cornerRadiusMm"|"chamferMm"=>0.1,"sweepDeg"=>120.,"radiusMm"=>10.,"outerRadiusMm"=>2.,"innerRadiusMm"=>1.,"lengthMm"=>4.,"widthMm"=>2.,_=>0.5}}),
   "U.vec2"=>json!({"value":match p.id.as_str(){"knot0"=>[-8.,2.],"knot1"=>[-5.,2.],"knot2"=>[-3.,1.],"knot3"=>[-1.,0.5],"knot4"=>[0.,0.],"pathStartMm"=>[-10.,0.],"pathCornerMm"=>[0.,10.],"pathEndMm"=>[10.,0.],"periodMm"=>[10.,10.],"featureSizeMm"=>[4.,4.],_=>[0.5,0.5]}}),"U.vec3"|"U.color3"=>json!({"value":[0.1,0.2,0.3]}),"U.color4"=>json!({"value":[0.1,0.2,0.3,1.0]}),
   "U.enum"=>json!({"value":match p.id.as_str(){"profileMode"|"customInterpolation"=>"linear","axis"=>"u","mode"=>"triangle","boundary"=>"wrap","interpolation"=>"bilinear","blendMode"=>"mix","spacingMode"=>"pitch","alignment"=>"center","orientation"|"pathOrientation"=>"fixed","mirrorAxes"=>"both","microMode"=>"brushed","periodicShape"=>"circle","periodicRelief"=>"sinusoidal",_=>panic!("enum {} for {}",p.id,op.id)}}),
   "U.ramp"=>json!({"value":[{"position":0.0,"color":[0.0,0.0,0.0]},{"position":1.0,"color":[1.0,1.0,1.0]}]}),_=>panic!("type {}",p.ty.as_str())};inputs.insert(p.id.clone(),v);}
  nodes.push(node("target",&op.id,Value::Object(inputs)));
  for port in &op.outputs{let mut n=nodes.clone();let (source,output,semantic,encoding)=match port.ty.as_str(){
   "F.height"=>{n.push(node("height_preview","height.normal@1",json!({"height":{"node":"target","port":port.id}})));("height_preview","out","normalTS","normal8.rgb")},
   "F.vec2"=>{n.push(node("split","coord.split@1",json!({"uv":{"node":"target","port":port.id}})));("split","u","data","data8.r")},
   "F.id"=>{n.push(node("id_preview","instance.visualize@1",json!({"id":{"node":"target","port":port.id}})));("id_preview","out","data","data8.r")},"S.instances2"=>{n.push(node("as_shape","instance.toShape@1",json!({"instances":{"node":"target","port":port.id}})));n.push(node("coverage","shape2.coverage@1",json!({"shape":{"node":"as_shape","port":"shape"}})));("coverage","mask","mask","data8.r")},"S.shape2"=>{n.push(node("coverage","shape2.coverage@1",json!({"shape":{"node":"target","port":port.id}})));("coverage","mask","mask","data8.r")},"F.sdf2"=>{n.push(node("sdfmask","sdf.mask@1",json!({"sdf":{"node":"target","port":port.id},"featherMm":{"value":1.}})));("sdfmask","mask","mask","data8.r")},"F.mask"=>("target",port.id.as_str(),"mask","data8.r"),"F.float"=>("target",port.id.as_str(),"data","data8.r"),"F.vec3"=>("target",port.id.as_str(),"packedData","data8.rgb"),"F.color3"=>("target",port.id.as_str(),"color","srgb8.rgb"),"F.color4"=>("target",port.id.as_str(),"colorAlpha","srgb8.rgba"),"F.normalTS"=>("target",port.id.as_str(),"normalTS","normal8.rgb"),_=>panic!("output type {}",port.ty.as_str())};
   let mut r=minimal(n,source,output,semantic,encoding);if analytic {r["tile"]["boundary"]=json!("clamp");}let p=plan(&r,&i).unwrap_or_else(|e|panic!("{} {}: {e}",op.id,port.id));let d=generate(&p,||false).unwrap_or_else(|e|panic!("{} {}: {e}",op.id,port.id));assert!(d.outputs[0].pixels.iter().flatten().all(|v|v.is_finite()));
  }
 }
}

// Encoding is validated by decoding actual PNG payloads with the pinned library.
fn decode_png(bytes:&[u8])->Vec<u8>{
 let mut reader=png::Decoder::new(std::io::Cursor::new(bytes)).read_info().unwrap();
 let mut buf=vec![0;reader.output_buffer_size().unwrap()];
 let info=reader.next_frame(&mut buf).unwrap();buf.truncate(info.buffer_size());buf
}
fn has_chunk(bytes:&[u8],tag:&[u8;4])->bool{
 let mut pos=8;while pos+12<=bytes.len(){let len=u32::from_be_bytes(bytes[pos..pos+4].try_into().unwrap()) as usize;if len>bytes.len()-pos-12{return false;}if &bytes[pos+4..pos+8]==tag{return true;}pos+=len+12;}false
}
#[test]
fn png_encodings_and_transactional_clipping(){
 use rw_texture_engine::{generate_encoded,ClippingPolicy};use sha2::{Digest,Sha256};
 let mut i=instance(vec!["result"]);i["bake"]["width"]=json!(2);i["bake"]["height"]=json!(1);
 for (op,inputs,semantic,encoding,expected,depth,color,srgb) in [
  ("field.constant.color3@1",json!({"value":{"value":[0.,0.5,1.]}}),"color","srgb8.rgb",vec![0,188,255],8,2,true),
  ("field.constant.color4@1",json!({"value":{"value":[0.,0.5,1.,0.5]}}),"colorAlpha","srgb8.rgba",vec![0,188,255,128],8,6,true),
  ("field.constant.float@1",json!({"value":{"value":0.5}}),"data","data8.r",vec![128],8,0,false),
  ("field.constant.float@1",json!({"value":{"value":0.5}}),"height","data16.r",vec![128,0],16,0,false),
  ("field.constant.vec3@1",json!({"value":{"value":[0.,0.5,1.]}}),"packedData","data8.rgb",vec![0,128,255],8,2,false),
  ("normal.flat@1",json!({}),"normalTS","normal8.rgb",vec![128,128,255],8,2,false),
 ]{
  let r=minimal(vec![node("target",op,inputs)],"target","out",semantic,encoding);let p=plan(&r,&i).unwrap();
  let a=generate_encoded(&p,ClippingPolicy::Reject,||false).unwrap();let b=generate_encoded(&p,ClippingPolicy::Reject,||false).unwrap();let o=&a.outputs[0];
  assert_eq!(o.png,b.outputs[0].png);assert_eq!(o.sha256,format!("{:x}",Sha256::digest(&o.png)));assert_eq!(decode_png(&o.png),expected.repeat(2));
  assert_eq!((o.png[24],o.png[25]),(depth,color));assert_eq!(has_chunk(&o.png,b"sRGB"),srgb);assert!(o.channels.iter().all(|r|r.clipped==0));
  let fields=rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();
  assert_eq!(fields.fields()[0].channel_ranges(),o.channels.as_slice());
  if semantic=="normalTS" {assert_eq!(&fields.fields()[0].pixels()[0][..3],&[0.,0.,1.]);}
  if semantic=="color" {assert_eq!(fields.fields()[0].pixels()[0][1],0.5);}

 }
 let r=minimal(vec![node("target","field.constant.color3@1",json!({"value":{"value":[-0.25,0.5,1.25]}}))],"target","out","color","srgb8.rgb");let p=plan(&r,&i).unwrap();
 assert_eq!(generate_encoded(&p,ClippingPolicy::Reject,||false).unwrap_err().code,"PT_RANGE");
 assert_eq!(rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap_err().code,"PT_RANGE");
 let a=generate_encoded(&p,ClippingPolicy::AllowReported,||false).unwrap();assert_eq!(a.outputs[0].channels[0].min,-0.25);assert_eq!(a.outputs[0].channels[2].max,1.25);assert_eq!(a.outputs[0].channels.iter().map(|r|r.clipped).collect::<Vec<_>>(),vec![2,0,2]);assert_eq!(decode_png(&a.outputs[0].png),vec![0,188,255,0,188,255]);
 let mut n=0;assert_eq!(generate_encoded(&p,ClippingPolicy::AllowReported,||{n+=1;n>3}).unwrap_err().code,"PT_CANCELLED");
 let r=minimal(vec![node("target","field.constant.color4@1",json!({"value":{"value":[0.,0.5,1.,0.5]}}))],"target","out","colorAlpha","srgb8.rgba");i["bake"]["width"]=json!(4096);i["bake"]["height"]=json!(4096);let p=plan(&r,&i).unwrap();assert_eq!(generate_encoded(&p,ClippingPolicy::Reject,||false).unwrap_err().code,"PT_BUDGET");
}
#[test]
fn semantic_identity_is_order_independent_and_content_sensitive(){
 use rw_texture_engine::{generate_encoded,ClippingPolicy};
 let r=recipe();let i=instance(vec!["baseColor","roughness","height","normal","mask"]);let p=plan(&r,&i).unwrap();let key=p.semantic_identity().clone();
 let mut reordered=r.clone();for k in ["nodes","parameters","outputs"]{reordered[k].as_array_mut().unwrap().reverse();}reordered["presentation"]=json!({"name":"Changed UI","nodePositions":{"uv":[12,34]}});
 let mut j=i.clone();j["bake"]["outputs"].as_array_mut().unwrap().reverse();j["overrides"]["columns"]=json!(3);
 assert_eq!(&key,plan(&reordered,&j).unwrap().semantic_identity());
 for (path,value) in [("seed",json!(43)),("tileSizeMm",json!([601,300]))]{let mut j=i.clone();j[path]=value;let other=plan(&r,&j).unwrap();assert_eq!(key.recipe_sha256,other.semantic_identity().recipe_sha256);assert_ne!(key.generation_sha256,other.semantic_identity().generation_sha256);}
 let mut j=i.clone();j["bake"]["width"]=json!(33);assert_ne!(key.generation_sha256,plan(&r,&j).unwrap().semantic_identity().generation_sha256);
 let mut j=i.clone();j["bake"]["profile"]=json!("rw.pt.cpu.preview/1");assert_ne!(key.generation_sha256,plan(&r,&j).unwrap().semantic_identity().generation_sha256);
 let mut j=i.clone();j["overrides"]["mortar"]=json!(0.1);assert_ne!(key.generation_sha256,plan(&r,&j).unwrap().semantic_identity().generation_sha256);
 let mut j=i.clone();j["bake"]["outputs"]=json!(["mask"]);assert_ne!(key.generation_sha256,plan(&r,&j).unwrap().semantic_identity().generation_sha256);
 let mut changed=r.clone();let height=changed["outputs"].as_array_mut().unwrap().iter_mut().find(|o|o["id"]=="height").unwrap();height["encoding"]=json!("data8.r");assert_ne!(key.recipe_sha256,plan(&changed,&i).unwrap().semantic_identity().recipe_sha256);
 let a=generate_encoded(&p,ClippingPolicy::Reject,||false).unwrap();let b=generate_encoded(&plan(&reordered,&j_with_all(&i)).unwrap(),ClippingPolicy::Reject,||false).unwrap();
 assert_eq!(a.identity,b.identity);for o in &a.outputs{assert_eq!(o.sha256,b.outputs.iter().find(|v|v.id==o.id).unwrap().sha256);}
}
fn j_with_all(i:&Value)->Value{let mut j=i.clone();j["bake"]["outputs"].as_array_mut().unwrap().reverse();j}

fn lit(v:Value)->Value{json!({"value":v})}
fn edge(n:&str,p:&str)->Value{json!({"node":n,"port":p})}
fn small(w:u32,h:u32)->Value{let mut i=instance(vec!["result"]);i["bake"]["width"]=json!(w);i["bake"]["height"]=json!(h);i}
fn values(r:&Value,i:&Value)->Vec<[f32;4]>{generate(&plan(r,i).unwrap(),||false).unwrap().outputs[0].pixels.as_ref().clone()}
fn near(a:f32,b:f32){assert!((a-b).abs()<2e-5,"{a} != {b}");}
fn uv_node()->Value{node("uv","coord.uv@1",json!({}))}
fn constant(id:&str,v:f32)->Value{node(id,"field.constant.float@1",json!({"value":lit(json!(v))}))}

#[test]
fn advanced_channels_three_ports_and_data_semantics(){
 for (constant_op,split,combine,port,semantic,encoding) in [
  ("field.constant.color3@1","channel.splitRGB@1","channel.combineRGB@1","color","color","srgb8.rgb"),
  ("field.constant.vec3@1","channel.splitData@1","channel.packData@1","data","packedData","data8.rgb")]{
    let nodes=vec![node("source",constant_op,json!({"value":lit(json!([0.125,0.5,0.875]))})),node("split",split,json!({(port):edge("source","out")})),node("join",combine,json!({"r":edge("split","b"),"g":edge("split","r"),"b":edge("split","g")}))];
    let r=minimal(nodes,"join","out",semantic,encoding);assert_eq!(values(&r,&small(3,2)),vec![[0.875,0.125,0.5,0.];6]);
 }
}
#[test]
fn advanced_resampling_wrap_clamp_and_negative_coordinates(){
 let nodes=vec![uv_node(),node("split","coord.split@1",json!({"uv":edge("uv","out")})),node("shift","coord.transform@1",json!({"uv":edge("uv","out"),"pivot":lit(json!([0.,0.])),"scale":lit(json!([1.,1.])),"rotationRad":lit(json!(0.)),"offset":lit(json!([-0.25,0.]))})),node("sample","field.resample.float@1",json!({"source":edge("split","u"),"uv":edge("shift","out"),"interpolation":lit(json!("nearest")),"boundary":lit(json!("wrap"))}))];
 let mut r=minimal(nodes,"sample","out","data","data8.r");let i=small(4,1);
 assert_eq!(values(&r,&i).iter().map(|v|v[0]).collect::<Vec<_>>(),vec![0.875,0.125,0.375,0.625]);
 r["nodes"][2]["inputs"]["offset"]=lit(json!([-0.125,0.]));r["nodes"][3]["inputs"]["interpolation"]=lit(json!("bilinear"));
 assert_eq!(values(&r,&i).iter().map(|v|v[0]).collect::<Vec<_>>(),vec![0.5,0.25,0.5,0.75]);
 r["nodes"][3]["inputs"]["boundary"]=lit(json!("clamp"));assert_eq!(plan(&r,&i).unwrap_err().code,"PT_RANGE");r["tile"]["boundary"]=json!("clamp");assert_eq!(values(&r,&i)[0][0],0.125);
}
#[test]
fn advanced_noise_periodic_and_seeded(){
 for (op,ports) in [("noise.worley@1",vec!["f1","f2","cellId"]),("noise.gradient@1",vec!["out"])]{
 let mut inputs=json!({"uv":edge("uv","out"),"cells":lit(json!([3,2])),"seedOffset":lit(json!(-7))});if op=="noise.worley@1"{inputs["jitter"]=lit(json!(1.));}
 let mut r=minimal(vec![uv_node(),node("noise",op,inputs)],"noise",ports[0],"data","data8.r");
 r["outputs"]=json!(ports.iter().map(|p|json!({"id":p,"semantic":"data","encoding":"data8.r","source":{"node":"noise","port":p}})).collect::<Vec<_>>());
 let mut i=small(8,4);i["bake"]["outputs"]=json!(ports);let a=generate(&plan(&r,&i).unwrap(),||false).unwrap();let b=generate(&plan(&r,&i).unwrap(),||false).unwrap();for (a,b) in a.outputs.iter().zip(&b.outputs){assert_eq!(a.pixels,b.pixels);}
 if op=="noise.worley@1"{for k in 0..32{assert!(a.outputs[0].pixels[k][0]>=0.&&a.outputs[0].pixels[k][0]<=a.outputs[1].pixels[k][0]);assert!((0.0..1.0).contains(&a.outputs[2].pixels[k][0]));}}
 else{assert!(a.outputs[0].pixels.iter().any(|v|v[0]<0.));assert!(a.outputs[0].pixels.iter().any(|v|v[0]>0.));}
 r["nodes"].as_array_mut().unwrap().push(node("shift","coord.transform@1",json!({"uv":edge("uv","out"),"pivot":lit(json!([0.,0.])),"scale":lit(json!([1.,1.])),"rotationRad":lit(json!(0.)),"offset":lit(json!([-1.,1.]))})));r["nodes"][1]["inputs"]["uv"]=edge("shift","out");
 let shifted=generate(&plan(&r,&i).unwrap(),||false).unwrap();for (a,b) in a.outputs.iter().zip(&shifted.outputs){for (x,y) in a.pixels.iter().zip(b.pixels.iter()){near(x[0],y[0]);}}
 i["seed"]=json!(43);let changed=generate(&plan(&r,&i).unwrap(),||false).unwrap();assert_ne!(shifted.outputs[0].pixels,changed.outputs[0].pixels);
 }
}
#[test]
fn advanced_neighborhood_wrap_and_scratch_budget(){
 // 4 x 1 ramp of pixel centers, dilate/erode include wrapped opposite edge.
 let mut r=minimal(vec![uv_node(),node("split","coord.split@1",json!({"uv":edge("uv","out")})),node("f","filter.dilate@1",json!({"source":edge("split","u"),"radiusPx":lit(json!(1)),"boundary":lit(json!("wrap"))}))],"f","out","data","data8.r");let i=small(4,1);
 assert_eq!(values(&r,&i).iter().map(|p|p[0]).collect::<Vec<_>>(),vec![0.875,0.625,0.875,0.875]);
 let p=plan(&r,&i).unwrap();assert_eq!(p.memory_upper_bound(),16*1024*1024+4*16*5); // uv, split 2, result, scratch
 r["nodes"][2]["op"]=json!("filter.erode@1");assert_eq!(values(&r,&i).iter().map(|p|p[0]).collect::<Vec<_>>(),vec![0.125,0.125,0.375,0.125]);
 r["nodes"][2]["op"]=json!("filter.blur@1");r["nodes"][2]["inputs"]=json!({"source":edge("split","u"),"sigmaPx":lit(json!(0.)),"boundary":lit(json!("wrap"))});assert_eq!(values(&r,&i).iter().map(|p|p[0]).collect::<Vec<_>>(),vec![0.125,0.375,0.625,0.875]);
 r["nodes"][2]["inputs"]["sigmaPx"]=lit(json!(1.));let v=values(&r,&i);near(v.iter().map(|p|p[0]).sum::<f32>(),2.);near(v[0][0]+v[3][0],1.);assert!(v[0][0]>0.125);
 let mut calls=0;assert_eq!(generate(&plan(&r,&i).unwrap(),||{calls+=1;calls>3}).unwrap_err().code,"PT_CANCELLED"); // second filter pass
 r["nodes"][2]["inputs"]["sigmaPx"]=lit(json!(33.));assert_eq!(plan(&r,&i).unwrap_err().code,"PT_RANGE");
}
#[test]
fn advanced_normals(){
 let nodes=vec![uv_node(),node("split","coord.split@1",json!({"uv":edge("uv","out")})),node("height","normal.fromHeight@1",json!({"height":edge("split","v"),"amplitudeMm":lit(json!(300.)),"boundary":lit(json!("wrap"))})),node("flat","normal.flat@1",json!({})),node("flip","normal.flipGreen@1",json!({"normal":edge("height","out")})),node("rnm","normal.combine@1",json!({"base":edge("flat","out"),"detail":edge("flip","out")}))];
 let r=minimal(nodes,"rnm","out","normalTS","normal8.rgb");let n=values(&r,&small(3,3))[4];near(n[0],0.);near(n[1],1./2f32.sqrt());near(n[2],1./2f32.sqrt());
}
#[test]
fn advanced_invalid_real_math_and_budget(){
 let r=minimal(vec![constant("s",-1.),node("sqrt","math.sqrt@1",json!({"x":edge("s","out")}))],"sqrt","out","data","data8.r");assert!(generate(&plan(&r,&small(1,1)).unwrap(),||false).is_err());
 let r=minimal(vec![uv_node(),node("noise","noise.worley@1",json!({"uv":edge("uv","out"),"cells":lit(json!([4,4])),"seedOffset":lit(json!(0)),"jitter":lit(json!(1.))}))],"noise","f1","data","data8.r");assert_eq!(plan(&r,&small(512,512)).unwrap_err().code,"PT_BUDGET");
}

// On-demand profiling, not an install gate.
#[test]
#[ignore = "manual CPU reference timings; use --release -- --ignored --nocapture"]
fn profile_advanced_reference(){
 for (op,port) in [("noise.gradient@1","out"),("noise.worley@1","f1")]{
  let mut inputs=json!({"uv":edge("uv","out"),"cells":lit(json!([8,8])),"seedOffset":lit(json!(0))});if op=="noise.worley@1"{inputs["jitter"]=lit(json!(1.));}
  let r=minimal(vec![uv_node(),node("noise",op,inputs)],"noise",port,"data","data8.r");
  for side in [64,128,256,512]{let i=small(side,side);let t=std::time::Instant::now();match plan(&r,&i){Ok(p)=>{let prepare=t.elapsed();let t=std::time::Instant::now();let d=generate(&p,||false).unwrap();println!("{op} {side}x{side}: prepare={prepare:?} evaluate={:?} estimatedBytes={} work={} texels={}",t.elapsed(),p.memory_upper_bound(),p.work_upper_bound(),d.outputs[0].pixels.len());},Err(e)=>println!("{op} {side}x{side}: {}",e.code)}}
 }
}

#[test]
fn worley_zero_jitter_distance_and_cell_id(){
 let r=minimal(vec![uv_node(),node("noise","noise.worley@1",json!({"uv":edge("uv","out"),"cells":lit(json!([2,2])),"seedOffset":lit(json!(0)),"jitter":lit(json!(0.))}))],"noise","f1","data","data8.r");
 let v=values(&r,&small(2,2));assert!(v.iter().all(|x|x[0]==0.));
 let mut r=r;r["outputs"][0]["source"]["port"]=json!("f2");assert!(values(&r,&small(2,2)).iter().all(|x|x[0]==1.));
 r["outputs"][0]["source"]["port"]=json!("cellId");let v=values(&r,&small(2,2));
 // Independent SHA-256 wire golden: path=[noise], seed=42, offset=0, octave=0, x=0,y=0,lane=2.
 near(v[0][0], 0.89542680978775024f32);
}

#[test]
fn bundled_recipes_preview_all_outputs_and_overrides(){
 use rw_texture_engine::{builtin_catalog,preview_builtin,BuiltinPreviewRequest};
 use std::collections::BTreeMap;
 let catalog=builtin_catalog().unwrap();assert_eq!(catalog.len(),210);
 for row in &catalog{
  let id=row["id"].as_str().unwrap();let tile=row["tile"]["defaultSizeMm"].as_array().unwrap();
  for o in row["outputs"].as_array().unwrap(){
   let mut req=BuiltinPreviewRequest{recipe_id:id.into(),overrides:BTreeMap::new(),seed:42,tile_size_mm:[tile[0].as_f64().unwrap(),tile[1].as_f64().unwrap()],width:64,height:64,output:o["id"].as_str().unwrap().into()};
   let a=preview_builtin(&req,||false).unwrap_or_else(|e|panic!("{id} {}: {e}",req.output));
   let b=preview_builtin(&req,||false).unwrap();assert_eq!(a.outputs.len(),1);assert_eq!(a.outputs[0].png,b.outputs[0].png);assert!(!decode_png(&a.outputs[0].png).is_empty());
   req.width=1025;assert_eq!(preview_builtin(&req,||false).unwrap_err().code,"PT_BUDGET");
  }
 }
 let mut req=BuiltinPreviewRequest{recipe_id:"checker".into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:[100.,100.],width:64,height:64,output:"mask".into()};
 let a=preview_builtin(&req,||false).unwrap();req.overrides.insert("cells".into(),json!([4,4]));let b=preview_builtin(&req,||false).unwrap();assert_ne!(a.outputs[0].png,b.outputs[0].png);
 req.overrides.insert("cells".into(),json!([3,4]));assert!(preview_builtin(&req,||false).is_err());req.overrides.clear();assert_eq!(preview_builtin(&req,||true).unwrap_err().code,"PT_CANCELLED");
 req.recipe_id="notBundled".into();assert_eq!(preview_builtin(&req,||false).unwrap_err().code,"PT_UNSUPPORTED");
}

#[test]
fn bundled_material_draft_set_matches_individual_outputs(){
 use rw_texture_engine::{builtin_catalog,preview_builtin,bake_builtin_draft,BuiltinPreviewRequest};
 use std::collections::BTreeMap;
 for row in builtin_catalog().unwrap(){
  let tile=&row["tile"]["defaultSizeMm"];let outputs=row["outputs"].as_array().unwrap();
  let mut request=BuiltinPreviewRequest{recipe_id:row["id"].as_str().unwrap().into(),overrides:BTreeMap::new(),seed:17,tile_size_mm:[tile[0].as_f64().unwrap(),tile[1].as_f64().unwrap()],width:64,height:64,output:outputs[0]["id"].as_str().unwrap().into()};
  let set=bake_builtin_draft(&request,||false).unwrap_or_else(|e|panic!("{}: {e}",request.recipe_id));
  assert_eq!(set.outputs.len(),outputs.len());
  for o in &set.outputs {request.output=o.id.clone();let single=preview_builtin(&request,||false).unwrap();assert_eq!(o.png,single.outputs[0].png);assert_eq!(o.sha256,single.outputs[0].sha256);assert!(o.channels.iter().all(|r|r.clipped==0));}
  assert_eq!(bake_builtin_draft(&request,||true).unwrap_err().code,"PT_CANCELLED");
  request.output="unknown".into();assert_eq!(bake_builtin_draft(&request,||false).unwrap_err().code,"PT_SCHEMA");
 }
}

#[test]
fn bundled_staging_rejects_tampered_payload_and_request(){
 use rw_texture_engine::{stage_builtin_set,validate_builtin_payload,BuiltinPreviewRequest};
 use std::collections::BTreeMap;
 let mut req=BuiltinPreviewRequest{recipe_id:"checker".into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:[100.,100.],width:64,height:64,output:"mask".into()};
 let staged=stage_builtin_set(&req,||false).unwrap();assert_eq!(staged.request().width,64);assert_eq!(staged.draft().outputs.len(),2);
 let mut draft=staged.into_draft();validate_builtin_payload(&req,&draft).unwrap();
 req.seed=1;assert_eq!(validate_builtin_payload(&req,&draft).unwrap_err().code,"PT_COMMIT");req.seed=0;
 draft.outputs[0].png[32]^=1;assert_eq!(validate_builtin_payload(&req,&draft).unwrap_err().code,"PT_COMMIT");draft.outputs[0].png[32]^=1;
 draft.outputs.swap(0,1);assert_eq!(validate_builtin_payload(&req,&draft).unwrap_err().code,"PT_COMMIT");draft.outputs.swap(0,1);
 draft.outputs.pop();assert_eq!(validate_builtin_payload(&req,&draft).unwrap_err().code,"PT_COMMIT");
}

#[test]
fn bundled_preview_1024_admission_and_actual_checker(){
 use rw_texture_engine::{builtin_catalog,preview_builtin,BuiltinPreviewRequest};
 use std::collections::BTreeMap;
 // Catalog validates full default plans for every recipe at 1024 square.
 assert_eq!(builtin_catalog().unwrap().len(),210);
 let mut req=BuiltinPreviewRequest{recipe_id:"checker".into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:[100.,50.],width:1024,height:512,output:"mask".into()};
 let d=preview_builtin(&req,||false).unwrap();assert_eq!((d.width,d.height),(1024,512));assert_eq!(decode_png(&d.outputs[0].png).len(),1024*512);
 req.width=1025;assert_eq!(preview_builtin(&req,||false).unwrap_err().code,"PT_BUDGET");
}

#[test]
#[ignore]
fn profile_bundled_high_resolution_sets(){
 use rw_texture_engine::{builtin_catalog,stage_builtin_set,BuiltinPreviewRequest};
 use std::collections::BTreeMap;
 for row in builtin_catalog().unwrap(){for side in [512,1024]{
  let tile=&row["tile"]["defaultSizeMm"];let req=BuiltinPreviewRequest{recipe_id:row["id"].as_str().unwrap().into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:[tile[0].as_f64().unwrap(),tile[1].as_f64().unwrap()],width:side,height:side,output:row["outputs"][0]["id"].as_str().unwrap().into()};
  let start=std::time::Instant::now();let set=stage_builtin_set(&req,||false).unwrap();let bytes:usize=set.draft().outputs.iter().map(|o|o.png.len()).sum();println!("{} {}x{}: {:?}, {} encoded bytes",req.recipe_id,side,side,start.elapsed(),bytes);
 }}
}

#[test]
fn production_profile_is_separate_and_bounded(){
 use rw_texture_engine::{BuiltinPreviewRequest,prepare_builtin_production,stage_builtin_production,stage_builtin_set};
 use std::collections::BTreeMap;
 let mut r=BuiltinPreviewRequest{recipe_id:"checker".into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:[100.,50.],width:64,height:32,output:"mask".into()};
 let a=stage_builtin_set(&r,||false).unwrap();let b=stage_builtin_production(&r,||false).unwrap();
 assert_eq!(b.draft().profile,"rw.pt.cpu.production/1");assert_ne!(a.draft().identity.generation_sha256,b.draft().identity.generation_sha256);
 for (x,y) in a.draft().outputs.iter().zip(&b.draft().outputs){assert_eq!(x.png,y.png);}
 r.width=2048;r.height=1024;assert_eq!(prepare_builtin_production(&r).unwrap().dimensions(),[2048,1024]);assert_eq!(stage_builtin_set(&r,||false).unwrap_err().code,"PT_BUDGET");
 r.width=4096;r.height=4096;assert_eq!(prepare_builtin_production(&r).unwrap().dimensions(),[4096,4096]);assert_eq!(stage_builtin_production(&r,||true).unwrap_err().code,"PT_CANCELLED");
 r.width=4097;assert_eq!(prepare_builtin_production(&r).unwrap_err().code,"PT_BUDGET");
}
#[test]
#[ignore = "explicit workstation timing and memory acceptance; may take substantial resources"]
fn profile_bundled_production_sets(){
 use rw_texture_engine::{builtin_catalog,BuiltinPreviewRequest,prepare_builtin_production,stage_builtin_production};
 use std::collections::BTreeMap;
 for row in builtin_catalog().unwrap(){for side in [2048,4096]{
  let r=BuiltinPreviewRequest{recipe_id:row["id"].as_str().unwrap().into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:[row["tile"]["defaultSizeMm"][0].as_f64().unwrap(),row["tile"]["defaultSizeMm"][1].as_f64().unwrap()],width:side,height:side,output:row["outputs"][0]["id"].as_str().unwrap().into()};
  let p=prepare_builtin_production(&r).unwrap();let start=std::time::Instant::now();let set=stage_builtin_production(&r,||false).unwrap();
  println!("{} {}: {:?}, field peak bound {} bytes, work {}, PNG bytes {}",r.recipe_id,side,start.elapsed(),p.memory_upper_bound(),p.work_upper_bound(),set.draft().outputs.iter().map(|o|o.png.len()).sum::<usize>());
 }}
}

#[test]
fn exact_image_dependency_and_incremental_field_cache(){
 use rw_texture_engine::{ResolvedImage,prepare_with_images,generate_cached,FieldCache,ImageOperation};
 let mut png=Vec::new();{let mut enc=png::Encoder::new(&mut png,2,1);enc.set_color(png::ColorType::Grayscale);enc.set_depth(png::BitDepth::Sixteen);let mut w=enc.write_header().unwrap();w.write_image_data(&[0,0,128,0]).unwrap();w.finish().unwrap();}
 let pin=ResourceRef{scope:"SELF".into(),resource_uid:"workspace_test_image".into(),accepted_revision:1,library_uid:None};
 let mut r=minimal(vec![node("uv","coord.uv@1",json!({})),node("sample","image.sampleScalar@1",json!({"image":{"dependency":"source"},"uv":{"node":"uv","port":"out"},"channel":{"value":"r"},"interpolation":{"value":"nearest"},"boundary":{"value":"wrap"}})),node("levels","filter.levels@1",json!({"source":{"node":"sample","port":"out"},"black":{"value":0},"white":{"value":1},"gamma":{"value":1},"outLow":{"value":0},"outHigh":{"value":1}}))],"levels","out","height","data16.r");
 r["dependencies"]=json!({"source":{"kind":"IMAGE","ref":{"scope":"SELF","resourceUid":"workspace_test_image","acceptedRevision":1},"imageOperations":[{"kind":"crop","x":1,"y":0,"width":1,"height":1}]}});
 let ops=[ImageOperation::Crop{x:1,y:0,width:1,height:1}];let image=ResolvedImage::decode_prepared(pin,&png,"DATA",&ops,||false).unwrap();let images=std::collections::BTreeMap::from([("source".to_owned(),image)]);
 let mut i=instance(vec!["result"]);i["bake"]["profile"]=json!("rw.pt.cpu.preview/1");let instance=parse_instance(&i.to_string()).unwrap();let recipe=parse_recipe(&r.to_string()).unwrap();
 assert!(prepare(&recipe,&instance,&reference()).is_err());let p=prepare_with_images(&recipe,&instance,&reference(),&images).unwrap();let mut cache=FieldCache::new(1024*1024);let d=generate_cached(&p,&mut cache,||false).unwrap();assert!(d.outputs[0].pixels.iter().all(|v|(v[0]-32768.0/65535.0).abs()<1e-5));assert_eq!(cache.misses,3);
 r["nodes"][2]["inputs"]["gamma"]["value"]=json!(2);let p2=prepare_with_images(&parse_recipe(&r.to_string()).unwrap(),&instance,&reference(),&images).unwrap();let d2=generate_cached(&p2,&mut cache,||false).unwrap();assert_eq!(cache.hits,2);assert_eq!(cache.misses,4);assert!(d2.outputs[0].pixels[0][0]>d.outputs[0].pixels[0][0]);assert_ne!(p.semantic_identity().recipe_sha256,p2.semantic_identity().recipe_sha256);
}

#[test]
fn all_output_semantics_and_native_png_encodings(){
 use rw_texture_engine::{output_field_type,generate_encoded,validate_generated_payload,ClippingPolicy};
 let cases=[("baseColor","srgb8.rgb","F.color3"),("color","srgb8.rgb","F.color3"),("emissionColor","srgb8.rgb","F.color3"),("colorAlpha","srgb8.rgba","F.color4"),("packedData","data8.rgb","F.vec3"),("normalTS","normal8.rgb","F.normalTS"),
 ("height","data8.r","F.float"),("height","data16.r","F.float"),("roughness","data8.r","F.float"),("roughness","data16.r","F.float"),("metalness","data8.r","F.float"),("metalness","data16.r","F.float"),("coat","data8.r","F.float"),("coat","data16.r","F.float"),("ao","data8.r","F.float"),("ao","data16.r","F.float"),("mask","data8.r","F.mask"),("mask","data16.r","F.mask"),("data","data8.r","F.float"),("data","data16.r","F.float")];
 for (semantic,encoding,ty) in cases{
  assert_eq!(output_field_type(semantic,encoding),Some(ty));
  let (op,inputs)=match ty{"F.mask"=>("mask.constant@1",json!({"value":{"value":0.5}})),"F.float"=>("field.constant.float@1",json!({"value":{"value":0.5}})),"F.color3"=>("field.constant.color3@1",json!({"value":{"value":[0.25,0.5,0.75]}})),"F.color4"=>("field.constant.color4@1",json!({"value":{"value":[0.25,0.5,0.75,1.0]}})),"F.vec3"=>("field.constant.vec3@1",json!({"value":{"value":[0.25,0.5,0.75]}})),"F.normalTS"=>("normal.flat@1",json!({})),_=>unreachable!()};
  let r=minimal(vec![node("field",op,inputs)],"field","out",semantic,encoding);let mut i=instance(vec!["result"]);i["bake"]["profile"]=json!("rw.pt.cpu.production/1");
  let p=plan(&r,&i).unwrap();let e=generate_encoded(&p,ClippingPolicy::Reject,||false).unwrap();validate_generated_payload(&p,&e).unwrap();assert_eq!(e.outputs[0].semantic,semantic);assert_eq!(e.outputs[0].encoding,encoding);
 }
 assert_eq!(output_field_type("baseColor","data8.r"),None);assert_eq!(output_field_type("normalTS","srgb8.rgb"),None);
}

#[test]
fn builtin_catalog_report_admits_new_authoring_sources_only(){
 let r=rw_texture_engine::builtin_catalog_report();
 assert_eq!(r["schema"],"rw.pt.builtinCatalogReport/1");
 assert!(r["rejected"].as_array().unwrap().is_empty(),"catalog rejections: {}",r["rejected"]);
 let rows=r["recipes"].as_array().unwrap();
 let mut expected=(1..=11).map(|i|format!("lesson_e{i:02}")).collect::<std::collections::BTreeSet<_>>();
 expected.extend(["pcs_outline","pcs_rect_circle","pcs_stripe","pcs_perforated_panel","pcs_radial_pattern","pcs_scalar_math","pcs_scaled_washer","pcs_angle_phase","pcs_brick_stagger","pcs_color_swatch","graph_aa5500aa5500aa5500aa5500aa5500aa","example_pbr_stripes"].into_iter().map(str::to_owned));
 expected.extend(["circle","rectangle","roundedRect","chamferedRect","polygon","slot","ring","ellipse","line","arc","sector"].into_iter().map(|shape|format!("pcs_shape_{shape}")));
 assert_eq!(rows.len(),34);assert_eq!(rows.iter().map(|r|r["id"].as_str().unwrap().to_owned()).collect::<std::collections::BTreeSet<_>>(),expected);
 assert!(rows.iter().all(|row|row["librarySection"]=="EXAMPLES"));assert!(r["artistExampleRejected"].as_array().unwrap().is_empty());
 assert!(r["recipes"].as_array().unwrap().iter().all(|row|row["authoringSchema"]==rw_texture_engine::pcs::RECIPE_CANDIDATE_SCHEMA));
 assert_eq!(r["artistExamples"].as_array().unwrap().len(),11);
 assert!(r["systemModules"].as_array().unwrap().is_empty());
 assert_eq!(rw_texture_engine::builtin_catalog().unwrap().len(),210); // numerical corpus, not public authoring catalog
}

#[test]
fn a1_native_field_admission_matches_encoded_semantics() {
    use rw_texture_engine::{evaluate_admitted_fields, evaluate_admitted_source};
    let p = plan(&recipe(), &instance(vec!["baseColor", "roughness", "height", "normal", "mask"])).unwrap();
    let fields = evaluate_admitted_fields(&p, p.memory_upper_bound(), || false).unwrap();
    let encoded = evaluate_admitted_source(&p, || false).unwrap();
    let raw = generate(&p, || false).unwrap();
    assert_eq!(fields.dimensions(), [32,16]);
    assert_eq!(fields.tile_mm(), [600.,300.]);
    assert!(fields.wraps());
    assert_eq!(fields.profile(), raw.profile);
    assert_eq!(fields.identity(), p.semantic_identity());
    assert_eq!(fields.fields().len(), encoded.outputs.len());
    for ((field, png), source) in fields.fields().iter().zip(&encoded.outputs).zip(&raw.outputs) {
        assert_eq!(field.id(), png.id);
        assert_eq!(field.semantic(), png.semantic);
        assert_eq!(field.declared_encoding(), png.encoding);
        assert_eq!(field.field_type(), source.field_type);
        assert_eq!(field.channel_ranges(), png.channels.as_slice());
        assert_eq!(field.height_range(), png.height_range);
        assert_eq!(field.pixels(), source.pixels.as_slice());
    }
}

#[test]
fn a1_shared_allocation_and_budget() {
    use rw_texture_engine::evaluate_admitted_fields;
    let mut r = minimal(vec![node("target", "field.constant.float@1", json!({"value":{"value":0.5}}))], "target", "out", "roughness", "data8.r");
    r["outputs"].as_array_mut().unwrap().push(json!({"id":"other","semantic":"metalness","encoding":"data8.r","source":{"node":"target","port":"out"}}));
    let p = plan(&r, &instance(vec!["result", "other"])).unwrap();
    let f = evaluate_admitted_fields(&p, p.memory_upper_bound(), || false).unwrap();
    assert_eq!(f.fields()[0].pixels().as_ptr(), f.fields()[1].pixels().as_ptr());
    assert_eq!(f.retained_bytes(), 32 * 16 * 16);
    assert_eq!(evaluate_admitted_fields(&p, p.memory_upper_bound()-1, || false).unwrap_err().code, "PT_BUDGET");
    assert_eq!(evaluate_admitted_fields(&p, u64::MAX, || true).unwrap_err().code, "PT_CANCELLED");
    let mut calls = 0;
    assert_eq!(evaluate_admitted_fields(&p, u64::MAX, || {calls += 1; calls > 20}).unwrap_err().code, "PT_CANCELLED");
}

#[test]
fn a1_preserves_physical_height_metadata_without_inference() {
    use rw_texture_engine::{evaluate_admitted_fields, evaluate_admitted_source};
    let r = minimal(vec![
        node("scalar", "field.constant.float@1", json!({"value":{"value":0.5}})),
        node("physical", "height.fromScalar@1", json!({"source":{"node":"scalar","port":"out"},"amplitudeMm":{"value":2},"baseMm":{"value":0}})),
        node("target", "height.encode@1", json!({"height":{"node":"physical","port":"height"},"minHeightMm":{"value":-1},"maxHeightMm":{"value":3}})),
    ], "target", "out", "height", "data16.r");
    let i = instance(vec!["result"]);
    let p = plan(&r,&i).unwrap();
    let f = evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();
    let e = evaluate_admitted_source(&p,||false).unwrap();
    assert_eq!(f.fields()[0].height_range(), Some(rw_texture_engine::HeightRange{min_mm:-1.,max_mm:3.}));
    assert_eq!(f.fields()[0].height_range(),e.outputs[0].height_range);
    assert_eq!(f.fields()[0].pixels()[0][0],0.5);
    let scalar = minimal(vec![node("target", "field.constant.float@1", json!({"value":{"value":0.5}}))], "target", "out", "height", "data16.r");
    let p = plan(&scalar,&i).unwrap();
    assert_eq!(evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap().fields()[0].height_range(),None);
}

#[test]
fn newly_authored_foundation_examples_execute_with_existing_planner(){
 let examples=[
  include_str!("../resources/artist_examples/E01.json"),
  include_str!("../resources/artist_examples/E02.json"),
  include_str!("../resources/artist_examples/E03.json"),
  include_str!("../resources/artist_examples/E04.json"),
  include_str!("../resources/artist_examples/E05.json"),
  include_str!("../resources/artist_examples/E06.json"),
  include_str!("../resources/artist_examples/E07.json"),
  include_str!("../resources/artist_examples/E08.json"),
  include_str!("../resources/artist_examples/E09.json"),
  include_str!("../resources/artist_examples/E10.json"),
  include_str!("../resources/artist_examples/E11.json"),
 ];
 for text in examples{let r:Value=serde_json::from_str(text).unwrap();let outputs=r["outputs"].as_array().unwrap().iter().map(|o|o["id"].as_str().unwrap()).collect();let mut i=instance(outputs);i["tileSizeMm"]=json!([100,100]);i["bake"]["width"]=json!(64);i["bake"]["height"]=json!(64);let p=plan(&r,&i).unwrap_or_else(|e|panic!("{}: {:?}",r["id"],e));let d=generate(&p,||false).unwrap();assert_eq!(d.outputs.len(),r["outputs"].as_array().unwrap().len());for o in &d.outputs{assert_eq!(o.pixels.len(),4096);assert!(o.pixels.iter().flatten().all(|x|x.is_finite()));assert!(o.pixels.iter().any(|x|x[0]!=o.pixels[0][0]),"{} is constant",r["id"]);}}
}

#[test]
fn straight_rgba_spatial_combine_split_resample_and_over(){
 let mut r=minimal(vec![uv_node(),node("split","coord.split@1",json!({"uv":edge("uv","out")})),node("a","math.threshold@1",json!({"x":edge("split","u"),"threshold":lit(json!(0.5))})),node("red","field.constant.color3@1",json!({"value":lit(json!([1.,0.,0.]))})),node("blue","field.constant.color3@1",json!({"value":lit(json!([0.,0.,1.]))})),node("rgb","color.mix@1",json!({"a":edge("red","out"),"b":edge("blue","out"),"t":edge("a","out")})),node("rgba","channel.withAlpha@1",json!({"rgb":edge("rgb","out"),"alpha":edge("a","out")}))],"rgba","out","colorAlpha","srgb8.rgba");
 let i=small(2,1);assert_eq!(values(&r,&i),vec![[1.,0.,0.,0.],[0.,0.,1.,1.]]);
 r["nodes"].as_array_mut().unwrap().push(node("channels","channel.splitRGBA@1",json!({"rgba":edge("rgba","out")})));
 r["outputs"][0]=json!({"id":"result","semantic":"color","encoding":"srgb8.rgb","source":edge("channels","rgb")});
 let rgb=values(&r,&i);assert_eq!(&rgb[0][..3],&[1.,0.,0.]);assert_eq!(&rgb[1][..3],&[0.,0.,1.]);
 r["outputs"][0]=json!({"id":"result","semantic":"data","encoding":"data8.r","source":edge("channels","alpha")});assert_eq!(values(&r,&i).iter().map(|p|p[0]).collect::<Vec<_>>(),vec![0.,1.]);
 r["nodes"].as_array_mut().unwrap().extend([node("shift","coord.transform@1",json!({"uv":edge("uv","out"),"scale":lit(json!([1.,1.])),"rotationRad":lit(json!(0.)),"offset":lit(json!([0.25,0.])),"pivot":lit(json!([0.,0.]))})),node("sample","field.resample.color4@1",json!({"source":edge("rgba","out"),"uv":edge("shift","out"),"interpolation":lit(json!("bilinear")),"boundary":lit(json!("wrap"))}))]);
 r["outputs"][0]=json!({"id":"result","semantic":"colorAlpha","encoding":"srgb8.rgba","source":edge("sample","out")});
 for p in values(&r,&i){near(p[0],0.);near(p[2],1.);near(p[3],0.5);}
 let sample=r["nodes"].as_array_mut().unwrap().last_mut().unwrap();sample["inputs"]["uv"]=edge("uv","out");sample["inputs"]["interpolation"]=lit(json!("nearest"));assert_eq!(values(&r,&i),vec![[0.;4],[0.,0.,1.,1.]]);
 let mut over=minimal(vec![node("fg","field.constant.color4@1",json!({"value":lit(json!([1.,0.,0.,0.5]))})),node("bg","field.constant.color4@1",json!({"value":lit(json!([0.,0.,1.,0.5]))})),node("over","color.over@1",json!({"foreground":edge("fg","out"),"background":edge("bg","out")}))],"over","out","colorAlpha","srgb8.rgba");
 for p in values(&over,&i){near(p[0],2./3.);near(p[2],1./3.);near(p[3],0.75);}
 over["nodes"][0]["inputs"]["value"]=lit(json!([1.,0.,0.,0.]));over["nodes"][1]["inputs"]["value"]=lit(json!([0.,0.,1.,0.]));assert_eq!(values(&over,&i),vec![[0.;4];2]);
 for alpha in [-0.1,1.1]{let bad=minimal(vec![constant("a",alpha),node("rgb","field.constant.color3@1",json!({"value":lit(json!([1.,0.,0.]))})),node("rgba","channel.withAlpha@1",json!({"rgb":edge("rgb","out"),"alpha":edge("a","out")}))],"rgba","out","colorAlpha","srgb8.rgba");assert_eq!(generate(&plan(&bad,&i).unwrap(),||false).unwrap_err().code,"PT_RANGE");}
}

#[test]
fn global_normalize_full_lattice_cache_and_admitted_output(){
 use rw_texture_engine::{FieldCache,generate_cached,evaluate_admitted_fields,evaluate_admitted_source};
 let r=minimal(vec![node("uv","coord.uv@1",json!({})),node("gradient","pattern.gradient@1",json!({"uv":{"node":"uv","port":"out"},"mode":{"value":"linear"},"axis":{"value":"v"}})),node("scale","math.scaleBias@1",json!({"x":{"node":"gradient","port":"out"},"scale":{"value":-8.},"bias":{"value":3.}})),node("normalize","filter.normalize@1",json!({"source":{"node":"scale","port":"out"}}))],"normalize","out","roughness","data8.r");
 let mut i=instance(vec!["result"]);i["bake"]["width"]=json!(8);i["bake"]["height"]=json!(4);i["bake"]["profile"]=json!("rw.pt.cpu.preview/1");
 let p=plan(&r,&i).unwrap();assert_eq!(p.step_count(),4);assert_eq!(p.constant_output("result"),None);
 let result=generate(&p,||false).unwrap();for (row,want) in result.outputs[0].pixels.chunks_exact(8).zip([1.,2./3.,1./3.,0.]){for pixel in row{assert!((pixel[0]-want).abs()<1e-6);assert_eq!(pixel[1..],[0.;3]);}}
 let fields=evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();let encoded=evaluate_admitted_source(&p,||false).unwrap();assert_eq!(fields.fields()[0].pixels(),result.outputs[0].pixels.as_slice());assert_eq!(fields.fields()[0].channel_ranges(),encoded.outputs[0].channels.as_slice());assert_eq!(fields.fields()[0].channel_ranges()[0].min,0.);assert_eq!(fields.fields()[0].channel_ranges()[0].max,1.);assert_eq!(fields.fields()[0].channel_ranges()[0].clipped,0);
 let mut cache=FieldCache::new(1024*1024);let mut polls=0;assert_eq!(generate_cached(&p,&mut cache,||{polls+=1;polls==19}).unwrap_err().code,"PT_CANCELLED");
 assert_eq!(cache.misses,4);let a=generate_cached(&p,&mut cache,||false).unwrap();assert_eq!(cache.misses,5);assert_eq!(cache.hits,3);assert_eq!(a.outputs[0].pixels,result.outputs[0].pixels);let hits=cache.hits;let b=generate_cached(&p,&mut cache,||false).unwrap();assert_eq!(cache.hits-hits,4);assert_eq!(a.outputs[0].pixels,b.outputs[0].pixels);
 let mut shuffled=r.clone();shuffled["nodes"].as_array_mut().unwrap().reverse();let p2=plan(&shuffled,&i).unwrap();assert_eq!(p.selected_output_execution_key("result"),p2.selected_output_execution_key("result"));assert_eq!(generate(&p2,||false).unwrap().outputs[0].pixels,a.outputs[0].pixels);
 i["bake"]["height"]=json!(8);let larger=plan(&r,&i).unwrap();assert_ne!(p.selected_output_execution_key("result"),larger.selected_output_execution_key("result"));let misses=cache.misses;let c=generate_cached(&larger,&mut cache,||false).unwrap();assert_eq!(cache.misses-misses,4);assert_eq!(c.outputs[0].pixels.len(),64);assert_eq!(c.outputs[0].pixels[0][0],1.);assert_eq!(c.outputs[0].pixels[63][0],0.);
 // The global operator needs one output allocation, not a scratch field.
 let mut plain=r.clone();plain["nodes"].as_array_mut().unwrap().pop();plain["outputs"][0]["source"]=json!({"node":"scale","port":"out"});let plain=plan(&plain,&i).unwrap();assert_eq!(larger.memory_upper_bound()-plain.memory_upper_bound(),64*16);assert_eq!(larger.work_upper_bound()-plain.work_upper_bound(),64*64);
}
