use serde_json::{Value,json};
use crate::provider_registry::{GeometrySource,ObjectProvider,ProviderDescriptor,TypeDescriptor};
use crate::operation_graph::OperationGraph;

pub const PLANE:&str="rw.geometry.plane";
pub const BOX:&str="rw.geometry.box";
pub const CYLINDER:&str="rw.geometry.cylinder";
pub const SPHERE:&str="rw.geometry.sphere";
pub const ELLIPSOID:&str="rw.geometry.ellipsoid";
pub const CONE:&str="rw.geometry.cone";
pub const FRUSTUM:&str="rw.geometry.frustum";
pub const TORUS:&str="rw.geometry.torus";
pub const HEMISPHERE:&str="rw.geometry.hemisphere";
pub const SPHERICAL_CAP:&str="rw.geometry.spherical_cap";
pub const CAPSULE:&str="rw.geometry.capsule";
pub const PRISM_N:&str="rw.geometry.prism_n";
pub const PYRAMID_N:&str="rw.geometry.pyramid_n";
pub const FRUSTUM_N:&str="rw.geometry.frustum_n";
pub const WEDGE:&str="rw.geometry.wedge";
pub const TETRAHEDRON:&str="rw.geometry.tetrahedron";
pub const OCTAHEDRON:&str="rw.geometry.octahedron";
pub const DODECAHEDRON:&str="rw.geometry.dodecahedron";
pub const ICOSAHEDRON:&str="rw.geometry.icosahedron";
pub const ICOSPHERE:&str="rw.geometry.icosphere";
pub const ID:&str="rw.provider.primitives";

