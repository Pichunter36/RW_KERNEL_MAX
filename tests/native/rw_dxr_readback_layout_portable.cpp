#include "../../engine/rw_kernel_gpu/backends/dxr/dxr_readback_layout.h"
#include <cassert>
#include <cstdint>
#include <limits>
#include <initializer_list>

constexpr std::uint64_t pitch(std::uint64_t width) {
    return ((width * 4 + 255) / 256) * 256;
}
void check(std::uint64_t width,std::uint64_t height,std::uint64_t offset=0) {
    const auto rowBytes=width*4;
    const auto rowPitch=pitch(width);
    const auto allocation=offset+(height-1)*rowPitch+rowBytes;
    RwDxrReadRange result{};
    assert(rwDxrReadbackRange({offset,rowPitch,rowBytes,height,allocation},result));
    assert(result.begin==offset && result.end==allocation);
    assert(result.end<=allocation);
    if(rowPitch>rowBytes) {
        // Old Map read range wrongly includes the last row's trailing padding.
        assert(offset+rowPitch*height>allocation);
    }
}
int main() {
    for(auto width : {1ULL,63ULL,64ULL,65ULL,640ULL,641ULL,
                      800ULL,1000ULL,1080ULL,1280ULL,1366ULL,1920ULL}) {
        for(auto height : {1ULL,2ULL,356ULL,1080ULL})check(width,height);
    }
    check(1366,768,512);
    RwDxrReadRange out{};
    assert(!rwDxrReadbackRange({0,256,4,0,4},out));
    assert(!rwDxrReadbackRange({0,4,8,1,8},out));
    assert(!rwDxrReadbackRange({0,256,8,2,263},out));
    assert(!rwDxrReadbackRange({0,256,8,2,0},out));
    assert(!rwDxrReadbackRange({std::numeric_limits<std::uint64_t>::max()-10,
                               256,8,2,std::numeric_limits<std::uint64_t>::max()},out));
    assert(!rwDxrReadbackRange({0,256,256,2,256},out));
}
