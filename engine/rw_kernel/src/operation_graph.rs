//! S3.3 typed, provider-dispatched construction graph.
//! Graph and data ports are intentionally independent of Mesh/WebGL/Tauri.
//! Unknown operation nodes are preserved as data; execution requires their provider.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub const GEOMETRY_DATA: &str = "rw.data.geometry.source";
pub const SOURCE: &str = "rw.operation.object.geometry";
pub const SCALE: &str = "rw.operation.geometry.dimension_scale";
pub const OUTPUT: &str = "rw.operation.output.geometry";
pub const BUILTIN_PROVIDER: &str = "rw.provider.operations.geometry";
pub const PROFILE_DATA: &str = "rw.data.profile.polyline_rz";
/// Independent semantic profile, prior to a generator-specific interpretation.
pub const PROFILE2D_DATA:&str="rw.data.profile.2d";
pub const PROFILE2D_SOURCE:&str="rw.operation.profile.2d";
pub const PATH2D_DATA:&str="rw.data.path.2d";
pub const PATH2D_SOURCE:&str="rw.operation.path.2d";
pub const PROFILE2D_TO_RZ:&str="rw.operation.profile.convert.rz";
pub const REVOLVE: &str = "rw.operation.geometry.revolve";
pub const EXTRUDE: &str = "rw.operation.geometry.extrude";
pub const SWEEP_2D: &str = "rw.operation.geometry.sweep";
pub const PROFILE_PROVIDER: &str = "rw.provider.operations.profile";
pub const BODY_SET_DATA: &str = crate::body_set::BODY_SET_DATA;
pub const BODY_DATA:&str="rw.data.geometry.body";
pub const MAKE_BODY:&str="rw.operation.body.make";
pub const TRANSFORM_BODY:&str="rw.operation.body.transform";
pub const BODY_PROVIDER:&str="rw.provider.operations.body";
pub const OUTPUT_PROVIDER:&str="rw.provider.operations.output";
pub const PARAMETER_NODE:&str="rw.operation.input.parameter";
pub const PARAMETER_PROVIDER:&str="rw.provider.operations.parameter";
pub const PARAM_VALUE_TYPE:&str="rw.data.parameter.typed";
// 0.5: native parametric 3D primitives are ordinary typed graph source operations.
pub const PRIMITIVE_PLANE:&str="rw.operation.primitive.plane";
pub const PRIMITIVE_BOX:&str="rw.operation.primitive.box";
pub const PRIMITIVE_CYLINDER:&str="rw.operation.primitive.cylinder";
pub const PRIMITIVE_SPHERE:&str="rw.operation.primitive.sphere";
pub const PRIMITIVE_ELLIPSOID:&str="rw.operation.primitive.ellipsoid";
pub const PRIMITIVE_FRUSTUM:&str="rw.operation.primitive.frustum";
pub const PRIMITIVE_TORUS:&str="rw.operation.primitive.torus";
pub const PRIMITIVE_HEMISPHERE:&str="rw.operation.primitive.hemisphere";
pub const PRIMITIVE_SPHERICAL_CAP:&str="rw.operation.primitive.spherical_cap";
pub const PRIMITIVE_CAPSULE:&str="rw.operation.primitive.capsule";
pub const PRIMITIVE_PRISM_N:&str="rw.operation.primitive.prism_n";
pub const PRIMITIVE_FRUSTUM_N:&str="rw.operation.primitive.frustum_n";
pub const PRIMITIVE_WEDGE:&str="rw.operation.primitive.wedge";
pub const PRIMITIVE_TETRAHEDRON:&str="rw.operation.primitive.tetrahedron";
pub const PRIMITIVE_OCTAHEDRON:&str="rw.operation.primitive.octahedron";
pub const PRIMITIVE_DODECAHEDRON:&str="rw.operation.primitive.dodecahedron";
pub const PRIMITIVE_ICOSAHEDRON:&str="rw.operation.primitive.icosahedron";
pub const PRIMITIVE_ICOSPHERE:&str="rw.operation.primitive.icosphere";
pub const PRIMITIVE_PROVIDER:&str="rw.provider.operations.primitives";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PortDescriptor { pub id: String, pub type_id: String }
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParameterDescriptor {
    pub id: String, pub label: String, pub kind: String,
    pub default_value: Value, pub min: Option<f64>, pub max: Option<f64>,
    #[serde(default,skip_serializing_if="Option::is_none")] pub value_type:Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationDescriptor {
    pub operation_id: String, pub provider_id: String, pub label: String,
    pub category: String, pub inputs: Vec<PortDescriptor>, pub outputs: Vec<PortDescriptor>,
    pub parameters: Vec<ParameterDescriptor>, pub available: bool,
    #[serde(default)] pub dynamic_inputs:Vec<crate::node_contract::PortGroup>,
    #[serde(default)] pub optional_inputs:Vec<PortDescriptor>,
    #[serde(default)] pub menu_path:Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationProviderDescriptor {
    pub provider_id: String, pub label: String, pub version: String,
    pub operations: Vec<OperationDescriptor>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationRegistrySnapshot {
    pub revision: u64, pub operations: Vec<OperationDescriptor>,
    pub providers: Vec<OperationProviderStatus>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationProviderStatus {pub provider_id:String, pub enabled:bool}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OperationNode {
    pub id: String, pub operation_id: String,
    #[serde(default)] pub parameters: Value,
    #[serde(default)] pub position: [f32; 2],
    #[serde(flatten, default)] pub extensions: BTreeMap<String, Value>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Connection {pub from_node:String, pub from_port:String, pub to_node:String, pub to_port:String}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OperationGraph {
    #[serde(default)] pub nodes: Vec<OperationNode>,
    #[serde(default)] pub connections: Vec<Connection>,
    #[serde(default)] pub output_node: String,
    #[serde(default)] pub dynamic_ports: Vec<crate::node_contract::PortInstance>,
    #[serde(default)] pub next_dynamic_port_id:u32,
    #[serde(default)] pub interface_parameters:Vec<crate::graph_parameters::GraphParameter>,
    #[serde(default)] pub next_parameter_id:u32,
    #[serde(flatten, default)] pub extensions: BTreeMap<String, Value>,
}
impl OperationGraph {
    /// H1 is composed of ordinary source, parameter and Sweep nodes; the fixture
    /// is shared with the JS graph preview, not a dedicated handle geometry algorithm.
    pub fn handle_default()->Self {
        serde_json::from_str(include_str!("../../../doc/EXAMPLES/RW_HANDLE_H1_CONSTRUCTION_GRAPH_0_1.json"))
          .expect("H1 default Construction Graph fixture")
    }
    pub fn geometry_default() -> Self {
        Self {nodes:vec![
            OperationNode{id:"source".into(),operation_id:SOURCE.into(),parameters:json!({}),position:[36.,48.],extensions:BTreeMap::new()},
            OperationNode{id:"output".into(),operation_id:OUTPUT.into(),parameters:json!({}),position:[420.,48.],extensions:BTreeMap::new()},
        ],connections:vec![Connection{from_node:"source".into(),from_port:"geometry".into(),to_node:"output".into(),to_port:"port_0001".into()}],
        output_node:"output".into(),dynamic_ports:vec![crate::node_contract::PortInstance::primary("output")],next_dynamic_port_id:2,interface_parameters:vec![],next_parameter_id:1,extensions:BTreeMap::new()}
    }
    /// F0.1: Quick Create owns its local fields. Public parameter metadata is a
    /// view on those fields, not a separate upstream Parameter node or value.
    pub fn primitive_default(operation_id:&str)->Result<Self,String>{
        let definition=crate::primitive_definition_registry::by_operation(operation_id)
            .ok_or("PRIMITIVE_OPERATION_UNSUPPORTED")?;
        let fields:Vec<(&str,f64)>=definition.fields.iter().map(|f|(f.id.as_str(),f.initial)).collect();
        let mut graph=Self::geometry_default();
        graph.nodes.retain(|node|node.id=="output");graph.connections.clear();
        let mut params=fields.iter().map(|(field,value)|((*field).to_string(),json!(value))).collect::<serde_json::Map<String,Value>>();
        for extra in &definition.extra_parameters{params.insert(extra.id.clone(),extra.default_value.clone());}
        graph.nodes.push(OperationNode{id:"primitive".into(),operation_id:operation_id.into(),parameters:Value::Object(params),position:[200.,80.],extensions:BTreeMap::new()});
        graph.nodes.iter_mut().find(|n|n.id=="output").unwrap().position=[520.,80.];
        graph.connections.push(Connection{from_node:"primitive".into(),from_port:"geometry".into(),to_node:"output".into(),to_port:"port_0001".into()});
        crate::graph_parameters::register_primitive_owned(&mut graph,"primitive")?;
        Ok(graph)
    }
    /// Baseline revolve constructed solely from the canonical editable Profile2D.
    pub fn revolve_default()->Self {
        Self {nodes:vec![
            OperationNode{id:"profile".into(),operation_id:PROFILE2D_SOURCE.into(),parameters:json!({"profile2d":crate::profile2d::default_literal_profile()}),position:[30.,48.],extensions:BTreeMap::new()},
            OperationNode{id:"adapter".into(),operation_id:PROFILE2D_TO_RZ.into(),parameters:json!({}),position:[255.,48.],extensions:BTreeMap::new()},
            OperationNode{id:"revolve".into(),operation_id:REVOLVE.into(),parameters:json!({"segments":48.}),position:[485.,48.],extensions:BTreeMap::new()},
            OperationNode{id:"output".into(),operation_id:OUTPUT.into(),parameters:json!({}),position:[720.,48.],extensions:BTreeMap::new()},
        ],connections:vec![
            Connection{from_node:"profile".into(),from_port:"profile2d".into(),to_node:"adapter".into(),to_port:"profile2d".into()},
            Connection{from_node:"adapter".into(),from_port:"profile".into(),to_node:"revolve".into(),to_port:"profile".into()},
            Connection{from_node:"revolve".into(),from_port:"geometry".into(),to_node:"output".into(),to_port:"port_0001".into()},
        ],output_node:"output".into(),dynamic_ports:vec![crate::node_contract::PortInstance::primary("output")],next_dynamic_port_id:2,interface_parameters:vec![],next_parameter_id:1,extensions:BTreeMap::new()}
    }
    /// One ordinary Profile2D node, three ordinary Parameter nodes, typed ports,
    /// a generic plane adapter and Revolve. No product-specific geometry source.
    pub fn pipe_default()->Self {
        use crate::graph_parameters::{GraphParameter,DirectParameterHandle};
        let mut graph=Self::revolve_default();
        graph.nodes.iter_mut().find(|n|n.id=="profile").unwrap().parameters=json!({"profile2d":crate::profile2d::default_pipe_profile()});
        graph.nodes.iter_mut().find(|n|n.id=="profile").unwrap().position=[315.,75.];
        graph.nodes.iter_mut().find(|n|n.id=="adapter").unwrap().position=[545.,75.];
        graph.nodes.iter_mut().find(|n|n.id=="revolve").unwrap().position=[765.,75.];
        graph.nodes.iter_mut().find(|n|n.id=="output").unwrap().position=[985.,75.];
        graph.interface_parameters=vec![
            ("gp_outer","OD",24.,2.,10000.,0u8,1.0),
            ("gp_inner","ID",16.,0.1,9999.,1u8,1.0),
            ("gp_length","Length",60.,0.1,100000.,2u8,1.0),
        ].iter().map(|(uid,label,v,min,max,axis,factor)|GraphParameter{
            uid:(*uid).into(),label:(*label).into(),value_type:"length".into(),unit:"mm".into(),
            default_value:json!(v),min:Some(*min),max:Some(*max),animatable:true,
            visibility:"public".into(),editable:true,direct_handle:Some(DirectParameterHandle{axis:*axis,extent_factor:*factor,sign:1.0,dimension_axes:match *axis{0=>vec![0,1],2=>vec![2],_=>vec![]}}),bindings:vec![],owner:None
        }).collect();
        for (i,(uid,port,label)) in [("gp_outer","port_0002","OD"),("gp_inner","port_0003","ID"),("gp_length","port_0004","Length")].iter().enumerate(){
            let id=format!("param_{}",i+1);
            graph.dynamic_ports.push(crate::node_contract::PortInstance{node_id:"profile".into(),group_key:"values".into(),port_uid:(*port).into(),label:(*label).into()});
            graph.nodes.push(OperationNode{id:id.clone(),operation_id:PARAMETER_NODE.into(),parameters:json!({"parameterUid":uid}),position:[40.,50.+i as f32*94.],extensions:BTreeMap::new()});
            graph.connections.push(Connection{from_node:id,from_port:"value".into(),to_node:"profile".into(),to_port:(*port).into()});
        }
        graph.next_dynamic_port_id=5;
        graph.next_parameter_id=1;graph
    }
    /// Universal semantic Region2D -> Extrude demo, not a dedicated wall mesher.
    pub fn panel_default()->Self {
        use crate::graph_parameters::{GraphParameter,DirectParameterHandle};
        let mut graph=Self::geometry_default();
        graph.nodes.retain(|n|n.id=="output");graph.connections.clear();
        graph.nodes.extend([
            OperationNode{id:"profile".into(),operation_id:PROFILE2D_SOURCE.into(),parameters:json!({"profile2d":crate::profile2d::default_panel_profile()}),position:[285.,75.],extensions:BTreeMap::new()},
            OperationNode{id:"extrude".into(),operation_id:EXTRUDE.into(),parameters:json!({"depth":12.0}),position:[540.,75.],extensions:BTreeMap::new()},
        ]);
        graph.connections.extend([
            Connection{from_node:"profile".into(),from_port:"profile2d".into(),to_node:"extrude".into(),to_port:"profile2d".into()},
            Connection{from_node:"extrude".into(),from_port:"geometry".into(),to_node:"output".into(),to_port:"port_0001".into()},
        ]);
        for (i,(uid,label,value,minimum)) in [("gp_width","Width",120.0,1.0),("gp_height","Height",80.0,1.0),("gp_hole","Hole Diameter",28.0,0.1)].iter().enumerate(){
            let port=format!("port_{:04}",i+2);
            graph.interface_parameters.push(GraphParameter{uid:(*uid).into(),label:(*label).into(),value_type:"length".into(),unit:"mm".into(),default_value:json!(value),min:Some(*minimum),max:Some(1e8),animatable:true,visibility:"public".into(),editable:true,direct_handle:match *uid{
                "gp_width"=>Some(DirectParameterHandle{axis:0,extent_factor:1.0,sign:1.0,dimension_axes:vec![0]}),
                "gp_height"=>Some(DirectParameterHandle{axis:2,extent_factor:1.0,sign:1.0,dimension_axes:vec![2]}),
                _=>None},bindings:vec![],owner:None});
            let id=format!("param_{}",i+1);
            graph.nodes.push(OperationNode{id:id.clone(),operation_id:PARAMETER_NODE.into(),parameters:json!({"parameterUid":uid}),position:[30.,40.+i as f32*100.],extensions:BTreeMap::new()});
            graph.dynamic_ports.push(crate::node_contract::PortInstance{node_id:"profile".into(),group_key:"values".into(),port_uid:port.clone(),label:(*label).into()});
            graph.connections.push(Connection{from_node:id,from_port:"value".into(),to_node:"profile".into(),to_port:port});
        }
        graph.next_dynamic_port_id=5;
        graph
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TypedValue {pub type_id:String,pub data:Value}
pub type PortValues=BTreeMap<String,TypedValue>;
pub trait OperationProvider: Send+Sync {
    fn descriptor(&self)->OperationProviderDescriptor;
    fn execute(&self,operation_id:&str,parameters:&Value,inputs:&PortValues,context:&Value)->Result<PortValues,String>;
}

mod commands;
mod registry;
mod builtins;
pub use registry::OperationRegistry;
pub use builtins::{GeometryOperations,BodyOperations,OutputOperations,ParameterOperations,ProfileOperations};
pub use crate::primitive_operations::PrimitiveOperations;

#[cfg(test)]
mod tests {
    use super::*;
    fn context()->Value{json!({"geometry":{"kind":"box","dimensions":[20.,13.,8.],"assetId":"asset_1"}})}
    #[test]fn arbitrary_profile2d_module_builds_revolve_with_parameter_node(){
      let r=OperationRegistry::with_builtins();let mut g=OperationGraph::geometry_default();
      g.nodes.retain(|n|n.id=="output");g.connections.clear();g.dynamic_ports.clear();
      g.dynamic_ports.push(crate::node_contract::PortInstance::primary("output"));
      g.insert(OperationNode{id:"p2d".into(),operation_id:PROFILE2D_SOURCE.into(),parameters:json!({"profile2d":crate::profile2d::default_pipe_profile()}),position:[40.,20.],extensions:Default::default()}).unwrap();
      g.insert(OperationNode{id:"to_rz".into(),operation_id:PROFILE2D_TO_RZ.into(),parameters:json!({}),position:[245.,20.],extensions:Default::default()}).unwrap();
      g.insert(OperationNode{id:"revolve".into(),operation_id:REVOLVE.into(),parameters:json!({"segments":32}),position:[460.,20.],extensions:Default::default()}).unwrap();
      for (i,value) in [("port_0002",24.),("port_0003",16.),("port_0004",60.)] {
        let index=i.trim_start_matches("port_");let id=format!("parameter_{index}");
        g.dynamic_ports.push(crate::node_contract::PortInstance{node_id:"p2d".into(),group_key:"values".into(),port_uid:i.into(),label:id.clone()});
        g.insert(OperationNode{id:id.clone(),operation_id:PARAMETER_NODE.into(),parameters:json!({"parameterUid":id}),position:[2.,20.],extensions:Default::default()}).unwrap();
        g.connect(&r,Connection{from_node:id,from_port:"value".into(),to_node:"p2d".into(),to_port:i.into()}).unwrap();
        let _ = value;
      }
      for (from,fp,to,tp) in [("p2d","profile2d","to_rz","profile2d"),("to_rz","profile","revolve","profile"),("revolve","geometry","output","port_0001")] {
        g.connect(&r,Connection{from_node:from.into(),from_port:fp.into(),to_node:to.into(),to_port:tp.into()}).unwrap();
      }
      let params=|len:f64|json!({"graphParameters":{
        "parameter_0002":{"value":24.,"valueType":"length","unit":"mm"},
        "parameter_0003":{"value":16.,"valueType":"length","unit":"mm"},
        "parameter_0004":{"value":len,"valueType":"length","unit":"mm"}},
        "geometry":{"kind":"box","dimensions":[1.,1.,1.]}});
      let a=r.evaluate(&g,&params(60.)).unwrap();
      let b=r.evaluate(&g,&params(100.)).unwrap();
      assert_eq!(a.data["bodies"][0]["geometry"]["dimensions"][2],60.);
      assert_eq!(b.data["bodies"][0]["geometry"]["dimensions"][2],100.);
      assert_eq!(g.nodes.iter().find(|n|n.id=="p2d").unwrap().parameters["profile2d"]["elements"][0]["points"].as_array().unwrap().len(),4);
    }
    #[test]fn canonical_pipe_default_tracks_public_od_id_length_without_specialized_node(){
      let r=OperationRegistry::with_builtins();let g=OperationGraph::pipe_default();
      assert!(g.nodes.iter().all(|n|n.operation_id!= "rw.operation.profile.expression_rz"));
      let context=|id:f64,length:f64|json!({"geometry":{"kind":"box","dimensions":[1.,1.,1.]},"graphParameters":{
        "gp_outer":{"value":24.,"valueType":"length","unit":"mm"},
        "gp_inner":{"value":id,"valueType":"length","unit":"mm"},
        "gp_length":{"value":length,"valueType":"length","unit":"mm"}}});
      let first=r.evaluate(&g,&context(16.,60.)).unwrap();
      let changed=r.evaluate(&g,&context(20.,100.)).unwrap();
      assert_eq!(first.data["bodies"][0]["geometry"]["dimensions"],json!([24.,24.,60.]));
      assert_eq!(changed.data["bodies"][0]["geometry"]["dimensions"],json!([24.,24.,100.]));
      assert_eq!(changed.data["bodies"][0]["geometry"]["profile"][2][0],10.);
      let before=serde_json::to_value(&g.nodes[0].parameters).unwrap();
      assert_eq!(g.nodes.iter().find(|n|n.id=="profile").unwrap().parameters["profile2d"]["elements"][0]["points"][0]["u"]["args"][0]["input"],"port_0002");
      assert_eq!(serde_json::to_value(&g.nodes[0].parameters).unwrap(),before);
      let mut disabled=OperationRegistry::with_builtins();disabled.set_enabled(PARAMETER_PROVIDER,false).unwrap();
      assert_eq!(disabled.evaluate(&g,&context(16.,60.)).unwrap_err(),"OPERATION_PROVIDER_DISABLED");
      let wrong=json!({"geometry":{"kind":"box","dimensions":[1.,1.,1.]},"graphParameters":{
        "gp_outer":{"value":24.,"valueType":"length","unit":"mm"},
        "gp_inner":{"value":16.,"valueType":"angle","unit":"deg"},
        "gp_length":{"value":60.,"valueType":"length","unit":"mm"}}});
      assert!(r.evaluate(&g,&wrong).unwrap_err().contains("PROFILE2D_COORDINATE_DIMENSION")||r.evaluate(&g,&wrong).unwrap_err().contains("EXPR_DIVISION_DIMENSION"));
    }
    #[test]fn default_graph_evaluates_object_geometry(){let r=OperationRegistry::with_builtins();let g=OperationGraph::geometry_default();assert_eq!(r.evaluate(&g,&context()).unwrap().data["bodies"][0]["geometry"]["dimensions"],json!([20.,13.,8.]));}
    #[test]fn scale_node_rewires_and_affects_dimensions(){
        let r=OperationRegistry::with_builtins();let mut g=OperationGraph::geometry_default();
        g.insert(OperationNode{id:"scale1".into(),operation_id:SCALE.into(),parameters:json!({"factor":2.}),position:[230.,48.],extensions:BTreeMap::new()}).unwrap();
        g.connect(&r,Connection{from_node:"source".into(),from_port:"geometry".into(),to_node:"scale1".into(),to_port:"geometry".into()}).unwrap();
        g.connect(&r,Connection{from_node:"scale1".into(),from_port:"geometry".into(),to_node:"output".into(),to_port:"port_0001".into()}).unwrap();
        assert_eq!(r.evaluate(&g,&context()).unwrap().data["bodies"][0]["geometry"]["dimensions"],json!([40.,26.,16.]));
    }
    #[test]fn prevents_cycles_without_corrupting_wires(){
        let r=OperationRegistry::with_builtins();let mut g=OperationGraph::geometry_default();
        let before=g.connections.clone();
        assert_eq!(g.connect(&r,Connection{from_node:"output".into(),from_port:"bodies".into(),to_node:"output".into(),to_port:"port_0001".into()}).unwrap_err(),"GRAPH_CYCLE");
        assert_eq!(g.connections,before);
    }
    #[test]fn missing_provider_does_not_destroy_graph(){
        let mut r=OperationRegistry::with_builtins();let g=OperationGraph::geometry_default();let bytes=serde_json::to_vec(&g).unwrap();
        r.set_enabled(BUILTIN_PROVIDER,false).unwrap();assert_eq!(r.evaluate(&g,&context()).unwrap_err(),"OPERATION_PROVIDER_DISABLED");
        r.set_enabled(BUILTIN_PROVIDER,true).unwrap();assert!(r.evaluate(&g,&context()).is_ok());assert_eq!(serde_json::to_vec(&g).unwrap(),bytes);
    }
    #[test]fn preconstruction_panel_graph_extrudes_boolean_region_with_hole(){
        let registry=OperationRegistry::with_builtins();
        let graph=OperationGraph::panel_default();
        let parameters=graph.interface_parameters.iter().map(|p|(p.uid.clone(),json!({
            "value":p.default_value,"valueType":p.value_type,"unit":p.unit
        }))).collect::<serde_json::Map<String,Value>>();
        let ctx=json!({"geometry":{"kind":"box","dimensions":[120.0,80.0,12.0]},"graphParameters":parameters});
        let result=registry.evaluate(&graph,&ctx).unwrap();
        assert_eq!(result.type_id,BODY_SET_DATA);
        let set:crate::body_set::BodySet=serde_json::from_value(result.data).unwrap();
        assert_eq!(set.bodies.len(),1);
        let source=&set.bodies[0].geometry;
        assert_eq!(source.kind,"extrude");assert_eq!(source.dimensions,[120.0,80.0,12.0]);
        assert_eq!(source.regions.as_ref().unwrap().len(),1);
        assert_eq!(source.regions.as_ref().unwrap()[0].holes.len(),1);
        let input=crate::evaluation::GeometryInput{
            object_id:"panel".into(),asset_id:"panel_source".into(),kind:source.kind.clone(),
            dimensions:source.dimensions,visible:true,profile:source.profile.clone(),
            segments:source.segments,regions:source.regions.clone(),bodies:None,
        sweep:None,primitive:None,topology_scope:None,operation_origin:None};
        let mesh=crate::evaluation::build_primitive(&input).unwrap();
        let audit=mesh.audit();
        assert_eq!((audit.boundary_edges,audit.nonmanifold_edges,audit.inconsistent_edges,audit.degenerate_faces),(0,0,0,0));
        assert!(mesh.faces.len()>50);
    }
    #[test] fn h1_handle_typed_sweep_builds_and_reacts_to_four_parameters(){
        let registry=OperationRegistry::with_builtins();
        let graph=OperationGraph::handle_default();
        let ctx=|width:f64,height:f64,bend:f64,diameter:f64|{
            let mut values=serde_json::Map::new();
            for (uid,value) in [("gp_handle_w",width),("gp_handle_h",height),("gp_handle_r",bend),("gp_handle_d",diameter)] {
                values.insert(uid.into(),json!({"value":value,"valueType":"length","unit":"mm"}));
            }
            json!({"geometry":{"kind":"box","dimensions":[1.,1.,1.]},"graphParameters":values})
        };
        let out=registry.evaluate(&graph,&ctx(120.,45.,12.,14.)).unwrap();
        assert_eq!(out.type_id,BODY_SET_DATA);
        let set:crate::body_set::BodySet=serde_json::from_value(out.data).unwrap();
        assert_eq!(set.bodies.len(),1);
        let source=&set.bodies[0].geometry;
        assert_eq!(source.kind,"sweep2d");
        let payload=source.sweep.as_ref().expect("S1 typed geometry payload");
        assert_eq!(payload.radius_mm,7.);
        assert_eq!(payload.path_points.first().copied(),Some([-60.,0.]));
        assert_eq!(payload.path_points.last().copied(),Some([60.,0.]));
        assert!(payload.path_points.iter().any(|p|(p[0]+60.).abs()<1e-7&&(p[1]-33.).abs()<1e-7));
        assert!(payload.path_points.iter().any(|p|(p[0]-60.).abs()<1e-7&&(p[1]-33.).abs()<1e-7));
        let input=crate::evaluation::GeometryInput{object_id:"handle".into(),asset_id:"sweep-h1".into(),kind:source.kind.clone(),dimensions:source.dimensions,visible:true,profile:None,segments:None,regions:None,bodies:None,sweep:Some(payload.clone()),primitive:None,topology_scope:None,operation_origin:None};
        let mesh=crate::evaluation::build_primitive(&input).unwrap();let audit=mesh.audit();
        assert_eq!((audit.invalid_indices,audit.degenerate_faces,audit.boundary_edges,audit.nonmanifold_edges,audit.inconsistent_edges),(0,0,0,0,0));
        let moved=registry.evaluate(&graph,&ctx(160.,60.,16.,16.)).unwrap();
        let set2:crate::body_set::BodySet=serde_json::from_value(moved.data).unwrap();
        let changed=set2.bodies[0].geometry.sweep.as_ref().unwrap();
        assert_eq!((changed.path_points[0],changed.path_points[changed.path_points.len()-1]),([-80.,0.],[80.,0.]));
        assert_eq!(changed.radius_mm,8.);
        assert_eq!(changed.path_points.last().unwrap()[0]-changed.path_points[0][0],160.);
        assert_ne!(input.geometry_key(),crate::evaluation::GeometryInput{object_id:"handle".into(),asset_id:"sweep-h1".into(),kind:"sweep2d".into(),dimensions:set2.bodies[0].geometry.dimensions,visible:true,profile:None,segments:None,regions:None,bodies:None,sweep:Some(changed.clone()),primitive:None,topology_scope:None,operation_origin:None}.geometry_key());
        assert!(registry.evaluate(&graph,&ctx(120.,45.,7.,14.)).is_err());
    }
    #[test] fn sweep_rejects_wrong_typed_source_connection(){
        let registry=OperationRegistry::with_builtins();
        let mut graph=OperationGraph::handle_default();
        let saved=graph.connections.clone();
        assert_eq!(graph.connect(&registry,Connection{from_node:"handle_path".into(),from_port:"path2d".into(),to_node:"handle_sweep".into(),to_port:"profile2d".into()}).unwrap_err(),"GRAPH_PORT_TYPE_MISMATCH");
        assert_eq!(graph.connections,saved);
    }
    #[test]fn unknown_nodes_roundtrip_without_loading_provider(){
        let mut g=OperationGraph::geometry_default();g.insert(OperationNode{id:"future".into(),operation_id:"future.operation.vdb".into(),parameters:json!({"deep":{"layer":4}}),position:[12.,30.],extensions:BTreeMap::new()}).unwrap();
        let parsed:OperationGraph=serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();assert_eq!(parsed,g);
        assert!(OperationRegistry::with_builtins().evaluate(&parsed,&context()).is_ok());
    }
    #[test]fn unknown_operation_on_output_fails_safe(){
        let r=OperationRegistry::with_builtins();let mut g=OperationGraph::geometry_default();
        g.nodes.iter_mut().find(|n|n.id=="output").unwrap().operation_id="future.operation".into();
        assert_eq!(r.evaluate(&g,&context()).unwrap_err(),"OPERATION_MISSING");
    }
    #[test] fn revolve_graph_is_typed_and_editable(){
        let registry=OperationRegistry::with_builtins();let mut graph=OperationGraph::revolve_default();
        let input=json!({"geometry":{"kind":"revolve","dimensions":[24.,24.,60.],"assetId":"pipe"}});
        let first=registry.evaluate(&graph,&input).unwrap();
        assert_eq!(first.data["bodies"][0]["geometry"]["kind"],"revolve");assert_eq!(first.data["bodies"][0]["geometry"]["segments"],48);
        let profile_node=graph.nodes.iter_mut().find(|n|n.id=="profile").unwrap();
        profile_node.parameters["profile2d"]["elements"][0]["points"][0]["u"]=json!(16.);
        profile_node.parameters["profile2d"]["elements"][0]["points"][1]["u"]=json!(16.);
        let second=registry.evaluate(&graph,&input).unwrap();assert_eq!(second.data["bodies"][0]["geometry"]["dimensions"],json!([32.,32.,60.]));
        assert_eq!(second.data["bodies"][0]["geometry"]["profile"][0][0],16.);
    }
    #[test]fn two_branches_are_independent_bodies_and_reconnect_is_local(){
        let r=OperationRegistry::with_builtins();let mut g=OperationGraph::revolve_default();
        g.insert(OperationNode{id:"profile_2".into(),operation_id:PROFILE2D_SOURCE.into(),parameters:json!({"profile2d":{
         "contract":"RW_KERNEL_PROFILE2D_2.0","profileUid":"second","units":"mm","coordinateFrame":"LOCAL_UV",
         "elements":[{"elementUid":"element_second_outer","operation":"ADD","loopUid":"second_outer","points":[
          {"pointUid":"s1","u":5.,"v":-10.,"treatment":{"kind":"corner"}},
          {"pointUid":"s2","u":5.,"v":10.,"treatment":{"kind":"corner"}},
          {"pointUid":"s3","u":3.,"v":10.,"treatment":{"kind":"corner"}},
          {"pointUid":"s4","u":3.,"v":-10.,"treatment":{"kind":"corner"}}]}]}}),position:[20.,240.],extensions:BTreeMap::new()}).unwrap();
        g.insert(OperationNode{id:"adapter_2".into(),operation_id:PROFILE2D_TO_RZ.into(),parameters:json!({}),position:[135.,240.],extensions:BTreeMap::new()}).unwrap();
        g.connect(&r,Connection{from_node:"profile_2".into(),from_port:"profile2d".into(),to_node:"adapter_2".into(),to_port:"profile2d".into()}).unwrap();
        g.insert(OperationNode{id:"revolve_2".into(),operation_id:REVOLVE.into(),parameters:json!({"segments":24}),position:[280.,240.],extensions:BTreeMap::new()}).unwrap();
        g.connect(&r,Connection{from_node:"adapter_2".into(),from_port:"profile".into(),to_node:"revolve_2".into(),to_port:"profile".into()}).unwrap();
        g.add_port(&r,"output","bodies").unwrap();
        g.connect(&r,Connection{from_node:"revolve_2".into(),from_port:"geometry".into(),to_node:"output".into(),to_port:"port_0002".into()}).unwrap();
        let input=json!({"geometry":{"kind":"box","dimensions":[24.,24.,60.]}});
        let result=r.evaluate(&g,&input).unwrap();assert_eq!(result.type_id,BODY_SET_DATA);
        let set:crate::body_set::BodySet=serde_json::from_value(result.data).unwrap();assert_eq!(set.bodies.len(),2);
        assert_eq!(set.bodies[0].body_uid,"port_0001");assert_eq!(set.bodies[1].body_uid,"port_0002");
        assert_eq!(set.bodies[1].geometry.dimensions,[10.,10.,20.]);
        assert_eq!(serde_json::from_value::<OperationGraph>(serde_json::to_value(&g).unwrap()).unwrap(),g);
        assert!(g.connect(&r,Connection{from_node:"adapter_2".into(),from_port:"profile".into(),to_node:"output".into(),to_port:"port_0003".into()}).is_err());
        assert_eq!(g.connections.iter().filter(|c|c.to_node=="output").count(),2);
    }
    #[test]fn dynamic_port_uid_survives_deletion_and_serialization(){let r=OperationRegistry::with_builtins();let mut g=OperationGraph::geometry_default();let id=g.add_port(&r,"output","bodies").unwrap();assert_eq!(id,"port_0002");g.remove_port(&r,"output",&id).unwrap();assert_eq!(g.add_port(&r,"output","bodies").unwrap(),"port_0003");let parsed:OperationGraph=serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();assert_eq!(parsed,g);}
    struct External;
    impl OperationProvider for External {
        fn descriptor(&self)->OperationProviderDescriptor{OperationProviderDescriptor{provider_id:"test.ops".into(),label:"Test".into(),version:"1".into(),operations:vec![OperationDescriptor{operation_id:"test.number".into(),provider_id:"test.ops".into(),label:"Number".into(),category:"Source".into(),inputs:vec![],outputs:vec![PortDescriptor{id:"number".into(),type_id:"rw.data.number".into()}],parameters:vec![],available:true,dynamic_inputs:vec![],optional_inputs:vec![],menu_path:vec![]}]}}
        fn execute(&self,_:&str,_:&Value,_:&PortValues,_:&Value)->Result<PortValues,String>{Ok(BTreeMap::from([("number".into(),TypedValue{type_id:"rw.data.number".into(),data:json!(5)})]))}
    }
    #[test]fn typed_port_incompatible_operations_rejected(){
        let mut r=OperationRegistry::with_builtins();r.register(Arc::new(External)).unwrap();let mut g=OperationGraph::geometry_default();
        g.insert(OperationNode{id:"num".into(),operation_id:"test.number".into(),parameters:json!({}),position:[1.,1.],extensions:BTreeMap::new()}).unwrap();
        assert_eq!(g.connect(&r,Connection{from_node:"num".into(),from_port:"number".into(),to_node:"output".into(),to_port:"port_0001".into()}).unwrap_err(),"GRAPH_PORT_TYPE_MISMATCH");
    }
}

