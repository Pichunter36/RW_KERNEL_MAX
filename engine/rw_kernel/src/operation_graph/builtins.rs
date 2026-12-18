//! R3 module extracted from operation_graph.rs. Public data/serialisation contracts unchanged.
use super::*;
pub struct GeometryOperations;
impl OperationProvider for GeometryOperations {
    fn descriptor(&self)->OperationProviderDescriptor {
        let port=||PortDescriptor{id:"geometry".into(),type_id:GEOMETRY_DATA.into()};
        let op=|id:&str,label:&str,category:&str,inputs:Vec<PortDescriptor>,parameters:Vec<ParameterDescriptor>| OperationDescriptor{
            operation_id:id.into(),provider_id:BUILTIN_PROVIDER.into(),label:label.into(),category:category.into(),inputs,outputs:vec![port()],parameters,available:true,dynamic_inputs:vec![],optional_inputs:vec![],menu_path:vec![]};
        OperationProviderDescriptor{provider_id:BUILTIN_PROVIDER.into(),label:"Geometry Construction".into(),version:"0.3.2".into(),operations:vec![
            op(SOURCE,"Object Geometry","Source",vec![],vec![]),
            op(SCALE,"Dimension Scale","Modifier",vec![port()],vec![ParameterDescriptor{id:"factor".into(),label:"Factor".into(),kind:"number".into(),default_value:json!(1.0),min:Some(0.001),max:Some(1000.),value_type:Some("scalar".into())}]),

        ]}
    }
    fn execute(&self,id:&str,parameters:&Value,inputs:&PortValues,context:&Value)->Result<PortValues,String>{
        let source=match id {
            SOURCE=>context.get("geometry").cloned().ok_or("OBJECT_GEOMETRY_MISSING")?,
            SCALE=>inputs.get("geometry").ok_or("GRAPH_INPUT_UNCONNECTED")?.data.clone(),
            _=>return Err("OPERATION_UNSUPPORTED".into()),
        };
        let data=if id==SCALE{
            let factor=parameters.get("factor").and_then(Value::as_f64).ok_or("INVALID_SCALE_FACTOR")?;
            if !factor.is_finite()||!(0.001..=1000.).contains(&factor){return Err("INVALID_SCALE_FACTOR".into())}
            let dims:[f64;3]=serde_json::from_value(source.get("dimensions").ok_or("GEOMETRY_DIMENSIONS_MISSING")?.clone()).map_err(|_|"GEOMETRY_DIMENSIONS_INVALID")?;
            let scaled=dims.map(|v|v*factor);
            if scaled.iter().any(|v|!v.is_finite()||*v<=0.||*v>1e8){return Err("INVALID_RESULT_DIMENSIONS".into())}
            let mut updated=source;let map=updated.as_object_mut().ok_or("INVALID_GEOMETRY_SOURCE")?;
            map.insert("dimensions".into(),json!(scaled));
            if let Some(profile_value)=map.get("profile").filter(|v|!v.is_null()).cloned() {
                let points:Vec<[f64;2]>=serde_json::from_value(profile_value).map_err(|_|"INVALID_PROFILE")?;
                let scaled_points:Vec<[f64;2]>=points.iter().map(|p|[p[0]*factor,p[1]*factor]).collect();
                map.insert("profile".into(),json!(scaled_points));
            }
            updated
        }else{source};
        Ok(BTreeMap::from([("geometry".into(),TypedValue{type_id:GEOMETRY_DATA.into(),data})]))
    }
}

// R2: Preserve the historical native provider import path for callers.


