#include "../../engine/rw_kernel_gpu/contracts/texture/rw_bc7_probe_fixtures.h"
#include <cassert>
#include <iostream>
// Independent LSB-first reader checks the fixed fixtures used by the probe.
static unsigned read(const uint8_t* data,unsigned& bit,unsigned count){
    unsigned v=0;for(unsigned k=0;k<count;++k,++bit){assert(bit<128);v|=unsigned((data[bit/8]>>(bit%8))&1u)<<k;}return v;
}
int main(){
    constexpr unsigned weights[]={0,4,9,13,17,21,26,30,34,38,43,47,51,55,60,64};
    unsigned tested=0;
    for(const auto& f:rw_bc7_probe::fixtures){
        unsigned bit=0,ep[2][4]{};
        assert(read(f.wire,bit,7)==64);
        for(unsigned c=0;c<4;++c)for(auto& e:ep)e[c]=read(f.wire,bit,7)*2;
        for(auto& e:ep){const unsigned p=read(f.wire,bit,1);for(auto& v:e)v|=p;}
        for(unsigned i=0;i<16;++i){const auto w=weights[read(f.wire,bit,i?4:3)];for(unsigned c=0;c<4;++c){assert(((64-w)*ep[0][c]+w*ep[1][c]+32)/64==f.rgba[i][c]);++tested;}}
        assert(bit==128);
    }
    std::cout<<"BC7 mode-6 fixed wire fixtures: "<<tested<<" channel samples PASS (not Rust/GPU)\n";
}
