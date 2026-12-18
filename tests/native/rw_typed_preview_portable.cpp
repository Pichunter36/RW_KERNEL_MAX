#include "../../engine/rw_kernel_gpu/contracts/texture/rw_typed_preview_v1.h"
#include <cassert>
#include <cstdio>
#include <limits>
#include <vector>
int main(){
 using namespace rw_typed_texture;
 unsigned accepted=0,rejected=0;
 for(uint32_t f=1;f<=14;++f){
    Layout l{};assert(plan_layout(f,8,4,1ull<<20,1ull<<20,l));
    TextureHeader h{carrier_version,sizeof(TextureHeader),f,0,8,4,l.count,0,l.tight_bytes,{1}};
    for(uint32_t e=1;e<=8;++e)if(accepts(*find_format(f),e)){
       h.encoding=e;std::vector<uint8_t> b(static_cast<size_t>(l.tight_bytes));uint8_t key[32]{1},hash[32]{2};
       rw_artifact_ffi::Request a{sizeof(a),rw_artifact_ffi::version,&h,l.mips,l.count,0,b.data(),l.tight_bytes,key,hash,1ull<<20,1ull<<20,1ull<<20,1ull<<20};
       rw_typed_preview::Request r{sizeof(r),rw_typed_preview::version,&a,100.f,50.f};
       const bool allowed=(f==4||f==14)&&e==2;assert(rw_typed_preview::admit(r)==allowed);
       if(!allowed){++rejected;continue;}++accepted;
       auto x=r;x.abi=0;assert(!rw_typed_preview::admit(x));x=r;x.size=0;assert(!rw_typed_preview::admit(x));x=r;x.artifact=nullptr;assert(!rw_typed_preview::admit(x));
       x=r;x.repeat_u_mm=0;assert(!rw_typed_preview::admit(x));x=r;x.repeat_v_mm=10001;assert(!rw_typed_preview::admit(x));x=r;x.repeat_v_mm=std::numeric_limits<float>::quiet_NaN();assert(!rw_typed_preview::admit(x));
       a.max_copy=1;assert(!rw_typed_preview::admit(r));rejected+=7;
    }
 }
 assert(accepted==2);std::printf("[PASS] TX.5B.2a preview admission: %u accepted, %u rejected\n",accepted,rejected);
}
