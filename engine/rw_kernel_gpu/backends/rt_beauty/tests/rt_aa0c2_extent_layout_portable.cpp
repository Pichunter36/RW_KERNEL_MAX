// RT_AA_0C.2: portable proof of the DXR root 32-bit constants wire layout.
// No Windows/D3D12 headers required. Shader b0 = float4 x4, uint Width, uint Height.
#include <array>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <limits>
#include <cmath>

static_assert(sizeof(float)==4 && sizeof(std::uint32_t)==4,"32-bit ABI required");
std::array<std::uint32_t,18> pack(const std::array<float,16>& camera,
                                 std::uint32_t width,std::uint32_t height){
    std::array<std::uint32_t,18> out{};
    std::memcpy(out.data(),camera.data(),16u*sizeof(float));
    out[16]=width;
    out[17]=height;
    return out;
}
int main(){
    std::array<float,16> camera{};
    for(std::size_t i=0;i<camera.size();++i) camera[i]=float(i)*0.125f-0.75f;
    for(const auto dims: {
        std::array<std::uint32_t,2>{882u,550u},
        std::array<std::uint32_t,2>{1366u,1045u},
        std::array<std::uint32_t,2>{3186u,1687u},
        std::array<std::uint32_t,2>{4096u,4096u}}){
        const auto bits=pack(camera,dims[0],dims[1]);
        if(bits[16]!=dims[0] || bits[17]!=dims[1]) return 1;
        if(bits[16]==0 || bits[17]==0) return 2;
        if(std::abs((0.5f/static_cast<float>(bits[16]))-0.5f/static_cast<float>(dims[0]))>0.f) return 3;
        if(std::abs((0.5f/static_cast<float>(bits[17]))-0.5f/static_cast<float>(dims[1]))>0.f) return 4;
        for(std::size_t i=0;i<16;++i){
            std::uint32_t orig{};
            std::memcpy(&orig,&camera[i],sizeof(orig));
            if(bits[i]!=orig)return 5;
        }
        std::uint32_t oldWidthBits{};
        const float oldWidth=static_cast<float>(dims[0]);
        std::memcpy(&oldWidthBits,&oldWidth,sizeof(oldWidthBits));
        if(oldWidthBits==dims[0])return 6; // guard that old bug is actually observable
    }
    std::puts("[PASS] RT_AA_0C.2 typed root DWORD extent / camera bit parity");
}
