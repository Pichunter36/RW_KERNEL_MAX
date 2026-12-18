use super::*;
use serde_json::json;
fn descriptor(storage:Storage, quantity:QuantityKind)->Descriptor{Descriptor{storage,quantity,default:None,min:None,max:None}}
fn length()->Descriptor{descriptor(Storage::Float,QuantityKind::Length)}
fn scalar()->Descriptor{descriptor(Storage::Float,QuantityKind::Scalar)}
fn vec_length()->Descriptor{descriptor(Storage::Vec2,QuantityKind::Length)}
fn control(v:Value)->Control{parse_control(&json!({"control":v}).to_string()).unwrap().control}
fn slot(g:&mut Graph,n:&str,p:&str,d:Descriptor,v:Value){g.slots.insert(Endpoint::new(n,p),Slot{descriptor:d,control:control(v)});}
fn param(g:&mut Graph,id:&str,d:Descriptor,value:Value,public:bool){g.parameters.insert(id.into(),Parameter{descriptor:d,value,public});}
fn local(value:Value)->Value{json!({"local":{"kind":"literal","value":value}})}
fn expr(ast:Value,refs:Value)->Value{json!({"kind":"expr","language":"rw.quantity.ast/1","ast":ast,"refs":refs})}
fn result(g:&Graph,n:&str,p:&str)->Value{g.resolve(&BTreeMap::new(),1024).unwrap()[&Endpoint::new(n,p)].clone()}
fn failure(g:&Graph)->&'static str{g.resolve(&BTreeMap::new(),1024).unwrap_err().code}
#[test]fn circle_outline_and_unbind_retained_local(){
 let mut g=Graph::default();param(&mut g,"radius",length(),json!(20),true);param(&mut g,"border",length(),json!(5),false);
 slot(&mut g,"inner","radiusMm",length(),json!({"local":{"kind":"literal","value":15},"source":{"kind":"param","paramId":"radius"}}));
 let formula=expr(json!({"op":"add","args":[{"input":"r"},{"input":"b"}]}),json!({"r":{"kind":"param","paramId":"radius"},"b":{"kind":"param","paramId":"border"}}));
 slot(&mut g,"outer","radiusMm",length(),json!({"local":{"kind":"literal","value":18},"source":formula}));
 assert_eq!(result(&g,"inner","radiusMm").as_f64(),Some(20.));assert_eq!(result(&g,"outer","radiusMm").as_f64(),Some(25.));
 let a=g.resolve(&BTreeMap::from([("radius".into(),json!(30))]),1024).unwrap();assert_eq!(a[&Endpoint::new("outer","radiusMm")].as_f64(),Some(35.));
 assert_eq!(result(&g,"outer","radiusMm").as_f64(),Some(25.));
 g.slots.get_mut(&Endpoint::new("inner","radiusMm")).unwrap().control.source=None;assert_eq!(result(&g,"inner","radiusMm").as_f64(),Some(15.));
}
#[test]fn own_component_reference_is_not_whole_cycle(){
 let mut g=Graph::default();slot(&mut g,"rect","sizeMm",vec_length(),json!({"local":{"kind":"literal","value":[60,40]},"source":{"kind":"components","items":{"x":{"kind":"input","nodeId":"rect","portId":"sizeMm","component":"y"}}}}));
 assert_eq!(result(&g,"rect","sizeMm"),json!([40.0,40.0]));
 g.slots.get_mut(&Endpoint::new("rect","sizeMm")).unwrap().control.source=Some(Source::Input{node_id:"rect".into(),port_id:"sizeMm".into(),component:None});assert_eq!(failure(&g),"PCS_CYCLE");
}
#[test]fn exact_control_edge_and_reference_to_output_component(){
 let mut g=Graph::default();slot(&mut g,"ctrl","value",vec_length(),local(json!([60,40])));g.outputs.insert(Endpoint::new("ctrl","out"),Endpoint::new("ctrl","value"));
 slot(&mut g,"circle","radiusMm",length(),json!({"local":{"kind":"default"},"source":{"kind":"edge","nodeId":"ctrl","portId":"out","component":"x"}}));
 assert_eq!(result(&g,"circle","radiusMm").as_f64(),Some(60.));
 g.outputs.clear();assert_eq!(failure(&g),"PCS_SOURCE_MISSING");
}
#[test]fn incompatible_quantities_not_silent_conversion(){
 let mut g=Graph::default();param(&mut g,"p",scalar(),json!(20),true);slot(&mut g,"circle","radiusMm",length(),json!({"local":{"kind":"literal","value":15},"source":{"kind":"param","paramId":"p"}}));assert_eq!(failure(&g),"PCS_QUANTITY_MISMATCH");
}
#[test]fn bad_active_expression_does_not_fallback(){
 let mut g=Graph::default();let f=expr(json!({"op":"div","args":[{"const":20,"type":"length"},{"const":0}]}),json!({}));slot(&mut g,"circle","radiusMm",length(),json!({"local":{"kind":"literal","value":15},"source":f}));assert_eq!(failure(&g),"PCS_EXPRESSION_INVALID");
}
#[test]fn override_internal_or_unknown_rejected(){
 let mut g=Graph::default();param(&mut g,"p",length(),json!(20),false);for id in ["p","missing"] {assert_eq!(g.resolve(&BTreeMap::from([(id.into(),json!(30))]),1024).unwrap_err().code,"PCS_OVERRIDE_PRIVATE");}
}
#[test]fn invalid_retained_local_rejected_even_if_masked(){
 let mut g=Graph::default();param(&mut g,"p",length(),json!(20),true);let mut d=length();d.min=Some(json!(0));slot(&mut g,"circle","radiusMm",d,json!({"local":{"kind":"literal","value":-15},"source":{"kind":"param","paramId":"p"}}));assert_eq!(failure(&g),"PCS_CONSTRAINT");
}
#[test]fn vector_components_restore_independently_and_alpha_is_coverage(){
 let mut g=Graph::default();param(&mut g,"a",descriptor(Storage::Float,QuantityKind::Coverage),json!(0.5),true);
 slot(&mut g,"color","value",descriptor(Storage::Color4,QuantityKind::LinearColor),json!({"local":{"kind":"literal","value":[-0.1,1.2,0.3,1]},"source":{"kind":"components","items":{"a":{"kind":"param","paramId":"a"}}}}));
 assert_eq!(result(&g,"color","value"),json!([-0.1,1.2,0.3,0.5]));
 g.slots.get_mut(&Endpoint::new("color","value")).unwrap().control.source=None;assert_eq!(result(&g,"color","value"),json!([-0.1,1.2,0.3,1.0]));
}
#[test]fn strict_wire_and_expression_ref_table(){
 for text in [r#"{"control":{"local":{"kind":"default"},"source":null}}"#,r#"{"control":{"local":{"kind":"default","kind":"literal"}}}"#,r#"{"control":{"local":{"kind":"default","value":12}}}"#,r#"{"control":{"local":{"kind":"default"},"source":{"kind":"unknown"}}}"#]{assert!(parse_control(text).is_err(),"{text}");}
 assert!(matches!(parse_control(r#"{"control":{"local":{"kind":"default"}}}"#).unwrap().control.local,Local::Default {}));
 assert!(serde_json::from_value::<Local>(json!({"kind":"default","unexpected":true})).is_err());
 assert!(serde_json::from_value::<Local>(json!({"kind":"literal","value":12,"unexpected":true})).is_err());
 let mut g=Graph::default();param(&mut g,"p",length(),json!(20),true);let f=expr(json!({"const":10,"type":"length"}),json!({"unused":{"kind":"param","paramId":"p"}}));slot(&mut g,"circle","radiusMm",length(),json!({"local":{"kind":"default"},"source":f}));assert_eq!(failure(&g),"PCS_EXPRESSION_INVALID");
}
#[test]fn dependency_budget_and_strict_integer(){
 let mut g=Graph::default();param(&mut g,"p",length(),json!(20),true);slot(&mut g,"circle","radiusMm",length(),json!({"local":{"kind":"default"},"source":{"kind":"param","paramId":"p"}}));assert_eq!(g.resolve(&BTreeMap::new(),0).unwrap_err().code,"PCS_BUDGET");
 let mut g=Graph::default();let f=expr(json!({"const":4.5}),json!({}));slot(&mut g,"pattern","count",descriptor(Storage::Integer,QuantityKind::Count),json!({"local":{"kind":"literal","value":4},"source":f}));assert_eq!(failure(&g),"PCS_TYPE_MISMATCH");
}
#[test]fn cycle_path_stable_for_multiple_nodes(){
 let mut g=Graph::default();for (a,b) in [("a","b"),("b","a")]{slot(&mut g,a,"value",length(),json!({"local":{"kind":"literal","value":1},"source":{"kind":"input","nodeId":b,"portId":"value"}}));}
 let err=g.resolve(&BTreeMap::new(),1024).unwrap_err();assert_eq!(err.code,"PCS_CYCLE");assert_eq!(err.message,"/nodes/a/inputs/value/0 -> /nodes/b/inputs/value/0 -> /nodes/a/inputs/value/0");
}

#[test]fn s159_physical_quantities_exact_declarations_and_hard_domains(){
 use QuantityKind as Q;use Storage as S;
 let rows=[(Q::Ior,S::Float,"ior",None,json!(1.5),json!(0)),(Q::AbbeNumber,S::Float,"abbeNumber",None,json!(20),json!(-1)),(Q::Luminance,S::Float,"luminance",Some("cd/m2"),json!(1200),json!(-1)),(Q::FilmThickness,S::Float,"filmThickness",Some("um"),json!(0.45),json!(-0.2)),(Q::TransmissionScatter,S::Vec3,"transmissionScatter",None,json!([0.1,0.2,0.3]),json!([0.2,1.1,0.5])),(Q::RadiusScale,S::Vec3,"radiusScale",None,json!([0.3,1,0.5]),json!([-1,0.2,0.3])),(Q::WorldDirection,S::Vec3,"worldDirection",None,json!([0,0,1]),json!([0,0,0.5]))];
 for (q,s,name,unit,value,bad) in rows{
  let d=descriptor(s,q);let mut declaration=candidate_parameter_declaration("p",&d,value.clone()).unwrap();assert_eq!(declaration["quantity"],name);assert_eq!(declaration.get("unit").and_then(Value::as_str),unit);assert!(candidate_parameter_declaration("p",&d,bad).is_err());
  declaration["visibility"]=json!("public");let mut graph=Graph::default();insert_candidate_parameter(&mut graph,declaration,false).unwrap();
  slot(&mut graph,"node","value",d,json!({"local":{"kind":"literal","value":value},"source":{"kind":"param","paramId":"p"}}));
  assert!(graph.resolve(&BTreeMap::new(),1024).is_ok());
  assert!(graph.resolve(&BTreeMap::from([("p".into(),json!(null))]),1024).is_err());
 }
 let mut graph=Graph::default();param(&mut graph,"p",descriptor(S::Float,Q::Ior),json!(1.5),true);
 slot(&mut graph,"node","value",descriptor(S::Float,Q::AbbeNumber),json!({"local":{"kind":"literal","value":40},"source":{"kind":"param","paramId":"p"}}));assert_eq!(failure(&graph),"PCS_QUANTITY_MISMATCH");
 let mut graph=Graph::default();param(&mut graph,"p",descriptor(S::Float,Q::Length),json!(0.45),true);
 slot(&mut graph,"node","value",descriptor(S::Float,Q::FilmThickness),json!({"local":{"kind":"literal","value":0.45},"source":{"kind":"param","paramId":"p"}}));assert_eq!(failure(&graph),"PCS_QUANTITY_MISMATCH");
}
#[test]fn s159_world_direction_whole_binding_and_retained_local(){
 let d=descriptor(Storage::Vec3,QuantityKind::WorldDirection);let mut g=Graph::default();param(&mut g,"direction",d.clone(),json!([1,0,0]),true);
 slot(&mut g,"node","direction",d.clone(),json!({"local":{"kind":"literal","value":[0,0,1]},"source":{"kind":"param","paramId":"direction"}}));
 assert_eq!(result(&g,"node","direction"),json!([1.0,0.0,0.0]));
 assert!(g.resolve(&BTreeMap::from([("direction".into(),json!([1,1,1]))]),1024).is_err());
 assert!(candidate_reference_component_descriptor(&d,Some("x")).is_err());
 let ep=Endpoint::new("node","direction");g.slots.get_mut(&ep).unwrap().control=control(json!({"local":{"kind":"literal","value":[0,0,1]},"source":{"kind":"components","items":{"x":{"kind":"param","paramId":"direction","component":"x"}}}}));assert_eq!(failure(&g),"PCS_COMPONENT_CONFLICT");
 g.slots.get_mut(&ep).unwrap().control.source=None;assert_eq!(result(&g,"node","direction"),json!([0.0,0.0,1.0]));
}

#[test]fn s187_public_port_namespace_preserves_maximum_declaration_id(){
 let id=format!("p_{}","a".repeat(62));let port=format!("p.{id}");assert!(valid_id(&id));assert!(!valid_id(&port));assert!(valid_port_id(&port));
 let mut g=Graph::default();slot(&mut g,"call",&port,scalar(),local(json!(0.25)));slot(&mut g,"observer","value",scalar(),json!({"local":{"kind":"literal","value":0.0},"source":{"kind":"input","nodeId":"call","portId":port}}));
 assert_eq!(result(&g,"observer","value"),json!(0.25));
 for bad in [format!("p.{id}a"),format!("q.{id}"),format!("p.{}","/".repeat(64))]{assert!(!valid_port_id(&bad));}
 assert!(valid_port_id(&format!("parameter:{id}")));
}
