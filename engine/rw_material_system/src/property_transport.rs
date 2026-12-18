//! Private RW_PBR Uniform property transport v1. The property census is the
//! sole semantic authority; this is a bounded FP32 carrier, not a new graph,
//! persisted schema, production material ABI or OpenPBR conformance claim.
use crate::{contracts::{Diagnostic, Material}, surface_profile::{PropertyBundle, PROPERTIES}, optical_reference::PreparedDielectric};
use serde::Serialize;
use sha2::{Digest,Sha256};

pub const ABI:u32=0x0001_0001;
pub const PROPERTY_COUNT:usize=PROPERTIES.len();
pub const ROW_BYTES:usize=16+PROPERTY_COUNT*16;
pub const MAX_OWNERS:usize=20_000;
fn fail(path:&str,msg:&str)->Diagnostic{crate::diagnostic("RW_PBR_PROPERTY_TRANSPORT",path,msg)}
#[repr(C)]
#[derive(Clone,Debug,PartialEq)]
pub struct UniformRow{header:[u32;4],values:[[f32;4];PROPERTY_COUNT]}
const _:()=assert!(std::mem::size_of::<UniformRow>()==ROW_BYTES);
impl UniformRow{
 pub fn encode(bundle:&PropertyBundle)->Result<Self,Diagnostic>{
  let mut out=Self{header:[ABI,0,0,0],values:[[0.;4];PROPERTY_COUNT]};
  for (i,d) in PROPERTIES.iter().enumerate(){if let Some(value)=bundle.get(d.id){
   let row=crate::property_pipeline::pack_uniform(d.id,value).map_err(|_|fail(d.id,"Unrepresentable FP32 value"))?;
   out.header[1+i/32]|=1u32<<(i%32);out.values[i]=row;
  }}Ok(out)
 }
 pub fn present(&self,index:usize)->bool{index<PROPERTY_COUNT&&(self.header[1+index/32]&(1u32<<(index%32)))!=0}
 pub fn property(&self,id:&str)->Option<[f32;4]>{let i=PROPERTIES.iter().position(|d|d.id==id)?;self.present(i).then_some(self.values[i])}
 pub fn bytes(&self)->Vec<u8>{let mut b=Vec::with_capacity(ROW_BYTES);for v in self.header{b.extend(v.to_le_bytes());}for r in &self.values{for v in r{b.extend(v.to_le_bytes());}}b}
 /// Validate hostile wire bytes against the current candidate registry, exact
 /// presence and canonical reserved lanes. Never interpret a missing value.
 pub fn decode(bytes:&[u8])->Result<Self,Diagnostic>{
  if bytes.len()!=ROW_BYTES{return Err(fail("row","Incorrect row byte count"))}
  let word=|i:usize|u32::from_le_bytes(bytes[i*4..i*4+4].try_into().unwrap());
  let header:[u32;4]=std::array::from_fn(|i|word(i));
  if header[0]!=ABI||header[2]>> (PROPERTY_COUNT-32)!=0||header[3]!=0{return Err(fail("header","Unknown ABI or reserved bits"))}
  let mut constants=std::collections::BTreeMap::new();
  for (i,d) in PROPERTIES.iter().enumerate(){use crate::surface_profile::Kind;use serde_json::json;
   let v:[f32;4]=std::array::from_fn(|j|f32::from_bits(word(4+i*4+j)));
   let present=header[1+i/32]&(1u32<<(i%32))!=0;
   if v.iter().any(|x|!x.is_finite()||x.to_bits()==0x80000000)||v[3]!=0.0||(!present&&v!=[0.;4]){return Err(fail(d.id,"Invalid or noncanonical lanes"))}
   if !present{continue}
   let value=match d.kind{
    Kind::Direction=>{let a=v[..3].iter().map(|&x|f64::from(x)).collect::<Vec<_>>();let norm=a.iter().map(|x|x*x).sum::<f64>().sqrt();if (norm-1.).abs()>2e-7{return Err(fail(d.id,"Invalid FP32 direction"))}json!({"frame":d.frame,"value":a.iter().map(|x|x/norm).collect::<Vec<_>>()})},
    Kind::ReflectanceRgb|Kind::HdrRgb|Kind::NonnegativeRgb=>json!(&v[..3]),
    Kind::Boolean=>{if v[1]!=0.||v[2]!=0.||!(v[0]==0.||v[0]==1.){return Err(fail(d.id,"Invalid bool"))}json!(v[0]==1.)},
    _=>{if v[1]!=0.||v[2]!=0.{return Err(fail(d.id,"Invalid scalar lanes"))}json!(v[0])},
   };constants.insert(d.id.to_owned(),value);
  }
  PropertyBundle::from_constants(&constants)?;
  Ok(Self{header,values:std::array::from_fn(|i|std::array::from_fn(|j|f32::from_bits(word(4+i*4+j))))})
 }
}
/// Bridge the existing native IR, not a second evaluator. Only explicitly
/// selected Uniform scalar/color roots are accepted. Direction, masks, Bool,
/// lengths and IOR need their own typed authoring/rate contracts; normalized
/// generic float sockets must not be reinterpreted as physical quantities.
pub fn uniform_bundle_from_plan(plan:&crate::material_ir::ExecutionPlan,bindings:&std::collections::BTreeMap<String,String>)->Result<PropertyBundle,Diagnostic>{
 use crate::smart_bundle::{Bundle,Entry,Rate};
 let mut entries=Vec::new();for (id,root) in bindings{if crate::surface_profile::descriptor(id).is_none(){return Err(fail(id,"Unknown property"))}let entry=Entry::map_ir(id,plan,root)?;if entry.rate()!=Rate::U{return Err(fail(id,"Expected Uniform root"))}entries.push(entry);}
 let bundle=Bundle::new(entries)?;let mut values=std::collections::BTreeMap::new();for id in bundle.keys(){values.insert(id.to_owned(),bundle.get(id).unwrap().receipt()["source"]["value"].clone());}
 PropertyBundle::from_constants(&values)
}
/// Target admission is deliberately independent of representability. Production
/// raster/reconstructed RT and generic FINAL preparation remain rejected.
/// WB44 may reuse a pinned RAW107 packet for the matched SSS FINAL subset.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Target{InspectUniform, SmoothOpticalDiagnostic, Raster, ProgressiveRt, ReconstructedRt, Final}
#[derive(Clone,Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct Receipt{pub abi:u32,pub property_count:usize,pub row_bytes:usize,pub owners:usize,pub packet_sha256:String,pub semantic_identities:Vec<String>,pub scope:&'static str}
#[derive(Debug)]
pub struct PropertyPacket{rows:Vec<UniformRow>,receipt:Receipt}
// Exact same narrow profile as the V3 scene boundary. Geometry, owner legacy
// lobes and GPU route are validated separately by the native renderer.
fn admit_raw107(row:&UniformRow)->Result<(),Diagnostic>{
 let reject=||fail("target","Unsupported RAW107 optical profile: requires supported uniform optical lobes; SSS mixture needs neutral specular weight/tint, no active coat or transmission, and a closed solid");
 match (row.header[1],row.header[2]){
  (0,0)|(0,8)=>Ok(()),
  // Explicit unified substrate mixture with optional atomic groups. No implicit
  // defaults. Legacy glass/SSS endpoints retain their old masks.
  (lo,hi) if (lo&!(0xf000|8|0x07e00000))==0x1f0f77&&(hi&!7)==0x18&&matches!(lo&0x3000,0|0x3000)&&matches!(lo&0xc000,0|0xc000)&&matches!(hi&7,0|7)&&matches!(lo&0x07e00000,0|0x07e00000)=>{
   let v=&row.values;let (ior,radius,g)=(v[8][0],v[18][0],v[20][0]);
   let diffuse=v[2][0]<1.&&v[9][0]<1.&&v[16][0]<1.;
   let thin=v[36][0]==1.;let volume=v[2][0]<1.&&(v[9][0]>0.||v[16][0]>0.);
   let pure_diffuse=v[2][0]==0.&&v[9][0]==0.&&v[16][0]==0.;let metal=v[2][0]==1.;
   // WB43: exact matched smooth boundary for EON diffuse + spatial SSS.
   let matched_sss_diffuse=!thin&&v[2][0]==0.&&v[9][0]==0.&&v[16][0]>0.&&v[16][0]<1.&&ior==1.&&v[6][0]==0.&&v[4][0]==1.&&v[21][0]==0.;
   let finite_sss_diffuse=!thin&&v[2][0]==0.&&v[9][0]==0.&&v[16][0]>0.&&v[16][0]<1.&&v[6][0]>=0.04&&v[4][0]==1.&&v[21][0]==0.;
   if v[4][0]>1.||(!metal&&(v[5][..3].iter().any(|x|*x!=1.)||!(v[4][0]==1.||(pure_diffuse&&v[4][0]==0.))))||(diffuse&&v[3][0]>0.&&!(pure_diffuse&&v[4][0]==0.)&&!matched_sss_diffuse&&!finite_sss_diffuse)||(pure_diffuse&&v[4][0]==0.&&v[6][0]!=0.)||(v[6][0]>0.&&(v[6][0]<0.04||(diffuse&&!finite_sss_diffuse)))||!(1. ..=3.).contains(&ior)||v[11][0]<0.||v[10][..3].iter().any(|x|*x<=0.||(v[11][0]==0.&&*x!=1.))||!(0.01 ..=1000.).contains(&radius)||g.abs()>0.95||v[19][..3].iter().any(|s|*s<=0.||*s>1.||radius* *s<0.01)||(!thin&&volume&&v[35][0]!=1.){return Err(reject())}
   if lo&0x07e00000!=0&&(v[22][..3].iter().any(|x|*x!=1.)||v[23][0]!=0.||v[24][0]!=0.||!(1. ..=3.).contains(&v[25][0])||v[26][0]!=1.||(v[21][0]>0.&&(!(pure_diffuse&&v[4][0]==0.)||v[3][0]!=0.))){return Err(reject())}
   if thin&&lo&0x07e00000!=0{return Err(reject())}
   // Film/dispersion change the shared dielectric interface. Glossy diffuse
   // normalization has not been qualified for these wavelength-dependent terms.
   if diffuse&&((lo&0xc000!=0&&v[14][0]>0.)||(hi&7!=0&&v[32][0]>0.&&v[33][0]>0.)){return Err(reject())}
   if thin&&(v[2][0]!=0.||v[9][0]!=1.||v[16][0]!=0.||v[6][0]!=0.||v[10][..3].iter().any(|x|*x!=1.)){return Err(reject())}
   let mut glass=row.clone();glass.header[1]=0xf75|(lo&0xf000);if !thin{glass.values[35][0]=1.;}glass.values[0][0]=1.;glass.values[2][0]=0.;glass.values[4][0]=1.;glass.values[5]=[1.,1.,1.,0.];glass.values[9][0]=1.;glass.values[1]=[0.;4];glass.values[3]=[0.;4];for i in 16..=26{glass.values[i]=[0.;4];}
   admit_raw107(&glass)
  },
  // Pure subsurface slab, legacy exact mask.
  (0x1f0375,0x18)=>{
   let v=&row.values;let (ior,rough,radius,g)=(v[8][0],v[6][0],v[18][0],v[20][0]);
   if v[0][0]!=1.||v[2][0]!=0.||v[4][0]!=1.||v[5][..3].iter().any(|x|*x!=1.)||v[9][0]!=0.||v[16][0]!=1.||v[35][0]!=1.||v[36][0]!=0.||!(1. ..=3.).contains(&ior)||(rough>0.&&rough<0.04)||!(0.01 ..=1000.).contains(&radius)||g.abs()>0.95||v[19][..3].iter().any(|s|*s<=0.||*s>1.||radius* *s<0.01){return Err(reject())}
   Ok(())
  },
  (lo,hi) if (lo&!0xf000)==0xf75&&(hi&!7)==0x18&&matches!(lo&0x3000,0|0x3000)&&matches!(lo&0xc000,0|0xc000)&&matches!(hi&7,0|7)=>{
   let v=&row.values;let (ior,rough,depth,opacity,thin)=(v[8][0],v[6][0],v[11][0],v[35][0],v[36][0]==1.);
   if v[0][0]!=1.||v[2][0]!=0.||v[4][0]!=1.||v[9][0]!=1.||!(1. ..=3.).contains(&ior)||depth<0.||(!thin&&opacity!=1.)||(thin&&rough!=0.)||(!thin&&rough>0.&&rough<0.04)||v[5][..3].iter().any(|x|*x!=1.)||v[10][..3].iter().any(|x|*x<=0.||((thin||depth==0.)&&*x!=1.)){return Err(reject())}
   let scatter=lo&0x3000!=0;let dispersion=lo&0xc000!=0;let film=hi&7!=0;
   if thin&&(scatter||dispersion||film){return Err(reject())}
   if scatter&&(!v[12][..3].iter().all(|x|(0. ..=1.).contains(x))||v[13][0].abs()>0.95||depth<0.001||v[10][..3].iter().any(|x|*x<f32::MIN_POSITIVE)){return Err(reject())}
   if dispersion{let scale=v[14][0];let abbe=v[15][0];if !(0. ..=1.).contains(&scale)||!(9. ..=91.).contains(&abbe){return Err(reject())}
    // Cauchy, OpenPBR 1.1.2: Fraunhofer C,d,F. Match C++ FP32 admission.
    let b=(f64::from(ior)-1.)*f64::from(scale)/(f64::from(abbe)*(486.1_f64.powi(-2)-656.3_f64.powi(-2)));
    if [656.3_f64,587.6,486.1].iter().any(|w|{let n=(f64::from(ior)+b*(w.powi(-2)-587.6_f64.powi(-2))) as f32;!(1. ..=3.).contains(&n)}){return Err(reject())}
   }
   if film&&(rough!=0.||!(0. ..=1.).contains(&v[32][0])||!(0. ..=5.).contains(&v[33][0])||!(1. ..=3.).contains(&v[34][0])){return Err(reject())}
   Ok(())
  },_=>Err(reject()),
 }
}
/// D27 sparse Surface resolves at the receiver; /1 remains a temporary
/// engineering ingress until its existing editor/fixtures are retired.
pub fn authored_bundle(profile:&serde_json::Value)->Result<PropertyBundle,Diagnostic>{
 if profile["contract"].as_str()==Some(crate::smart_bundle::SURFACE_CONTRACT){let resolved=crate::smart_bundle::resolve_authored(profile)?;let b=crate::smart_bundle::project_raw107(&resolved)?;let row=UniformRow::encode(&b)?;UniformRow::decode(&row.bytes())?;admit_raw107(&row)?;return Ok(b);}
 let o=profile.as_object().ok_or_else(||fail("opticalProfile","Expected object"))?;
 if o.len()!=2||o.get("contract").and_then(|v|v.as_str())!=Some("rw.pbr.surface/1"){return Err(fail("opticalProfile","Unknown authored profile contract"))}
 let properties=o.get("properties").and_then(|v|v.as_object()).ok_or_else(||fail("opticalProfile","Expected explicit properties"))?;
 if !properties.contains_key("base_color")||!properties.contains_key("base_diffuse_roughness"){return Err(fail("opticalProfile","Unified Surface required"))}
 let b=PropertyBundle::from_constants(&properties.iter().map(|(k,v)|(k.clone(),v.clone())).collect())?;
 let row=UniformRow::encode(&b)?;UniformRow::decode(&row.bytes())?;admit_raw107(&row)?;Ok(b)
}
/// Legacy rows must not carry extra lobes that the restricted optical path ignores.
pub fn validate_authored_carrier(profile:&serde_json::Value,metallic:f32,coat:f32,emission:f32,has_emission_color:bool)->Result<PropertyBundle,Diagnostic>{
 let b=authored_bundle(profile)?;
 if metallic!=0.||coat!=0.||emission!=0.||has_emission_color{return Err(fail("opticalProfile","Dielectric requires neutral legacy lobes"))}Ok(b)
}
impl PropertyPacket{
 /// Exact owner order is the caller's resolved owner table, never material display order.
 /// Repeated material identities are legal: owner identity is positional.
 pub fn prepare(materials:&[Material],target:Target,max_bytes:usize)->Result<Self,Diagnostic>{
  if materials.is_empty()||materials.len()>MAX_OWNERS||materials.len().checked_mul(ROW_BYTES).filter(|n|*n<=max_bytes).is_none(){return Err(fail("owners","Owner or byte budget exceeded"))}
  if !matches!(target,Target::InspectUniform|Target::SmoothOpticalDiagnostic|Target::ProgressiveRt){return Err(fail("target","Full property production target not admitted"))}
  let bundles=materials.iter().map(PropertyBundle::from_material).collect::<Result<Vec<_>,_>>()?;Self::from_bundles(&bundles,target,max_bytes)
 }
 pub fn from_bundles(bundles:&[PropertyBundle],target:Target,max_bytes:usize)->Result<Self,Diagnostic>{
  if bundles.is_empty()||bundles.len()>MAX_OWNERS||bundles.len().checked_mul(ROW_BYTES).filter(|n|*n<=max_bytes).is_none(){return Err(fail("owners","Owner or byte budget exceeded"))}
  if !matches!(target,Target::InspectUniform|Target::SmoothOpticalDiagnostic|Target::ProgressiveRt){return Err(fail("target","Full property production target not admitted"))}
  let mut h=Sha256::new();h.update(b"rw.pbr.uniform.owner.packet/1\0");h.update((bundles.len() as u32).to_le_bytes());let mut rows=Vec::with_capacity(bundles.len());let mut semantic_identities=Vec::with_capacity(bundles.len());
  for b in bundles{if target==Target::SmoothOpticalDiagnostic{PreparedDielectric::admit(b.clone())?;}
   let row=UniformRow::encode(b)?;let bytes=row.bytes();UniformRow::decode(&bytes)?;
   if target==Target::ProgressiveRt{admit_raw107(&row)?;}
   if target==Target::SmoothOpticalDiagnostic{ // Re-admit the actual FP32 values; rounding must not erase a required positive value.
    let val=|id:&str|row.property(id).unwrap()[0];if val("specular_ior")<1e-4||val("specular_ior")>1e4||val("transmission_depth")<=0.||row.property("transmission_color").unwrap()[..3].iter().any(|x|*x<=0.){return Err(fail("optics","Narrowed carrier outside optical range"))}
   }
   let identity=b.identity()?;h.update(identity.as_bytes());h.update(bytes);semantic_identities.push(identity);rows.push(row);
  }
  if target==Target::ProgressiveRt&&rows.iter().all(|r|r.header[1]==0&&r.header[2]==0){return Err(fail("target","Empty optical extension"))}
  Ok(Self{rows,receipt:Receipt{abi:ABI,property_count:PROPERTY_COUNT,row_bytes:ROW_BYTES,owners:bundles.len(),packet_sha256:format!("{:x}",h.finalize()),semantic_identities,scope:if target==Target::ProgressiveRt{"RAW107_RESTRICTED_SCENE_CANDIDATE"}else{"UNIFORM_CANDIDATE_NOT_SCENE"}}})
 }
 /// Native-authoritative prefilter on the actual pinned RAW107 FP32 packet.
 /// Does not re-resolve authored data, create a new packet or admit spatial optics.
 pub fn final_sss_candidate(&self,owners:impl IntoIterator<Item=usize>)->bool{self.final_optical_scope(owners,false)}
 pub fn final_optical_candidate(&self,owners:impl IntoIterator<Item=usize>)->bool{self.final_optical_scope(owners,true)}
 fn final_optical_scope(&self,owners:impl IntoIterator<Item=usize>,expanded:bool)->bool{
  let mut active=false;
  for owner in owners{
   let Some(row)=self.rows.get(owner) else{return false;};
   if admit_raw107(row).is_err(){return false;}
   let v=&row.values;let lo=row.header[1];let hi=row.header[2];
   if lo==0&&hi==8&&v[35][0]==0.{continue;}
   if expanded&&lo==0&&hi==0{continue;} // existing ordinary indexed BSDF, not optical reinterpretation
   let pure=lo==0x1f0375&&hi==0x18;
   let mixed=lo&!8==0x1f0f77&&hi==0x18;
   if expanded&&v[35][0]==1.{
    let matched_glass=(lo==0xf75||(mixed&&v[9][0]==1.&&v[16][0]==0.&&v[2][0]==0.))&&hi==0x18&&v[8][0]==1.&&v[6][0]==0.;
    let reflector=lo&!(8|0x07e00000)==0x1f0f77&&hi==0x18&&v[9][0]==0.&&v[16][0]==0.&&v[36][0]==0.;
    if matched_glass||reflector{active=true;continue;}
   }
   if !(pure||mixed)||(!expanded&&(v[8][0]!=1.||v[6][0]!=0.))||v[35][0]!=1.||v[36][0]!=0.||v[2][0]!=0.||v[9][0]!=0.||v[16][0]<=0.||v[21][0]!=0.{return false;}
   active=true;
  }
  active
 }
 pub fn rows(&self)->&[UniformRow]{&self.rows}
 pub fn receipt(&self)->&Receipt{&self.receipt}
}
#[cfg(test)]mod tests{
 use crate::surface_profile::UniformValue;
 use super::*;use serde_json::json;use std::collections::BTreeMap;
 // Internal historical wire fixtures, never accepted as authored documents.
 fn fixture_bundle(p:&serde_json::Value)->Result<PropertyBundle,Diagnostic>{let props=p.get("properties").and_then(|v|v.as_object()).ok_or_else(||fail("fixture","Missing values"))?;let b=PropertyBundle::from_constants(&props.iter().map(|(k,v)|(k.clone(),v.clone())).collect())?;let r=UniformRow::encode(&b)?;admit_raw107(&r)?;Ok(b)}
 fn fixture_carrier(p:&serde_json::Value,m:f32,c:f32,e:f32,has:bool)->Result<PropertyBundle,Diagnostic>{let b=fixture_bundle(p)?;if p.pointer("/properties/transmission_weight").is_some()&&(m!=0.||c!=0.||e!=0.||has){return Err(fail("fixture","Nonneutral carrier"))}Ok(b)}

 fn b(v:f64)->PropertyBundle{PropertyBundle::from_constants(&BTreeMap::from([("geometry_opacity".into(),json!(v))])).unwrap()}
 #[test]fn wb44_final_sss_pinned_owner_subset(){
  let mut p=json!({"contract":"rw.pbr.surface/1","properties":{"base_weight":1,"base_color":[1,1,1],"base_diffuse_roughness":0.8,"base_metalness":0,"specular_weight":1,"specular_color":[1,1,1],"specular_roughness":0,"specular_ior":1,"transmission_weight":0,"transmission_color":[1,1,1],"transmission_depth":1,"subsurface_weight":0.5,"subsurface_color":[0.6,0.6,0.6],"subsurface_radius":2,"subsurface_radius_scale":[1,0.5,0.25],"subsurface_scatter_anisotropy":0.3,"geometry_opacity":1,"geometry_thin_walled":false}});
  let sss=fixture_bundle(&p).unwrap();
  let packet=PropertyPacket::from_bundles(&[sss.clone(),b(0.),b(0.5),PropertyBundle::default()],Target::ProgressiveRt,4*ROW_BYTES).unwrap();
  assert!(packet.final_sss_candidate([0,1,0]));assert!(packet.final_sss_candidate([0]));
  for owners in [vec![],vec![1],vec![0,2],vec![0,3],vec![0,4]]{assert!(!packet.final_sss_candidate(owners));}
  let mut reflector=p.clone();reflector["properties"]["subsurface_weight"]=json!(0);reflector["properties"]["base_diffuse_roughness"]=json!(0);reflector["properties"]["specular_weight"]=json!(0);
  let mut glass=p.clone();glass["properties"]["subsurface_weight"]=json!(0);glass["properties"]["base_diffuse_roughness"]=json!(0);glass["properties"]["transmission_weight"]=json!(1);
  let mixed=PropertyPacket::from_bundles(&[sss.clone(),fixture_bundle(&reflector).unwrap(),fixture_bundle(&glass).unwrap(),b(0.5),PropertyBundle::default()],Target::ProgressiveRt,5*ROW_BYTES).unwrap();
  assert!(mixed.final_optical_candidate([0,1]));assert!(mixed.final_optical_candidate([0,2]));assert!(!mixed.final_optical_candidate([0,3]));assert!(mixed.final_optical_candidate([0,4]));assert!(!mixed.final_optical_candidate([4]));assert!(!mixed.final_optical_candidate([0,5]));
  // Unmatched IOR is valid for smooth RAW107 mixture, but not this FINAL route.
  p["properties"]["base_diffuse_roughness"]=json!(0);p["properties"]["specular_ior"]=json!(1.5);
  let other=fixture_bundle(&p).unwrap();let packet=PropertyPacket::from_bundles(&[other],Target::ProgressiveRt,ROW_BYTES).unwrap();assert!(!packet.final_sss_candidate([0]));assert!(packet.final_optical_candidate([0]));
  // WB46 real editor combination: ordinary owner plus finite-width mixed SSS.
  for weight in [0.01,0.25,0.5,0.75,0.99,1.0]{
   p["properties"]["subsurface_weight"]=json!(weight);p["properties"]["specular_roughness"]=json!(0.4);p["properties"]["base_diffuse_roughness"]=json!(0.6);
   let mixed=fixture_bundle(&p).unwrap();let packet=PropertyPacket::from_bundles(&[mixed,PropertyBundle::default()],Target::ProgressiveRt,2*ROW_BYTES).unwrap();assert!(packet.final_optical_candidate([0,1]));
   let mut bad=p.clone();bad["properties"]["specular_roughness"]=json!(0.02);assert!(fixture_bundle(&bad).is_err());
  }
 }
 #[test]fn authored_optical_profile_exact_and_neutral(){
  let coverage=json!({"contract":"rw.pbr.opticalProfile/1","properties":{"geometry_opacity":0.5}});assert_eq!(fixture_bundle(&coverage).unwrap().get("geometry_opacity"),Some(UniformValue::Number(0.5)));
  let glass=json!({"contract":"rw.pbr.opticalProfile/1","properties":{"base_weight":1,"base_metalness":0,"specular_weight":1,"specular_color":[1,1,1],"specular_roughness":0,"specular_ior":1.5,"transmission_weight":1,"transmission_color":[1,1,1],"transmission_depth":10,"geometry_opacity":1,"geometry_thin_walled":false}});
  assert!(fixture_carrier(&glass,0.,0.,0.,false).is_ok());assert!(fixture_carrier(&glass,0.5,0.,0.,false).is_err());
  let mut bad=glass.clone();bad["properties"]["geometry_opacity"]=json!(0.5);assert!(fixture_bundle(&bad).is_err());
  let mut bad=glass;bad["properties"].as_object_mut().unwrap().remove("transmission_depth");assert!(fixture_bundle(&bad).is_err());assert!(fixture_bundle(&json!(null)).is_err());
 }
 #[test]fn advanced_authored_groups_and_domains(){
  let mut glass=json!({"contract":"rw.pbr.opticalProfile/1","properties":{"base_weight":1,"base_metalness":0,"specular_weight":1,"specular_color":[1,1,1],"specular_roughness":0,"specular_ior":1.5,"transmission_weight":1,"transmission_color":[0.8,0.9,1],"transmission_depth":10,"geometry_opacity":1,"geometry_thin_walled":false}});
  for (k,v) in [("transmission_scatter",json!([0.1,0.2,0.3])),("transmission_scatter_anisotropy",json!(0.5)),("transmission_dispersion_scale",json!(1)),("transmission_dispersion_abbe_number",json!(20)),("thin_film_weight",json!(1)),("thin_film_thickness",json!(0.5)),("thin_film_ior",json!(1.4))]{glass["properties"][k]=v;}
  let bundle=fixture_bundle(&glass).unwrap();let packet=PropertyPacket::from_bundles(&[bundle],Target::ProgressiveRt,ROW_BYTES).unwrap();assert_eq!(packet.rows()[0].header,[ABI,0xff75,0x1f,0]);
  for (k,v) in [("specular_ior",json!(3)),("transmission_scatter_anisotropy",json!(1)),("transmission_depth",json!(0.0001)),("thin_film_thickness",json!(6)),("specular_roughness",json!(0.2)),("geometry_thin_walled",json!(true))]{let mut bad=glass.clone();bad["properties"][k]=v;assert!(fixture_bundle(&bad).is_err(),"{k}");}
  glass["properties"].as_object_mut().unwrap().remove("thin_film_ior");assert!(fixture_bundle(&glass).is_err());
 }
 #[test]fn unified_surface_exact_profile_and_advanced_admission(){
  let mut p=json!({"contract":"rw.pbr.surface/1","properties":{"base_weight":0.6,"base_color":[0.8,0.5,0.2],"base_diffuse_roughness":0,"base_metalness":0.2,"specular_weight":1,"specular_color":[1,1,1],"specular_roughness":0,"specular_ior":1.5,"transmission_weight":0.3,"transmission_color":[0.8,0.9,1],"transmission_depth":10,"subsurface_weight":0.4,"subsurface_color":[0.8,0.5,1],"subsurface_radius":10,"subsurface_radius_scale":[1,0.5,0.25],"subsurface_scatter_anisotropy":0.5,"geometry_opacity":1,"geometry_thin_walled":false}});
  let mut old=p.clone();old["contract"]=json!("rw.pbr.opticalProfile/1");assert!(authored_bundle(&old).is_err());
  let b=validate_authored_carrier(&p,0.,0.,0.,false).unwrap();let packet=PropertyPacket::from_bundles(&[b],Target::ProgressiveRt,ROW_BYTES).unwrap();assert_eq!(packet.rows()[0].header,[ABI,0x1f0f7f,0x18,0]);
  for (k,v) in [("specular_roughness",json!(0.3)),("base_metalness",json!(1.1)),("geometry_opacity",json!(0.5)),("geometry_thin_walled",json!(true)),("subsurface_radius_scale",json!([1,0,1]))]{let mut bad=p.clone();bad["properties"][k]=v;assert!(authored_bundle(&bad).is_err(),"{k}");}
  p["properties"]["transmission_dispersion_scale"]=json!(1);p["properties"]["transmission_dispersion_abbe_number"]=json!(20);assert!(authored_bundle(&p).is_err());
  p["properties"]["subsurface_weight"]=json!(1);p["properties"]["specular_roughness"]=json!(0.3);assert!(authored_bundle(&p).is_ok());
  p["properties"]["transmission_scatter"]=json!([0.1,0.2,0.3]);p["properties"]["transmission_scatter_anisotropy"]=json!(0.4);assert!(authored_bundle(&p).is_ok());
  p["properties"]["specular_roughness"]=json!(0);p["properties"]["thin_film_weight"]=json!(1);p["properties"]["thin_film_thickness"]=json!(0.5);p["properties"]["thin_film_ior"]=json!(1.4);assert!(authored_bundle(&p).is_ok());
 }
 #[test]fn pure_subsurface_admission(){
  let sss=json!({"contract":"rw.pbr.opticalProfile/1","properties":{"base_weight":1,"base_metalness":0,"specular_weight":1,"specular_color":[1,1,1],"specular_roughness":0.2,"specular_ior":1.5,"transmission_weight":0,"subsurface_weight":1,"subsurface_color":[0.8,0.5,1],"subsurface_radius":10,"subsurface_radius_scale":[1,0.5,0.25],"subsurface_scatter_anisotropy":0.5,"geometry_opacity":1,"geometry_thin_walled":false}});
  let b=fixture_carrier(&sss,0.,0.,0.,false).unwrap();assert_eq!(UniformRow::encode(&b).unwrap().header,[ABI,0x1f0375,0x18,0]);
  for (k,v) in [("subsurface_weight",json!(0.5)),("subsurface_radius_scale",json!([1,0,1])),("transmission_weight",json!(1)),("subsurface_radius",json!(0.001)),("geometry_thin_walled",json!(true)),("geometry_opacity",json!(0.5))]{let mut bad=sss.clone();bad["properties"][k]=v;assert!(fixture_bundle(&bad).is_err(),"{k}");}
 }
 #[test]fn all_properties_and_canonical_wire(){use crate::surface_profile::Kind;let vals=PROPERTIES.iter().map(|d|(d.id.to_string(),match d.kind{Kind::Direction=>json!({"frame":d.frame,"value":[0,0,1]}),Kind::Boolean=>json!(false),Kind::ReflectanceRgb|Kind::HdrRgb|Kind::NonnegativeRgb=>json!([0.1,0.2,0.3]),_=>json!(0.5)})).collect();let b=PropertyBundle::from_constants(&vals).unwrap();let r=UniformRow::encode(&b).unwrap();assert_eq!(r.bytes().len(),672);assert!((0..41).all(|i|r.present(i)));assert_eq!(UniformRow::decode(&r.bytes()).unwrap(),r);let mut bytes=r.bytes();bytes[12]=1;assert!(UniformRow::decode(&bytes).is_err());}
 #[test]fn presence_order_and_budget(){let zero=b(0.);let absent=PropertyBundle::default();let p=PropertyPacket::from_bundles(&[zero.clone(),absent.clone(),zero.clone()],Target::InspectUniform,3*ROW_BYTES).unwrap();assert_eq!(p.rows()[0],p.rows()[2]);assert_ne!(p.rows()[0],p.rows()[1]);assert_eq!(p.rows()[0].property("geometry_opacity"),Some([0.;4]));assert_eq!(p.rows()[1].property("geometry_opacity"),None);let q=PropertyPacket::from_bundles(&[absent,zero.clone(),zero.clone()],Target::InspectUniform,3*ROW_BYTES).unwrap();assert_ne!(p.receipt.packet_sha256,q.receipt.packet_sha256);assert!(PropertyPacket::from_bundles(&[zero.clone()],Target::Raster,ROW_BYTES).is_err());assert!(PropertyPacket::from_bundles(&[zero],Target::InspectUniform,ROW_BYTES-1).is_err());}
 #[test]fn native_ir_uniform_bridge(){
  use crate::material_ir::{self,Definition,Expr,Constant};
  let mut d=Definition::default();d.nodes.insert("v".into(),Expr::Literal(Constant::Float(0.25)));d.nodes.insert("c".into(),Expr::Literal(Constant::Color([0.25,0.5,1.])));d.roots.insert("opacity".into(),"v".into());d.roots.insert("color".into(),"c".into());
  let plan=material_ir::plan(&d,&BTreeMap::new(),&BTreeMap::new(),||false).unwrap();
  let b=uniform_bundle_from_plan(&plan,&BTreeMap::from([("geometry_opacity".into(),"opacity".into()),("transmission_color".into(),"color".into())])).unwrap();
  assert_eq!(b.get("geometry_opacity"),Some(UniformValue::Number(0.25)));assert!(b.get("specular_ior").is_none());
  assert!(uniform_bundle_from_plan(&plan,&BTreeMap::from([("specular_ior".into(),"opacity".into())])).is_err());assert!(uniform_bundle_from_plan(&plan,&BTreeMap::from([("geometry_normal".into(),"color".into())])).is_err());
 }
 #[test]fn bounded_scene_admission(){let absent=PropertyBundle::default();assert!(PropertyPacket::from_bundles(&[absent.clone()],Target::ProgressiveRt,ROW_BYTES).is_err());assert!(PropertyPacket::from_bundles(&[absent,b(0.)],Target::ProgressiveRt,2*ROW_BYTES).is_ok());let unrelated=PropertyBundle::from_constants(&BTreeMap::from([("base_color".into(),json!([1.,1.,1.]))])).unwrap();assert!(PropertyPacket::from_bundles(&[unrelated],Target::ProgressiveRt,ROW_BYTES).is_err());}
 #[test]fn invalid_lanes_and_narrowing(){let mut r=UniformRow::encode(&b(1.)).unwrap().bytes();r[16..20].copy_from_slice(&1f32.to_le_bytes());assert!(UniformRow::decode(&r).is_err());let b=PropertyBundle::from_constants(&BTreeMap::from([("specular_ior".into(),json!(1e-100))])).unwrap();assert!(UniformRow::encode(&b).is_err());}
}
