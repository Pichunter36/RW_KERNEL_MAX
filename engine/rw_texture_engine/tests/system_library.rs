//! PSL-0 native acceptance: exact module pin, inherited physical scale, preset Bake.
use rw_texture_engine::{builtin_catalog,system_module_rows,system_record,system_closure,builtin_recipe_source,parse_recipe,parse_instance,prepare_with_recipes,generate,ResolvedRecipeRevision,ResourceRef,BuiltinPreviewRequest,stage_builtin_production,HeightRange};
use serde_json::json;
use std::collections::BTreeMap;
#[test]
fn socket_shape_metric_context_is_inherited_without_scaling(){
 let row=system_module_rows().unwrap().into_iter().find(|r|r["recipeId"]=="sys_socket_head").unwrap();
 let key=row["revisionKey"].as_str().unwrap();let record=system_record(key).unwrap();let revision=ResolvedRecipeRevision::from_record(key,&record.to_string()).unwrap();assert!(revision.is_system());
 let reference=ResourceRef{scope:"SELF".into(),resource_uid:"transient_graph_preview".into(),accepted_revision:1,library_uid:None};
 let mut counts=Vec::new();
 for (w,h) in [(100,60),(300,200)]{
  let mut root=json!({"schema":"rw.texture.recipe/0.2","domain":"texture2d","id":"fixture","tile":{"defaultSizeMm":[w,h],"boundary":"clamp"},"parameters":[],"dependencies":{"socket":{"kind":"RECIPE","ref":{"scope":"SELF","resourceUid":format!("system_recipe_revision_{key}"),"acceptedRevision":1}}},"nodes":[{"id":"socket","op":"recipe.call@1","inputs":{"recipe":{"dependency":"socket"},"p.center":{"value":[0,0]},"p.radius":{"value":6},"p.height":{"value":2}}},{"id":"coverage","op":"shape2.coverage@1","inputs":{"shape":{"node":"socket","port":"shape"}}}],"outputs":[{"id":"mask","semantic":"mask","encoding":"data8.r","source":{"node":"coverage","port":"mask"}}]});
  let instance=parse_instance(&json!({"schema":"rw.texture.instance/0.1","recipeRef":{"scope":"SELF","resourceUid":"transient_graph_preview","acceptedRevision":1},"overrides":{},"seed":0,"tileSizeMm":[w,h],"bake":{"width":w,"height":h,"profile":"rw.pt.cpu.preview/1","outputs":["mask"]}}).to_string()).unwrap();
  let recipe=parse_recipe(&root.to_string()).unwrap();let revisions=std::slice::from_ref(&revision);let p=prepare_with_recipes(&recipe,&instance,&reference,revisions).unwrap();let d=generate(&p,||false).unwrap();counts.push(d.outputs[0].pixels.iter().map(|p|p[0]).sum::<f32>());
  root["tile"]["boundary"]=json!("wrap");assert!(prepare_with_recipes(&parse_recipe(&root.to_string()).unwrap(),&instance,&reference,revisions).is_err());
  root["tile"]["boundary"]=json!("clamp");root["dependencies"]["socket"]["ref"]["resourceUid"]=json!(format!("workspace_recipe_revision_{key}"));assert!(prepare_with_recipes(&parse_recipe(&root.to_string()).unwrap(),&instance,&reference,revisions).is_err());
 }
 assert!((counts[0]-counts[1]).abs()<0.001);assert!((counts[0]-std::f32::consts::PI*36.).abs()<5.);
}
#[test]
fn exact_presets_bake_four_maps_with_physical_range(){
 let rows=builtin_catalog().unwrap();let professional:Vec<_>=rows.iter().filter(|r|r["librarySection"]=="PROFESSIONAL SURFACES"&&r["familyId"]=="service_hatch").collect();assert_eq!(professional.len(),2);
 for row in professional {let id=row["id"].as_str().unwrap();let recipe=parse_recipe(builtin_recipe_source(id).unwrap()).unwrap();assert_eq!(system_closure(&recipe).unwrap().len(),2);let t=&row["tile"]["defaultSizeMm"];let q=BuiltinPreviewRequest{recipe_id:id.into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:[t[0].as_f64().unwrap(),t[1].as_f64().unwrap()],width:128,height:128,output:"height".into()};let set=stage_builtin_production(&q,||false).unwrap();assert_eq!(set.draft().outputs.len(),4);assert_eq!(set.draft().outputs.iter().find(|o|o.id=="height").unwrap().height_range,Some(HeightRange{min_mm:-1.,max_mm:5.}));}
}

