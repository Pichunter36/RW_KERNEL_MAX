#pragma once
// S111 private immutable DComp regional owner carrier. Bounds and exact
// mesh/instance order are rechecked before publication; no GAS or unsupported RT fallback.
#include "../../backends/d3d12_raster/rw_raster_backend_abi.h"
#include "rw_final_material_policy.h"
#include "rw_rt5_progressive_route.h"
#include "rw_optical_scene_policy.h"
#include <vector>
#include <memory>
#include <stdexcept>
namespace rw_owned_regional_material {
// Nonzero attribute extent is supplied only by the already admitted private GAS snapshot.
// Public ordinary V2/V3 callers retain the default zero-attribute fence.
inline void validate(const RwRasterRegionalV2& source,const RwRasterDrawRequestV1& draw,size_t admitted_attribute_count=0u){
 const auto& r=source.base;
 if(!rw_raster_regional_v2(&r)||r.reserved||(draw.mode!=RW_RASTER_MODE_BEAUTY&&!rw_rt5::progressive(draw.mode))||r.instance_count!=draw.instance_count||!r.instance_count||!r.owner_count||r.owner_count>20000u||!r.owners||!source.emission_colors||!draw.meshes||!draw.instances||draw.mesh_count>4096u)throw std::runtime_error("MG_MANAGED_REGIONAL_HEADER");
 std::vector<uint32_t> triangles(draw.mesh_count);
 for(uint32_t m=0;m<draw.mesh_count;++m){if(!draw.meshes[m].index_count||draw.meshes[m].index_count%3u)throw std::runtime_error("MG_MANAGED_REGIONAL_MESH");triangles[m]=draw.meshes[m].index_count/3u;}
 rw_regional_material_plan::validate(r.instances,r.instance_count,r.spans,r.span_count,triangles.data(),triangles.size(),r.owner_count,admitted_attribute_count);
 for(uint32_t i=0;i<r.instance_count;++i)if(r.instances[i].mesh_index!=draw.instances[i].mesh_index)throw std::runtime_error("MG_REGIONAL_RASTER_INSTANCE_MISMATCH");
 for(uint32_t i=0;i<r.owner_count;++i){const auto& m=r.owners[i];
  const auto unit=[](float v){return std::isfinite(v)&&v>=0.f&&v<=1.f;};
  for(float v:m.base_color_linear)if(!unit(v))throw std::runtime_error("MG_REGIONAL_RASTER_OWNER_INVALID");
  if(!unit(m.metallic)||!unit(m.roughness)||m.roughness<.04f||!unit(m.clearcoat)||m.opacity!=1.f||!rw_final_material::valid(m.reserved,true)||!rw_final_material::valid_color(source.emission_colors[i]))throw std::runtime_error("MG_REGIONAL_RASTER_OWNER_INVALID");
 }
 rw_optical_scene::validate(source,draw);
}
class Snapshot {
 std::vector<rw_regional_material_plan::InstanceRow> rows_;
 std::vector<rw_regional_material_plan::Span> spans_;
 std::vector<RwRasterBeautyMaterialV1> owners_;
 std::vector<RwRasterEmissionColorV1> colors_;
 std::vector<RwPbrUniformRowV1> optics_;
public:
 static std::shared_ptr<const Snapshot> capture(const RwRasterRegionalV2& src,const RwRasterDrawRequestV1& draw,size_t admitted_attribute_count=0u){
  validate(src,draw,admitted_attribute_count);auto out=std::make_shared<Snapshot>();const auto& r=src.base;
  out->rows_.assign(r.instances,r.instances+r.instance_count);out->spans_.assign(r.spans,r.spans+r.span_count);
  out->owners_.assign(r.owners,r.owners+r.owner_count);out->colors_.assign(src.emission_colors,src.emission_colors+r.owner_count);if(const auto* rows=rw_raster_regional_optics(&src))out->optics_.assign(rows,rows+r.owner_count);return out;
 }
private:
 RwRasterRegionalV2 base_view()const noexcept{return {{sizeof(RwRasterRegionalV2),RW_RASTER_REGIONAL_ABI_V2,uint32_t(rows_.size()),uint32_t(spans_.size()),uint32_t(owners_.size()),0u,rows_.data(),spans_.data(),owners_.data()},colors_.data()};}
public:
 RwRasterRegionalV2 view()const {if(optical())throw std::runtime_error("RW_PBR_SCENE_V3_REQUIRED");return base_view();}
 bool optical()const noexcept{return !optics_.empty();}
 RwRasterRegionalV3 optical_view()const noexcept{auto v=base_view();if(optical()){v.base.size=sizeof(RwRasterRegionalV3);v.base.abi_version=RW_RASTER_REGIONAL_ABI_V3;}return {v,optics_.empty()?nullptr:optics_.data()};}
};
inline bool effects_supported(uint32_t mode,uint32_t flags,uint32_t reflections)noexcept{return (mode==RW_RASTER_MODE_BEAUTY||rw_rt5::progressive(mode))&&!reflections&&!(flags&(RW_RASTER_EFFECT_NVIDIA_DLAA|RW_RASTER_EFFECT_NVIDIA_DLSS_SR));}
inline bool rt_supported(uint32_t profile,uint32_t view,uint32_t scale)noexcept{return profile==0u&&view==107u&&scale==100u;}
}
