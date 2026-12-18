#pragma once
// Private RT t1 layout: ordinary geometry headers remain indexed by InstanceID.
// A negative roughCoat.w is reserved exclusively for a regional header; ordinary
// surfaces use 0/1 for inherited/explicit emission. Appended spans and owners
// never enter geometry/motion/BLAS indexing. No public material ABI change.
#include "../../runtime/dcomp/rw_owned_regional_material.h"
#include <vector>
#include <cstring>
namespace rw_rt_regional_surfaces {
struct alignas(16) Surface {
 float baseMetallic[4]{};
 float roughCoat[4]{};
 uint32_t normalStart=0,padding[3]{};
};
static_assert(sizeof(Surface)==48);
inline Surface material(const RwRasterBeautyMaterialV1& m,const RwRasterEmissionColorV1& color){
 Surface out{};for(unsigned c=0;c<3;++c)out.baseMetallic[c]=m.base_color_linear[c];
 out.baseMetallic[3]=m.metallic;out.roughCoat[0]=m.roughness;out.roughCoat[1]=m.clearcoat;out.roughCoat[2]=m.reserved;
 rw_final_material::pack_color(out,color);return out;
}
inline bool surface_extras(const rw_optical_scene::Profile& p){return p.mixed&&(p.diffuseRoughness>0||p.specularWeight!=1||p.specularColor[0]!=1||p.specularColor[1]!=1||p.specularColor[2]!=1||p.coatWeight>0);}
inline void append(std::vector<Surface>& surfaces,const RwRasterRegionalV2& source,const RwRasterDrawRequestV1& draw,const rw_compiled_material::Request* indexed=nullptr,size_t admitted_attribute_count=0u){
 rw_owned_regional_material::validate(source,draw,admitted_attribute_count);
 const auto& r=source.base;
 if(surfaces.size()!=r.instance_count)throw std::runtime_error("MG_RT_HEADER_COUNT");
 const auto* optical=rw_raster_regional_optics(&source);
 const uint32_t span_base=r.instance_count,optical_base=span_base+r.span_count,advanced_base=optical_base+(optical?r.owner_count:0u);
 // Optional advanced sidecar rows; zero-effect/old profiles retain their exact prior layout.
 std::vector<rw_optical_scene::Profile> profiles;uint32_t advanced_count=0;
 if(optical){profiles.reserve(r.owner_count);for(uint32_t i=0;i<r.owner_count;++i){profiles.push_back(rw_optical_scene::decode(rw_optical_scene::indexed_row(optical[i],indexed,i)));if(profiles.back().advanced)++advanced_count;if(profiles.back().mixed)advanced_count+=3u;if(surface_extras(profiles.back()))++advanced_count;}}
 const uint32_t owner_base=advanced_base+advanced_count;uint32_t next_advanced=advanced_base;
 surfaces.resize(size_t(owner_base)+r.owner_count);
 for(uint32_t i=0;i<r.instance_count;++i){
  auto& h=surfaces[i];const auto& row=r.instances[i];
  // Retain original normalStart, but clear all legacy material/cylinder data.
  const uint32_t normal=h.normalStart;h={};h.normalStart=normal;h.roughCoat[3]=-1.f;
  h.baseMetallic[0]=float(surfaces.size());h.baseMetallic[1]=float(r.owner_count);
  h.padding[0]=span_base+row.first_span;h.padding[1]=row.span_count;h.padding[2]=row.primitive_count;
 }
 for(uint32_t i=0;i<r.span_count;++i){auto& dst=surfaces[span_base+i];const auto& span=r.spans[i];
  dst.normalStart=owner_base+span.owner_index;dst.padding[0]=span.first_triangle;dst.padding[1]=span.triangle_count;dst.padding[2]=span.owner_index;
 }
 for(uint32_t i=0;i<r.owner_count;++i){auto& dst=surfaces[owner_base+i];dst=material(r.owners[i],source.emission_colors[i]);
  if(optical){const auto& p=profiles[i];if(p.kind!=rw_optical_scene::Ordinary){
    const uint32_t row=optical_base+i;dst.normalStart=row;auto& o=surfaces[row];
    for(int c=0;c<3;++c)o.baseMetallic[c]=(p.advanced&4u)?p.sigmaA[c]:p.color[c];
    o.baseMetallic[3]=p.ior;
    o.roughCoat[0]=p.roughness;o.roughCoat[1]=p.opacity;o.roughCoat[2]=p.depth;o.roughCoat[3]=p.thin?1.f:0.f;o.normalStart=p.kind;o.padding[2]=p.reflectiveOnly?1u:0u;
    if(p.mixed){
     // Private rows: mixture metadata, SSS optical row, SSS advanced row.
     // The original optical row remains the transmission medium and boundary ID.
     o.padding[1]=next_advanced;auto& m=surfaces[next_advanced++];
     for(int c=0;c<3;++c)m.baseMetallic[c]=p.diffuseColor[c];
     m.baseMetallic[3]=p.metalness;m.roughCoat[0]=p.transmission;m.roughCoat[1]=p.subsurface;m.padding[0]=next_advanced;
     auto& s=surfaces[next_advanced++];s=o;s.padding[1]=0;s.padding[0]=next_advanced;
     for(int c=0;c<3;++c){s.baseMetallic[c]=p.sssA[c];}s.roughCoat[2]=1.f;
     auto& a=surfaces[next_advanced++];a.normalStart=4u|(p.advanced&3u);a.roughCoat[2]=p.sssG;a.baseMetallic[3]=p.filmWeight;a.roughCoat[0]=p.filmThickness;a.roughCoat[1]=p.filmIor;
     for(int c=0;c<3;++c){a.baseMetallic[c]=p.spectralIor[c];std::memcpy(&a.padding[c],&p.sssS[c],sizeof(float));}
     if(surface_extras(p)){m.padding[1]=next_advanced;auto& extras=surfaces[next_advanced++];for(int c=0;c<3;++c)extras.baseMetallic[c]=p.specularColor[c];extras.baseMetallic[3]=p.specularWeight;extras.roughCoat[0]=p.diffuseRoughness;extras.roughCoat[1]=p.coatWeight;extras.roughCoat[2]=p.coatIor;extras.roughCoat[3]=p.baseWeight;}
    }
    if(p.advanced){o.padding[0]=next_advanced;auto& a=surfaces[next_advanced++];a.normalStart=p.advanced;
     for(int c=0;c<3;++c){a.baseMetallic[c]=p.spectralIor[c];std::memcpy(&a.padding[c],&p.sigmaS[c],sizeof(float));}
     a.baseMetallic[3]=p.filmWeight;a.roughCoat[0]=p.filmThickness;a.roughCoat[1]=p.filmIor;a.roughCoat[2]=p.anisotropy;
    }
  }}
 }
}
struct Hit {uint32_t corner,material_row,owner;};
// CPU oracle mirrors the GPU integer search, not an alternative renderer.
inline Hit resolve(const std::vector<Surface>& rows,uint32_t instance,uint32_t geometry,uint32_t primitive){
 if(instance>=rows.size())throw std::runtime_error("MG_RT_INSTANCE_BOUNDS");
 const auto& h=rows[instance];
 if(h.roughCoat[3]!=-1.f)return {h.normalStart+primitive*3u,instance,instance};
 const uint32_t owner_count=uint32_t(h.baseMetallic[1]);
 if(h.baseMetallic[0]!=float(rows.size())||!owner_count||owner_count>rows.size()||geometry||primitive>=h.padding[2]||!h.padding[1]||h.padding[0]>=rows.size()-owner_count||h.padding[1]>rows.size()-owner_count-h.padding[0])throw std::runtime_error("MG_RT_PRIMITIVE_BOUNDS");
 uint32_t lo=h.padding[0],hi=lo+h.padding[1];
 while(lo<hi){const uint32_t mid=lo+(hi-lo)/2u;if(rows[mid].padding[0]<=primitive)lo=mid+1;else hi=mid;}
 if(lo==h.padding[0])throw std::runtime_error("MG_RT_SPAN_COVERAGE");
 const auto& s=rows[lo-1];if(primitive-s.padding[0]>=s.padding[1]||s.padding[2]>=owner_count||s.normalStart!=rows.size()-owner_count+s.padding[2])throw std::runtime_error("MG_RT_SPAN_COVERAGE");
 return {h.normalStart+primitive*3u,s.normalStart,s.padding[2]};
}
}
