//! SC-0 proof exercises the actual strict planner, evaluator, cache and encoder.
use rw_texture_engine::{parse_recipe,parse_instance,prepare,generate,generate_encoded,generate_cached,ClippingPolicy,FieldCache,ResourceRef,Plan,Result};
use serde_json::{json,Value};
fn recipe()->Value{serde_json::from_str(include_str!("../resources/recipes/shape_composition.json")).unwrap()}
fn plan(r:&Value,w:u32,h:u32,overrides:Value)->Result<Plan>{
 let pin=json!({"scope":"SELF","resourceUid":"sc0_fixture","acceptedRevision":1});
 let reference:ResourceRef=serde_json::from_value(pin.clone()).unwrap();
 let i=json!({"schema":"rw.texture.instance/0.1","recipeRef":pin,"overrides":overrides,"seed":0,"tileSizeMm":[100,60],"bake":{"width":w,"height":h,"profile":"rw.pt.cpu.preview/1","outputs":["baseColor","mask"]}});
 prepare(&parse_recipe(&r.to_string())?,&parse_instance(&i.to_string())?,&reference)
}
#[test]
fn analytic_union_is_lowered_before_grid_and_color_matches_mask(){
 let r=recipe();
 // Independent exact 2x2 subpixel oracle for the fixture: rectangle [-30,10] x [-12,12],
 // circle centered at (12,0), radius 15. Use f64 point membership, not production SDF.
 // Cross-resolution quadrature is not monotonic; do not compare two approximate areas.
 for (w,h) in [(256,128),(512,256),(1024,512)]{
  let p=plan(&r,w,h,json!({})).unwrap();assert_eq!(p.step_count(),2); // no primitive or Boolean field allocations
  let d=generate(&p,||false).unwrap();let m=&d.outputs[1].pixels;let c=&d.outputs[0].pixels;
  assert_eq!(m.len(),(w*h) as usize);assert_eq!(m[0][0],0.);assert_eq!(m[(h/2*w+w/2) as usize][0],1.);
  for (mask,color) in m.iter().zip(c.iter()) {assert!([0.,0.25,0.5,0.75,1.].contains(&mask[0]));assert!((color[0]-(0.03+0.67*mask[0])).abs()<1e-6);}
  for y in 0..h {for x in 0..w {
   let mut inside=0;
   for dy in [0.25_f64,0.75] {for dx in [0.25_f64,0.75] {
    let px=((f64::from(x)+dx)/f64::from(w)-0.5)*100.;
    let py=((f64::from(y)+dy)/f64::from(h)-0.5)*60.;
    let rect=(-30.0..=10.0).contains(&px)&&(-12.0..=12.0).contains(&py);
    let circle=(px-12.).powi(2)+py.powi(2)<=225.;
    if rect||circle {inside+=1;}
   }}
   assert_eq!(m[(y*w+x) as usize][0],inside as f32*0.25,"coverage {w}x{h} at {x},{y}");
  }}
 }
 let p=plan(&r,256,128,json!({})).unwrap();let a=generate_encoded(&p,ClippingPolicy::Reject,||false).unwrap();let b=generate_encoded(&p,ClippingPolicy::Reject,||false).unwrap();assert_eq!(a.outputs.len(),2);for (a,b) in a.outputs.iter().zip(b.outputs.iter()){assert_eq!(a.png,b.png);assert!(a.channels.iter().all(|c|c.clipped==0));}
}
#[test]
fn circle_metric_diameter_on_non_square_grid(){
 let mut r=recipe();r["nodes"][3]["inputs"]["shape"]=json!({"node":"circle","port":"shape"});
 let p=plan(&r,512,256,json!({"circleCenter":[0,0]})).unwrap();let d=generate(&p,||false).unwrap();let m=&d.outputs[1].pixels;
 let horizontal=(0..512).filter(|x|m[128*512+*x][0]>=0.5).count() as f64*100./512.;
 let vertical=(0..256).filter(|y|m[*y*512+256][0]>=0.5).count() as f64*60./256.;
 assert!((horizontal-30.).abs()<0.5);assert!((vertical-30.).abs()<0.5);
}
#[test]
fn fail_closed_types_periodicity_bounds_and_expansion(){
 let mut r=recipe();r["nodes"][4]["inputs"]["mask"]=json!({"node":"union","port":"shape"});assert_eq!(plan(&r,64,32,json!({})).unwrap_err().code,"PT_TYPE");
 let mut r=recipe();r["tile"]["boundary"]=json!("wrap");assert_eq!(plan(&r,64,32,json!({})).unwrap_err().code,"PT_RANGE");
 let r=recipe();assert_eq!(plan(&r,64,32,json!({"panelSize":[0,20]})).unwrap_err().code,"PT_RANGE");
 let mut r=recipe();let mut prev="circle".to_owned();for i in 0..6{let id=format!("b{i}");r["nodes"].as_array_mut().unwrap().push(json!({"id":id,"op":"shape2.union@1","inputs":{"a":{"node":prev,"port":"shape"},"b":{"node":prev,"port":"shape"}}}));prev=id;}
 assert_eq!(plan(&r,64,32,json!({})).unwrap_err().code,"PT_BUDGET");
}
#[test]
fn analytic_cache_keys_include_shape_values_and_cancellation(){
 let r=recipe();let p=plan(&r,128,64,json!({})).unwrap();let mut cache=FieldCache::new(8*1024*1024);
 let a=generate_cached(&p,&mut cache,||false).unwrap();let b=generate_cached(&p,&mut cache,||false).unwrap();assert!(cache.hits>=2);assert_eq!(a.outputs[1].pixels,b.outputs[1].pixels);
 let changed=plan(&r,128,64,json!({"circleRadius":22})).unwrap();let c=generate_cached(&changed,&mut cache,||false).unwrap();assert_ne!(a.outputs[1].pixels,c.outputs[1].pixels);
 let mut checks=0;assert_eq!(generate(&p,||{checks+=1;checks>5}).unwrap_err().code,"PT_CANCELLED");
}
#[test]
fn boolean_intersection_and_difference_match_region_intent(){
 let mut r=recipe();r["nodes"][2]["op"]=json!("shape2.intersection@1");let a=generate(&plan(&r,256,128,json!({})).unwrap(),||false).unwrap();
 r["nodes"][2]["op"]=json!("shape2.difference@1");let b=generate(&plan(&r,256,128,json!({})).unwrap(),||false).unwrap();
 let at=|x:usize,y:usize|y*256+x;assert_eq!(a.outputs[1].pixels[at(128,64)][0],1.);assert_eq!(b.outputs[1].pixels[at(128,64)][0],0.);assert_eq!(a.outputs[1].pixels[at(77,64)][0],0.);assert_eq!(b.outputs[1].pixels[at(77,64)][0],1.);
}