#[test]
fn psl1_actual_root_context_admission() {
 let rows=system_module_rows().unwrap();
 let reference=ResourceRef{scope:"SELF".into(),resource_uid:"transient_graph_preview".into(),accepted_revision:1,library_uid:None};
 let make=|module:&str,tile:[f64;2],boundary:&str,actual:[f64;2]|{
  let row=rows.iter().find(|r|r["recipeId"].as_str()==Some(module)).unwrap();let key=row["revisionKey"].as_str().unwrap();let rec=system_record(key).unwrap();let revision=ResolvedRecipeRevision::from_record(key,&rec.to_string()).unwrap();let mut inputs=serde_json::Map::new();inputs.insert("recipe".into(),json!({"dependency":"m"}));for p in rec["recipe"]["parameters"].as_array().unwrap(){inputs.insert(format!("p.{}",p["id"].as_str().unwrap()),json!({"value":p["default"]}));}
  let (nodes,source,semantic)=if module=="sys_fixed_reference"{(vec![json!({"id":"call","op":"recipe.call@1","inputs":inputs}),json!({"id":"coverage","op":"shape2.coverage@1","inputs":{"shape":{"node":"call","port":"shape"}}})],json!({"node":"coverage","port":"mask"}),"mask")}else{(vec![json!({"id":"call","op":"recipe.call@1","inputs":inputs})],json!({"node":"call","port":if module=="sys_domain_gradient"{"gradient"}else{"detail"}}),"data")};
  let recipe=parse_recipe(&json!({"schema":"rw.texture.recipe/0.2","domain":"texture2d","id":"fixture","tile":{"defaultSizeMm":tile,"boundary":boundary},"parameters":[],"dependencies":{"m":{"kind":"RECIPE","ref":{"scope":"SELF","resourceUid":format!("system_recipe_revision_{key}"),"acceptedRevision":1}}},"nodes":nodes,"outputs":[{"id":"output","semantic":semantic,"encoding":"data8.r","source":source}]}).to_string()).unwrap();
  let i=parse_instance(&json!({"schema":"rw.texture.instance/0.1","recipeRef":{"scope":"SELF","resourceUid":"transient_graph_preview","acceptedRevision":1},"overrides":{},"seed":0,"tileSizeMm":actual,"bake":{"width":64,"height":64,"profile":"rw.pt.cpu.preview/1","outputs":["output"]}}).to_string()).unwrap();
  prepare_with_recipes(&recipe,&i,&reference,&[revision])
 };
 assert!(make("sys_fixed_reference",[20.,20.],"clamp",[20.,20.]).is_ok());assert!(make("sys_fixed_reference",[20.,20.],"clamp",[40.,20.]).is_err());assert!(make("sys_fixed_reference",[40.,20.],"clamp",[20.,20.]).is_err());
 let a=generate(&make("sys_domain_gradient",[100.,100.],"clamp",[100.,100.]).unwrap(),||false).unwrap();let b=generate(&make("sys_domain_gradient",[300.,200.],"clamp",[300.,200.]).unwrap(),||false).unwrap();assert_eq!(a.outputs[0].pixels,b.outputs[0].pixels);assert!(make("sys_domain_gradient",[100.,100.],"wrap",[100.,100.]).is_err());
 assert!(make("sys_microstructure_core",[4.,4.],"wrap",[8.,4.]).is_ok());assert!(make("sys_microstructure_core",[4.,4.],"wrap",[7.,4.]).is_err());assert!(make("sys_microstructure_core",[4.,4.],"clamp",[7.,4.]).is_ok());
}
#[test]
fn psl1_all_42_presets_bake_exact_maps_with_physical_range(){
 let rows=builtin_catalog().unwrap();let mut count=0;
 for row in rows.iter().filter(|r|matches!(r["presentation"]["category"].as_str(),Some("Metals & Machining"|"Coatings & Treatments"|"Composites & Polymers"))){count+=1;let id=row["id"].as_str().unwrap();let recipe=parse_recipe(builtin_recipe_source(id).unwrap()).unwrap();assert_eq!(system_closure(&recipe).unwrap().len(),1);let tile=&row["tile"]["defaultSizeMm"];let q=BuiltinPreviewRequest{recipe_id:id.into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:[tile[0].as_f64().unwrap(),tile[1].as_f64().unwrap()],width:128,height:128,output:"height".into()};let set=stage_builtin_production(&q,||false).unwrap();assert_eq!(set.draft().outputs.len(),row["outputs"].as_array().unwrap().len());assert_eq!(set.draft().outputs.iter().find(|o|o.id=="height").unwrap().height_range,Some(HeightRange{min_mm:0.,max_mm:0.1}));}
 assert_eq!(count,42);
}

