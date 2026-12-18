//! Typed, bounded expression AST for parametric constructors.
//! No JavaScript execution, no arbitrary functions, no network/file access.
//! Coordinates are computed data; the expression tree is authoritative and immutable.
use serde_json::Value;
#[cfg(test)]
use serde_json::json;
use std::collections::BTreeMap;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Dimension{Scalar,Length,Angle}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Quantity{pub value:f64,pub dimension:Dimension}
impl Quantity{
 pub fn new(value:f64,dimension:Dimension)->Result<Self,String>{
  if !value.is_finite()||value.abs()>1e10{return Err("EXPR_VALUE_NONFINITE_OR_OVERFLOW".into())}
  Ok(Self{value,dimension})
 }
 pub fn length(value:f64)->Result<Self,String>{Self::new(value,Dimension::Length)}
 pub fn scalar(value:f64)->Result<Self,String>{Self::new(value,Dimension::Scalar)}
 pub fn from_envelope(envelope:&Value)->Result<Self,String>{
  let value=envelope.get("value").and_then(Value::as_f64).ok_or("EXPR_VALUE_NUMBER_REQUIRED")?;
  let dimension=match envelope.get("valueType").and_then(Value::as_str).ok_or("EXPR_TYPE_REQUIRED")?{
   "scalar"|"integer"=>Dimension::Scalar,"length"=>Dimension::Length,"angle"=>Dimension::Angle,_=>return Err("EXPR_UNSUPPORTED_TYPE".into()),
  };
  let unit=envelope.get("unit").and_then(Value::as_str).unwrap_or("");
  if (dimension==Dimension::Length&&unit!="mm")||(dimension==Dimension::Angle&&unit!="deg"){
   return Err("EXPR_UNIT_MISMATCH".into())
  }
  Self::new(value,dimension)
 }
}
// Single arity table shared by validation and evaluation. No arbitrary calls.
fn operation_arity(op:&str,extended:bool)->Option<usize>{
 if !extended&&!matches!(op,"add"|"sub"|"mul"|"div"|"neg"){return None;}
 Some(match op{
 "neg"|"abs"|"sqrt"|"floor"|"ceil"|"round"|"fract"|"sin"|"cos"|"log"|"exp"=>1,
 "add"|"sub"|"mul"|"div"|"min"|"max"|"pow"=>2,
 "clamp"|"mix"|"smoothstep"=>3,
 _=>return None,
})}
/// Canonical AST nodes: {const:number,type?:scalar|length|angle},
/// {input:string}, {op:<reviewed operation>,args:[...]}. The input namespace
/// is local to the receiving node; only declared input ports resolve names.
pub fn evaluate(value:&Value,inputs:&BTreeMap<String,Quantity>)->Result<Quantity,String>{evaluate_impl(value,inputs,false)}
/// Internal PCS math-node evaluation, same numeric engine; not Construction text grammar.
pub fn evaluate_math(value:&Value,inputs:&BTreeMap<String,Quantity>)->Result<Quantity,String>{evaluate_impl(value,inputs,true)}
fn evaluate_impl(value:&Value,inputs:&BTreeMap<String,Quantity>,extended:bool)->Result<Quantity,String>{
 // The public evaluator and saved-document validator must accept the same AST.
 // Reject malformed syntax before looking up or computing any value.
 validate_impl(value,extended)?;
 fn visit(expr:&Value,inputs:&BTreeMap<String,Quantity>,depth:u8,budget:&mut u32,extended:bool)->Result<Quantity,String>{
  if depth>32{return Err("EXPR_DEPTH_LIMIT".into())}
  *budget=budget.checked_sub(1).ok_or("EXPR_COMPLEXITY_LIMIT")?;
  let map=expr.as_object().ok_or("EXPR_AST_OBJECT_REQUIRED")?;
  if let Some(constant)=map.get("const"){
   let value=constant.as_f64().ok_or("EXPR_NUMBER_REQUIRED")?;
   let dim=match map.get("type").and_then(Value::as_str).unwrap_or("scalar"){
    "scalar"=>Dimension::Scalar,"length"=>Dimension::Length,"angle"=>Dimension::Angle,_=>return Err("EXPR_UNKNOWN_DIMENSION".into()),
   };return Quantity::new(value,dim)
  }
  if let Some(name)=map.get("input"){
   let q=inputs.get(name.as_str().ok_or("EXPR_INPUT_NAME_INVALID")?).copied().ok_or("EXPR_INPUT_MISSING")?;
   return Quantity::new(q.value,q.dimension)
  }
  let op=map.get("op").and_then(Value::as_str).ok_or("EXPR_OPERATION_MISSING")?;
  let args=map.get("args").and_then(Value::as_array).ok_or("EXPR_ARGUMENTS_MISSING")?;
  let arity=operation_arity(op,extended).ok_or("EXPR_UNKNOWN_OPERATION")?;
  if args.len()!=arity{return Err("EXPR_ARITY_INVALID".into())}
  let a=visit(&args[0],inputs,depth+1,budget,extended)?;
  let scalar=|q:Quantity|if q.dimension==Dimension::Scalar{Ok(q.value)}else{Err("EXPR_DIMENSION_MISMATCH".to_owned())};
  let same=|b:Quantity|if a.dimension==b.dimension{Ok(())}else{Err("EXPR_DIMENSION_MISMATCH".to_owned())};
  if arity==1 {
   let (value,dimension)=match op{
    "neg"=>(-a.value,a.dimension),"abs"=>(a.value.abs(),a.dimension),
    "sqrt"=>{let v=scalar(a)?;if v<0.{return Err("EXPR_DOMAIN_INVALID".into())}(v.sqrt(),Dimension::Scalar)},
    "log"=>{let v=scalar(a)?;if v<=0.{return Err("EXPR_DOMAIN_INVALID".into())}(v.ln(),Dimension::Scalar)},
    "exp"=>(scalar(a)?.exp(),Dimension::Scalar),
    "floor"=>(scalar(a)?.floor(),Dimension::Scalar),"ceil"=>(scalar(a)?.ceil(),Dimension::Scalar),
    "round"=>(scalar(a)?.round(),Dimension::Scalar),"fract"=>{let v=scalar(a)?;(v-v.floor(),Dimension::Scalar)},
    "sin"|"cos"=>{if a.dimension!=Dimension::Angle{return Err("EXPR_DIMENSION_MISMATCH".into())}let rad=a.value.to_radians();(if op=="sin"{rad.sin()}else{rad.cos()},Dimension::Scalar)},
    _=>unreachable!(),
   };return Quantity::new(value,dimension)
  }
  let b=visit(&args[1],inputs,depth+1,budget,extended)?;
  if arity==3 {
   let c=visit(&args[2],inputs,depth+1,budget,extended)?;
   let (value,dimension)=match op{
    "clamp"=>{same(b)?;same(c)?;if b.value>c.value{return Err("EXPR_DOMAIN_INVALID".into())}(a.value.clamp(b.value,c.value),a.dimension)},
    "mix"=>{same(b)?;let t=scalar(c)?;if !(0. ..=1.).contains(&t){return Err("EXPR_DOMAIN_INVALID".into())}(a.value*(1.-t)+b.value*t,a.dimension)},
    "smoothstep"=>{same(b)?;same(c)?;if b.value>=c.value{return Err("EXPR_DOMAIN_INVALID".into())}let t=((a.value-b.value)/(c.value-b.value)).clamp(0.,1.);(t*t*(3.-2.*t),Dimension::Scalar)},
    _=>unreachable!(),
   };return Quantity::new(value,dimension)
  }
  let dim=match op{
   "add"|"sub"|"min"|"max"=>{same(b)?;a.dimension},
   "pow"=>{scalar(a)?;scalar(b)?;Dimension::Scalar},
   "mul"=>match(a.dimension,b.dimension){(Dimension::Scalar,d)|(d,Dimension::Scalar)=>d,_=>return Err("EXPR_MULTIPLICATION_DIMENSION".into())},
   "div"=>{
    if b.value.abs()<1e-12{return Err("EXPR_DIVISION_BY_ZERO".into())}
    match(a.dimension,b.dimension){(d,Dimension::Scalar)=>d,(d,e)if d==e=>Dimension::Scalar,_=>return Err("EXPR_DIVISION_DIMENSION".into())}
   },
   _=>unreachable!(),
  };
  let value=match op{"add"=>a.value+b.value,"sub"=>a.value-b.value,"mul"=>a.value*b.value,"div"=>a.value/b.value,"min"=>a.value.min(b.value),"max"=>a.value.max(b.value),"pow"=>a.value.powf(b.value),_=>unreachable!()};
  Quantity::new(value,dim)
 }
 let mut budget=256;visit(value,inputs,0,&mut budget,extended)
}
/// Structural AST validation without resolving parameter values; safe for saved authoring state.
/// Runtime type checking remains evaluate() with the current pinned input environment.
pub fn validate_ast(ast:&Value)->Result<(),String>{validate_impl(ast,false)}
pub fn validate_math_ast(ast:&Value)->Result<(),String>{validate_impl(ast,true)}
fn validate_impl(ast:&Value,extended:bool)->Result<(),String>{
 fn visit(v:&Value,depth:usize,budget:&mut i32,extended:bool)->Result<(),String>{
  if depth>32{return Err("EXPR_DEPTH_LIMIT".into())}
  *budget-=1;if *budget<0{return Err("EXPR_COMPLEXITY_LIMIT".into())}
  let m=v.as_object().ok_or("EXPR_AST_OBJECT_REQUIRED")?;
  if let Some(c)=m.get("const"){
   if m.len()>2||m.keys().any(|k|k!="const"&&k!="type") {return Err("EXPR_AST_FIELDS_INVALID".into())}
   let n=c.as_f64().ok_or("EXPR_NUMBER_INVALID")?;
   if !n.is_finite()||n.abs()>1e10{return Err("EXPR_VALUE_NONFINITE_OR_OVERFLOW".into())}
   if let Some(t)=m.get("type"){if !matches!(t.as_str(),Some("scalar"|"length"|"angle")){return Err("EXPR_UNKNOWN_DIMENSION".into())}}
   return Ok(())
  }
  if let Some(input)=m.get("input"){
   if m.len()!=1||input.as_str().is_none_or(|s|s.trim().is_empty()){return Err("EXPR_INPUT_NAME_INVALID".into())}
   return Ok(())
  }
  if m.len()!=2||!m.contains_key("op")||!m.contains_key("args"){return Err("EXPR_AST_FIELDS_INVALID".into())}
  let op=m.get("op").and_then(Value::as_str).ok_or("EXPR_OPERATION_MISSING")?;
  let arity=operation_arity(op,extended).ok_or("EXPR_UNKNOWN_OPERATION")?;
  let args=m.get("args").and_then(Value::as_array).ok_or("EXPR_ARGUMENTS_MISSING")?;
  if args.len()!=arity{return Err("EXPR_ARITY_INVALID".into())}
  for a in args{visit(a,depth+1,budget,extended)?;}Ok(())
 }
 let mut budget=256;visit(ast,0,&mut budget,extended)
}