fn primitive_recipe(op:&str,inputs:Value,sampled:bool)->Value {
 let mut r=recipe();r["parameters"]=json!([]);r.as_object_mut().unwrap().remove("presentation");
 let source=if sampled {"distance_mask"}else{"coverage"};
 r["nodes"]=json!([{"id":"primitive","op":op,"inputs":inputs},{"id":"coverage","op":"shape2.coverage@1","inputs":{"shape":{"node":"primitive","port":"shape"}}},{"id":"distance","op":"shape2.distance@1","inputs":{"shape":{"node":"primitive","port":"shape"}}},{"id":"distance_mask","op":"sdf.mask@1","inputs":{"sdf":{"node":"distance","port":"sdf"},"featherMm":{"value":2}}},{"id":"color","op":"mask.colorize@1","inputs":{"mask":{"node":source,"port":"mask"},"background":{"value":[0.,0.,0.]},"foreground":{"value":[1.,1.,1.]}}}]);
 r["outputs"][0]["source"]=json!({"node":"color","port":"out"});r["outputs"][1]["source"]=json!({"node":source,"port":"mask"});r
}
#[test]
fn sc0c_metric_primitives_and_typed_sampled_distance(){
 for (op,args,center) in [
  ("shape2.roundedRect@1",json!({"centerMm":{"value":[0,0]},"sizeMm":{"value":[40,20]},"cornerRadiusMm":{"value":4}}),1.),
  ("shape2.polygon@1",json!({"centerMm":{"value":[0,0]},"radiusMm":{"value":20},"sides":{"value":6},"rotationDeg":{"value":30}}),1.),
  ("shape2.slot@1",json!({"centerMm":{"value":[0,0]},"lengthMm":{"value":40},"widthMm":{"value":10},"rotationDeg":{"value":90}}),1.),
  ("shape2.ring@1",json!({"centerMm":{"value":[0,0]},"outerRadiusMm":{"value":20},"innerRadiusMm":{"value":10}}),0.)]{
  for sampled in [false,true]{let r=primitive_recipe(op,args.clone(),sampled);let p=plan(&r,100,60,json!({})).unwrap();assert_eq!(p.step_count(),if sampled{3}else{2});let d=generate(&p,||false).unwrap();let m=&d.outputs[1].pixels;assert_eq!(m[30*100+50][0],center,"{op}");assert_eq!(m[0][0],0.);assert!(m.iter().all(|v|(0.0..=1.0).contains(&v[0])));}
 }
 // 100x60 maps (60,30) to (10.5,0.5) mathematically; f32 division
 // introduces ~1.9e-6 mm distance error (smoothstep slope at zero is 0.75/mm).
 let r=primitive_recipe("shape2.circle@1",json!({"centerMm":{"value":[0.5,0.5]},"radiusMm":{"value":10}}),true);let d=generate(&plan(&r,100,60,json!({})).unwrap(),||false).unwrap();assert!((d.outputs[1].pixels[30*100+60][0]-0.5).abs()<3e-6);
 // Binary-exact texel center (0.390625,0.46875) on a 128x64 grid.
 // Exact boundary and signed feather endpoints are independently tested in the kernel.
 let r=primitive_recipe("shape2.circle@1",json!({"centerMm":{"value":[-9.609375,0.46875]},"radiusMm":{"value":10}}),true);let d=generate(&plan(&r,128,64,json!({})).unwrap(),||false).unwrap();assert_eq!(d.outputs[1].pixels[32*128+64][0],0.5);
}
#[test]
fn sc0c_rejects_old_operators_invalid_metric_shapes_and_raw_distance_output(){
 let mut r=primitive_recipe("shape2.roundedRect@1",json!({"centerMm":{"value":[0,0]},"sizeMm":{"value":[40,20]},"cornerRadiusMm":{"value":11}}),false);assert_eq!(plan(&r,100,60,json!({})).unwrap_err().code,"PT_RANGE");
 r["nodes"][0]["inputs"]["cornerRadiusMm"]=json!({"value":4});r["outputs"][1]["source"]=json!({"node":"distance","port":"sdf"});assert_eq!(plan(&r,100,60,json!({})).unwrap_err().code,"PT_TYPE");
 r["outputs"][1]["source"]=json!({"node":"coverage","port":"mask"});r["nodes"][0]["op"]=json!("shape.roundedRect@1");assert_eq!(plan(&r,100,60,json!({})).unwrap_err().code,"PT_UNSUPPORTED");
 let r=primitive_recipe("shape2.slot@1",json!({"centerMm":{"value":[0,0]},"lengthMm":{"value":5},"widthMm":{"value":10},"rotationDeg":{"value":0}}),false);assert_eq!(plan(&r,100,60,json!({})).unwrap_err().code,"PT_RANGE");
}