pub struct PrimitiveProvider;
impl ObjectProvider for PrimitiveProvider {
    fn descriptor(&self)->ProviderDescriptor{
        let types=crate::primitive_definition_registry::definitions().iter()
            .flat_map(|d|d.object_types.iter()).map(|t|TypeDescriptor{
                type_id:t.type_id.clone(),provider_id:ID.into(),label:t.label.clone(),
                capabilities:vec!["geometry.mesh".into(),"geometry.direct".into()],available:true,
            }).collect();
        ProviderDescriptor{provider_id:ID.into(),label:"Primitive Geometry".into(),version:"0.5.0".into(),types}
    }
    fn default_payload(&self,type_id:&str)->Result<Value,String>{
        let (_,object)=crate::primitive_definition_registry::by_object_type(type_id)
            .ok_or("PROVIDER_TYPE_UNSUPPORTED")?;
        Ok(json!({"dimensions":object.preview_dimensions}))
    }
    fn default_construction(&self,type_id:&str,_payload:&Value)->Option<OperationGraph>{
        let (definition,object)=crate::primitive_definition_registry::by_object_type(type_id)?;
        let mut graph=OperationGraph::primitive_default(&definition.operation_id).ok()?;
        if let Some(node)=graph.nodes.iter_mut().find(|n|n.id=="primitive"){
            for (id,value) in &object.overrides{node.parameters[id]=json!(value);}
        }
        for p in &mut graph.interface_parameters{
            if let Some(owner)=&p.owner{
                if let Some(value)=object.overrides.get(&owner.parameter_id){p.default_value=json!(value);}
            }
        }
        Some(graph)
    }
    fn geometry(&self,type_id:&str,payload:&Value)->Result<Option<GeometrySource>,String>{
        let (_,object)=crate::primitive_definition_registry::by_object_type(type_id)
            .ok_or("PROVIDER_TYPE_UNSUPPORTED")?;
        let kind=object.preview_kind.as_str();
        let dimensions:[f64;3]=serde_json::from_value(payload.get("dimensions").ok_or("INVALID_PROVIDER_PAYLOAD")?.clone())
            .map_err(|_|"INVALID_PROVIDER_DIMENSIONS")?;
        if dimensions.iter().any(|x|!x.is_finite()||*x<0.0001||*x>1e8){return Err("INVALID_PROVIDER_DIMENSIONS".into())}
        if type_id==CYLINDER&&(dimensions[0]-dimensions[1]).abs()>1e-5{return Err("CYLINDER_RADIAL_DIMENSIONS_MUST_MATCH".into())}
        // Provider dimensions are only a fallback; the regular authored Construction
        // carries full typed radii and is always authoritative.
        use crate::primitive_solids::PrimitiveSolid;
        let primitive=match type_id{
            PLANE=>{
                let operation=crate::primitive_definition_registry::by_object_type(type_id).unwrap().0;
                let count=|id:&str|operation.fields.iter().find(|f|f.id==id).unwrap().initial as u32;
                Some(PrimitiveSolid::Plane{size_u_mm:dimensions[0],size_v_mm:dimensions[1],segments_u:count("segmentsU"),segments_v:count("segmentsV")})
            },
            SPHERE=>Some(PrimitiveSolid::Sphere{radius_mm:dimensions[0]*0.5}),
            ELLIPSOID=>Some(PrimitiveSolid::Ellipsoid{radii_mm:[dimensions[0]*0.5,dimensions[1]*0.5,dimensions[2]*0.5]}),
            CONE|FRUSTUM=>Some(PrimitiveSolid::Frustum{base_radius_mm:dimensions[0]*0.5,top_radius_mm:if type_id==CONE{0.}else{dimensions[0]*0.2},height_mm:dimensions[2]}),
            TORUS=>Some(PrimitiveSolid::Torus{major_radius_mm:dimensions[0]*0.5-dimensions[2]*0.5,tube_radius_mm:dimensions[2]*0.5}),
            HEMISPHERE=>Some(PrimitiveSolid::SphericalCap{radius_mm:dimensions[0]*0.5,height_mm:dimensions[2]}),
            SPHERICAL_CAP=>{let h=dimensions[2];let half_width=dimensions[0]*0.5;
                let radius=if h>half_width{half_width}else{(half_width*half_width+h*h)/(2.*h)};
                Some(PrimitiveSolid::SphericalCap{radius_mm:radius,height_mm:h})},
            CAPSULE=>Some(PrimitiveSolid::Capsule{radius_mm:dimensions[0]*0.5,total_length_mm:dimensions[2]}),
            PRISM_N=>Some(PrimitiveSolid::PrismN{sides:6,size_mm:10.,size_mode:crate::primitive_solids::PolygonSizeMode::Circumradius,height_mm:20.,rotation_deg:0.}),
            PYRAMID_N|FRUSTUM_N=>Some(PrimitiveSolid::FrustumN{sides:6,bottom_size_mm:10.,top_size_mm:if type_id==PYRAMID_N{0.}else{5.},size_mode:crate::primitive_solids::PolygonSizeMode::Circumradius,height_mm:20.,rotation_deg:0.}),
            WEDGE=>Some(PrimitiveSolid::Wedge{width_mm:dimensions[0],depth_mm:dimensions[1],height_mm:dimensions[2]}),
            TETRAHEDRON=>Some(PrimitiveSolid::Tetrahedron{radius_mm:10.}),
            OCTAHEDRON=>Some(PrimitiveSolid::Octahedron{radius_mm:10.}),
            DODECAHEDRON=>Some(PrimitiveSolid::Dodecahedron{radius_mm:10.}),
            ICOSAHEDRON=>Some(PrimitiveSolid::Icosahedron{radius_mm:10.}),
            ICOSPHERE=>Some(PrimitiveSolid::Icosphere{radius_mm:10.,subdivisions:2}),
            _=>None
        };
        if let Some(ref solid)=primitive{solid.dimensions()?;}
        Ok(Some(GeometrySource{kind:kind.into(),dimensions,asset_id:payload.get("assetId").and_then(Value::as_str).map(str::to_string),profile:None,segments:None,regions:None,bodies:None,sweep:None,primitive}))
    }
    fn direct_set(&self,type_id:&str,payload:&mut Value,dimensions:[f64;3])->Result<(),String>{
        if dimensions.iter().any(|x|!x.is_finite()||*x<0.0001||*x>1e8){return Err("INVALID_DIMENSIONS".into())}
        if type_id==CYLINDER&&(dimensions[0]-dimensions[1]).abs()>1e-5{return Err("CYLINDER_RADIAL_DIMENSIONS_MUST_MATCH".into())}
        if crate::primitive_definition_registry::by_object_type(type_id).is_none(){return Err("PROVIDER_TYPE_UNSUPPORTED".into())}
        payload.as_object_mut().ok_or("INVALID_PROVIDER_PAYLOAD")?.insert("dimensions".into(),json!(dimensions));Ok(())
    }
}
