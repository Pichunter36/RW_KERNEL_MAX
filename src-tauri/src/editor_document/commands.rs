//! R3 command boundary: single Document Authority and existing undo/redo semantics.
use super::*;
pub(super) fn rotated_scaled(v:[f64;3],rotation:[f64;3],scale:[f64;3])->[f64;3]{
 let [x,y,z]=rotation.map(|a|a.to_radians());
 let (sx,cx)=x.sin_cos();let (sy,cy)=y.sin_cos();let (sz,cz)=z.sin_cos();
 let t=[v[0]*scale[0],v[1]*scale[1],v[2]*scale[2]];
 [ (cz*cy)*t[0]+(cz*sy*sx-sz*cx)*t[1]+(cz*sy*cx+sz*sx)*t[2],
   (sz*cy)*t[0]+(sz*sy*sx+cz*cx)*t[1]+(sz*sy*cx-cz*sx)*t[2],
   (-sy)*t[0]+(cy*sx)*t[1]+(cy*cx)*t[2] ]
}
// Column-major affine transform helpers. Transform order: parent * T * Pivot * Rzyx * S * (-Pivot).
pub(super) fn matrix_for(o:&ObjectRecord)->[f64;16]{
 let [x,y,z]=o.rotation.map(|a|a.to_radians());let(sx,cx)=x.sin_cos();let(sy,cy)=y.sin_cos();let(sz,cz)=z.sin_cos();
 let r=[[cz*cy,cz*sy*sx-sz*cx,cz*sy*cx+sz*sx],[sz*cy,sz*sy*sx+cz*cx,sz*sy*cx-cz*sx],[-sy,cy*sx,cy*cx]];
 let mut m=[0.;16];for col in 0..3{for row in 0..3{m[col*4+row]=r[row][col]*o.scale[col];}}
 for row in 0..3{m[12+row]=o.position[row]+o.pivot[row]-m[row]*o.pivot[0]-m[4+row]*o.pivot[1]-m[8+row]*o.pivot[2];}m[15]=1.;m
}
pub(super) fn mul4(a:&[f64;16],b:&[f64;16])->[f64;16]{let mut m=[0.;16];for c in 0..4{for r in 0..4{for k in 0..4{m[c*4+r]+=a[k*4+r]*b[c*4+k];}}}m}
pub(super) fn inverse4(m:&[f64;16])->Result<[f64;16],String>{let mut a=[[0.;8];4];for r in 0..4{for c in 0..4{a[r][c]=m[c*4+r];}a[r][4+r]=1.;}for c in 0..4{let mut pick=c;for r in c+1..4{if a[r][c].abs()>a[pick][c].abs(){pick=r}}if a[pick][c].abs()<1e-10{return Err("PARENT_SINGULAR_TRANSFORM".into())}a.swap(c,pick);let d=a[c][c];for j in 0..8{a[c][j]/=d}for r in 0..4{if r!=c{let f=a[r][c];for j in 0..8{a[r][j]-=f*a[c][j];}}}}let mut out=[0.;16];for c in 0..4{for r in 0..4{out[c*4+r]=a[r][4+c];}}Ok(out)}
pub(super) fn world_for(objects:&[ObjectRecord],id:&str,limit:usize)->Result<[f64;16],String>{if limit==0{return Err("PARENT_CYCLE".into())}let o=objects.iter().find(|o|o.id==id).ok_or("OBJECT_NOT_FOUND")?;let local=matrix_for(o);if let Some(ref p)=o.parent{Ok(mul4(&world_for(objects,p,limit-1)?,&local))}else{Ok(local)}}
pub(super) fn decompose_world_local(m:&[f64;16],pivot:[f64;3])->Result<([f64;3],[f64;3],[f64;3]),String>{
 let mut s=[0.;3];let mut r=[[0.;3];3];for col in 0..3{s[col]=(0..3).map(|row|m[col*4+row].powi(2)).sum::<f64>().sqrt();if s[col]<1e-8{return Err("PARENT_SINGULAR_TRANSFORM".into())}for row in 0..3{r[row][col]=m[col*4+row]/s[col];}}
 for a in 0..3{for b in 0..a{let d=(0..3).map(|k|r[k][a]*r[k][b]).sum::<f64>();if d.abs()>1e-5{return Err("PARENT_SHEAR_NOT_REPRESENTABLE".into())}}}
 let det=r[0][0]*(r[1][1]*r[2][2]-r[1][2]*r[2][1])-r[0][1]*(r[1][0]*r[2][2]-r[1][2]*r[2][0])+r[0][2]*(r[1][0]*r[2][1]-r[1][1]*r[2][0]);
 if det<0. {return Err("PARENT_REFLECTION_NOT_REPRESENTABLE".into())}
 let y=(-r[2][0]).clamp(-1.,1.).asin();let (x,z)=if y.cos().abs()<1e-7{(0.,(-r[0][1]).atan2(r[1][1]))}else{(r[2][1].atan2(r[2][2]),r[1][0].atan2(r[0][0]))};
 let pos=[m[12]-pivot[0]+m[0]*pivot[0]+m[4]*pivot[1]+m[8]*pivot[2],m[13]-pivot[1]+m[1]*pivot[0]+m[5]*pivot[1]+m[9]*pivot[2],m[14]-pivot[2]+m[2]*pivot[0]+m[6]*pivot[1]+m[10]*pivot[2]];
 Ok((pos,[x.to_degrees(),y.to_degrees(),z.to_degrees()],s))
}
fn read_xyz(p:&Option<serde_json::Value>,key:&str,scale:bool)->Result<[f64;3],String>{let v:Vec<f64>=serde_json::from_value(p.as_ref().and_then(|x|x.get(key)).cloned().ok_or("MISSING_TRANSFORM")?).map_err(|_|"INVALID_TRANSFORM")?;if v.len()!=3||v.iter().any(|x|!x.is_finite()||x.abs()>1e8)||(scale&&v.iter().any(|x|*x<0.0001)){return Err("INVALID_TRANSFORM".into())}Ok([v[0],v[1],v[2]])}
// I6-C/C0: one authoritative atomic FORM command. deltaMM is a signed
// *outward* world-space displacement measured along the selected local axis.
// The opposite Box face / Cylinder cap stays fixed in world space; radial
// Cylinder editing remains centered. Inspector's graph.set_parameter unchanged.
fn direct_primitive_form(s:&mut DocumentState,id:&str,data:&serde_json::Value)->Result<(),String>{
 let base=data.get("baseRevision").and_then(|v|v.as_u64()).ok_or("DIRECT_C0_REVISION_REQUIRED")?;
 if base!=s.data.document.revision{return Err("DIRECT_C0_STALE_REVISION".into())}
 let axis=data.get("axis").and_then(|v|v.as_u64()).ok_or("DIRECT_C0_AXIS_INVALID")?;
 if axis>2{return Err("DIRECT_C0_AXIS_INVALID".into())}
 let axis=axis as usize;
 let side=data.get("side").and_then(|v|v.as_i64()).ok_or("DIRECT_C0_SIDE_INVALID")?;
 if side!=-1&&side!=1{return Err("DIRECT_C0_SIDE_INVALID".into())}
 let delta=data.get("deltaMM").and_then(|v|v.as_f64()).ok_or("DIRECT_C0_DELTA_INVALID")?;
 if !delta.is_finite()||delta==0.||delta.abs()>1e8{return Err("DIRECT_C0_DELTA_INVALID".into())}
 let uid=data.get("parameterUid").and_then(|v|v.as_str()).ok_or("DIRECT_C0_PARAMETER_REQUIRED")?;
 let mode=data.get("mode").and_then(|v|v.as_str()).ok_or("DIRECT_C0_MODE_INVALID")?;
 let obj=s.data.document.objects.iter().find(|o|o.id==id).ok_or("OBJECT_NOT_FOUND")?.clone();
 if obj.scale.iter().any(|&v|!v.is_finite()||v<0.0001) ||
   obj.position.iter().chain(obj.rotation.iter()).any(|v|!v.is_finite())
 {return Err("DIRECT_C0_TRANSFORM_INVALID".into())}
 let (operation,field,expected_mode)=match obj.type_id.as_str(){
  "rw.geometry.box"=>("rw.operation.primitive.box",["width","depth","height"][axis],"BOX_FACE"),
  "rw.geometry.cylinder"=>if axis==2 {("rw.operation.primitive.cylinder","height","CYL_CAP")}
     else {("rw.operation.primitive.cylinder","radius","RADIUS")},
  _=>return Err("DIRECT_C0_PRIMITIVE_UNSUPPORTED".into()),
 };
 if mode!=expected_mode{return Err("DIRECT_C0_MODE_INVALID".into())}
 let mut graph=obj.construction.ok_or("DIRECT_C0_CONSTRUCTION_MISSING")?;
 if graph.nodes.len()!=2||graph.connections.len()!=1{return Err("DIRECT_C0_COMPLEX_GRAPH".into())}
 let source=graph.nodes.iter().find(|n|n.operation_id==operation).ok_or("DIRECT_C0_SOURCE_AMBIGUOUS")?.id.clone();
 if graph.nodes.iter().filter(|n|n.operation_id==operation).count()!=1 ||
   !graph.nodes.iter().any(|n|n.id==graph.output_node&&n.operation_id==rw_kernel::operation_graph::OUTPUT) ||
   graph.connections[0].from_node!=source||graph.connections[0].to_node!=graph.output_node||
   graph.connections[0].from_port!="geometry" {return Err("DIRECT_C0_COMPLEX_GRAPH".into())}
 let param=graph.interface_parameters.iter().find(|p|p.uid==uid).ok_or("DIRECT_C0_PARAMETER_MISSING")?;
 let expected_axis=if obj.type_id=="rw.geometry.cylinder" && field=="radius" {0} else {axis as u8};
 if param.owner.as_ref().is_none_or(|o|o.node_id!=source||o.parameter_id!=field) ||
   param.direct_handle.as_ref().is_none_or(|h|h.axis!=expected_axis) ||
   param.value_type!="length" || param.unit!="mm"||!param.editable||param.direct_handle.is_none()||
   !(param.visibility=="public"||param.visibility=="advanced") ||
   graph.connections.iter().any(|c|c.to_node==source&&c.to_port==field)
 {return Err("DIRECT_C0_AUTHORITY_UNAVAILABLE".into())}
 if graph.interface_parameters.iter().filter(|p|p.owner.as_ref().is_some_and(|o|o.node_id==source&&o.parameter_id==field)).count()!=1
 {return Err("DIRECT_C0_OWNER_AMBIGUOUS".into())}
 let current=graph.nodes.iter().find(|n|n.id==source).and_then(|n|n.parameters.get(field))
   .and_then(|v|v.as_f64()).ok_or("DIRECT_C0_DIMENSION_INVALID")?;
 if !current.is_finite()||current<=0. {return Err("DIRECT_C0_DIMENSION_INVALID".into())}
 let world=world_for(&s.data.document.objects,id,s.data.document.objects.len()+1)?;
 let axis_len=(0..3).map(|i|world[axis*4+i]*world[axis*4+i]).sum::<f64>().sqrt();
 if !axis_len.is_finite()||axis_len<=1e-8{return Err("DIRECT_C0_SINGULAR_AXIS".into())}
 let next=current+delta/axis_len;
 if !next.is_finite()||next<=0. {return Err("DIRECT_C0_DIMENSION_RANGE".into())}
 param.validate(&serde_json::json!(next))?;
 let mut pos=obj.position;
 if mode!="RADIUS" {
  let mut v=[0.;3];v[axis]=side as f64*(next-current)/2.;
  let shift=rotated_scaled(v,obj.rotation,obj.scale);
  for i in 0..3{pos[i]+=shift[i];}
 }
 if pos.iter().any(|v|!v.is_finite()||v.abs()>1e8){return Err("DIRECT_C0_POSITION_RANGE".into())}
 let node=graph.nodes.iter_mut().find(|n|n.id==source).ok_or("DIRECT_C0_SOURCE_AMBIGUOUS")?;
 node.parameters.as_object_mut().ok_or("GRAPH_NODE_PARAMETERS_INVALID")?.insert(field.into(),serde_json::json!(next));
 graph.interface_parameters.iter_mut().find(|p|p.uid==uid).unwrap().default_value=serde_json::json!(next);
 let target=s.data.document.objects.iter_mut().find(|o|o.id==id).ok_or("OBJECT_NOT_FOUND")?;
 target.position=pos;target.construction=Some(graph);target.graph_parameter_values.remove(uid);
 s.data.document.revision+=1;
 Ok(())
}
// This is the sole transaction/Undo implementation. Tauri wrappers live in the parent
// so the generated command symbols retain their stable public module paths.
pub(super) fn apply_command(s:&mut DocumentState,command:EditorCommand)->Result<serde_json::Value,String>{
 if command.id=="history.undo"{let previous=s.undo.pop().ok_or("UNDO_EMPTY")?;let from=s.data.document.revision;
  let eligible=DocumentState::same_non_transform_document(&s.data.document,&previous.document);
  s.redo.push(s.data.clone());s.restore(previous);s.record_transform_transition(from,eligible);return Ok(s.snap())}
 if command.id=="history.redo"{let next=s.redo.pop().ok_or("REDO_EMPTY")?;let from=s.data.document.revision;
  let eligible=DocumentState::same_non_transform_document(&s.data.document,&next.document);
  s.undo.push(s.data.clone());s.restore(next);s.record_transform_transition(from,eligible);return Ok(s.snap())}
 // Selection is UI state, never an Undo entry and never a Document revision.
 // Validate first; do not deep-clone a potentially large authored document.
 if command.id=="object.select"{
  let id=command.target.as_deref().ok_or("MISSING_TARGET")?;
  if !s.data.document.objects.iter().any(|o|o.id==id){return Err("OBJECT_NOT_FOUND".into())}
  s.data.selected=Some(id.to_string());s.data.selected_ids=vec![id.to_string()];
  return Ok(s.selection_delta());
 }
 if command.id=="selection.set"{
  let ids:Vec<String>=serde_json::from_value(command.payload.as_ref().and_then(|v|v.get("ids")).cloned().ok_or("MISSING_SELECTION")?).map_err(|_|"INVALID_SELECTION")?;
  let available:std::collections::HashSet<&str>=s.data.document.objects.iter().map(|o|o.id.as_str()).collect();
  let mut seen=std::collections::HashSet::new();
  let selected:Vec<String>=ids.into_iter().filter(|id|available.contains(id.as_str())&&seen.insert(id.clone())).collect();
  s.data.selected=selected.last().cloned();s.data.selected_ids=selected;
  return Ok(s.selection_delta());
 }
 if command.id=="object.uv_authored_template"{return super::authored_uv::template(s,command.target.as_deref().ok_or("MISSING_TARGET")?);}
 if command.id=="scene.material_optical_diagnostic"{return rw_material_system::optical_reference::diagnostic_report(command.payload.as_ref().ok_or("MG02_REQUEST")?).map_err(|d|format!("{}: {}: {}",d.code,d.path,d.message));}
 if command.id=="scene.material_geometry_diagnostic"{return super::material_geometry::diagnostic_model(command.payload.as_ref().ok_or("MG_DIAG_REQUEST")?);}
 if command.id=="scene.photometric_reference"{return super::material_geometry::inspect_photometry(s,command.payload.as_ref().ok_or("RW_PHOTO_REQUEST")?);}
 if command.id=="scene.material_geometry_prepare"{return super::material_geometry::inspect_scene(s,command.payload.as_ref().ok_or("MG_INSPECT_INVALID")?);}
 if command.id=="object.material_geometry_inspect"{return super::material_geometry::inspect(s,command.target.as_deref().ok_or("MISSING_TARGET")?,command.payload.as_ref().ok_or("MG_INSPECT_INVALID")?);}
 let clone_started=std::time::Instant::now();
 let before=s.data.clone();
 if std::env::var_os("RW_KERNEL_PERF_TRACE").is_some(){eprintln!("[RW_PERF] command.clone id={} objects={} elapsed_ms={:.3}",command.id,s.data.document.objects.len(),clone_started.elapsed().as_secs_f64()*1000.);}

 let result=(||->Result<(),String>{match command.id.as_str(){
  "object.create"=>{
   let payload=command.payload.as_ref().ok_or("MISSING_OBJECT_TYPE")?;
   let type_id=payload.get("typeId").and_then(|v|v.as_str()).ok_or("MISSING_OBJECT_TYPE")?;
   if type_id.trim().is_empty()||type_id.len()>128{return Err("INVALID_TYPE_ID".into())}
   let content=payload.get("content").cloned();
   let registered=s.registry.read().map_err(|_|"PROVIDER_REGISTRY_LOCK_POISONED")?.create(type_id);
   let id=match registered{
    Ok((_,_,label))=>{
     let name=payload.get("name").and_then(|v|v.as_str()).unwrap_or(&label);
     if name.trim().is_empty()||name.len()>120{return Err("INVALID_NAME".into())}
     s.insert(name,type_id,content)?
    },
    Err(error)=>{
     // Only an explicitly identified unknown object may be inserted as opaque content.
     let provider_id=payload.get("providerId").and_then(|v|v.as_str()).filter(|v|!v.trim().is_empty()).ok_or(error)?;
     let name=payload.get("name").and_then(|v|v.as_str()).unwrap_or("Unavailable Object");
     if name.trim().is_empty()||name.len()>120{return Err("INVALID_NAME".into())}
     s.data.document.insert(name,type_id,provider_id,content.unwrap_or(serde_json::json!({})))
    },
   };
   s.data.selected=Some(id.clone());s.data.selected_ids=vec![id];
  },
  "graph.direct_primitive_form"=>{let id=command.target.as_deref().ok_or("MISSING_TARGET")?;let data=command.payload.as_ref().ok_or("DIRECT_C0_PAYLOAD_REQUIRED")?;direct_primitive_form(s,id,data)?;},
  "object.transform_batch"=>{let items=command.payload.as_ref().and_then(|v|v.get("items")).and_then(|v|v.as_array()).ok_or("INVALID_BATCH")?;if items.is_empty(){return Err("EMPTY_BATCH".into())}let mut seen=std::collections::HashSet::new();let mut update=vec![];for item in items {let id=item.get("id").and_then(|v|v.as_str()).ok_or("MISSING_TARGET")?;if !seen.insert(id){return Err("DUPLICATE_TARGET".into())}if !s.data.document.objects.iter().any(|o|o.id==id){return Err("OBJECT_NOT_FOUND".into())}let payload=Some(item.clone());let pos=read_xyz(&payload,"position",false)?;let rot=read_xyz(&payload,"rotation",false)?;let scale=read_xyz(&payload,"scale",true)?;update.push((id.to_string(),pos,rot,scale));}for (id,pos,rot,scale) in update {let o=s.data.document.objects.iter_mut().find(|o|o.id==id).unwrap();o.position=pos;o.rotation=rot;o.scale=scale;}s.data.document.revision+=1;},
  "object.duplicate_batch"=>{
   let ids:Vec<String>=serde_json::from_value(command.payload.as_ref().and_then(|v|v.get("ids")).cloned().ok_or("MISSING_SELECTION")?).map_err(|_|"INVALID_SELECTION")?;
   let originals:Vec<ObjectRecord>=ids.iter().map(|id|s.data.document.objects.iter().find(|o|o.id==*id).cloned().ok_or_else(||"OBJECT_NOT_FOUND".to_string())).collect::<Result<_,String>>()?;
   let selected:Vec<String>=originals.into_iter().map(|orig|s.duplicate_object(&orig,[0.,0.,0.])).collect::<Result<_,String>>()?;
   s.data.selected=selected.last().cloned();s.data.selected_ids=selected;
  },
  "graph.expose_parameter" | "graph.set_parameter" | "graph.remove_parameter" | "graph.define_parameter" | "graph.rename_parameter" | "graph.bind_parameter" | "graph.set_presentation" | "graph.configure_parameter"=>{
    let id=command.target.as_deref().ok_or("MISSING_TARGET")?;
    let data=command.payload.as_ref().ok_or("MISSING_GRAPH_PAYLOAD")?;
    let object=s.data.document.objects.iter().find(|o|o.id==id).ok_or("OBJECT_NOT_FOUND")?;
    let mut graph=object.construction.clone().ok_or("CONSTRUCTION_NOT_SUPPORTED")?;
    let mut values=object.graph_parameter_values.clone();
    match command.id.as_str(){
      "graph.expose_parameter"=>{
       let node=data.get("nodeId").and_then(|v|v.as_str()).ok_or("MISSING_GRAPH_NODE")?;
       let name=data.get("parameterId").and_then(|v|v.as_str()).ok_or("MISSING_PARAMETER")?;
       let ops=s.operations.read().map_err(|_|"OPERATION_REGISTRY_LOCK_POISONED")?;
       rw_kernel::graph_parameters::expose_wired(&mut graph,&ops,node,name)?;
      },
      "graph.define_parameter"=>{
       let ty=data.get("valueType").and_then(|v|v.as_str()).ok_or("MISSING_PARAMETER_TYPE")?;
       let label=data.get("label").and_then(|v|v.as_str()).ok_or("MISSING_PARAMETER_LABEL")?;
       rw_kernel::graph_parameters::define_parameter(&mut graph,label,ty)?;
      },
      "graph.configure_parameter"=>{
       let uid=data.get("parameterUid").and_then(|v|v.as_str()).ok_or("MISSING_PARAMETER_UID")?;
       let param=graph.interface_parameters.iter_mut().find(|p|p.uid==uid).ok_or("GRAPH_PARAMETER_NOT_FOUND")?;
       if let Some(label)=data.get("label") {let name=label.as_str().ok_or("GRAPH_PARAMETER_LABEL_INVALID")?;
         if name.trim().is_empty()||name.len()>64{return Err("GRAPH_PARAMETER_LABEL_INVALID".into())}param.label=name.into();}
       if param.owner.is_some() && data.get("valueType").is_some_and(|v|v.as_str()!=Some(param.value_type.as_str())){return Err("GRAPH_OWNED_PARAMETER_TYPE_LOCKED".into())}
       if let Some(t)=data.get("valueType") {let ty=t.as_str().ok_or("GRAPH_PARAMETER_TYPE_UNKNOWN")?;
         if ty!=param.value_type {if graph.connections.iter().any(|c|graph.nodes.iter().any(|n|n.id==c.from_node&&n.operation_id==rw_kernel::operation_graph::PARAMETER_NODE&&n.parameters.get("parameterUid").and_then(|v|v.as_str())==Some(uid)))||!param.bindings.is_empty()||values.contains_key(uid){return Err("GRAPH_PARAMETER_TYPE_CONNECTED".into())}
           let (default,unit)=match ty {"scalar"=>(serde_json::json!(0.0),""),"length"=>(serde_json::json!(0.0),"mm"),"angle"=>(serde_json::json!(0.0),"deg"),"integer"=>(serde_json::json!(0),""),"boolean"=>(serde_json::json!(false),""),"vector3"=>(serde_json::json!([0.0,0.0,0.0]),"mm"),"color"=>(serde_json::json!([1.0,1.0,1.0]),""),_=>return Err("GRAPH_PARAMETER_TYPE_UNKNOWN".into())};
           param.value_type=ty.into();param.unit=unit.into();param.default_value=default;param.min=None;param.max=None;}
       }
       if let Some(v)=data.get("min") {param.min=if v.is_null(){None}else{Some(v.as_f64().ok_or("GRAPH_PARAMETER_RANGE_INVALID")?)}};
       if let Some(v)=data.get("max") {param.max=if v.is_null(){None}else{Some(v.as_f64().ok_or("GRAPH_PARAMETER_RANGE_INVALID")?)}};
       if param.min.zip(param.max).is_some_and(|(a,b)|a>b){return Err("GRAPH_PARAMETER_RANGE_INVALID".into())}
       if let Some(v)=data.get("defaultValue") {param.default_value=v.clone();}
       if let Some(v)=data.get("visibility") {let visibility=v.as_str().ok_or("GRAPH_VISIBILITY_INVALID")?;
         if !matches!(visibility,"public"|"advanced"|"internal"){return Err("GRAPH_VISIBILITY_INVALID".into())}param.visibility=visibility.into();}
       if let Some(v)=data.get("editable") {param.editable=v.as_bool().ok_or("GRAPH_EDITABLE_INVALID")?;}
       param.validate(&param.default_value)?;if let Some(v)=values.get(uid){param.validate(v)?;}
       if data.get("defaultValue").is_some(){
         if let Some(owner)=param.owner.clone(){
           let authored=param.default_value.clone();
           let node=graph.nodes.iter_mut().find(|n|n.id==owner.node_id).ok_or("GRAPH_PARAMETER_OWNER_MISSING")?;
           node.parameters.as_object_mut().ok_or("GRAPH_NODE_PARAMETERS_INVALID")?.insert(owner.parameter_id,authored);
         }
       }
      },
      "graph.set_presentation"=>{
       let uid=data.get("parameterUid").and_then(|v|v.as_str()).ok_or("MISSING_PARAMETER_UID")?;
       let visibility=data.get("visibility").and_then(|v|v.as_str()).ok_or("GRAPH_VISIBILITY_INVALID")?;
       let editable=data.get("editable").and_then(|v|v.as_bool()).ok_or("GRAPH_EDITABLE_INVALID")?;
       rw_kernel::graph_parameters::update_presentation(&mut graph,uid,visibility,editable)?;
      },
      "graph.rename_parameter"=>{
       let uid=data.get("parameterUid").and_then(|v|v.as_str()).ok_or("MISSING_PARAMETER_UID")?;
       let label=data.get("label").and_then(|v|v.as_str()).ok_or("MISSING_PARAMETER_LABEL")?;
       if label.trim().is_empty()||label.len()>64{return Err("GRAPH_PARAMETER_LABEL_INVALID".into())}
       let param=graph.interface_parameters.iter_mut().find(|p|p.uid==uid).ok_or("GRAPH_PARAMETER_NOT_FOUND")?;param.label=label.to_string();
      },
      "graph.bind_parameter"=>{
       let uid=data.get("parameterUid").and_then(|v|v.as_str()).ok_or("MISSING_PARAMETER_UID")?;
       let node=data.get("nodeId").and_then(|v|v.as_str()).ok_or("MISSING_GRAPH_NODE")?;
       let field=data.get("parameterId").and_then(|v|v.as_str()).ok_or("MISSING_PARAMETER")?;
       let ops=s.operations.read().map_err(|_|"OPERATION_REGISTRY_LOCK_POISONED")?;
       rw_kernel::graph_parameters::bind_parameter(&mut graph,&ops,uid,node,field,&values)?;
       graph.interface_parameters.iter_mut().find(|p|p.uid==uid).unwrap().bindings.retain(|b|!(b.node_id==node&&b.parameter_id==field));
       let target=graph.node(node).ok_or("GRAPH_NODE_NOT_FOUND")?.clone();
       let new_id=loop{let candidate=format!("parameter_{:04}",graph.nodes.len()+graph.connections.len()+graph.next_parameter_id as usize);
         if graph.node(&candidate).is_none(){break candidate;}graph.next_parameter_id+=1;};
       graph.insert(OperationNode{id:new_id.clone(),operation_id:rw_kernel::operation_graph::PARAMETER_NODE.into(),parameters:serde_json::json!({"parameterUid":uid}),position:[(target.position[0]-235.).max(0.),target.position[1]+28.],extensions:BTreeMap::new()})?;
       graph.connect(&ops,Connection{from_node:new_id,from_port:"value".into(),to_node:node.into(),to_port:field.into()})?;
      },
      "graph.set_parameter"=>{
       let uid=data.get("parameterUid").and_then(|v|v.as_str()).ok_or("MISSING_PARAMETER_UID")?;
       let value=data.get("value").ok_or("MISSING_PARAMETER_VALUE")?;
       let param=graph.interface_parameters.iter().find(|p|p.uid==uid).ok_or("GRAPH_PARAMETER_NOT_FOUND")?;
       if !param.editable{return Err("PARAMETER_NOT_EDITABLE".into())}param.validate(value)?;
       if let Some(owner)=param.owner.clone(){
         let node=graph.nodes.iter_mut().find(|n|n.id==owner.node_id).ok_or("GRAPH_PARAMETER_OWNER_MISSING")?;
         node.parameters.as_object_mut().ok_or("GRAPH_NODE_PARAMETERS_INVALID")?.insert(owner.parameter_id,value.clone());
         graph.interface_parameters.iter_mut().find(|p|p.uid==uid).unwrap().default_value=value.clone();
         values.remove(uid);
       }else{rw_kernel::graph_parameters::update_instance(&graph,&mut values,uid,value)?;}
      },
      "graph.remove_parameter"=>{
       let uid=data.get("parameterUid").and_then(|v|v.as_str()).ok_or("MISSING_PARAMETER_UID")?;
       if graph.interface_parameters.iter().any(|p|p.uid==uid&&p.owner.is_some()){
         let node=graph.nodes.iter_mut().find(|n|n.operation_id==rw_kernel::operation_graph::PARAMETER_NODE&&n.parameters.get("parameterUid").and_then(|v|v.as_str())==Some(uid)).ok_or("GRAPH_PARAMETER_NODE_NOT_EXPOSED")?;
         node.extensions.insert("hiddenInGraph".into(),serde_json::json!(true));
       } else {
       let old=graph.interface_parameters.len();graph.interface_parameters.retain(|p|p.uid!=uid);
       if graph.interface_parameters.len()==old{return Err("GRAPH_PARAMETER_NOT_FOUND".into())}
       values.remove(uid);
       let ids:Vec<String>=graph.nodes.iter().filter(|n|n.operation_id==rw_kernel::operation_graph::PARAMETER_NODE&&n.parameters.get("parameterUid").and_then(|v|v.as_str())==Some(uid)).map(|n|n.id.clone()).collect();
       for id in ids{graph.remove(&id)?;}
       }
      },
      _=>unreachable!(),
    }
    rw_kernel::graph_parameters::resolve_graph(&graph,&values)?;
    let next_revision=s.data.document.revision+1;
    let record=s.data.document.objects.iter_mut().find(|o|o.id==id).unwrap();
    record.construction=Some(graph);record.graph_parameter_values=values;
    if matches!(command.id.as_str(),"graph.set_parameter"|"graph.remove_parameter"|"graph.bind_parameter"|"graph.configure_parameter"){
       if let Some(payload)=record.payload.as_object_mut(){payload.insert("assetId".into(),serde_json::json!(format!("asset_gp_{}_{}",id,next_revision)));}
    }
    s.data.document.revision+=1;
  },
  "construction.import_json"=>{
    let id=command.target.as_deref().ok_or("MISSING_TARGET")?;
    let payload=command.payload.as_ref().ok_or("J1_IMPORT_MISSING")?;
    let expected=payload.get("expectedRevision").and_then(|v|v.as_u64()).ok_or("J1_REVISION_REQUIRED")?;
    if s.data.document.revision!=expected{return Err("J1_STALE_IMPORT".into())}
    let file=payload.get("document").ok_or("J1_IMPORT_MISSING")?;
    s.import_construction(id,file.clone())?;
  },
  "construction.add_node" | "construction.remove_node" | "construction.remove_nodes" | "construction.paste_nodes" | "construction.connect" |
  "construction.disconnect" | "construction.add_port" | "construction.remove_port" | "construction.set_parameter" | "construction.move_node" | "construction.move_nodes" |
  "construction.reset"=>{
    let id=command.target.as_deref().ok_or("MISSING_TARGET")?;
    let data=command.payload.as_ref().ok_or("MISSING_GRAPH_PAYLOAD")?;
    let object=s.data.document.objects.iter().find(|o|o.id==id).ok_or("OBJECT_NOT_FOUND")?;
    let mut graph=object.construction.clone().ok_or("CONSTRUCTION_NOT_SUPPORTED")?;
    let ops=s.operations.read().map_err(|_|"OPERATION_REGISTRY_LOCK_POISONED")?;
    match command.id.as_str(){
      "construction.add_node"=>{
        let operation_id=data.get("operationId").and_then(|v|v.as_str()).ok_or("MISSING_OPERATION_ID")?;
        let spec=ops.operation(operation_id)?;
        if operation_id==OUTPUT{return Err("RESERVED_GRAPH_OPERATION".into())}
        let mut serial=1;
        let node_id=loop{let candidate=format!("node_{serial:04}");if graph.node(&candidate).is_none(){break candidate}serial+=1;};
        let parameters=spec.parameters.iter().map(|p|(p.id.clone(),p.default_value.clone())).collect::<serde_json::Map<String,serde_json::Value>>();
        let position:[f32;2]=data.get("position").and_then(|v|serde_json::from_value(v.clone()).ok()).unwrap_or([220.,48.]);
        if position.iter().any(|v|!v.is_finite()||v.abs()>100000.){return Err("INVALID_NODE_POSITION".into())}
        let mut parameters=parameters;
        if operation_id==rw_kernel::operation_graph::PARAMETER_NODE {
          let uid=rw_kernel::graph_parameters::define_parameter(&mut graph,"Parameter","scalar")?;
          parameters.insert("parameterUid".into(),serde_json::json!(uid));
        }
        graph.insert(OperationNode{id:node_id.clone(),operation_id:operation_id.into(),parameters:serde_json::Value::Object(parameters),position,extensions:BTreeMap::new()})?;
        rw_kernel::graph_parameters::register_primitive_owned(&mut graph,&node_id)?;
        // A new single-input/single-output operation is inserted before the output when compatible.
        if spec.inputs.len()==1&&spec.outputs.len()==1{
            let output_id=graph.output_node.clone();
            if let Some(old)=graph.connections.iter().find(|c|c.to_node==output_id && graph.dynamic_ports.iter().any(|p|p.node_id==output_id && p.port_uid==c.to_port)).cloned(){
                let upstream_type=graph.node(&old.from_node).and_then(|n|ops.operation(&n.operation_id).ok()).and_then(|d|d.outputs.iter().find(|p|p.id==old.from_port)).map(|p|p.type_id.as_str());
                if spec.inputs[0].type_id==spec.outputs[0].type_id && upstream_type==Some(spec.inputs[0].type_id.as_str()) {
                    graph.connect(&ops,Connection{from_node:old.from_node,from_port:old.from_port,to_node:node_id.clone(),to_port:spec.inputs[0].id.clone()})?;
                    let first_port=graph.dynamic_ports.iter().find(|p|p.node_id==output_id).ok_or("GRAPH_OUTPUT_PORT_MISSING")?.port_uid.clone();
                    graph.connect(&ops,Connection{from_node:node_id,from_port:spec.outputs[0].id.clone(),to_node:output_id,to_port:first_port})?;
                }
            }
        }
      },
      "construction.remove_nodes"=>{
       let ids:Vec<String>=serde_json::from_value(data.get("nodeIds").cloned().ok_or("GRAPH_SELECTION_MISSING")?).map_err(|_|"GRAPH_SELECTION_INVALID")?;
       if ids.len()>128{return Err("GRAPH_SELECTION_LIMIT".into())}
       let unique:std::collections::BTreeSet<String>=ids.into_iter().collect();
       if unique.contains(&graph.output_node){return Err("RESERVED_GRAPH_NODE".into())}
       for id in &unique {if graph.node(id).is_none(){return Err("GRAPH_NODE_NOT_FOUND".into())}}
       for id in unique {
         let owned_uid=graph.node(&id).filter(|n|n.operation_id==rw_kernel::operation_graph::PARAMETER_NODE)
          .and_then(|n|n.parameters.get("parameterUid").and_then(|v|v.as_str())).map(str::to_owned);
         if owned_uid.as_deref().is_some_and(|uid|graph.interface_parameters.iter().any(|p|p.uid==uid&&p.owner.is_some())){
           graph.nodes.iter_mut().find(|n|n.id==id).unwrap().extensions.insert("hiddenInGraph".into(),serde_json::json!(true));
         }else{graph.remove(&id)?;}
       }
      },
      "construction.paste_nodes"=>{
       let clip=data.get("clipboard").ok_or("GRAPH_CLIPBOARD_MISSING")?;
       if clip.get("version").and_then(|v|v.as_u64())!=Some(1){return Err("GRAPH_CLIPBOARD_VERSION".into())}
       let source:Vec<OperationNode>=serde_json::from_value(clip.get("nodes").cloned().ok_or("GRAPH_CLIPBOARD_NODES")?).map_err(|_|"GRAPH_CLIPBOARD_NODES")?;
       if source.is_empty()||source.len()>128{return Err("GRAPH_CLIPBOARD_LIMIT".into())}
       let wires:Vec<Connection>=serde_json::from_value(clip.get("connections").cloned().unwrap_or(serde_json::json!([]))).map_err(|_|"GRAPH_CLIPBOARD_CONNECTIONS")?;
       let ports:Vec<rw_kernel::node_contract::PortInstance>=serde_json::from_value(clip.get("dynamicPorts").cloned().unwrap_or(serde_json::json!([]))).map_err(|_|"GRAPH_CLIPBOARD_PORTS")?;
       let at:[f32;2]=serde_json::from_value(data.get("position").cloned().ok_or("GRAPH_PASTE_POSITION")?).map_err(|_|"GRAPH_PASTE_POSITION")?;
       if at.iter().any(|v|!v.is_finite()){return Err("GRAPH_PASTE_POSITION".into())}
       // Owned parameter reference is part of its Primitive's presentation,
       // not an independent value. A standalone clone would duplicate a view.
       let source_ids:std::collections::BTreeSet<String>=source.iter().map(|n|n.id.clone()).collect();
       for n in &source {
         if n.operation_id!=rw_kernel::operation_graph::PARAMETER_NODE{continue}
         let uid=n.parameters.get("parameterUid").and_then(|v|v.as_str()).ok_or("GRAPH_PARAMETER_NOT_FOUND")?;
         if let Some(owner)=graph.interface_parameters.iter().find(|p|p.uid==uid).and_then(|p|p.owner.as_ref()){
           if !source_ids.contains(&owner.node_id){return Err("GRAPH_CLIPBOARD_OWNED_REFERENCE_REQUIRES_OWNER".into())}
         }
       }
       let original_sources=source.clone();
       let x0=source.iter().map(|n|n.position[0]).fold(f32::INFINITY,f32::min);
       let y0=source.iter().map(|n|n.position[1]).fold(f32::INFINITY,f32::min);
       let mut ids=BTreeMap::<String,String>::new();
       for item in source {
         if item.operation_id==OUTPUT||item.id==graph.output_node||ids.contains_key(&item.id){return Err("GRAPH_CLIPBOARD_INVALID".into())}
         let mut serial=1;let new_id=loop {let candidate=format!("node_{serial:04}");if graph.node(&candidate).is_none(){break candidate;}serial+=1;};
         let mut cloned=item.clone();cloned.id=new_id.clone();cloned.position=[(at[0]+item.position[0]-x0).round().max(0.),(at[1]+item.position[1]-y0).round().max(0.)];
         if cloned.position.iter().any(|v|!v.is_finite()||*v>100000.){return Err("INVALID_NODE_POSITION".into())}
         if cloned.operation_id==rw_kernel::operation_graph::PARAMETER_NODE {
           let uid=cloned.parameters.get("parameterUid").and_then(|v|v.as_str()).ok_or("GRAPH_PARAMETER_NOT_FOUND")?;
           if !graph.interface_parameters.iter().any(|p|p.uid==uid){return Err("GRAPH_PARAMETER_NOT_FOUND".into())}
         }
         graph.insert(cloned)?;
         rw_kernel::graph_parameters::register_primitive_owned(&mut graph,&new_id)?;
         ids.insert(item.id,new_id);
       }
       // An exposed owned parameter cloned with its primitive must reference
       // the pasted primitive's new public UID, not the original owner's UID.
       for source in &original_sources {
         if source.operation_id!=rw_kernel::operation_graph::PARAMETER_NODE{continue;}
         let Some(old_uid)=source.parameters.get("parameterUid").and_then(|v|v.as_str()) else{continue};
         let Some(original)=graph.interface_parameters.iter().find(|p|p.uid==old_uid) else{continue};
         let Some(owner)=original.owner.as_ref() else{continue};
         let Some(new_owner)=ids.get(&owner.node_id) else{continue};
         if let Some(new_node)=ids.get(&source.id).and_then(|id|graph.nodes.iter_mut().find(|n|n.id==*id)){
           new_node.parameters["parameterUid"]=serde_json::json!(format!("gp_{new_owner}_{}",owner.parameter_id));
         }
       }
       let mut port_ids=BTreeMap::<(String,String),String>::new();
       for item in ports {if let Some(node_id)=ids.get(&item.node_id){
         let serial=graph.next_dynamic_port_id.max(2);graph.next_dynamic_port_id=serial+1;
         let new_port=format!("port_{serial:04}");port_ids.insert((item.node_id.clone(),item.port_uid.clone()),new_port.clone());
         graph.dynamic_ports.push(rw_kernel::node_contract::PortInstance{node_id:node_id.clone(),port_uid:new_port,group_key:item.group_key,label:item.label});
       }}
       // Rebind authored U/V expression AST as well as connection endpoints.
       // A profile references ports in its owning node's LOCAL namespace.
       for (old_node,new_node) in &ids {
         let local_ports:BTreeMap<String,String>=port_ids.iter()
           .filter(|((node,_),_)|node==old_node)
           .map(|((_,old_port),new_port)|(old_port.clone(),new_port.clone())).collect();
         if let Some(node)=graph.nodes.iter_mut().find(|n|&n.id==new_node){
           if node.operation_id==rw_kernel::operation_graph::PATH2D_SOURCE {
             let value=node.parameters.get("path2d").ok_or("PATH2D_MISSING")?;
             let mut path:rw_kernel::path2d::Path2D=serde_json::from_value(value.clone()).map_err(|_|"PATH2D_INVALID")?;
             rw_kernel::path2d::remap_input_ports(&mut path,&local_ports)?;
             node.parameters["path2d"]=serde_json::to_value(path).map_err(|_|"PATH2D_SERIALIZE")?;
           }
           if node.operation_id==rw_kernel::operation_graph::PROFILE2D_SOURCE {
             let value=node.parameters.get("profile2d").ok_or("PROFILE2D_MISSING")?;
             let mut profile:rw_kernel::profile2d::Profile2D=serde_json::from_value(value.clone()).map_err(|_|"PROFILE2D_INVALID")?;
             rw_kernel::profile2d::remap_input_ports(&mut profile,&local_ports)?;
             node.parameters["profile2d"]=serde_json::to_value(profile).map_err(|_|"PROFILE2D_SERIALIZE")?;
           }
         }
       }
       for item in wires {
         let from=ids.get(&item.from_node).ok_or("GRAPH_CLIPBOARD_EXTERNAL_WIRE")?;
         let to=ids.get(&item.to_node).ok_or("GRAPH_CLIPBOARD_EXTERNAL_WIRE")?;
         let fp=port_ids.get(&(item.from_node.clone(),item.from_port.clone())).cloned().unwrap_or(item.from_port);
         let tp=port_ids.get(&(item.to_node.clone(),item.to_port.clone())).cloned().unwrap_or(item.to_port);
         graph.connect(&ops,Connection{from_node:from.clone(),from_port:fp,to_node:to.clone(),to_port:tp})?;
       }
      },
      "construction.remove_node"=>{
        let node_id=data.get("nodeId").and_then(|v|v.as_str()).ok_or("MISSING_GRAPH_NODE")?;
        
        let owned_uid=graph.node(node_id).filter(|n|n.operation_id==rw_kernel::operation_graph::PARAMETER_NODE)
          .and_then(|n|n.parameters.get("parameterUid").and_then(|v|v.as_str())).map(str::to_owned);
        if owned_uid.as_deref().is_some_and(|uid|graph.interface_parameters.iter().any(|p|p.uid==uid&&p.owner.is_some())){
          graph.nodes.iter_mut().find(|n|n.id==node_id).unwrap().extensions.insert("hiddenInGraph".into(),serde_json::json!(true));
        }else{
          let incoming=graph.connections.iter().find(|c|c.to_node==node_id).cloned();
          let outgoing:Vec<_>=graph.connections.iter().filter(|c|c.from_node==node_id).cloned().collect();
          graph.remove(node_id)?;
          if let Some(previous)=incoming {
            for next in outgoing {
              let wire=Connection {from_node:previous.from_node.clone(),from_port:previous.from_port.clone(),to_node:next.to_node,to_port:next.to_port};
              let _=graph.connect(&ops,wire);
            }
          }
        }
      },
      "construction.connect"=>{
        let wire:Connection=serde_json::from_value(data.clone()).map_err(|_|"INVALID_GRAPH_CONNECTION")?;
        graph.connect(&ops,wire)?;
      },
      "construction.disconnect"=>{
        graph.disconnect(data.get("toNode").and_then(|v|v.as_str()).ok_or("MISSING_GRAPH_NODE")?,data.get("toPort").and_then(|v|v.as_str()).ok_or("MISSING_GRAPH_PORT")?)?;
      },
      "construction.add_port"=>{
        let node_id=data.get("nodeId").and_then(|v|v.as_str()).ok_or("MISSING_GRAPH_NODE")?;
        let group=data.get("groupKey").and_then(|v|v.as_str()).ok_or("MISSING_PORT_GROUP")?;
        graph.add_port(&ops,node_id,group)?;
      },
      "construction.remove_port"=>{
        let node_id=data.get("nodeId").and_then(|v|v.as_str()).ok_or("MISSING_GRAPH_NODE")?;
        let port=data.get("portUid").and_then(|v|v.as_str()).ok_or("MISSING_GRAPH_PORT")?;
        graph.remove_port(&ops,node_id,port)?;
      },
      "construction.set_parameter"=>{
        let node_id=data.get("nodeId").and_then(|v|v.as_str()).ok_or("MISSING_GRAPH_NODE")?;
        let name=data.get("parameter").and_then(|v|v.as_str()).ok_or("MISSING_PARAMETER")?;
        let value=data.get("value").ok_or("MISSING_PARAMETER_VALUE")?;
        let node=graph.node(node_id).ok_or("GRAPH_NODE_NOT_FOUND")?;
        let descriptor=ops.operation(&node.operation_id)?;
        if graph.interface_parameters.iter().any(|p|p.bindings.iter().any(|b|b.node_id==node_id&&b.parameter_id==name)){return Err("PARAMETER_EXPOSED_USE_INSPECTOR".into())}
        let parameter=descriptor.parameters.iter().find(|p|p.id==name).ok_or("UNKNOWN_PARAMETER")?;
        if parameter.kind=="number"{
            let number=value.as_f64().ok_or("INVALID_NUMBER_PARAMETER")?;
            if !number.is_finite()||parameter.min.is_some_and(|min|number<min)||parameter.max.is_some_and(|max|number>max){return Err("PARAMETER_OUT_OF_RANGE".into())}
        }else if parameter.kind=="size_mode" {
            let size_mode=value.as_str().ok_or("POLYGON_SIZE_MODE_REQUIRED")?;
            rw_kernel::primitive_solids::PolygonSizeMode::from_str(size_mode)?;
        }else if parameter.kind=="parameter_ref" {
            let uid=value.as_str().ok_or("GRAPH_PARAMETER_UID_INVALID")?;
            if !uid.is_empty()&&!graph.interface_parameters.iter().any(|p|p.uid==uid){return Err("GRAPH_PARAMETER_NOT_FOUND".into())}
        }else if parameter.kind=="path2d" {
            let authored:rw_kernel::path2d::Path2D=serde_json::from_value(value.clone()).map_err(|_|"PATH2D_INVALID")?;
            rw_kernel::path2d::validate_definition(&authored)?;
        }else if parameter.kind=="profile2d" {
            let authored:rw_kernel::profile2d::Profile2D=serde_json::from_value(value.clone()).map_err(|_|"PROFILE2D_INVALID")?;
            rw_kernel::profile2d::validate_definition(&authored)?;
        }else{return Err("UNSUPPORTED_PARAMETER_KIND".into())}
        graph.nodes.iter_mut().find(|n|n.id==node_id).unwrap().parameters.as_object_mut().ok_or("INVALID_NODE_PARAMETERS")?.insert(name.into(),value.clone());
        if let Some(p)=graph.interface_parameters.iter_mut().find(|p|p.owner.as_ref().is_some_and(|o|o.node_id==node_id&&o.parameter_id==name)){p.default_value=value.clone();}
      },
      "construction.move_nodes"=>{
        let items=data.get("items").and_then(|v|v.as_array()).ok_or("MISSING_NODE_ITEMS")?;
        if items.is_empty()||items.len()>512{return Err("INVALID_NODE_ITEMS".into())}
        let mut visited=std::collections::BTreeSet::new();
        for item in items {
            let id=item.get("nodeId").and_then(|v|v.as_str()).ok_or("MISSING_GRAPH_NODE")?;
            if !visited.insert(id){return Err("DUPLICATE_GRAPH_NODE".into())}
            let position:[f32;2]=serde_json::from_value(item.get("position").ok_or("MISSING_NODE_POSITION")?.clone()).map_err(|_|"INVALID_NODE_POSITION")?;
            if position.iter().any(|v|!v.is_finite()||v.abs()>100000.){return Err("INVALID_NODE_POSITION".into())}
            graph.nodes.iter_mut().find(|n|n.id==id).ok_or("GRAPH_NODE_NOT_FOUND")?.position=position;
        }
      },
      "construction.move_node"=>{
        let node_id=data.get("nodeId").and_then(|v|v.as_str()).ok_or("MISSING_GRAPH_NODE")?;
        let position:[f32;2]=serde_json::from_value(data.get("position").ok_or("MISSING_NODE_POSITION")?.clone()).map_err(|_|"INVALID_NODE_POSITION")?;
        if position.iter().any(|v|!v.is_finite()||v.abs()>100000.){return Err("INVALID_NODE_POSITION".into())}
        graph.nodes.iter_mut().find(|n|n.id==node_id).ok_or("GRAPH_NODE_NOT_FOUND")?.position=position;
      },
      "construction.reset"=>{
        graph=s.registry.read().map_err(|_|"PROVIDER_REGISTRY_LOCK_POISONED")?.default_construction(object)?.ok_or("CONSTRUCTION_NOT_SUPPORTED")?;
      },
      _=>unreachable!(),
    }
    graph.check_cycles()?;
    // Structural graph changes may invalidate interface bindings; remove only affected declarations.
    let bindings_changed=matches!(command.id.as_str(),"construction.remove_node"|"construction.remove_nodes"|"construction.reset");
    if bindings_changed {
      // Keep public parameter identity; disconnect only vanished/incompatible targets.
      // Missing providers remain opaque: never delete a binding merely because its module is offline.
      for param in &mut graph.interface_parameters {
        param.bindings.retain(|b|{
          graph.nodes.iter().find(|n|n.id==b.node_id).is_some_and(|n|{
            ops.operation(&n.operation_id).map(|spec|spec.parameters.iter().any(|p|p.id==b.parameter_id)).unwrap_or(true)
          })
        });
      }
    }
    // Owned parameter descriptors cannot outlive the node that owns the literal.
    let surviving:std::collections::BTreeSet<String>=graph.nodes.iter().map(|n|n.id.clone()).collect();
    graph.interface_parameters.retain(|p|p.owner.as_ref().is_none_or(|o|surviving.contains(&o.node_id)));
    let valid_ids:std::collections::BTreeSet<String>=graph.interface_parameters.iter().map(|p|p.uid.clone()).collect();
    // Remove now-orphaned Parameter reference nodes if their Primitive owner was deleted.
    let stale:Vec<String>=graph.nodes.iter().filter(|n|n.operation_id==rw_kernel::operation_graph::PARAMETER_NODE
       &&n.parameters.get("parameterUid").and_then(|v|v.as_str()).is_some_and(|uid|!valid_ids.contains(uid))).map(|n|n.id.clone()).collect();
    for id in stale{graph.remove(&id)?;}
    for p in &graph.interface_parameters {if p.owner.is_some(){rw_kernel::graph_parameters::effective_owned_value(&graph,&object.graph_parameter_values,p)?;}}
    let record=s.data.document.objects.iter_mut().find(|o|o.id==id).unwrap();
    record.graph_parameter_values.retain(|uid,_|valid_ids.contains(uid));
    record.construction=Some(graph);
    // Changing a public binding through the low-level graph is an explicit detach.
    // Moving node cards is presentational and does not detach.

    s.data.document.revision+=1;
  },
  "object.delete"=>{let id=command.target.as_deref().ok_or("MISSING_TARGET")?;if !s.data.document.objects.iter().any(|o|o.id==id){return Err("OBJECT_NOT_FOUND".into())}let children:Vec<(String,[f64;16],[f64;3])>=s.data.document.objects.iter().filter(|o|o.parent.as_deref()==Some(id)).map(|o|Ok((o.id.clone(),world_for(&s.data.document.objects,&o.id,s.data.document.objects.len()+1)?,o.pivot))).collect::<Result<_,String>>()?;
    let rebased:Vec<(String,[f64;3],[f64;3],[f64;3])>=children.iter().map(|(id,world,piv)|{let (p,r,k)=decompose_world_local(world,*piv)?;Ok((id.clone(),p,r,k))}).collect::<Result<_,String>>()?;
    s.data.document.objects.retain(|o|o.id!=id);
    for (child_id,p,r,k) in rebased{let o=s.data.document.objects.iter_mut().find(|o|o.id==child_id).unwrap();o.parent=None;o.position=p;o.rotation=r;o.scale=k;}
    s.data.selected=s.data.document.objects.first().map(|o|o.id.clone());s.data.selected_ids=s.data.selected.clone().into_iter().collect();s.data.document.revision+=1;},
  "object.duplicate"=>{
   let id=command.target.as_deref().ok_or("MISSING_TARGET")?;
   let orig=s.data.document.objects.iter().find(|o|o.id==id).ok_or("OBJECT_NOT_FOUND")?.clone();
   let new_id=s.duplicate_object(&orig,[15.,0.,0.])?;
   s.data.selected=Some(new_id.clone());s.data.selected_ids=vec![new_id];
  },
  "object.set_display_color"=>{let id=command.target.as_deref().ok_or("MISSING_TARGET")?;let value:Vec<f32>=serde_json::from_value(command.payload.as_ref().and_then(|p|p.get("color")).cloned().ok_or("MISSING_COLOR")?).map_err(|_|"INVALID_COLOR")?;if value.len()!=3||value.iter().any(|v|!v.is_finite()||*v<0.||*v>1.){return Err("INVALID_COLOR".into())}let o=s.data.document.objects.iter_mut().find(|o|o.id==id).ok_or("OBJECT_NOT_FOUND")?;o.display_color=[value[0],value[1],value[2]];s.data.document.revision+=1;},
  "object.material_geometry_set"|"object.material_geometry_clear"=>{
   use super::material_geometry as mg;
   let id=command.target.as_deref().ok_or("MISSING_TARGET")?;
   let payload=command.payload.as_ref().and_then(serde_json::Value::as_object).ok_or("MG_ATTACHMENT_INVALID")?;
   let set=command.id=="object.material_geometry_set";
   if payload.len()!=(if set{2}else{1}){return Err("MG_ATTACHMENT_INVALID".into())}
   if payload.get("expectedRevision").and_then(serde_json::Value::as_u64)!=Some(s.data.document.revision){return Err("MG_STALE_REVISION".into())}
   let candidate=if set{Some(mg::candidate(s,id,payload.get("source").ok_or("MG_ATTACHMENT_INVALID")?)?)}else{None};
   let object=s.data.document.objects.iter_mut().find(|o|o.id==id).ok_or("OBJECT_NOT_FOUND")?;
   if let Some(value)=candidate{
    if object.extensions.get(mg::KEY)!=Some(&value){object.extensions.insert(mg::KEY.into(),value);s.data.document.revision+=1;}
   }else if object.extensions.remove(mg::KEY).is_some(){s.data.document.revision+=1;}
   mg::collect(s.objects())?;
  },
  "object.uv_authored_set"|"object.uv_authored_clear"|"object.uv_mikk_generate"=>{
   use super::authored_uv as uv;
   let id=command.target.as_deref().ok_or("MISSING_TARGET")?;
   let value=if command.id=="object.uv_authored_set"{
    let payload=command.payload.as_ref().ok_or("RW_UV182_SOURCE_MISSING")?;
    if payload.get("expectedRevision").and_then(|v|v.as_u64())!=Some(s.data.document.revision){return Err("RW_UV182_STALE_REVISION".into());}
    let source=uv::Source::parse(payload.get("source").ok_or("RW_UV182_SOURCE_MISSING")?)?;
    let (positions,indices)=uv::geometry_for(s,id)?;source.validate_geometry(&positions,&indices)?;
    Some(serde_json::to_value(source).map_err(|_|"RW_UV182_SOURCE_INVALID")?)
   }else if command.id=="object.uv_mikk_generate"{
    let payload=command.payload.as_ref().ok_or("RW_MIKK190_REVISION_REQUIRED")?;
    if payload.get("expectedRevision").and_then(|v|v.as_u64())!=Some(s.data.document.revision)||s.data.selected.as_deref()!=Some(id){return Err("RW_MIKK190_STALE_SELECTION_OR_REVISION".into());}
    Some(uv::regenerate_mikk(s,id)?)
   }else{None};
   let obj=s.data.document.objects.iter_mut().find(|o|o.id==id).ok_or("OBJECT_NOT_FOUND")?;
   if let Some(value)=value{obj.extensions.remove("rwUvQaFixture");obj.extensions.insert(uv::KEY.into(),value);s.data.document.revision+=1;}
   else if obj.extensions.remove(uv::KEY).is_some(){s.data.document.revision+=1;}
   uv::collect(s.objects())?;
  },
  "object.uv_qa_a"|"object.uv_qa_b"|"object.uv_qa_clear"=>{
   let id=command.target.as_deref().ok_or("MISSING_TARGET")?;
   let key="rwUvQaFixture";
   if command.id!="object.uv_qa_clear" {
    let obj=s.objects().iter().find(|o|o.id==id).ok_or("OBJECT_NOT_FOUND")?;
    if obj.extensions.contains_key(super::authored_uv::KEY){return Err("RW_UV182_CLEAR_AUTHORED_FIRST".into());}
    if obj.type_id!="rw.geometry.box"{return Err("RW_UV181_QA_BOX_REQUIRED".into());}
    let input=s.geometry_inputs().into_iter().find(|v|v.object_id==id).ok_or("RW_UV181_QA_GEOMETRY_MISSING")?;
    let mesh=rw_kernel::evaluation::build_primitive(&input)?;
    if mesh.faces.len()!=12||mesh.vertices.len()>36{return Err("RW_UV181_QA_SIMPLE_BOX_REQUIRED".into());}
    if !obj.extensions.contains_key(key)&&s.objects().iter().filter(|o|o.extensions.contains_key(key)).count()>=128{
     return Err("RW_UV181_QA_OBJECT_BUDGET".into());
    }
   }
   let obj=s.data.document.objects.iter_mut().find(|o|o.id==id).ok_or("OBJECT_NOT_FOUND")?;
   if command.id=="object.uv_qa_clear" {if obj.extensions.remove(key).is_some(){s.data.document.revision+=1;}}
   else {
    if obj.type_id!="rw.geometry.box" {return Err("RW_UV181_QA_BOX_REQUIRED".into());}
    let value=serde_json::json!(if command.id=="object.uv_qa_a"{"A"}else{"B"});
    if obj.extensions.get(key)!=Some(&value){obj.extensions.insert(key.into(),value);s.data.document.revision+=1;}
   }
  },
  "object.rename"=>{let id=command.target.as_deref().ok_or("MISSING_TARGET")?;let name=command.payload.as_ref().and_then(|v|v.get("name")).and_then(|v|v.as_str()).ok_or("MISSING_NAME")?;if name.trim().is_empty()||name.len()>120{return Err("INVALID_NAME".into())}s.data.document.objects.iter_mut().find(|o|o.id==id).ok_or("OBJECT_NOT_FOUND")?.name=name.into();s.data.document.revision+=1;},
  "object.set_position"|"object.set_rotation"|"object.set_scale"|"object.set_pivot"=>{let id=command.target.as_deref().ok_or("MISSING_TARGET")?;let key=command.id.strip_prefix("object.set_").unwrap();let v=read_xyz(&command.payload,key,key=="scale")?;let o=s.data.document.objects.iter_mut().find(|o|o.id==id).ok_or("OBJECT_NOT_FOUND")?;match key{"position"=>o.position=v,"rotation"=>o.rotation=v,"scale"=>o.scale=v,"pivot"=>{let delta=[v[0]-o.pivot[0],v[1]-o.pivot[1],v[2]-o.pivot[2]];let moved=rotated_scaled(delta,o.rotation,o.scale);for i in 0..3{o.position[i]+=moved[i]-delta[i];}o.pivot=v;},_=>unreachable!()};s.data.document.revision+=1;},
  "object.set_transform"=>{let id=command.target.as_deref().ok_or("MISSING_TARGET")?;let payload=&command.payload;let pos=read_xyz(payload,"position",false)?;let rot=read_xyz(payload,"rotation",false)?;let scale=read_xyz(payload,"scale",true)?;let o=s.data.document.objects.iter_mut().find(|o|o.id==id).ok_or("OBJECT_NOT_FOUND")?;o.position=pos;o.rotation=rot;o.scale=scale;s.data.document.revision+=1;},
  "object.set_parent"=>{let id=command.target.as_deref().ok_or("MISSING_TARGET")?.to_string();if !s.data.document.objects.iter().any(|o|o.id==id){return Err("OBJECT_NOT_FOUND".into())}let parent=command.payload.as_ref().and_then(|v|v.get("parent")).and_then(|v|v.as_str()).map(str::to_owned);if let Some(ref p)=parent{s.validate_parent(&id,p)?}let before_world=world_for(&s.data.document.objects,&id,s.data.document.objects.len()+1)?;
   let parent_world=if let Some(ref p)=parent{world_for(&s.data.document.objects,p,s.data.document.objects.len()+1)?}else{let mut identity=[0.;16];for i in 0..4{identity[i*4+i]=1.;}identity};
   let new_local=mul4(&inverse4(&parent_world)?,&before_world);
   let old_pivot=s.data.document.objects.iter().find(|o|o.id==id).unwrap().pivot;
   let (position,rotation,scale)=decompose_world_local(&new_local,old_pivot)?;
   let o=s.data.document.objects.iter_mut().find(|o|o.id==id).unwrap();o.parent=parent;o.position=position;o.rotation=rotation;o.scale=scale;s.data.document.revision+=1;},
  "object.toggle_visibility"=>{let id=command.target.as_deref().ok_or("MISSING_TARGET")?;let o=s.data.document.objects.iter_mut().find(|o|o.id==id).ok_or("OBJECT_NOT_FOUND")?;o.visible=!o.visible;s.data.document.revision+=1;},
  "document.new"=>{s.data=DocumentState::new().data;s.data.document.revision=before.document.revision+1;},
  _=>return Err(format!("UNKNOWN_COMMAND:{}",command.id))
 }Ok(())})();
 if let Err(error)=result{s.data=before;return Err(error)}
 if matches!(command.id.as_str(),"object.duplicate"|"object.duplicate_batch")&&s.objects().iter().filter(|o|o.extensions.contains_key("rwUvQaFixture")).count()>128{
  s.data=before;return Err("RW_UV181_QA_OBJECT_BUDGET".into());
 }
 if matches!(command.id.as_str(),"object.duplicate"|"object.duplicate_batch"){
  if let Err(error)=super::authored_uv::collect(s.objects()).and_then(|_|super::material_geometry::collect(s.objects())){s.data=before;return Err(error);}
 }
 if command.id!="object.select" && command.id!="selection.set" && s.data.document.revision!=before.document.revision {
  let eligible=matches!(command.id.as_str(),"object.transform_batch"|"object.set_position"|"object.set_rotation"|"object.set_scale"|"object.set_pivot"|"object.set_transform");
  s.record_transform_transition(before.document.revision,eligible);
  s.undo.push(before);if s.undo.len()>100{s.undo.remove(0);}s.redo.clear();}
 Ok(s.snap())
}