#[test]
fn sc1a_direct_mask_matches_canonical_shape_coverage(){
 let args=json!({"centerMm":{"value":[0,0]},"sizeMm":{"value":[40,20]},"cornerRadiusMm":{"value":4}});
 let r=primitive_recipe("shape2.roundedRect@1",args.clone(),false);
 let a=generate(&plan(&r,127,81,json!({})).unwrap(),||false).unwrap();
 let mut direct=r.clone();direct["nodes"]=json!([{"id":"coverage","op":"maskShape.roundedRect@1","inputs":args},r["nodes"][4].clone()]);
 let p=plan(&direct,127,81,json!({})).unwrap();assert_eq!(p.step_count(),2);
 let b=generate(&p,||false).unwrap();assert_eq!(a.outputs[1].pixels,b.outputs[1].pixels);assert_eq!(a.outputs[0].pixels,b.outputs[0].pixels);
 direct["tile"]["boundary"]=json!("wrap");assert_eq!(plan(&direct,127,81,json!({})).unwrap_err().code,"PT_RANGE");
}
#[test]
fn sc1a_metric_morphology_executes_and_rejects_invalid_parameters(){
 let args=json!({"centerMm":{"value":[0,0]},"sizeMm":{"value":[40,20]}});
 let mut r=primitive_recipe("shape2.rectangle@1",args.clone(),false);
 r["nodes"]=json!([{"id":"primitive","op":"maskShape.rectangle@1","inputs":args},{"id":"coverage","op":"mask.dilate@1","inputs":{"mask":{"node":"primitive","port":"mask"},"threshold":{"value":0.5},"distanceMm":{"value":2}}},r["nodes"][4].clone()]);
 let count=|r:&Value|generate(&plan(r,100,60,json!({})).unwrap(),||false).unwrap().outputs[1].pixels.iter().filter(|p|p[0]>=0.5).count();
 let expanded=count(&r);r["nodes"][1]["op"]=json!("mask.erode@1");let shrunk=count(&r);
 assert!(expanded>800&&shrunk<800);
 r["nodes"][1]["op"]=json!("mask.outline@1");assert!(count(&r)>0);
 r["nodes"][1]["inputs"]["distanceMm"]=json!({"value":-1});assert_eq!(plan(&r,100,60,json!({})).unwrap_err().code,"PT_RANGE");
}

#[test]
fn sc1b_extended_pairs_share_coverage_on_anisotropic_grid(){
 for (id,args) in [
  ("chamferedRect",json!({"centerMm":{"value":[0,0]},"sizeMm":{"value":[40,20]},"chamferMm":{"value":5}})),
  ("ellipse",json!({"centerMm":{"value":[0,0]},"sizeMm":{"value":[40,20]},"rotationDeg":{"value":25}})),
  ("line",json!({"centerMm":{"value":[0,0]},"lengthMm":{"value":30},"widthMm":{"value":4},"rotationDeg":{"value":45}})),
  ("arc",json!({"centerMm":{"value":[0,0]},"radiusMm":{"value":18},"widthMm":{"value":3},"rotationDeg":{"value":45},"sweepDeg":{"value":270}})),
  ("sector",json!({"centerMm":{"value":[0,0]},"radiusMm":{"value":20},"rotationDeg":{"value":45},"sweepDeg":{"value":270}}))]{
   let r=primitive_recipe(&format!("shape2.{id}@1"),args.clone(),false);
   let a=generate(&plan(&r,127,81,json!({})).unwrap(),||false).unwrap();
   let mut direct=r.clone();direct["nodes"]=json!([{"id":"coverage","op":format!("maskShape.{id}@1"),"inputs":args},r["nodes"][4].clone()]);
   let p=plan(&direct,127,81,json!({})).unwrap();assert_eq!(p.step_count(),2);
   let b=generate(&p,||false).unwrap();assert_eq!(a.outputs[1].pixels,b.outputs[1].pixels);assert!(b.outputs[1].pixels.iter().any(|p|p[0]>0.));
 }
}
#[test]
fn sc1b_edge_partition_and_invalid_shape_parameters(){
 let args=json!({"centerMm":{"value":[0,0]},"sizeMm":{"value":[40,20]}});
 let mut r=primitive_recipe("shape2.rectangle@1",args.clone(),false);
 r["nodes"]=json!([{"id":"primitive","op":"maskShape.rectangle@1","inputs":args},{"id":"coverage","op":"mask.innerEdge@1","inputs":{"mask":{"node":"primitive","port":"mask"},"threshold":{"value":0.5},"distanceMm":{"value":2}}},r["nodes"][4].clone()]);
 let eval=|r:&Value|generate(&plan(r,100,60,json!({})).unwrap(),||false).unwrap().outputs[1].pixels.clone();
 let inside=eval(&r);r["nodes"][1]["op"]=json!("mask.outerEdge@1");let outside=eval(&r);r["nodes"][1]["op"]=json!("mask.outline@1");let outline=eval(&r);
 assert!(inside.iter().any(|p|p[0]==1.));assert!(outside.iter().any(|p|p[0]==1.));for ((a,b),c) in inside.iter().zip(outside.iter()).zip(outline.iter()){assert_eq!(a[0]+b[0],c[0]);}
 let invalid=primitive_recipe("shape2.arc@1",json!({"centerMm":{"value":[0,0]},"radiusMm":{"value":10},"widthMm":{"value":3},"rotationDeg":{"value":0},"sweepDeg":{"value":361}}),false);assert_eq!(plan(&invalid,100,60,json!({})).unwrap_err().code,"PT_RANGE");
 let invalid=primitive_recipe("shape2.chamferedRect@1",json!({"centerMm":{"value":[0,0]},"sizeMm":{"value":[10,20]},"chamferMm":{"value":6}}),false);assert_eq!(plan(&invalid,100,60,json!({})).unwrap_err().code,"PT_RANGE");
}

