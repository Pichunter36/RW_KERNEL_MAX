//! III-A1.5a private fixed-op candidate. No artifact residency or public ABI.
//! Lower only scalar/color/mask roots; F is an exact source sampled at explicit
//! LOD by the renderer proof. Composed F, normals and Bundle sinks fail closed.
use super::{composition::PointOp, diagnostic, Constant, Dependency, ExecutionClass, ExecutionPlan, PlanValue, Slot};
use crate::{contracts::Diagnostic, generator_sources::GeneratorAddressMode};
use rw_texture_engine::PortType;
use std::collections::{BTreeMap, BTreeSet};

type Result<T> = std::result::Result<T, Diagnostic>;
pub const MAX_RECORDS: usize = 32;
pub const MAX_PROGRAMS: usize = 64;
pub const MAX_IMAGES: usize = 8;
pub const MAX_OWNERS: usize = 20_000;
pub const NONE: u32 = u32::MAX;
const OP_LITERAL: u32 = 0;
const OP_SAMPLE: u32 = 1;
const OP_INTERSECTION: u32 = 2;
const OP_PRODUCT: u32 = 3;
const OP_UNION: u32 = 4;
const OP_DIFFERENCE: u32 = 5;
const OP_INVERT: u32 = 6;
const OP_XOR: u32 = 7;
const OP_ADD: u32 = 8;
const OP_BLEND: u32 = 9;
const OP_MULTIPLY: u32 = 10;
const OP_AFFINE: u32 = 11;
const OP_PHYSICAL_IOR: u32 = 12;
// Private context-enabled VM opcode; forbidden by ordinary production admission.
const OP_GAS: u32 = 13;
const KIND_SCALAR: u32 = 1;
const KIND_MASK: u32 = 2;
const KIND_COLOR: u32 = 3;
const KIND_COAT_IOR: u32 = 4;
const KIND_SPECULAR_IOR: u32 = 5;
// Private candidate layout, mirrored in rw_material_execution_poc.h/.hlsli.
// Integers include exact f32 bits. No implicit layout padding, no wire reader.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Instruction { meta: [u32; 8], bits: [u32; 8] }
const _: () = { assert!(std::mem::size_of::<Instruction>() == 64); assert!(std::mem::offset_of!(Instruction,bits) == 32); };
impl Instruction {
    pub fn meta(&self) -> &[u32; 8] { &self.meta }
    pub fn bits(&self) -> &[u32; 8] { &self.bits }
    fn new(op: u32, kind: u32) -> Self {
        Self { meta: [op, kind, NONE, NONE, NONE, NONE, 0, 0], bits: [0; 8] }
    }
}
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span { pub first: u32, pub count: u32 }
const _: () = assert!(std::mem::size_of::<Span>() == 8);
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    identity: String,
    instructions: Vec<Instruction>,
    sources: Vec<Dependency>,
}
impl Program {
    pub fn identity(&self) -> &str { &self.identity }
    pub fn instructions(&self) -> &[Instruction] { &self.instructions }
    pub fn sources(&self) -> &[Dependency] { &self.sources }
}
/// Separate type prevents a context-bearing program from accidentally being
/// packed by the ordinary texture-only `pack_owners` / Execution ingress.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeometryProgram { program: Program, bindings: Vec<super::GeometrySelector> }
impl GeometryProgram {
    pub fn identity(&self)->&str{self.program.identity()}
    pub fn instructions(&self)->&[Instruction]{self.program.instructions()}
    pub fn sources(&self)->&[Dependency]{self.program.sources()}
    pub fn bindings(&self)->&[super::GeometrySelector]{&self.bindings}
}
/// Only the regional resource preparation path may pack these together.
#[derive(Clone,Debug,PartialEq,Eq)]
pub enum ResourceProgram { Texture(Program), Geometry(GeometryProgram) }
impl ResourceProgram {
    pub fn instructions(&self)->&[Instruction]{match self{Self::Texture(p)=>p.instructions(),Self::Geometry(p)=>p.instructions()}}
}
pub fn pack_resource_programs(programs:&[ResourceProgram])->Result<OwnerTable>{
    let refs=programs.iter().map(|p|match p{ResourceProgram::Texture(p)=>p,ResourceProgram::Geometry(p)=>&p.program}).collect::<Vec<_>>();
    pack_owners(&refs,&(0..refs.len()).collect::<Vec<_>>())
}
#[derive(Debug)]
pub struct OwnerTable {
    instructions: Vec<Instruction>, spans: Vec<Span>, owners: Vec<u32>, sources: Vec<Dependency>,
}
impl OwnerTable {
    pub fn instructions(&self) -> &[Instruction] { &self.instructions }
    pub fn spans(&self) -> &[Span] { &self.spans }
    pub fn owners(&self) -> &[u32] { &self.owners }
    pub fn sources(&self) -> &[Dependency] { &self.sources }
    /// Metadata only. No GPU allocation, descriptor or fence budget claim.
    pub fn table_bytes(&self) -> usize { self.instructions.len()*64 + self.spans.len()*8 + self.owners.len()*4 }
}
fn fail(code: &str, root: &str, msg: &str) -> Diagnostic { diagnostic(code, root, msg) }
fn kind(ty: PortType) -> Option<u32> {
    match ty { PortType::Float | PortType::FieldFloat => Some(KIND_SCALAR), PortType::FieldMask => Some(KIND_MASK), PortType::Color3 | PortType::FieldColor3 => Some(KIND_COLOR), _ => None }
}
fn mask_opcode(id: &str) -> Option<u32> {
    match id { "mask.intersection@1" => Some(OP_INTERSECTION), "mask.multiply@1" => Some(OP_PRODUCT), "mask.union@1" => Some(OP_UNION), "mask.difference@1" => Some(OP_DIFFERENCE), "mask.invert@1" => Some(OP_INVERT), "mask.xor@1" => Some(OP_XOR), "mask.add@1" => Some(OP_ADD), _ => None }
}
/// A root-specific program. Only reachable records are emitted; source records
/// are represented by exact dependency descriptors, not duplicated instructions.
/// No JSON detail parsing: mapping and op come from the sealed typed plan.
pub fn lower_root(plan: &ExecutionPlan, root: &str, cancel: impl FnMut() -> bool) -> Result<Program> {
    lower_root_inner(plan,root,None,cancel)
}
/// Binding order is the complete effective owner demand, sorted by UID. RGB
/// and channel projections share one RGBA binding. A mask is a separate type.
/// No name lookup or selector-derived resource index reaches the shader.
pub fn lower_geometry_root(plan:&ExecutionPlan,root:&str,bindings:&[super::GeometrySelector],cancel:impl FnMut()->bool)->Result<GeometryProgram>{
    use super::GeometryProjection::*;
    if bindings.is_empty()||bindings.len()>65536||bindings.iter().any(|b|!b.valid()||!matches!(b.projection,Rgb|Mask))||bindings.windows(2).any(|w|w[0].uid>=w[1].uid){return Err(fail("MAT_GPU_GAS_BINDINGS",root,"invalid owner selector layout"));}
    if plan.geometry_demands(root)?.is_empty(){return Err(fail("MAT_GPU_GAS_ROOT",root,"no effective geometry source"));}
    let mut program=lower_root_inner(plan,root,Some(bindings),cancel)?;
    // Same sealed root can have different ordinal layouts on different owners.
    // Hash the full typed layout, not merely the root or authoring names.
    use sha2::{Digest,Sha256};
    let mut h=Sha256::new();h.update(b"RW_GAS_VM_PROGRAM_1\0");h.update(program.identity.as_bytes());
    let encoded=serde_json::to_vec(bindings).map_err(|_|fail("MAT_GPU_GAS_BINDINGS",root,"selector serialization"))?;
    h.update(encoded);program.identity=format!("{:x}",h.finalize());
    Ok(GeometryProgram{program,bindings:bindings.to_vec()})
}
fn lower_root_inner(plan: &ExecutionPlan, root: &str, bindings:Option<&[super::GeometrySelector]>, mut cancel: impl FnMut() -> bool) -> Result<Program> {
    let target = *plan.roots().get(root).ok_or_else(|| fail("MAT_GPU_ROOT",root,"unknown root"))?;
    let mut required = BTreeSet::new();
    let mut stack = vec![target];
    while let Some(i) = stack.pop() {
        if cancel() { return Err(fail("MAT_GPU_CANCELLED",root,"cancelled")); }
        if !required.insert(i) { continue; }
        let n = &plan.nodes()[i];
        if n.geometry_selector().is_some()&&bindings.is_none(){return Err(fail("MAT_GPU_CONTEXT_TRANSPORT_PENDING",root,"geometry source is not admitted by the current GPU VM"));}
        if n.sampling().is_some() {
            // F source must be a leaf; do not lower prefilter composition as D.
            let f = &plan.nodes()[n.inputs()[0]];
            if f.dependency().is_none() { return Err(fail("MAT_GPU_ROUTE",root,"composed F needs verified artifact compiler")); }
        } else {
            if n.class() == ExecutionClass::Field { return Err(fail("MAT_GPU_ROUTE",root,"raw field requires explicit sampling")); }
            stack.extend(n.inputs().iter().copied());
        }
        if required.len() > MAX_RECORDS { return Err(fail("MAT_GPU_BUDGET",root,"program record limit")); }
    }
    let mut instructions = Vec::new();
    let mut sources = Vec::new();
    let mut remap = BTreeMap::new();
    for i in required {
        if cancel() { return Err(fail("MAT_GPU_CANCELLED",root,"cancelled")); }
        let n = &plan.nodes()[i];
        let ty = match n.value() { PlanValue::Constant(c) => c.ty(), PlanValue::Typed(t) => *t, _ => return Err(fail("MAT_GPU_TYPE",root,"project Bundle slots explicitly")) };
        let k = kind(ty).ok_or_else(|| fail("MAT_GPU_TYPE",root,"normal/frame and physical types not qualified"))?;
        let mut r = if let PlanValue::Constant(c) = n.value() {
            let mut r = Instruction::new(OP_LITERAL,k);
            let v = match c { Constant::Float(v)|Constant::Mask(v) => [*v,0.0,0.0], Constant::Color(v) => *v, _ => return Err(fail("MAT_GPU_TYPE",root,"normal frame not qualified")) };
            for (dst,value) in r.bits.iter_mut().zip(v) { *dst=value.to_bits(); }
            r
        } else if let Some(s)=n.geometry_selector(){
            use super::{GeometryDomain,GeometryProjection::*};
            let bs=bindings.ok_or_else(||fail("MAT_GPU_CONTEXT_TRANSPORT_PENDING",root,"missing hit context"))?;
            let ordinal=bs.binary_search_by(|b|b.uid.as_str().cmp(&s.uid)).map_err(|_|fail("MAT_GPU_GAS_BINDINGS",root,"missing selector"))?;
            let expected=if s.projection==Mask{Mask}else{Rgb};
            if bs[ordinal].domain!=s.domain||bs[ordinal].projection!=expected{return Err(fail("MAT_GPU_GAS_BINDINGS",root,"selector type mismatch"));}
            let mut r=Instruction::new(OP_GAS,k);
            r.meta[5]=ordinal as u32;
            let domain=match s.domain{GeometryDomain::Point=>0,GeometryDomain::Corner=>1};
            let projection=match s.projection{Rgb=>0,Red=>1,Green=>2,Blue=>3,Alpha=>4,Mask=>5};
            r.meta[6]=domain|(projection<<1);
            r
        } else if let Some(mapping) = n.sampling() {
            let dep = plan.nodes()[n.inputs()[0]].dependency().unwrap();
            let image = if let Some(i) = sources.iter().position(|d| d == dep) { i } else {
                if sources.len() == MAX_IMAGES { return Err(fail("MAT_GPU_BUDGET",root,"source limit")); }
                sources.push(dep.clone()); sources.len()-1
            };
            let mut r = Instruction::new(OP_SAMPLE,k);
            r.meta[5] = image as u32;
            r.meta[6] = match mapping.address { GeneratorAddressMode::Wrap=>0, GeneratorAddressMode::Clamp=>1, GeneratorAddressMode::Mirror=>2 };
            let (sin,cos) = mapping.transform.rotation_deg.to_radians().sin_cos();
            let v = [mapping.repeat_mm[0] as f32, mapping.repeat_mm[1] as f32, cos as f32, sin as f32, mapping.transform.offset_u as f32, mapping.transform.offset_v as f32,0.0,0.0];
            r.bits = v.map(f32::to_bits);
            r
        } else {
            let op = match n.point_op() {
                Some(PointOp::Mask(id)) => mask_opcode(id),
                Some(PointOp::Blend(slot)) if *slot!=Slot::Normal => Some(OP_BLEND),
                Some(PointOp::Multiply(slot)) if *slot!=Slot::Normal => Some(OP_MULTIPLY),
                Some(PointOp::Affine(..)) => Some(OP_AFFINE),
                _ => None,
            }.ok_or_else(|| fail("MAT_GPU_ROUTE",root,"unsupported renderer op"))?;
            let mut r = Instruction::new(op,k);
            if let Some((f,b))=n.point_op().and_then(PointOp::affine){r.bits[0]=f;r.bits[1]=b;}
            for (j,p) in n.inputs().iter().enumerate() {
                r.meta[2+j] = *remap.get(p).ok_or_else(|| fail("MAT_GPU_ROUTE",root,"non-topological operand"))?;
            }
            r
        };
        // Canonical spare fields; output is always the last record of a program.
        r.meta[7] = 0;
        remap.insert(i, instructions.len() as u32); instructions.push(r);
    }
    if cancel() { return Err(fail("MAT_GPU_CANCELLED",root,"cancelled")); }
    Ok(Program{identity:plan.nodes()[target].identity().into(),instructions,sources})
}
/// Terminal typed mapping of a normalized spatial scalar to ordinary Coat IOR.
/// The result cannot be reused as a normalized operand or another semantic.
pub fn lower_physical_coat_ior(plan:&ExecutionPlan,root:&str,range:crate::contracts::physical_field::PhysicalRange,cancel:impl FnMut()->bool)->Result<Program>{
    if !range.ordinary_coat_ior(){return Err(fail("MAT_GPU_PHYSICAL_RANGE",root,"ordinary Coat IOR requires endpoints in [1,3]"));}
    lower_physical_specular(plan,root,range,cancel)
}
/// Shared terminal physical mapping. Weight in [0,1] has exactly the existing
/// scalar carrier semantics; the two IORs have separate terminal result kinds.
pub fn lower_physical_specular(plan:&ExecutionPlan,root:&str,range:crate::contracts::physical_field::PhysicalRange,cancel:impl FnMut()->bool)->Result<Program>{
    lower_physical_inner(plan,root,range,None,cancel)
}
pub fn lower_geometry_physical(plan:&ExecutionPlan,root:&str,range:crate::contracts::physical_field::PhysicalRange,bindings:&[super::GeometrySelector],mut cancel:impl FnMut()->bool)->Result<GeometryProgram>{
    let mut p=lower_geometry_root(plan,root,bindings,&mut cancel)?;
    p.program=append_physical(plan,root,range,p.program,true,&mut cancel)?;
    Ok(p)
}
fn lower_physical_inner(plan:&ExecutionPlan,root:&str,range:crate::contracts::physical_field::PhysicalRange,bindings:Option<&[super::GeometrySelector]>,mut cancel:impl FnMut()->bool)->Result<Program>{
    if !range.ordinary_specular(){return Err(fail("MAT_GPU_PHYSICAL_RANGE",root,"ordinary specular range outside BRDF domain"));}
    if super::root_route(plan,root)?!=super::RootRoute::Dynamic || plan.nodes()[plan.roots()[root]].sampling().is_some(){return Err(fail("MAT_GPU_PHYSICAL_ROUTE",root,"requires a post-sample Dynamic root"));}
    let p=lower_root_inner(plan,root,bindings,&mut cancel)?;
    append_physical(plan,root,range,p,false,cancel)
}
fn append_physical(plan:&ExecutionPlan,root:&str,range:crate::contracts::physical_field::PhysicalRange,mut p:Program,context:bool,mut cancel:impl FnMut()->bool)->Result<Program>{
    use sha2::{Digest,Sha256};
    let (a,b)=range.endpoints();
    if !range.ordinary_specular() {
        return Err(fail("MAT_GPU_PHYSICAL_RANGE",root,"ordinary specular range outside BRDF domain"));
    }
    if super::root_route(plan,root)?!=super::RootRoute::Dynamic || plan.nodes()[plan.roots()[root]].sampling().is_some(){return Err(fail("MAT_GPU_PHYSICAL_ROUTE",root,"requires a post-sample Dynamic root"));}
    if p.instructions.len()>=MAX_RECORDS || p.instructions.last().map(|r|r.meta[1])!=Some(KIND_SCALAR) || (!context&&p.sources.is_empty()){return Err(fail("MAT_GPU_PHYSICAL_ROUTE",root,"requires a bounded sampled scalar program"));}
    use crate::contracts::physical_field::PhysicalField;
    let mut r=match range.field(){
        PhysicalField::CoatIor=>Instruction::new(OP_PHYSICAL_IOR,KIND_COAT_IOR),
        PhysicalField::SpecularIor=>Instruction::new(OP_PHYSICAL_IOR,KIND_SPECULAR_IOR),
        PhysicalField::SpecularWeight=>Instruction::new(OP_AFFINE,KIND_SCALAR),
        _=>return Err(fail("MAT_GPU_PHYSICAL_RANGE",root,"unsupported physical terminal")),
    };
    r.meta[2]=(p.instructions.len()-1) as u32;
    if range.field()==PhysicalField::SpecularWeight{r.bits[0]=((b[0] as f32)-(a[0] as f32)).to_bits();r.bits[1]=(a[0] as f32).to_bits();}
    else{r.bits[0]=(a[0] as f32).to_bits();r.bits[1]=(b[0] as f32).to_bits();}
    let mut hash=Sha256::new();hash.update(b"rw.material.physical.specular/1\0");hash.update([range.field() as u8]);hash.update(p.identity.as_bytes());hash.update(a[0].to_bits().to_le_bytes());hash.update(b[0].to_bits().to_le_bytes());p.identity=format!("{:x}",hash.finalize());
    p.instructions.push(r);
    if cancel(){return Err(fail("MAT_GPU_CANCELLED",root,"cancelled"));}Ok(p)
}
/// Deduplicate full immutable programs (including exact source dependencies),
/// not authored materials. Owner order is caller-provided, never a scene ID.
/// Source indices become table-local. No artifact authorization implied.
pub fn pack_owners(programs: &[&Program], owners: &[usize]) -> Result<OwnerTable> {
    if programs.is_empty() || programs.len()>MAX_PROGRAMS || owners.is_empty() || owners.len()>MAX_OWNERS || owners.iter().any(|&i|i>=programs.len()) {
        return Err(fail("MAT_GPU_BUDGET","/","program/owner envelope"));
    }
    let mut table = OwnerTable{instructions:vec![],spans:vec![],owners:Vec::with_capacity(owners.len()),sources:vec![]};
    let mut unique: Vec<&Program> = Vec::new();
    let mut aliases = BTreeMap::new();
    for &owner in owners {
        if let Some(&i) = aliases.get(&owner) { table.owners.push(i); continue; }
        let program = programs[owner];
        let index = if let Some(i) = unique.iter().position(|p| *p==program) { i } else {
            let mut source_remap=Vec::new();
            for dep in &program.sources {
                let i=if let Some(i)=table.sources.iter().position(|d|d==dep){i}else{
                    if table.sources.len()==MAX_IMAGES {return Err(fail("MAT_GPU_BUDGET","/","table source limit"));}
                    table.sources.push(dep.clone());table.sources.len()-1
                };source_remap.push(i as u32);
            }
            let first=table.instructions.len() as u32;
            for &r in &program.instructions {
                let mut r=r;if r.meta[0]==OP_SAMPLE {r.meta[5]=source_remap[r.meta[5] as usize];}table.instructions.push(r);
            }
            table.spans.push(Span{first,count:program.instructions.len() as u32});
            unique.push(program);unique.len()-1
        };
        let index=index as u32;
        aliases.insert(owner,index);table.owners.push(index);
    }
    Ok(table)
}

