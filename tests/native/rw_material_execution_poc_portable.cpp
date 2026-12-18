#include "../../engine/rw_kernel_gpu/backends/d3d12_raster/material_execution/rw_material_execution_transport.h"
#include "../../engine/rw_kernel_gpu/contracts/texture/rw_material_execution_packet.h"
#include <cassert>
#include <cstdio>
#include <limits>
using namespace rw_material_execution_poc;
static void put(std::vector<uint8_t>& b,uint32_t v){for(int i=0;i<4;++i)b.push_back(uint8_t(v>>(8*i)));}
static void putf(std::vector<uint8_t>& b,float v){uint32_t x;std::memcpy(&x,&v,4);put(b,x);}
static void transport_test(){
    // Minimal one mask program with a known source identity and one query.
    std::vector<uint8_t> b{'R','W','A','1','5','B','0','1'};
    for(auto n:{1u,1u,1u,1u,1u})put(b,n);
    b.insert(b.end(),32,uint8_t{7});b.insert(b.end(),32,uint8_t{9});put(b,11);
    const auto r=map_a();for(auto x:r.meta)put(b,x);for(auto x:r.data)putf(b,x);
    put(b,0);put(b,1);put(b,0);put(b,0);put(b,0);putf(b,0.5f);putf(b,0.25f);
    putf(b,0.75f);putf(b,0.f);putf(b,0.f);putf(b,0.f);
    BoundFixture c;assert(parse_bound_fixture(b.data(),b.size(),c));assert(c.fixture.records.size()==1&&c.reference[0][0]==.75f);
    rw_artifact_stage::Packet p{};p.header.format=11;std::memset(p.compile_key,7,32);std::memset(p.payload_sha256,9,32);
    assert(exact_artifact_slot(c.sources[0],p));p.compile_key[0]^=1;assert(!exact_artifact_slot(c.sources[0],p));p.compile_key[0]^=1;p.payload_sha256[0]^=1;assert(!exact_artifact_slot(c.sources[0],p));
    assert(!parse_bound_fixture(b.data(),b.size()-1,c));auto bad=b;bad.push_back(uint8_t{0});assert(!parse_bound_fixture(bad.data(),bad.size(),c));
    bad=b;bad[20]=9;assert(!parse_bound_fixture(bad.data(),bad.size(),c)); // too many sources
    bad=b;bad[92]=14;assert(!parse_bound_fixture(bad.data(),bad.size(),c)); // wrong semantic format
    bad=b;bad[96+20]=1;assert(!parse_bound_fixture(bad.data(),bad.size(),c)); // out of range image index
    bad=b;bad[28]=0;std::fill(bad.begin()+28,bad.begin()+60,uint8_t{0});assert(!parse_bound_fixture(bad.data(),bad.size(),c));
    std::puts("[PASS] A1.5b portable QA transport and exact artifact slot rejection");
}
int main(){
    transport_test();
    auto f=fixture();assert(valid(f.records,f.spans,f.owners,2));
    assert(f.spans.size()==16&&f.queries.size()==1400);
    for(const auto& q:f.queries){const auto p=expected(f,q);if(f.owners[q.owner]>=13){assert(p[0]>=1.f&&p[0]<=3.f&&p[1]==0&&p[2]==0&&p[3]==0);}else for(auto x:p)assert(unit(x));}
    // Explicit coarse mip is independent of address and mapping.
    const auto q=Query{1,1,-.75f,.3f};assert(expected(f,q)[0]==.375f*.375f);
    // Filtering before multiplication is not filtering after multiplication.
    assert(.5f*.5f!=.5f);
    auto bad=f;bad.records[2].meta[2]=2;assert(!valid(bad.records,bad.spans,bad.owners,2));
    bad=f;bad.records[1].meta[5]=2;assert(!valid(bad.records,bad.spans,bad.owners,2));
    bad=f;bad.records[1].data[0]=0;assert(!valid(bad.records,bad.spans,bad.owners,2));
    bad=f;bad.records[1].data[4]=std::numeric_limits<float>::quiet_NaN();assert(!valid(bad.records,bad.spans,bad.owners,2));
    bad=f;bad.records[2].meta[1]=scalar;assert(!valid(bad.records,bad.spans,bad.owners,2));
    bad=f;bad.spans[0].count=33;assert(!valid(bad.records,bad.spans,bad.owners,2));
    bad=f;bad.owners[0]=64;assert(!valid(bad.records,bad.spans,bad.owners,2));
    bad=f;bad.owners.resize(max_owners,0);assert(valid(bad.records,bad.spans,bad.owners,2));bad.owners.push_back(0);assert(!valid(bad.records,bad.spans,bad.owners,2));
    assert(!valid(f.records,f.spans,f.owners,3));
    const auto at=f.spans[11].first+1;
    bad=f;bad.records[at].data[0]=std::numeric_limits<float>::quiet_NaN();assert(!valid(bad.records,bad.spans,bad.owners,2));
    bad=f;bad.records[at].data[1]=.1f;assert(!valid(bad.records,bad.spans,bad.owners,2));
    bad=f;bad.records[at].data[2]=.1f;assert(!valid(bad.records,bad.spans,bad.owners,2));
    bad=f;bad.records[at].meta[3]=0;assert(!valid(bad.records,bad.spans,bad.owners,2));
    bad=f;bad.records[at].meta[1]=mask;assert(!valid(bad.records,bad.spans,bad.owners,2));
    const Query qs{11,1,0.f,0.f};const Query qc{12,1,0.f,0.f};
    assert(std::abs(expected(f,qs)[0]-.575f)<1e-6f);
    assert(std::abs(expected(f,qc)[0]-.5625f)<1e-6f);
    // Production bank: the physical result is typed, terminal, and never a
    // normalized scalar root. Validate through the same admission as indexed owners.
    const auto at_physical=f.spans[13].first;
    std::vector<Instruction> physical(f.records.begin()+at_physical,f.records.begin()+at_physical+2);
    const Span span{0,2};const uint32_t image=0;
    rw_material_execution::Request request{2,1,1,1,physical.data(),&span,nullptr,&image};
    const auto physical_ok=[&](){return rw_material_execution::structure_bank(request,{{0,coat_ior}});};
    assert(physical_ok());assert(!rw_material_execution::structure_bank(request,{{0,scalar}}));
    assert(!rw_material_execution::structure_bank(request,{{0,coat_ior},{0,scalar}}));
    for(float endpoint:{0.99f,3.01f,std::numeric_limits<float>::quiet_NaN(),std::numeric_limits<float>::infinity()}){
        physical[1].data[0]=endpoint;assert(!physical_ok());}
    physical[1].data[0]=3.f;physical[1].data[1]=1.f;assert(physical_ok());
    physical[1].data[2]=.1f;assert(!physical_ok());physical[1].data[2]=0.f;
    physical[1].meta[1]=scalar;assert(!physical_ok());physical[1].meta[1]=coat_ior;
    physical[1].meta[1]=specular_ior;assert(!physical_ok());assert(rw_material_execution::structure_bank(request,{{0,specular_ior}}));assert(!rw_material_execution::structure_bank(request,{{0,scalar},{0,specular_ior}}));physical[1].meta[1]=coat_ior;
    physical[0].meta[1]=mask;assert(!physical_ok());physical[0].meta[1]=scalar;
    physical[1].meta[3]=0;assert(!physical_ok());physical[1].meta[3]=none;
    auto nonterminal=physical;nonterminal.push_back(constant(scalar,.25f));const Span three{0,3};
    auto bad_request=request;bad_request.records=nonterminal.data();bad_request.record_count=3;bad_request.spans=&three;
    assert(!rw_material_execution::structure_bank(bad_request,{{0,scalar}}));
    const Query qi{13,1,0.f,0.f},qr{14,1,0.f,0.f},qk{15,1,0.f,0.f};
    assert(expected(f,qi)[0]==1.75f&&expected(f,qr)[0]==2.25f&&expected(f,qk)[0]==1.5f);
    std::puts("[PASS] S171 typed terminal physical IOR bank, ascending/descending/constant reference and semantic rejection");
    std::printf("[PASS] A1.5a portable layout, table admission, mapping oracle; %zu records, %zu programs, %zu owners, %zu queries\n",f.records.size(),f.spans.size(),f.owners.size(),f.queries.size());
}