#[test]
fn sc2a_transforms_lower_before_raster_and_use_metric_coordinates(){
 let mut r=primitive_recipe("shape2.circle@1",json!({"centerMm":{"value":[0,0]},"radiusMm":{"value":10}}),false);
 r["nodes"].as_array_mut().unwrap().insert(1,json!({"id":"move","op":"shape2.translate@1","inputs":{"shape":{"node":"primitive","port":"shape"},"translationMm":{"value":[20,0]}}}));
 r["nodes"][2]["inputs"]["shape"]=json!({"node":"move","port":"shape"});
 let p=plan(&r,100,60,json!({})).unwrap();assert_eq!(p.step_count(),2);
 let d=generate(&p,||false).unwrap();let m=&d.outputs[1].pixels;
 assert_eq!(m[30*100+70][0],1.);assert_eq!(m[30*100+50][0],0.);
 r["nodes"][1]["op"]=json!("shape2.scale@1");r["nodes"][1]["inputs"]=json!({"shape":{"node":"primitive","port":"shape"},"pivotMm":{"value":[0,0]},"scaleFactor":{"value":0}});
 assert_eq!(plan(&r,100,60,json!({})).unwrap_err().code,"PT_RANGE");
 r["nodes"][1]["inputs"]["scaleFactor"]=json!({"value":2});let p=plan(&r,100,60,json!({})).unwrap();let d=generate(&p,||false).unwrap();assert_eq!(d.outputs[1].pixels[30*100+65][0],1.);
}
#[test]
fn sc2a_builtin_analytic_chains_and_invalid_outline(){
 for source in [include_str!("../resources/recipes/sdf_panel_frame.json"),include_str!("../resources/recipes/sdf_smooth_connector.json")]{
  let r:Value=serde_json::from_str(source).unwrap();let p=plan(&r,200,120,json!({})).unwrap();assert_eq!(p.step_count(),2);
  let d=generate(&p,||false).unwrap();assert!(d.outputs[1].pixels.iter().any(|p|p[0]==1.));assert!(d.outputs[1].pixels.iter().any(|p|p[0]==0.));
 }
 let mut r:Value=serde_json::from_str(include_str!("../resources/recipes/sdf_panel_frame.json")).unwrap();r["nodes"][2]["inputs"]["widthMm"]=json!({"value":0});assert_eq!(plan(&r,100,60,json!({})).unwrap_err().code,"PT_RANGE");
}

#[test]
fn sc2b_distance_quality_and_redistance_outline(){
 use rw_texture_engine::DistanceQuality as Q;
 let r:Value=serde_json::from_str(include_str!("../resources/recipes/sdf_redistance_outline.json")).unwrap();
 let p=plan(&r,200,120,json!({})).unwrap();let q=p.distance_quality();
 assert_eq!(q["panel"],Q::AnalyticExact);assert_eq!(q["difference"],Q::AnalyticImplicit);
 assert_eq!(q["sample"],Q::SampledImplicit);assert_eq!(q["distance"],Q::ReinitializedTexelCenters);assert_eq!(q["outline"],Q::SampledLevelSet);
 let d=generate(&p,||false).unwrap();assert!(d.outputs[1].pixels.iter().any(|p|p[0]>0.9));assert!(d.outputs[1].pixels.iter().any(|p|p[0]==0.));
 let mut bad=r.clone();bad["nodes"][5]["inputs"]["widthMm"]=json!({"value":0});assert_eq!(plan(&bad,100,60,json!({})).unwrap_err().code,"PT_RANGE");
}
#[test]
fn sc2b_chamfer_recipe_and_exact_invert(){
 use rw_texture_engine::DistanceQuality as Q;
 let r:Value=serde_json::from_str(include_str!("../resources/recipes/sdf_chamfer_connector.json")).unwrap();
 let p=plan(&r,200,120,json!({})).unwrap();assert_eq!(p.step_count(),2);assert_eq!(p.distance_quality()["join"],Q::AnalyticImplicit);
 assert!(generate(&p,||false).unwrap().outputs[1].pixels.iter().any(|p|p[0]==1.));
 let mut r=primitive_recipe("shape2.circle@1",json!({"centerMm":{"value":[0,0]},"radiusMm":{"value":10}}),false);
 r["nodes"].as_array_mut().unwrap().insert(1,json!({"id":"invert","op":"shape2.invert@1","inputs":{"shape":{"node":"primitive","port":"shape"}}}));r["nodes"][2]["inputs"]["shape"]=json!({"node":"invert","port":"shape"});
 let p=plan(&r,100,60,json!({})).unwrap();assert_eq!(p.distance_quality()["invert"],Q::AnalyticExact);let d=generate(&p,||false).unwrap();assert_eq!(d.outputs[1].pixels[0][0],1.);assert_eq!(d.outputs[1].pixels[30*100+50][0],0.);
}

