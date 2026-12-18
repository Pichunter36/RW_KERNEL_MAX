#pragma once
#include "rw_artifact_ffi_v1.h"
#include "rw_material_execution_packet.h"
#include "../../backends/shared/rw_property_index_table.h"
#include "../../backends/d3d12_raster/rw_material_repeat_axes_v8.h"
// TA.2c separate candidate transport; no V8 reinterpretation of image data.
namespace rw_compiled_material {
inline constexpr uint32_t version=0x00030004u;
struct Image {rw_artifact_ffi::Request artifact;uint32_t semantic,reserved;};
struct Request {uint32_t size,abi,image_count,instance_count;const Image* images;const RwRasterMaterialInstanceV8* maps;uint64_t max_total_tight,max_total_copy;const rw_material_execution::Request* execution=nullptr;const uint8_t* indexed=nullptr;uint64_t indexed_size=0;};
static_assert(sizeof(Image)==104&&sizeof(Request)==72&&offsetof(Request,max_total_tight)==32&&offsetof(Request,indexed)==56&&offsetof(Request,indexed_size)==64);
inline bool compatible(uint32_t slot,const Image& i){
    constexpr uint32_t semantics[]={1,5,4,15,9,3};
    const auto& h=*i.artifact.header;
    if(slot>=6||i.semantic!=semantics[slot])return false;
    if(slot==0||slot==5)return h.encoding==2&&(h.format==4||h.format==14);
    if(slot==4)return (h.encoding==6&&h.format==3)||(h.encoding==7&&h.format==12);
    return h.encoding==3&&(h.format==1||h.format==11);
}
inline bool has_maps(const RwRasterMaterialInstanceV8& m){
 for(const auto& s:m.slots){if(s.v7.image_index!=UINT32_MAX)return true;}
 return false;
}
inline bool has_maps(const Request& r,uint32_t owner){return has_maps(r.maps[owner])||rw_material_execution::has_owner(r.execution,owner);}
inline bool valid_map(const RwRasterMaterialMapV8& m,uint32_t slot){
    const auto& p=m.v7;
    if(p.image_index==UINT32_MAX)return p.repeat_mm==0.f&&p.channel==0&&p.factor==1.f&&p.bias==0.f&&p.cos_rotation==1.f&&p.sin_rotation==0.f&&p.offset_u==0.f&&p.offset_v==0.f&&p.address_mode==0&&m.repeat_v_mm==0.f;
    return (p.channel==0||(slot==4&&p.channel==1))&&p.repeat_mm>=1.f&&p.repeat_mm<=10000.f&&rw_material_repeat_axes::valid_axes(m)&&
        p.bias>=0.f&&p.bias<=1.f&&p.factor+p.bias>=-1e-7f&&p.factor+p.bias<=1.0000001f&&
        (slot!=4||(p.factor>=0.f&&p.factor<=1.f&&p.bias==0.f))&&
        std::isfinite(p.cos_rotation)&&std::isfinite(p.sin_rotation)&&std::abs(p.cos_rotation*p.cos_rotation+p.sin_rotation*p.sin_rotation-1.f)<=1.e-5f&&
        p.offset_u>=-1.f&&p.offset_u<=1.f&&p.offset_v>=-1.f&&p.offset_v<=1.f&&p.address_mode<=2u;
}
// Type/semantic admission of an indexed Fixed or Dynamic reference. Also
// usable for a target-neutral bank with no V8 slots; target support is separate.
inline bool indexed_fixed_compatible(uint32_t id,uint32_t channel,const Image& i){
    const auto expected=rw_property_index::fixed_artifact_semantic(id);
    if(!expected||i.semantic!=expected||!i.artifact.header)return false;
    const auto& h=*i.artifact.header;
    if(id==25u||id==8u||(id==4u&&h.format==8u)){
        if(channel!=0u||h.encoding!=3u||h.format!=8u||!rw_artifact_ffi::admit(i.artifact))return false;
        for(uint64_t j=0;j<i.artifact.payload_len/4u;++j){const float v=rw_property_index::number(rw_property_index::word(i.artifact.payload,size_t(j)));if(!(v>=(id==4u?0.f:1.f)&&v<=(id==4u?1.f:3.f)))return false;}return true;
    }
    if(id==rw_property_index::normal_ts)return (channel==0u&&h.encoding==6u&&h.format==3u)||(channel==1u&&h.encoding==7u&&h.format==12u);
    if(channel!=0u)return false;
    if(rw_property_index::kinds[id]==2u||rw_property_index::kinds[id]==6u)return h.encoding==2u&&(h.format==4u||h.format==14u);
    return h.encoding==3u&&(h.format==1u||h.format==11u);
}
using ImageUse=std::array<bool,rw_material_resources::image_limit>;
inline bool collect_indexed_references(const Request& r,ImageUse& used,std::vector<rw_material_execution::RootReference>& roots,bool context=false){
    using namespace rw_property_index;
    if(!r.indexed_size)return r.indexed==nullptr;
    const auto* e=r.execution;const auto* bytes=r.indexed;const auto len=size_t(r.indexed_size);
    if(e&&!(context?rw_material_execution::context_bank_envelope(*e):rw_material_execution::bank_envelope(*e)))return false;
    if(r.indexed_size>max_bytes||!validate(bytes,len,r.image_count,e?e->program_count:0u)||word(bytes,2)!=r.instance_count||(r.image_count&&!r.images))return false;
    const size_t start=8u+r.instance_count,fixed=start+4u*size_t(word(bytes,3))*count+4u*size_t(word(bytes,4));
    std::vector<uint32_t> occurrences(word(bytes,3));std::array<ImageUse,3> verified_physical{};
    for(uint32_t owner=0;owner<r.instance_count;++owner){const auto row=word(bytes,8u+owner);if(row!=none)++occurrences[row];}

    // Iterate unique rows, not instances. Shared resources retain exact types.
    for(uint32_t row=0;row<word(bytes,3);++row)for(uint32_t id=0;id<count;++id){
        const size_t at=start+4u*(size_t(row)*count+id);const auto tag=word(bytes,at+2u),index=word(bytes,at+3u);
        if(tag==2u){const size_t m=fixed+11u*size_t(index);const auto image=word(bytes,m);
            const auto* h=r.images[image].artifact.header;
            const bool physical=h&&h->format==8u&&(id==4u||id==8u||id==25u);
            const unsigned role=id==4u?0u:id==8u?1u:2u;
            if(physical&&(word(bytes,m+2u)!=0u||number(word(bytes,m+3u))!=1.f||number(word(bytes,m+4u))!=0.f))return false;
            if(!(physical&&verified_physical[role][image])&&!indexed_fixed_compatible(id,word(bytes,m+2u),r.images[image]))return false;
            if(physical)verified_physical[role][image]=true;
            used[image]=true;}
        else if(tag==3u){if(!e||!e->spans||!e->records||index>=e->program_count)return false;const auto span=e->spans[index];
            const auto kind=program_kind(id);
            if(!span.count||span.first>=e->record_count||span.count>e->record_count-span.first||e->records[span.first+span.count-1u].meta[1]!=kind)return false;
            if(occurrences[row]>rw_material_execution::max_owners-roots.size())return false;
            roots.insert(roots.end(),occurrences[row],rw_material_execution::RootReference{index,kind});}
    }
    return true;
}
inline bool indexed_resource_references(const Request& r){ImageUse used{};std::vector<rw_material_execution::RootReference> roots;return collect_indexed_references(r,used,roots);}
// Single native compatibility projection. Canonical bank validation and
// ordinary target admission are independent of whether V8 arrays arrived
// from a legacy caller or must be constructed for a renderer consumer.
// PRECONDITION: validate() succeeded for this exact byte extent/counts.
// Absent is not an invalid or unsupported owner and never yields fallback
// data for a bound owner. The projection is a derived view, not authority.
inline constexpr uint32_t compatibility_semantics[]={1u,2u,6u,21u,rw_property_index::normal_ts,rw_property_index::legacy_emission_color};
inline uint32_t compatibility_slot(uint32_t semantic){
    for(uint32_t slot=0;slot<6u;++slot)if(compatibility_semantics[slot]==semantic)return slot;
    return 6u;
}
// Native consumer query on a fully admitted packet. Bound owners read their
// canonical record, never the derived V8 carrier. Only explicit absence may
// select the compatibility route; invalid lookup is not absence.
enum class PropertySource { uniform, fixed, dynamic, context };
inline PropertySource property_source(const Request& r,uint32_t owner,uint32_t semantic){
    using namespace rw_property_index;
    if(owner>=r.instance_count||semantic>=count)throw std::runtime_error("RW_TX_PROPERTY_SOURCE_INVALID");
    if(r.indexed_size){
        if(!r.indexed||r.indexed_size<32u||r.indexed_size>max_bytes||word(r.indexed,2)!=r.instance_count)throw std::runtime_error("RW_TX_PROPERTY_SOURCE_INVALID");
        Record record{};const auto state=lookup(r.indexed,size_t(r.indexed_size),owner,semantic,record);
        if(state==Lookup::invalid)throw std::runtime_error("RW_TX_PROPERTY_SOURCE_INVALID");
        if(state==Lookup::present){
            switch(record.tag){case 1u:return PropertySource::uniform;case 2u:return PropertySource::fixed;case 3u:return PropertySource::dynamic;case 4u:return PropertySource::context;}
            throw std::runtime_error("RW_TX_PROPERTY_SOURCE_INVALID");
        }
    }
    const auto slot=compatibility_slot(semantic);
    if(slot>=6u||!r.maps||(r.execution&&(!r.execution->slots||owner>=r.execution->owner_count)))throw std::runtime_error("RW_TX_PROPERTY_SOURCE_INVALID");
    if(r.maps[owner].slots[slot].v7.image_index!=none)return PropertySource::fixed;
    if(r.execution&&r.execution->slots[owner].programs[slot]!=none)return PropertySource::dynamic;
    return PropertySource::uniform;
}
inline bool property_fixed(const Request& r,uint32_t owner,uint32_t semantic){return property_source(r,owner,semantic)==PropertySource::fixed;}
inline bool property_spatial(const Request& r,uint32_t owner,uint32_t semantic){const auto source=property_source(r,owner,semantic);return source==PropertySource::fixed||source==PropertySource::dynamic;}
enum class OwnerProjectionState { absent, active, invalid, unsupported };
struct OwnerProjection {
    RwRasterMaterialInstanceV8 maps=rw_material_repeat_axes::gpu_disabled();
    rw_material_execution::Slots slots=rw_material_execution::disabled();
};
inline OwnerProjectionState project_indexed_owner(const uint8_t* bytes,size_t length,uint32_t owner,bool has_execution,OwnerProjection& out,bool independent_frames=false){
    using namespace rw_property_index;
    out=OwnerProjection{};
    if(!bytes||length<32u||word(bytes,0)!=abi||word(bytes,1)!=count||owner>=word(bytes,2)||32ull+4ull*word(bytes,2)>length)return OwnerProjectionState::invalid;
    const uint32_t row=word(bytes,8u+owner);
    if(row==none)return OwnerProjectionState::absent;
    if(row>=word(bytes,3))return OwnerProjectionState::invalid;
    if(!target_opaque_context_admitted(bytes,length,owner,independent_frames)||!target_specular_admitted(bytes,length,owner)||!target_emission_admitted(bytes,length,owner)||!target_fuzz_admitted(bytes,length,owner,independent_frames))return OwnerProjectionState::unsupported;
    const size_t fixed=8u+word(bytes,2)+4u*size_t(word(bytes,3))*count+4u*size_t(word(bytes,4));
    OwnerProjection result;
    for(uint32_t id=0;id<count;++id){
        Record record{};if(lookup(bytes,length,owner,id,record)!=Lookup::present)return OwnerProjectionState::invalid;
        if(!target_spatial(id)&&(record.tag==2u||record.tag==3u))return OwnerProjectionState::unsupported;
        const auto slot=compatibility_slot(id);
        if(slot==6u)continue;
        if(record.tag==2u)std::memcpy(&result.maps.slots[slot],bytes+4u*(fixed+11u*size_t(record.index)),sizeof(RwRasterMaterialMapV8));
        else if(record.tag==3u){if(!has_execution)return OwnerProjectionState::invalid;result.slots.programs[slot]=record.index;}
        else if(record.tag!=1u)return OwnerProjectionState::invalid;
    }
    out=result;return OwnerProjectionState::active;
}
// Check the supplied compatibility carrier against the same projection used
// by HostIngress. Absent owners retain their separately checked legacy path.
inline bool indexed_projection(const Request& r){
    if(!r.indexed_size)return r.indexed==nullptr;
    if(r.indexed_size>rw_property_index::max_bytes||!rw_property_index::validate(r.indexed,size_t(r.indexed_size),r.image_count,r.execution?r.execution->program_count:0u))return false;
    using namespace rw_property_index;
    const auto* bytes=r.indexed;
    if(word(bytes,2)!=r.instance_count||(!r.image_count&&word(bytes,3)==0u)||!r.maps||(r.execution&&(r.execution->owner_count!=r.instance_count||!r.execution->slots)))return false;
    for(uint32_t owner=0;owner<r.instance_count;++owner){
        OwnerProjection expected;
        const auto state=project_indexed_owner(bytes,size_t(r.indexed_size),owner,r.execution!=nullptr,expected);
        if(state==OwnerProjectionState::absent)continue;
        if(state!=OwnerProjectionState::active)return false;
        for(uint32_t slot=0;slot<6u;++slot){
            const auto& supplied=r.maps[owner].slots[slot];const auto& map=expected.maps.slots[slot];
            const uint32_t program=r.execution?r.execution->slots[owner].programs[slot]:none;
            if(program!=expected.slots.programs[slot])return false;
            if(map.v7.image_index==none){if(supplied.v7.image_index!=none)return false;}
            else if(std::memcmp(&map,&supplied,sizeof(map)))return false;
        }
    }
    return true;
}
// Call only on an admitted packet. Mixed/legacy owners keep the original
// numeric owner address space. Canonical-only scenes need only the VM bank.
inline bool canonical_owners(const Request& r){
    if(!r.indexed||!r.indexed_size||r.indexed_size>rw_property_index::max_bytes||
       !rw_property_index::has_owner(r.indexed,size_t(r.indexed_size),0u)||
       rw_property_index::word(r.indexed,2)!=r.instance_count)return false;
    for(uint32_t owner=1;owner<r.instance_count;++owner)
        if(!rw_property_index::has_owner(r.indexed,size_t(r.indexed_size),owner))return false;
    return true;
}
// S230: private GPU binding view of an admitted immutable packet.
// The checked Host/ABI compatibility carrier is not a GPU data authority.
inline bool gpu_owner_bound(const Request& r,uint32_t owner){
    using namespace rw_property_index;
    if(owner>=r.instance_count)throw std::runtime_error("RW_TX_GPU_OWNER_INVALID");
    if(!r.indexed_size){if(r.indexed)throw std::runtime_error("RW_TX_GPU_OWNER_INVALID");return false;}
    if(!r.indexed||r.indexed_size<32u||r.indexed_size>max_bytes||word(r.indexed,2)!=r.instance_count)
        throw std::runtime_error("RW_TX_GPU_OWNER_INVALID");
    Record record{};const auto state=lookup(r.indexed,size_t(r.indexed_size),owner,0u,record);
    if(state==Lookup::invalid)throw std::runtime_error("RW_TX_GPU_OWNER_INVALID");
    return state==Lookup::present;
}
inline std::vector<RwRasterMaterialInstanceV8> gpu_binding_maps(const Request& r){
    std::vector<RwRasterMaterialInstanceV8> out(r.instance_count,rw_material_repeat_axes::gpu_disabled());
    for(uint32_t owner=0;owner<r.instance_count;++owner)if(!gpu_owner_bound(r,owner)){
        if(!r.maps)throw std::runtime_error("RW_TX_GPU_LEGACY_MAP_MISSING");
        out[owner]=r.maps[owner];
    }
    return out;
}
inline std::vector<uint32_t> gpu_execution_words(const Request& r){
    auto words=rw_material_execution::gpu_words(r.execution,canonical_owners(r));
    // Mixed banks preserve numeric owner addresses. Bound rows carry NONE.
    if(words[0]&&r.indexed_size)for(uint32_t owner=0;owner<r.instance_count;++owner)
        if(gpu_owner_bound(r,owner))std::fill_n(words.begin()+4u+size_t(owner)*6u,6u,rw_material_execution::none);
    return words;
}
// Portable metadata admission only. Caller still hashes each payload and uses
// actual D3D12 caps/allocation budgets before recording any upload.
inline bool image_bank_admitted(const Request& r){
    if(r.size!=sizeof(Request)||r.abi!=version||(r.image_count&&!r.images)||r.image_count>rw_material_resources::image_limit||!r.instance_count||r.instance_count>20000)return false;
    uint64_t tight=0,copy=0;
    for(uint32_t i=0;i<r.image_count;++i){const auto& im=r.images[i];const auto& a=im.artifact;
        if(im.reserved||!rw_artifact_ffi::admit(a)||a.header->width>4096||a.header->height>4096)return false;
        for(uint32_t j=0;j<i;++j)if(std::memcmp(a.compile_key,r.images[j].artifact.compile_key,32)==0)return false;
        rw_typed_texture::Layout l{};if(!rw_typed_texture::plan_layout(a.header->format,a.header->width,a.header->height,a.max_tight,a.max_copy,l)||l.tight_bytes>r.max_total_tight-tight||l.copy_bytes>r.max_total_copy-copy)return false;
        tight+=l.tight_bytes;copy+=l.copy_bytes;
    }
    return true;
}
// After structural VM admission, prove exact sampled image kind and liveness.
inline bool execution_sources(const Request& r,ImageUse& used){
    if(!r.execution)return true;
    const auto& e=*r.execution;
    std::array<uint32_t,rw_material_execution::max_images> kinds{};
    for(uint32_t i=0;i<e.source_count;++i){const auto index=e.sources[i];if(index>=r.image_count)return false;
        const auto& image=r.images[index];const auto& h=*image.artifact.header;
        kinds[i]=rw_material_execution::sample_kind(image.semantic,h.encoding,h.format);if(!kinds[i])return false;used[index]=true;}
    for(uint32_t i=0;i<e.record_count;++i){const auto& op=e.records[i];if(op.meta[0]==rw_material_execution::sample&&op.meta[1]!=kinds[op.meta[5]])return false;}
    return true;
}
inline bool all_images_used(const Request& r,const ImageUse& used){return std::all_of(used.begin(),used.begin()+r.image_count,[](bool v){return v;});}
// Target-neutral complete canonical bank: no V8 slots or maps required.
// This does not admit a render target or establish GPU/physical support.
inline bool admit_indexed_bank(const Request& r){
    if(!r.indexed_size||!image_bank_admitted(r))return false;
    ImageUse used{};std::vector<rw_material_execution::RootReference> roots;
    if(!collect_indexed_references(r,used,roots))return false;
    if(r.execution&&(!rw_material_execution::structure_bank(*r.execution,roots)||!execution_sources(r,used)))return false;
    return all_images_used(r,used);
}
inline bool admit(const Request& r){
    if(!r.maps||r.size!=sizeof(Request)||r.abi!=version||!r.instance_count||r.instance_count>20000||(!r.image_count&&(r.execution||!r.indexed_size)))return false;
    if(!image_bank_admitted(r))return false;
    ImageUse used{};std::vector<rw_material_execution::RootReference> roots;
    // Validate the bank and exact projection BEFORE identifying bound owners.
    // A bound row contributes resources only through the canonical bank, even
    // in a mixed packet. V8 remains shape/parity checked for every owner.
    if(!collect_indexed_references(r,used,roots)||!indexed_projection(r))return false;
    if(r.execution&&!rw_material_execution::envelope(*r.execution,r.instance_count))return false;
    for(uint32_t i=0;i<r.instance_count;++i){
        const bool bound=rw_property_index::has_owner(r.indexed,size_t(r.indexed_size),i);
        for(uint32_t slot=0;slot<6;++slot){
            const auto& m=r.maps[i].slots[slot];const auto index=m.v7.image_index;
            if(!valid_map(m,slot))return false;
            if(bound)continue;
            if(index!=UINT32_MAX){
                if(index>=r.image_count||!compatible(slot,r.images[index])||m.v7.channel!=uint32_t(slot==4&&r.images[index].artifact.header->encoding==7))return false;
                used[index]=true;
            }
            if(r.execution){const auto program=r.execution->slots[i].programs[slot];
                if(program!=UINT32_MAX){
                    if(index!=UINT32_MAX||slot==4u||roots.size()==rw_material_execution::max_owners)return false;
                    roots.push_back({program,slot==0u||slot==5u?rw_material_execution::color:rw_material_execution::scalar});
                }
            }
        }
    }
    if(r.execution&&(!rw_material_execution::structure_bank(*r.execution,roots)||!execution_sources(r,used)))return false;
    return all_images_used(r,used);
}
// Managed Host / foreground Preview ingress only. A complete canonical
// packet omits BOTH compatibility owner arrays; mixed/legacy callers keep
// the existing checked carrier. The low-level renderer still requires the
// bounded V8 projection, which is derived here, not transmitted twice.
// This object borrows payloads and owns only its transient compatibility rows.
class HostIngress {
    Request request_{};
    rw_material_execution::Request execution_{};
    std::vector<RwRasterMaterialInstanceV8> maps_;
    std::vector<rw_material_execution::Slots> slots_;
public:
    explicit HostIngress(const Request* src){
        if(!src)return;
        if(src->size!=sizeof(Request)||src->abi!=version)throw std::runtime_error("RW_TX_SCENE_PACKET_INVALID");
        request_=*src;
        if(!src->maps){
            using namespace rw_property_index;
            const auto* bytes=src->indexed;
            const auto length=src->indexed_size;
            const auto* e=src->execution;
            if(length>max_bytes||
               !validate(bytes,size_t(length),src->image_count,e?e->program_count:0u)||
               word(bytes,2)!=src->instance_count||
               (e&&(e->slots||e->owner_count!=src->instance_count)))
                throw std::runtime_error("RW_TX_CANONICAL_INGRESS_INVALID");
            maps_.resize(src->instance_count);
            if(e)slots_.resize(src->instance_count);
            for(uint32_t owner=0;owner<src->instance_count;++owner){
                OwnerProjection projection;
                const auto state=project_indexed_owner(bytes,size_t(length),owner,e!=nullptr,projection);
                if(state==OwnerProjectionState::absent)throw std::runtime_error("RW_TX_CANONICAL_INGRESS_UNBOUND_OWNER");
                if(state==OwnerProjectionState::unsupported)throw std::runtime_error("RW_TX_PROPERTY_TARGET_UNSUPPORTED");
                if(state!=OwnerProjectionState::active)throw std::runtime_error("RW_TX_CANONICAL_INGRESS_INVALID");
                maps_[owner]=projection.maps;
                if(e)slots_[owner]=projection.slots;
            }
            request_.maps=maps_.data();
            if(e){execution_=*e;execution_.slots=slots_.data();request_.execution=&execution_;}
        }
        if(!admit(request_))throw std::runtime_error("RW_TX_SCENE_PACKET_INVALID");
    }
    HostIngress(const HostIngress&)=delete;HostIngress& operator=(const HostIngress&)=delete;
    const Request* get()const noexcept{return request_.size?&request_:nullptr;}
};

}
