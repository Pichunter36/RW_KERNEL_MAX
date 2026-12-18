//! RW_KERNEL semantic topology identity / schema 1 (II3-B2B1).
//!
//! Canonical face/edge *roles* belong to the authored construction, never to
//! triangles, their indices, a mesh hash, or GPU stroke IDs.  Each feature UID
//! is scoped by the persistent body UID AND persistent construction-node UID.
//! Callers must supply those persistent IDs; this module never invents them.
//!
//! This is the Box/Cylinder identity foundation, NOT yet evaluated-geometry
//! emission or a contract for picking/snap. Geometry provenance, CSG splits,
//! and feature-rebinding across topology-changing edits require later stages.

use std::collections::BTreeSet;

pub const TOPOLOGY_SCHEMA: &str = "rw.kernel.topology/1";

#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord,Hash)]
pub enum PrimitiveTopologyKind { Box, Cylinder }
impl PrimitiveTopologyKind {
    const fn stable_key(self)->&'static str {match self {
        Self::Box=>"box", Self::Cylinder=>"cylinder"
    }}
}

#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord,Hash)]
pub enum TopologyEntityKind { Face, Edge }
impl TopologyEntityKind {
    const fn stable_key(self)->&'static str {match self {
        Self::Face=>"face",Self::Edge=>"edge"
    }}
}

/// IDs are persistent *authoring* IDs allocated by the owning Document/graph,
/// not triangle/instance indices. A direct-instanced body retains the same
/// authored feature UID; the instance UID is an independent qualifier.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct TopologyScope<'a> {
    pub body_uid: &'a str,
    pub construction_uid: &'a str,
}

#[derive(Clone,Debug,PartialEq,Eq)]
pub struct AuthoredFeature {
    pub uid: String,
    pub kind: TopologyEntityKind,
    /// Semantic primitive-local role, stable under size/segment changes.
    pub role: &'static str,
}

#[derive(Clone,Debug,PartialEq,Eq)]
pub struct PrimitiveTopology {
    pub schema: &'static str,
    pub primitive: PrimitiveTopologyKind,
    pub features: Vec<AuthoredFeature>,
}

/// Box is centered on the local axes. Four edges parallel to each axis are
/// addressed by the signs of the OTHER two coordinates. Z is vertical.
const BOX_FACES: [&str;6] = ["x-", "x+", "y-", "y+", "z-", "z+"];
const BOX_EDGES: [&str;12] = [
    "x.y-.z-", "x.y-.z+", "x.y+.z-", "x.y+.z+",
    "y.x-.z-", "y.x-.z+", "y.x+.z-", "y.x+.z+",
    "z.x-.y-", "z.x-.y+", "z.x+.y-", "z.x+.y+",
];
// Cylinder axis is Z. No tessellation seams, radial polyline segments, or
// generated silhouette are authored cylinder edges. Top/bottom rings are
// analytic closed curves; their future geometry is not an indexed polyline.
const CYLINDER_FACES: [&str;3] = ["side", "cap.z-", "cap.z+"];
const CYLINDER_EDGES: [&str;2] = ["rim.z-", "rim.z+"];

fn valid_owner(uid:&str)->bool {
    !uid.is_empty() && uid.len()<=256 && !uid.as_bytes().contains(&0) &&
    !uid.chars().any(char::is_control)
}

/// Length-prefixing prevents collisions even with punctuation or Unicode in
/// document-generated UIDs. This string is a VERSIONED canonical identity;
/// callers must not parse its structure to synthesize other feature IDs.
fn feature_uid(scope:TopologyScope<'_>,primitive:PrimitiveTopologyKind,
               kind:TopologyEntityKind,role:&str)->String {
    format!("{}/{}/b{}:{}/n{}:{}/{}/{}",
        TOPOLOGY_SCHEMA,primitive.stable_key(),scope.body_uid.len(),scope.body_uid,
        scope.construction_uid.len(),scope.construction_uid,kind.stable_key(),role)
}