#[test]
fn sc3a_arrays_lower_once_and_match_translated_circle_union(){
 let mut r=primitive_recipe("shape2.circle@1",json!({"centerMm":{"value":[2,1]},"radiusMm":{"value":5}}),false);
 r["nodes"].as_array_mut().unwrap().push(json!({"id":"array","op":"array.linear@1","inputs":{"shape":{"node":"primitive","port":"shape"},"arrayCount":{"value":3},"pitchOrExtentMm":{"value":8},"spacingMode":{"value":"pitch"},"alignment":{"value":"center"},"rotationDeg":{"value":0}}}));
 r["nodes"][1]["inputs"]["shape"]=json!({"node":"array","port":"shape"});
 let p=plan(&r,100,60,json!({})).unwrap();assert_eq!(p.step_count(),2);assert_eq!(p.distance_quality()["array"],rw_texture_engine::DistanceQuality::AnalyticImplicit);
 let a=generate(&p,||false).unwrap();let m=&a.outputs[1].pixels;
 for y in 0..60 {for x in 0..100{let mut count=0;for dy in [0.25f32,0.75]{for dx in [0.25f32,0.75]{let px=(x as f32+dx)/100.*100.-50.;let py=(y as f32+dy)/60.*60.-30.;if [-6.,2.,10.].into_iter().any(|cx:f32|(px-cx).hypot(py-1.)<=5.){count+=1;}}}assert_eq!(m[y*100+x][0],count as f32*0.25);}}
 let mut cache=FieldCache::new(8*1024*1024);let a=generate_cached(&p,&mut cache,||false).unwrap();let b=generate_cached(&p,&mut cache,||false).unwrap();assert_eq!(a.outputs[1].pixels,b.outputs[1].pixels);assert!(cache.hits>=2);
 r["nodes"][5]["inputs"]["pitchOrExtentMm"]=json!({"value":14});let changed=plan(&r,100,60,json!({})).unwrap();assert_ne!(generate_cached(&changed,&mut cache,||false).unwrap().outputs[1].pixels,a.outputs[1].pixels);
}
#[test]
fn sc3a_array_recipes_and_budget_reject_before_sampling(){
 for source in [include_str!("../resources/recipes/linear_vent_panel.json"),include_str!("../resources/recipes/rectangular_perforation.json")]{let r:Value=serde_json::from_str(source).unwrap();let p=plan(&r,1024,1024,json!({})).unwrap();assert_eq!(p.step_count(),2);let p=plan(&r,100,60,json!({})).unwrap();let d=generate(&p,||false).unwrap();assert!(d.outputs[1].pixels.iter().any(|p|p[0]==0.));assert!(d.outputs[1].pixels.iter().any(|p|p[0]==1.));assert_eq!(generate(&p,||true).unwrap_err().code,"PT_CANCELLED");}
 let mut r:Value=serde_json::from_str(include_str!("../resources/recipes/rectangular_perforation.json")).unwrap();
 assert_eq!(plan(&r,64,64,json!({"counts":[16,16]})).unwrap_err().code,"PT_RANGE");
 assert_eq!(plan(&r,64,64,json!({"counts":[0,2]})).unwrap_err().code,"PT_RANGE");
 r["nodes"].as_array_mut().unwrap().push(json!({"id":"nested","op":"array.rectangular@1","inputs":{"shape":{"node":"array","port":"shape"},"arrayCounts":{"value":[8,8]},"pitchOrExtentXYMm":{"value":[10,10]},"spacingMode":{"value":"pitch"},"alignment":{"value":"center"},"rotationDeg":{"value":0}}}));
 r["nodes"][3]["inputs"]["b"]=json!({"node":"nested","port":"shape"});assert_eq!(plan(&r,64,64,json!({})).unwrap_err().code,"PT_BUDGET");
}

