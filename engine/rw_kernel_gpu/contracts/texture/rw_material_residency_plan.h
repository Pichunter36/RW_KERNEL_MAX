#pragma once
#include <vector>
#include <cstdint>
#include <cstddef>
// Match distinct immutable image identities; each previous allocation moves at most once.
namespace rw_material_residency_plan {
template<class T,class Equal> std::vector<uint32_t> match(const std::vector<T>& previous,const std::vector<T>& next,Equal equal){
    std::vector<uint32_t> result(next.size(),UINT32_MAX);std::vector<bool> used(previous.size());
    for(size_t i=0;i<next.size();++i)for(size_t j=0;j<previous.size();++j)if(!used[j]&&equal(previous[j],next[i])){result[i]=static_cast<uint32_t>(j);used[j]=true;break;}
    return result;
}
}
