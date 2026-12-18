#include "../../engine/rw_kernel_gpu/contracts/texture/rw_typed_texture_carrier_v1.h"
#include <cassert>
#include <iostream>
#include <limits>
using namespace rw_typed_texture;
int main() {
    constexpr auto unlimited=std::numeric_limits<uint64_t>::max();
    Layout layout{};
    assert(plan_layout(uint32_t(TextureFormat::R8Unorm),7,3,unlimited,unlimited,layout));
    assert(layout.count==3 && layout.tight_bytes==25 && layout.copy_bytes==1792);
    assert(layout.mips[1].width==3 && layout.mips[1].height==1 && layout.mips[1].offset==21);
    assert(layout.copy[0].row_pitch==256 && layout.copy[1].offset==1024 && layout.copy[2].offset==1536);
    TextureHeader h{carrier_version,72,uint32_t(TextureFormat::R8Unorm),uint32_t(SampleEncoding::ScalarData),7,3,3,0,25,{}};
    assert(validate_carrier(h,layout.mips,3,25,25,1792));
    assert(!validate_carrier(h,layout.mips,3,25,24,1792));
    assert(!validate_carrier(h,layout.mips,3,25,25,1791));
    assert(!validate_carrier(h,layout.mips,3,24,25,1792));
    assert(!validate_carrier(h,layout.mips,2,25,25,1792));
    assert(!validate_carrier(h,nullptr,3,25,25,1792));
    auto bad=h; bad.format=999; assert(!validate_carrier(bad,layout.mips,3,25,25,1792));
    bad=h; bad.encoding=32; assert(!validate_carrier(bad,layout.mips,3,25,25,1792));
    bad=h; bad.encoding=uint32_t(SampleEncoding::SrgbColor); assert(!validate_carrier(bad,layout.mips,3,25,25,1792));
    bad=h; bad.reserved=1; assert(!validate_carrier(bad,layout.mips,3,25,25,1792));
    bad=h; bad.version=8; assert(!validate_carrier(bad,layout.mips,3,25,25,1792));
    bad=h; bad.struct_size=71; assert(!validate_carrier(bad,layout.mips,3,25,25,1792));
    auto corrupt=layout; corrupt.mips[1].offset=20; assert(!validate_carrier(h,corrupt.mips,3,25,25,1792));
    corrupt=layout; corrupt.mips[2].byte_count=unlimited; assert(!validate_carrier(h,corrupt.mips,3,25,25,1792));
    corrupt=layout; corrupt.mips[1].row_count=2; assert(!validate_carrier(h,corrupt.mips,3,25,25,1792));
    assert(!plan_layout(1,0,4,unlimited,unlimited,layout));
    assert(!plan_layout(1,16385,4,unlimited,unlimited,layout));
    assert(!plan_layout(99,4,4,unlimited,unlimited,layout));
    for(const auto& f:formats) {
        assert(plan_layout(f.id,4096,4096,unlimited,unlimited,layout));
        assert(layout.count==13);
        if(f.block==4) {
            assert(layout.tight_bytes==uint64_t(1398103)*f.bytes);
            assert(!plan_layout(f.id,7,5,unlimited,unlimited,layout));
            assert(plan_layout(f.id,4,4,unlimited,unlimited,layout));
            assert(layout.count==3 && layout.tight_bytes==3*f.bytes && layout.mips[2].row_count==1);
            for(uint32_t enc=0;enc<=32;++enc) {
                const TextureHeader candidate{carrier_version,72,f.id,enc,4,4,3,0,layout.tight_bytes,{}};
                assert(validate_carrier(candidate,layout.mips,3,layout.tight_bytes,unlimited,unlimited)==accepts(f,enc));
            }
            continue;
        }
        assert(layout.tight_bytes==uint64_t(22369621)*f.bytes);
        assert(plan_layout(f.id,1,16384,unlimited,unlimited,layout));
        assert(layout.count==15 && layout.tight_bytes==uint64_t(32767)*f.bytes);
        for(uint32_t enc=0;enc<=32;++enc) {
            const TextureHeader candidate{carrier_version,72,f.id,enc,1,16384,15,0,layout.tight_bytes,{}};
            assert(validate_carrier(candidate,layout.mips,15,layout.tight_bytes,unlimited,unlimited)==accepts(f,enc));
        }
    }
    assert(plan_layout(10,16384,16384,unlimited,unlimited,layout));
    assert(layout.tight_bytes>uint64_t(0xffffffffu));
    std::cout<<"TX.1A candidate layout/encoding/budgets/ABI offsets PASS (no D3D12)\n";
}
