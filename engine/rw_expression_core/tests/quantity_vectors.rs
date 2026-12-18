use rw_expression_core::{Dimension,Quantity,evaluate,validate_ast};
use serde_json::Value;
use std::collections::BTreeMap;
fn dim(s:&str)->Dimension{match s{"scalar"=>Dimension::Scalar,"length"=>Dimension::Length,"angle"=>Dimension::Angle,_=>panic!("fixture dimension")}}
fn quantity(v:&Value)->Quantity{Quantity::new(v["value"].as_f64().unwrap(),dim(v["type"].as_str().unwrap())).unwrap()}
#[test]
fn shared_quantity_vectors(){
 let vectors:Vec<Value>=serde_json::from_str(include_str!("../resources/quantity_v1_vectors.json")).unwrap();
 for v in vectors{let id=v["id"].as_str().unwrap();validate_ast(&v["ast"]).unwrap();let env:BTreeMap<String,Quantity>=v["inputs"].as_object().unwrap().iter().map(|(key,value)|(key.clone(),quantity(value))).collect();let result=evaluate(&v["ast"],&env);if let Some(e)=v["error"].as_str(){assert_eq!(result.unwrap_err(),e,"{id}");}else{assert_eq!(result.unwrap(),quantity(&v["expected"]),"{id}");}}
}

#[test]
fn s180_ast_validation_and_evaluation_share_strict_shape(){
 use rw_expression_core::{evaluate_math,validate_math_ast};
 use serde_json::json;
 let env=BTreeMap::from([(String::from("x"),Quantity::scalar(2.).unwrap())]);
 for (ast,code) in [
  (json!({"const":1,"input":"x"}),"EXPR_AST_FIELDS_INVALID"),
  (json!({"const":1,"type":null}),"EXPR_UNKNOWN_DIMENSION"),
  (json!({"const":1,"type":7}),"EXPR_UNKNOWN_DIMENSION"),
  (json!({"const":1,"type":"unknown"}),"EXPR_UNKNOWN_DIMENSION"),
  (json!({"input":"x","extra":true}),"EXPR_INPUT_NAME_INVALID"),
  (json!({"input":" "}),"EXPR_INPUT_NAME_INVALID"),
  (json!({"op":"add","args":[{"const":1},{"const":2}],"extra":true}),"EXPR_AST_FIELDS_INVALID"),
  (json!({"op":"add","args":[{"const":1},{"const":2,"type":false}]}),"EXPR_UNKNOWN_DIMENSION"),
 ] {
  assert_eq!(validate_ast(&ast).unwrap_err(),code);
  assert_eq!(evaluate(&ast,&env).unwrap_err(),code);
  assert_eq!(validate_math_ast(&ast).unwrap_err(),code);
  assert_eq!(evaluate_math(&ast,&env).unwrap_err(),code);
 }
 assert_eq!(evaluate(&json!({"const":2}),&env).unwrap(),Quantity::scalar(2.).unwrap());
 let expr=json!({"op":"sin","args":[{"const":90,"type":"angle"}]});
 assert!(evaluate(&expr,&env).is_err());
 assert_eq!(evaluate_math(&expr,&env).unwrap(),Quantity::scalar(1.).unwrap());
}
#[test]
fn s180_public_input_environment_cannot_bypass_quantity_domain(){
 use serde_json::json;
 for v in [f64::NAN,f64::INFINITY,1e11] {
  let env=BTreeMap::from([(String::from("x"),Quantity{value:v,dimension:Dimension::Scalar})]);
  assert_eq!(evaluate(&json!({"input":"x"}),&env).unwrap_err(),"EXPR_VALUE_NONFINITE_OR_OVERFLOW");
 }
}