/// Enumerate the true semantic features of a supported parametric primitive.
/// Unlike renderer-derived edge classes, IDs are invariant under a mesh
/// retessellation and ordinary dimension changes, and do not depend on camera.
/// The caller is responsible for qualifying the identity with an instance UID
/// when a concrete instance (rather than a source body) is selected.
pub fn primitive_topology(scope:TopologyScope<'_>,primitive:PrimitiveTopologyKind)
 ->Result<PrimitiveTopology,String> {
    if !valid_owner(scope.body_uid)||!valid_owner(scope.construction_uid){
        return Err("RW_KERNEL_TOPOLOGY_OWNER_INVALID".into());
    }
    let (faces,edges):(&'static [&'static str],&'static [&'static str])=match primitive {
        PrimitiveTopologyKind::Box=>(&BOX_FACES,&BOX_EDGES),
        PrimitiveTopologyKind::Cylinder=>(&CYLINDER_FACES,&CYLINDER_EDGES),
    };
    let mut features=Vec::with_capacity(faces.len()+edges.len());
    let mut seen=BTreeSet::new();
    for (kind,roles) in [(TopologyEntityKind::Face,faces),(TopologyEntityKind::Edge,edges)] {
        for &role in roles {
            let uid=feature_uid(scope,primitive,kind,role);
            if !seen.insert(uid.clone()) {return Err("RW_KERNEL_TOPOLOGY_UID_COLLISION".into());}
            features.push(AuthoredFeature{uid,kind,role});
        }
    }
    Ok(PrimitiveTopology{schema:TOPOLOGY_SCHEMA,primitive,features})
}

/// Explicit instance qualifier. Never fold an instance's world matrix into an
/// authored ID; moving/rotating the parent must leave selection identity intact.
pub fn instance_feature_uid(instance_uid:&str,feature:&AuthoredFeature)->Result<String,String> {
    if !valid_owner(instance_uid) {return Err("RW_KERNEL_TOPOLOGY_INSTANCE_INVALID".into());}
    Ok(format!("rw.kernel.instance-feature/1/i{}:{}/f{}:{}",
        instance_uid.len(),instance_uid,feature.uid.len(),feature.uid))
}

/// Owned persistent authoring scope passed into geometry evaluation. This is
/// deliberately NOT a mesh cache key; topology is computed per publication.
#[derive(Clone,Debug,PartialEq,Eq,Hash)]
pub struct OwnedTopologyScope {
    pub body_uid:String,
    pub construction_uid:String,
    pub instance_uid:Option<String>,
}
impl OwnedTopologyScope {
    pub fn borrowed(&self)->TopologyScope<'_> {
        TopologyScope{body_uid:&self.body_uid,construction_uid:&self.construction_uid}
    }
}

