#pragma once
#include <vector>
#include <cstdint>
#include <cstddef>
#include <stdexcept>
namespace rw_rt_init {
using Bytes=std::vector<uint8_t>;
struct Assets {
    Bytes trace,finalShort,finalLong,compose,adapter,edgeAa,coverageAa,historyConfidence,temporalAa,hdrAa,viewerBeauty,aa33Compose,rrGuides;
    bool temporal=false;
    bool rr_bytecode_ready() const noexcept {return temporal&&rrGuides.size()>=128u&&rrGuides[0]=='D'&&rrGuides[1]=='X'&&rrGuides[2]=='B'&&rrGuides[3]=='C';}
};
// Optional reader decides absence/corruption policy. Never creates GPU resources.
template<class Required,class Optional,class OptionalRr>
Assets load(bool temporal,Required required,Optional optional,OptionalRr optional_rr){
    Assets a{};a.temporal=temporal;
    a.trace=required(L"rw_raster_rt3c2b_pathtrace.dxil");
    a.compose=required(L"rw_raster_rt3c2b_compose.dxil");
    if(a.trace.empty()||a.compose.empty())throw std::runtime_error("RW_RT_REQUIRED_DXIL_MISSING");
    a.adapter=optional(L"rw_raster_rt3c2b_vendor_pack.dxil");
    a.viewerBeauty=optional(L"rw_raster_viewer_hdr_beauty.dxil");
    if(temporal){
        a.finalShort=required(L"rw_raster_final_short.dxil");
        if(a.finalShort.size()<128u||a.finalShort[0]!='D'||a.finalShort[1]!='X'||a.finalShort[2]!='B'||a.finalShort[3]!='C'||a.finalShort==a.trace)
            throw std::runtime_error("FINAL_SHORT_PATH_DXIL_INVALID");
        a.finalLong=required(L"rw_raster_final_long.dxil");
        if(a.finalLong.size()<128u||a.finalLong[0]!='D'||a.finalLong[1]!='X'||a.finalLong[2]!='B'||a.finalLong[3]!='C'||a.finalLong==a.trace||a.finalLong==a.finalShort)
            throw std::runtime_error("FINAL_LONG_PATH_DXIL_INVALID");
        a.edgeAa=optional(L"rw_raster_rt_interactive_edge_aa.dxil");
        a.coverageAa=optional(L"rw_raster_rt_interactive_coverage_aa.dxil");
        a.historyConfidence=optional(L"rw_raster_rt_motion0f4b2_history_confidence.dxil");
        a.temporalAa=optional(L"rw_raster_rt_temporal_aa0e1.dxil");
        a.hdrAa=optional(L"rw_raster_rt_aa0e2_hdr_export.dxil");
        a.aa33Compose=optional(L"rw_raster_rt_aa33_coverage_compose.dxil");
        a.rrGuides=optional_rr(L"rw_raster_rr1b_guide_pack.dxil");
        if(!a.rr_bytecode_ready())a.rrGuides.clear();
    }
    return a;
}
inline const uint8_t* ptr(const Bytes& v) noexcept {return v.empty()?nullptr:v.data();}
// One binding of the legacy integrator signature. Used by the real native session
// and the portable argument-contract regression fixture, not a test-only path.
template<class Integrator,class Device,class Queue>
void initialize(Integrator& integrator,Device device,Queue queue,const wchar_t* bridge,const Assets& a){
    if(a.temporal){integrator.configure_final_short_dxil(a.finalShort);integrator.configure_final_long_dxil(a.finalLong);}
    integrator.initialize(device,ptr(a.trace),a.trace.size(),7u,true,true,true,
        true,queue,ptr(a.compose),a.compose.size(),bridge,a.temporal,
        ptr(a.adapter),a.adapter.size(),ptr(a.edgeAa),a.edgeAa.size(),
        ptr(a.coverageAa),a.coverageAa.size(),ptr(a.historyConfidence),a.historyConfidence.size(),
        ptr(a.temporalAa),a.temporalAa.size(),ptr(a.hdrAa),a.hdrAa.size(),
        ptr(a.viewerBeauty),a.viewerBeauty.size(),ptr(a.aa33Compose),a.aa33Compose.size(),
        ptr(a.rrGuides),a.rrGuides.size());
}
}