/// Dedicated body module, independently disableable without changing the Output module.
pub struct BodyOperations;
impl OperationProvider for BodyOperations {
 fn descriptor(&self)->OperationProviderDescriptor{
  let port=|name:&str,ty:&str|PortDescriptor{id:name.into(),type_id:ty.into()};
  OperationProviderDescriptor{provider_id:BODY_PROVIDER.into(),label:"Body Operations".into(),version:"1.0.0".into(),operations:vec![
   OperationDescriptor{operation_id:MAKE_BODY.into(),provider_id:BODY_PROVIDER.into(),label:"Make Body".into(),category:"Assembly".into(),inputs:vec![port("geometry",GEOMETRY_DATA)],outputs:vec![port("body",BODY_DATA)],parameters:vec![],available:true,dynamic_inputs:vec![],optional_inputs:vec![],menu_path:vec![]},
   OperationDescriptor{operation_id:TRANSFORM_BODY.into(),provider_id:BODY_PROVIDER.into(),label:"Transform Body".into(),category:"Operations".into(),inputs:vec![port("body",BODY_DATA)],outputs:vec![port("body",BODY_DATA)],parameters:["x","y","z"].iter().map(|k|ParameterDescriptor{id:k.to_string(),label:format!("{} · mm",k.to_uppercase()),kind:"number".into(),default_value:json!(0.),min:Some(-1e8),max:Some(1e8),value_type:Some("length".into())}).collect(),available:true,dynamic_inputs:vec![],optional_inputs:vec![],menu_path:vec![]},
  ]}
 }
 fn execute(&self,id:&str,params:&Value,inputs:&PortValues,_:&Value)->Result<PortValues,String>{
  let mut body=if id==MAKE_BODY{
    let geometry:crate::provider_registry::GeometrySource=serde_json::from_value(inputs.get("geometry").ok_or("GRAPH_INPUT_UNCONNECTED")?.data.clone()).map_err(|_|"BODY_GEOMETRY_INVALID")?;
    crate::body_set::BodyRecord{body_uid:String::new(),name:"Body".into(),geometry,position:[0.;3],visible:true,material_bindings:vec![]}
  }else if id==TRANSFORM_BODY{
    serde_json::from_value::<crate::body_set::BodyRecord>(inputs.get("body").ok_or("GRAPH_INPUT_UNCONNECTED")?.data.clone()).map_err(|_|"BODY_DATA_INVALID")?
  }else{return Err("OPERATION_UNSUPPORTED".into())};
  if id==TRANSFORM_BODY {for (i,key) in ["x","y","z"].iter().enumerate(){let v=params.get(*key).and_then(Value::as_f64).ok_or("BODY_TRANSFORM_INVALID")?;
    if !v.is_finite()||v.abs()>1e8{return Err("BODY_TRANSFORM_INVALID".into())}body.position[i]+=v;}}
  Ok(BTreeMap::from([("body".into(),TypedValue{type_id:BODY_DATA.into(),data:serde_json::to_value(body).map_err(|_|"BODY_SERIALIZE_FAILED")?})]))
 }
}
/// Pure Geometry Output: collects bodies, never transforms or welds mesh.
pub struct OutputOperations;
impl OperationProvider for OutputOperations {
 fn descriptor(&self)->OperationProviderDescriptor{
  OperationProviderDescriptor{provider_id:OUTPUT_PROVIDER.into(),label:"Graph Outputs".into(),version:"1.0.0".into(),operations:vec![
   OperationDescriptor{operation_id:OUTPUT.into(),provider_id:OUTPUT_PROVIDER.into(),label:"Geometry Output".into(),category:"Outputs".into(),inputs:vec![],outputs:vec![PortDescriptor{id:"bodies".into(),type_id:BODY_SET_DATA.into()}],parameters:vec![],available:true,dynamic_inputs:vec![crate::node_contract::PortGroup{group_key:"bodies".into(),label:"Bodies".into(),accepted_types:vec![GEOMETRY_DATA.into(),BODY_DATA.into(),BODY_SET_DATA.into()],min_count:1,max_count:63}],optional_inputs:vec![],menu_path:vec![]}
  ]}
 }
 fn execute(&self,id:&str,_:&Value,inputs:&PortValues,_:&Value)->Result<PortValues,String>{
  if id!=OUTPUT{return Err("OPERATION_UNSUPPORTED".into())}
  let mut bodies=vec![];
  for (uid,value) in inputs {
    match value.type_id.as_str(){
      GEOMETRY_DATA=>{
        let geometry:crate::provider_registry::GeometrySource=serde_json::from_value(value.data.clone()).map_err(|_|"BODY_GEOMETRY_INVALID")?;
        bodies.push(crate::body_set::BodyRecord{body_uid:uid.clone(),name:uid.clone(),geometry,position:[0.;3],visible:true,material_bindings:vec![]});
      },
      BODY_DATA=>{
        let mut body:crate::body_set::BodyRecord=serde_json::from_value(value.data.clone()).map_err(|_|"BODY_DATA_INVALID")?;
        if body.body_uid.is_empty(){body.body_uid=uid.clone()}bodies.push(body);
      },
      BODY_SET_DATA=>{
        let set:crate::body_set::BodySet=serde_json::from_value(value.data.clone()).map_err(|_|"BODY_SET_INVALID")?;
        set.validate()?;for mut b in set.bodies{b.body_uid=format!("{uid}/{}",b.body_uid);bodies.push(b);}
      },
      _=>return Err("GRAPH_PORT_TYPE_MISMATCH".into()),
    }
  }
  let set=crate::body_set::BodySet::new(bodies)?;
  Ok(BTreeMap::from([("bodies".into(),TypedValue{type_id:BODY_SET_DATA.into(),data:serde_json::to_value(set).map_err(|_|"BODY_SET_SERIALIZE_FAILED")?})]))
 }
}