#[cfg(test)]mod tests{
 use super::*;
 #[test]fn dimensions_and_zero_guard(){
  let mut env=BTreeMap::new();env.insert("Length".into(),Quantity::length(60.).unwrap());
  let value=json!({"op":"div","args":[{"input":"Length"},{"const":2}]});
  assert_eq!(evaluate(&value,&env).unwrap(),Quantity::length(30.).unwrap());
  assert_eq!(evaluate(&json!({"op":"add","args":[{"input":"Length"},{"const":5}]}),&env).unwrap_err(),"EXPR_DIMENSION_MISMATCH");
  assert_eq!(evaluate(&json!({"op":"div","args":[{"input":"Length"},{"const":0}]}),&env).unwrap_err(),"EXPR_DIVISION_BY_ZERO");
  assert_eq!(evaluate(&json!({"input":"missing"}),&env).unwrap_err(),"EXPR_INPUT_MISSING");
 }
 #[test]fn arbitrary_coordinate_ast_changes_with_typed_inputs_without_rewrite(){
  let mut env=BTreeMap::new();env.insert("port_0004".into(),Quantity::length(60.).unwrap());
  let ast=json!({"op":"neg","args":[{"op":"div","args":[{"input":"port_0004"},{"const":2}]}]});
  let before=ast.clone();assert_eq!(evaluate(&ast,&env).unwrap().value,-30.);
  env.insert("port_0004".into(),Quantity::length(100.).unwrap());
  assert_eq!(evaluate(&ast,&env).unwrap().value,-50.);
  assert_eq!(ast,before);assert!(validate_ast(&ast).is_ok());
 }


 #[test]fn extended_typed_math_domains(){
  let env=BTreeMap::new();
  let l=|v:f64|json!({"const":v,"type":"length"});
  let n=|v:f64|json!({"const":v});
  let a=|v:f64|json!({"const":v,"type":"angle"});
  for (op,args,expected,dimension) in [
   ("abs",vec![l(-5.)],5.,Dimension::Length),("neg",vec![a(5.)],-5.,Dimension::Angle),
   ("min",vec![l(8.),l(3.)],3.,Dimension::Length),("max",vec![a(3.),a(8.)],8.,Dimension::Angle),
   ("clamp",vec![l(8.),l(0.),l(6.)],6.,Dimension::Length),("mix",vec![l(10.),l(30.),n(0.25)],15.,Dimension::Length),
   ("smoothstep",vec![n(0.5),n(0.),n(1.)],0.5,Dimension::Scalar),
   ("sin",vec![a(90.)],1.,Dimension::Scalar),("cos",vec![a(0.)],1.,Dimension::Scalar),
   ("sqrt",vec![n(9.)],3.,Dimension::Scalar),("pow",vec![n(2.),n(3.)],8.,Dimension::Scalar),
   ("fract",vec![n(-1.25)],0.75,Dimension::Scalar),("floor",vec![n(-1.25)],-2.,Dimension::Scalar),
   ("ceil",vec![n(-1.25)],-1.,Dimension::Scalar),("round",vec![n(-1.5)],-2.,Dimension::Scalar),
   ("log",vec![n(1.)],0.,Dimension::Scalar),("exp",vec![n(0.)],1.,Dimension::Scalar),
  ]{let ast=json!({"op":op,"args":args});assert!(validate_math_ast(&ast).is_ok());let got=evaluate_math(&ast,&env).unwrap();assert_eq!(got.dimension,dimension);assert!((got.value-expected).abs()<1e-12,"{op}");}
  for (op,args) in [("min",vec![l(1.),a(2.)]),("sin",vec![n(90.)]),("sqrt",vec![n(-1.)]),("pow",vec![n(-1.),n(0.5)]),("log",vec![n(0.)]),("exp",vec![n(100.)]),("clamp",vec![n(0.),n(2.),n(1.)]),("mix",vec![n(0.),n(1.),n(2.)]),("smoothstep",vec![n(0.),n(1.),n(1.)])]{let ast=json!({"op":op,"args":args});assert!(validate_math_ast(&ast).is_ok());assert!(evaluate_math(&ast,&env).is_err(),"{op}");}
  assert!(validate_math_ast(&json!({"op":"clamp","args":[n(1.),n(2.)]})).is_err());
  let extended=json!({"op":"sin","args":[a(90.)]});assert!(validate_ast(&extended).is_err());assert!(evaluate(&extended,&env).is_err());
 }

}
