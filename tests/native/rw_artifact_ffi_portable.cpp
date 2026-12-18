#include "../../engine/rw_kernel_gpu/contracts/texture/rw_artifact_ffi_v1.h"
#include <cassert>
#include <cstdio>
#include <vector>
int main(){
    using namespace rw_typed_texture;
    using namespace rw_artifact_ffi;
    unsigned n=0;
    for(uint32_t f=1;f<=14;++f){
        Layout l{};const uint32_t w=f<11?7u:12u,h=f<11?5u:8u;
        assert(plan_layout(f,w,h,1ull<<20,1ull<<20,l));
        TextureHeader hdr{carrier_version,sizeof(TextureHeader),f,0,w,h,l.count,0,l.tight_bytes,{1}};
        for(uint32_t e=1;e<=8;++e)if(accepts(*find_format(f),e)){hdr.encoding=e;break;}
        std::vector<uint8_t> bytes(static_cast<size_t>(l.tight_bytes));
        uint8_t key[32]{1},hash[32]{2};
        Request r{sizeof(Request),version,&hdr,l.mips,l.count,0,bytes.data(),l.tight_bytes,key,hash,1ull<<20,1ull<<20,1ull<<20,1ull<<20};
        assert(admit(r));
        auto x=r;x.abi=0;assert(!admit(x));x=r;x.size=0;assert(!admit(x));x=r;x.reserved=1;assert(!admit(x));x=r;x.count=0;assert(!admit(x));x=r;x.payload=nullptr;assert(!admit(x));x=r;x.payload_len=0;assert(!admit(x));x=r;x.max_texture_allocation=0;assert(!admit(x));x=r;x.max_upload_allocation=0;assert(!admit(x));x=r;x.max_copy=1;assert(!admit(x));x=r;x.max_tight=1;assert(!admit(x));x=r;x.compile_key=nullptr;assert(!admit(x));x=r;x.payload_sha256=nullptr;assert(!admit(x));++n;
    }
    std::printf("[PASS] TX.5B.1 FFI ABI: %u formats, %u negative admissions\n",n,n*12);
}