/// Geometry is author-local, RH Z-up, millimetres. Never use triangle indices
/// or derived edge stroke IDs as a substitute for these analytic descriptors.
#[derive(Clone,Debug,PartialEq,serde::Serialize)]
#[serde(tag="type",rename_all="camelCase",rename_all_fields="camelCase")]
pub enum AnalyticFeatureGeometry {
    Plane { origin_mm:[f64;3], normal:[f64;3] },
    Cylinder { center_mm:[f64;3], axis:[f64;3], radius_mm:f64, height_mm:f64 },
    Segment { start_mm:[f64;3], end_mm:[f64;3] },
    Circle { center_mm:[f64;3], normal:[f64;3], radius_mm:f64 },
    /// Authored finite planar polygon, no triangulation IDs.
    Polygon { vertices_mm:Vec<[f64;3]> },
}
#[derive(Clone,Debug,PartialEq,serde::Serialize)]
#[serde(rename_all="camelCase")]
pub struct EvaluatedFeature {
    pub uid:String,
    pub instance_uid:Option<String>,
    pub kind:&'static str,
    pub role:&'static str,
    pub geometry:AnalyticFeatureGeometry,
}
#[derive(Clone,Debug,PartialEq,serde::Serialize)]
#[serde(rename_all="camelCase")]
pub struct EvaluatedTopology {
    pub schema:&'static str,
    /// RESOLVED or UNRESOLVED_TOPOLOGY. Unsupported constructions fail closed.
    pub status:&'static str,
    pub reason:Option<&'static str>,
    pub body_uid:Option<String>,
    pub construction_uid:Option<String>,
    pub instance_uid:Option<String>,
    pub features:Vec<EvaluatedFeature>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub provenance:Option<crate::topology_provenance::TopologyLineage>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub operation_origin:Option<crate::operation_origin::OperationOriginTrace>,
}
fn unresolved(reason:&'static str)->EvaluatedTopology {
    EvaluatedTopology{schema:TOPOLOGY_SCHEMA,status:"UNRESOLVED_TOPOLOGY",reason:Some(reason),
      body_uid:None,construction_uid:None,instance_uid:None,features:Vec::new(),provenance:None,operation_origin:None}
}
fn sign(b:u8)->f64 {if b==b'+' {1.0} else {-1.0}}
fn box_feature_geometry(role:&str,kind:TopologyEntityKind,halves:[f64;3])->Result<AnalyticFeatureGeometry,String>{
    if kind==TopologyEntityKind::Face {
        let mut origin=[0.;3];let mut normal=[0.;3];
        let axis=match role.as_bytes().first().copied(){Some(b'x')=>0,Some(b'y')=>1,Some(b'z')=>2,_=>return Err("RW_KERNEL_TOPOLOGY_BOX_ROLE_INVALID".into())};
        let direction=sign(*role.as_bytes().get(1).ok_or("RW_KERNEL_TOPOLOGY_BOX_ROLE_INVALID")?);
        origin[axis]=halves[axis]*direction;normal[axis]=direction;
        return Ok(AnalyticFeatureGeometry::Plane{origin_mm:origin,normal});
    }
    let bytes=role.as_bytes();
    if bytes.len()!=7||bytes[1]!=b'.'||bytes[4]!=b'.'||
       !matches!(bytes[3],b'+'|b'-')||!matches!(bytes[6],b'+'|b'-') {
        return Err("RW_KERNEL_TOPOLOGY_BOX_ROLE_INVALID".into());
    }
    let ix=|letter:u8|->Result<usize,String>{match letter{b'x'=>Ok(0),b'y'=>Ok(1),b'z'=>Ok(2),_=>Err("RW_KERNEL_TOPOLOGY_BOX_ROLE_INVALID".into())}};
    let along=ix(bytes[0])?;let a=ix(bytes[2])?;let b=ix(bytes[5])?;
    if a==b||a==along||b==along{return Err("RW_KERNEL_TOPOLOGY_BOX_ROLE_INVALID".into())}
    let mut start=[0.;3];let mut end=[0.;3];
    start[along]=-halves[along];end[along]=halves[along];
    start[a]=sign(bytes[3])*halves[a];end[a]=start[a];
    start[b]=sign(bytes[6])*halves[b];end[b]=start[b];
    Ok(AnalyticFeatureGeometry::Segment{start_mm:start,end_mm:end})
}
fn cylinder_feature_geometry(role:&str,radius:f64,half_height:f64)->Result<AnalyticFeatureGeometry,String>{
    match role {
        "side"=>Ok(AnalyticFeatureGeometry::Cylinder{center_mm:[0.,0.,0.],axis:[0.,0.,1.],radius_mm:radius,height_mm:half_height*2.}),
        "cap.z-"=>Ok(AnalyticFeatureGeometry::Plane{origin_mm:[0.,0.,-half_height],normal:[0.,0.,-1.]}),
        "cap.z+"=>Ok(AnalyticFeatureGeometry::Plane{origin_mm:[0.,0.,half_height],normal:[0.,0.,1.]}),
        "rim.z-"=>Ok(AnalyticFeatureGeometry::Circle{center_mm:[0.,0.,-half_height],normal:[0.,0.,-1.],radius_mm:radius}),
        "rim.z+"=>Ok(AnalyticFeatureGeometry::Circle{center_mm:[0.,0.,half_height],normal:[0.,0.,1.],radius_mm:radius}),
        _=>Err("RW_KERNEL_TOPOLOGY_CYLINDER_ROLE_INVALID".into())
    }
}
/// Produce a semantic topology sidecar at the same evaluation boundary as Mesh.
/// No topology is reconstructed from the emitted triangles. A caller that
/// cannot prove an authored Box/Cylinder source returns UNRESOLVED_TOPOLOGY.
/// Geometry dimensions may change while authored identities remain constant.
pub fn evaluated_primitive_topology(
    owner:Option<&OwnedTopologyScope>,kind:&str,dimensions:[f64;3]
)->Result<EvaluatedTopology,String>{
    let primitive=match kind {"box"=>PrimitiveTopologyKind::Box,"cylinder"=>PrimitiveTopologyKind::Cylinder,
        _=>return Ok(unresolved("UNSUPPORTED_CONSTRUCTION"))};
    let Some(owner)=owner else{return Ok(unresolved("AUTHORING_SCOPE_UNAVAILABLE"))};
    if dimensions.iter().any(|d|!d.is_finite()||*d<0.001||*d>1e8){return Err("RW_KERNEL_TOPOLOGY_DIMENSIONS_INVALID".into())}
    if primitive==PrimitiveTopologyKind::Cylinder && (dimensions[0]-dimensions[1]).abs()>1e-5 {
        return Err("RW_KERNEL_TOPOLOGY_CYLINDER_RADII_MISMATCH".into());
    }
    let authored=primitive_topology(owner.borrowed(),primitive)?;
    if let Some(uid)=owner.instance_uid.as_deref(){if !valid_owner(uid){return Err("RW_KERNEL_TOPOLOGY_INSTANCE_INVALID".into())}}
    let halves=dimensions.map(|d|d*0.5);
    let mut features=Vec::with_capacity(authored.features.len());
    for feature in &authored.features {
        let geometry=match primitive {
            PrimitiveTopologyKind::Box=>box_feature_geometry(feature.role,feature.kind,halves)?,
            PrimitiveTopologyKind::Cylinder=>cylinder_feature_geometry(feature.role,halves[0],halves[2])?,
        };
        let qualified=owner.instance_uid.as_deref().map(|uid|instance_feature_uid(uid,feature)).transpose()?;
        features.push(EvaluatedFeature{uid:feature.uid.clone(),instance_uid:qualified,
          kind:match feature.kind{TopologyEntityKind::Face=>"face",TopologyEntityKind::Edge=>"edge"},
          role:feature.role,geometry});
    }
    Ok(EvaluatedTopology{schema:TOPOLOGY_SCHEMA,status:"RESOLVED",reason:None,
      body_uid:Some(owner.body_uid.clone()),construction_uid:Some(owner.construction_uid.clone()),
      instance_uid:owner.instance_uid.clone(),features,provenance:None,operation_origin:None})
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scope<'a>()->TopologyScope<'a> {TopologyScope{body_uid:"body-7",construction_uid:"primitive-3"}}
    #[test] fn box_has_six_semantic_faces_and_twelve_edges() {
        let t=primitive_topology(scope(),PrimitiveTopologyKind::Box).unwrap();
        assert_eq!(t.features.len(),18);
        assert_eq!(t.features.iter().filter(|f|f.kind==TopologyEntityKind::Face).count(),6);
        assert_eq!(t.features.iter().filter(|f|f.kind==TopologyEntityKind::Edge).count(),12);
        assert!(t.features.iter().any(|f|f.role=="z.x+.y-"));
    }
    #[test] fn cylinder_has_only_analytic_rims_not_segments_or_seams() {
        let t=primitive_topology(scope(),PrimitiveTopologyKind::Cylinder).unwrap();
        assert_eq!(t.features.len(),5);
        assert_eq!(t.features.iter().filter(|f|f.kind==TopologyEntityKind::Face).count(),3);
        assert_eq!(t.features.iter().filter(|f|f.kind==TopologyEntityKind::Edge).map(|f|f.role).collect::<Vec<_>>(),vec!["rim.z-","rim.z+"]);
    }
    #[test] fn repeated_construction_ids_ignore_tessellation_and_camera() {
        let a=primitive_topology(scope(),PrimitiveTopologyKind::Cylinder).unwrap();
        let b=primitive_topology(scope(),PrimitiveTopologyKind::Cylinder).unwrap();
        assert_eq!(a,b);
    }
    #[test] fn scopes_and_primitive_type_do_not_alias() {
        let a=primitive_topology(TopologyScope{body_uid:"a:b",construction_uid:"c"},PrimitiveTopologyKind::Box).unwrap();
        let b=primitive_topology(TopologyScope{body_uid:"a",construction_uid:"b:c"},PrimitiveTopologyKind::Box).unwrap();
        let c=primitive_topology(TopologyScope{body_uid:"a:b",construction_uid:"c"},PrimitiveTopologyKind::Cylinder).unwrap();
        assert_ne!(a.features[0].uid,b.features[0].uid);
        assert_ne!(a.features[0].uid,c.features[0].uid);
    }
    #[test] fn instance_qualification_is_stable_without_reidentifying_source() {
        let a=primitive_topology(scope(),PrimitiveTopologyKind::Box).unwrap();
        let source=&a.features[0];
        let i1=instance_feature_uid("instance-1",source).unwrap();
        let i2=instance_feature_uid("instance-2",source).unwrap();
        assert_ne!(i1,i2);
        assert_eq!(i1,instance_feature_uid("instance-1",source).unwrap());
        assert!(i1.contains(&source.uid));
    }
    #[test] fn reject_missing_or_control_character_owners() {
        assert!(primitive_topology(TopologyScope{body_uid:"",construction_uid:"x"},PrimitiveTopologyKind::Box).is_err());
        assert!(primitive_topology(TopologyScope{body_uid:"a\n",construction_uid:"x"},PrimitiveTopologyKind::Box).is_err());
        let mut topology=primitive_topology(scope(),PrimitiveTopologyKind::Box).unwrap();
        let feature=topology.features.remove(0);
        assert!(instance_feature_uid("",&feature).is_err());
    }
}

