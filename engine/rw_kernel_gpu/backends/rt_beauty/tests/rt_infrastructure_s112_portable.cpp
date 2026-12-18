#include "../rt_canonical_init_policy.h"
#include "../rw_rt_reconstruction_contract.h"
#include "../../d3d12_raster/rw_gpu_recording_transaction.h"
#include <cassert>
#include <string>
#include <map>
#include <iostream>
using rw_rt_init::Bytes;
struct Receiver {
    bool initialized=false,rr=false,edge=false,temporal=false,longReady=false,shortReady=false;
    void configure_final_short_dxil(const Bytes& v){assert(!initialized&&v.size()>=128u);shortReady=true;}
    void configure_final_long_dxil(const Bytes& v){assert(!initialized&&v.size()>=128u);longReady=true;}
    // Exact argument count, types and tail: omission of RR pair cannot compile.
    void initialize(int,const uint8_t* t,size_t tn,uint32_t depth,bool,bool,bool,bool,int,
        const uint8_t* c,size_t cn,const wchar_t*,bool temporalArg,
        const uint8_t*,size_t,const uint8_t* e,size_t en,const uint8_t*,size_t,
        const uint8_t*,size_t,const uint8_t*,size_t,const uint8_t*,size_t,
        const uint8_t*,size_t,const uint8_t*,size_t,const uint8_t* rrArg,size_t rrn){
        assert(t&&tn&&c&&cn&&depth==7u);initialized=true;temporal=temporalArg;
        edge=e&&en;rr=rrArg&&rrn>=128u;
        assert((rrArg==nullptr)==(rrn==0));
    }
};
int main(){
    std::map<std::wstring,Bytes> files;
    const auto required=[&](const wchar_t* n){return files.at(n);};
    const auto optional=[&](const wchar_t* n){auto it=files.find(n);return it==files.end()?Bytes{}:it->second;};
    files[L"rw_raster_rt3c2b_pathtrace.dxil"]=Bytes(128,1);
    files[L"rw_raster_rt3c2b_compose.dxil"]=Bytes(128,2);
    Bytes longDxil(128,5);longDxil[0]='D';longDxil[1]='X';longDxil[2]='B';longDxil[3]='C';
    files[L"rw_raster_final_long.dxil"]=longDxil;
    auto shortDxil=longDxil;shortDxil[4]=6u;files[L"rw_raster_final_short.dxil"]=shortDxil;
    files[L"rw_raster_rt_interactive_edge_aa.dxil"]=Bytes(128,3);
    Bytes validRr(128,4);validRr[0]='D';validRr[1]='X';validRr[2]='B';validRr[3]='C';
    files[L"rw_raster_rr1b_guide_pack.dxil"]=validRr;
    for(bool cold:{true,false}){
        (void)cold; // both timing call sites are structurally wired to this exact function
        auto a=rw_rt_init::load(true,required,optional,optional);Receiver receiver;
        rw_rt_init::initialize(receiver,1,2,L"bridge",a);
        assert(receiver.initialized&&receiver.temporal&&receiver.edge&&receiver.rr&&receiver.longReady&&receiver.shortReady);
    }
    files.erase(L"rw_raster_rr1b_guide_pack.dxil");
    auto absent=rw_rt_init::load(true,required,optional,optional);Receiver base;
    rw_rt_init::initialize(base,1,2,L"bridge",absent);
    assert(base.initialized&&base.edge&&!base.rr&&!absent.rr_bytecode_ready());
    files[L"rw_raster_rr1b_guide_pack.dxil"]=Bytes(5,4);
    assert(!rw_rt_init::load(true,required,optional,optional).rr_bytecode_ready());
    files[L"rw_raster_rr1b_guide_pack.dxil"]=Bytes(128,4);
    assert(!rw_rt_init::load(true,required,optional,optional).rr_bytecode_ready());
    files[L"rw_raster_rr1b_guide_pack.dxil"]=validRr;
    auto native=rw_rt_init::load(false,required,optional,optional);Receiver plain;
    rw_rt_init::initialize(plain,1,2,L"bridge",native);assert(plain.initialized&&!plain.edge&&!plain.rr&&!plain.temporal);
    assert(!plain.longReady&&!plain.shortReady);
    for(int mode=0;mode<3;++mode){
        files[L"rw_raster_final_long.dxil"]=mode==0?Bytes{}:mode==1?Bytes(128,1):longDxil;
        if(mode==2)files[L"rw_raster_rt3c2b_pathtrace.dxil"]=longDxil;
        bool invalid=false;try{(void)rw_rt_init::load(true,required,optional,optional);}catch(const std::exception&){invalid=true;}assert(invalid);
    }
    files[L"rw_raster_rt3c2b_pathtrace.dxil"]=Bytes(128,1);files[L"rw_raster_final_long.dxil"]=longDxil;
    for(const auto& bad:{Bytes{},Bytes(128,1),longDxil,files[L"rw_raster_rt3c2b_pathtrace.dxil"]}){
        files[L"rw_raster_final_short.dxil"]=bad;
        bool invalid=false;try{(void)rw_rt_init::load(true,required,optional,optional);}catch(const std::exception&){invalid=true;}assert(invalid);
    }
    files[L"rw_raster_final_short.dxil"]=shortDxil;
    files.erase(L"rw_raster_rt3c2b_compose.dxil");
    bool rejected=false;try{(void)rw_rt_init::load(true,required,optional,optional);}catch(const std::exception&){rejected=true;}assert(rejected);
    static_assert(rw_rt_reconstruction::from_view(175)==rw_rt_reconstruction::Backend::DlssRr);
    static_assert(rw_rt_reconstruction::rr_activation_available());
    static_assert(!rw_rt_reconstruction::external(rw_rt_reconstruction::Backend::DlssRr));
    rw_gpu_recording::Transaction t;t.begin();t.discard();assert(!t.in_flight());
    t.begin();t.close();t.submitted();t.discard();assert(t.in_flight());
    rejected=false;try{t.begin();}catch(const std::logic_error&){rejected=true;}assert(rejected);
    t.fenced(1);t.begin();t.close();t.submitted();t.fenced(2);assert(t.last_fence==2);
    std::cout<<"[PASS] S20F112 shared init binding / optional assets / private identity / transaction fixture\n";
}