#[test]
fn psl2_all_28_presets_plan_at_max_and_bake_at_128(){
 use rw_texture_engine::{prepare_builtin_preview_set,prepare_builtin_production};
 let rows=builtin_catalog().unwrap();let mut counts=[0,0];
 for row in rows.iter().filter(|r|matches!(r["presentation"]["category"].as_str(),Some("Formed & Embossed Sheets"|"Perforated Metal & Mesh"))){
  let hole=row["presentation"]["category"]=="Perforated Metal & Mesh";counts[if hole{1}else{0}]+=1;
  let id=row["id"].as_str().unwrap();let recipe=parse_recipe(builtin_recipe_source(id).unwrap()).unwrap();assert_eq!(system_closure(&recipe).unwrap().len(),1);
  let tile=&row["tile"]["defaultSizeMm"];let mut q=BuiltinPreviewRequest{recipe_id:id.into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:[tile[0].as_f64().unwrap(),tile[1].as_f64().unwrap()],width:1024,height:1024,output:"height".into()};
  let plan=prepare_builtin_preview_set(&q).unwrap_or_else(|e|panic!("{id}: {e}"));assert!(plan.work_upper_bound()<=8_000_000_000);
  q.width=4096;q.height=4096;assert!(prepare_builtin_production(&q).is_ok(),"4K plan {id}");
  q.width=128;q.height=128;let set=stage_builtin_production(&q,||false).unwrap_or_else(|e|panic!("{id}: {e}"));let d=set.draft();assert_eq!(d.outputs.len(),row["outputs"].as_array().unwrap().len());assert!(d.outputs.iter().all(|o|o.channels.iter().all(|c|c.clipped==0)));assert!(d.outputs.iter().find(|o|o.id=="height").unwrap().height_range.is_some());assert_eq!(d.outputs.iter().any(|o|o.id=="openingMask"),hole);
 }assert_eq!(counts,[14,14]);
}
#[test]
fn psl2_opening_metric_and_constant_work_with_dense_tile(){
 use rw_texture_engine::prepare_builtin_preview;
 let rows=builtin_catalog().unwrap();let row=rows.iter().find(|r|r["presetId"]=="h01_round_perforation_straight").unwrap();
 let mut q=BuiltinPreviewRequest{recipe_id:row["id"].as_str().unwrap().into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:[40.,40.],width:256,height:256,output:"openingMask".into()};
 let plan=prepare_builtin_preview(&q).unwrap();let d=generate(&plan,||false).unwrap();let area=d.outputs[0].pixels.iter().map(|p|p[0] as f64).sum::<f64>()/(256.*256.);assert!((area-std::f64::consts::PI*6.25/100.).abs()<0.015);
 q.tile_size_mm=[4000.,4000.];let dense=prepare_builtin_preview(&q).unwrap();assert_eq!(dense.step_count(),plan.step_count());assert_eq!(dense.work_upper_bound(),plan.work_upper_bound());assert_eq!(dense.memory_upper_bound(),plan.memory_upper_bound());
 q.tile_size_mm=[41.,40.];assert!(prepare_builtin_preview(&q).is_err());q.tile_size_mm=[40.,40.];q.overrides.insert("featureSizeMm".into(),json!([11,11]));assert!(prepare_builtin_preview(&q).is_err());
}

