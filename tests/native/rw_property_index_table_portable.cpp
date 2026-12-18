#include "../../engine/rw_kernel_gpu/contracts/texture/rw_compiled_material_packet_v1.h"
#include <iostream>
#include <cstdlib>
#include <limits>
#include "../../engine/rw_kernel_gpu/backends/shared/rw_property_index_read.hlsli"
#include "../../engine/rw_kernel_gpu/backends/d3d12_raster/material_execution/rw_material_execution_dynamic.hlsli"
using namespace rw_property_index;
namespace {
using Bytes=std::vector<std::uint8_t>;
std::uint32_t bits(float v){std::uint32_t out=0;std::memcpy(&out,&v,sizeof(out));return out;}
void put(Bytes& b,std::uint32_t v){for(std::uint32_t i=0;i<4u;++i){b.push_back(static_cast<std::uint8_t>(v>>(8u*i)));}}
void set(Bytes& b,std::size_t at,std::uint32_t v){for(std::uint32_t i=0;i<4u;++i){b[4u*at+i]=static_cast<std::uint8_t>(v>>(8u*i));}}
void require(bool ok,const char* msg){if(!ok){std::cerr<<msg<<'\n';std::exit(1);}}
Bytes fixture(){
 Bytes b;for(std::uint32_t v:{abi,count,4u,2u,4u,1u,1u,1u,0u,1u,none,0u})put(b,v);
 for(std::uint32_t row=0;row<2u;++row){for(std::uint32_t id=0;id<count;++id){
  std::uint32_t tag=1u,index=(id==8u||id==15u||id==25u||id==34u)?1u:0u;
  if(id==1u)index=2u;
  if(id==normal_ts)index=3u;
  if(context(id)!=none){tag=4u;index=context(id);}
  if(row==1u&&id==1u){tag=2u;index=0u;}
  if(row==1u&&id==6u){tag=3u;index=0u;}
  for(std::uint32_t v:{id,kinds[id],tag,index})put(b,v);
 }}
 for(float v:{0.0f,0.0f,0.0f,0.0f,1.0f,0.0f,0.0f,0.0f,0.2f,0.4f,0.6f,0.0f,0.0f,0.0f,1.0f,0.0f})put(b,bits(v));
 for(std::uint32_t v:{0u,bits(100.0f),0u,bits(1.0f),bits(0.0f),bits(1.0f),bits(0.0f),bits(0.0f),bits(0.0f),0u,bits(50.0f)})put(b,v);
 return b;
}
}
int main(){
 unsigned dynamicKinds209=0;
 for(uint32_t semantic=0;semantic<count;++semantic){
  const uint32_t expected=program_kind(semantic);
  if(expected==0u)continue; // staging admission separately excludes non-VM properties
  require(rwDynamicExpectedKind(semantic,kinds[semantic])==expected,"S209 native/reader Dynamic terminal kind parity");++dynamicKinds209;
 }
 std::cout<<"[PASS] S209 Dynamic terminal kind parity: "<<dynamicKinds209<<" staged semantic IDs\n";
 const Bytes good=fixture();
 const auto check=[&](const Bytes& b){return validate(b.data(),b.size(),1u,1u);};
 require(check(good),"valid mixed U/F/D/context packet");
 for(uint32_t owner=0;owner<4u;++owner)require(target_coat_inactive_or_absent(good.data(),good.size(),owner),"S211 neutral or absent Coat accepted on no-Coat route");
 require(!target_coat_inactive_or_absent(good.data(),good.size(),4u),"S211 missing owner fails");
 for(uint32_t tag:{1u,2u,3u}){
  Bytes active=good;const size_t first=12u+4u*21u;set(active,first+2u,tag);set(active,first+3u,tag==1u?1u:0u);
  require(!target_coat_inactive_or_absent(active.data(),active.size(),0u),"S211 active or potentially active Coat requires admitted route");
 }
 std::cout<<"[PASS] S211 no-Coat target fence: 8 exact owner/weight checks\n";

 // S206: compile the actual scalar HLSL owner/header classification, not a
 // duplicated CPU formula. Compare with the existing admitted packet fixture.
 const auto shader_header=[](const Bytes& b,std::uint32_t bytes){
  if(b.size()<32u)return rwIndexedHeaderState(bytes,0u,0u,0u,0u,0u,0u,0u,0u);
  return rwIndexedHeaderState(bytes,word(b.data(),0u),word(b.data(),1u),word(b.data(),2u),word(b.data(),3u),word(b.data(),4u),word(b.data(),5u),word(b.data(),6u),word(b.data(),7u));
 };
 const auto shader_owner=[&](std::uint32_t owner){
  if(owner>=word(good.data(),2u))return rwIndexedRowState(owner,word(good.data(),2u),none,word(good.data(),3u));
  return rwIndexedRowState(owner,word(good.data(),2u),word(good.data(),8u+owner),word(good.data(),3u));
 };
 const auto length=static_cast<std::uint32_t>(good.size());
 require(shader_header(good,length)==RW_INDEX_OWNER_ACTIVE,"S206 actual admitted header");
 for(std::uint32_t owner=0u;owner<4u;++owner)
  require(shader_owner(owner)==(has_owner(good.data(),good.size(),owner)?RW_INDEX_OWNER_ACTIVE:RW_INDEX_OWNER_ABSENT),"S206 exact owner incl shared row and explicit NONE");
 require(shader_owner(4u)==RW_INDEX_OWNER_INVALID&&shader_owner(none)==RW_INDEX_OWNER_INVALID,"S206 missing requested owner in live bank must not fall through");
 require(rwIndexedRowState(0u,4u,2u,2u)==RW_INDEX_OWNER_INVALID,"S206 corrupt row ordinal");
 require(rwIndexedRowState(0u,4u,none,0u)==RW_INDEX_OWNER_ABSENT,"S206 empty valid bank explicit owner absence");
 const Bytes dummy(32u,0u);
 require(shader_header(dummy,32u)==RW_INDEX_OWNER_ABSENT&&shader_header(dummy,0u)==RW_INDEX_OWNER_ABSENT,"S206 explicit null / RT dummy");
 require(shader_header(dummy,36u)==RW_INDEX_OWNER_INVALID,"S206 oversized zero bank is not absent");
 for(std::uint32_t n=1u;n<length;++n)require(shader_header(good,n)==RW_INDEX_OWNER_INVALID,"S206 truncated live bank");
 require(shader_header(good,length+4u)==RW_INDEX_OWNER_INVALID,"S206 extra payload bytes");
 for(const auto field:{0u,1u,2u,3u,4u,5u,6u,7u}){
  Bytes corrupt=good;set(corrupt,field,0xffffffffu);
  require(shader_header(corrupt,length)==RW_INDEX_OWNER_INVALID,"S206 invalid header field and overflow guard");
 }
 Bytes wrong=good;set(wrong,0u,0u);require(shader_header(wrong,length)==RW_INDEX_OWNER_INVALID,"S206 invalid ABI does not mean absent");
 wrong=dummy;set(wrong,7u,1u);require(shader_header(wrong,32u)==RW_INDEX_OWNER_INVALID,"S206 partial zero header not absent");
 std::cout<<"[PASS] S206 actual shared owner classifier: 4 owners, explicit absence, invalid owner/row, "<<(length-1u)<<" truncations, malformed headers and bounds\n";

 // S207: actual shared value validator for ordinary U/F/D. Error W is
 // never a scalar, RGB, or IOR value even if XYZ is otherwise plausible.
 unsigned valueCases=0;
 const auto ordinary=[&](uint id,uint kind,float x,float y,float z,float w,bool fixedSample,bool expected){
  require(rwIndexedOrdinaryValueValid(id,kind,x,y,z,w,fixedSample)==expected,"S207 ordinary value contract");++valueCases;
 };
 for(const auto id:{0u,2u,3u,4u,6u,7u,21u,23u,24u,26u})for(const bool fixedSample:{false,true}){
  for(const float v:{0.f,.5f,1.f})ordinary(id,1u,v,0,0,0,fixedSample,true);
  ordinary(id,1u,1,0,0,-1,fixedSample,false);
  ordinary(id,1u,-.01f,0,0,0,fixedSample,false);
  ordinary(id,1u,1.01f,0,0,0,fixedSample,false);
  ordinary(id,1u,.5f,.5f,0,0,fixedSample,false);
  ordinary(id,1u,std::numeric_limits<float>::quiet_NaN(),0,0,0,fixedSample,false);
  ordinary(id,1u,std::numeric_limits<float>::infinity(),0,0,0,fixedSample,false);
  ordinary(id,1u,-1e-7f,0,0,0,fixedSample,fixedSample);
 }
 for(const auto id:{1u,5u,22u,42u})for(const bool fixedSample:{false,true}){
  const uint kind=id==42u?6u:2u;
  ordinary(id,kind,0,.5f,1,0,fixedSample,true);
  ordinary(id,kind,1,0,1,-1,fixedSample,false);
  ordinary(id,kind,1,1,1,1,fixedSample,false);
  ordinary(id,kind,1,1.1f,0,0,fixedSample,false);
  ordinary(id,kind,1,0,std::numeric_limits<float>::infinity(),0,fixedSample,false);
 }
 for(const auto id:{8u,25u})for(const bool fixedSample:{false,true}){
  for(const float v:{1.f,1.5f,3.f})ordinary(id,1u,v,0,0,0,fixedSample,true);
  for(const float v:{0.f,.999f,3.001f})ordinary(id,1u,v,0,0,0,fixedSample,false);
  ordinary(id,1u,1.5f,0,0,-1,fixedSample,false);
  ordinary(id,2u,1.5f,0,0,0,fixedSample,false);
 }
 ordinary(41u,5u,0,0,1,0,false,false);
 ordinary(37u,4u,0,1,0,0,false,false);
 std::cout<<"[PASS] S207 actual shared ordinary U/F/D value boundary: "<<valueCases<<" cases\n";

 // S208: compare the actual read-side Fixed validator to native admission
 // using the same serialized descriptor. Independently test non-scalar lanes.
 unsigned fixedCases208=0,normalCases208=0;
 const auto fixed208=[&](uint semantic,const Bytes& desc,bool expected){
  const auto f=[&](uint i){return number(word(desc.data(),i));};
  const bool shader=rwIndexedFixedDescriptorValid(semantic,word(desc.data(),0u),1u,word(desc.data(),2u),f(1u),f(10u),f(3u),f(4u),f(5u),f(6u),f(7u),f(8u),word(desc.data(),9u));
  require(shader==expected&&shader==valid_fixed(desc.data(),0u,1u,semantic),"S208 Fixed descriptor parity");++fixedCases208;
 };
 const Bytes descriptor(good.end()-44,good.end());
 for(const auto semantic:{1u,6u,8u,25u,41u,42u}){
  fixed208(semantic,descriptor,true);
  for(const auto field:{1u,3u,4u,5u,6u,7u,8u,10u})for(const auto v:{std::numeric_limits<float>::quiet_NaN(),std::numeric_limits<float>::infinity(),-std::numeric_limits<float>::infinity()}){
   Bytes d=descriptor;set(d,field,bits(v));fixed208(semantic,d,false);
  }
  for(const auto field:{0u,2u,9u}){Bytes d=descriptor;set(d,field,0xffffffffu);fixed208(semantic,d,false);}
  for(const auto field:{1u,10u})for(const auto v:{0.f,1.f,10000.f,10001.f}){Bytes d=descriptor;set(d,field,bits(v));fixed208(semantic,d,v>=1.f&&v<=10000.f);}
  for(const auto field:{7u,8u})for(const auto v:{-1.01f,-1.f,1.f,1.01f}){Bytes d=descriptor;set(d,field,bits(v));fixed208(semantic,d,v>=-1.f&&v<=1.f);}
  for(const auto mode:{0u,1u,2u,3u}){Bytes d=descriptor;set(d,9u,mode);fixed208(semantic,d,mode<=2u);}
  Bytes d=descriptor;set(d,2u,1u);fixed208(semantic,d,semantic==41u);
  d=descriptor;set(d,3u,bits(.5f));fixed208(semantic,d,semantic!=8u&&semantic!=25u);
  set(d,4u,bits(.25f));fixed208(semantic,d,semantic!=8u&&semantic!=25u&&semantic!=41u);
  d=descriptor;set(d,5u,bits(0.f));fixed208(semantic,d,false);
  d=descriptor;set(d,5u,bits(0.f));set(d,6u,bits(1.f));fixed208(semantic,d,true);
 }
 const auto neutral208=[&](float x,float y,float z,float w,bool expected){require(rwIndexedNeutralNormalValid(x,y,z,w)==expected,"S208 neutral NormalTS");++normalCases208;};
 const auto direction208=[&](float x,float y,float z,float w,bool expected){require(rwIndexedDirectionValid(x,y,z,w)==expected,"S208 uniform direction");++normalCases208;};
 const auto encoded208=[&](float x,float y,float z,uint channel,bool expected){require(rwIndexedEncodedNormalValid(x,y,z,channel)==expected,"S208 encoded normal sample");++normalCases208;};
 neutral208(0,0,1,0,true);neutral208(0,0,1,-1,false);neutral208(0,0,0,0,false);neutral208(1,0,0,0,false);
 direction208(0,0,1,0,true);direction208(-1,0,0,0,true);direction208(.6f,.8f,0,0,true);direction208(0,0,0,0,false);direction208(1,1,0,0,false);direction208(1,0,0,-1,false);direction208(1,0,0,.1f,false);direction208(1.001f,0,0,0,false);
 for(const auto v:{std::numeric_limits<float>::quiet_NaN(),std::numeric_limits<float>::infinity(),-std::numeric_limits<float>::infinity()}){
  neutral208(0,0,v,0,false);neutral208(0,0,1,v,false);
  direction208(v,0,1,0,false);direction208(0,v,1,0,false);direction208(0,0,v,0,false);direction208(0,0,1,v,false);
  for(const auto channel:{0u,1u}){encoded208(v,.5f,1,channel,false);encoded208(.5f,v,1,channel,false);encoded208(.5f,.5f,v,channel,false);}
 }
 for(const auto channel:{0u,1u,2u})for(const auto v:{-.01f,0.f,.5f,1.f,1.01f}){encoded208(v,.5f,1,channel,channel<=1u&&v>=0&&v<=1);}
 std::cout<<"[PASS] S208 shared Fixed descriptor/native parity: "<<fixedCases208<<" cases; NormalTS/direction/sample: "<<normalCases208<<" cases\n";
 require(has_owner(good.data(),good.size(),0u)&&has_owner(good.data(),good.size(),1u)&&!has_owner(good.data(),good.size(),2u)&&has_owner(good.data(),good.size(),3u),"bound and unbound reflected owners");
 require(!has_owner(good.data(),good.size(),4u)&&!has_owner(nullptr,0u,0u)&&!has_owner(good.data(),32u,0u),"missing or truncated reflected owner table");
 std::array<float,4> value{};
 require(uniform_value(good.data(),good.size(),0u,1u,value)&&value==std::array<float,4>{.2f,.4f,.6f,0.f},"exact Uniform RGB");
 require(uniform_value(good.data(),good.size(),3u,1u,value)&&value==std::array<float,4>{.2f,.4f,.6f,0.f},"shared owner row");
 require(!uniform_value(good.data(),good.size(),1u,1u,value)&&!uniform_value(good.data(),good.size(),1u,6u,value)&&!uniform_value(good.data(),good.size(),2u,1u,value)&&!uniform_value(good.data(),good.size(),0u,37u,value)&&!uniform_value(good.data(),48u,0u,1u,value),"non-Uniform and invalid reads reject");
 require(context_value(good.data(),good.size(),0u,37u)&&!context_value(good.data(),good.size(),0u,1u)&&!context_value(good.data(),good.size(),2u,37u),"context exact tag and query");
 Record r{};
 const auto get=[&](std::uint32_t owner,std::uint32_t id){return lookup(good.data(),good.size(),owner,id,r);};
 require(get(0u,1u)==Lookup::present&&r.tag==1u&&r.kind==2u,"typed Uniform");
 require(get(1u,1u)==Lookup::present&&r.tag==2u&&r.index==0u,"typed Fixed");
 require(get(1u,6u)==Lookup::present&&r.tag==3u&&r.kind==1u,"typed Dynamic");
 require(get(3u,40u)==Lookup::present&&r.tag==4u&&r.index==1u,"typed Context");
 require(get(2u,1u)==Lookup::absent&&get(4u,1u)==Lookup::absent,"explicit absent owner");
 require(get(0u,count)==Lookup::invalid&&lookup(good.data(),48u,0u,1u,r)==Lookup::invalid,"invalid lookup");
 Bytes wrong_kind=good;set(wrong_kind,12u+4u*1u+1u,1u);
 require(lookup(wrong_kind.data(),wrong_kind.size(),0u,1u,r)==Lookup::invalid,"wrong kind cannot fall back");
 require(!validate(good.data(),good.size(),0u,1u),"external resource mismatch");
 constexpr std::size_t start=12u,second=start+4u*count,uniforms=second+4u*count,fixed=uniforms+16u;
 // Physical emission is valid authoring/staging data, not a unitless renderer lane.
 require(target_emission_admitted(good.data(),good.size(),0u),"zero physical EDF allowed");
 Bytes active_emission=good;set(active_emission,start+4u*30u+3u,1u);
 require(check(active_emission)&&!target_emission_admitted(active_emission.data(),active_emission.size(),0u),"positive physical luminance fails closed before projection");
 require(target_emission_admitted(active_emission.data(),active_emission.size(),1u),"other owner remains neutral");
 Bytes legacy_emission=good;set(legacy_emission,start+4u*legacy_emission_color+3u,2u);
 require(check(legacy_emission)&&target_emission_admitted(legacy_emission.data(),legacy_emission.size(),0u),"unitless legacy emission remains independent");
 const auto reject=[&](std::size_t at,std::uint32_t v,const char* name){Bytes invalid=good;set(invalid,at,v);require(!check(invalid),name);};
 reject(0u,0u,"bad ABI");reject(2u,20001u,"owner budget");reject(3u,0xffffffffu,"row overflow");reject(8u,2u,"bad owner index");
 reject(start+4u*6u,5u,"bad semantic ordinal");reject(start+4u*6u+1u,2u,"bad value kind");reject(start+4u*6u+2u,99u,"unknown tag");reject(start+4u*6u+3u,4u,"bad constant index");
 reject(second+4u*1u+3u,1u,"bad map index");reject(second+4u*6u+3u,1u,"bad program index");reject(start+4u*8u+2u,4u,"IOR cannot read geometry context");reject(start+4u*37u+3u,1u,"bad context query");
 reject(uniforms+4u,0u,"zero IOR");reject(uniforms+8u,0x7fc00000u,"nonfinite color");reject(uniforms,0x80000000u,"negative zero");reject(start+4u*normal_ts+2u,3u,"dynamic tangent normal unqualified");reject(start+4u*normal_ts+3u,0u,"non-neutral uniform tangent normal");reject(start+4u*legacy_emission_color+1u,2u,"aux radiance cannot masquerade as physical RGB");reject(fixed,1u,"bad artifact index");reject(fixed+1u,bits(0.0f),"bad mapping scale");
 // Encoded normal is a distinct Fixed source; it cannot enter color sampling.
 Bytes normal=good;set(normal,second+4u*1u+2u,1u);set(normal,second+4u*1u+3u,2u);
 set(normal,second+4u*normal_ts+2u,2u);set(normal,second+4u*normal_ts+3u,0u);set(normal,fixed+2u,1u);
 require(check(normal),"valid Fixed BC5 tangent-space normal");
 Bytes normal_bias=normal;set(normal_bias,fixed+4u,bits(.1f));require(!check(normal_bias),"tangent normal rejects bias");
 Bytes normal_channel=normal;set(normal_channel,fixed+2u,2u);require(!check(normal_channel),"invalid tangent normal channel");
 // Physical-only quantities must not be encoded as normalized spatial carriers.
 // Specular Weight (4) and Emission Color (31) also have an admitted
 // normalized staging carrier. Physical FP32 recipe admission is separate.
 for(const auto id:{30u,33u,34u})for(const auto tag:{2u,3u}){Bytes invalid=good;set(invalid,start+4u*id+2u,tag);set(invalid,start+4u*id+3u,0u);require(!check(invalid),"non-normalized spatial carrier rejected");}
 // Coat IOR accepts Fixed or typed-terminal Dynamic staging; bank admission is separate.
 Bytes fixed_ior=good;set(fixed_ior,start+4u*25u+2u,2u);set(fixed_ior,start+4u*25u+3u,0u);
 require(check(fixed_ior)&&fixed_artifact_semantic(25u)==13u&&program_kind(25u)==4u&&target_spatial(25u),"physical Fixed IOR staging");
 Bytes dynamic_ior=fixed_ior;set(dynamic_ior,start+4u*25u+2u,3u);require(check(dynamic_ior),"physical Dynamic IOR structural staging; typed terminal VM validation separate");
 Bytes active_dynamic=dynamic_ior;set(active_dynamic,start+4u*21u+3u,1u);
 require(target_opaque_context_admitted(active_dynamic.data(),active_dynamic.size(),0u),"ordinary active Dynamic IOR context");
 require(!target_context_admitted(active_dynamic.data(),active_dynamic.size(),0u),"strict optical Uniform-only IOR fence");
 // Independent physical base IOR uses a different terminal type and retains the optical fence.
 for(uint32_t tag:{2u,3u}){Bytes base=good;set(base,start+4u*8u+2u,tag);set(base,start+4u*8u+3u,0u);
 require(check(base)&&program_kind(8u)==5u&&target_spatial(8u),"base IOR spatial staging");
 require(target_specular_admitted(base.data(),base.size(),0u),"ordinary base IOR context");
 require(!target_context_admitted(base.data(),base.size(),0u),"optical base IOR remains Uniform");}
 Bytes biased_ior=fixed_ior;set(biased_ior,fixed+4u,bits(.1f));require(!check(biased_ior),"physical IOR prohibits affine remapping");
 // Actual immutable carrier role and every stored mip sample, not just ordinal.
 rw_typed_texture::Layout physical_layout{};require(rw_typed_texture::plan_layout(8u,2u,2u,1024u,4096u,physical_layout),"physical layout");
 rw_typed_texture::TextureHeader h{rw_typed_texture::carrier_version,sizeof(rw_typed_texture::TextureHeader),8u,3u,2u,2u,physical_layout.count,0u,physical_layout.tight_bytes,{1u}};
 Bytes pixels;for(float v:{1.f,1.5f,2.f,3.f,1.875f})put(pixels,bits(v));
 uint8_t digest[32]={1u};rw_compiled_material::Image physical_image{{sizeof(rw_artifact_ffi::Request),rw_artifact_ffi::version,&h,physical_layout.mips,physical_layout.count,0u,pixels.data(),pixels.size(),digest,digest,1024u,4096u,4096u,4096u},13u,0u};
 require(rw_compiled_material::indexed_fixed_compatible(25u,0u,physical_image),"R32 physical IOR payload admitted");
 require(rw_compiled_material::indexed_fixed_compatible(8u,0u,physical_image),"base IOR FP32 role/domain");
 require(!rw_compiled_material::indexed_fixed_compatible(4u,0u,physical_image),"IOR out of weight domain");
 for(size_t i=0;i<5;i++)set(pixels,i,bits(.25f*float(i)));
 require(rw_compiled_material::indexed_fixed_compatible(4u,0u,physical_image),"bounded physical FP32 weight");
 require(!rw_compiled_material::indexed_fixed_compatible(8u,0u,physical_image),"weight cannot be IOR");
 {size_t i=0;for(float v:{1.f,1.5f,2.f,3.f,1.875f})set(pixels,i++,bits(v));}

 require(!rw_compiled_material::indexed_fixed_compatible(25u,1u,physical_image),"physical wrong channel rejected");
 for(float v:{.99f,3.01f,std::numeric_limits<float>::quiet_NaN(),std::numeric_limits<float>::infinity()}){set(pixels,4,bits(v));require(!rw_compiled_material::indexed_fixed_compatible(25u,0u,physical_image),"invalid physical mip rejected");}set(pixels,4,bits(1.875f));
 h.format=1u;require(!rw_compiled_material::indexed_fixed_compatible(25u,0u,physical_image),"UNORM cannot masquerade as physical IOR");h.format=8u;
 std::array<uint32_t,112> physical_remap{};physical_remap.fill(none);physical_remap[0]=0u;std::array<uint32_t,64> physical_programs{};physical_programs.fill(none);physical_programs[0]=0u;
 const auto reduced_physical=project_resources(fixed_ior,reduced_exclusions,physical_remap,1u,physical_programs,1u);
 require(uniform_value(reduced_physical.data(),reduced_physical.size(),0u,25u,value)&&value[0]==1.f,"reduced neutral IOR is positive");
 // Positive structural fixtures for the dual-domain normalized carriers.
 for(const auto id:{4u,31u})for(const auto tag:{2u,3u}){Bytes spatial_carrier=good;set(spatial_carrier,start+4u*id+2u,tag);set(spatial_carrier,start+4u*id+3u,0u);require(check(spatial_carrier),"dual-domain normalized carrier staged");require(lookup(spatial_carrier.data(),spatial_carrier.size(),0u,id,r)==Lookup::present&&r.tag==tag,"exact dual-domain descriptor");}
 require(fixed_artifact_semantic(4u)==13u&&program_kind(4u)==1u&&target_spatial(4u),"normalized specular weight resource policy");
 require(fixed_artifact_semantic(31u)==2u&&program_kind(31u)==3u&&!target_spatial(31u),"normalized physical emission staging only");
 // Beyond-V8 staging is structurally valid independently of renderer admission.
 Bytes generic=good;
 for(const auto id:{0u,3u,28u}){set(generic,second+4u*id+2u,2u);set(generic,second+4u*id+3u,0u);}
 for(const auto id:{23u,35u}){set(generic,second+4u*id+2u,3u);set(generic,second+4u*id+3u,0u);}
 require(check(generic),"generic spatial semantic staging");
 for(const auto id:{0u,3u,28u,23u,35u}){require(lookup(generic.data(),generic.size(),1u,id,r)==Lookup::present&&r.tag==(id==23u||id==35u?3u:2u)&&r.index==0u,"generic exact resource descriptor");}
 // The target-neutral selection/remap path never looks at six V8 slots.
 // Remap the same generic resources into a larger packet containing legacy
 // owners, and verify exact mapping payload, repeated owner and absent owner.
 const auto selected=select_resources(generic,reduced_exclusions);
 require(selected.images[0]&&selected.programs[0],"generic resource liveness");
 std::array<uint32_t,112> image_remap{};image_remap.fill(none);image_remap[0]=3u;
 std::array<uint32_t,64> program_remap{};program_remap.fill(none);program_remap[0]=2u;
 const auto projected=project_resources(generic,reduced_exclusions,image_remap,4u,program_remap,3u);
 require(validate(projected.data(),projected.size(),4u,3u),"generic remapped table");
 for(const auto id:{0u,3u,28u}){require(lookup(projected.data(),projected.size(),1u,id,r)==Lookup::present&&r.tag==2u,"generic fixed survives projection");
  const size_t at=8u+word(projected.data(),2)+4u*word(projected.data(),3)*count+4u*word(projected.data(),4)+11u*r.index;
  require(word(projected.data(),at)==3u&&word(projected.data(),at+1)==bits(100.f)&&word(projected.data(),at+10)==bits(50.f),"exact remapped fixed record");}
 require(lookup(projected.data(),projected.size(),1u,35u,r)==Lookup::present&&r.tag==3u&&r.index==2u,"generic dynamic survives projection");
 require(uniform_value(projected.data(),projected.size(),1u,23u,value)&&value==std::array<float,4>{},"reduced Coat Roughness neutralized with Coat Weight");
 require(word(projected.data(),8)==word(projected.data(),11)&&word(projected.data(),10)==none,"shared and unbound owners survive");
 require(context_value(projected.data(),projected.size(),1u,37u),"context survives projection");
 // Removing only the two explicitly excluded channels removes both resources.
 Bytes excluded_only=good;
 set(excluded_only,second+4u*1u+2u,1u);set(excluded_only,second+4u*1u+3u,2u);
 set(excluded_only,second+4u*6u+2u,1u);set(excluded_only,second+4u*6u+3u,0u);
 set(excluded_only,second+4u*legacy_emission_color+2u,2u);set(excluded_only,second+4u*legacy_emission_color+3u,0u);
 set(excluded_only,second+4u*21u+2u,3u);set(excluded_only,second+4u*21u+3u,0u);
 set(excluded_only,second+4u*23u+2u,3u);set(excluded_only,second+4u*23u+3u,0u);
 const auto retired=select_resources(excluded_only,reduced_exclusions);
 require(!retired.images[0]&&!retired.programs[0],"excluded resources retired");
 image_remap.fill(none);program_remap.fill(none);
 const auto neutral=project_resources(excluded_only,reduced_exclusions,image_remap,0u,program_remap,0u);
 require(validate(neutral.data(),neutral.size(),0u,0u)&&word(neutral.data(),3)==1u,"deduplicate neutralized rows");
 require(uniform_value(neutral.data(),neutral.size(),1u,21u,value)&&value==std::array<float,4>{},"explicit neutral coat");
 require(uniform_value(neutral.data(),neutral.size(),1u,legacy_emission_color,value)&&value==std::array<float,4>{},"explicit neutral emission");
 bool failed=false;try{(void)project_resources(generic,0u,image_remap,0u,program_remap,0u);}catch(const std::runtime_error&){failed=true;}require(failed,"missing resource remap rejects");
 failed=false;try{(void)select_resources(generic,1ull<<35u);}catch(const std::runtime_error&){failed=true;}require(failed,"unapproved target neutralization rejects");
 Bytes ior=good;Bytes extra;for(float v:{.5f,0.f,0.f,0.f})put(extra,bits(v));ior.insert(ior.begin()+4u*fixed,extra.begin(),extra.end());set(ior,4u,5u);set(ior,start+4u*25u+3u,4u);set(ior,start+4u*21u+3u,1u);
 require(check(ior)&&!target_context_admitted(ior.data(),ior.size(),0u),"active invalid coat IOR rejected");
 set(ior,start+4u*21u+3u,0u);require(target_context_admitted(ior.data(),ior.size(),0u),"inactive coat preserves IOR");
 Bytes spec=good;set(spec,start+4u*4u+3u,1u);require(target_specular_admitted(spec.data(),spec.size(),0u),"valid specular limits");
 set(spec,uniforms+4u,bits(1.5f));require(check(spec)&&!target_specular_admitted(spec.data(),spec.size(),0u),"unqualified specular weight above one");
 set(spec,start+4u*4u+3u,0u);require(target_specular_admitted(spec.data(),spec.size(),0u),"valid specular IOR");
 set(spec,uniforms+4u,bits(.5f));require(check(spec)&&!target_specular_admitted(spec.data(),spec.size(),0u),"unqualified sub-unity specular IOR");
 failed=false;try{(void)select_resources(generic,1ull<<23u);}catch(const std::runtime_error&){failed=true;}require(failed,"roughness cannot be excluded alone");
 std::cout<<"Indexed resource selection: generic F/D, remaps, exclusions, shared/absent owners PASS\n";
 Bytes truncated=good;truncated.pop_back();require(!check(truncated),"truncated packet");
 Bytes unbound;for(std::uint32_t v:{abi,count,1u,0u,0u,0u,0u,0u,none})put(unbound,v);require(validate(unbound.data(),unbound.size(),0u,0u),"unbound owner");
 std::cout<<"Indexed property table: mixed U/F/D/context, negative and dual-domain fixtures, unbound owner PASS\n";
 return 0;
}
