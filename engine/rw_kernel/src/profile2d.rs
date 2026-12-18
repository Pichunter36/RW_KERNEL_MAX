//! RW_KERNEL Profile2D authoring data (S3.9C.1).
//! Owns semantic point identity and geometric validation; independent of any viewport,
//! Construction UI, Revolve, SVG importer or Workpiece implementation.
use crate::expression::{self, Dimension, Quantity};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const CONTRACT: &str = "RW_KERNEL_PROFILE2D_2.0";
pub const P6_CONTRACT: &str = "RW_KERNEL_PROFILE2D_2.1";
const MAX_POINTS: usize = 256;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VertexTreatment {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub radius_mm: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub setback_mm: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub softness: Option<f64>,
}
impl Default for VertexTreatment {
    fn default() -> Self { Self {kind:"corner".into(), radius_mm:None, setback_mm:None, softness:None} }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProfilePoint {
    pub point_uid: String,
    pub u: Value,
    pub v: Value,
    #[serde(default)] pub treatment: VertexTreatment,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all="camelCase", deny_unknown_fields)]
pub struct MirrorRule {pub rule_uid:String,pub axis:String,pub coordinate:Value,pub enabled:bool}
fn validate_mirror(rule:&MirrorRule,uids:&mut BTreeSet<String>)->Result<(),String>{
    if rule.rule_uid.trim().is_empty()||!matches!(rule.axis.as_str(),"U"|"V") {return Err("PROFILE2D_MIRROR_RULE_INVALID".into())}
    if !uids.insert(rule.rule_uid.clone()){return Err("PROFILE2D_DUPLICATE_UID".into())}
    if let Some(n)=rule.coordinate.as_f64(){if !n.is_finite(){return Err("PROFILE2D_MIRROR_COORDINATE_INVALID".into())}}
    else{crate::expression::validate_ast(&rule.coordinate)?;}
    Ok(())
}
fn mirror_axis_value(rule:&MirrorRule,inputs:&BTreeMap<String,Quantity>)->Result<f64,String>{
    let q=if let Some(n)=rule.coordinate.as_f64(){Quantity::length(n)?}else{expression::evaluate(&rule.coordinate,inputs)?};
    if q.dimension!=Dimension::Length||!q.value.is_finite()||q.value.abs()>1e9{return Err("PROFILE2D_MIRROR_DIMENSION".into())}
    Ok(q.value)
}
fn mirror_resolved(lp:&ResolvedLoop,rule:&MirrorRule,inputs:&BTreeMap<String,Quantity>)->Result<ResolvedLoop,String>{
    let coordinate=mirror_axis_value(rule,inputs)?;let suffix=format!("__mirror__{}",rule.rule_uid);
    let points=lp.points.iter().rev().map(|p|{let mut result=p.clone();result.point_uid.push_str(&suffix);
        if rule.axis=="U"{result.u=2.0*coordinate-result.u;}else{result.v=2.0*coordinate-result.v;}result
    }).collect();Ok(ResolvedLoop{loop_uid:format!("{}{}",lp.loop_uid,suffix),points})
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct RepeatRule {
    pub rule_uid:String,pub kind:String,pub enabled:bool,pub count:Value,
    #[serde(default,skip_serializing_if="Option::is_none")] pub axis:Option<String>,
    #[serde(default,skip_serializing_if="Option::is_none")] pub spacing:Option<Value>,
    #[serde(default,skip_serializing_if="Option::is_none")] pub step_angle:Option<Value>,
    #[serde(default,skip_serializing_if="Option::is_none")] pub center_u:Option<Value>,
    #[serde(default,skip_serializing_if="Option::is_none")] pub center_v:Option<Value>,
}
fn validate_repeat(rule:&RepeatRule,uids:&mut BTreeSet<String>)->Result<(),String>{
    if rule.rule_uid.trim().is_empty()||!matches!(rule.kind.as_str(),"linear"|"radial") {return Err("PROFILE2D_REPEAT_RULE_INVALID".into())}
    if !uids.insert(rule.rule_uid.clone()){return Err("PROFILE2D_DUPLICATE_UID".into())}
    let mut fields=vec![&rule.count];
    if rule.kind=="linear" {
        if !matches!(rule.axis.as_deref(),Some("U"|"V"))||rule.spacing.is_none()||rule.step_angle.is_some()||rule.center_u.is_some()||rule.center_v.is_some(){return Err("PROFILE2D_REPEAT_FIELD_INVALID".into())}
        fields.push(rule.spacing.as_ref().unwrap());
    }else{
        if rule.axis.is_some()||rule.spacing.is_some()||rule.step_angle.is_none()||rule.center_u.is_none()||rule.center_v.is_none(){return Err("PROFILE2D_REPEAT_FIELD_INVALID".into())}
        fields.extend([rule.step_angle.as_ref().unwrap(),rule.center_u.as_ref().unwrap(),rule.center_v.as_ref().unwrap()]);
    }
    for field in fields{if let Some(n)=field.as_f64(){if !n.is_finite(){return Err("PROFILE2D_REPEAT_FIELD_INVALID".into())}}
        else {expression::validate_ast(field)?;}}
    Ok(())
}
fn repeat_quantity(value:&Value,dim:Dimension,inputs:&BTreeMap<String,Quantity>)->Result<f64,String>{
    let q=if let Some(n)=value.as_f64(){Quantity::new(n,dim)?}else{expression::evaluate(value,inputs)?};
    if q.dimension!=dim||!q.value.is_finite()||q.value.abs()>1e9 {return Err("PROFILE2D_REPEAT_DIMENSION".into())}
    Ok(q.value)
}
fn repeat_count(rule:&RepeatRule,inputs:&BTreeMap<String,Quantity>)->Result<usize,String>{
    let raw=repeat_quantity(&rule.count,Dimension::Scalar,inputs)?;
    // Match JS Math.floor(raw + 0.5) for bound expressions; do not rewrite AST.
    let n=if rule.count.is_number(){raw}else{(raw+0.5).floor()};
    if n.fract()!=0.0||!(1.0..=64.0).contains(&n){return Err("PROFILE2D_REPEAT_COUNT_RANGE".into())}
    Ok(n as usize)
}
fn repeat_resolved(lp:&ResolvedLoop,rule:&RepeatRule,inputs:&BTreeMap<String,Quantity>,index:usize)->Result<ResolvedLoop,String>{
    let count=repeat_count(rule,inputs)?;
    if index<1||index>=count{return Err("PROFILE2D_REPEAT_INDEX_INVALID".into())}
    let mut points=lp.points.clone();let suffix=format!("__repeat__{}_{}",rule.rule_uid,index);
    if rule.kind=="linear" {
        let step=repeat_quantity(rule.spacing.as_ref().ok_or("PROFILE2D_REPEAT_FIELD_INVALID")?,Dimension::Length,inputs)?;
        if step.abs()<1e-8{return Err("PROFILE2D_REPEAT_ZERO_STEP".into())}
        for p in &mut points {if rule.axis.as_deref()==Some("U"){p.u+=index as f64*step;}else{p.v+=index as f64*step;}}
    }else{
        let step=repeat_quantity(rule.step_angle.as_ref().ok_or("PROFILE2D_REPEAT_FIELD_INVALID")?,Dimension::Angle,inputs)?;
        if step.abs()<1e-8{return Err("PROFILE2D_REPEAT_ZERO_STEP".into())}
        if step.abs()*count as f64>360.0+1e-8{return Err("PROFILE2D_REPEAT_ANGLE_SPAN".into())}
        let center_u=repeat_quantity(rule.center_u.as_ref().ok_or("PROFILE2D_REPEAT_FIELD_INVALID")?,Dimension::Length,inputs)?;
        let center_v=repeat_quantity(rule.center_v.as_ref().ok_or("PROFILE2D_REPEAT_FIELD_INVALID")?,Dimension::Length,inputs)?;
        let angle=(index as f64*step).to_radians();let (s,c)=angle.sin_cos();
        for p in &mut points {let du=p.u-center_u;let dv=p.v-center_v;
            p.u=center_u+c*du-s*dv;p.v=center_v+s*du+c*dv;}
    }
    for p in &mut points {if !p.u.is_finite()||!p.v.is_finite()||p.u.abs()>1e9||p.v.abs()>1e9{return Err("PROFILE2D_REPEAT_COORDINATE_LIMIT".into())}
        p.point_uid.push_str(&suffix);}
    Ok(ResolvedLoop{loop_uid:format!("{}{}",lp.loop_uid,suffix),points})
}
fn profile_enabled_default()->bool{true}
fn profile_enabled_true(v:&bool)->bool{*v}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all="camelCase", deny_unknown_fields)]
pub struct CornerTreatment {
    pub kind:String,
    #[serde(default,skip_serializing_if="Option::is_none")] pub radius_mm:Option<Value>,
    #[serde(default,skip_serializing_if="Option::is_none")] pub distance_mm:Option<Value>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct ProfileLoop {
    // Omitted/true is enabled. Explicit false temporarily excludes all derived instances.
    #[serde(default="profile_enabled_default",skip_serializing_if="profile_enabled_true")] pub enabled:bool,
    pub element_uid: String,
    pub operation: String,
    pub loop_uid: String,
    #[serde(default,skip_serializing_if="Option::is_none")] pub corner_treatment:Option<CornerTreatment>,
    #[serde(default)] pub points: Vec<ProfilePoint>,
    #[serde(default, skip_serializing_if="Option::is_none")] pub shape: Option<SemanticShape2D>,
    #[serde(default, skip_serializing_if="Option::is_none")] pub mirror: Option<MirrorRule>,
    #[serde(default, skip_serializing_if="Option::is_none")] pub repeat: Option<RepeatRule>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all="camelCase", deny_unknown_fields)]
pub struct SemanticShape2D {
    pub shape_uid:String, pub kind:String,
    #[serde(default, skip_serializing_if="Option::is_none")] pub center_u: Option<Value>,
    #[serde(default, skip_serializing_if="Option::is_none")] pub center_v: Option<Value>,
    #[serde(default, skip_serializing_if="Option::is_none")] pub radius: Option<Value>,
    #[serde(default, skip_serializing_if="Option::is_none")] pub radius_u: Option<Value>,
    #[serde(default, skip_serializing_if="Option::is_none")] pub radius_v: Option<Value>,
    #[serde(default, skip_serializing_if="Option::is_none")] pub width: Option<Value>,
    #[serde(default, skip_serializing_if="Option::is_none")] pub height: Option<Value>,
    #[serde(default, skip_serializing_if="Option::is_none")] pub sides: Option<Value>,
    #[serde(default, skip_serializing_if="Option::is_none")] pub size: Option<Value>,
    #[serde(default, skip_serializing_if="Option::is_none")] pub rotation: Option<Value>,
    #[serde(default, skip_serializing_if="Option::is_none")] pub size_mode: Option<String>,
}
pub(crate) fn shape_fields(shape:&SemanticShape2D)->Result<Vec<(&'static str,&Value)>,String>{
    let names:&'static [&'static str]=match shape.kind.as_str(){"circle"=>&["centerU","centerV","radius"],"ellipse"=>&["centerU","centerV","radiusU","radiusV"],"rectangle"=>&["centerU","centerV","width","height"],"regularPolygon"=>&["centerU","centerV","sides","size","rotation"],_=>return Err("PROFILE2D_SHAPE_KIND".into())};
    let get=|key:&str|->Option<&Value>{match key{"centerU"=>shape.center_u.as_ref(),"centerV"=>shape.center_v.as_ref(),"radius"=>shape.radius.as_ref(),"radiusU"=>shape.radius_u.as_ref(),"radiusV"=>shape.radius_v.as_ref(),"width"=>shape.width.as_ref(),"height"=>shape.height.as_ref(),"sides"=>shape.sides.as_ref(),"size"=>shape.size.as_ref(),"rotation"=>shape.rotation.as_ref(),_=>None}};
    let mut fields=Vec::new();for key in names {fields.push((*key,get(key).ok_or("PROFILE2D_SHAPE_EXPRESSION_INVALID")?));}
    for (key,value) in [("centerU",&shape.center_u),("centerV",&shape.center_v),("radius",&shape.radius),("radiusU",&shape.radius_u),("radiusV",&shape.radius_v),("width",&shape.width),("height",&shape.height),("sides",&shape.sides),("size",&shape.size),("rotation",&shape.rotation)] {if !names.contains(&key)&&value.is_some(){return Err("PROFILE2D_SHAPE_FIELD_UNKNOWN".into())}}
    if shape.kind=="regularPolygon" {
        if !matches!(shape.size_mode.as_deref(),Some("circumradius"|"inradius"|"edge"|"acrossFlats")) {return Err("PROFILE2D_REGULAR_SIZE_MODE".into())}
    }else if shape.size_mode.is_some(){return Err("PROFILE2D_SHAPE_FIELD_UNKNOWN".into())}
    Ok(fields)
}
pub(crate) fn resolve_shape(shape:&SemanticShape2D,inputs:&BTreeMap<String,Quantity>)->Result<Vec<ResolvedPoint>,String>{
    let props=shape_fields(shape)?;let mut values=BTreeMap::new();
    for (key,value) in props {
        let q=if let Some(n)=value.as_f64(){Quantity::new(n,match key{"sides"=>Dimension::Scalar,"rotation"=>Dimension::Angle,_=>Dimension::Length})?}else{expression::evaluate(value,inputs)?};
        let dim=match key{"sides"=>Dimension::Scalar,"rotation"=>Dimension::Angle,_=>Dimension::Length};
        if q.dimension!=dim||!q.value.is_finite()||q.value.abs()>1e9{return Err("PROFILE2D_SHAPE_DIMENSION".into())}
        let value=if key=="sides"&&!value.is_number(){(q.value+0.5).floor()}else{q.value};
        values.insert(key,value);
    }
    let get=|key:&str|->f64{*values.get(key).unwrap_or(&0.)};
    for key in ["radius","radiusU","radiusV","width","height"] {if values.get(key).is_some_and(|v|*v<=0.001){return Err("PROFILE2D_SHAPE_SIZE".into())}}
    let u=get("centerU");let v=get("centerV");let mut points=Vec::new();
    if shape.kind=="regularPolygon" {
        let n=get("sides");
        if n.fract()!=0.0||!(3.0..=64.0).contains(&n){return Err("PROFILE2D_REGULAR_SIDES_RANGE".into())}
        let n=n as usize;let a=std::f64::consts::PI/n as f64;
        let r=match shape.size_mode.as_deref(){Some("circumradius")=>get("size"),Some("inradius")=>get("size")/a.cos(),Some("edge")=>get("size")/(2.0*a.sin()),Some("acrossFlats") if n%2==0=>get("size")/(2.0*a.cos()),Some("acrossFlats")=>return Err("PROFILE2D_REGULAR_ACROSS_FLATS_EVEN_ONLY".into()),_=>return Err("PROFILE2D_REGULAR_SIZE_MODE".into())};
        if get("size")<=0.001||!r.is_finite()||r<=0.001||r>1e9{return Err("PROFILE2D_SHAPE_SIZE".into())}
        for i in 0..n {let theta=(get("rotation")+i as f64*360.0/n as f64).to_radians();
            points.push(ResolvedPoint{point_uid:format!("{}_sample_{}",shape.shape_uid,i),u:u+r*theta.cos(),v:v+r*theta.sin(),treatment:Default::default()});
        }
    }else if shape.kind=="rectangle" {for (i,(du,dv)) in [(-0.5,-0.5),(0.5,-0.5),(0.5,0.5),(-0.5,0.5)].iter().enumerate(){
        points.push(ResolvedPoint{point_uid:format!("{}_sample_{}",shape.shape_uid,i),u:u+du*get("width"),v:v+dv*get("height"),treatment:Default::default()});
    }}else{let ru=if shape.kind=="circle"{get("radius")}else{get("radiusU")};let rv=if shape.kind=="circle"{get("radius")}else{get("radiusV")};
        let radius=ru.max(rv);let step=2.0*(1.0-0.05/radius).clamp(-1.0,1.0).acos();
        let count=((2.0*std::f64::consts::PI/step).ceil() as usize).clamp(16,256);
        for i in 0..count{let angle=i as f64*2.0*std::f64::consts::PI/count as f64;
            points.push(ResolvedPoint{point_uid:format!("{}_sample_{}",shape.shape_uid,i),u:u+ru*angle.cos(),v:v+rv*angle.sin(),treatment:Default::default()});
        }
    }Ok(points)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct Profile2D {
    pub contract: String,
    pub profile_uid: String,
    pub units: String,
    pub coordinate_frame: String,
    pub elements: Vec<ProfileLoop>,
 #[serde(default,skip_serializing_if="Vec::is_empty")] pub junction_treatments: Vec<crate::profile2d_junctions::JunctionRule>,
    #[serde(default, skip_serializing_if="Option::is_none")] pub mirror: Option<MirrorRule>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedLoop {pub loop_uid:String,pub points:Vec<ResolvedPoint>}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedPoint {pub point_uid:String,pub u:f64,pub v:f64,pub treatment:VertexTreatment}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedRegion2D {pub outer_loop:ResolvedLoop,pub holes:Vec<ResolvedLoop>}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedProfile2D {pub profile_uid:String,pub regions:Vec<ResolvedRegion2D>}

/// The 2D-Preconstruction panel is an ordinary Profile2D with two semantic shapes.
/// Width, Height and Hole Diameter bind through stable Profile2D dynamic port UIDs.
pub fn default_panel_profile()->Profile2D {
 serde_json::from_value(json!({
  "contract":CONTRACT,"profileUid":"panel_profile_0001","units":"mm","coordinateFrame":"LOCAL_UV",
  "elements":[
   {"elementUid":"panel_add_0001","operation":"ADD","loopUid":"panel_rectangle_0001","points":[],
    "shape":{"shapeUid":"panel_shape_rectangle_0001","kind":"rectangle","centerU":0,"centerV":0,
     "width":{"input":"port_0002"},"height":{"input":"port_0003"}}},
   {"elementUid":"panel_subtract_0001","operation":"SUBTRACT","loopUid":"panel_hole_0001","points":[],
    "shape":{"shapeUid":"panel_shape_circle_0001","kind":"circle","centerU":24,"centerV":0,
     "radius":{"op":"div","args":[{"input":"port_0004"},{"const":2}]}}}
  ]
 })).expect("canonical test panel profile")
}
/// Provider payload fallback only; graph authoring uses default_panel_profile() with inputs.
pub fn default_panel_literal_profile()->Profile2D {
 let mut profile=default_panel_profile();
 for element in &mut profile.elements {if let Some(ref mut s)=element.shape{
  match s.kind.as_str(){"rectangle"=>{s.width=Some(json!(120));s.height=Some(json!(80));},
     "circle"=>{s.radius=Some(json!(14));},_=>{}}
 }}profile
}
pub fn default_literal_profile()->Profile2D {
    let mut p=default_pipe_profile();
    for (point,(u,v)) in p.elements[0].points.iter_mut().zip([(12.,-30.),(12.,30.),(8.,30.),(8.,-30.)]){
        point.u=json!(u);point.v=json!(v);
    }
    p
}

pub fn default_pipe_profile()->Profile2D {
    let half=|port:&str,sign:bool| {
        let positive=json!({"op":"div","args":[{"input":port},{"const":2.0}]});
        if sign {positive} else {json!({"op":"neg","args":[positive]})}
    };
    Profile2D {contract:CONTRACT.into(),profile_uid:"profile_0001".into(),units:"mm".into(),coordinate_frame:"LOCAL_UV".into(),mirror:None,junction_treatments:vec![],elements:vec![ProfileLoop{enabled:true,corner_treatment:None,
        element_uid:"element_outer_0001".into(),operation:"ADD".into(),loop_uid:"outer_0001".into(),shape:None,mirror:None,repeat:None,points:vec![
            ProfilePoint{point_uid:"point_0001".into(),u:half("port_0002",true),v:half("port_0004",false),treatment:Default::default()},
            ProfilePoint{point_uid:"point_0002".into(),u:half("port_0002",true),v:half("port_0004",true),treatment:Default::default()},
            ProfilePoint{point_uid:"point_0003".into(),u:half("port_0003",true),v:half("port_0004",true),treatment:Default::default()},
            ProfilePoint{point_uid:"point_0004".into(),u:half("port_0003",true),v:half("port_0004",false),treatment:Default::default()},
        ]}]}
}
/// Rebind a copied Profile2D's local input AST references to freshly allocated
/// dynamic port UIDs. The authored Point/Loop/Profile UIDs and numerical data stay intact.
/// Reject incomplete clipboard mappings rather than persisting dangling references.
pub fn remap_input_ports(profile:&mut Profile2D, ports:&BTreeMap<String,String>)->Result<(),String>{
    fn rewrite(v:&mut Value,ports:&BTreeMap<String,String>)->Result<(),String>{
        if let Some(map)=v.as_object_mut(){
            if let Some(input)=map.get_mut("input"){
                let old=input.as_str().ok_or("GRAPH_CLIPBOARD_PROFILE_PORT_INVALID")?;
                let next=ports.get(old).ok_or("GRAPH_CLIPBOARD_PROFILE_PORT_MISSING")?;
                *input=Value::String(next.clone());
            }
            if let Some(args)=map.get_mut("args"){
                for item in args.as_array_mut().ok_or("GRAPH_CLIPBOARD_PROFILE_AST_INVALID")? {rewrite(item,ports)?;}
            }
        }
        Ok(())
    }
    if let Some(rule)=profile.mirror.as_mut(){rewrite(&mut rule.coordinate,ports)?;}
    for rule in &mut profile.junction_treatments{if let Some(v)=rule.radius_mm.as_mut(){rewrite(v,ports)?;}if let Some(v)=rule.setback_mm.as_mut(){rewrite(v,ports)?;}}
    for lp in profile.elements.iter_mut(){
        if let Some(rule)=lp.mirror.as_mut(){rewrite(&mut rule.coordinate,ports)?;}
        if let Some(rule)=lp.repeat.as_mut(){rewrite(&mut rule.count,ports)?;
            for value in [&mut rule.spacing,&mut rule.step_angle,&mut rule.center_u,&mut rule.center_v].into_iter().flatten(){rewrite(value,ports)?;}}
        if let Some(corner)=lp.corner_treatment.as_mut(){if let Some(v)=corner.radius_mm.as_mut(){rewrite(v,ports)?;}if let Some(v)=corner.distance_mm.as_mut(){rewrite(v,ports)?;}}
        for point in &mut lp.points {rewrite(&mut point.u,ports)?;rewrite(&mut point.v,ports)?;if let Some(v)=point.treatment.radius_mm.as_mut(){rewrite(v,ports)?;}if let Some(v)=point.treatment.setback_mm.as_mut(){rewrite(v,ports)?;}}
        if let Some(shape)=lp.shape.as_mut(){for value in [&mut shape.center_u,&mut shape.center_v,&mut shape.radius,&mut shape.radius_u,&mut shape.radius_v,&mut shape.width,&mut shape.height,&mut shape.sides,&mut shape.size,&mut shape.rotation].into_iter().flatten(){rewrite(value,ports)?;}}
    }
    Ok(())
}

pub fn is_valid_treatment_size(v:&Value)->bool{
 if let Some(n)=v.as_f64(){n.is_finite()&&n>0.0&&n<=1e9}else{crate::expression::validate_ast(v).is_ok()}
}
pub fn treatment_length(v:&Value,inputs:&BTreeMap<String,Quantity>)->Result<f64,String>{
 let q=if let Some(n)=v.as_f64(){Quantity::length(n)?}else{expression::evaluate(v,inputs)?};
 if q.dimension!=Dimension::Length||!q.value.is_finite()||q.value<=0.0||q.value>1e9{return Err("PROFILE2D_POINT_SIZE_DIMENSION".into())}Ok(q.value)
}
fn validate_treatment(t:&VertexTreatment)->Result<(),String>{
    match t.kind.as_str(){
        "corner"|"sharp"|"smooth"=>{
            if t.radius_mm.is_some()||t.setback_mm.is_some()||t.softness.is_some(){return Err("PROFILE2D_TREATMENT_FIELD_INVALID".into())}
        },
        "fillet"=>{
            if !t.radius_mm.as_ref().is_some_and(|v|is_valid_treatment_size(v)){return Err("PROFILE2D_FILLET_RADIUS_REQUIRED".into())}
            if t.setback_mm.is_some()||t.softness.is_some(){return Err("PROFILE2D_TREATMENT_FIELD_INVALID".into())}
        },
        "bevel"|"chamfer"=>{
            if !t.setback_mm.as_ref().is_some_and(|v|is_valid_treatment_size(v)){return Err("PROFILE2D_BEVEL_SETBACK_REQUIRED".into())}
            if t.radius_mm.is_some()||t.softness.is_some(){return Err("PROFILE2D_TREATMENT_FIELD_INVALID".into())}
        },
        "round"=>if !t.softness.is_some_and(|v|v.is_finite()&&(0.0..=1.0).contains(&v))||!t.setback_mm.as_ref().is_some_and(|v|is_valid_treatment_size(v)){return Err("PROFILE2D_ROUND_PARAMS_REQUIRED".into())},
        _=>return Err("PROFILE2D_TREATMENT_UNKNOWN".into()),
    }
    Ok(())
}
pub fn validate_definition(profile:&Profile2D)->Result<(),String>{
    if !matches!(profile.contract.as_str(),CONTRACT|P6_CONTRACT)||!profile.junction_treatments.is_empty()&&profile.contract!=P6_CONTRACT {return Err("PROFILE2D_CONTRACT_UNSUPPORTED".into())}
    if profile.units!="mm" {return Err("PROFILE2D_UNITS_UNSUPPORTED".into())}
    if profile.coordinate_frame!="LOCAL_UV" {return Err("PROFILE2D_FRAME_UNSUPPORTED".into())}
    if profile.profile_uid.trim().is_empty() {return Err("PROFILE2D_UID_MISSING".into())}
    if profile.elements.is_empty()||profile.elements.len()>64{return Err("PROFILE2D_ELEMENT_LIMIT".into())}
    if !profile.elements.iter().any(|e|e.operation=="ADD"){return Err("PROFILE2D_PRIMARY_ADD_REQUIRED".into())}
    let mut uids=BTreeSet::new();uids.insert(profile.profile_uid.clone());
    if let Some(rule)=&profile.mirror {validate_mirror(rule,&mut uids)?;}
    for lp in profile.elements.iter(){
        if lp.element_uid.trim().is_empty()||!uids.insert(lp.element_uid.clone())||!matches!(lp.operation.as_str(),"ADD"|"SUBTRACT"){return Err("PROFILE2D_ELEMENT_ID_OR_OPERATION_INVALID".into())}
        if lp.loop_uid.trim().is_empty()||!uids.insert(lp.loop_uid.clone()){return Err("PROFILE2D_DUPLICATE_UID".into())}
        if let Some(rule)=&lp.mirror {validate_mirror(rule,&mut uids)?;}
        if let Some(rule)=&lp.repeat {validate_repeat(rule,&mut uids)?;}
        if let Some(corner)=&lp.corner_treatment{
            if lp.shape.as_ref().is_some_and(|s|matches!(s.kind.as_str(),"circle"|"ellipse")){return Err("PROFILE2D_CORNER_NOT_APPLICABLE".into())}
            crate::profile2d_corners::validate(corner)?;
        }
        if let Some(shape)=&lp.shape {
            if !lp.points.is_empty(){return Err("PROFILE2D_SHAPE_POINTS_CONFLICT".into())}
            if shape.shape_uid.trim().is_empty()||!uids.insert(shape.shape_uid.clone()){return Err("PROFILE2D_SHAPE_UID".into())}
            for (_,expr) in shape_fields(shape)? {if expr.as_f64().is_some(){if !expr.as_f64().unwrap().is_finite(){return Err("PROFILE2D_SHAPE_NONFINITE".into())}}else{crate::expression::validate_ast(expr)?;}}
        }else if !(3..=MAX_POINTS).contains(&lp.points.len()){return Err("PROFILE2D_POINT_COUNT".into())}
        for p in &lp.points{
            if p.point_uid.trim().is_empty()||!uids.insert(p.point_uid.clone()){return Err("PROFILE2D_DUPLICATE_UID".into())}
            for v in [&p.u,&p.v]{if let Some(n)=v.as_f64(){if !n.is_finite(){return Err("PROFILE2D_NONFINITE".into())}}else if v.is_object(){crate::expression::validate_ast(v)?;}else{return Err("PROFILE2D_COORDINATE_INVALID".into())}}
            validate_treatment(&p.treatment)?;
        }
    }
    crate::profile2d_junctions::validate_rules(&profile.junction_treatments,&mut uids)?;
    Ok(())
}
fn cross(a:[f64;2],b:[f64;2],c:[f64;2])->f64 {(b[0]-a[0])*(c[1]-a[1])-(b[1]-a[1])*(c[0]-a[0])}
fn on_segment(a:[f64;2],b:[f64;2],p:[f64;2],tol:f64)->bool{
    cross(a,b,p).abs()<=tol && p[0]>=a[0].min(b[0])-tol&&p[0]<=a[0].max(b[0])+tol&&p[1]>=a[1].min(b[1])-tol&&p[1]<=a[1].max(b[1])+tol
}
fn intersects(a:[f64;2],b:[f64;2],c:[f64;2],d:[f64;2],tol:f64)->bool{
    let x=cross(a,b,c);let y=cross(a,b,d);let z=cross(c,d,a);let w=cross(c,d,b);
    (x* y< -tol && z*w < -tol) || on_segment(a,b,c,tol)||on_segment(a,b,d,tol)||on_segment(c,d,a,tol)||on_segment(c,d,b,tol)
}
fn signed_area(p:&[[f64;2]])->f64{p.iter().enumerate().map(|(i,a)|{let b=p[(i+1)%p.len()];a[0]*b[1]-b[0]*a[1]}).sum::<f64>()*0.5}
pub(crate) fn validate_polygon(points:&[[f64;2]])->Result<(),String>{
    let extent=points.iter().flat_map(|p|p.iter()).fold(1.0_f64,|a,v|a.max(v.abs()));
    let tol=(1e-9*extent).max(0.001);
    for (i,a) in points.iter().enumerate(){
        let b=points[(i+1)%points.len()];
        if a.iter().any(|n|!n.is_finite()||n.abs()>1e9){return Err("PROFILE2D_NONFINITE".into())}
        if (a[0]-b[0]).hypot(a[1]-b[1])<=tol{return Err("PROFILE2D_DEGENERATE_EDGE".into())}
        for j in i+1..points.len(){if j==i+1||(i==0&&j==points.len()-1){continue}
            if intersects(*a,b,points[j],points[(j+1)%points.len()],tol*tol){return Err("PROFILE2D_SELF_INTERSECTION".into())}
        }
    }
    if signed_area(points).abs()<=tol*tol{return Err("PROFILE2D_ZERO_AREA".into())}
    Ok(())
}
fn contains_polygon(outer:&[[f64;2]],point:[f64;2])->bool{
    let mut inside=false;for i in 0..outer.len(){let a=outer[i];let b=outer[(i+1)%outer.len()];
        if (a[1]>point[1])!=(b[1]>point[1]) && point[0]<(b[0]-a[0])*(point[1]-a[1])/(b[1]-a[1])+a[0] {inside=!inside}
    }inside
}
pub(crate) fn validate_holes(outer:&[[f64;2]],holes:&[Vec<[f64;2]>])->Result<(),String>{
    for (i,hole) in holes.iter().enumerate(){
        for p in hole {if !contains_polygon(outer,*p){return Err("PROFILE2D_HOLE_OUTSIDE".into())}}
        for a in 0..outer.len(){for b in 0..hole.len(){if intersects(outer[a],outer[(a+1)%outer.len()],hole[b],hole[(b+1)%hole.len()],1e-12){return Err("PROFILE2D_HOLE_INTERSECTION".into())}}}
        for other in holes.iter().skip(i+1){
            for a in 0..hole.len(){for b in 0..other.len(){if intersects(hole[a],hole[(a+1)%hole.len()],other[b],other[(b+1)%other.len()],1e-12){return Err("PROFILE2D_HOLES_OVERLAP".into())}}}
            if contains_polygon(hole,other[0])||contains_polygon(other,hole[0]){return Err("PROFILE2D_HOLES_NESTED".into())}
        }
    }Ok(())
}
pub fn resolve(profile:&Profile2D,inputs:&BTreeMap<String,Quantity>)->Result<ResolvedProfile2D,String>{
    validate_definition(profile)?;
    let loop_resolve=|lp:&ProfileLoop|->Result<ResolvedLoop,String>{
        let mut resolved=if let Some(shape)=&lp.shape{resolve_shape(shape,inputs)?}else{Vec::with_capacity(lp.points.len())};
        for p in &lp.points{
            let coordinate=|v:&Value|->Result<f64,String>{
                let q=if let Some(x)=v.as_f64(){Quantity::length(x)?}else{expression::evaluate(v,inputs)?};
                if q.dimension!=Dimension::Length{return Err("PROFILE2D_COORDINATE_DIMENSION".into())}Ok(q.value)
            };
            resolved.push(ResolvedPoint{point_uid:p.point_uid.clone(),u:coordinate(&p.u)?,v:coordinate(&p.v)?,treatment:p.treatment.clone()});
        }
        let pts=resolved.iter().map(|p|[p.u,p.v]).collect::<Vec<_>>();validate_polygon(&pts)?;
        let raw=ResolvedLoop{loop_uid:lp.loop_uid.clone(),points:resolved};
        let local=lp.shape.is_none()&&!lp.points.iter().any(|p|matches!(p.treatment.kind.as_str(),"bevel"|"round"))&&lp.points.iter().any(|p|p.treatment.kind!="corner");
        let result=if local{crate::profile2d_point_behaviors::apply(raw,lp.corner_treatment.as_ref(),inputs)?}
            else if let Some(corner)=&lp.corner_treatment{crate::profile2d_corners::apply(raw,corner,inputs)?}else{raw};
        validate_polygon(&result.points.iter().map(|p|[p.u,p.v]).collect::<Vec<_>>())?;
        Ok(result)
    };
    // One authored ADD without subtractors is passed through verbatim. DIRECT's
    // four/five point Revolve must retain authored order, UIDs and treatments.
    let mut resolved=Vec::new();let mut derived_points:usize=0;
    for element in &profile.elements {
        if !element.enabled{continue;}
        let lp=loop_resolve(element)?;
        let mut seeds=vec![lp.clone()];
        if let Some(rule)=element.mirror.as_ref().filter(|r|r.enabled){seeds.push(mirror_resolved(&lp,rule,inputs)?);}
        let count=if let Some(rule)=element.repeat.as_ref().filter(|r|r.enabled){
            let count=repeat_count(rule,inputs)?;
            if count>1 {
                if rule.kind=="linear"{
                    let step=repeat_quantity(rule.spacing.as_ref().ok_or("PROFILE2D_REPEAT_FIELD_INVALID")?,Dimension::Length,inputs)?;
                    if step.abs()<1e-8{return Err("PROFILE2D_REPEAT_ZERO_STEP".into())}
                }else{
                    let step=repeat_quantity(rule.step_angle.as_ref().ok_or("PROFILE2D_REPEAT_FIELD_INVALID")?,Dimension::Angle,inputs)?;
                    if step.abs()<1e-8{return Err("PROFILE2D_REPEAT_ZERO_STEP".into())}
                    if step.abs()*count as f64>360.0+1e-8{return Err("PROFILE2D_REPEAT_ANGLE_SPAN".into())}
                }
            }
            count
        }else{1};
        if resolved.len()+seeds.len()*count>256{return Err("PROFILE2D_DERIVED_ELEMENT_LIMIT".into())}
        derived_points+=seeds.iter().map(|s|s.points.len()).sum::<usize>()*count;
        if derived_points>8192{return Err("PROFILE2D_DERIVED_POINT_LIMIT".into())}
        for seed in seeds {
            resolved.push((element.operation.as_str(),seed.clone()));
            if let Some(rule)=element.repeat.as_ref().filter(|r|r.enabled){
                for index in 1..count {resolved.push((element.operation.as_str(),repeat_resolved(&seed,rule,inputs,index)?));}
            }
        }
    }
    if let Some(rule)=profile.mirror.as_ref().filter(|r|r.enabled){
        if resolved.len()*2>256{return Err("PROFILE2D_DERIVED_ELEMENT_LIMIT".into())}
        if derived_points*2>8192{return Err("PROFILE2D_DERIVED_POINT_LIMIT".into())}
        let existing=resolved.clone();
        for (op,lp) in existing {resolved.push((op,mirror_resolved(&lp,rule,inputs)?));}
    }
    if !resolved.iter().any(|(op,_)|*op=="ADD"){return Ok(ResolvedProfile2D{profile_uid:profile.profile_uid.clone(),regions:vec![]});}
    let adds=resolved.iter().filter(|(op,_)|*op=="ADD").collect::<Vec<_>>();
    let negatives=resolved.iter().filter(|(op,_)|*op=="SUBTRACT").collect::<Vec<_>>();
    if adds.len()==1 {
        let outer=adds[0].1.clone();let holes=negatives.iter().map(|(_,lp)|(*lp).clone()).collect::<Vec<_>>();
        let contour=|lp:&ResolvedLoop|lp.points.iter().map(|p|[p.u,p.v]).collect::<Vec<_>>();
        let outer_pts=contour(&outer);
        let hole_pts=holes.iter().map(contour).collect::<Vec<_>>();
        if validate_holes(&outer_pts,&hole_pts).is_ok(){
            return Ok(ResolvedProfile2D{profile_uid:profile.profile_uid.clone(),regions:vec![ResolvedRegion2D{outer_loop:outer,holes}]});
        }
    }
    // B3 native Boolean evaluator returns multi-island, multi-hole derived topology.
    // No sampled/intersection point is written to Profile2D authoring elements[].
    // P6 evaluates existing authored corner behavior BEFORE Boolean. Result
    // treatments are applied separately on derived intersection events below.
    let components=resolved.iter().map(|(operation,lp)|crate::region2d::Component{
        operation:(*operation).into(),points:lp.points.iter().map(|p|[p.u,p.v]).collect(),
    }).collect::<Vec<_>>();
    let computed=crate::region2d::clip(&components)?;
    let derived_loop=|uid:String,points:Vec<[f64;2]>|ResolvedLoop{
        loop_uid:uid.clone(),points:points.into_iter().enumerate().map(|(i,p)|ResolvedPoint{
            point_uid:format!("{}_p_{:04}",uid,i),u:p[0],v:p[1],treatment:Default::default()
        }).collect()
    };
    let regions=computed.into_iter().enumerate().map(|(i,region)|{
        let outer_loop=derived_loop(format!("region_{:04}_outer",i),region.outer);
        let holes=region.holes.into_iter().enumerate().map(|(j,h)|derived_loop(format!("region_{:04}_hole_{:04}",i,j),h)).collect();
        ResolvedRegion2D{outer_loop,holes}
    }).collect();
    let mut regions:Vec<ResolvedRegion2D>=regions;
    let inputs_for_events=resolved.iter().map(|(_,lp)|lp.clone()).collect::<Vec<_>>();
    let straight_shape_uids=profile.elements.iter().filter_map(|lp|lp.shape.as_ref()).filter(|s|matches!(s.kind.as_str(),"rectangle"|"regularPolygon"))
        .map(|s|s.shape_uid.clone()).collect::<BTreeSet<_>>();
    let events=crate::profile2d_junctions::detect(&inputs_for_events,&regions,&profile.junction_treatments,&straight_shape_uids)?;
    crate::profile2d_junctions::apply(&mut regions,&events,inputs)?;
    Ok(ResolvedProfile2D{profile_uid:profile.profile_uid.clone(),regions})
}

#[cfg(test)]mod tests{
    use super::*;
    fn env()->BTreeMap<String,Quantity>{BTreeMap::from([
        ("port_0002".into(),Quantity::length(24.0).unwrap()),
        ("port_0003".into(),Quantity::length(16.0).unwrap()),
        ("port_0004".into(),Quantity::length(60.0).unwrap())])}
    #[test]fn p6_shared_notch_fixture_native_boolean_and_extrude(){
        let raw=include_str!("../../../doc/EXAMPLES/RW_P6_RECT_NOTCH_JUNCTION_0_1.json");
        let fixture:Value=serde_json::from_str(raw).unwrap();
        let p:Profile2D=serde_json::from_value(fixture["profile2d"].clone()).unwrap();
        let inputs=BTreeMap::from([("port_r".into(),Quantity::length(3.0).unwrap())]);
        let region=resolve(&p,&inputs).unwrap();
        assert_eq!(region.regions.len(),1);
        assert!(region.regions[0].outer_loop.points.len()>8);
        let geometry=crate::extrude2d::extrude_regions(&region.regions,10.0).unwrap();
        assert_eq!(geometry.audit(),crate::TopologyAudit::default());
        let mut wrong=inputs.clone();wrong.insert("port_r".into(),Quantity::scalar(3.0).unwrap());
        assert_eq!(resolve(&p,&wrong).unwrap_err(),"PROFILE2D_POINT_SIZE_DIMENSION");
        let mut copied=p.clone();
        remap_input_ports(&mut copied,&BTreeMap::from([("port_r".into(),"port_r2".into())])).unwrap();
        assert_eq!(copied.junction_treatments[0].radius_mm.as_ref().unwrap(),&json!({"input":"port_r2"}));
    }
    #[test]fn semantic_circle_is_analytical_and_tessellated_only_when_resolved(){
        let mut p=default_literal_profile();p.elements[0].points.clear();
        p.elements[0].shape=Some(SemanticShape2D{sides:None,size:None,rotation:None,size_mode:None,shape_uid:"circle_outer".into(),kind:"circle".into(),center_u:Some(json!(0.)),center_v:Some(json!(0.)),radius:Some(json!(25.)),radius_u:None,radius_v:None,width:None,height:None});
        let out=resolve(&p,&BTreeMap::new()).unwrap();assert!(out.regions[0].outer_loop.points.len()>=16);
        assert!(p.elements[0].points.is_empty());assert!(p.elements[0].shape.is_some());
        assert_eq!(out.regions[0].outer_loop.points[0].u,25.);
        assert_eq!(serde_json::from_value::<Profile2D>(serde_json::to_value(&p).unwrap()).unwrap(),p);
    }
    #[test]fn semantic_rectangle_and_circle_hole_and_typed_port_remap(){
        let mut p=default_literal_profile();p.elements[0].points.clear();
        p.elements[0].shape=Some(SemanticShape2D{sides:None,size:None,rotation:None,size_mode:None,shape_uid:"rect_1".into(),kind:"rectangle".into(),center_u:Some(json!(0.)),center_v:Some(json!(0.)),width:Some(json!({"input":"width_port"})),height:Some(json!(50.)),radius:None,radius_u:None,radius_v:None});
        p.elements.push(ProfileLoop{enabled:true,corner_treatment:None,element_uid:"element_hole".into(),operation:"SUBTRACT".into(),loop_uid:"hole_2".into(),points:vec![],mirror:None,repeat:None,shape:Some(SemanticShape2D{sides:None,size:None,rotation:None,size_mode:None,shape_uid:"circle_2".into(),kind:"circle".into(),center_u:Some(json!(0.)),center_v:Some(json!(0.)),radius:Some(json!(5.)),radius_u:None,radius_v:None,width:None,height:None})});
        let mut inputs=BTreeMap::from([("width_port".into(),Quantity::length(80.).unwrap())]);
        let out=resolve(&p,&inputs).unwrap();assert_eq!(out.regions[0].outer_loop.points.len(),4);assert!(out.regions[0].holes[0].points.len()>=16);
        remap_input_ports(&mut p,&BTreeMap::from([("width_port".into(),"new_port".into())])).unwrap();
        assert_eq!(p.elements[0].shape.as_ref().unwrap().width.as_ref().unwrap()["input"],"new_port");
        inputs.insert("new_port".into(),Quantity::length(100.).unwrap());
        assert_eq!(resolve(&p,&inputs).unwrap().regions[0].outer_loop.points[1].u,50.);
    }
    #[test]fn arbitrary_point_count_and_id_stability(){
        let mut p=default_pipe_profile();let first=p.elements[0].points[0].point_uid.clone();
        p.elements[0].points.insert(2,ProfilePoint{point_uid:"point_0005".into(),u:json!(10.),v:json!(30.),treatment:Default::default()});
        let out=resolve(&p,&env()).unwrap();assert_eq!(out.regions[0].outer_loop.points.len(),5);assert_eq!(out.regions[0].outer_loop.points[0].point_uid,first);
        assert_eq!(serde_json::from_value::<Profile2D>(serde_json::to_value(&p).unwrap()).unwrap(),p);
    }
    #[test]fn expression_changes_profile_not_definition(){
        let p=default_pipe_profile();let before=serde_json::to_value(&p).unwrap();
        assert_eq!(resolve(&p,&env()).unwrap().regions[0].outer_loop.points[1].v,30.);
        let mut inputs=env();inputs.insert("port_0004".into(),Quantity::length(100.).unwrap());
        assert_eq!(resolve(&p,&inputs).unwrap().regions[0].outer_loop.points[1].v,50.);
        assert_eq!(serde_json::to_value(&p).unwrap(),before);
    }
    #[test]fn copied_profile_remaps_only_expression_inputs_and_preserves_semantic_points(){
        let mut p=default_pipe_profile();
        let original=p.clone();
        p.elements.push(ProfileLoop{enabled:true,corner_treatment:None,element_uid:"element_hole".into(),operation:"SUBTRACT".into(),loop_uid:"hole_1".into(),shape:None,mirror:None,repeat:None,points:vec![
            ProfilePoint{point_uid:"h1".into(),u:json!({"input":"port_0002"}),v:json!(1.),treatment:Default::default()},
            ProfilePoint{point_uid:"h2".into(),u:json!(2.),v:json!(1.),treatment:Default::default()},
            ProfilePoint{point_uid:"h3".into(),u:json!(2.),v:json!(2.),treatment:Default::default()},
        ]});
        let before=p.clone();
        let mapping=BTreeMap::from([("port_0002".into(),"port_0042".into()),("port_0003".into(),"port_0043".into()),("port_0004".into(),"port_0044".into())]);
        remap_input_ports(&mut p,&mapping).unwrap();
        assert_eq!(p.elements[0].points[0].u["args"][0]["input"],"port_0042");
        assert_eq!(p.elements[0].points[0].v["args"][0]["args"][0]["input"],"port_0044");
        assert_eq!(p.elements[1].points[0].u["input"],"port_0042");
        assert_eq!(p.elements[0].points[0].point_uid,original.elements[0].points[0].point_uid);
        assert_eq!(p.profile_uid,before.profile_uid);
        assert_eq!(before.elements[0].points[0].u["args"][0]["input"],"port_0002");
        let mut invalid=before;assert_eq!(remap_input_ports(&mut invalid,&BTreeMap::new()).unwrap_err(),"GRAPH_CLIPBOARD_PROFILE_PORT_MISSING");
    }
    #[test]fn vertex_treatments_validation_and_roundtrip(){
        let mut p=default_pipe_profile();p.elements[0].points[0].treatment=VertexTreatment{kind:"fillet".into(),radius_mm:Some(json!(1.)),setback_mm:None,softness:None};
        assert!(resolve(&p,&env()).is_ok());p.elements[0].points[0].treatment.radius_mm=Some(json!(-1.));
        assert_eq!(resolve(&p,&env()).unwrap_err(),"PROFILE2D_FILLET_RADIUS_REQUIRED");
    }
    #[test]fn canonical_elements2_role_identity_and_legacy_rejection(){
        let mut p=default_literal_profile();
        let json=serde_json::to_value(&p).unwrap();
        assert_eq!(json["contract"],CONTRACT);assert!(json.get("outerLoop").is_none());
        assert_eq!(json["elements"][0]["operation"],"ADD");
        let mut legacy=json.clone();legacy["outerLoop"]=json!({});
        assert!(serde_json::from_value::<Profile2D>(legacy).is_err());
        let mut broken=p.clone();broken.elements[0].operation="SUBTRACT".into();
        assert_eq!(validate_definition(&broken).unwrap_err(),"PROFILE2D_PRIMARY_ADD_REQUIRED");
        // Cloning a loop must NOT implicitly duplicate its stable point identities.
        // The canonical document validates UIDs across every element, not per loop.
        let mut second=p.elements[0].clone();
        second.loop_uid="outer_2".into();
        second.element_uid="element_2".into();
        let mut duplicate=p.clone();
        duplicate.elements.push(second.clone());
        assert_eq!(validate_definition(&duplicate).unwrap_err(),"PROFILE2D_DUPLICATE_UID");

        // A separately authored ADD island gets independent point UIDs. Moving the
        // fixture clear of the original also checks B3's multi-island resolution.
        for (index,point) in second.points.iter_mut().enumerate(){
            point.point_uid=format!("point_second_{index:04}");
            point.u=json!(point.u.as_f64().expect("literal fixture coordinate")+50.0);
        }
        p.elements.push(second);
        assert!(validate_definition(&p).is_ok());
        assert_eq!(resolve(&p,&BTreeMap::new()).unwrap().regions.len(),2);
        assert_eq!(serde_json::from_value::<Profile2D>(serde_json::to_value(&p).unwrap()).unwrap(),p);
    }
    #[test]fn native_boolean_region_crossing_subtraction_and_islands(){
        let rect=|uid:&str,cx:f64,cy:f64,w:f64,h:f64,role:&str|ProfileLoop{enabled:true,corner_treatment:None,
            element_uid:format!("el_{}",uid),operation:role.into(),loop_uid:uid.into(),points:vec![],
            mirror:None,repeat:None,shape:Some(SemanticShape2D{sides:None,size:None,rotation:None,size_mode:None,shape_uid:format!("shape_{}",uid),kind:"rectangle".into(),
                center_u:Some(json!(cx)),center_v:Some(json!(cy)),width:Some(json!(w)),height:Some(json!(h)),
                radius:None,radius_u:None,radius_v:None})};
        let mut p=default_literal_profile();p.elements=vec![rect("wall",0.,0.,100.,60.,"ADD"),rect("notch",46.,0.,20.,20.,"SUBTRACT")];
        let r=resolve(&p,&BTreeMap::new()).unwrap();assert_eq!(r.regions.len(),1);
        assert!(r.regions[0].holes.is_empty());assert!(r.regions[0].outer_loop.points.len()>4);
        p.elements.pop();p.elements.push(rect("island",140.,0.,10.,10.,"ADD"));
        let r=resolve(&p,&BTreeMap::new()).unwrap();assert_eq!(r.regions.len(),2);
        p.elements[1].operation="SUBTRACT".into();p.elements[1].shape.as_mut().unwrap().center_u=Some(json!(0.));
        let r=resolve(&p,&BTreeMap::new()).unwrap();assert_eq!(r.regions[0].holes.len(),1);
        p.elements[1].shape.as_mut().unwrap().width=Some(json!(100.));p.elements[1].shape.as_mut().unwrap().height=Some(json!(60.));
        assert!(resolve(&p,&BTreeMap::new()).unwrap().regions.is_empty());
    }
    #[test]fn p3_native_mirror_propagates_add_subtract_and_preserves_authored_shapes(){
        let mut p=default_panel_literal_profile();
        p.elements[1].mirror=Some(MirrorRule{rule_uid:"mirror_hole".into(),axis:"U".into(),coordinate:json!(0.),enabled:true});
        assert!(validate_definition(&p).is_ok());
        let json=serde_json::to_value(&p).unwrap();
        // Reject no valid semantic shape field by serializing absent Options as JSON null.
        let circle=&json["elements"][1]["shape"];
        assert!(circle.get("radiusU").is_none());assert!(circle.get("width").is_none());
        let result=resolve(&p,&BTreeMap::new()).unwrap();
        assert_eq!(result.regions.len(),1);
        assert_eq!(result.regions[0].holes.len(),2);
        assert_eq!(p.elements.len(),2);assert!(p.elements[1].points.is_empty());
        assert_eq!(serde_json::from_value::<Profile2D>(json).unwrap(),p);
        p.elements[1].mirror.as_mut().unwrap().enabled=false;
        assert_eq!(resolve(&p,&BTreeMap::new()).unwrap().regions[0].holes.len(),1);
    }
    #[test]fn p3_native_full_symmetry_and_typed_axis_port_remap(){
        let mut p=default_panel_literal_profile();
        p.elements[0].shape.as_mut().unwrap().center_u=Some(json!(70.));
        p.elements[1].shape.as_mut().unwrap().center_u=Some(json!(70.));
        p.mirror=Some(MirrorRule{rule_uid:"mirror_profile".into(),axis:"U".into(),coordinate:json!({"input":"mirror_port"}),enabled:true});
        let env=BTreeMap::from([("mirror_port".into(),Quantity::length(0.).unwrap())]);
        let r=resolve(&p,&env).unwrap();assert_eq!(r.regions.len(),2);
        assert!(r.regions.iter().all(|region|region.holes.len()==1));
        remap_input_ports(&mut p,&BTreeMap::from([("mirror_port".into(),"new_port".into())])).unwrap();
        assert_eq!(p.mirror.as_ref().unwrap().coordinate["input"],"new_port");
        p.elements[1].mirror=Some(MirrorRule{rule_uid:"mirror_profile".into(),axis:"U".into(),coordinate:json!(0.),enabled:true});
        assert_eq!(validate_definition(&p).unwrap_err(),"PROFILE2D_DUPLICATE_UID");
    }
    #[test]fn reject_missing_inputs_invalid_dimensions_and_self_intersections(){
        assert_eq!(resolve(&default_pipe_profile(),&BTreeMap::new()).unwrap_err(),"EXPR_INPUT_MISSING");
        let mut p=default_pipe_profile();p.elements[0].points[0].u=json!(1.);
        p.elements[0].points[1].u=json!(100.);p.elements[0].points[2].u=json!(1.);p.elements[0].points[3].u=json!(100.);
        assert_eq!(resolve(&p,&env()).unwrap_err(),"PROFILE2D_SELF_INTERSECTION");
    }

    #[test]fn p4_linear_repeat_derived_holes_no_authored_duplicates(){
        let mut p=default_panel_literal_profile();
        let circle=p.elements[1].shape.as_mut().unwrap();circle.radius=Some(json!(5.));circle.center_u=Some(json!(-45.));
        p.elements[1].repeat=Some(RepeatRule{rule_uid:"repeat_holes".into(),kind:"linear".into(),enabled:true,
            count:json!(4),axis:Some("U".into()),spacing:Some(json!(30.)),step_angle:None,center_u:None,center_v:None});
        assert!(validate_definition(&p).is_ok());
        let r=resolve(&p,&BTreeMap::new()).unwrap();assert_eq!(r.regions.len(),1);assert_eq!(r.regions[0].holes.len(),4);
        assert_eq!(p.elements.len(),2);assert!(p.elements[1].points.is_empty());
        let serialized=serde_json::to_value(&p).unwrap();
        assert!(serialized["elements"][1]["repeat"].get("stepAngle").is_none());
        assert_eq!(serde_json::from_value::<Profile2D>(serialized).unwrap(),p);
        p.elements[1].repeat.as_mut().unwrap().enabled=false;
        assert_eq!(resolve(&p,&BTreeMap::new()).unwrap().regions[0].holes.len(),1);
    }
    #[test]fn p4_radial_repeat_native_four_holes_and_typed_inputs(){
        let mut p=default_panel_literal_profile();
        let circle=p.elements[1].shape.as_mut().unwrap();circle.radius=Some(json!(5.));circle.center_u=Some(json!(30.));
        p.elements[1].repeat=Some(RepeatRule{rule_uid:"repeat_radial".into(),kind:"radial".into(),enabled:true,
            count:json!({"input":"n"}),axis:None,spacing:None,
            step_angle:Some(json!({"input":"angle"})),center_u:Some(json!(0.)),center_v:Some(json!(0.))});
        let inputs=BTreeMap::from([("n".into(),Quantity::scalar(4.).unwrap()),
            ("angle".into(),Quantity::new(90.,Dimension::Angle).unwrap())]);
        assert_eq!(resolve(&p,&inputs).unwrap().regions[0].holes.len(),4);
        let mut remapped=p.clone();remap_input_ports(&mut remapped,&BTreeMap::from([
            ("n".into(),"n2".into()),("angle".into(),"angle2".into())])).unwrap();
        assert_eq!(remapped.elements[1].repeat.as_ref().unwrap().count["input"],"n2");
        assert_eq!(remapped.elements[1].repeat.as_ref().unwrap().step_angle.as_ref().unwrap()["input"],"angle2");
        assert_eq!(p.elements[1].repeat.as_ref().unwrap().count["input"],"n");
        let mut invalid=p.clone();invalid.elements[1].repeat.as_mut().unwrap().count=json!(4.5);
        assert_eq!(resolve(&invalid,&inputs).unwrap_err(),"PROFILE2D_REPEAT_COUNT_RANGE");
        let mut invalid=p.clone();invalid.elements[1].repeat.as_mut().unwrap().step_angle=Some(json!(400.));
        assert_eq!(resolve(&invalid,&inputs).unwrap_err(),"PROFILE2D_REPEAT_ANGLE_SPAN");
    }
    #[test]fn p4_repeat_rejects_duplicate_identity_and_wrong_dimensions(){
        let mut p=default_panel_literal_profile();
        let repeat=RepeatRule{rule_uid:"repeat_one".into(),kind:"linear".into(),enabled:true,
            count:json!(3),axis:Some("V".into()),spacing:Some(json!(10.)),step_angle:None,center_u:None,center_v:None};
        p.elements[0].repeat=Some(repeat.clone());p.elements[1].repeat=Some(repeat);
        assert_eq!(validate_definition(&p).unwrap_err(),"PROFILE2D_DUPLICATE_UID");
        p.elements[1].repeat=None;p.elements[0].repeat.as_mut().unwrap().spacing=Some(json!({"const":5}));
        assert_eq!(resolve(&p,&BTreeMap::new()).unwrap_err(),"PROFILE2D_REPEAT_DIMENSION");
        p.elements[0].repeat.as_mut().unwrap().spacing=Some(json!(0.));
        assert_eq!(resolve(&p,&BTreeMap::new()).unwrap_err(),"PROFILE2D_REPEAT_ZERO_STEP");
    }
    #[test]fn p45_disabling_authored_elements_preserves_uid_and_restores_boolean(){
        let mut p=default_panel_literal_profile();
        assert!(p.elements.iter().all(|e|e.enabled));
        p.elements[1].enabled=false;
        assert_eq!(resolve(&p,&BTreeMap::new()).unwrap().regions[0].holes.len(),0);
        let serialized=serde_json::to_value(&p).unwrap();
        assert_eq!(serialized["elements"][1]["enabled"],json!(false));
        assert!(serialized["elements"][0].get("enabled").is_none());
        assert_eq!(serde_json::from_value::<Profile2D>(serialized).unwrap(),p);
        p.elements[1].enabled=true;
        assert_eq!(resolve(&p,&BTreeMap::new()).unwrap().regions[0].holes.len(),1);
        p.elements[0].enabled=false;
        assert!(resolve(&p,&BTreeMap::new()).unwrap().regions.is_empty());
    }
    #[test]fn p45_count_expression_is_rounded_half_up_but_literal_is_strict(){
        let mut p=default_panel_literal_profile();
        p.elements[1].shape.as_mut().unwrap().center_u=Some(json!(-45.));
        p.elements[1].shape.as_mut().unwrap().radius=Some(json!(5.));
        p.elements[1].repeat=Some(RepeatRule{rule_uid:"repeat_count".into(),kind:"linear".into(),enabled:true,
            count:json!({"input":"count"}),axis:Some("U".into()),spacing:Some(json!(30.)),
            step_angle:None,center_u:None,center_v:None});
        let env=BTreeMap::from([("count".to_string(),Quantity::scalar(3.11545).unwrap())]);
        assert_eq!(repeat_count(p.elements[1].repeat.as_ref().unwrap(),&env).unwrap(),3);
        assert_eq!(resolve(&p,&env).unwrap().regions[0].holes.len(),3);
        let env=BTreeMap::from([("count".to_string(),Quantity::scalar(3.5).unwrap())]);
        assert_eq!(repeat_count(p.elements[1].repeat.as_ref().unwrap(),&env).unwrap(),4);
        assert_eq!(resolve(&p,&env).unwrap().regions[0].holes.len(),4);
        assert_eq!(p.elements[1].repeat.as_ref().unwrap().count["input"],"count");
        p.elements[1].repeat.as_mut().unwrap().count=json!(3.5);
        assert_eq!(repeat_count(p.elements[1].repeat.as_ref().unwrap(),&env).unwrap_err(),"PROFILE2D_REPEAT_COUNT_RANGE");
    }


    #[test]fn p46_regular_polygon_six_sides_across_flats_rotation_and_round_trip(){
        let mut p=default_panel_literal_profile();
        // Reuse the ordinary semantic element and Boolean pipeline, not a bolt generator.
        let shape=serde_json::from_value::<SemanticShape2D>(json!({
            "shapeUid":"native_hex_001","kind":"regularPolygon","centerU":-30.0,"centerV":0.0,
            "sides":6,"size":13.0,"rotation":30.0,"sizeMode":"acrossFlats"
        })).unwrap();
        p.elements[1].shape=Some(shape);
        validate_definition(&p).unwrap();
        let serialized=serde_json::to_value(&p).unwrap();
        assert!(serialized["elements"][1]["shape"].get("radius").is_none());
        assert_eq!(serde_json::from_value::<Profile2D>(serialized).unwrap(),p);
        let resolved=resolve_shape(p.elements[1].shape.as_ref().unwrap(),&BTreeMap::new()).unwrap();
        assert_eq!(resolved.len(),6);
        let af=resolved[0].u-resolved[2].u;
        assert!((af-13.0).abs()<1e-8);
        let region=resolve(&p,&BTreeMap::new()).unwrap();
        assert_eq!(region.regions[0].holes.len(),1);
        let mesh=crate::extrude2d::extrude_regions(&region.regions,12.0).unwrap();
        let audit=mesh.audit();
        assert_eq!(audit.boundary_edges,0);assert_eq!(audit.nonmanifold_edges,0);
    }
    #[test]fn p46_regular_polygon_count_angle_bind_validation_and_uid_remap(){
        let mut shape=serde_json::from_value::<SemanticShape2D>(json!({
            "shapeUid":"hex_bound","kind":"regularPolygon","centerU":0,"centerV":0,
            "sides":{"input":"count"},"size":12,"rotation":{"input":"angle"},"sizeMode":"edge"
        })).unwrap();
        let env=BTreeMap::from([
            ("count".to_string(),Quantity::scalar(5.5).unwrap()),
            ("angle".to_string(),Quantity::new(15.0,Dimension::Angle).unwrap())]);
        assert_eq!(resolve_shape(&shape,&env).unwrap().len(),6);
        assert!(shape.sides.as_ref().unwrap().get("input").is_some());
        let mut p=default_panel_literal_profile();p.elements[1].shape=Some(shape.clone());
        remap_input_ports(&mut p,&BTreeMap::from([("count".into(),"count_new".into()),("angle".into(),"angle_new".into())])).unwrap();
        assert_eq!(p.elements[1].shape.as_ref().unwrap().sides.as_ref().unwrap()["input"],"count_new");
        shape.sides=Some(json!(5.5));
        assert_eq!(resolve_shape(&shape,&env).unwrap_err(),"PROFILE2D_REGULAR_SIDES_RANGE");
        shape.sides=Some(json!(5));shape.size_mode=Some("acrossFlats".into());
        assert_eq!(resolve_shape(&shape,&env).unwrap_err(),"PROFILE2D_REGULAR_ACROSS_FLATS_EVEN_ONLY");
        shape.size_mode=Some("circumradius".into());
        shape.rotation=Some(json!({"input":"count"}));
        assert_eq!(resolve_shape(&shape,&env).unwrap_err(),"PROFILE2D_SHAPE_DIMENSION");
    }

}