#[cfg(test)]
mod c2_path2d_operation_tests {
    use super::*;
    #[test]
    fn path2d_source_is_typed_and_not_an_extrude_region() {
        let registry=OperationRegistry::with_builtins();
        let source=registry.operation(PATH2D_SOURCE).unwrap();
        assert_eq!(source.category,"Source");
        assert_eq!(source.outputs[0].type_id,PATH2D_DATA);
        assert_eq!(source.parameters[0].kind,"path2d");
        let extrude=registry.operation(EXTRUDE).unwrap();
        assert_ne!(extrude.inputs[0].type_id,PATH2D_DATA);
        let op=ProfileOperations;
        let values=op.execute(PATH2D_SOURCE,&json!({"path2d":crate::path2d::default_path2d()}),&PortValues::new(),&json!({})).unwrap();
        let path=values.get("path2d").unwrap();
        assert_eq!(path.type_id,PATH2D_DATA);
        let resolved:crate::path2d::ResolvedPath2D=serde_json::from_value(path.data.clone()).unwrap();
        assert!(!resolved.closed);
        assert_eq!(resolved.curve.segments.len(),3);
    }
}

#[cfg(test)] mod system05_primitive_tests {
    use super::*;
    #[test] fn quick_create_box_local_owner_and_external_override(){
        use crate::graph_parameters::{authored_value,effective_owned_value,expose_wired};
        let ops=OperationRegistry::with_builtins();
        let mut graph=OperationGraph::primitive_default(PRIMITIVE_BOX).unwrap();
        assert_eq!(graph.nodes.len(),2,"Quick Create must not materialize external Parameter nodes");
        assert_eq!(graph.connections.len(),1);
        let width=graph.interface_parameters.iter().find(|p|p.uid=="gp_primitive_width").unwrap();
        assert_eq!(width.owner.as_ref().unwrap().node_id,"primitive");
        assert_eq!(authored_value(&graph,&BTreeMap::new(),width).unwrap(),json!(20.));
        let c=json!({"graphParameters":{}});
        let result=ops.evaluate(&graph,&c).unwrap();
        let set:crate::body_set::BodySet=serde_json::from_value(result.data).unwrap();
        assert_eq!(set.bodies[0].geometry.dimensions,[20.,13.,8.]);
        // Independent external Graph Parameter with typed wire overrides a
        // primitive field for evaluation, not the authored local literal.
        let uid=crate::graph_parameters::define_parameter(&mut graph,"Driver","length").unwrap();
        graph.interface_parameters.iter_mut().find(|p|p.uid==uid).unwrap().default_value=json!(38.);
        graph.insert(OperationNode{id:"external".into(),operation_id:PARAMETER_NODE.into(),parameters:json!({"parameterUid":uid}),position:[10.,10.],extensions:Default::default()}).unwrap();
        graph.connect(&ops,Connection{from_node:"external".into(),from_port:"value".into(),to_node:"primitive".into(),to_port:"width".into()}).unwrap();
        let width=graph.interface_parameters.iter().find(|p|p.uid=="gp_primitive_width").unwrap();
        assert_eq!(authored_value(&graph,&BTreeMap::new(),width).unwrap(),json!(20.));
        assert_eq!(effective_owned_value(&graph,&BTreeMap::new(),width).unwrap(),json!(38.));
        let mut params=serde_json::Map::new();params.insert(uid.clone(),json!({"value":38.,"valueType":"length","unit":"mm"}));
        let result=ops.evaluate(&graph,&json!({"graphParameters":params})).unwrap();
        let set:crate::body_set::BodySet=serde_json::from_value(result.data).unwrap();
        assert_eq!(set.bodies[0].geometry.dimensions,[38.,13.,8.]);
        graph.disconnect("primitive","width").unwrap();
        let result=ops.evaluate(&graph,&json!({"graphParameters":{}})).unwrap();
        let set:crate::body_set::BodySet=serde_json::from_value(result.data).unwrap();
        assert_eq!(set.bodies[0].geometry.dimensions,[20.,13.,8.]);
        let connections_before=graph.connections.clone();
        let id=expose_wired(&mut graph,&ops,"primitive","width").unwrap();
        // An owned reference has a derived UI presentation wire, NOT a native
        // typed connection back to its own input (which would create a cycle).
        assert_eq!(graph.connections,connections_before);
        assert_eq!(id,"gp_primitive_width");
        assert_eq!(graph.interface_parameters.iter().filter(|p|p.uid==id).count(),1);
        let node=graph.nodes.iter().find(|n|n.operation_id==PARAMETER_NODE&&n.parameters["parameterUid"]==json!(id)).unwrap();
        assert!(node.extensions.get("hiddenInGraph").is_none());
        expose_wired(&mut graph,&ops,"primitive","width").unwrap();
        assert_eq!(graph.nodes.iter().find(|n|n.parameters.get("parameterUid")==Some(&json!(id))).unwrap().extensions["hiddenInGraph"],json!(true));
    }
    #[test] fn c1_radial_segments_are_editable_serialized_and_mesh_affecting(){
        let ops=OperationRegistry::with_builtins();
        for (kind,operation) in [("cylinder",PRIMITIVE_CYLINDER),("frustum",PRIMITIVE_FRUSTUM)]{
            let g=OperationGraph::primitive_default(operation).unwrap();
            let exposed=g.interface_parameters.iter().find(|p|p.uid=="gp_primitive_segments").unwrap();
            assert_eq!(exposed.value_type,"integer");assert_eq!((exposed.min,exposed.max),(Some(3.),Some(256.)));
            // Editing the owned node literal (not overriding graphParameters)
            // must alter its persisted GeometrySource, even without any wire.
            let eval=|n:u32|{
                let mut authored=g.clone();
                authored.nodes.iter_mut().find(|node|node.id=="primitive").unwrap().parameters["segments"]=json!(n);
                ops.evaluate(&authored,&json!({"graphParameters":{}}))
            };
            for n in [3,32,128,256]{
                let set:crate::body_set::BodySet=serde_json::from_value(eval(n).unwrap().data).unwrap();
                let source=&set.bodies[0].geometry;
                assert_eq!(source.segments,Some(n),"{kind} segments not serialized");
                let i=crate::evaluation::GeometryInput{object_id:"c1".into(),asset_id:"c1".into(),kind:source.kind.clone(),dimensions:source.dimensions,visible:true,profile:None,segments:source.segments,regions:None,bodies:None,sweep:None,primitive:source.primitive.clone(),topology_scope:None,operation_origin:None};
                let mesh=crate::evaluation::build_primitive(&i).unwrap();
                assert!(mesh.faces.len()>=2*n as usize);
            }
            for n in [2,257]{assert!(eval(n).is_err(),"{kind} accepted invalid n={n}");}
        }
    }
    #[test] fn cylinder_radius_height_and_invalid_inputs(){
        let ops=OperationRegistry::with_builtins();
        let graph=OperationGraph::primitive_default(PRIMITIVE_CYLINDER).unwrap();
        let c=json!({"graphParameters":{"gp_primitive_radius":{"value":7.,"valueType":"length","unit":"mm"},"gp_primitive_height":{"value":14.,"valueType":"length","unit":"mm"}}});
        let r=ops.evaluate(&graph,&c).unwrap();let set:crate::body_set::BodySet=serde_json::from_value(r.data).unwrap();assert_eq!(set.bodies[0].geometry.dimensions,[14.,14.,14.]);
        let mut broken=graph.clone();broken.nodes.iter_mut().find(|n|n.id=="primitive").unwrap().parameters["radius"]=json!(-1.);
        broken.connections.retain(|w|w.to_port!="radius");
        assert_eq!(ops.evaluate(&broken,&c).unwrap_err(),"PRIMITIVE_FIELD_RANGE:radius");
    }
}