/// Graph Interface parameter node. The node owns only the UID reference; the document owns value.
pub struct ParameterOperations;
impl OperationProvider for ParameterOperations {
 fn descriptor(&self)->OperationProviderDescriptor{
  OperationProviderDescriptor{provider_id:PARAMETER_PROVIDER.into(),label:"Parameter Inputs".into(),version:"1.0.0".into(),operations:vec![
    OperationDescriptor{operation_id:PARAMETER_NODE.into(),provider_id:PARAMETER_PROVIDER.into(),label:"Parameter".into(),category:"Input".into(),inputs:vec![],optional_inputs:vec![],outputs:vec![PortDescriptor{id:"value".into(),type_id:PARAM_VALUE_TYPE.into()}],parameters:vec![ParameterDescriptor{id:"parameterUid".into(),label:"Graph Parameter".into(),kind:"parameter_ref".into(),default_value:json!(""),min:None,max:None,value_type:None}],available:true,dynamic_inputs:vec![],menu_path:vec!["Parameters".into()]}
  ]}
 }
 fn execute(&self,id:&str,params:&Value,_:&PortValues,context:&Value)->Result<PortValues,String>{
  if id!=PARAMETER_NODE{return Err("OPERATION_UNSUPPORTED".into())}
  let uid=params.get("parameterUid").and_then(Value::as_str).ok_or("PARAMETER_UID_REQUIRED")?;
  let binding=context.get("graphParameters").and_then(|x|x.get(uid)).ok_or("GRAPH_PARAMETER_REFERENCE_MISSING")?;
  Ok(BTreeMap::from([("value".into(),TypedValue{type_id:PARAM_VALUE_TYPE.into(),data:binding.clone()})]))
 }
}

