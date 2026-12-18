#pragma once
// Primary Raster table sharing only. Reflection/RT retain the original
// per-owner record ABI. No lossy optical or mapping equivalence is inferred.
#include <cstdint>
#include <cstring>
#include <map>
#include <vector>
namespace rw_compiled_binding_layout {
struct Layout {
    std::vector<uint32_t> owner_to_table,representatives;
};
template<class Record> Layout build(const Record* records,uint32_t count){
    struct Less {bool operator()(const Record* a,const Record* b)const noexcept{
        return std::memcmp(a,b,sizeof(Record))<0;
    }};
    std::map<const Record*,uint32_t,Less> exact;
    Layout out;out.owner_to_table.resize(count);out.representatives.reserve(count);
    for(uint32_t i=0;i<count;++i){
        const auto found=exact.emplace(records+i,static_cast<uint32_t>(out.representatives.size()));
        if(found.second)out.representatives.push_back(i);
        out.owner_to_table[i]=found.first->second;
    }
    return out;
}
}
