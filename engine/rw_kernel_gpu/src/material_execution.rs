//! Bounded, owned sampled material execution table. Numeric renderer contract only;
//! exact authoring dependency resolution belongs to the compiler. The scene packet
//! admits artifacts and fixed/dynamic slot exclusivity together before FFI.
use crate::{compiled_material_packet::{MaterialInstance,MaterialMap},compiled_texture::{CompiledTextureArtifact,Semantic},typed_texture::{SampleEncoding,TextureFormat,TextureResult}};
pub const MAX_RECORDS:usize=32;
pub const MAX_PROGRAMS:usize=64;
pub const MAX_SOURCES:usize=8;
pub const MAX_BINDINGS:usize=20_000;
pub const NONE:u32=u32::MAX;
#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Instruction{pub meta:[u32;8],pub bits:[u32;8]}
#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Span{pub first:u32,pub count:u32}
#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Slots{pub programs:[u32;6]}
impl Slots{pub const NONE:Self=Self{programs:[NONE;6]};}
#[repr(C)]
pub struct Request{pub record_count:u32,pub program_count:u32,pub source_count:u32,pub owner_count:u32,
    pub records:*const Instruction,pub spans:*const Span,pub slots:*const Slots,pub sources:*const u32}
const _:()={assert!(std::mem::size_of::<Instruction>()==64);assert!(std::mem::size_of::<Span>()==8);assert!(std::mem::size_of::<Slots>()==24);assert!(std::mem::size_of::<Request>()==48);};
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Execution{records:Vec<Instruction>,spans:Vec<Span>,slots:Vec<Slots>,sources:Vec<u32>}
fn unit(v:f32)->bool{(0.0..=1.0).contains(&v)}
fn sample_kind(a:&CompiledTextureArtifact)->Option<u32>{
    let r=a.request();match (r.semantic,r.encoding,r.format){
        (Semantic::BaseColor|Semantic::Color|Semantic::EmissionColor,SampleEncoding::SrgbColor,TextureFormat::Rgba8Srgb|TextureFormat::Bc7Srgb)=>Some(3),
        (Semantic::Mask,SampleEncoding::ScalarData,TextureFormat::R8Unorm|TextureFormat::Bc4Unorm)=>Some(2),
        (Semantic::Roughness|Semantic::Metalness|Semantic::CoatWeight|Semantic::AmbientOcclusion|Semantic::ScalarData,SampleEncoding::ScalarData,TextureFormat::R8Unorm|TextureFormat::Bc4Unorm)=>Some(1),
        _=>None,
    }
}
/// Shared program-bank validation: exact typed root references, independent of
/// the legacy owner/slot transport. The final instruction is the program result.
pub(crate) fn validate_bank_structure(records:&[Instruction],spans:&[Span],sources:&[u32],refs:&[(u32,u32)])->TextureResult<()> {
    validate_bank_structure_impl(records,spans,sources,refs,false)
}
pub(crate) fn validate_context_bank_structure(records:&[Instruction],spans:&[Span],sources:&[u32],refs:&[(u32,u32)])->TextureResult<()> {
    validate_bank_structure_impl(records,spans,sources,refs,true)
}
fn validate_bank_structure_impl(records:&[Instruction],spans:&[Span],sources:&[u32],refs:&[(u32,u32)],context:bool)->TextureResult<()> {
    let err="RW_TX_DYNAMIC_TABLE";
    if spans.is_empty()||spans.len()>MAX_PROGRAMS||records.is_empty()||records.len()>MAX_PROGRAMS*MAX_RECORDS||refs.is_empty()||refs.len()>MAX_BINDINGS||(!context&&sources.is_empty())||sources.len()>MAX_SOURCES{return Err(err);}
    let mut used=[false;MAX_PROGRAMS];
    for &(p,kind) in refs{if p as usize>=spans.len()||!matches!(kind,1|3|4|5){return Err(err);}used[p as usize]=true;}
    if !used[..spans.len()].iter().all(|v|*v){return Err(err);}
    let mut end=0usize;let mut source_used=[false;MAX_SOURCES];
    for span in spans{
        let count=span.count as usize;if span.first as usize!=end||count==0||count>MAX_RECORDS||count>records.len()-end{return Err(err);}
        let records=&records[end..end+count];let mut sampled=false;
        for (i,r) in records.iter().enumerate(){let m=r.meta;let v=r.bits.map(f32::from_bits);
            if m[0]==13&&context {
                let projection=m[6]>>1;
                if m[7]!=0||m[2..5]!=[NONE;3]||m[5]>=65536||projection>5||m[1]!=(if projection==0{3}else if projection==5{2}else{1})||v.iter().any(|&x|x!=0.){return Err(err);}
                sampled=true;continue;
            }
            if m[7]!=0||m[0]>12{return Err(err);}
            if m[0]==12 {
                if !matches!(m[1],4|5)||i+1!=count||m[2] as usize>=i||records[m[2] as usize].meta[1]!=1||m[3..6]!=[NONE;3]||m[6]!=0||!(1.0..=3.0).contains(&v[0])||!(1.0..=3.0).contains(&v[1])||v[2..].iter().any(|&x|x!=0.){return Err(err);}
                continue;
            }
            if !(1..=3).contains(&m[1]){return Err(err);}
            if m[0]<=1{
                if m[2..5]!=[NONE;3]{return Err(err);}
                if m[0]==0{
                    if m[5]!=NONE||m[6]!=0||!v[..3].iter().all(|&v|unit(v))||(m[1]!=3&&(v[1]!=0.0||v[2]!=0.0))||v[3..].iter().any(|&x|x!=0.0){return Err(err);}
                }else{
                    if m[5] as usize>=sources.len()||m[6]>2||!(1.0..=10000.0).contains(&v[0])||!(1.0..=10000.0).contains(&v[1])||!v[2].is_finite()||!v[3].is_finite()||(v[2]*v[2]+v[3]*v[3]-1.0).abs()>1e-5||!(-1.0..=1.0).contains(&v[4])||!(-1.0..=1.0).contains(&v[5])||v[6]!=0.0||v[7]!=0.0{return Err(err);}
                    source_used[m[5] as usize]=true;sampled=true;
                }
            }else{
                let is=|j:usize,k:u32| (m[j] as usize)<i&&records[m[j] as usize].meta[1]==k;
                if m[5]!=NONE||m[6]!=0{return Err(err);}
                if m[0]==11 {
                    if m[1]==2||!is(2,m[1])||m[3]!=NONE||m[4]!=NONE||!v[0].is_finite()||!unit(v[1])||!(-1e-7..=1.0000001).contains(&(v[0]+v[1]))||v[2..].iter().any(|&x|x!=0.){return Err(err);}
                    continue;
                }
                if v.iter().any(|&x|x!=0.0){return Err(err);}
                if m[0]<=8{if m[1]!=2||!is(2,2)||m[4]!=NONE||(if m[0]==6{m[3]!=NONE}else{!is(3,2)}){return Err(err);}}
                else if m[1]==2||!is(2,m[1])||!is(3,m[1])||(if m[0]==9{!is(4,2)}else{m[4]!=NONE}){return Err(err);}
            }
        }
        // Uniform-only roots must take the existing constant route, not
        // consume an interpreter program. Validate reachability as well.
        if !sampled{return Err(err);}
        let mut needed=[false;MAX_RECORDS];needed[count-1]=true;
        for i in (0..count).rev(){if needed[i]{let m=records[i].meta;for &j in &m[2..5]{if j!=NONE{needed[j as usize]=true;}}}}
        if !needed[..count].iter().all(|v|*v){return Err(err);}
        end+=count;
    }
    if end!=records.len()||!source_used[..sources.len()].iter().all(|v|*v){return Err(err);}
    for &(p,kind) in refs{let span=spans[p as usize];if records[(span.first+span.count-1) as usize].meta[1]!=kind{return Err(err);}}
    Ok(())
}
/// Exact actual artifact kinds for every sampled instruction. No owner slots.
pub(crate) fn validate_bank_sources(records:&[Instruction],sources:&[u32],images:&[CompiledTextureArtifact],used:&mut [bool])->TextureResult<()> {
    if used.len()!=images.len(){return Err("RW_TX_DYNAMIC_SOURCE");}
    let mut kinds=Vec::new();
    for (i,&index) in sources.iter().enumerate(){if sources[..i].contains(&index){return Err("RW_TX_DYNAMIC_SOURCE_DUPLICATE");}let index=index as usize;
        kinds.push(sample_kind(images.get(index).ok_or("RW_TX_DYNAMIC_SOURCE")?).ok_or("RW_TX_DYNAMIC_SOURCE_KIND")?);used[index]=true;
    }
    for r in records{if r.meta[0]==1&&kinds.get(r.meta[5] as usize)!=Some(&r.meta[1]){return Err("RW_TX_DYNAMIC_SOURCE_KIND");}}
    Ok(())
}
impl Execution{
    /// All fields remain immutable after construction. Scene admission checks
    /// the table against the actual artifacts and owner rows, not just counts.
    pub fn new(records:Vec<Instruction>,spans:Vec<Span>,slots:Vec<Slots>,sources:Vec<u32>)->TextureResult<Self>{
        let s=Self{records,spans,slots,sources};s.validate_structure()?;Ok(s)
    }
    /// The indexed descriptor table is the authority for bound owners. An
    /// additional canonical root need not occupy a legacy V8 slot.
    pub fn new_indexed(records:Vec<Instruction>,spans:Vec<Span>,slots:Vec<Slots>,sources:Vec<u32>,table:&crate::property_index_table::IndexedPropertyTable)->TextureResult<Self>{
        let s=Self{records,spans,slots,sources};s.validate_indexed_structure(table)?;Ok(s)
    }
    fn validate_indexed_structure(&self,table:&crate::property_index_table::IndexedPropertyTable)->TextureResult<()> {
        if self.slots.is_empty()||self.slots.len()>MAX_BINDINGS{return Err("RW_TX_DYNAMIC_TABLE");}
        let refs=table.program_references(Some(&self.slots))?;
        validate_bank_structure(&self.records,&self.spans,&self.sources,&refs)
    }
    pub(crate) fn validate_indexed_scene(&self,images:&[CompiledTextureArtifact],maps:&[MaterialInstance],used:&mut [bool],table:&crate::property_index_table::IndexedPropertyTable)->TextureResult<()> {
        self.validate_indexed_structure(table)?;
        if self.slots.len()!=maps.len(){return Err("RW_TX_DYNAMIC_OWNERS");}
        validate_bank_sources(&self.records,&self.sources,images,used)?;
        for (row,map) in self.slots.iter().zip(maps){for(slot,&p)in row.programs.iter().enumerate(){if p!=NONE&&map.slots[slot]!=MaterialMap::NONE{return Err("RW_TX_DYNAMIC_SLOT_CONFLICT");}}}
        Ok(())
    }
    pub fn records(&self)->&[Instruction]{&self.records}
    pub fn spans(&self)->&[Span]{&self.spans}
    pub fn slots(&self)->&[Slots]{&self.slots}
    pub fn sources(&self)->&[u32]{&self.sources}
    fn validate_structure(&self)->TextureResult<()> {
        if self.slots.is_empty()||self.slots.len()>MAX_BINDINGS{return Err("RW_TX_DYNAMIC_TABLE");}
        let mut refs=Vec::new();
        for row in &self.slots{for(slot,&p)in row.programs.iter().enumerate(){if p==NONE{continue;}if slot==4||refs.len()==MAX_BINDINGS{return Err("RW_TX_DYNAMIC_TABLE");}refs.push((p,if slot==0||slot==5{3}else{1}));}}
        validate_bank_structure(&self.records,&self.spans,&self.sources,&refs)
    }
    pub(crate) fn validate_scene(&self,images:&[CompiledTextureArtifact],maps:&[MaterialInstance],used:&mut [bool])->TextureResult<()> {
        self.validate_structure()?;
        if self.slots.len()!=maps.len(){return Err("RW_TX_DYNAMIC_OWNERS");}
        validate_bank_sources(&self.records,&self.sources,images,used)?;
        for (row,map) in self.slots.iter().zip(maps){for(slot,&p)in row.programs.iter().enumerate(){if p!=NONE&&map.slots[slot]!=MaterialMap::NONE{return Err("RW_TX_DYNAMIC_SLOT_CONFLICT");}}}
        Ok(())
    }
    pub(crate) fn request(&self)->Request{Request{record_count:self.records.len() as u32,program_count:self.spans.len() as u32,source_count:self.sources.len() as u32,owner_count:self.slots.len() as u32,records:self.records.as_ptr(),spans:self.spans.as_ptr(),slots:self.slots.as_ptr(),sources:self.sources.as_ptr()}}
}