#[test]
fn psl3_all_26_presets_plan_and_bake_with_signed_height(){
 use rw_texture_engine::{prepare_builtin_preview_set,prepare_builtin_production};
 let rows=builtin_catalog().unwrap();let mut counts=[0,0];
 for row in rows.iter().filter(|r|matches!(r["presentation"]["category"].as_str(),Some("Fasteners"|"Joints, Seams & Seals"))){
  counts[if row["presentation"]["category"]=="Fasteners"{0}else{1}]+=1;
  let id=row["id"].as_str().unwrap();let recipe=parse_recipe(builtin_recipe_source(id).unwrap()).unwrap();let closure=system_closure(&recipe).unwrap();assert!(!closure.is_empty()&&closure.len()<=4);
  let tile=&row["tile"]["defaultSizeMm"];let mut q=BuiltinPreviewRequest{recipe_id:id.into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:[tile[0].as_f64().unwrap(),tile[1].as_f64().unwrap()],width:1024,height:1024,output:"height".into()};
  let plan=prepare_builtin_preview_set(&q).unwrap_or_else(|e|panic!("{id}: {e}"));assert!(plan.work_upper_bound()<=8_000_000_000);
  q.width=4096;q.height=4096;assert!(prepare_builtin_production(&q).is_ok(),"4K plan {id}");
  q.width=128;q.height=128;let set=stage_builtin_production(&q,||false).unwrap_or_else(|e|panic!("{id}: {e}"));let d=set.draft();assert_eq!(d.outputs.len(),row["outputs"].as_array().unwrap().len());assert!(d.outputs.iter().all(|o|o.channels.iter().all(|c|c.clipped==0)));assert_eq!(d.outputs.iter().find(|o|o.id=="height").unwrap().height_range,Some(HeightRange{min_mm:-5.,max_mm:5.}));
 }assert_eq!(counts,[14,12]);
}
#[test]
fn psl3_metric_fastener_footprint_and_region_masks(){
 use rw_texture_engine::prepare_builtin_preview;
 let rows=builtin_catalog().unwrap();let get=|preset:&str,output:&str|{let row=rows.iter().find(|r|r["presetId"].as_str()==Some(preset)).unwrap();let tile=&row["tile"]["defaultSizeMm"];BuiltinPreviewRequest{recipe_id:row["id"].as_str().unwrap().into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:[tile[0].as_f64().unwrap(),tile[1].as_f64().unwrap()],width:96,height:96,output:output.into()}};
 let eval=|q:&BuiltinPreviewRequest|generate(&prepare_builtin_preview(q).unwrap(),||false).unwrap().outputs.remove(0).pixels;
 let mut q=get("k02_hex_socket","featureMask");let a=eval(&q).iter().map(|p|p[0]).sum::<f32>();q.tile_size_mm=[240.,120.];q.width=960;q.height=480;let b=eval(&q).iter().map(|p|p[0]).sum::<f32>();assert_eq!(a,b);assert!((a/16.-std::f32::consts::PI*36.).abs()<1.);
 q.output="driveMask".into();let c=eval(&q).iter().map(|p|p[0]).sum::<f32>();assert!(c>0.&&c<a);
 let q=get("k12_hex_nut","openingMask");let px=eval(&q);assert_eq!(px[48*96+48][0],1.);assert_eq!(px[0][0],0.);
 let mut q=get("j12_o_ring_seal","metalness");q.width=144;q.height=144;let px=eval(&q);assert_eq!(px[72*144+112][0],0.);assert_eq!(px[72*144+72][0],1.);assert_eq!(px[0][0],1.);
 let mut q=get("j09_riveted_seam","rivetMask");q.width=400;q.height=96;let a=eval(&q);q.output="seamMask".into();let b=eval(&q);assert!(a.iter().any(|p|p[0]>0.)&&b.iter().any(|p|p[0]>0.));assert!(a.iter().zip(b.iter()).all(|(p,q)|p[0]*q[0]==0.));
}
#[test]
fn technical_examples_legacy_source_remains_exactly_addressable(){
 let rows=builtin_catalog().unwrap();let technical:Vec<_>=rows.iter().filter(|r|r["librarySection"]=="TECHNICAL EXAMPLES & TESTS").collect();assert_eq!(technical.len(),48);assert_eq!(technical.iter().filter(|r|r["catalogVisibility"]=="legacy").count(),6);
 for id in ["brick","concrete","brushed_metal","powder_coating","rubber","fabric"]{let r=technical.iter().find(|r|r["id"]==id).unwrap();assert_eq!(r["catalogVisibility"],"legacy");assert!(builtin_recipe_source(id).is_ok());}
 assert_eq!(technical.iter().find(|r|r["id"]=="tread_plate").unwrap()["presentation"]["category"],"Industrial Patterns");
 let r=technical.iter().find(|r|r["id"]=="brushed_metal").unwrap();let t=&r["tile"]["defaultSizeMm"];let q=BuiltinPreviewRequest{recipe_id:"brushed_metal".into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:[t[0].as_f64().unwrap(),t[1].as_f64().unwrap()],width:128,height:128,output:r["outputs"][0]["id"].as_str().unwrap().into()};assert!(rw_texture_engine::prepare_builtin_preview(&q).is_ok());
}

