#include "../../engine/rw_kernel_gpu/contracts/texture/rw_typed_texture_upload_layout.h"
#include <cassert>
#include <iostream>
#include <vector>
#include <utility>
using namespace rw_typed_texture;
int main() {
    constexpr uint64_t budget=1ull<<24;
    for(const auto& f:formats) for(const auto& dims: {std::pair<uint32_t,uint32_t>{7,5}, {1,9}, {9,1}, {1,1}, {257,3}}) {
        const auto w=f.block==4?((dims.first+3)/4*4):dims.first, h=f.block==4?((dims.second+3)/4*4):dims.second;
        Layout layout{}; assert(plan_layout(f.id,w,h,budget,budget,layout));
        uint32_t encoding=1; while(!accepts(f,encoding)) ++encoding;
        TextureHeader hdr{carrier_version,72,f.id,encoding,w,h,layout.count,0,layout.tight_bytes,{}};
        std::vector<uint8_t> source(static_cast<size_t>(layout.tight_bytes));
        for(size_t i=0;i<source.size();++i) source[i]=static_cast<uint8_t>(1+i%251);
        // Simulated device footprints: padding omitted after last row.
        CopyLayout copies[max_mips]{}; uint64_t total=0;
        for(uint32_t i=0;i<layout.count;++i) { const auto& m=layout.mips[i]; auto& c=copies[i]; c={align_up(total,512),align_up(m.row_bytes,256),m.row_bytes,m.row_count}; total=c.offset+(c.row_count-1ull)*c.row_pitch+c.row_bytes; }
        std::vector<uint8_t> upload(static_cast<size_t>(total)+2,0xcc), expected(upload.size(),0); expected.front()=expected.back()=0xcc;
        for(uint32_t i=0;i<layout.count;++i) for(uint32_t y=0;y<copies[i].row_count;++y) for(uint64_t x=0;x<copies[i].row_bytes;++x) expected[static_cast<size_t>(1+copies[i].offset+y*copies[i].row_pitch+x)]=source[static_cast<size_t>(layout.mips[i].offset+y*layout.mips[i].row_bytes+x)];
        auto copy=[&](uint64_t n,uint64_t length=0){return copy_upload_rows(hdr,layout.mips,layout.count,source.data(),length?length:source.size(),copies,upload.data()+1,n,budget,budget);};
        assert(copy(total)); assert(upload==expected);
        const auto saved=upload; assert(!copy(total-1)); assert(upload==saved);
        assert(!copy(UINT64_MAX)); assert(upload==saved);
        if(source.size()>1){ assert(!copy(total,source.size()-1)); assert(upload==saved); }
        const auto first=copies[0];
        copies[0].row_pitch=1; assert(!copy(total)); assert(upload==saved); copies[0]=first;
        copies[0].offset=1; assert(!copy(total)); assert(upload==saved); copies[0]=first;
        copies[0].row_bytes++; assert(!copy(total)); assert(upload==saved); copies[0]=first;
        copies[0].row_count++; assert(!copy(total)); assert(upload==saved); copies[0]=first;
        copies[0].offset=UINT64_MAX-511; assert(!copy(total)); assert(upload==saved); copies[0]=first;
        if(layout.count>1) { const auto second=copies[1]; copies[1].offset=0; assert(!copy(total)); assert(upload==saved); copies[1]=second; }
        assert(!validate_upload_layout(layout,copies,layout.count,total,total-1));
    }
    std::cout<<"TX.1B upload row copies, padding, invalid footprints and no partial writes: "<<sizeof(formats)/sizeof(formats[0])*5<<" portable cases PASS (not GPU)\n";
}