#[cfg(test)]
mod physical_terminal_tests {
 use super::*;
 #[test] fn s171_physical_ior_requires_exact_terminal_kind_and_bounds(){
  let mut map=Instruction{meta:[1,1,NONE,NONE,NONE,0,0,0],bits:[0;8]};
  map.bits=[100.0f32,100.0,1.0,0.0,0.0,0.0,0.0,0.0].map(f32::to_bits);
  let mut terminal=Instruction{meta:[12,4,0,NONE,NONE,NONE,0,0],bits:[0;8]};
  terminal.bits[0]=1.25f32.to_bits();terminal.bits[1]=2.75f32.to_bits();
  let span=[Span{first:0,count:2}];let source=[0];
  let good=[map,terminal];assert!(validate_bank_structure(&good,&span,&source,&[(0,4)]).is_ok());
  assert!(validate_bank_structure(&good,&span,&source,&[(0,1)]).is_err());
  let mut base=good;base[1].meta[1]=5;assert!(validate_bank_structure(&base,&span,&source,&[(0,5)]).is_ok());assert!(validate_bank_structure(&base,&span,&source,&[(0,4)]).is_err());assert!(validate_bank_structure(&good,&span,&source,&[(0,5)]).is_err());
  assert!(validate_bank_structure(&good,&span,&source,&[(0,4),(0,1)]).is_err());
  for v in [0.99f32,3.01,f32::NAN,f32::INFINITY]{let mut bad=good;bad[1].bits[0]=v.to_bits();assert!(validate_bank_structure(&bad,&span,&source,&[(0,4)]).is_err());}
  let mut bad=good;bad[1].meta[1]=1;assert!(validate_bank_structure(&bad,&span,&source,&[(0,1)]).is_err());
  let mut bad=good;bad[0].meta[1]=2;assert!(validate_bank_structure(&bad,&span,&source,&[(0,4)]).is_err());
  let mut bad=good;bad[1].bits[2]=1.0f32.to_bits();assert!(validate_bank_structure(&bad,&span,&source,&[(0,4)]).is_err());
  let mut reversed=good;reversed[1].bits.swap(0,1);assert!(validate_bank_structure(&reversed,&span,&source,&[(0,4)]).is_ok());
  let last=Instruction{meta:[0,1,NONE,NONE,NONE,NONE,0,0],bits:[0;8]};
  assert!(validate_bank_structure(&[map,terminal,last],&[Span{first:0,count:3}],&source,&[(0,1)]).is_err());
 }
}