/// Independent profile operator provider. Graph transport is typed: Profile -> GeometrySource.
pub struct ProfileOperations;
impl OperationProvider for ProfileOperations {
 fn descriptor(&self)->OperationProviderDescriptor{
  OperationProviderDescriptor{provider_id:PROFILE_PROVIDER.into(),label:"Profile Construction".into(),version:"0.3.4".into(),operations:vec![
    OperationDescriptor{operation_id:PROFILE2D_SOURCE.into(),provider_id:PROFILE_PROVIDER.into(),label:"Profile 2D".into(),category:"Source".into(),inputs:vec![],outputs:vec![PortDescriptor{id:"profile2d".into(),type_id:PROFILE2D_DATA.into()}],parameters:vec![ParameterDescriptor{id:"profile2d".into(),label:"Authoring Profile".into(),kind:"profile2d".into(),default_value:serde_json::to_value(crate::profile2d::default_literal_profile()).expect("profile model"),min:None,max:None,value_type:None}],available:true,dynamic_inputs:vec![crate::node_contract::PortGroup{group_key:"values".into(),label:"Parameter Inputs".into(),accepted_types:vec![PARAM_VALUE_TYPE.into()],min_count:0,max_count:63}],optional_inputs:vec![],menu_path:vec![]},
    OperationDescriptor{operation_id:PATH2D_SOURCE.into(),provider_id:PROFILE_PROVIDER.into(),label:"Path 2D".into(),category:"Source".into(),inputs:vec![],outputs:vec![PortDescriptor{id:"path2d".into(),type_id:PATH2D_DATA.into()}],parameters:vec![ParameterDescriptor{id:"path2d".into(),label:"Authoring Path".into(),kind:"path2d".into(),default_value:serde_json::to_value(crate::path2d::default_path2d()).expect("path model"),min:None,max:None,value_type:None}],available:true,dynamic_inputs:vec![crate::node_contract::PortGroup{group_key:"values".into(),label:"Parameter Inputs".into(),accepted_types:vec![PARAM_VALUE_TYPE.into()],min_count:0,max_count:63}],optional_inputs:vec![],menu_path:vec![]},
    OperationDescriptor{operation_id:PROFILE2D_TO_RZ.into(),provider_id:PROFILE_PROVIDER.into(),label:"Profile Plane → R/Z".into(),category:"Generator".into(),inputs:vec![PortDescriptor{id:"profile2d".into(),type_id:PROFILE2D_DATA.into()}],outputs:vec![PortDescriptor{id:"profile".into(),type_id:PROFILE_DATA.into()}],parameters:vec![],available:true,dynamic_inputs:vec![],optional_inputs:vec![],menu_path:vec!["Profile".into()]},
    OperationDescriptor{operation_id:SWEEP_2D.into(),provider_id:PROFILE_PROVIDER.into(),label:"Sweep 2D · Round".into(),category:"Generator".into(),
     inputs:vec![PortDescriptor{id:"profile2d".into(),type_id:PROFILE2D_DATA.into()},PortDescriptor{id:"path2d".into(),type_id:PATH2D_DATA.into()}],
     outputs:vec![PortDescriptor{id:"geometry".into(),type_id:GEOMETRY_DATA.into()}],
     parameters:vec![ParameterDescriptor{id:"segments".into(),label:"Radial Segments".into(),kind:"number".into(),default_value:json!(32),min:Some(8.),max:Some(128.),value_type:Some("integer".into())}],
     available:true,dynamic_inputs:vec![],optional_inputs:vec![],menu_path:vec!["Profile".into()]},
    OperationDescriptor{operation_id:EXTRUDE.into(),provider_id:PROFILE_PROVIDER.into(),label:"Extrude".into(),category:"Generator".into(),inputs:vec![PortDescriptor{id:"profile2d".into(),type_id:PROFILE2D_DATA.into()}],outputs:vec![PortDescriptor{id:"geometry".into(),type_id:GEOMETRY_DATA.into()}],parameters:vec![ParameterDescriptor{id:"depth".into(),label:"Depth · mm".into(),kind:"number".into(),default_value:json!(12.0),min:Some(0.001),max:Some(1e8),value_type:Some("length".into())}],available:true,dynamic_inputs:vec![],optional_inputs:vec![],menu_path:vec!["Profile".into()]},
    OperationDescriptor{operation_id:REVOLVE.into(),provider_id:PROFILE_PROVIDER.into(),label:"Revolve 360°".into(),category:"Generator".into(),inputs:vec![PortDescriptor{id:"profile".into(),type_id:PROFILE_DATA.into()}],outputs:vec![PortDescriptor{id:"geometry".into(),type_id:GEOMETRY_DATA.into()}],parameters:vec![ParameterDescriptor{id:"segments".into(),label:"Radial Segments".into(),kind:"number".into(),default_value:json!(48),min:Some(3.),max:Some(512.),value_type:Some("integer".into())}],available:true,dynamic_inputs:vec![],optional_inputs:vec![],menu_path:vec![]},
  ]}
 }
 fn execute(&self,id:&str,params:&Value,inputs:&PortValues,context:&Value)->Result<PortValues,String>{
  match id {
   PATH2D_SOURCE=>{
    let authored:crate::path2d::Path2D=serde_json::from_value(params.get("path2d").ok_or("PATH2D_MISSING")?.clone()).map_err(|_|"PATH2D_INVALID")?;
    let mut env=BTreeMap::new();
    for (port,value) in inputs {env.insert(port.clone(),crate::expression::Quantity::from_envelope(&value.data)?);}
    let resolved=crate::path2d::resolve(&authored,&env)?;
    Ok(BTreeMap::from([("path2d".into(),TypedValue{type_id:PATH2D_DATA.into(),data:serde_json::to_value(resolved).map_err(|_|"PATH2D_SERIALIZE")?})]))
   },
   PROFILE2D_SOURCE=>{
    let authored:crate::profile2d::Profile2D=serde_json::from_value(params.get("profile2d").ok_or("PROFILE2D_MISSING")?.clone()).map_err(|_|"PROFILE2D_INVALID")?;
    let mut env=BTreeMap::new();
    for (port,value) in inputs {env.insert(port.clone(),crate::expression::Quantity::from_envelope(&value.data)?);}
    let resolved=crate::profile2d::resolve(&authored,&env)?;
    Ok(BTreeMap::from([("profile2d".into(),TypedValue{type_id:PROFILE2D_DATA.into(),data:serde_json::to_value(resolved).map_err(|_|"PROFILE2D_SERIALIZE")?})]))
   },
   SWEEP_2D=>{
    let profile:crate::profile2d::ResolvedProfile2D=serde_json::from_value(inputs.get("profile2d").ok_or("GRAPH_INPUT_UNCONNECTED")?.data.clone()).map_err(|_|"SWEEP_SECTION_INVALID")?;
    let path:crate::path2d::ResolvedPath2D=serde_json::from_value(inputs.get("path2d").ok_or("GRAPH_INPUT_UNCONNECTED")?.data.clone()).map_err(|_|"SWEEP_PATH_INVALID")?;
    let radius=crate::sweep2d::circle_radius(&profile)?;
    let segments=params.get("segments").and_then(Value::as_f64).ok_or("SWEEP_RADIAL_SEGMENTS_INVALID")?;
    if !segments.is_finite()||segments.fract()!=0.0||!(8.0..=128.0).contains(&segments){return Err("SWEEP_RADIAL_SEGMENTS_INVALID".into())}
    let spec=crate::sweep2d::Sweep2DGeometry{path_points:path.points.iter().map(|p|[p.u,p.v]).collect(),radius_mm:radius,radial_segments:segments as u32,closed:path.closed};
    let dimensions=spec.dimensions()?;
    // Block malformed / open-mesh results BEFORE the output reaches the scene.
    crate::sweep2d::sweep_round(&spec)?;
    let geom=json!({"kind":"sweep2d","dimensions":dimensions,"sweep":spec,
     "assetId":context.get("geometry").and_then(|g|g.get("assetId")).cloned().unwrap_or(Value::Null)});
    Ok(BTreeMap::from([("geometry".into(),TypedValue{type_id:GEOMETRY_DATA.into(),data:geom})]))
   },
   EXTRUDE=>{
    let resolved:crate::profile2d::ResolvedProfile2D=serde_json::from_value(inputs.get("profile2d").ok_or("GRAPH_INPUT_UNCONNECTED")?.data.clone()).map_err(|_|"EXTRUDE_PROFILE_INVALID")?;
    let depth=params.get("depth").and_then(Value::as_f64).ok_or("EXTRUDE_DEPTH_INVALID")?;
    if !depth.is_finite()||!(0.001..=1e8).contains(&depth){return Err("EXTRUDE_DEPTH_INVALID".into())}
    let mut min=[f64::INFINITY;2];let mut max=[f64::NEG_INFINITY;2];
    if resolved.regions.is_empty(){return Err("EXTRUDE_REGION_COUNT_INVALID".into())}
    for r in &resolved.regions{for p in r.outer_loop.points.iter().chain(r.holes.iter().flat_map(|h|h.points.iter())){
       min[0]=min[0].min(p.u);min[1]=min[1].min(p.v);max[0]=max[0].max(p.u);max[1]=max[1].max(p.v);
    }}
    let dimensions=[max[0]-min[0],max[1]-min[1],depth];
    if dimensions.iter().any(|v|!v.is_finite()||*v<=0.0||*v>1e8){return Err("EXTRUDE_BOUNDS_INVALID".into())}
    // Fail early: a supposedly valid region must produce closed caps and walls.
    crate::extrude2d::extrude_regions(&resolved.regions,depth)?;
    let geom=json!({"kind":"extrude","dimensions":dimensions,"regions":resolved.regions,"assetId":context.get("geometry").and_then(|g|g.get("assetId")).cloned().unwrap_or(Value::Null)});
    Ok(BTreeMap::from([("geometry".into(),TypedValue{type_id:GEOMETRY_DATA.into(),data:geom})]))
   },
   PROFILE2D_TO_RZ=>{
    let profile:crate::profile2d::ResolvedProfile2D=serde_json::from_value(inputs.get("profile2d").ok_or("GRAPH_INPUT_UNCONNECTED")?.data.clone()).map_err(|_|"PROFILE2D_INVALID")?;
    if profile.regions.len()!=1{return Err("REVOLVE_PROFILE_MULTIREGION_UNSUPPORTED".into())}
    let region=&profile.regions[0];
    if !region.holes.is_empty(){return Err("REVOLVE_PROFILE_HOLES_UNSUPPORTED".into())}
    // Fail explicitly rather than silently flattening authored Fillet/Bevel/Round
    // to sharp corners before the treatment evaluator is introduced in S3.9C.5.
    if region.outer_loop.points.iter().any(|p|p.treatment.kind!="corner"){
        return Err("PROFILE2D_TREATMENT_EVALUATION_NOT_READY".into())
    }
    let points=region.outer_loop.points.iter().map(|p|[p.u,p.v]).collect::<Vec<_>>();
    crate::profile::validate_profile(&points,32)?;
    Ok(BTreeMap::from([("profile".into(),TypedValue{type_id:PROFILE_DATA.into(),data:json!(points)})]))
   },
   REVOLVE=>{
    let points:Vec<[f64;2]>=serde_json::from_value(inputs.get("profile").ok_or("GRAPH_INPUT_UNCONNECTED")?.data.clone()).map_err(|_|"INVALID_PROFILE")?;
    let segments=params.get("segments").and_then(Value::as_f64).ok_or("INVALID_SEGMENTS")?;
    if !segments.is_finite()||segments.fract()!=0.||!(3.0..=512.0).contains(&segments){return Err("INVALID_SEGMENTS".into())}
    let segments=segments as u32;crate::profile::validate_profile(&points,segments)?;
    let dimensions=crate::profile::profile_bounds(&points)?;
    let asset_id=context.get("geometry").and_then(|g|g.get("assetId")).cloned().unwrap_or(Value::Null);
    let geom=json!({"kind":"revolve","dimensions":dimensions,"profile":points,"segments":segments,"asset_id":asset_id});
    Ok(BTreeMap::from([("geometry".into(),TypedValue{type_id:GEOMETRY_DATA.into(),data:geom})]))
   },
   _=>Err("OPERATION_UNSUPPORTED".into()),
  }
 }
}