#[cfg(test)]mod f11_primitive_graph_integration_tests {
 use super::*;
 use crate::evaluation::{GeometryInput,build_primitive};
 use crate::primitive_solids::PrimitiveSolid;
 #[test]fn native_graph_and_mesher_preserve_semantics_for_all_f11_kinds(){
  let registry=OperationRegistry::with_builtins();
  for (op,kind) in [(PRIMITIVE_SPHERE,"sphere"),(PRIMITIVE_ELLIPSOID,"ellipsoid"),(PRIMITIVE_FRUSTUM,"frustum"),(PRIMITIVE_TORUS,"torus")] {
   let graph=OperationGraph::primitive_default(op).unwrap();
   let out=registry.evaluate(&graph,&json!({"graphParameters":{}})).unwrap();
   let bodies:crate::body_set::BodySet=serde_json::from_value(out.data).unwrap();
   let source=&bodies.bodies[0].geometry;
   assert_eq!(source.kind,kind);
   let semantic=source.primitive.as_ref().unwrap();
   assert_eq!(semantic.dimensions().unwrap(),source.dimensions);
   let mesh=build_primitive(&GeometryInput{object_id:"f11".into(),asset_id:"f11".into(),kind:source.kind.clone(),dimensions:source.dimensions,visible:true,profile:None,segments:None,regions:None,bodies:None,sweep:None,primitive:Some(semantic.clone()),topology_scope:None,operation_origin:None}).unwrap();
   let audit=mesh.audit();
   assert_eq!((audit.invalid_indices,audit.degenerate_faces,audit.boundary_edges,audit.nonmanifold_edges,audit.inconsistent_edges),(0,0,0,0,0),"{kind} {audit:?}");
  }
 }
 #[test]fn f12_hemisphere_cap_and_capsule_graph_evaluate(){
  use crate::primitive_solids::PrimitiveSolid;
  let r=OperationRegistry::with_builtins();
  for (op,kind) in [(PRIMITIVE_HEMISPHERE,"hemisphere"),(PRIMITIVE_SPHERICAL_CAP,"spherical_cap"),(PRIMITIVE_CAPSULE,"capsule")]{
   let graph=OperationGraph::primitive_default(op).unwrap();
   assert!(graph.interface_parameters.iter().all(|p|p.owner.is_some()));
   let output=r.evaluate(&graph,&json!({"graphParameters":{}})).unwrap();
   let set:crate::body_set::BodySet=serde_json::from_value(output.data).unwrap();
   assert_eq!(set.bodies.len(),1);assert_eq!(set.bodies[0].geometry.kind,kind);
   let solid=set.bodies[0].geometry.primitive.as_ref().unwrap();assert!(solid.matches_kind(kind));
   match (op,solid){
    (PRIMITIVE_HEMISPHERE,PrimitiveSolid::SphericalCap{radius_mm,height_mm})=>assert_eq!(radius_mm,height_mm),
    (PRIMITIVE_SPHERICAL_CAP,PrimitiveSolid::SphericalCap{radius_mm,height_mm})=>assert!(*height_mm<*radius_mm),
    (PRIMITIVE_CAPSULE,PrimitiveSolid::Capsule{radius_mm,total_length_mm})=>assert!(*total_length_mm>2.*radius_mm),
    _=>panic!("F12_SOLID_MISMATCH")
   }
  }
 }
 #[test]fn cone_is_frustum_with_zero_top_and_torus_validates_major_radius(){
  let r=OperationRegistry::with_builtins();
  let mut cone=OperationGraph::primitive_default(PRIMITIVE_FRUSTUM).unwrap();
  cone.nodes.iter_mut().find(|n|n.id=="primitive").unwrap().parameters["topRadius"]=json!(0.);
  let out=r.evaluate(&cone,&json!({"graphParameters":{}})).unwrap();
  let set:crate::body_set::BodySet=serde_json::from_value(out.data).unwrap();
  assert_eq!(set.bodies[0].geometry.primitive,Some(PrimitiveSolid::Frustum{base_radius_mm:10.,top_radius_mm:0.,height_mm:20.}));
  let mut torus=OperationGraph::primitive_default(PRIMITIVE_TORUS).unwrap();
  torus.nodes.iter_mut().find(|n|n.id=="primitive").unwrap().parameters["tubeRadius"]=json!(17.);
  assert_eq!(r.evaluate(&torus,&json!({"graphParameters":{}})).unwrap_err(),"TORUS_SELF_INTERSECTION");
 }
}