/// Private compiled context program bank. The property map is exact; no legacy
/// owner slot projection. This is staging, not renderer or artifact admission.
#[derive(Debug)]
pub struct GeometryProgramBank { table:OwnerTable, properties:BTreeMap<(u32,u32),u32> }
impl GeometryProgramBank {
    pub fn sources(&self)->&[Dependency]{self.table.sources()}
    pub fn properties(&self)->&BTreeMap<(u32,u32),u32>{&self.properties}
    pub fn instructions(&self)->&[Instruction]{self.table.instructions()}
    pub fn spans(&self)->&[Span]{self.table.spans()}
    /// Existing GPU VM layout with zero compatibility rows; only the
    /// context-enabled evaluator accepts op13 and a zero-image header.
    pub fn words(&self)->Vec<u32>{
        let mut words=vec![0,self.table.spans.len() as u32,self.table.instructions.len() as u32,self.table.sources.len() as u32];
        for s in &self.table.spans{words.extend([s.first,s.count]);}
        for r in &self.table.instructions{words.extend(r.meta);words.extend(r.bits);}
        words
    }
}
pub fn pack_geometry_programs(programs:&BTreeMap<(u32,u32),GeometryProgram>)->Result<Option<GeometryProgramBank>>{
    if programs.is_empty(){return Ok(None);}
    if programs.len()>MAX_OWNERS||programs.keys().any(|(o,p)|*o>=MAX_OWNERS as u32||*p>=43){return Err(fail("MAT_GPU_GAS_BUDGET","/","owner/property envelope"));}
    let mut unique:Vec<&Program>=Vec::new();let mut refs=Vec::new();
    for p in programs.values(){let i=if let Some(i)=unique.iter().position(|v|*v==&p.program){i}else{if unique.len()>=MAX_PROGRAMS{return Err(fail("MAT_GPU_GAS_BUDGET","/","program limit"));}unique.push(&p.program);unique.len()-1};refs.push(i);}
    let table=pack_owners(&unique,&refs)?;
    let properties=programs.keys().copied().zip(table.owners.iter().copied()).collect();
    Ok(Some(GeometryProgramBank{table,properties}))
}
#[cfg(test)]
mod gas_program_tests {
 use super::*;
 use crate::material_ir::{Definition,Expr,GeometrySelector,GeometryDomain,GeometryProjection};
 #[test]fn s236_geometry_program_lower_pack_and_fence(){
  let attr=GeometrySelector{uid:"rgb".into(),domain:GeometryDomain::Corner,projection:GeometryProjection::Blue};
  let mask=GeometrySelector{uid:"mask".into(),domain:GeometryDomain::Point,projection:GeometryProjection::Mask};
  let d=Definition{nodes:BTreeMap::from([("a".into(),Expr::GeometryAttribute(attr.clone())),("unused".into(),Expr::GeometryAttribute(mask.clone())),("half".into(),Expr::Literal(Constant::Float(0.5))), ("mul".into(),Expr::ValueMultiply{color:false,a:"a".into(),b:"half".into()})]),roots:BTreeMap::from([("rough".into(),"mul".into())]),..Definition::default()};
  let plan=super::super::plan(&d,&BTreeMap::new(),&BTreeMap::new(),||false).unwrap();
  let rgb=GeometrySelector{projection:GeometryProjection::Rgb,..attr};let bs=[mask.clone(),rgb.clone()];
  assert!(lower_root(&plan,"rough",||false).is_err());
  let program=lower_geometry_root(&plan,"rough",&bs,||false).unwrap();
  assert_eq!(program.instructions().len(),3);assert!(program.sources().is_empty());
  let leaf=program.instructions().iter().find(|r|r.meta()[0]==13).unwrap();
  assert_eq!(*leaf.meta(),[13,1,NONE,NONE,NONE,1,7,0]);assert_eq!(*leaf.bits(),[0;8]);
  let other=lower_geometry_root(&plan,"rough",&[rgb.clone()],||false).unwrap();assert_ne!(program.identity(),other.identity());
  assert!(lower_geometry_root(&plan,"rough",&[mask],||false).is_err());
  assert!(lower_geometry_root(&plan,"rough",&[GeometrySelector{domain:GeometryDomain::Point,..rgb.clone()}],||false).is_err());
  let bank=pack_geometry_programs(&BTreeMap::from([((0,6),program.clone()),((1,6),program),((2,6),other)])).unwrap().unwrap();
  assert_eq!(bank.properties()[&(0,6)],bank.properties()[&(1,6)]);assert_ne!(bank.properties()[&(0,6)],bank.properties()[&(2,6)]);
  assert_eq!(&bank.words()[..4],&[0,2,6,0]);
 }
}
