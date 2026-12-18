#pragma once
// D27 indexed property staging ABI. Pointer-free LE words. This reader is
// deliberately independent of the legacy V2/V3 renderer-specific layouts.
// A real renderer must also validate actual image and program resource types.
#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <vector>
#include <map>
#include <stdexcept>
namespace rw_property_index {
constexpr std::uint32_t abi=0x00020002u, surface_count=41u, normal_ts=41u, legacy_emission_color=42u, count=43u, none=0xffffffffu;
constexpr std::uint32_t kinds[count]={1,2,1,1,1,2,1,1,1,1,2,1,2,1,1,1,1,2,1,2,1,1,2,1,1,1,1,1,2,1,1,2,1,1,1,1,3,4,4,4,4,5,6};
constexpr std::size_t max_bytes=32u*1024u*1024u;
struct Record {std::uint32_t semantic,kind,tag,index;};
static_assert(sizeof(Record)==16,"property descriptor size");
// Exact carrier semantic ordinal (compiled_texture::Semantic), zero is unsupported.
inline std::uint32_t fixed_artifact_semantic(std::uint32_t id){switch(id){
 case 1:return 1;case 2:return 5;case 6:return 4;case 7:case 24:return 18;case 9:return 17;case 21:return 15;case 23:return 16;case 35:return 8;
 case 5:case 22:case 28:case 31:return 2;case 0:case 3:case 4:case 8:case 16:case 25:case 26:case 27:case 29:case 32:return 13;
 case normal_ts:return 9;case legacy_emission_color:return 3;default:return 0;}}
inline bool spatial(std::uint32_t id){return fixed_artifact_semantic(id)!=0;}
// All ordinary canonical spatial consumers, including the six compatibility lanes.
inline bool target_spatial(std::uint32_t id){switch(id){case 0:case 1:case 2:case 3:case 4:case 5:case 6:case 7:case 8:case 21:case 22:case 23:case 24:case 25:case 26:case 27:case 28:case 29:case normal_ts:case legacy_emission_color:return true;default:return false;}}
inline std::uint32_t program_kind(std::uint32_t id){return id==25u?4u:id==8u?5u:!spatial(id)||id==normal_ts?0u:(kinds[id]==2u||kinds[id]==6u?3u:1u);}
inline std::uint32_t context(std::uint32_t id){return id==37u||id==39u?0u:id==38u||id==40u?1u:none;}
inline std::uint32_t word(const std::uint8_t* bytes,std::size_t i){const auto* p=bytes+4u*i;return std::uint32_t(p[0])|(std::uint32_t(p[1])<<8u)|(std::uint32_t(p[2])<<16u)|(std::uint32_t(p[3])<<24u);}
// Only use after full packet admission. A graph-free Uniform owner also participates.
inline bool has_owner(const std::uint8_t* bytes,std::size_t length,std::uint32_t owner){
 if(!bytes||length<32u||word(bytes,0)!=abi||word(bytes,1)!=count)return false;
 const auto owners=word(bytes,2),rows=word(bytes,3);
 if(owner>=owners||32ull+4ull*owners>length)return false;
 return word(bytes,8u+owner)<rows;
}
inline float number(std::uint32_t bits){float v=0;static_assert(sizeof(v)==sizeof(bits),"FP32 layout");std::memcpy(&v,&bits,sizeof(v));return v;}
// A single typed lookup for CPU consumers, including optical lowering. The
// payload must still pass full validate() before admission to the renderer.
enum class Lookup { absent, invalid, present };
inline Lookup lookup(const std::uint8_t* bytes,std::size_t length,std::uint32_t owner,std::uint32_t id,Record& out){
 out={};if(id>=count||!bytes||length<32u||word(bytes,0)!=abi||word(bytes,1)!=count)return Lookup::invalid;
 const auto owners=word(bytes,2),rows=word(bytes,3);
 if(owner>=owners)return Lookup::absent;
 if(32ull+4ull*owners>length)return Lookup::invalid;
 const auto row=word(bytes,8u+owner);if(row==none)return Lookup::absent;if(row>=rows)return Lookup::invalid;
 const std::uint64_t first=8ull+owners+4ull*(std::uint64_t(row)*count+id);
 if((first+4ull)*4ull>length)return Lookup::invalid;
 Record r{word(bytes,size_t(first)),word(bytes,size_t(first+1)),word(bytes,size_t(first+2)),word(bytes,size_t(first+3))};
 if(r.semantic!=id||r.kind!=kinds[id])return Lookup::invalid;
 switch(r.tag){
 case 1u: if(r.index>=word(bytes,4))return Lookup::invalid;break;
 case 2u: if(!spatial(id)||r.index>=word(bytes,5))return Lookup::invalid;break;
 case 3u: if(!program_kind(id)||r.index>=word(bytes,6))return Lookup::invalid;break;
 case 4u: if(context(id)==none||r.index!=context(id))return Lookup::invalid;break;
 default:return Lookup::invalid;
 }
 out=r;return Lookup::present;
}
inline bool uniform_value(const std::uint8_t* bytes,std::size_t length,std::uint32_t owner,std::uint32_t id,std::array<float,4>& out){
 out={};Record r{};if(lookup(bytes,length,owner,id,r)!=Lookup::present||r.tag!=1u)return false;
 const std::uint64_t offset=8ull+word(bytes,2)+4ull*word(bytes,3)*count+4ull*r.index;
 if((offset+4ull)*4ull>length)return false;
 for(std::size_t i=0;i<4u;++i)out[i]=number(word(bytes,size_t(offset)+i));
 return true;
}
// S211: an RT target without Coat support must not silently ignore the
// canonical owner. Only an absent owner or exact Uniform zero is inactive.
// Call on a fully admitted packet; spatial weight may be active anywhere.
inline bool target_coat_inactive_or_absent(const std::uint8_t* bytes,std::size_t length,std::uint32_t owner){
 if(!bytes||length<32u||owner>=word(bytes,2))return false;
 Record r{};const auto state=lookup(bytes,length,owner,21u,r);
 if(state==Lookup::absent)return true;
 std::array<float,4> value{};
 return state==Lookup::present&&r.tag==1u&&uniform_value(bytes,length,owner,21u,value)&&value==std::array<float,4>{};
}
inline bool target_fuzz_inactive_or_absent(const std::uint8_t* bytes,std::size_t length,std::uint32_t owner){
 if(!bytes||length<32u||owner>=word(bytes,2))return false;
 Record r{};const auto state=lookup(bytes,length,owner,27u,r);if(state==Lookup::absent)return true;std::array<float,4> v{};return state==Lookup::present&&uniform_value(bytes,length,owner,27u,v)&&v==std::array<float,4>{};
}
inline bool target_fuzz_admitted(const std::uint8_t* bytes,std::size_t length,std::uint32_t owner,bool gas){
 if(gas){std::array<float,4> v{};return target_fuzz_inactive_or_absent(bytes,length,owner)&&uniform_value(bytes,length,owner,28u,v)&&uniform_value(bytes,length,owner,29u,v);}
 if(target_fuzz_inactive_or_absent(bytes,length,owner))return true;
 for(uint32_t id:{9u,16u,32u,35u,36u}){std::array<float,4> v{};if(!uniform_value(bytes,length,owner,id,v)||v[0]!=(id==35u?1.f:0.f))return false;}return true;
}
inline bool context_value(const std::uint8_t* bytes,std::size_t length,std::uint32_t owner,std::uint32_t id){
 Record r{};return lookup(bytes,length,owner,id,r)==Lookup::present&&r.tag==4u;
}
// Target admission is narrower than staging: no ignored world-direction
// overrides. Spatial coat may be nonzero anywhere and needs its frame.
inline bool target_specular_admitted(const std::uint8_t* bytes,std::size_t length,std::uint32_t owner){
 std::array<float,4> weight{},ior{};Record w{};
 if(lookup(bytes,length,owner,4u,w)!=Lookup::present)return false;
 const bool valid_weight=(w.tag==1u&&uniform_value(bytes,length,owner,4u,weight)&&weight[0]>=0.f&&weight[0]<=1.f)||w.tag==2u||w.tag==3u;
 Record i{};return valid_weight&&lookup(bytes,length,owner,8u,i)==Lookup::present&&(i.tag==2u||i.tag==3u||(uniform_value(bytes,length,owner,8u,ior)&&ior[0]>=1.f&&ior[0]<=3.f));
}
// Physical emission is not the unitless legacy lane. No silent loss of active EDF.
inline bool target_emission_admitted(const std::uint8_t* bytes,std::size_t length,std::uint32_t owner){
 std::array<float,4> luminance{};return uniform_value(bytes,length,owner,30u,luminance)&&luminance[0]==0.f;
}
inline bool target_context_admitted(const std::uint8_t* bytes,std::size_t length,std::uint32_t owner){
 if(!context_value(bytes,length,owner,37u)||!context_value(bytes,length,owner,38u))return false;
 std::array<float,4> base_ior{};if(!uniform_value(bytes,length,owner,8u,base_ior)||base_ior[0]<1.f||base_ior[0]>3.f)return false;
 Record coat{};if(lookup(bytes,length,owner,21u,coat)!=Lookup::present)return false;
 bool active=true;
 if(coat.tag==1u){std::array<float,4> v{};if(!uniform_value(bytes,length,owner,21u,v))return false;active=v[0]>0.f;}
 else if(coat.tag!=2u&&coat.tag!=3u)return false;
 if(!active)return true;
 std::array<float,4> ior{};
 return context_value(bytes,length,owner,39u)&&context_value(bytes,length,owner,40u)&&uniform_value(bytes,length,owner,25u,ior)&&ior[0]>=1.f&&ior[0]<=3.f;
}
inline bool target_opaque_context_admitted(const std::uint8_t* bytes,std::size_t length,std::uint32_t owner,bool independent_frames=false){
 const auto tangent=[&](uint32_t id){std::array<float,4> v{};return context_value(bytes,length,owner,id)||uniform_value(bytes,length,owner,id,v);};
 // Private contextual execution admits either neutral or a validated Fixed
 // tangent-space map on an explicit World frame; Dynamic NormalTS stays fenced.
 std::array<float,4> neutral_ts{};Record ts{};
 const bool world_ts=lookup(bytes,length,owner,normal_ts,ts)==Lookup::present&&ts.kind==5u&&
    ((ts.tag==1u&&uniform_value(bytes,length,owner,normal_ts,neutral_ts)&&neutral_ts==std::array<float,4>{0.f,0.f,1.f,0.f})||ts.tag==2u);
 const bool world_base=independent_frames&&tangent(37u)&&world_ts;
 if((!context_value(bytes,length,owner,37u)&&!world_base)||!tangent(38u))return false;
 Record coat{};if(lookup(bytes,length,owner,21u,coat)!=Lookup::present)return false;
 bool active=true;
 if(coat.tag==1u){std::array<float,4> v{};if(!uniform_value(bytes,length,owner,21u,v))return false;active=v[0]>0.f;}
 else if(coat.tag!=2u&&coat.tag!=3u)return false;
 if(!active)return true;
 std::array<float,4> ior{};
 Record ior_record{};return (context_value(bytes,length,owner,39u)||(independent_frames&&tangent(39u)))&&tangent(40u)&&lookup(bytes,length,owner,25u,ior_record)==Lookup::present&&(ior_record.tag==2u||ior_record.tag==3u||(uniform_value(bytes,length,owner,25u,ior)&&ior[0]>=1.f&&ior[0]<=3.f));
}
inline bool between(float v,float lo,float hi){return v>=lo&&v<=hi;}
inline bool valid_uniform(const std::uint8_t* bytes,std::size_t first,std::uint32_t id,std::uint32_t kind){
 std::array<float,4> v{};
 for(std::size_t i=0;i<v.size();++i){const auto b=word(bytes,first+i);v[i]=number(b);if(!std::isfinite(v[i])||b==0x80000000u)return false;}
 if(v[3]!=0.0f)return false;
 switch(kind){
 case 1u:
  if(v[1]!=0.0f||v[2]!=0.0f)return false;
  switch(id){case 8:case 15:case 25:case 34:return v[0]>0.0f;case 4:case 11:case 18:case 30:case 33:return v[0]>=0.0f;case 13:case 20:return between(v[0],-1.0f,1.0f);default:return between(v[0],0.0f,1.0f);}
 case 2u: return v[0]>=0.0f&&v[1]>=0.0f&&v[2]>=0.0f&&(id==31u||(v[0]<=1.0f&&v[1]<=1.0f&&v[2]<=1.0f));
 case 3u: return v[1]==0.0f&&v[2]==0.0f&&(v[0]==0.0f||v[0]==1.0f);
 case 5u: return id==normal_ts&&v[0]==0.0f&&v[1]==0.0f&&v[2]==1.0f;
 case 6u: return id==legacy_emission_color&&between(v[0],0.0f,1.0f)&&between(v[1],0.0f,1.0f)&&between(v[2],0.0f,1.0f);
 case 4u: return std::abs(double(v[0])*double(v[0])+double(v[1])*double(v[1])+double(v[2])*double(v[2])-1.0)<=4e-7;
 default: return false;
 }
}
inline bool valid_fixed(const std::uint8_t* bytes,std::size_t first,std::uint32_t images,std::uint32_t id){
 const auto f=[&](std::size_t i){return number(word(bytes,first+i));};
 const float c=f(5),s=f(6);
 return word(bytes,first)<images&&((id!=25u&&id!=8u)||(f(3)==1.f&&f(4)==0.f))&&(word(bytes,first+2u)==0u||(id==normal_ts&&word(bytes,first+2u)==1u))&&(id!=normal_ts||(between(f(3),0.0f,1.0f)&&f(4)==0.0f))&&between(f(1),1.0f,10000.0f)&&between(f(10),1.0f,10000.0f)&&between(f(4),0.0f,1.0f)&&between(f(3)+f(4),-1e-7f,1.0000001f)&&std::isfinite(c)&&std::isfinite(s)&&std::abs(c*c+s*s-1.0f)<=1e-5f&&between(f(7),-1.0f,1.0f)&&between(f(8),-1.0f,1.0f)&&word(bytes,first+9u)<=2u;
}
/// Caller supplies counts from the already admitted immutable packet, not from
/// untrusted bytes. Validate complete table before computing any owner offset.
inline bool validate(const std::uint8_t* bytes,std::size_t length,std::uint32_t expected_images,std::uint32_t expected_programs){
 if(!bytes||length<32u||length>max_bytes||word(bytes,0)!=abi||word(bytes,1)!=count)return false;
 const std::uint32_t owners=word(bytes,2),rows=word(bytes,3),uniforms=word(bytes,4),fixed=word(bytes,5),programs=word(bytes,6),images=word(bytes,7);
 if(owners==0u||owners>20000u||rows>owners||fixed>768u||programs>64u||images>112u||images!=expected_images||programs!=expected_programs)return false;
 const std::uint64_t total=32ull+4ull*owners+16ull*count*rows+16ull*uniforms+44ull*fixed;
 if(total!=length)return false;
 const std::size_t record_start=8u+owners,uniform_start=record_start+4u*std::size_t(rows)*count,fixed_start=uniform_start+4u*std::size_t(uniforms);
 std::vector<std::uint8_t> used_rows(rows),used_uniforms(uniforms),used_fixed(fixed);
 for(std::size_t i=0;i<owners;++i){const auto row=word(bytes,8u+i);if(row==none)continue;if(row>=rows)return false;used_rows[row]=1u;}
 for(std::size_t r=0;r<rows;++r){if(!used_rows[r])return false;
  for(std::uint32_t id=0;id<count;++id){const std::size_t first=record_start+4u*(r*count+id);const auto kind=word(bytes,first+1u),tag=word(bytes,first+2u),index=word(bytes,first+3u);
   if(word(bytes,first)!=id||kind!=kinds[id])return false;
   switch(tag){
   case 1u: if(index>=uniforms||!valid_uniform(bytes,uniform_start+4u*std::size_t(index),id,kind))return false;used_uniforms[index]=1u;break;
   case 2u: if(index>=fixed||!spatial(id)||!valid_fixed(bytes,fixed_start+11u*std::size_t(index),images,id))return false;used_fixed[index]=1u;break;
   case 3u: if(index>=programs||!program_kind(id))return false;break;
   case 4u: if(context(id)==none||context(id)!=index)return false;break;
   default:return false;
   }
  }
 }
 for(auto u:used_uniforms){if(!u)return false;}
 for(auto u:used_fixed){if(!u)return false;}
 return true;
}

// Target selection operates on canonical records, not V8 slot positions. Only
// the existing reduced-view exclusions are legal; new policies need their own
// explicit neutral-value contract. All other semantic IDs survive unchanged.
constexpr std::uint64_t reduced_exclusions=(1ull<<21u)|(1ull<<22u)|(1ull<<23u)|(1ull<<24u)|(1ull<<25u)|(1ull<<26u)|(1ull<<legacy_emission_color);
struct ResourceUse {std::array<bool,112> images{};std::array<bool,64> programs{};};
inline bool excluded(std::uint64_t mask,std::uint32_t id){return (mask&(1ull<<id))!=0;}
inline ResourceUse select_resources(const std::vector<std::uint8_t>& full,std::uint64_t mask){
 const auto* src=full.data();if(full.size()<32u||(mask&~reduced_exclusions)||((mask&((1ull<<22u)|(1ull<<23u)|(1ull<<24u)|(1ull<<25u)|(1ull<<26u)))&&!(mask&(1ull<<21u)))||!validate(src,full.size(),word(src,7),word(src,6)))throw std::runtime_error("RW_TX_INDEXED_SELECTION_INVALID");
 const auto owners=word(src,2),rows=word(src,3),uniforms=word(src,4);
 const size_t records_start=8u+owners,fixed_start=records_start+4u*size_t(rows)*count+4u*uniforms;
 ResourceUse use{};
 for(uint32_t row=0;row<rows;++row)for(uint32_t id=0;id<count;++id){
  if(excluded(mask,id))continue;
  const size_t first=records_start+4u*(size_t(row)*count+id);
  const auto tag=word(src,first+2u),index=word(src,first+3u);
  if(tag==2u)use.images[word(src,fixed_start+11u*size_t(index))]=true;
  else if(tag==3u)use.programs[index]=true;
 }
 return use;
}
// Rewrite resource addresses directly from the immutable indexed table. Neither
// resource selection nor descriptor remap needs the legacy six-slot carrier.
// Mapping arrays contain old -> new packet-local indices, NONE for retired
// resources. Rebuild and revalidate the resulting complete wire table.
inline std::vector<uint8_t> project_resources(const std::vector<uint8_t>& full,std::uint64_t mask,
 const std::array<uint32_t,112>& image_remap,uint32_t image_count,const std::array<uint32_t,64>& program_remap,uint32_t program_count){
 const auto use=select_resources(full,mask);
 const auto* src=full.data();const uint32_t owners=word(src,2),source_rows=word(src,3);
 if(image_count>image_remap.size()||program_count>program_remap.size())throw std::runtime_error("RW_TX_INDEXED_RESOURCE_REMAP");
 for(size_t i=0;i<use.images.size();++i)if(use.images[i]&&image_remap[i]>=image_count)throw std::runtime_error("RW_TX_INDEXED_IMAGE_REMAP");
 for(size_t i=0;i<use.programs.size();++i)if(use.programs[i]&&program_remap[i]>=program_count)throw std::runtime_error("RW_TX_INDEXED_PROGRAM_REMAP");
 const size_t records_start=8u+owners,uniform_start=records_start+4u*size_t(source_rows)*count,fixed_start=uniform_start+4u*word(src,4);
 using Vec4=std::array<uint32_t,4>;using Vec11=std::array<uint32_t,11>;
 std::vector<uint32_t> owner_rows,source_to_reduced(source_rows,none);std::vector<std::vector<uint32_t>> rows;
 std::vector<Vec4> uniforms;std::vector<Vec11> fixed;
 std::map<Vec4,uint32_t> uniform_ids;std::map<Vec11,uint32_t> fixed_ids;std::map<std::vector<uint32_t>,uint32_t> row_ids;
 const auto uniform=[&](const Vec4& v){const auto [it,inserted]=uniform_ids.emplace(v,uint32_t(uniforms.size()));if(inserted)uniforms.push_back(v);return it->second;};
 const auto mapping=[&](const Vec11& v){const auto [it,inserted]=fixed_ids.emplace(v,uint32_t(fixed.size()));if(inserted)fixed.push_back(v);return it->second;};
 for(uint32_t owner=0;owner<owners;++owner){const uint32_t source_row=word(src,8u+owner);if(source_row==none){owner_rows.push_back(none);continue;}
  if(source_to_reduced[source_row]!=none){owner_rows.push_back(source_to_reduced[source_row]);continue;}
  std::vector<uint32_t> row;row.reserve(count*4u);
  for(uint32_t id=0;id<count;++id){const size_t first=records_start+4u*(size_t(source_row)*count+id);
   uint32_t tag=word(src,first+2u),index=word(src,first+3u);
   if(excluded(mask,id)){tag=1u;index=uniform(id==25u?Vec4{0x3f800000u,0u,0u,0u}:Vec4{});}
   else if(tag==1u){Vec4 value{};for(size_t k=0;k<value.size();++k)value[k]=word(src,uniform_start+4u*size_t(index)+k);index=uniform(value);}
   else if(tag==2u){Vec11 value{};for(size_t k=0;k<value.size();++k)value[k]=word(src,fixed_start+11u*size_t(index)+k);value[0]=image_remap[value[0]];index=mapping(value);}
   else if(tag==3u)index=program_remap[index];
   row.insert(row.end(),{id,kinds[id],tag,index});
  }
  const auto [it,inserted]=row_ids.emplace(row,uint32_t(rows.size()));if(inserted)rows.push_back(std::move(row));source_to_reduced[source_row]=it->second;owner_rows.push_back(it->second);
 }
 std::vector<uint8_t> out;const auto put=[&](uint32_t v){for(uint32_t b=0;b<4u;++b)out.push_back(uint8_t(v>>(8u*b)));};
 for(uint32_t v:{abi,count,owners,uint32_t(rows.size()),uint32_t(uniforms.size()),uint32_t(fixed.size()),program_count,image_count})put(v);
 for(auto v:owner_rows)put(v);
 for(const auto& row:rows)for(auto v:row)put(v);
 for(const auto& value:uniforms)for(auto v:value)put(v);
 for(const auto& m:fixed)for(auto v:m)put(v);
 if(!validate(out.data(),out.size(),image_count,program_count))throw std::runtime_error("RW_TX_INDEXED_REDUCED_PROJECTION");
 return out;
}
} // namespace rw_property_index