#[cfg(test)]mod f13_polygonal_graph_tests {
    use super::*;
    use crate::primitive_solids::{PrimitiveSolid,PolygonSizeMode};
    #[test]fn polygonal_source_evaluation_keeps_semantic_payload(){
        let registry=OperationRegistry::with_builtins();
        for (op,kind) in [(PRIMITIVE_PRISM_N,"prism_n"),(PRIMITIVE_FRUSTUM_N,"frustum_n"),(PRIMITIVE_WEDGE,"wedge")]{
            let graph=OperationGraph::primitive_default(op).unwrap();
            let result=registry.evaluate(&graph,&json!({"graphParameters":{}})).unwrap();
            let body:crate::body_set::BodySet=serde_json::from_value(result.data).unwrap();
            assert_eq!(body.bodies.len(),1);
            let geom=&body.bodies[0].geometry;
            assert_eq!(geom.kind,kind);
            assert_eq!(geom.primitive.as_ref().unwrap().dimensions().unwrap(),geom.dimensions);
            let input=crate::evaluation::GeometryInput{object_id:"f13".into(),asset_id:"f13".into(),kind:geom.kind.clone(),dimensions:geom.dimensions,visible:true,profile:None,segments:None,regions:None,bodies:None,sweep:None,primitive:geom.primitive.clone(),topology_scope:None,operation_origin:None};
            let audit=crate::evaluation::build_primitive(&input).unwrap().audit();
            assert_eq!((audit.boundary_edges,audit.nonmanifold_edges,audit.inconsistent_edges,audit.degenerate_faces),(0,0,0,0),"{kind} {audit:?}");
        }
    }
    #[test]fn odd_across_flats_rejects_and_frustum_top_zero_is_pyramid(){
        let ops=OperationRegistry::with_builtins();
        let mut graph=OperationGraph::primitive_default(PRIMITIVE_FRUSTUM_N).unwrap();
        let node=graph.nodes.iter_mut().find(|n|n.id=="primitive").unwrap();
        node.parameters["topSize"]=json!(0.);
        let set:crate::body_set::BodySet=serde_json::from_value(ops.evaluate(&graph,&json!({"graphParameters":{}})).unwrap().data).unwrap();
        assert!(matches!(&set.bodies[0].geometry.primitive,Some(PrimitiveSolid::FrustumN{top_size_mm,..}) if *top_size_mm==0.));
        {let node=graph.nodes.iter_mut().find(|n|n.id=="primitive").unwrap();
          node.parameters["sides"]=json!(5.);
          node.parameters["sizeMode"]=json!("acrossFlats");}
        assert_eq!(ops.evaluate(&graph,&json!({"graphParameters":{}})).unwrap_err(),"POLYGON_ACROSS_FLATS_REQUIRES_EVEN_N");
        graph.nodes.iter_mut().find(|n|n.id=="primitive").unwrap().parameters["sizeMode"]=json!("inradius");
        let set:crate::body_set::BodySet=serde_json::from_value(ops.evaluate(&graph,&json!({"graphParameters":{}})).unwrap().data).unwrap();
        assert!(matches!(&set.bodies[0].geometry.primitive,Some(PrimitiveSolid::FrustumN{size_mode:PolygonSizeMode::Inradius,..})));
    }
    #[test]fn integer_side_override_disconnection_restores_local_sides(){
        let mut g=OperationGraph::primitive_default(PRIMITIVE_PRISM_N).unwrap();
        let ops=OperationRegistry::with_builtins();
        let uid=crate::graph_parameters::define_parameter(&mut g,"Sides","integer").unwrap();
        let mut params=serde_json::Map::new();params.insert("parameterUid".into(),json!(uid));
        g.insert(OperationNode{id:"external".into(),operation_id:PARAMETER_NODE.into(),parameters:Value::Object(params),position:[0.,0.],extensions:BTreeMap::new()}).unwrap();
        g.connect(&ops,Connection{from_node:"external".into(),from_port:"value".into(),to_node:"primitive".into(),to_port:"sides".into()}).unwrap();
        // Test context uses a concrete JSON map to avoid literal dynamic keys.
        let mut ctx=json!({"graphParameters":{}});
        ctx["graphParameters"][uid.as_str()]=json!({"value":8.,"valueType":"integer","unit":""});
        let value=ops.evaluate(&g,&ctx).unwrap();
        let set:crate::body_set::BodySet=serde_json::from_value(value.data).unwrap();
        assert!(matches!(&set.bodies[0].geometry.primitive,Some(PrimitiveSolid::PrismN{sides:8,..})));
        g.disconnect("primitive","sides").unwrap();
        let value=ops.evaluate(&g,&ctx).unwrap();
        let set:crate::body_set::BodySet=serde_json::from_value(value.data).unwrap();
        assert!(matches!(&set.bodies[0].geometry.primitive,Some(PrimitiveSolid::PrismN{sides:6,..})));
    }
}