#[test]
fn psl4_all_30_presets_plan_and_bake_with_physical_height(){
 use rw_texture_engine::{prepare_builtin_preview_set,prepare_builtin_production};
 let rows=builtin_catalog().unwrap();let mut counts=[0,0];
 for row in rows.iter().filter(|r|r["presetId"].as_str().is_some_and(|id|{let b=id.as_bytes();b.len()>3&&matches!(b[0],b'v'|b'i')&&b[1].is_ascii_digit()&&b[2].is_ascii_digit()&&b[3]==b'_'})){
  let is_vent=row["presentation"]["category"]=="Ventilation & Cooling";counts[if is_vent{0}else{1}]+=1;
  let id=row["id"].as_str().unwrap();let recipe=parse_recipe(builtin_recipe_source(id).unwrap()).unwrap();assert!(!system_closure(&recipe).unwrap().is_empty());
  let tile=&row["tile"]["defaultSizeMm"];let mut q=BuiltinPreviewRequest{recipe_id:id.into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:[tile[0].as_f64().unwrap(),tile[1].as_f64().unwrap()],width:1024,height:1024,output:"height".into()};
  let plan=prepare_builtin_preview_set(&q).unwrap_or_else(|e|panic!("{id}: {e}"));assert!(plan.work_upper_bound()<=8_000_000_000);assert!(plan.memory_upper_bound()<=512*1024*1024);
  q.width=4096;q.height=4096;assert!(prepare_builtin_production(&q).is_ok(),"4K plan {id}");
  q.width=128;q.height=128;let set=stage_builtin_production(&q,||false).unwrap_or_else(|e|panic!("{id}: {e}"));let d=set.draft();assert_eq!(d.outputs.len(),row["outputs"].as_array().unwrap().len());assert!(d.outputs.iter().all(|o|o.channels.iter().all(|c|c.clipped==0)));assert_eq!(d.outputs.iter().find(|o|o.id=="height").unwrap().height_range,Some(HeightRange{min_mm:-12.,max_mm:15.}));
 }assert_eq!(counts,[12,18]);
}
#[test]
fn psl4_opening_masks_are_bounded_and_fastener_scale_is_inherited(){
 use rw_texture_engine::prepare_builtin_preview;
 let rows=builtin_catalog().unwrap();let request=|preset:&str,output:&str|{let row=rows.iter().find(|r|r["presetId"].as_str()==Some(preset)).unwrap();BuiltinPreviewRequest{recipe_id:row["id"].as_str().unwrap().into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:[300.,200.],width:300,height:200,output:output.into()}};
 let eval=|q:&BuiltinPreviewRequest|generate(&prepare_builtin_preview(q).unwrap(),||false).unwrap().outputs.remove(0).pixels;
 let mut q=request("v05_perforated_grille","openingMask");let openings=eval(&q);assert!(openings.iter().any(|p|p[0]>0.));for (i,p) in openings.iter().enumerate(){let x=(i%300) as f32+0.5-150.;let y=(i/300) as f32+0.5-100.;if x.abs()>100.||y.abs()>55.{assert_eq!(p[0],0.);}}
 q.output="fastenerMask".into();let heads=eval(&q);assert!(heads.iter().any(|p|p[0]>0.));assert!(heads.iter().zip(openings.iter()).all(|(a,b)|a[0]*b[0]==0.));
 q.tile_size_mm=[600.,400.];q.width=600;q.height=400;let larger=eval(&q);assert_eq!(heads.iter().map(|p|p[0]).sum::<f32>(),larger.iter().map(|p|p[0]).sum::<f32>());
 let mut q=request("i14_connector_panel","openingMask");let bores=eval(&q);q.output="collarMask".into();let collars=eval(&q);assert!(bores.iter().any(|p|p[0]>0.)&&collars.iter().any(|p|p[0]>0.));assert!(bores.iter().zip(collars.iter()).all(|(a,b)|a[0]*b[0]==0.));
 let mut q=request("i12_electronics_cover","fastenerMask");let heads=eval(&q);q.output="metalness".into();let metal=eval(&q);assert!(heads.iter().zip(metal.iter()).all(|(h,m)|h[0]==0.||m[0]==1.));assert!(metal.iter().any(|p|p[0]==0.));
}

