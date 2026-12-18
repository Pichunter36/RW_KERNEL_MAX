#pragma once
#include "../../contracts/texture/rw_compiled_material_packet_v1.h"
#include <utility>
// Private sample projection; source is immutable and already admitted by HostIngress.
// A bound owner never loses its canonical bank when changing preview address mode.
namespace rw08_preview_mapping {
namespace cm=rw_compiled_material;
namespace pi=rw_property_index;
inline bool canonical(const cm::Request& r){
    if(r.instance_count!=1u||!r.maps||!r.image_count||r.execution)
        throw std::runtime_error("RW08_MP_SAMPLE_PACKET_SCOPE");
    return cm::gpu_owner_bound(r,0u);
}
inline size_t fixed_start(const uint8_t* p){return 8u+pi::word(p,2u)+4u*size_t(pi::word(p,3u))*pi::count+4u*size_t(pi::word(p,4u));}
inline std::pair<float,float> tile(const cm::Request& r){
    const bool bound=canonical(r);float u=0.f,v=0.f;
    const auto add=[&](float a,float b){if(u==0.f){u=a;v=b;}else if(u!=a||v!=b)throw std::runtime_error("RW08_MP_SAMPLE_TILE_MISMATCH");};
    if(bound){ // Full admission guarantees that every Fixed descriptor is used.
        const auto* p=r.indexed;const auto first=fixed_start(p);
        for(uint32_t i=0;i<pi::word(p,5u);++i){const auto at=first+11u*size_t(i);add(pi::number(pi::word(p,at+1u)),pi::number(pi::word(p,at+10u)));}
    }else for(const auto& slot:r.maps[0].slots)if(slot.v7.image_index!=pi::none)add(slot.v7.repeat_mm,slot.repeat_v_mm);
    if(!(u>=1.f&&u<=10000.f&&v>=1.f&&v<=10000.f))throw std::runtime_error("RW08_MP_SAMPLE_MAPPING");
    return {u,v};
}
class MappedPacket {
    cm::Request request_{};
    std::array<RwRasterMaterialInstanceV8,2> maps_{};
    std::vector<uint8_t> bank_;
public:
    MappedPacket(const cm::Request& source,uint32_t mapping,uint32_t owners):request_(source){
        const bool bound=canonical(source);
        if(mapping<1u||mapping>2u||owners<1u||owners>2u)throw std::runtime_error("RW08_MP_SAMPLE_MAPPING");
        (void)tile(source);
        const uint32_t address=mapping==1u?1u:0u;
        maps_.fill(rw_material_repeat_axes::gpu_disabled());
        if(bound){
            // Exactly one admitted source owner. Preserve all records, uniform
            // values, image references, and Context lanes; append only an explicit
            // NONE owner for the neutral backing. Rebase by inserting the lookup.
            bank_.assign(source.indexed,source.indexed+size_t(source.indexed_size));
            if(owners==2u)bank_.insert(bank_.begin()+36u,4u,0xffu);
            const auto put=[&](size_t at,uint32_t value){for(uint32_t b=0;b<4u;++b)bank_[4u*at+b]=uint8_t(value>>(8u*b));};
            put(2u,owners);
            const auto first=fixed_start(bank_.data());
            for(uint32_t i=0;i<pi::word(bank_.data(),5u);++i)put(first+11u*size_t(i)+9u,address);
            if(!pi::validate(bank_.data(),bank_.size(),source.image_count,0u))throw std::runtime_error("RW08_MP_SAMPLE_INDEXED_INVALID");
            cm::OwnerProjection projected;
            if(cm::project_indexed_owner(bank_.data(),bank_.size(),0u,false,projected)!=cm::OwnerProjectionState::active)throw std::runtime_error("RW08_MP_SAMPLE_INDEXED_INVALID");
            maps_[0]=projected.maps;
            request_.indexed=bank_.data();request_.indexed_size=bank_.size();
        }else{
            // Explicit unbound owner retains the existing legacy sample behavior.
            maps_[0]=source.maps[0];
            for(auto& slot:maps_[0].slots)if(slot.v7.image_index!=pi::none)slot.v7.address_mode=address;
            request_.indexed=nullptr;request_.indexed_size=0;
        }
        request_.instance_count=owners;request_.maps=maps_.data();
        if(!cm::admit(request_))throw std::runtime_error("RW08_MP_SAMPLE_PACKET_INVALID");
    }
    MappedPacket(const MappedPacket&)=delete;MappedPacket& operator=(const MappedPacket&)=delete;
    const cm::Request* get()const noexcept{return &request_;}
};
}