#[test]
fn sc3b_recipes_prepare_and_render_without_rasterized_instances(){
 for source in [include_str!("../resources/recipes/radial_flange.json"),include_str!("../resources/recipes/staggered_perforation.json"),include_str!("../resources/recipes/concentric_slots.json"),include_str!("../resources/recipes/mirror_corner_panel.json")]{
  let r:Value=serde_json::from_str(source).unwrap();let p=plan(&r,1024,1024,json!({})).unwrap();assert_eq!(p.step_count(),2);assert_eq!(p.distance_quality()["array"],rw_texture_engine::DistanceQuality::AnalyticImplicit);
  let p=plan(&r,100,60,json!({})).unwrap();let d=generate(&p,||false).unwrap();assert!(d.outputs[1].pixels.iter().any(|p|p[0]==0.));assert!(d.outputs[1].pixels.iter().any(|p|p[0]==1.));assert_eq!(generate(&p,||true).unwrap_err().code,"PT_CANCELLED");
 }
 let r:Value=serde_json::from_str(include_str!("../resources/recipes/staggered_perforation.json")).unwrap();assert_eq!(plan(&r,64,64,json!({"counts":[16,16]})).unwrap_err().code,"PT_RANGE");
 let r:Value=serde_json::from_str(include_str!("../resources/recipes/concentric_slots.json")).unwrap();assert!(plan(&r,64,64,json!({"count":24,"rings":4})).is_ok());
}

#[test]
fn sc3c1_recipes_and_instance_admission(){
 for raw in [include_str!("../resources/recipes/border_fastener_panel.json"),include_str!("../resources/recipes/corner_mount_panel.json"),include_str!("../resources/recipes/scatter_instance_variation.json")]{
  let r:Value=serde_json::from_str(raw).unwrap();assert!(plan(&r,1024,1024,json!({})).is_ok());let p=plan(&r,100,60,json!({})).unwrap();let a=generate(&p,||false).unwrap();let b=generate(&p,||false).unwrap();assert_eq!(a.outputs[0].pixels,b.outputs[0].pixels);assert!(a.outputs[1].pixels.iter().any(|p|p[0]==1.));assert!(a.outputs[1].pixels.iter().any(|p|p[0]==0.));
 }
 let mut r:Value=serde_json::from_str(include_str!("../resources/recipes/scatter_instance_variation.json")).unwrap();let p=plan(&r,100,60,json!({})).unwrap();let a=generate(&p,||false).unwrap();let b=generate(&plan(&r,100,60,json!({"variationSeed":1})).unwrap(),||false).unwrap();assert_eq!(a.outputs[1].pixels,b.outputs[1].pixels);assert_ne!(a.outputs[0].pixels,b.outputs[0].pixels);
 r["nodes"].as_array_mut().unwrap().push(json!({"id":"selected","op":"instance.select@1","inputs":{"id":{"node":"data","port":"id"},"instanceId":{"value":1}}}));r["outputs"][1]["source"]=json!({"node":"selected","port":"mask"});let p=plan(&r,100,60,json!({})).unwrap();let a=generate(&p,||false).unwrap();assert!(a.outputs[1].pixels.iter().all(|p|p[0]==0.||p[0]==1.));
 r["outputs"][1]["source"]=json!({"node":"data","port":"id"});assert_eq!(plan(&r,100,60,json!({})).unwrap_err().code,"PT_TYPE");r["outputs"][1]["source"]=json!({"node":"selected","port":"mask"});r["nodes"][3]["inputs"]["instances"]=json!({"node":"element","port":"shape"});assert_eq!(plan(&r,100,60,json!({})).unwrap_err().code,"PT_TYPE");
}

#[test]
fn sc3c2_path_and_suppression_recipes(){
 for raw in [include_str!("../resources/recipes/path_slot_panel.json"),include_str!("../resources/recipes/suppressed_fastener_panel.json")]{
  let r:Value=serde_json::from_str(raw).unwrap();assert!(plan(&r,1024,1024,json!({})).is_ok());let p=plan(&r,100,60,json!({})).unwrap();let d=generate(&p,||false).unwrap();assert!(d.outputs[1].pixels.iter().any(|p|p[0]==0.));assert!(d.outputs[1].pixels.iter().any(|p|p[0]==1.));
 }
 let mut r:Value=serde_json::from_str(include_str!("../resources/recipes/suppressed_fastener_panel.json")).unwrap();let a=generate(&plan(&r,100,60,json!({"omit":3})).unwrap(),||false).unwrap();let b=generate(&plan(&r,100,60,json!({"omit":4})).unwrap(),||false).unwrap();assert_ne!(a.outputs[1].pixels,b.outputs[1].pixels);
 r["nodes"].as_array_mut().unwrap().push(json!({"id":"data","op":"array.instanceData@2","inputs":{"instances":{"node":"filtered","port":"instances"},"seedOffset":{"value":0}}}));r["nodes"].as_array_mut().unwrap().push(json!({"id":"selected","op":"instance.select@1","inputs":{"id":{"node":"data","port":"id"},"instanceId":{"value":3}}}));r["outputs"][1]["source"]=json!({"node":"selected","port":"mask"});let p=plan(&r,100,60,json!({})).unwrap();assert!(generate(&p,||false).unwrap().outputs[1].pixels.iter().all(|p|p[0]==0.));
 r["nodes"][3]["inputs"]["instances"]=json!({"node":"array","port":"shape"});assert_eq!(plan(&r,100,60,json!({})).unwrap_err().code,"PT_TYPE");
 let r:Value=serde_json::from_str(include_str!("../resources/recipes/path_slot_panel.json")).unwrap();assert_eq!(plan(&r,64,64,json!({"corner":[-33,-12]})).unwrap_err().code,"PT_RANGE");
}

