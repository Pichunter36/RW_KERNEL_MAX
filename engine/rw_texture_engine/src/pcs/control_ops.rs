//! Candidate authoring-only Uniform operators. They use the same PCS resolver
//! and quantity AST as expressions; no spatial kernel and no second evaluator.
use super::*;
use serde_json::json;

/// Explicit authoring field output of a single Value node. No implicit U→F.
/// The field is lowered only when a spatial link consumes this port.
pub(super) fn value_field(op:&str)->Option<(&'static str,&'static str)> {
    match op {
        "control.number@1"=>Some(("field.constant.float@1","F.float")),
        "control.color@1"=>Some(("field.constant.color3@1","F.color3")),
        "control.vector2@1"=>Some(("field.constant.vec2@1","F.vec2")),
        "control.vector3@1"=>Some(("field.constant.vec3@1","F.vec3")),
        "control.color4@1"=>Some(("field.constant.color4@1","F.color4")),
        "control.mask@1"=>Some(("mask.constant@1","F.mask")),
        _=>None,
    }
}
/// Exact Output-domain admission. The existing encoding is a Bake target,
/// not a requirement to allocate a raster. Only dimensionless scalar and
/// linear RGB are qualified here; height, mask, normal and other quantities
/// must retain their own semantic contracts.
pub(super) fn direct_output_specs(op:&str)->Vec<(&'static str,&'static str)> {
    output_descriptor(op).map(|d|direct_output_specs_for(d.storage,d.quantity)).unwrap_or_default()
}
pub(super) fn direct_output_specs_for(storage:Storage,quantity:QuantityKind)->Vec<(&'static str,&'static str)> {
    match (storage,quantity) {
        (Storage::Float,QuantityKind::Scalar)=>vec![("roughness","data8.r"),("metalness","data8.r"),("coat","data8.r"),("ao","data8.r"),("data","data8.r"),("data","data16.r"),("ao","data16.r")],
        (Storage::Color3,QuantityKind::LinearColor)=>vec![("baseColor","srgb8.rgb"),("emissionColor","srgb8.rgb"),("color","srgb8.rgb")],
        _=>vec![],
    }
}
pub(super) fn direct_output_field(op:&str,semantic:&str,encoding:&str)->Option<&'static str> {
    if !direct_output_specs(op).iter().any(|(s,e)|*s==semantic&&*e==encoding){return None;}
    match crate::output_field_type(semantic,encoding)? {
        "F.float"=>Some("field.constant.float@1"),
        "F.color3"=>Some("field.constant.color3@1"),
        _=>None,
    }
}
pub(super) const RESULT: &str = "pcs.internal.result";
fn desc(storage: Storage, quantity: QuantityKind, default: Value) -> Descriptor {
    Descriptor { storage, quantity, default: Some(default), min: None, max: None }
}
fn scalar(q: QuantityKind, default: f64) -> Descriptor { desc(Storage::Float, q, json!(default)) }
fn identity(op: &str) -> Option<Descriptor> {
    use QuantityKind as Q; use Storage as S;
    Some(match op {
        "control.number@1" => scalar(Q::Scalar, 0.),
        "control.length@1" => scalar(Q::Length, 20.),
        "control.angle@1" => scalar(Q::Angle, 0.),
        "control.integer@1" => desc(S::Integer, Q::Count, json!(1)),
        "control.boolean@1" => desc(S::Boolean, Q::Boolean, json!(false)),
        "control.vector2@1" => desc(S::Vec2, Q::Scalar, json!([0,0])),
        "control.vector3@1" => desc(S::Vec3, Q::Scalar, json!([0,0,0])),
        "control.color@1" => desc(S::Color3, Q::LinearColor, json!([0.5,0.5,0.5])),
        "control.color4@1" => desc(S::Color4, Q::LinearColor, json!([0.5,0.5,0.5,1])),
        "control.mask@1" => desc(S::Float, Q::Coverage, json!(1)),
        _ => return None,
    })
}
// Explicit variant IDs; a wire never chooses a new variant by inspecting values.
fn arithmetic(op: &str) -> Option<(&'static str, QuantityKind, QuantityKind, QuantityKind)> {
    use QuantityKind as Q;
    Some(match op {
        "control.add.scalar@1" => ("add", Q::Scalar, Q::Scalar, Q::Scalar),
        "control.sub.scalar@1" => ("sub", Q::Scalar, Q::Scalar, Q::Scalar),
        "control.mul.scalar@1" => ("mul", Q::Scalar, Q::Scalar, Q::Scalar),
        "control.div.scalar@1" => ("div", Q::Scalar, Q::Scalar, Q::Scalar),
        "control.add.length@1" => ("add", Q::Length, Q::Length, Q::Length),
        "control.sub.length@1" => ("sub", Q::Length, Q::Length, Q::Length),
        "control.mul.lengthScalar@1" => ("mul", Q::Length, Q::Scalar, Q::Length),
        "control.div.lengthScalar@1" => ("div", Q::Length, Q::Scalar, Q::Length),
        "control.div.lengthLength@1" => ("div", Q::Length, Q::Length, Q::Scalar),
        "control.add.angle@1" => ("add", Q::Angle, Q::Angle, Q::Angle),
        "control.sub.angle@1" => ("sub", Q::Angle, Q::Angle, Q::Angle),
        _ => return None,
    })
}
// Extra reviewed Uniform signatures. Port order is AST argument order. The
// generated UI projection reads this same table (including safe defaults).
fn extended_math(op:&str)->Option<(&'static str,&'static [(&'static str,QuantityKind,f64)],QuantityKind)>{
    use QuantityKind as Q;
    Some(match op {
        "control.neg.scalar@1" => ("neg", &[("value", Q::Scalar, 0.)], Q::Scalar),
        "control.abs.scalar@1" => ("abs", &[("value", Q::Scalar, 0.)], Q::Scalar),
        "control.min.scalar@1" => ("min", &[("a", Q::Scalar, 0.), ("b", Q::Scalar, 1.)], Q::Scalar),
        "control.max.scalar@1" => ("max", &[("a", Q::Scalar, 0.), ("b", Q::Scalar, 1.)], Q::Scalar),
        "control.clamp.scalar@1" => ("clamp", &[("value", Q::Scalar, 0.), ("min", Q::Scalar, 0.), ("max", Q::Scalar, 1.)], Q::Scalar),
        "control.mix.scalar@1" => ("mix", &[("a", Q::Scalar, 0.), ("b", Q::Scalar, 1.), ("t", Q::Scalar, 0.5)], Q::Scalar),
        "control.smoothstep.scalar@1" => ("smoothstep", &[("value", Q::Scalar, 0.), ("min", Q::Scalar, 0.), ("max", Q::Scalar, 1.)], Q::Scalar),
        "control.neg.length@1" => ("neg", &[("value", Q::Length, 0.)], Q::Length),
        "control.abs.length@1" => ("abs", &[("value", Q::Length, 0.)], Q::Length),
        "control.min.length@1" => ("min", &[("a", Q::Length, 0.), ("b", Q::Length, 1.)], Q::Length),
        "control.max.length@1" => ("max", &[("a", Q::Length, 0.), ("b", Q::Length, 1.)], Q::Length),
        "control.clamp.length@1" => ("clamp", &[("value", Q::Length, 0.), ("min", Q::Length, 0.), ("max", Q::Length, 1.)], Q::Length),
        "control.mix.length@1" => ("mix", &[("a", Q::Length, 0.), ("b", Q::Length, 1.), ("t", Q::Scalar, 0.5)], Q::Length),
        "control.smoothstep.length@1" => ("smoothstep", &[("value", Q::Length, 0.), ("min", Q::Length, 0.), ("max", Q::Length, 1.)], Q::Scalar),
        "control.neg.angle@1" => ("neg", &[("value", Q::Angle, 0.)], Q::Angle),
        "control.abs.angle@1" => ("abs", &[("value", Q::Angle, 0.)], Q::Angle),
        "control.min.angle@1" => ("min", &[("a", Q::Angle, 0.), ("b", Q::Angle, 1.)], Q::Angle),
        "control.max.angle@1" => ("max", &[("a", Q::Angle, 0.), ("b", Q::Angle, 1.)], Q::Angle),
        "control.clamp.angle@1" => ("clamp", &[("value", Q::Angle, 0.), ("min", Q::Angle, 0.), ("max", Q::Angle, 1.)], Q::Angle),
        "control.mix.angle@1" => ("mix", &[("a", Q::Angle, 0.), ("b", Q::Angle, 1.), ("t", Q::Scalar, 0.5)], Q::Angle),
        "control.smoothstep.angle@1" => ("smoothstep", &[("value", Q::Angle, 0.), ("min", Q::Angle, 0.), ("max", Q::Angle, 1.)], Q::Scalar),
        "control.sqrt.scalar@1" => ("sqrt", &[("value", Q::Scalar, 0.)], Q::Scalar),
        "control.floor.scalar@1" => ("floor", &[("value", Q::Scalar, 0.)], Q::Scalar),
        "control.ceil.scalar@1" => ("ceil", &[("value", Q::Scalar, 0.)], Q::Scalar),
        "control.round.scalar@1" => ("round", &[("value", Q::Scalar, 0.)], Q::Scalar),
        "control.fract.scalar@1" => ("fract", &[("value", Q::Scalar, 0.)], Q::Scalar),
        "control.log.scalar@1" => ("log", &[("value", Q::Scalar, 1.)], Q::Scalar),
        "control.exp.scalar@1" => ("exp", &[("value", Q::Scalar, 0.)], Q::Scalar),
        "control.pow.scalar@1" => ("pow", &[("a", Q::Scalar, 1.), ("b", Q::Scalar, 2.)], Q::Scalar),
        "control.sin.angle@1" => ("sin", &[("value", Q::Angle, 0.)], Q::Scalar),
        "control.cos.angle@1" => ("cos", &[("value", Q::Angle, 0.)], Q::Scalar),
        "control.mul.angleScalar@1" => ("mul", &[("a", Q::Angle, 1.), ("b", Q::Scalar, 1.)], Q::Angle),
        "control.div.angleScalar@1" => ("div", &[("a", Q::Angle, 1.), ("b", Q::Scalar, 1.)], Q::Angle),
        "control.div.angleAngle@1" => ("div", &[("a", Q::Angle, 1.), ("b", Q::Angle, 1.)], Q::Scalar),
        _=>return None,
    })
}
// Stable catalog for the authoring palette; defaults are derived from the same
// descriptors used by insert(), never supplied by the UI.
pub(super) const CONTROL_OP_IDS: &[&str] = &[
    "control.number@1", "control.length@1", "control.angle@1", "control.integer@1",
    "control.boolean@1", "control.vector2@1", "control.vector3@1", "control.color@1",
    "control.color4@1", "control.mask@1",
    "control.add.scalar@1", "control.sub.scalar@1", "control.mul.scalar@1", "control.div.scalar@1",
    "control.add.length@1", "control.sub.length@1", "control.mul.lengthScalar@1", "control.div.lengthScalar@1",
    "control.div.lengthLength@1", "control.add.angle@1", "control.sub.angle@1",
    "control.neg.scalar@1",
    "control.abs.scalar@1",
    "control.min.scalar@1",
    "control.max.scalar@1",
    "control.clamp.scalar@1",
    "control.mix.scalar@1",
    "control.smoothstep.scalar@1",
    "control.neg.length@1",
    "control.abs.length@1",
    "control.min.length@1",
    "control.max.length@1",
    "control.clamp.length@1",
    "control.mix.length@1",
    "control.smoothstep.length@1",
    "control.neg.angle@1",
    "control.abs.angle@1",
    "control.min.angle@1",
    "control.max.angle@1",
    "control.clamp.angle@1",
    "control.mix.angle@1",
    "control.smoothstep.angle@1",
    "control.sqrt.scalar@1",
    "control.floor.scalar@1",
    "control.ceil.scalar@1",
    "control.round.scalar@1",
    "control.fract.scalar@1",
    "control.log.scalar@1",
    "control.exp.scalar@1",
    "control.pow.scalar@1",
    "control.sin.angle@1",
    "control.cos.angle@1",
    "control.mul.angleScalar@1",
    "control.div.angleScalar@1",
    "control.div.angleAngle@1",
];
fn arithmetic_input(operation:&str,quantity:QuantityKind)->Descriptor{
    scalar(quantity,if matches!(operation,"mul"|"div"){1.}else{0.})
}
pub(super) fn default_node(node:&str,op:&str)->Result<Value>{
    if !CONTROL_OP_IDS.contains(&op){return Err(error("PCS_OPERATOR_PENDING","/nodes","unknown Control variant"));}
    // Local::Default is resolved from insert() descriptors, including nonzero divisors.
    let local=json!({"control":{"local":{"kind":"default"}}});
    let inputs:serde_json::Map<String,Value>=input_descriptors(op).into_iter().map(|(port,_)|(port.to_owned(),local.clone())).collect();
    Ok(json!({"id":node,"op":op,"inputs":inputs}))
}
/// Native insertion offers for the wire-origin authoring search.
pub(super) fn input_descriptors(op:&str)->Vec<(&'static str,Descriptor)>{
    if let Some(d)=identity(op){vec![("value",d)]}
    else if let Some((operation,a,b,_))=arithmetic(op){vec![("a",arithmetic_input(operation,a)),("b",arithmetic_input(operation,b))]}
    else if let Some((_,inputs,_))=extended_math(op){inputs.iter().map(|(port,q,v)|(*port,scalar(*q,*v))).collect()}
    else{vec![]}
}
/// Native output declarations for reverse wire-origin insertion.
pub(super) fn output_descriptor(op:&str)->Option<Descriptor>{
    identity(op).or_else(||arithmetic(op).map(|(_,_,_,out)|scalar(out,0.))).or_else(||extended_math(op).map(|(_,_,out)|scalar(out,0.)))
}
/// `inputs` contains only actual, persisted control inputs. The arithmetic
/// result is an ephemeral slot reachable exclusively via the declared `out`.
/// Domain adapters must not admit an authored Input reference to RESULT.
// An authored Value identity may retain a module input descriptor. Storage and
// quantity are owned by the operator; only default and bounds are declared.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ValueDescriptor { default: Value, min: Option<Value>, max: Option<Value> }

pub(super) fn insert(graph: &mut Graph, node: &str, op: &str, inputs: BTreeMap<String, Control>) -> Result<BTreeSet<Endpoint>> {
    insert_with_descriptor(graph,node,op,inputs,None)
}
pub(super) fn insert_with_descriptor(graph: &mut Graph, node: &str, op: &str, mut inputs: BTreeMap<String, Control>, authored: Option<ValueDescriptor>) -> Result<BTreeSet<Endpoint>> {
    let path = format!("/nodes/{node}");
    let mut visible = BTreeSet::new();
    let mut add = |port: &str, descriptor: Descriptor| -> Result<()> {
        let control = inputs.remove(port).ok_or_else(|| error("PCS_SOURCE_MISSING", &path, format!("missing {port}")))?;
        let ep = Endpoint::new(node, port);
        visible.insert(ep.clone());
        graph.slots.insert(ep, Slot { descriptor, control });
        Ok(())
    };
    if let Some(mut d) = identity(op) {
        if let Some(a)=authored {
            d.default=Some(a.default);d.min=a.min;d.max=a.max;
            d.check(&path)?;
            d.check_value(d.default.as_ref().expect("authored default"),&path)?;
        }
        add("value", d)?;
        graph.outputs.insert(Endpoint::new(node, "out"), Endpoint::new(node, "value"));
    } else if let Some((operation,out)) = arithmetic(op).map(|(operation,_,_,out)|(operation,out)).or_else(||extended_math(op).map(|(operation,_,out)|(operation,out))) {
        if authored.is_some(){return Err(error("PCS_CONSTRAINT",&path,"valueDescriptor is permitted only on identity Value nodes"));}
        let descriptors=input_descriptors(op);
        let ports=descriptors.iter().map(|(port,_)|*port).collect::<Vec<_>>();
        for (port,descriptor) in descriptors{add(port,descriptor)?;}
        let endpoint = Endpoint::new(node, RESULT);
        let refs = ports.iter().map(|port| ((*port).into(), Reference::Input { node_id: node.into(), port_id: (*port).into(), component: None })).collect();
        let args=ports.iter().map(|port|json!({"input":port})).collect::<Vec<_>>();
        graph.slots.insert(endpoint.clone(), Slot {
            descriptor: Descriptor { default: None, ..scalar(out, 0.) },
            control: Control { local: Local::Default {}, source: Some(Source::Expr {
                language: "rw.quantity.ast/1".into(), ast: json!({"op":operation,"args":args}), refs,
            }) },
        });
        graph.outputs.insert(Endpoint::new(node, "out"), endpoint);
    } else { return Err(error("PCS_OPERATOR_PENDING", &path, "unknown or unreviewed Uniform operator")); }
    if !inputs.is_empty() { return Err(error("PCS_TYPE_MISMATCH", &path, "unknown control input")); }
    Ok(visible)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn local(value: Value) -> Control { Control{local:Local::Literal{value},source:None} }
    #[test]
    fn identity_variants_preserve_typed_value() {
        for (op,value) in [
            ("control.number@1",json!(0.25)),("control.length@1",json!(20)),
            ("control.angle@1",json!(45)),("control.integer@1",json!(7)),
            ("control.boolean@1",json!(true)),("control.vector2@1",json!([1,2])),
            ("control.vector3@1",json!([1,2,3])),("control.color@1",json!([0.25,0.5,1])),
            ("control.color4@1",json!([0.25,0.5,1,0.75])),("control.mask@1",json!(0.75)),
        ] {
            let mut g=Graph::default();insert(&mut g,"n",op,BTreeMap::from([("value".into(),local(value.clone()))])).unwrap();
            let result=g.resolve(&BTreeMap::new(),1024).unwrap();
            let expected=identity(op).unwrap().check_value(&value,"test").unwrap();
            let expected=if expected.len()==1{expected[0].clone()}else{Value::Array(expected)};
            assert_eq!(result[&g.outputs[&Endpoint::new("n","out")]],expected);
        }
    }
    #[test]
    fn every_arithmetic_variant_uses_typed_ast() {
        for (op,expected) in [
            ("control.add.scalar@1",10.),("control.sub.scalar@1",6.),("control.mul.scalar@1",16.),("control.div.scalar@1",4.),
            ("control.add.length@1",10.),("control.sub.length@1",6.),("control.mul.lengthScalar@1",16.),("control.div.lengthScalar@1",4.),("control.div.lengthLength@1",4.),
            ("control.add.angle@1",10.),("control.sub.angle@1",6.),
        ] {
            let mut g=Graph::default();insert(&mut g,"n",op,BTreeMap::from([("a".into(),local(json!(8))),("b".into(),local(json!(2)))] )).unwrap();
            let out=g.outputs[&Endpoint::new("n","out")].clone();
            assert_eq!(g.resolve(&BTreeMap::new(),1024).unwrap()[&out].as_f64(),Some(expected));
        }
        let mut g=Graph::default();insert(&mut g,"n","control.div.scalar@1",BTreeMap::from([("a".into(),local(json!(8))),("b".into(),local(json!(0)))] )).unwrap();
        assert_eq!(g.resolve(&BTreeMap::new(),1024).unwrap_err().code,"PCS_EXPRESSION_INVALID");
    }
    #[test]
    fn extended_math_defaults_and_typed_outputs(){
        for &op in CONTROL_OP_IDS {
            if extended_math(op).is_none(){continue;}
            let mut g=Graph::default();
            let inputs=input_descriptors(op).into_iter().map(|(p,_)|(p.into(),Control{local:Local::Default{},source:None})).collect();
            insert(&mut g,"n",op,inputs).unwrap();
            let out=&g.outputs[&Endpoint::new("n","out")];
            assert_eq!(g.slots[out].descriptor.quantity,output_descriptor(op).unwrap().quantity);
            assert!(g.resolve(&BTreeMap::new(),1024).is_ok(),"{op}");
        }
        let mut g=Graph::default();insert(&mut g,"n","control.clamp.length@1",BTreeMap::from([("value".into(),local(json!(80))), ("min".into(),local(json!(5))), ("max".into(),local(json!(25)))])).unwrap();
        let out=&g.outputs[&Endpoint::new("n","out")];assert_eq!(g.resolve(&BTreeMap::new(),1024).unwrap()[out].as_f64(),Some(25.));
    }

    #[test]
    fn s181_every_extended_control_has_nondefault_numerical_oracle() {
        let mut tested = BTreeSet::new();
        let mut check = |op: &str, values: &[f64], expected: f64| {
            let descriptors = input_descriptors(op);
            assert_eq!(descriptors.len(), values.len(), "{op}");
            let inputs = descriptors.into_iter().zip(values.iter()).map(|((port, _), v)| (port.into(), local(json!(v)))).collect();
            let mut graph = Graph::default();
            insert(&mut graph, "n", op, inputs).unwrap();
            let output = &graph.outputs[&Endpoint::new("n", "out")];
            let actual = graph.resolve(&BTreeMap::new(), 1024).unwrap()[output].as_f64().unwrap();
            assert!((actual - expected).abs() <= 1e-9, "{op}: {actual} != {expected}");
            assert!(tested.insert(op.to_owned()), "duplicate oracle {op}");
        };
        for quantity in ["scalar", "length", "angle"] {
            for (operation, values, expected) in [
                ("neg", &[-8.0][..], 8.0), ("abs", &[-8.0][..], 8.0),
                ("min", &[7.0, 3.0][..], 3.0), ("max", &[7.0, 3.0][..], 7.0),
                ("clamp", &[12.0, 2.0, 8.0][..], 8.0),
                ("mix", &[2.0, 10.0, 0.25][..], 4.0),
                ("smoothstep", &[4.0, 2.0, 10.0][..], 0.15625),
            ] {
                check(&format!("control.{operation}.{quantity}@1"), values, expected);
            }
        }
        for (op, values, expected) in [
            ("control.sqrt.scalar@1", &[9.0][..], 3.0),
            ("control.floor.scalar@1", &[-1.25][..], -2.0),
            ("control.ceil.scalar@1", &[-1.25][..], -1.0),
            ("control.round.scalar@1", &[-1.5][..], -2.0),
            ("control.fract.scalar@1", &[-1.25][..], 0.75),
            ("control.log.scalar@1", &[std::f64::consts::E][..], 1.0),
            ("control.exp.scalar@1", &[1.0][..], std::f64::consts::E),
            ("control.pow.scalar@1", &[3.0, 2.0][..], 9.0),
            ("control.sin.angle@1", &[30.0][..], 0.5),
            ("control.cos.angle@1", &[60.0][..], 0.5),
            ("control.mul.angleScalar@1", &[30.0, 2.0][..], 60.0),
            ("control.div.angleScalar@1", &[60.0, 2.0][..], 30.0),
            ("control.div.angleAngle@1", &[60.0, 15.0][..], 4.0),
        ] { check(op, values, expected); }
        let expected = CONTROL_OP_IDS.iter().filter(|op| extended_math(op).is_some()).map(|op| (*op).to_owned()).collect::<BTreeSet<_>>();
        assert_eq!(tested, expected);
    }

}