#[test]
fn psl56_all_34_presets_plan_and_bake_with_physical_height(){
 use rw_texture_engine::{prepare_builtin_preview_set,prepare_builtin_production};
 let rows=builtin_catalog().unwrap();let mut counts=[0,0,0];
 for row in rows.iter().filter(|r|r["presetId"].as_str().is_some_and(|id|{let b=id.as_bytes();b.len()>3&&matches!(b[0],b'a'|b's'|b'u')&&b[1].is_ascii_digit()&&b[2].is_ascii_digit()&&b[3]==b'_'})){
  let preset=row["presetId"].as_str().unwrap();counts[match preset.as_bytes()[0]{b'a'=>0,b's'=>1,_=>2}]+=1;
  let id=row["id"].as_str().unwrap();let tile=&row["tile"]["defaultSizeMm"];let mut q=BuiltinPreviewRequest{recipe_id:id.into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:[tile[0].as_f64().unwrap(),tile[1].as_f64().unwrap()],width:1024,height:1024,output:"height".into()};
  let plan=prepare_builtin_preview_set(&q).unwrap_or_else(|e|panic!("{id}: {e}"));assert!(plan.work_upper_bound()<=8_000_000_000);assert!(plan.memory_upper_bound()<=512*1024*1024);
  q.width=4096;q.height=4096;assert!(prepare_builtin_production(&q).is_ok(),"4K plan {id}");
  q.width=128;q.height=128;let set=stage_builtin_production(&q,||false).unwrap_or_else(|e|panic!("{id}: {e}"));let d=set.draft();assert_eq!(d.outputs.len(),row["outputs"].as_array().unwrap().len());assert!(d.outputs.iter().all(|o|o.channels.iter().all(|c|c.clipped==0)),"{id}: clipped");assert!(d.outputs.iter().find(|o|o.id=="height").unwrap().height_range.is_some());
 }assert_eq!(counts,[14,14,6]);
}
