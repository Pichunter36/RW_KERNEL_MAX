#pragma once
#include "../../backends/d3d12_raster/material_execution/rw_material_execution_poc.h"
#include <algorithm>
#include <stdexcept>
namespace rw_material_execution {
using namespace rw_material_execution_poc;
inline constexpr uint32_t descriptor_count=1u+max_images;
struct Slots {uint32_t programs[6];};
struct Request {uint32_t record_count,program_count,source_count,owner_count;const Instruction* records;const Span* spans;const Slots* slots;const uint32_t* sources;};
static_assert(sizeof(Slots)==24&&sizeof(Request)==48&&offsetof(Request,records)==16);
inline Slots disabled() noexcept {return {{none,none,none,none,none,none}};}
inline bool has_owner(const Request* e,uint32_t owner) noexcept {
    if(!e||owner>=e->owner_count)return false;
    for(auto p:e->slots[owner].programs)if(p!=none)return true;
    return false;
}
inline uint32_t sample_kind(uint32_t semantic,uint32_t encoding,uint32_t format) noexcept {
    if(encoding==2u&&(format==4u||format==14u)&&(semantic==1u||semantic==2u||semantic==3u))return color;
    if(encoding==3u&&(format==1u||format==11u)){
        if(semantic==7u)return mask;
        if(semantic==4u||semantic==5u||semantic==6u||semantic==13u||semantic==15u)return scalar;
    }
    return 0u;
}
inline bool bank_envelope(const Request& e) noexcept {
    return e.records&&e.spans&&e.sources&&e.record_count&&e.record_count<=max_records*max_programs&&
        e.program_count&&e.program_count<=max_programs&&e.source_count&&e.source_count<=max_images;
}
inline bool context_bank_envelope(const Request& e) noexcept {
    return e.records&&e.spans&&(e.source_count==0u||e.sources)&&e.record_count&&e.record_count<=max_records*max_programs&&e.program_count&&e.program_count<=max_programs&&e.source_count<=max_images;
}
struct RootReference {uint32_t program,kind;};
// One VM bank validator for canonical semantic records and legacy slots.
inline bool structure_bank_impl(const Request& e,const std::vector<RootReference>& roots,bool context){
    const bool envelope_ok=context?context_bank_envelope(e):bank_envelope(e);
    if(!envelope_ok||roots.empty()||roots.size()>max_owners)return false;
    std::vector<uint32_t> refs;refs.reserve(roots.size());
    for(const auto& root:roots){if(root.program>=e.program_count||(root.kind!=scalar&&root.kind!=color&&root.kind!=coat_ior&&root.kind!=specular_ior))return false;refs.push_back(root.program);}
    const std::vector<Instruction> records(e.records,e.records+e.record_count);
    const std::vector<Span> spans(e.spans,e.spans+e.program_count);
    if(!valid(records,spans,refs,e.source_count,context))return false;
    for(uint32_t i=0;i<e.program_count;++i){
        const auto s=e.spans[i];std::array<bool,max_records> required{};required[s.count-1u]=true;bool sampled=false;
        for(uint32_t k=s.count;k>0u;--k){const auto j=k-1u;if(!required[j])return false;const auto& r=e.records[s.first+j];
            sampled=sampled||r.meta[0]==sample||(context&&r.meta[0]==13u);for(uint32_t a=2u;a<5u;++a)if(r.meta[a]!=none)required[r.meta[a]]=true;}
        if(!sampled)return false;
    }
    for(const auto& root:roots){const auto s=e.spans[root.program];if(e.records[s.first+s.count-1u].meta[1]!=root.kind)return false;}
    for(uint32_t i=0;i<e.source_count;++i)for(uint32_t j=0;j<i;++j)if(e.sources[i]==e.sources[j])return false;
    return true;
}
inline bool structure_bank(const Request& e,const std::vector<RootReference>& roots){return structure_bank_impl(e,roots,false);}
// Staging-only admission: callers must also prove the exact GAS bank / MAS
// owner / selector correspondence. Never use as ordinary packet admission.
inline bool structure_context_bank(const Request& e,const std::vector<RootReference>& roots){return structure_bank_impl(e,roots,true);}
inline bool envelope(const Request& e,uint32_t owners) noexcept {
    return bank_envelope(e)&&e.slots&&e.owner_count==owners&&owners&&owners<=max_owners;
}
inline bool structure(const Request& e,uint32_t owners) {
    if(!envelope(e,owners))return false;
    std::vector<RootReference> refs;refs.reserve(owners);
    for(uint32_t i=0;i<owners;++i)for(uint32_t j=0;j<6;++j){
        const auto p=e.slots[i].programs[j];if(p==none)continue;
        if(j==4u||refs.size()==max_owners)return false;
        refs.push_back({p,j==0u||j==5u?color:scalar});
    }
    return structure_bank(e,refs);
}
struct Owned {
    std::vector<Instruction> records;std::vector<Span> spans;std::vector<Slots> slots;std::vector<uint32_t> sources;
    Owned()=default;
    explicit Owned(const Request& e):records(e.records,e.records+e.record_count),spans(e.spans,e.spans+e.program_count),slots(e.slots,e.slots+e.owner_count),sources(e.sources,e.sources+e.source_count){}
    Request view()const noexcept {return {uint32_t(records.size()),uint32_t(spans.size()),uint32_t(sources.size()),uint32_t(slots.size()),records.data(),spans.data(),slots.data(),sources.data()};}
    bool empty()const noexcept{return spans.empty();}
    // Select the program bank by exact program IDs. The caller collects
    // canonical resource use and adds only unbound legacy owner references.
    // Legacy slots are an output adapter, not the selection authority.
    Owned project_selected(const std::array<bool,max_programs>& used,std::vector<Slots> target_slots,
                           std::array<uint32_t,max_programs>& programs)const {
        Owned out;out.slots=std::move(target_slots);programs.fill(none);
        std::array<bool,max_images> source_used{};
        for(size_t p=0;p<used.size();++p){if(!used[p])continue;if(p>=spans.size())throw std::runtime_error("RW_TX_INDEXED_PROGRAM_REMAP");
            const auto s=spans[p];programs[p]=uint32_t(out.spans.size());out.spans.push_back({uint32_t(out.records.size()),s.count});
            for(uint32_t j=0;j<s.count;++j){const auto r=records[s.first+j];out.records.push_back(r);if(r.meta[0]==sample)source_used[r.meta[5]]=true;}}
        for(auto& row:out.slots)for(auto& p:row.programs)if(p!=none){if(p>=programs.size()||programs[p]==none)throw std::runtime_error("RW_TX_DYNAMIC_SLOT_PROJECTION");p=programs[p];}
        if(out.empty())return {};
        std::array<uint32_t,max_images> remap{};remap.fill(none);
        for(size_t i=0;i<sources.size();++i)if(source_used[i]){remap[i]=uint32_t(out.sources.size());out.sources.push_back(sources[i]);}
        for(auto& r:out.records)if(r.meta[0]==sample)r.meta[5]=remap[r.meta[5]];
        return out;
    }
};
// One raw immutable GPU allocation for all execution metadata. Source indices
// are resolved by the same scene image residency; shaders only see local SRVs.
// Header: legacy owner rows, programs, records, sources. Then optional Slots[], Span[], Instruction[].
// The canonical table supplies the exact program index: do not upload duplicate slots.
inline std::vector<uint32_t> gpu_words(const Request* e,bool canonical_only=false){
    if(!e)return {0u,0u,0u,0u};
    const uint32_t legacy_owners=canonical_only?0u:e->owner_count;
    std::vector<uint32_t> out(4u+size_t(legacy_owners)*6u+size_t(e->program_count)*2u+size_t(e->record_count)*16u);
    out[0]=legacy_owners;out[1]=e->program_count;out[2]=e->record_count;out[3]=e->source_count;
    auto* dst=out.data()+4u;if(legacy_owners){std::memcpy(dst,e->slots,size_t(legacy_owners)*sizeof(Slots));dst+=size_t(legacy_owners)*6u;}
    std::memcpy(dst,e->spans,size_t(e->program_count)*sizeof(Span));dst+=size_t(e->program_count)*2u;
    std::memcpy(dst,e->records,size_t(e->record_count)*sizeof(Instruction));return out;
}
}