fn profile_plan(r:&Value,w:u32,h:u32,outputs:Vec<&str>)->Result<Plan>{
 let pin=json!({"scope":"SELF","resourceUid":"sc4_fixture","acceptedRevision":1});let reference:ResourceRef=serde_json::from_value(pin.clone()).unwrap();
 let i=json!({"schema":"rw.texture.instance/0.1","recipeRef":pin,"overrides":{},"seed":0,"tileSizeMm":[100,60],"bake":{"width":w,"height":h,"profile":"rw.pt.cpu.preview/1","outputs":outputs}});
 prepare(&parse_recipe(&r.to_string())?,&parse_instance(&i.to_string())?,&reference)
}
#[test]
fn physical_profiles_encode_and_normal_share_height(){
 for (text,raised) in [(include_str!("../resources/recipes/raised_beveled_panel.json"),true),(include_str!("../resources/recipes/recessed_slot_profile.json"),false)]{
  let r:Value=serde_json::from_str(text).unwrap();for (w,h) in [(100,60),(200,120)]{let p=profile_plan(&r,w,h,vec!["height","normalTS","mask","edge"]).unwrap();let d=generate(&p,||false).unwrap();let z=&d.outputs[0].pixels;let normals=&d.outputs[1].pixels;let feature=&d.outputs[2].pixels;let edge=&d.outputs[3].pixels;
   let center=(h/2*w+w/2) as usize;assert!((z[center][0]-0.5).abs()<1e-6);assert_eq!(z[0][0],if raised{0.}else{1.});assert_eq!(feature[center][0],1.);assert_eq!(edge[center][0],0.);assert!(edge.iter().any(|p|p[0]==1.));
   for y in 1..h-1{for x in 1..w-1{let k=(y*w+x) as usize;let dx=(z[k+1][0]-z[k-1][0])*4./(200./w as f32);let dy=(z[k+w as usize][0]-z[k-w as usize][0])*4./(120./h as f32);let n=dx.hypot(dy).hypot(1.);assert!((normals[k][0]+dx/n).abs()<1e-5);assert!((normals[k][1]+dy/n).abs()<1e-5);assert!((normals[k][2]-1./n).abs()<1e-5);}}
   assert!(generate_encoded(&p,ClippingPolicy::Reject,||false).is_ok());
  }
 }
}
#[test]
fn physical_profile_requires_quality_consent_and_explicit_encoding(){
 let mut r:Value=serde_json::from_str(include_str!("../resources/recipes/raised_beveled_panel.json")).unwrap();
 r["nodes"].as_array_mut().unwrap().push(json!({"id":"approx","op":"sdf.offset@1","inputs":{"sdf":{"node":"distance","port":"sdf"},"offsetMm":{"value":1}}}));r["nodes"][2]["inputs"]["sdf"]=json!({"node":"approx","port":"sdf"});
 assert_eq!(profile_plan(&r,100,60,vec!["height"]).unwrap_err().code,"PT_RANGE");r["nodes"][2]["inputs"]["allowApproximate"]=json!({"value":true});assert!(profile_plan(&r,100,60,vec!["height"]).is_ok());
 r["outputs"][2]["source"]=json!({"node":"profile","port":"height"});assert_eq!(profile_plan(&r,100,60,vec!["height"]).unwrap_err().code,"PT_TYPE");
}

