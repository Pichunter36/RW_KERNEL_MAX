#pragma once
// Private, bounded QA-only transport from the Rust integration test. No
// authoring/persistence reader or production ABI. Artifacts retain RWSTAGE1.
#include "rw_material_execution_fixture.h"
#include <utility>
#include "../../../contracts/texture/rw_artifact_stage_v1.h"
namespace rw_material_execution_poc {
struct ArtifactSlot {std::array<uint8_t,32> key{},hash{};uint32_t format=0;};
struct BoundFixture {Fixture fixture;std::vector<ArtifactSlot> sources;std::vector<Pixel> reference;};
inline constexpr size_t max_queries=5000, max_transport_bytes=512*1024;
inline bool parse_bound_fixture(const uint8_t* p,size_t size,BoundFixture& out) {
    if(!p||size<28||size>max_transport_bytes||std::memcmp(p,"RWA15B01",8)!=0)return false;
    using rw_artifact_stage::le32;
    const uint32_t nr=le32(p+8),ns=le32(p+12),no=le32(p+16),ni=le32(p+20),nq=le32(p+24);
    if(!nr||nr>max_records*max_programs||!ns||ns>max_programs||!no||no>max_owners||!ni||ni>max_images||!nq||nq>max_queries)return false;
    const size_t exact=28+size_t(ni)*68+size_t(nr)*64+size_t(ns)*8+size_t(no)*4+size_t(nq)*32;
    if(size!=exact)return false;
    size_t off=28;BoundFixture c;
    auto u32=[&](){const auto n=le32(p+off);off+=4;return n;};
    auto f32=[&](){const auto n=u32();float v;std::memcpy(&v,&n,4);return v;};
    for(uint32_t i=0;i<ni;++i){ArtifactSlot s;std::memcpy(s.key.data(),p+off,32);off+=32;std::memcpy(s.hash.data(),p+off,32);off+=32;s.format=u32();
        if((s.format!=11&&s.format!=14)||s.key==std::array<uint8_t,32>{}||s.hash==std::array<uint8_t,32>{})return false;
        c.sources.push_back(s);
    }
    auto& f=c.fixture;
    for(uint32_t i=0;i<nr;++i){Instruction r{};for(auto& x:r.meta)x=u32();for(auto& x:r.data)x=f32();f.records.push_back(r);}
    for(uint32_t i=0;i<ns;++i){const auto first=u32(),count=u32();f.spans.push_back({first,count});}
    for(uint32_t i=0;i<no;++i)f.owners.push_back(u32());
    if(!valid(f.records,f.spans,f.owners,ni))return false;
    for(const auto& r:f.records)if(r.meta[0]==sample){const auto format=c.sources[r.meta[5]].format;
        if(!((r.meta[1]==mask&&format==11)||(r.meta[1]==color&&format==14)))return false;
    }
    for(uint32_t i=0;i<nq;++i){Query q{};q.owner=u32();q.mip=u32();q.u=f32();q.v=f32();Pixel v{};for(auto& x:v)x=f32();
        const bool sentinel=v==Pixel{0,0,0,-1};
        if(!sentinel&&(!unit(v[0])||!unit(v[1])||!unit(v[2])||v[3]!=0||q.owner>=no||!std::isfinite(q.u)||!std::isfinite(q.v)))return false;
        f.queries.push_back(q);c.reference.push_back(v);
    }
    if(off!=size)return false;
    out=std::move(c);return true;
}
inline bool exact_artifact_slot(const ArtifactSlot& slot,const rw_artifact_stage::Packet& p) noexcept {
    return slot.format==p.header.format&&std::memcmp(slot.key.data(),p.compile_key,32)==0&&std::memcmp(slot.hash.data(),p.payload_sha256,32)==0;
}
}
