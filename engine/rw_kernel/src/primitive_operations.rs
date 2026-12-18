//! R2: native execution adapter for primitive operations.
//! Metadata comes from the R1 manifest; native geometry stays in PrimitiveSolid.
use serde_json::{json,Value};
use std::collections::BTreeMap;
use crate::operation_graph::{
    OperationProvider,
    OperationProviderDescriptor,
    OperationDescriptor,
    ParameterDescriptor,
    PortDescriptor,
    PortValues,
    TypedValue,
    GEOMETRY_DATA,
    PRIMITIVE_PLANE,
    PRIMITIVE_BOX,
    PRIMITIVE_CAPSULE,
    PRIMITIVE_CYLINDER,
    PRIMITIVE_DODECAHEDRON,
    PRIMITIVE_ELLIPSOID,
    PRIMITIVE_FRUSTUM,
    PRIMITIVE_FRUSTUM_N,
    PRIMITIVE_HEMISPHERE,
    PRIMITIVE_ICOSAHEDRON,
    PRIMITIVE_ICOSPHERE,
    PRIMITIVE_OCTAHEDRON,
    PRIMITIVE_PRISM_N,
    PRIMITIVE_PROVIDER,
    PRIMITIVE_SPHERE,
    PRIMITIVE_SPHERICAL_CAP,
    PRIMITIVE_TETRAHEDRON,
    PRIMITIVE_TORUS,
    PRIMITIVE_WEDGE
};