#[cfg(test)] mod r5_plane_integration_tests {
    use super::*;
    use crate::{evaluation::{GeometryInput,build_primitive},primitive_solids::PrimitiveSolid};
    #[test] fn plane_create_graph_mesher_and_glb(){
        let registry=OperationRegistry::with_builtins();
        let graph=OperationGraph::primitive_default(PRIMITIVE_PLANE).unwrap();
        let output=registry.evaluate(&graph,&json!({"graphParameters":{}})).unwrap();
        let bodies:crate::body_set::BodySet=serde_json::from_value(output.data).unwrap();
        assert_eq!(bodies.bodies.len(),1);
        let source=&bodies.bodies[0].geometry;
        assert_eq!(source.kind,"plane");
        assert!(matches!(&source.primitive,Some(PrimitiveSolid::Plane{segments_u:1,segments_v:1,..})));
        let mesh=build_primitive(&GeometryInput{object_id:"plane_test".into(),asset_id:"plane_test".into(),kind:source.kind.clone(),dimensions:source.dimensions,visible:true,profile:None,segments:None,regions:None,bodies:None,sweep:None,primitive:source.primitive.clone(),topology_scope:None,operation_origin:None}).unwrap();
        assert_eq!(mesh.vertices.len(),4);assert_eq!(mesh.faces.len(),2);
        let glb=crate::glb_export::encode_glb(&[crate::glb_export::GlbPart{name:"plane".into(),mesh,translation_mm:[0.;3]}],"Plane").unwrap();
        assert_eq!(&glb[..4],b"glTF");
    }
    #[test] fn plane_segments_are_strict_integers(){
        let reg=OperationRegistry::with_builtins();
        let mut graph=OperationGraph::primitive_default(PRIMITIVE_PLANE).unwrap();
        let node=graph.nodes.iter_mut().find(|n|n.id=="primitive").unwrap();
        node.parameters["segmentsU"]=json!(2.5);
        let err=reg.evaluate(&graph,&json!({"graphParameters":{}})).unwrap_err();
        assert!(err.contains("PLANE_SEGMENTS_RANGE"),"{err}");
    }
}