#[test]
fn industrial_profiles_all_outputs_and_distance_quality(){
 for raw in [include_str!("../resources/recipes/v_groove_panel.json"),include_str!("../resources/recipes/u_groove_seal.json"),include_str!("../resources/recipes/raised_rim_panel.json"),include_str!("../resources/recipes/countersink_fastener.json"),include_str!("../resources/recipes/stepped_relief_panel.json"),include_str!("../resources/recipes/layered_round_panel.json")]{
  let r:Value=serde_json::from_str(raw).unwrap();let outputs=r["outputs"].as_array().unwrap().iter().map(|o|o["id"].as_str().unwrap()).collect::<Vec<_>>();
  assert!(profile_plan(&r,1024,1024,outputs.clone()).is_ok());
  let p=profile_plan(&r,200,120,outputs).unwrap();let d=generate_encoded(&p,ClippingPolicy::Reject,||false).unwrap();assert!(d.outputs.iter().all(|o|o.channels.iter().all(|c|c.clipped==0)));
  let mut approx=r.clone();approx["nodes"].as_array_mut().unwrap().push(json!({"id":"approx","op":"sdf.offset@1","inputs":{"sdf":{"node":"distance","port":"sdf"},"offsetMm":{"value":1}}}));approx["nodes"][2]["inputs"]["sdf"]=json!({"node":"approx","port":"sdf"});assert_eq!(profile_plan(&approx,100,60,vec!["height"]).unwrap_err().code,"PT_RANGE");approx["nodes"][2]["inputs"]["allowApproximate"]=json!({"value":true});assert!(profile_plan(&approx,100,60,vec!["height"]).is_ok());
 }
 let mut r:Value=serde_json::from_str(include_str!("../resources/recipes/countersink_fastener.json")).unwrap();r["nodes"][2]["inputs"]["stepHeightMm"]=json!({"value":4});assert_eq!(profile_plan(&r,100,60,vec!["height"]).unwrap_err().code,"PT_RANGE");
 let mut r:Value=serde_json::from_str(include_str!("../resources/recipes/u_groove_seal.json")).unwrap();r["nodes"][2]["inputs"]["coreFraction"]=json!({"value":1});assert_eq!(profile_plan(&r,100,60,vec!["height"]).unwrap_err().code,"PT_RANGE");
}
#[test]
fn signed_height_composition_preserves_scale_and_mask(){
 let mut r:Value=serde_json::from_str(include_str!("../resources/recipes/layered_round_panel.json")).unwrap();
 for (op,expected) in [("height.add@1",1.),("height.min@1",-1.),("height.max@1",2.),("height.blend@1",0.5)]{
  let n=r["nodes"].as_array_mut().unwrap().iter_mut().find(|n|n["id"]=="combined").unwrap();n["op"]=json!(op);n["inputs"]=json!({"a":{"node":"profile","port":"height"},"b":{"node":"recess","port":"height"}});if op=="height.blend@1"{n["inputs"]["mask"]=json!({"node":"recess","port":"feature"});n["inputs"]["opacity"]=json!({"value":0.5});}
  let p=profile_plan(&r,200,120,vec!["height","normalTS"]).unwrap();let d=generate(&p,||false).unwrap();let k=60*200+100;assert!((d.outputs[0].pixels[k][0]-(expected+2.)/6.).abs()<1e-6);assert_eq!(d.outputs[1].pixels[k][2],1.);
 }
}
#[test]
fn radial_fastener_recess_requires_explicit_approximate_distance(){
 let mut r:Value=serde_json::from_str(include_str!("../resources/recipes/radial_fastener_recess.json")).unwrap();let p=profile_plan(&r,1024,1024,vec!["baseColor","normalTS","height","mask","edge"]).unwrap();assert_eq!(p.distance_quality()["profile"],rw_texture_engine::DistanceQuality::SampledImplicit);
 let p=profile_plan(&r,200,120,vec!["height","normalTS","mask"]).unwrap();let d=generate_encoded(&p,ClippingPolicy::Reject,||false).unwrap();assert!(d.outputs.iter().all(|o|o.channels.iter().all(|c|c.clipped==0)));
 r["nodes"][3]["inputs"]["allowApproximate"]=json!({"value":false});assert_eq!(profile_plan(&r,200,120,vec!["height"]).unwrap_err().code,"PT_RANGE");
}

#[test]
fn custom_profiles_and_physical_range_png(){
 use rw_texture_engine::{HeightRange,png_height_range,recipe_height_range,validate_generated_payload};
 use std::collections::BTreeMap;
 for (raw,range) in [(include_str!("../resources/recipes/custom_terraced_panel.json"),HeightRange{min_mm:0.,max_mm:4.}),(include_str!("../resources/recipes/custom_contour_channel.json"),HeightRange{min_mm:-4.,max_mm:0.}),(include_str!("../resources/recipes/custom_signed_rim.json"),HeightRange{min_mm:-4.,max_mm:4.})]{
  let r:Value=serde_json::from_str(raw).unwrap();let typed=parse_recipe(raw).unwrap();assert_eq!(recipe_height_range(&typed,&BTreeMap::new(),"height").unwrap(),Some(range));
  assert!(profile_plan(&r,1024,1024,vec!["baseColor","normalTS","height","mask","edge"]).is_ok());
  let p=profile_plan(&r,200,120,vec!["height","normalTS","mask","edge"]).unwrap();let mut d=generate_encoded(&p,ClippingPolicy::Reject,||false).unwrap();
  assert_eq!(d.outputs[0].height_range,Some(range));assert_eq!(png_height_range(&d.outputs[0].png).unwrap(),Some(range));assert_eq!(png_height_range(&d.outputs[1].png).unwrap(),None);validate_generated_payload(&p,&d).unwrap();
  d.outputs[0].height_range=None;assert!(validate_generated_payload(&p,&d).is_err());
  let mut bad=r.clone();bad["nodes"][2]["inputs"]["knot4"]=json!({"value":[0,1]});assert_eq!(profile_plan(&bad,100,60,vec!["height"]).unwrap_err().code,"PT_RANGE");
  let mut bad=r.clone();bad["nodes"][2]["inputs"]["knot1"]=bad["nodes"][2]["inputs"]["knot0"].clone();assert_eq!(profile_plan(&bad,100,60,vec!["height"]).unwrap_err().code,"PT_RANGE");
 }
 let mut r:Value=serde_json::from_str(include_str!("../resources/recipes/custom_signed_rim.json")).unwrap();
 r["parameters"].as_array_mut().unwrap().push(json!({"id":"maximum","type":"U.float","default":4,"min":2,"max":8}));r["nodes"][4]["inputs"]["maxHeightMm"]=json!({"param":"maximum"});
 let typed=parse_recipe(&r.to_string()).unwrap();let overrides=BTreeMap::from([("maximum".to_owned(),json!(6))]);assert_eq!(recipe_height_range(&typed,&overrides,"height").unwrap(),Some(HeightRange{min_mm:-4.,max_mm:6.}));
 r["outputs"][2]["semantic"]=json!("data");assert_eq!(recipe_height_range(&parse_recipe(&r.to_string()).unwrap(),&overrides,"height").unwrap(),None);
}
