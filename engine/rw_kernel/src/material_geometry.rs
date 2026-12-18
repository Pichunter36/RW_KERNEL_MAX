//! BLOCK II CPU reference boundary. Evaluated triangle order is owned by the
//! geometry producer. These types are not a persisted MAS schema or GPU ABI.
//! No invented face UID, tangent basis, external resource authority or fallback.
use crate::{Mesh,Vec3,evaluation::GeometryInput};
use std::collections::{BTreeMap,BTreeSet};
use crate::surface::SurfaceRoleSection;

#[derive(Clone,Debug,PartialEq,Eq)]
pub struct BodySection {
    pub body_uid:String,
    pub visible:bool,
    pub first_triangle:usize,
    pub triangle_count:usize,
    pub first_vertex:usize,
    pub vertex_count:usize,
}
/// Producer-local role provenance, not a persisted face UID. A BodySet may
/// have actual primitive roles even when it lacks a qualified construction scope.
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct BodyRoleSection {pub body_uid:String,pub role:&'static str,pub first_triangle:usize,pub triangle_count:usize}
#[derive(Clone,Debug)]
pub(crate) struct EvaluatedMesh {pub mesh:Mesh,pub body_sections:Vec<BodySection>,pub surface_roles:Vec<SurfaceRoleSection>,pub body_roles:Vec<BodyRoleSection>}
impl EvaluatedMesh {
    pub(crate) fn section_bytes(&self)->usize {
        self.body_sections.iter().fold(0usize,|n,s|n.saturating_add(std::mem::size_of::<BodySection>()).saturating_add(s.body_uid.len()))
            .saturating_add(self.surface_roles.len().saturating_mul(std::mem::size_of::<SurfaceRoleSection>()))
            .saturating_add(self.body_roles.iter().fold(0usize,|n,s|n.saturating_add(std::mem::size_of::<BodyRoleSection>()).saturating_add(s.body_uid.len())))
    }
    pub(crate) fn validate_sections(&self)->Result<(),String>{
        let mut triangles=0usize;let mut vertices=0usize;let mut ids=BTreeSet::new();
        for s in &self.body_sections {
            if s.body_uid.is_empty()||!ids.insert(&s.body_uid)||s.first_triangle!=triangles||s.first_vertex!=vertices||(!s.visible&&(s.triangle_count!=0||s.vertex_count!=0)){return Err("MAS_BODY_SECTION_INVALID".into())}
            triangles=triangles.checked_add(s.triangle_count).ok_or("MAS_BODY_SECTION_OVERFLOW")?;
            vertices=vertices.checked_add(s.vertex_count).ok_or("MAS_BODY_SECTION_OVERFLOW")?;
            if vertices>self.mesh.vertices.len()||triangles>self.mesh.faces.len(){return Err("MAS_BODY_SECTION_BOUNDS".into())}
            for f in &self.mesh.faces[s.first_triangle..triangles] {
                if f.iter().any(|&i|(i as usize)<s.first_vertex||(i as usize)>=vertices){return Err("MAS_BODY_SECTION_CROSS_INDEX".into())}
            }
        }
        if !self.body_sections.is_empty()&&(triangles!=self.mesh.faces.len()||vertices!=self.mesh.vertices.len()){return Err("MAS_BODY_SECTION_COVERAGE".into())}
        let mut next=0usize;
        for role in &self.surface_roles {
            if role.role.is_empty()||role.first_triangle!=next||role.triangle_count==0{return Err("MAS_SURFACE_SECTION_INVALID".into())}
            next=next.checked_add(role.triangle_count).ok_or("MAS_SURFACE_SECTION_OVERFLOW")?;
        }
        if !self.surface_roles.is_empty()&&next!=self.mesh.faces.len(){return Err("MAS_SURFACE_SECTION_COVERAGE".into())}
        // Every role-bearing body has exact coverage; unsupported producers
        // may emit no roles. No role may cross another body's range.
        let mut roles=self.body_roles.iter().peekable();
        for body in &self.body_sections {
            let mut end=body.first_triangle;let mut any=false;
            while roles.peek().is_some_and(|s|s.body_uid==body.body_uid){
                let s=roles.next().ok_or("MAS_BODY_ROLE_ORDER")?;any=true;
                if !body.visible||s.role.is_empty()||s.first_triangle!=end||s.triangle_count==0{return Err("MAS_BODY_ROLE_INVALID".into())}
                end=end.checked_add(s.triangle_count).ok_or("MAS_BODY_ROLE_BOUNDS")?;
                if end>body.first_triangle+body.triangle_count{return Err("MAS_BODY_ROLE_BOUNDS".into())}
            }
            if any&&end!=body.first_triangle+body.triangle_count{return Err("MAS_BODY_ROLE_COVERAGE".into())}
        }
        if roles.next().is_some(){return Err("MAS_BODY_ROLE_ORDER".into())}
        Ok(())
    }
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct SemanticSurfaceSection {pub surface_uid:String,pub first_triangle:usize,pub triangle_count:usize}
/// Exact in-process evaluation snapshot. Existing revision/key are cache
/// identifiers, not cryptographic resource pins. Attributes below are leased
/// to this snapshot by borrow, not reattached by a guessed topology hash.
#[derive(Clone,Debug)]
pub struct GeometrySnapshot { object_uid:String, asset_revision:u64, geometry_key:u64, evaluated:EvaluatedMesh, surfaces:Vec<SemanticSurfaceSection>, body_surface_origins:BTreeMap<String,(String,String,&'static str)> }
impl GeometrySnapshot {
    pub(crate) fn new(input:&GeometryInput,mut evaluated:EvaluatedMesh)->Result<Self,String>{
        let mut surfaces=Vec::new();
        // Scope is qualified after cache lookup, so a shared mesh never carries
        // another object's authored UID. No scope => no semantic surface claims.
        let primitive=matches!(input.kind.as_str(),"box"|"cylinder")||input.kind=="body_set"&&input.bodies.as_ref().is_some_and(|set|set.bodies.len()==1&&set.bodies[0].visible&&set.bodies[0].position==[0.;3]&&matches!(set.bodies[0].geometry.kind.as_str(),"box"|"cylinder"));
        if primitive&&!evaluated.surface_roles.is_empty() {
            let topology=input.topology_snapshot()?;
            if topology.status=="RESOLVED"{
                let uid=topology.body_uid.as_ref().ok_or("MAS_SURFACE_BODY_UNRESOLVED")?;
                for section in &evaluated.surface_roles {
                    let feature=topology.features.iter().find(|f|f.kind=="face"&&f.role==section.role).ok_or("MAS_SURFACE_ROLE_UNRESOLVED")?;
                    surfaces.push(SemanticSurfaceSection{surface_uid:feature.uid.clone(),first_triangle:section.first_triangle,triangle_count:section.triangle_count});
                }
                if evaluated.body_sections.is_empty(){
                    evaluated.body_sections.push(BodySection{body_uid:uid.clone(),visible:true,first_triangle:0,triangle_count:evaluated.mesh.faces.len(),first_vertex:0,vertex_count:evaluated.mesh.vertices.len()});
                }
            }
        }
        Ok(Self{object_uid:input.object_id.clone(),asset_revision:input.asset_revision(),geometry_key:input.geometry_key(),evaluated,surfaces,body_surface_origins:BTreeMap::new()})
    }
    /// Qualify actual BodySet producer roles using the exact evaluated object's
    /// authored Output wiring. This is MAS only: no CAD topology/geometry claims
    /// for unproved branches, and no new persisted graph or renderer carrier.
    pub fn qualify_body_surfaces(&mut self,input:&GeometryInput,graph:&crate::operation_graph::OperationGraph)->Result<(),String>{
        use crate::operation_graph::{OUTPUT,MAKE_BODY,TRANSFORM_BODY,PRIMITIVE_BOX,PRIMITIVE_CYLINDER,PARAMETER_NODE};
        use crate::semantic_topology::{primitive_topology,TopologyScope,PrimitiveTopologyKind,TopologyEntityKind};
        if self.object_uid!=input.object_id||self.geometry_key!=input.geometry_key()||self.asset_revision!=input.asset_revision(){return Err("MAS_BODY_PROVENANCE_SNAPSHOT".into())}
        // Preserve the established singleton semantic IDs exactly.
        if !self.surfaces.is_empty()||input.kind!="body_set"{return Ok(())}
        let Some(set)=&input.bodies else{return Ok(())};
        if graph.node(&graph.output_node).map(|n|n.operation_id.as_str())!=Some(OUTPUT){return Ok(())}
        graph.check_cycles()?;
        let mut nodes=BTreeSet::new();if graph.nodes.iter().any(|n|!nodes.insert(n.id.as_str())){return Err("MAS_BODY_PROVENANCE_AMBIGUOUS".into())}
        let mut ports=BTreeSet::new();if graph.dynamic_ports.iter().filter(|p|p.node_id==graph.output_node).any(|p|!ports.insert(p.port_uid.as_str())){return Err("MAS_BODY_PROVENANCE_AMBIGUOUS".into())}
        let mut origins=BTreeMap::new();let mut surfaces=Vec::new();
        for body in &set.bodies {
            // OutputOperations publishes a direct Geometry/Body under its exact
            // dynamic port UID. Nested/unknown producers remain unresolved.
            if !graph.dynamic_ports.iter().any(|p|p.node_id==graph.output_node&&p.group_key=="bodies"&&p.port_uid==body.body_uid){continue}
            let mut links=graph.connections.iter().filter(|c|c.to_node==graph.output_node&&c.to_port==body.body_uid);
            let Some(mut wire)=links.next() else{continue};if links.next().is_some(){return Err("MAS_BODY_PROVENANCE_AMBIGUOUS".into())}
            let mut visited=BTreeSet::new();
            let proof=loop {
                if !visited.insert(wire.from_node.as_str()){return Err("MAS_BODY_PROVENANCE_AMBIGUOUS".into())}
                let Some(node)=graph.node(&wire.from_node) else{break None};
                let (kind,expected)=match node.operation_id.as_str(){PRIMITIVE_BOX=>(PrimitiveTopologyKind::Box,"box"),PRIMITIVE_CYLINDER=>(PrimitiveTopologyKind::Cylinder,"cylinder"),MAKE_BODY|TRANSFORM_BODY=>{
                    if wire.from_port!="body"{break None}
                    let port=if node.operation_id==MAKE_BODY{"geometry"}else{"body"};
                    let mut parents=graph.connections.iter().filter(|c|c.to_node==node.id);
                    let Some(parent)=parents.next() else{break None};if parents.next().is_some()||parent.to_port!=port{break None}
                    wire=parent;continue;
                },_=>break None};
                if wire.from_port!="geometry"||body.geometry.kind!=expected||graph.connections.iter().any(|c|c.to_node==node.id&&(c.from_port!="value"||graph.node(&c.from_node).map(|p|p.operation_id.as_str())!=Some(PARAMETER_NODE))){break None}
                break Some((node.id.as_str(),kind));
            };
            let Some((construction,kind))=proof else{continue};
            // Compose the actual persistent Object + local Body IDs without
            // interpreting or parsing any previously issued feature UID.
            let qualified=format!("{}:{}/{}:{}",input.object_id.len(),input.object_id,body.body_uid.len(),body.body_uid);
            let topology=primitive_topology(TopologyScope{body_uid:&qualified,construction_uid:construction},kind)?;
            let faces=topology.features.iter().filter(|f|f.kind==TopologyEntityKind::Face).collect::<Vec<_>>();
            let mut emitted=BTreeSet::new();
            for section in self.evaluated.body_roles.iter().filter(|s|s.body_uid==body.body_uid){
                let feature=faces.iter().find(|f|f.role==section.role).ok_or("MAS_BODY_SURFACE_ROLE_UNRESOLVED")?;
                emitted.insert(section.role);
                surfaces.push(SemanticSurfaceSection{surface_uid:feature.uid.clone(),first_triangle:section.first_triangle,triangle_count:section.triangle_count});
            }
            // Hidden bodies retain known authored targets but emit no triangles.
            if body.visible&&emitted.len()!=faces.len(){return Err("MAS_BODY_SURFACE_ROLE_COVERAGE".into())}
            for face in faces {if origins.insert(face.uid.clone(),(body.body_uid.clone(),construction.to_owned(),face.role)).is_some(){return Err("MAS_BODY_SURFACE_UID_COLLISION".into())}}
        }
        surfaces.sort_by_key(|s|s.first_triangle);
        self.surfaces=surfaces;self.body_surface_origins=origins;Ok(())
    }
    pub fn has_surface_target(&self,uid:&str)->bool{self.body_surface_origins.contains_key(uid)||self.surfaces.iter().any(|s|s.surface_uid==uid)}
    /// Copy only a proven same construction/body/role, never nearest geometry.
    pub fn copied_body_surface(&self,uid:&str,other:&Self)->Result<Option<String>,String>{
        let Some(origin)=self.body_surface_origins.get(uid) else{return Ok(None)};
        let mut targets=other.body_surface_origins.iter().filter(|(_,v)|*v==origin);
        let target=targets.next().ok_or("MAS_COPY_SURFACE_UNRESOLVED")?;
        if targets.next().is_some(){return Err("MAS_COPY_SURFACE_UNRESOLVED".into())}
        Ok(Some(target.0.clone()))
    }
    pub fn object_uid(&self)->&str{&self.object_uid}
    pub fn asset_revision(&self)->u64{self.asset_revision}
    pub fn geometry_key(&self)->u64{self.geometry_key}
    pub fn mesh(&self)->&Mesh{&self.evaluated.mesh}
    pub fn body_sections(&self)->&[BodySection]{&self.evaluated.body_sections}
    pub fn surface_sections(&self)->&[SemanticSurfaceSection]{&self.surfaces}
    pub fn body_role_sections(&self)->&[BodyRoleSection]{&self.evaluated.body_roles}
    pub fn producer_role_at(&self,triangle:usize)->Result<Option<&'static str>,String>{
        if triangle>=self.mesh().faces.len(){return Err("MAS_TRIANGLE_BOUNDS".into())}
        let roles=&self.evaluated.body_roles;
        if let Some(i)=roles.partition_point(|s|s.first_triangle<=triangle).checked_sub(1){
            let s=&roles[i];if triangle-s.first_triangle<s.triangle_count{return Ok(Some(s.role))}
        }
        Ok(self.evaluated.surface_roles.iter().find(|s|triangle>=s.first_triangle&&triangle-s.first_triangle<s.triangle_count).map(|s|s.role))
    }
    pub fn surface_at(&self,triangle:usize)->Result<Option<&str>,String>{
        if triangle>=self.mesh().faces.len(){return Err("MAS_TRIANGLE_BOUNDS".into())}
        Ok(self.surfaces.iter().find(|s|triangle>=s.first_triangle&&triangle-s.first_triangle<s.triangle_count).map(|s|s.surface_uid.as_str()))
    }
    pub fn body_at(&self,triangle:usize)->Result<Option<&str>,String>{
        if triangle>=self.mesh().faces.len(){return Err("MAS_TRIANGLE_BOUNDS".into())}
        if self.body_sections().is_empty(){return Ok(None)}
        self.body_sections().iter().find(|s|triangle>=s.first_triangle&&triangle-s.first_triangle<s.triangle_count).map(|s|Some(s.body_uid.as_str())).ok_or_else(||"MAS_BODY_SECTION_COVERAGE".into())
    }
}
/// Local material references only at this stage. Stable slot UID is distinct
/// from the local discrete display number and any GPU record index.
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct MaterialSlot {pub uid:String,pub number:u32,pub material_uid:String}
#[derive(Clone,Debug,Default)]
pub struct MaterialSet {pub object_default:Option<String>,pub slots:Vec<MaterialSlot>,pub body_assignments:Vec<(String,String)>,pub surface_assignments:Vec<(String,String)>}
#[derive(Clone,Debug,PartialEq,Eq)]
pub enum ResolvedMaterial { DefaultNeutral, Local(String) }
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct MaterialSection {pub first_triangle:usize,pub triangle_count:usize,pub slot_uid:Option<String>,pub material:ResolvedMaterial}
fn valid_uid(s:&str)->bool{!s.is_empty()&&s.len()<=128&&!s.chars().any(char::is_control)}
/// Reference binding: explicit target errors are not Default Neutral.
/// Hidden body assignments remain validated but emit no triangle section.
/// Surface targets require producer roles qualified by an existing semantic UID.
/// Editable face/Boolean targets are not admitted by this reference API.
pub fn resolve_material_sections(snapshot:&GeometrySnapshot,set:&MaterialSet,overrides:&[(String,String)],known_materials:&BTreeSet<String>)->Result<Vec<MaterialSection>,String>{
    let material=|uid:&str|->Result<ResolvedMaterial,String>{if !valid_uid(uid)||!known_materials.contains(uid){Err("MAS_EXPLICIT_MATERIAL_MISSING".into())}else{Ok(ResolvedMaterial::Local(uid.into()))}};
    let default=match &set.object_default{Some(uid)=>material(uid)?,None=>ResolvedMaterial::DefaultNeutral};
    let mut slots=BTreeMap::new();let mut numbers=BTreeSet::new();
    for slot in &set.slots{
        if !valid_uid(&slot.uid)||!numbers.insert(slot.number)||slots.insert(slot.uid.as_str(),material(&slot.material_uid)?).is_some(){return Err("MAS_SLOT_DUPLICATE_OR_INVALID".into())}
    }
    let mut overridden=BTreeSet::new();
    for (uid,reference) in overrides{
        if !overridden.insert(uid.as_str()){return Err("MAS_OVERRIDE_DUPLICATE".into())}
        *slots.get_mut(uid.as_str()).ok_or("MAS_OVERRIDE_SLOT_MISSING")?=material(reference)?;
    }
    let mut assigned=BTreeMap::new();
    for (body,slot) in &set.body_assignments {
        if !snapshot.body_sections().iter().any(|s|s.body_uid==*body){return Err("MAS_BODY_TARGET_MISSING".into())}
        if !slots.contains_key(slot.as_str()){return Err("MAS_ASSIGNMENT_SLOT_MISSING".into())}
        if assigned.insert(body.as_str(),slot.as_str()).is_some(){return Err("MAS_ASSIGNMENT_DUPLICATE".into())}
    }
    let mut surface_slots=BTreeMap::new();
    for (surface,slot) in &set.surface_assignments {
        if !snapshot.has_surface_target(surface){return Err("MAS_SURFACE_TARGET_UNRESOLVED".into())}
        if !slots.contains_key(slot.as_str()){return Err("MAS_ASSIGNMENT_SLOT_MISSING".into())}
        if surface_slots.insert(surface.as_str(),slot.as_str()).is_some(){return Err("MAS_ASSIGNMENT_DUPLICATE".into())}
    }
    let resolve=|first_triangle,triangle_count,slot:Option<&str>|->Result<MaterialSection,String>{
        let resolved=match slot{Some(uid)=>slots.get(uid).ok_or("MAS_ASSIGNMENT_SLOT_MISSING")?.clone(),None=>default.clone()};
        Ok(MaterialSection{first_triangle,triangle_count,slot_uid:slot.map(str::to_owned),material:resolved})
    };
    if snapshot.body_sections().is_empty(){return Ok(if snapshot.mesh().faces.is_empty(){vec![]}else{vec![resolve(0,snapshot.mesh().faces.len(),None)?]})}
    let mut result=Vec::new();let mut surfaces=snapshot.surface_sections().iter().peekable();
    for body in snapshot.body_sections().iter().filter(|s|s.triangle_count>0){
        let slot=assigned.get(body.body_uid.as_str()).copied();
        let end=body.first_triangle.checked_add(body.triangle_count).ok_or("MAS_SECTION_COVERAGE")?;
        let mut next=body.first_triangle;
        while surfaces.peek().is_some_and(|s|s.first_triangle<end){
            let s=surfaces.next().ok_or("MAS_SECTION_COVERAGE")?;
            if s.first_triangle!=next||s.triangle_count==0{return Err("MAS_SECTION_COVERAGE".into())}
            next=next.checked_add(s.triangle_count).ok_or("MAS_SECTION_COVERAGE")?;
            if next>end{return Err("MAS_SECTION_COVERAGE".into())}
            result.push(resolve(s.first_triangle,s.triangle_count,surface_slots.get(s.surface_uid.as_str()).copied().or(slot))?);
        }
        if next==body.first_triangle{result.push(resolve(body.first_triangle,body.triangle_count,slot)?);}else if next!=end{return Err("MAS_SECTION_COVERAGE".into())}
    }
    if surfaces.next().is_some(){return Err("MAS_SECTION_COVERAGE".into())}
    Ok(result)
}
/// Transient material binding transport, independent of GPU ABI. The complete
/// triangle coverage is checked before constructing an owner table. Owner index
/// is deliberately NOT the persisted slot number or a compiled GPU record index.
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct SectionBinding {pub first_triangle:usize,pub triangle_count:usize,pub slot_uid:Option<String>,pub owner_index:u32}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct SectionPlan {pub owners:Vec<ResolvedMaterial>,pub bindings:Vec<SectionBinding>}
impl SectionPlan {
    pub fn from_sections(triangle_count:usize,sections:Vec<MaterialSection>)->Result<Self,String>{
        let mut owners=Vec::new();let mut bindings:Vec<SectionBinding>=Vec::new();let mut next=0usize;
        for section in sections{
            if section.first_triangle!=next||section.triangle_count==0{return Err("MAS_SECTION_COVERAGE".into())}
            next=next.checked_add(section.triangle_count).ok_or("MAS_SECTION_COVERAGE")?;
            if next>triangle_count{return Err("MAS_SECTION_COVERAGE".into())}
            let index=if let Some(i)=owners.iter().position(|v|v==&section.material){i}else{owners.push(section.material);owners.len()-1};
            let owner_index=u32::try_from(index).map_err(|_|"MAS_OWNER_BUDGET")?;
            // Coalesce only identical slot AND owner; distinct stable slots
            // sharing a material must still be distinguishable to picking.
            if let Some(last)=bindings.last_mut().filter(|v|v.owner_index==owner_index&&v.slot_uid==section.slot_uid){
                last.triangle_count=next-last.first_triangle;
            }else{bindings.push(SectionBinding{first_triangle:section.first_triangle,triangle_count:section.triangle_count,slot_uid:section.slot_uid,owner_index});}
        }
        if next!=triangle_count{return Err("MAS_SECTION_COVERAGE".into())}
        Ok(Self{owners,bindings})
    }
    pub fn at(&self,triangle:usize)->Result<&SectionBinding,String>{
        let index=self.bindings.partition_point(|s|s.first_triangle<=triangle);
        self.bindings.get(index.checked_sub(1).ok_or("MAS_TRIANGLE_BOUNDS")?).filter(|s|triangle-s.first_triangle<s.triangle_count).ok_or_else(||"MAS_TRIANGLE_BOUNDS".into())
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(rename_all="SCREAMING_SNAKE_CASE")]
pub enum AttributeDomain { Point, Corner }
/// Typed CPU reference only: explicitly linear RGBA or normalized Mask.
/// No implicit conversion, encoding guess, arbitrary attribute heap or GPU transport.
#[derive(Clone,Debug)]
pub enum AttributeValues { LinearRgba(Vec<[f32;4]>), Mask(Vec<f32>) }
#[derive(Clone,Copy,Debug,PartialEq)]
pub enum AttributeSample { LinearRgba([f32;4]), Mask(f32) }
impl AttributeValues {
    pub fn validated_size(&self)->Result<(usize,usize),String>{
        let (count,stride,valid)=match self{
            Self::LinearRgba(v)=>(v.len(),16,v.iter().all(|c|c.iter().all(|x|x.is_finite()&&*x>=0.0)&&c[3]<=1.0)),
            Self::Mask(v)=>(v.len(),4,v.iter().all(|x|x.is_finite()&&*x>=0.0&&*x<=1.0)),
        };
        if !valid{return Err("GAS_ATTRIBUTE_ADMISSION".into())}
        Ok((count,count.checked_mul(stride).ok_or("GAS_COUNT_OVERFLOW")?))
    }
}
/// Binding lifetime is the actual snapshot, so ordinal data cannot silently
/// migrate to a retessellated mesh. Persistence/hash/transport are later gates.
#[derive(Debug)]
pub struct GeometryAttribute<'a>{snapshot:&'a GeometrySnapshot,uid:String,revision:u64,domain:AttributeDomain,values:AttributeValues}
impl<'a> GeometryAttribute<'a>{
    pub fn admit(snapshot:&'a GeometrySnapshot,uid:String,revision:u64,domain:AttributeDomain,values:AttributeValues,max_bytes:usize)->Result<Self,String>{
        let count=match domain{AttributeDomain::Point=>snapshot.mesh().vertices.len(),AttributeDomain::Corner=>snapshot.mesh().faces.len().checked_mul(3).ok_or("GAS_COUNT_OVERFLOW")?};
        let (actual,bytes)=values.validated_size()?;
        if !valid_uid(&uid)||revision==0||actual!=count||bytes>max_bytes{return Err("GAS_ATTRIBUTE_ADMISSION".into())}
        Ok(Self{snapshot,uid,revision,domain,values})
    }
    pub fn uid(&self)->&str{&self.uid}
    pub fn revision(&self)->u64{self.revision}
    pub fn sample(&self,point:&SurfacePoint<'_>)->Result<AttributeSample,String>{
        if !std::ptr::eq(self.snapshot,point.snapshot){return Err("GAS_SNAPSHOT_MISMATCH".into())}
        let indices=match self.domain{AttributeDomain::Point=>self.snapshot.mesh().faces[point.triangle].map(|i|i as usize),AttributeDomain::Corner=>{let k=point.triangle*3;[k,k+1,k+2]}};
        let b=point.barycentric;
        let mix=|values:[f32;3]|->f32{(0..3).map(|i|f64::from(values[i])*b[i]).sum::<f64>() as f32};
        Ok(match &self.values{
            AttributeValues::LinearRgba(v)=>AttributeSample::LinearRgba(std::array::from_fn(|c|mix(indices.map(|i|v[i][c])))),
            AttributeValues::Mask(v)=>AttributeSample::Mask(mix(indices.map(|i|v[i]))),
        })
    }
}
/// Geometry-only subset of the SC contract. Object-space millimetres and
/// geometric normal, never pretend that a geometric normal is a tangent frame.
#[derive(Debug)]
pub struct SurfacePoint<'a>{snapshot:&'a GeometrySnapshot,triangle:usize,barycentric:[f64;3],pub position_mm:Vec3,pub geometric_normal:Vec3}
impl<'a> SurfacePoint<'a>{
    pub fn admit(snapshot:&'a GeometrySnapshot,triangle:usize,barycentric:[f64;3])->Result<Self,String>{
        if barycentric.iter().any(|x|!x.is_finite()||*x<0.0||*x>1.0)||(barycentric.iter().sum::<f64>()-1.0).abs()>1e-9{return Err("SC_BARYCENTRIC_INVALID".into())}
        let barycentric=barycentric.map(|x|x/barycentric.iter().sum::<f64>());
        let indices=snapshot.mesh().faces.get(triangle).ok_or("SC_TRIANGLE_BOUNDS")?;
        let vertices=&snapshot.mesh().vertices;
        let [a,b,c]=indices.map(|i|vertices.get(i as usize).copied());
        let (a,b,c)=(a.ok_or("SC_VERTEX_BOUNDS")?,b.ok_or("SC_VERTEX_BOUNDS")?,c.ok_or("SC_VERTEX_BOUNDS")?);
        let u=b-a;let v=c-a;let n=Vec3::new(u.y*v.z-u.z*v.y,u.z*v.x-u.x*v.z,u.x*v.y-u.y*v.x);
        let length=n.x.hypot(n.y).hypot(n.z);
        if !length.is_finite()||length<=0.0{return Err("SC_DEGENERATE_TRIANGLE".into())}
        let geometric_normal=Vec3::new(n.x/length,n.y/length,n.z/length);
        let [x,y,z]=barycentric;
        let position_mm=Vec3::new(a.x*x+b.x*y+c.x*z,a.y*x+b.y*y+c.y*z,a.z*x+b.z*y+c.z*z);
        if !position_mm.is_finite(){return Err("SC_POSITION_INVALID".into())}
        Ok(Self{snapshot,triangle,barycentric,position_mm,geometric_normal})
    }
    pub fn triangle(&self)->usize{self.triangle}
    pub fn barycentric(&self)->[f64;3]{self.barycentric}
    pub fn body_uid(&self)->Result<Option<&str>,String>{self.snapshot.body_at(self.triangle)}
    pub fn surface_uid(&self)->Result<Option<&str>,String>{self.snapshot.surface_at(self.triangle)}
}

/// CPU reference for the actual FP32 affine carrier used by the renderer.
/// Shading normals use inverse transpose; geometric normals additionally retain
/// transformed winding. Tangents use the forward linear transform. Mirroring
/// flips frame handedness, never the material/attribute domain.
#[derive(Clone,Copy,Debug)]
pub struct WorldShadingTransform{columns:[[f64;3];3],cofactors:[[f64;3];3],translation:[f64;3],orientation:f64}
#[derive(Clone,Copy,Debug,PartialEq,serde::Serialize)]
#[serde(rename_all="camelCase")]
pub struct WorldFrame{pub normal:[f64;3],pub tangent:[f64;3],pub bitangent:[f64;3],pub handedness:f64}
fn sc_dot(a:[f64;3],b:[f64;3])->f64{(0..3).map(|i|a[i]*b[i]).sum()}
fn sc_cross(a:[f64;3],b:[f64;3])->[f64;3]{[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
fn sc_unit(v:[f64;3])->Result<[f64;3],String>{let len=v[0].hypot(v[1]).hypot(v[2]);if !len.is_finite()||len<=1e-12{return Err("SC_WORLD_FRAME_DEGENERATE".into())}Ok(v.map(|x|x/len))}
fn sc_linear(columns:[[f64;3];3],v:[f64;3])->[f64;3]{std::array::from_fn(|i|(0..3).map(|j|columns[j][i]*v[j]).sum())}
impl WorldFrame{
 /// Strict CPU reference. Inputs are decoded tangent-space normals (not UNORM
 /// pixels), a strength in [0,1], and mapping rotation/signs from the binding.
 /// The existing GPU fallback policy is not changed by this diagnostic oracle.
 pub fn normal_ts(&self,decoded:[f64;3],strength:f64,rotation_rad:f64,address_sign:[f64;2])->Result<[f64;3],String>{
  if !strength.is_finite()||!(0.0..=1.0).contains(&strength)||!rotation_rad.is_finite()||address_sign.iter().any(|s|*s!=1.&&*s!= -1.)||decoded.iter().any(|x|!x.is_finite())||decoded[2]<0.{return Err("SC_NORMAL_TS_INPUT".into())}
  let m=sc_unit(decoded)?;
  if strength==0.||m[0]==0.&&m[1]==0.{return Ok(self.normal)}
  let (s,c)=rotation_rad.sin_cos();let x=m[0]*strength*address_sign[0];let y=m[1]*strength*address_sign[1];
  sc_unit(sc_linear([self.tangent,self.bitangent,self.normal],[c*x+s*y,-s*x+c*y,m[2]]))
 }
 /// Surface gradient of height h in millimetres, differentiated in metric UV
 /// millimetres. World edges and chart edges are from the same triangle. Solve
 /// the reciprocal metric of the two world edges, not normalized UV axes.
 /// This is a local differential reference, not displacement or a GPU target.
 pub fn height_normal_from_chart(&self,world_edges:[[f64;3];2],uv_edges_mm:[[f64;2];2],dh_duv:[f64;2])->Result<[f64;3],String>{
  if world_edges.iter().flatten().chain(uv_edges_mm.iter().flatten()).chain(dh_duv.iter()).any(|x|!x.is_finite()){return Err("SC_HEIGHT_INPUT".into())}
  let [u,v]=uv_edges_mm;let scale=u[0].hypot(u[1])*v[0].hypot(v[1]);
  if !scale.is_finite()||scale<=0.||(u[0]*v[1]-u[1]*v[0]).abs()<=1e-8*scale{return Err("SC_HEIGHT_CHART_DEGENERATE".into())}
  let [a,b]=world_edges;let aa=sc_dot(a,a);let ab=sc_dot(a,b);let bb=sc_dot(b,b);let det=aa*bb-ab*ab;
  if !det.is_finite()||det<=1e-12*aa*bb{return Err("SC_HEIGHT_SURFACE_DEGENERATE".into())}
  let ha=u[0]*dh_duv[0]+u[1]*dh_duv[1];let hb=v[0]*dh_duv[0]+v[1]*dh_duv[1];
  let ca=(bb*ha-ab*hb)/det;let cb=(aa*hb-ab*ha)/det;
  let g:[f64;3]=std::array::from_fn(|i|a[i]*ca+b[i]*cb);let gn=sc_dot(g,self.normal);
  sc_unit(std::array::from_fn(|i|self.normal[i]-(g[i]-gn*self.normal[i])))
 }
}
impl WorldShadingTransform{
 pub fn admit(world:[f32;16])->Result<Self,String>{
  if world.iter().any(|v|!v.is_finite())||world[3]!=0.||world[7]!=0.||world[11]!=0.||world[15]!=1.{return Err("SC_WORLD_TRANSFORM_INVALID".into())}
  let m=world.map(f64::from);let columns=[[m[0],m[1],m[2]],[m[4],m[5],m[6]],[m[8],m[9],m[10]]];
  let scale=columns.iter().flatten().map(|x|x.abs()).fold(0.0_f64,f64::max);
  if scale==0.{return Err("SC_WORLD_TRANSFORM_SINGULAR".into())}
  let normalized=columns.map(|c|c.map(|x|x/scale));
  let cofactors=[sc_cross(normalized[1],normalized[2]),sc_cross(normalized[2],normalized[0]),sc_cross(normalized[0],normalized[1])];
  let det=sc_dot(normalized[0],cofactors[0]);
  // Scale-independent admission; reject near-singular matrices instead of
  // producing a numerically unstable frame. This is not a GPU capability claim.
  if !det.is_finite()||det.abs()<=1e-12{return Err("SC_WORLD_TRANSFORM_SINGULAR".into())}
  Ok(Self{columns,cofactors,translation:[m[12],m[13],m[14]],orientation:det.signum()})
 }
 pub fn position(&self,local:[f64;3])->Result<[f64;3],String>{
  let v=sc_linear(self.columns,local);let p=std::array::from_fn(|i|v[i]+self.translation[i]);
  if p.iter().any(|x|!x.is_finite()||x.abs()>f32::MAX as f64){return Err("SC_WORLD_POSITION_INVALID".into())}Ok(p)
 }
 pub fn geometric_normal(&self,normal:[f64;3])->Result<[f64;3],String>{sc_unit(sc_linear(self.cofactors,sc_unit(normal)?))}
 pub fn frame(&self,normal:[f64;3],tangent:[f64;3],handedness:f64)->Result<WorldFrame,String>{
  if handedness!=1.&&handedness!= -1.{return Err("SC_WORLD_FRAME_HANDEDNESS".into())}
  let local_n=sc_unit(normal)?;let local_t=sc_unit(tangent)?;
  if sc_dot(local_n,local_t).abs()>1e-6{return Err("SC_WORLD_FRAME_NONORTHOGONAL".into())}
  let n=sc_unit(sc_linear(self.cofactors,local_n).map(|v|v*self.orientation))?;
  // Normalize forward tangent before Gram-Schmidt; magnitude is irrelevant.
  let t=sc_unit(sc_linear(self.columns,local_t))?;let d=sc_dot(n,t);
  let t=sc_unit(std::array::from_fn(|i|t[i]-n[i]*d))?;
  let sign=handedness*self.orientation;
  Ok(WorldFrame{normal:n,tangent:t,bitangent:sc_cross(n,t).map(|v|v*sign),handedness:sign})
 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{evaluation::{GeometryEvaluator,build_primitive},body_set::{BodyRecord,BodySet},provider_registry::GeometrySource,semantic_topology::OwnedTopologyScope};
    fn input(kind:&str)->GeometryInput{
        GeometryInput{object_id:"assembly".into(),asset_id:"asset".into(),kind:kind.into(),dimensions:[10.,10.,10.],visible:true,profile:None,segments:None,regions:None,bodies:None,sweep:None,primitive:None,topology_scope:None,operation_origin:None}
    }
    fn body(uid:&str,kind:&str,x:f64)->BodyRecord{
        BodyRecord{body_uid:uid.into(),name:uid.into(),geometry:GeometrySource{kind:kind.into(),dimensions:[10.,10.,10.],asset_id:None,profile:None,segments:if kind=="cylinder"{Some(8)}else{None},regions:None,bodies:None,sweep:None,primitive:None},position:[x,0.,0.],visible:true,material_bindings:vec![]}
    }
    fn materials()->BTreeSet<String>{["steel","coat","rubber"].into_iter().map(str::to_owned).collect()}
    fn slot(uid:&str,number:u32,material:&str)->MaterialSlot{MaterialSlot{uid:uid.into(),number,material_uid:material.into()}}
    #[test]
    fn four_body_sections_match_actual_mesh_and_assignment_edits_do_not_rebuild(){
        let mut i=input("body_set");
        let set=BodySet::new(vec![body("housing","box",0.),body("cap","cylinder",30.),body("seal","box",60.),body("fastener","cylinder",90.)]).unwrap();
        i.dimensions=set.bounds();i.bodies=Some(set);
        let mut evaluator=GeometryEvaluator::new();
        let snapshot=evaluator.native_geometry(&i).unwrap();
        assert_eq!(snapshot.mesh(),&build_primitive(&i).unwrap());
        assert_eq!(snapshot.body_sections().iter().map(|s|s.triangle_count).collect::<Vec<_>>(),vec![12,32,12,32]);
        assert_eq!(snapshot.body_at(12).unwrap(),Some("cap"));assert_eq!(snapshot.body_at(44).unwrap(),Some("seal"));
        assert!(snapshot.body_at(88).is_err());
        let mut assignment=MaterialSet{object_default:Some("steel".into()),slots:vec![slot("finish",1,"coat"),slot("seal",2,"rubber")],body_assignments:vec![("cap".into(),"finish".into()),("seal".into(),"seal".into())],surface_assignments:vec![]};
        let base=resolve_material_sections(&snapshot,&assignment,&[],&materials()).unwrap();
        assert_eq!(base[0].material,ResolvedMaterial::Local("steel".into()));assert_eq!(base[1].material,ResolvedMaterial::Local("coat".into()));assert_eq!(base[2].material,ResolvedMaterial::Local("rubber".into()));
        let other=resolve_material_sections(&snapshot,&assignment,&[("finish".into(),"steel".into())],&materials()).unwrap();assert_eq!(other[1].material,ResolvedMaterial::Local("steel".into()));assert_eq!(base[1].material,ResolvedMaterial::Local("coat".into()));
        assignment.slots.reverse();assert_eq!(resolve_material_sections(&snapshot,&assignment,&[],&materials()).unwrap(),base);
        let first=evaluator.evaluate(&[i.clone()]).unwrap();assert_eq!(first.cache_hits,1);assert_eq!(first.built,0);evaluator.acknowledge(first.revision).unwrap();
        i.bodies.as_mut().unwrap().bodies[1].material_bindings.push(serde_json::json!({"slotUid":"finish"}));
        assert_eq!(snapshot.geometry_key(),i.geometry_key());assert_eq!(snapshot.asset_revision(),i.asset_revision());
        let no_shape_change=evaluator.evaluate(&[i.clone()]).unwrap();assert_eq!(no_shape_change.built,0);assert_eq!(no_shape_change.reused,1);
        i.bodies.as_mut().unwrap().bodies[1].visible=false;
        let hidden=evaluator.native_geometry(&i).unwrap();assert_eq!(hidden.body_sections()[1].triangle_count,0);assert_eq!(hidden.body_at(12).unwrap(),Some("seal"));
        assert_eq!(resolve_material_sections(&hidden,&assignment,&[],&materials()).unwrap().len(),3);
        assignment.body_assignments.push(("missing".into(),"finish".into()));assert_eq!(resolve_material_sections(&hidden,&assignment,&[],&materials()).unwrap_err(),"MAS_BODY_TARGET_MISSING");
    }
    #[test]
    fn s197_four_body_producer_roles_preserve_exact_ranges_and_retessellation(){
        let mut i=input("body_set");
        let set=BodySet::new(vec![body("housing","box",0.),body("cap","cylinder",30.),body("seal","box",60.),body("fastener","cylinder",90.)]).unwrap();
        i.dimensions=set.bounds();i.bodies=Some(set);
        let mut evaluator=GeometryEvaluator::new();let a=evaluator.native_geometry(&i).unwrap();
        assert_eq!(a.mesh(),&build_primitive(&i).unwrap());assert!(a.surface_sections().is_empty());
        assert_eq!(a.body_role_sections().len(),60);
        for (tri,body,role) in [(0,"housing","z-"),(12,"cap","side"),(14,"cap","cap.z-"),(15,"cap","cap.z+"),(44,"seal","z-"),(56,"fastener","side")]{
            assert_eq!(a.body_at(tri).unwrap(),Some(body));assert_eq!(a.producer_role_at(tri).unwrap(),Some(role));assert_eq!(a.surface_at(tri).unwrap(),None);
        }
        let assignment=MaterialSet{object_default:None,slots:vec![slot("body0",0,"steel"),slot("body1",1,"coat"),slot("body2",2,"rubber"),slot("body3",3,"steel")],body_assignments:vec![("housing".into(),"body0".into()),("cap".into(),"body1".into()),("seal".into(),"body2".into()),("fastener".into(),"body3".into())],surface_assignments:vec![]};
        let original=resolve_material_sections(&a,&assignment,&[],&materials()).unwrap();assert_eq!(original.len(),4);
        let overridden=resolve_material_sections(&a,&assignment,&[("body3".into(),"rubber".into())],&materials()).unwrap();assert_eq!(original[..3],overridden[..3]);assert_ne!(original[3],overridden[3]);
        i.bodies.as_mut().unwrap().bodies[1].geometry.segments=Some(16);
        let b=evaluator.native_geometry(&i).unwrap();assert_eq!(b.body_at(76).unwrap(),Some("seal"));assert_eq!(b.producer_role_at(76).unwrap(),Some("z-"));
        assert_eq!(resolve_material_sections(&b,&assignment,&[],&materials()).unwrap().iter().map(|s|s.triangle_count).collect::<Vec<_>>(),vec![12,64,12,32]);
        i.bodies.as_mut().unwrap().bodies[1].visible=false;
        let c=evaluator.native_geometry(&i).unwrap();assert!(!c.body_role_sections().iter().any(|s|s.body_uid=="cap"));assert_eq!(c.body_at(12).unwrap(),Some("seal"));assert_eq!(c.producer_role_at(12).unwrap(),Some("z-"));
        let mut invalid=crate::geometry_builders::GeometryBuilderRegistry::with_builtins().build_with_regions(&i).unwrap();
        invalid.body_roles[0].triangle_count=13;assert!(invalid.validate_sections().is_err());
        assert!(c.producer_role_at(c.mesh().faces.len()).is_err());
    }
    #[test]
    fn cylinder_surface_uid_survives_retessellation_and_surface_overrides_body(){
        let mut i=input("cylinder");i.segments=Some(8);i.topology_scope=Some(OwnedTopologyScope{body_uid:"cylinder-body".into(),construction_uid:"cylinder-op".into(),instance_uid:Some("first".into())});
        let mut evaluator=GeometryEvaluator::new();let a=evaluator.native_geometry(&i).unwrap();
        let cap=a.surface_at(3).unwrap().unwrap().to_owned();let side=a.surface_at(0).unwrap().unwrap().to_owned();assert_ne!(cap,side);
        let set=MaterialSet{object_default:None,slots:vec![slot("body",0,"steel"),slot("cap",1,"coat")],body_assignments:vec![("cylinder-body".into(),"body".into())],surface_assignments:vec![(cap.clone(),"cap".into())]};
        let sections=resolve_material_sections(&a,&set,&[],&materials()).unwrap();assert_eq!(sections.iter().filter(|s|s.slot_uid.as_deref()==Some("cap")).map(|s|s.triangle_count).sum::<usize>(),8);
        i.segments=Some(16);let b=evaluator.native_geometry(&i).unwrap();assert_eq!(b.surface_at(3).unwrap(),Some(cap.as_str()));assert_eq!(b.surface_at(0).unwrap(),Some(side.as_str()));
        let sections=resolve_material_sections(&b,&set,&[],&materials()).unwrap();assert_eq!(sections.iter().filter(|s|s.slot_uid.as_deref()==Some("cap")).map(|s|s.triangle_count).sum::<usize>(),16);assert_eq!(sections.iter().map(|s|s.triangle_count).sum::<usize>(),64);
        let mut other=i.clone();other.object_id="second".into();other.topology_scope.as_mut().unwrap().body_uid="other-body".into();
        let c=evaluator.native_geometry(&other).unwrap();assert_eq!(b.geometry_key(),c.geometry_key());assert_eq!(b.mesh(),c.mesh());assert_ne!(b.surface_at(3).unwrap(),c.surface_at(3).unwrap());
        assert!(resolve_material_sections(&c,&set,&[],&materials()).is_err());
        i.topology_scope=None;let unresolved=evaluator.native_geometry(&i).unwrap();assert_eq!(unresolved.surface_at(3).unwrap(),None);assert!(resolve_material_sections(&unresolved,&set,&[],&materials()).is_err());
        assert_eq!(resolve_material_sections(&unresolved,&MaterialSet::default(),&[],&materials()).unwrap()[0].material,ResolvedMaterial::DefaultNeutral);
    }
    #[test]
    fn s234_mas_multibody_provenance_retessellation_and_mixed_coverage(){
        use crate::operation_graph::{OperationGraph,OperationRegistry,OperationNode,Connection,PRIMITIVE_BOX,PRIMITIVE_CYLINDER,SOURCE};
        let registry=OperationRegistry::with_builtins();let mut graph=OperationGraph::primitive_default(PRIMITIVE_BOX).unwrap();
        let mut cyl=OperationGraph::primitive_default(PRIMITIVE_CYLINDER).unwrap().nodes.into_iter().find(|n|n.id=="primitive").unwrap();cyl.id="cap".into();graph.insert(cyl).unwrap();
        graph.insert(OperationNode{id:"opaque-source".into(),operation_id:SOURCE.into(),parameters:serde_json::json!({}),position:[0.;2],extensions:BTreeMap::new()}).unwrap();
        for node in ["cap","primitive","opaque-source"]{let port=graph.add_port(&registry,"output","bodies").unwrap();graph.connect(&registry,Connection{from_node:node.into(),from_port:"geometry".into(),to_node:"output".into(),to_port:port}).unwrap();}
        let mut i=input("body_set");i.bodies=Some(BodySet::new(vec![body("port_0001","box",0.),body("port_0002","cylinder",30.),body("port_0003","box",60.),body("port_0004","box",90.)]).unwrap());i.dimensions=i.bodies.as_ref().unwrap().bounds();
        let mut eval=GeometryEvaluator::new();let mut a=eval.native_geometry(&i).unwrap();let mesh=a.mesh().clone();a.qualify_body_surfaces(&i,&graph).unwrap();assert_eq!(a.mesh(),&mesh);
        let top=a.surface_at(15).unwrap().unwrap().to_owned();assert_eq!(a.producer_role_at(15).unwrap(),Some("cap.z+"));assert_ne!(a.surface_at(0).unwrap(),a.surface_at(44).unwrap());assert_eq!(a.surface_at(56).unwrap(),None);
        let set=MaterialSet{object_default:Some("steel".into()),slots:vec![slot("cap",9,"coat"),slot("body",2,"rubber")],body_assignments:vec![("port_0002".into(),"body".into())],surface_assignments:vec![(top.clone(),"cap".into())]};
        let make_plan=|s:&GeometrySnapshot,overrides:&[(String,String)]|SectionPlan::from_sections(s.mesh().faces.len(),resolve_material_sections(s,&set,overrides,&materials()).unwrap()).unwrap();
        let first=make_plan(&a,&[]);assert_eq!(first.at(15).unwrap().slot_uid.as_deref(),Some("cap"));assert_eq!(first.at(12).unwrap().slot_uid.as_deref(),Some("body"));assert_eq!(first.at(56).unwrap().slot_uid,None);
        i.bodies.as_mut().unwrap().bodies[1].geometry.segments=Some(16);let mut b=eval.native_geometry(&i).unwrap();b.qualify_body_surfaces(&i,&graph).unwrap();assert_eq!(b.surface_at(15).unwrap(),Some(top.as_str()));assert_eq!(make_plan(&b,&[]).bindings.iter().filter(|s|s.slot_uid.as_deref()==Some("cap")).map(|s|s.triangle_count).sum::<usize>(),16);
        let mut copy=i.clone();copy.object_id="copy".into();let mut c=eval.native_geometry(&copy).unwrap();c.qualify_body_surfaces(&copy,&graph).unwrap();assert_eq!(b.geometry_key(),c.geometry_key());assert_eq!(b.mesh(),c.mesh());assert_ne!(c.surface_at(15).unwrap(),Some(top.as_str()));assert_eq!(b.copied_body_surface(&top,&c).unwrap().as_deref(),c.surface_at(15).unwrap());assert!(resolve_material_sections(&c,&set,&[],&materials()).is_err());
        i.bodies.as_mut().unwrap().bodies[1].visible=false;let mut hidden=eval.native_geometry(&i).unwrap();hidden.qualify_body_surfaces(&i,&graph).unwrap();assert!(hidden.has_surface_target(&top));assert!(make_plan(&hidden,&[]).bindings.iter().all(|s|s.slot_uid.is_none()));
        let mut bad=graph.clone();let duplicate=bad.connections.iter().find(|c|c.to_port=="port_0002").unwrap().clone();bad.connections.push(duplicate);let mut rejected=eval.native_geometry(&i).unwrap();assert!(rejected.qualify_body_surfaces(&i,&bad).is_err());assert!(rejected.surface_sections().is_empty());
    }
    #[test]
    fn section_plan_keeps_slot_identity_separate_from_transient_owner_and_checks_coverage(){
        let section=|first,count,slot:&str|MaterialSection{first_triangle:first,triangle_count:count,slot_uid:Some(slot.into()),material:ResolvedMaterial::Local("steel".into())};
        let plan=SectionPlan::from_sections(8,vec![section(0,2,"a"),section(2,2,"a"),section(4,4,"b")]).unwrap();
        assert_eq!(plan.owners,vec![ResolvedMaterial::Local("steel".into())]);assert_eq!(plan.bindings.len(),2);assert_eq!(plan.at(3).unwrap().triangle_count,4);assert_eq!(plan.at(4).unwrap().slot_uid.as_deref(),Some("b"));assert_eq!(plan.at(7).unwrap().owner_index,0);
        assert!(plan.at(8).is_err());assert!(SectionPlan::from_sections(8,vec![section(0,3,"a"),section(4,4,"b")]).is_err());assert!(SectionPlan::from_sections(8,vec![section(0,9,"a")]).is_err());assert!(SectionPlan::from_sections(8,vec![section(0,4,"a")]).is_err());
    }
    #[test]
    fn point_and_corner_attributes_use_exact_triangle_order_and_snapshot(){
        let i=input("box");let mut evaluator=GeometryEvaluator::new();let a=evaluator.native_geometry(&i).unwrap();
        let point=SurfacePoint::admit(&a,0,[0.25,0.25,0.5]).unwrap();
        assert_eq!(point.geometric_normal,Vec3::new(0.,0.,-1.));
        assert_eq!(point.position_mm.z,-5.);
        let mut colors=vec![[0.,0.,0.,1.];a.mesh().vertices.len()];let [x,y,z]=a.mesh().faces[0].map(|v|v as usize);
        colors[x]=[1.,0.,0.,1.];colors[y]=[0.,1.,0.,1.];colors[z]=[0.,0.,1.,1.];
        let color=GeometryAttribute::admit(&a,"color".into(),1,AttributeDomain::Point,AttributeValues::LinearRgba(colors),1024).unwrap();
        assert_eq!(color.sample(&point).unwrap(),AttributeSample::LinearRgba([0.25,0.25,0.5,1.]));
        let mut values=vec![0.;a.mesh().faces.len()*3];values[0]=1.;values[1]=1.;
        let mask=GeometryAttribute::admit(&a,"mask".into(),2,AttributeDomain::Corner,AttributeValues::Mask(values),1024).unwrap();assert_eq!(mask.sample(&point).unwrap(),AttributeSample::Mask(0.5));
        let adjacent=SurfacePoint::admit(&a,1,[1.,0.,0.]).unwrap();assert_eq!(a.mesh().faces[0][0],a.mesh().faces[1][0]);assert_eq!(mask.sample(&adjacent).unwrap(),AttributeSample::Mask(0.));
        let mut resized=i.clone();resized.dimensions[0]=20.;let b=evaluator.native_geometry(&resized).unwrap();let next=SurfacePoint::admit(&b,0,[1.,0.,0.]).unwrap();assert_eq!(mask.sample(&next).unwrap_err(),"GAS_SNAPSHOT_MISMATCH");
        assert!(SurfacePoint::admit(&a,0,[1.,1.,0.]).is_err());assert!(SurfacePoint::admit(&a,99,[1.,0.,0.]).is_err());
        assert!(GeometryAttribute::admit(&a,"invalid".into(),1,AttributeDomain::Point,AttributeValues::Mask(vec![f32::NAN;8]),1024).is_err());
        assert!(GeometryAttribute::admit(&a,"invalid".into(),1,AttributeDomain::Point,AttributeValues::Mask(vec![1.;7]),1024).is_err());
        assert!(GeometryAttribute::admit(&a,"invalid".into(),1,AttributeDomain::Point,AttributeValues::Mask(vec![1.;8]),31).is_err());
    }
}

#[cfg(test)]
mod world_sc_tests{
 use super::*;
 #[test]fn s198_normal_ts_and_metric_height_reference(){
  let identity=WorldShadingTransform::admit([1.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.]).unwrap();
  let f=identity.frame([0.,0.,1.],[1.,0.,0.],1.).unwrap();
  let near=|actual:[f64;3],expected:[f64;3]|{for i in 0..3{assert!((actual[i]-expected[i]).abs()<1e-9,"{actual:?} != {expected:?}");}};
  near(f.normal_ts([0.6,0.,0.8],1.,0.,[1.,1.]).unwrap(),[0.6,0.,0.8]);
  near(f.normal_ts([0.6,0.,0.8],1.,std::f64::consts::FRAC_PI_2,[1.,1.]).unwrap(),[0.,-0.6,0.8]);
  near(f.normal_ts([0.6,0.,0.8],1.,0.,[-1.,1.]).unwrap(),[-0.6,0.,0.8]);
  near(f.normal_ts([0.6,0.,0.8],0.,0.,[1.,1.]).unwrap(),[0.,0.,1.]);
  near(f.normal_ts([0.6,0.,0.8],0.5,0.,[1.,1.]).unwrap(),sc_unit([0.3,0.,0.8]).unwrap());
  assert!(f.normal_ts([0.,0.,-1.],1.,0.,[1.,1.]).is_err());assert!(f.normal_ts([0.,0.,0.],0.,0.,[1.,1.]).is_err());
  // Skewed metric chart: h=.2u+.4v, a=(2,0), b=(1,3), chart
  // edges=(4,0),(2,3). World derivatives are independently .4,.4.
  let edges=[[2.,0.,0.],[1.,3.,0.]];let chart=[[4.,0.],[2.,3.]];
  near(f.height_normal_from_chart(edges,chart,[0.2,0.4]).unwrap(),sc_unit([-0.4,-0.4,1.]).unwrap());
  near(f.height_normal_from_chart(edges,chart,[0.,0.]).unwrap(),[0.,0.,1.]);
  assert!(f.height_normal_from_chart(edges,[[1.,0.],[2.,0.]],[0.,0.]).is_err());
  assert!(f.height_normal_from_chart([[1.,0.,0.],[2.,0.,0.]],chart,[0.2,0.4]).is_err());
  let mirror=WorldShadingTransform::admit([-2.,0.,0.,0.,0.,3.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.]).unwrap().frame([0.,0.,1.],[1.,0.,0.],1.).unwrap();
  near(mirror.normal_ts([0.6,0.,0.8],1.,0.,[1.,1.]).unwrap(),[-0.6,0.,0.8]);
  near(mirror.height_normal_from_chart([[-2.,0.,0.],[0.,3.,0.]],[[1.,0.],[0.,1.]],[0.2,0.3]).unwrap(),sc_unit([0.1,-0.1,1.]).unwrap());
 }
 #[test]fn world_frame_nonuniform_mirror_and_winding(){
  let m=[-2.,0.,0.,0.,1.,3.,0.,0.,0.,0.,4.,0.,10.,20.,30.,1.];
  let w=WorldShadingTransform::admit(m).unwrap();
  assert_eq!(w.position([1.,2.,3.]).unwrap(),[10.,26.,42.]);
  assert_eq!(w.geometric_normal([0.,0.,1.]).unwrap(),[0.,0.,-1.]);
  let f=w.frame([0.,0.,1.],[1.,0.,0.],1.).unwrap();
  assert_eq!(f.normal,[0.,0.,1.]);assert_eq!(f.tangent,[-1.,0.,0.]);assert_eq!(f.bitangent,[0.,1.,0.]);assert_eq!(f.handedness,-1.);
  let n=sc_unit([1.,1.,1.]).unwrap();let t=sc_unit([1.,-1.,0.]).unwrap();let f=w.frame(n,t,-1.).unwrap();
  assert!(sc_dot(f.normal,f.tangent).abs()<1e-9);assert!((sc_dot(f.normal,f.normal)-1.).abs()<1e-9);assert!((sc_dot(sc_cross(f.normal,f.tangent),f.bitangent)-1.).abs()<1e-9);
  let mut singular=m;singular[10]=0.;assert!(WorldShadingTransform::admit(singular).is_err());
  assert!(w.frame([0.,0.,1.],[0.,0.,1.],1.).is_err());
 }
}