#[cfg(test)]
mod evaluated_tests {
    use super::*;
    fn owner()->OwnedTopologyScope {OwnedTopologyScope{body_uid:"obj_0001".into(),
      construction_uid:"primitive".into(),instance_uid:Some("obj_0001".into())}}
    #[test] fn box_analytic_dimensions_change_but_18_feature_ids_do_not(){
        let a=evaluated_primitive_topology(Some(&owner()),"box",[40.,30.,20.]).unwrap();
        let b=evaluated_primitive_topology(Some(&owner()),"box",[80.,30.,20.]).unwrap();
        assert_eq!(a.status,"RESOLVED");assert_eq!(a.features.len(),18);
        assert_eq!(a.features.iter().map(|f|&f.uid).collect::<Vec<_>>(),
                   b.features.iter().map(|f|&f.uid).collect::<Vec<_>>());
        assert_ne!(a.features[0].geometry,b.features[0].geometry);
        let edge=a.features.iter().find(|f|f.role=="x.y-.z+").unwrap();
        assert_eq!(edge.geometry,AnalyticFeatureGeometry::Segment{
          start_mm:[-20.,-15.,10.],end_mm:[20.,-15.,10.]});
    }
    #[test] fn cylinder_two_analytic_rims_no_tessellation_seam(){
        let a=evaluated_primitive_topology(Some(&owner()),"cylinder",[24.,24.,60.]).unwrap();
        assert_eq!(a.features.len(),5);
        let rim=a.features.iter().find(|f|f.role=="rim.z+").unwrap();
        assert_eq!(rim.geometry,AnalyticFeatureGeometry::Circle{
          center_mm:[0.,0.,30.],normal:[0.,0.,1.],radius_mm:12.});
        assert!(a.features.iter().all(|f|f.instance_uid.as_deref().is_some_and(|id|id.starts_with("rw.kernel.instance-feature/1/"))));
    }
    #[test] fn unsupported_and_missing_ownership_never_invent_features(){
        let authored=owner();
        for (scope,kind) in [(None,"box"),(Some(&authored),"csg"),(None,"unknown")] {
            let snapshot=evaluated_primitive_topology(scope,kind,[10.;3]).unwrap();
            assert_eq!(snapshot.status,"UNRESOLVED_TOPOLOGY");
            assert!(snapshot.features.is_empty());
        }
    }
    #[test] fn authored_owner_change_must_change_feature_uids(){
        let first=owner();let mut second=owner();second.construction_uid="replacement".into();
        let a=evaluated_primitive_topology(Some(&first),"box",[10.;3]).unwrap();
        let b=evaluated_primitive_topology(Some(&second),"box",[10.;3]).unwrap();
        assert_ne!(a.features[0].uid,b.features[0].uid);
    }
}