/// 0.5: geometric primitives are first-class typed operations with local numeric fields.
/// The old Object Geometry remains an isolated generic Scene input; these operations
/// never read ObjectProvider payload dimensions or the current viewport Mesh.
pub struct PrimitiveOperations;
impl OperationProvider for PrimitiveOperations{
    fn descriptor(&self)->OperationProviderDescriptor{
        let operations=crate::primitive_definition_registry::definitions().iter().map(|definition|{
            let mut parameters=definition.fields.iter().map(|field|ParameterDescriptor{
                id:field.id.clone(),
                label:format!("{} · {}",field.label,match field.value_type.as_str(){"integer"=>"count","angle"=>"°",_=>"mm"}),
                kind:"number".into(),default_value:json!(field.initial),
                min:Some(field.min),max:Some(field.max),value_type:Some(field.value_type.clone()),
            }).collect::<Vec<_>>();
            parameters.extend(definition.extra_parameters.iter().map(|extra|ParameterDescriptor{
                id:extra.id.clone(),label:extra.label.clone(),kind:extra.kind.clone(),
                default_value:extra.default_value.clone(),min:None,max:None,value_type:None,
            }));
            OperationDescriptor{
                operation_id:definition.operation_id.clone(),provider_id:PRIMITIVE_PROVIDER.into(),
                label:definition.label.clone(),category:"Primitive".into(),inputs:vec![],
                outputs:vec![PortDescriptor{id:"geometry".into(),type_id:GEOMETRY_DATA.into()}],
                parameters,available:true,dynamic_inputs:vec![],optional_inputs:vec![],menu_path:vec![],
            }
        }).collect();
        OperationProviderDescriptor{
            provider_id:PRIMITIVE_PROVIDER.into(),label:"Parametric Primitives".into(),
            version:"0.5.0".into(),operations,
        }
    }
    fn execute(&self,id:&str,params:&Value,_inputs:&PortValues,_ctx:&Value)->Result<PortValues,String>{
        let number=|key:&str|->Result<f64,String>{
            let n=params.get(key).and_then(Value::as_f64).ok_or_else(||format!("PRIMITIVE_FIELD_REQUIRED:{key}"))?;
            if !n.is_finite()||n<0.001||n>1e8{return Err(format!("PRIMITIVE_FIELD_RANGE:{key}"))}Ok(n)
        };
        use crate::primitive_solids::PrimitiveSolid;
        let top_number=||->Result<f64,String>{let n=params.get("topRadius").and_then(Value::as_f64).ok_or("PRIMITIVE_FIELD_REQUIRED:topRadius")?;
            if !n.is_finite()||n<0.||n>1e8{return Err("PRIMITIVE_FIELD_RANGE:topRadius".into())}Ok(n)};
        let sides=||->Result<u32,String>{let v=number("sides")?;
            if !(3. ..=64.).contains(&v)||v.fract()!=0.{return Err("POLYGON_SIDES_INTEGER_RANGE".into())}Ok(v as u32)};
        let subdivisions=||->Result<u32,String>{
            let v=params.get("subdivisions").and_then(Value::as_f64).ok_or("ICOSPHERE_SUBDIVISIONS_REQUIRED")?;
            if !v.is_finite()||v.fract()!=0.||v<0.||v>crate::primitive_solids::ICOSPHERE_MAX_SUBDIVISIONS as f64{
                return Err("ICOSPHERE_SUBDIVISIONS_RANGE".into());
            }
            Ok(v as u32)
        };
        let mode=||->Result<crate::primitive_solids::PolygonSizeMode,String>{
            crate::primitive_solids::PolygonSizeMode::from_str(params.get("sizeMode").and_then(Value::as_str).ok_or("POLYGON_SIZE_MODE_REQUIRED")?)};
        let rotation=||->Result<f64,String>{let v=params.get("rotationDeg").and_then(Value::as_f64).ok_or("POLYGON_ROTATION_REQUIRED")?;
            if !v.is_finite()||v.abs()>36000.{return Err("POLYGON_ROTATION_INVALID".into())}Ok(v)};
        let top_size=||->Result<f64,String>{let v=params.get("topSize").and_then(Value::as_f64).ok_or("POLYGON_TOP_SIZE_REQUIRED")?;
            if !v.is_finite()||v<0.||v>1e8{return Err("POLYGON_TOP_SIZE_RANGE".into())}Ok(v)};
        // Authorable radial tessellation for cylinder / cone / frustum.
        // Typed graph field -> persisted GeometrySource.segments -> mesher.
        let radial_segments=||->Result<Option<u32>,String>{
            // Missing segments is a legacy graph: preserve its original
            // QualityProfile cylinder meshing, or 48-sided frustum.
            let Some(authored)=params.get("segments") else{return Ok(None)};
            let v=authored.as_f64().ok_or("PRIMITIVE_RADIAL_SEGMENTS_RANGE")?;
            if !v.is_finite() || v.fract()!=0. || !(3. ..=256.).contains(&v){
                return Err("PRIMITIVE_RADIAL_SEGMENTS_RANGE".into());
            }
            Ok(Some(v as u32))
        };
        let plane_segments=|key:&str|->Result<u32,String>{
            let v=params.get(key).and_then(Value::as_f64).ok_or_else(||format!("PRIMITIVE_FIELD_REQUIRED:{key}"))?;
            if !v.is_finite()||v.fract()!=0.||!(1. ..=256.).contains(&v){return Err(format!("PLANE_SEGMENTS_RANGE:{key}"))}
            Ok(v as u32)
        };
        let solid=match id{
            PRIMITIVE_PLANE=>Some(PrimitiveSolid::Plane{size_u_mm:number("sizeU")?,size_v_mm:number("sizeV")?,segments_u:plane_segments("segmentsU")?,segments_v:plane_segments("segmentsV")?}),
            PRIMITIVE_SPHERE=>Some(PrimitiveSolid::Sphere{radius_mm:number("radius")?}),
            PRIMITIVE_ELLIPSOID=>Some(PrimitiveSolid::Ellipsoid{radii_mm:[number("radiusX")?,number("radiusY")?,number("radiusZ")?]}),
            PRIMITIVE_FRUSTUM=>Some(PrimitiveSolid::Frustum{base_radius_mm:number("baseRadius")?,top_radius_mm:top_number()?,height_mm:number("height")?}),
            PRIMITIVE_TORUS=>Some(PrimitiveSolid::Torus{major_radius_mm:number("majorRadius")?,tube_radius_mm:number("tubeRadius")?}),
            PRIMITIVE_HEMISPHERE=>{let r=number("radius")?;Some(PrimitiveSolid::SphericalCap{radius_mm:r,height_mm:r})},
            PRIMITIVE_SPHERICAL_CAP=>Some(PrimitiveSolid::SphericalCap{radius_mm:number("radius")?,height_mm:number("capHeight")?}),
            PRIMITIVE_CAPSULE=>Some(PrimitiveSolid::Capsule{radius_mm:number("radius")?,total_length_mm:number("totalLength")?}),
            PRIMITIVE_PRISM_N=>Some(PrimitiveSolid::PrismN{sides:sides()?,size_mm:number("size")?,size_mode:mode()?,height_mm:number("height")?,rotation_deg:rotation()?}),
            PRIMITIVE_FRUSTUM_N=>Some(PrimitiveSolid::FrustumN{sides:sides()?,bottom_size_mm:number("bottomSize")?,top_size_mm:top_size()?,size_mode:mode()?,height_mm:number("height")?,rotation_deg:rotation()?}),
            PRIMITIVE_WEDGE=>Some(PrimitiveSolid::Wedge{width_mm:number("width")?,depth_mm:number("depth")?,height_mm:number("height")?}),
            PRIMITIVE_TETRAHEDRON=>Some(PrimitiveSolid::Tetrahedron{radius_mm:number("radius")?}),
            PRIMITIVE_OCTAHEDRON=>Some(PrimitiveSolid::Octahedron{radius_mm:number("radius")?}),
            PRIMITIVE_DODECAHEDRON=>Some(PrimitiveSolid::Dodecahedron{radius_mm:number("radius")?}),
            PRIMITIVE_ICOSAHEDRON=>Some(PrimitiveSolid::Icosahedron{radius_mm:number("radius")?}),
            PRIMITIVE_ICOSPHERE=>Some(PrimitiveSolid::Icosphere{radius_mm:number("radius")?,subdivisions:subdivisions()?}),
            _=>None
        };
        let (kind,dimensions)=if let Some(s)=&solid{
            let kind=match id{PRIMITIVE_PLANE=>"plane",PRIMITIVE_SPHERE=>"sphere",PRIMITIVE_ELLIPSOID=>"ellipsoid",PRIMITIVE_FRUSTUM=>"frustum",
                PRIMITIVE_TORUS=>"torus",PRIMITIVE_HEMISPHERE=>"hemisphere",PRIMITIVE_SPHERICAL_CAP=>"spherical_cap",PRIMITIVE_CAPSULE=>"capsule",
                PRIMITIVE_PRISM_N=>"prism_n",PRIMITIVE_FRUSTUM_N=>"frustum_n",PRIMITIVE_WEDGE=>"wedge",
                PRIMITIVE_TETRAHEDRON=>"tetrahedron",PRIMITIVE_OCTAHEDRON=>"octahedron",PRIMITIVE_DODECAHEDRON=>"dodecahedron",PRIMITIVE_ICOSAHEDRON=>"icosahedron",PRIMITIVE_ICOSPHERE=>"icosphere",
                _=>return Err("PRIMITIVE_OPERATION_UNSUPPORTED".into())};
            (kind,s.dimensions()?)
        }else{match id{
            PRIMITIVE_BOX=>("box",[number("width")?,number("depth")?,number("height")?]),
            PRIMITIVE_CYLINDER=>{let radius=number("radius")?;let diameter=radius*2.;if diameter>1e8{return Err("PRIMITIVE_DIAMETER_RANGE".into())}("cylinder",[diameter,diameter,number("height")?])},
            _=>return Err("PRIMITIVE_OPERATION_UNSUPPORTED".into())
        }};
        let radial=if matches!(id,PRIMITIVE_CYLINDER|PRIMITIVE_FRUSTUM){radial_segments()?}else{None};
        let geometry=crate::provider_registry::GeometrySource{kind:kind.into(),dimensions,asset_id:None,profile:None,segments:radial,regions:None,bodies:None,sweep:None,primitive:solid};
        Ok(BTreeMap::from([("geometry".into(),TypedValue{type_id:GEOMETRY_DATA.into(),data:serde_json::to_value(geometry).map_err(|_|"PRIMITIVE_SERIALIZE_FAILED")?})]))
    }
}

