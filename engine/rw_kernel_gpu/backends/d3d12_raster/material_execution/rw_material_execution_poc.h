#pragma once
// III-A1.5a private probe contract, not production FFI/ABI or a scene wire.
#include "rw_material_execution_ids.h"
#include "../../shared/rw_gas_read.hlsli"
#include <array>
#include <cmath>
#include <cstdint>
#include <cstddef>
#include <cstring>
#include <vector>
namespace rw_material_execution_poc {
inline constexpr uint32_t max_records=RW_A15_MAX_RECORDS, max_programs=RW_A15_MAX_PROGRAMS, max_images=RW_A15_MAX_IMAGES, max_owners=RW_A15_MAX_OWNERS, none=0xffffffffu;
enum Op : uint32_t { literal=RW_A15_OP_LITERAL, sample=RW_A15_OP_SAMPLE, intersection=RW_A15_OP_INTERSECTION, product=RW_A15_OP_PRODUCT, unite=RW_A15_OP_UNION, difference=RW_A15_OP_DIFFERENCE, invert=RW_A15_OP_INVERT, exclusive=RW_A15_OP_XOR, add=RW_A15_OP_ADD, blend=RW_A15_OP_BLEND, multiply=RW_A15_OP_MULTIPLY, affine=RW_A15_OP_AFFINE, physical_ior=RW_A15_OP_PHYSICAL_IOR };
enum Kind : uint32_t { scalar=RW_A15_KIND_SCALAR, mask=RW_A15_KIND_MASK, color=RW_A15_KIND_COLOR, coat_ior=RW_A15_KIND_COAT_IOR, specular_ior=RW_A15_KIND_SPECULAR_IOR };
struct Instruction { uint32_t meta[8]; float data[8]; };
struct Span { uint32_t first,count; };
struct Query { uint32_t owner,mip; float u,v; };
static_assert(sizeof(Instruction)==64 && offsetof(Instruction,data)==32 && sizeof(Span)==8 && sizeof(Query)==16);
inline bool unit(float v) noexcept { return std::isfinite(v)&&v>=0.f&&v<=1.f; }
inline bool valid(const std::vector<Instruction>& records,const std::vector<Span>& spans,const std::vector<uint32_t>& owners,uint32_t images,bool context=false) noexcept {
    if(spans.empty()||spans.size()>max_programs||records.empty()||records.size()>max_records*max_programs||owners.empty()||owners.size()>max_owners||images>max_images)return false;
    size_t end=0;
    std::array<bool,max_programs> used{};
    for(auto owner:owners){if(owner>=spans.size())return false;used[owner]=true;}
    std::array<bool,max_images> image_used{};
    for(size_t p=0;p<spans.size();++p){
        const auto s=spans[p];if(!used[p]||s.first!=end||!s.count||s.count>max_records||s.count>records.size()-end)return false;
        for(uint32_t i=0;i<s.count;++i){
            const auto& r=records[s.first+i];const auto* m=r.meta;const auto* v=r.data;
            if(m[0]==13u&&context){bool zero=true;for(float x:r.data)zero=zero&&x==0.f;
                if(!rwGasInstructionValid(m[0],m[1],m[2],m[3],m[4],m[5],m[6],m[7],zero))return false;
                continue;
            }
            if(m[7]||m[0]>physical_ior)return false;
            if(m[0]==physical_ior){
                if((m[1]!=coat_ior&&m[1]!=specular_ior)||i+1u!=s.count||m[2]>=i||records[s.first+m[2]].meta[1]!=scalar||m[3]!=none||m[4]!=none||m[5]!=none||m[6]||!(v[0]>=1.f&&v[0]<=3.f&&v[1]>=1.f&&v[1]<=3.f))return false;
                for(uint32_t j=2;j<8;++j)if(v[j]!=0.f)return false;
                continue;
            }
            if(m[1]<scalar||m[1]>color)return false;
            if(m[0]==literal||m[0]==sample){
                if(m[2]!=none||m[3]!=none||m[4]!=none)return false;
                if(m[0]==literal){
                    if(m[5]!=none||m[6]||!unit(v[0])||!unit(v[1])||!unit(v[2])||(m[1]!=color&&(v[1]!=0||v[2]!=0)))return false;
                    for(uint32_t j=3;j<8;++j)if(v[j]!=0)return false;
                }else{
                    if(m[5]>=images||m[6]>2||!(v[0]>=1.f&&v[0]<=10000.f&&v[1]>=1.f&&v[1]<=10000.f)||!std::isfinite(v[2])||!std::isfinite(v[3])||std::abs(v[2]*v[2]+v[3]*v[3]-1.f)>1e-5f||!(std::abs(v[4])<=1.f&&std::abs(v[5])<=1.f)||v[6]!=0||v[7]!=0)return false;
                    image_used[m[5]]=true;
                }
            }else{
                if(m[5]!=none||m[6])return false;
                const auto is=[&](uint32_t j,uint32_t kind){return m[j]<i&&records[s.first+m[j]].meta[1]==kind;};
                if(m[0]==affine){
                    if(m[1]==mask||!is(2,m[1])||m[3]!=none||m[4]!=none||!std::isfinite(v[0])||!unit(v[1])||!(v[0]+v[1]>=-1e-7f&&v[0]+v[1]<=1.0000001f))return false;
                    for(uint32_t j=2;j<8;++j)if(v[j]!=0)return false;
                    continue;
                }
                for(float x:r.data)if(x!=0)return false;
                if(m[0]<=add){if(m[1]!=mask||!is(2,mask)||m[4]!=none||(m[0]==invert?m[3]!=none:!is(3,mask)))return false;}
                else if(m[1]==mask||!is(2,m[1])||!is(3,m[1])||(m[0]==blend?!is(4,mask):m[4]!=none))return false;
            }
        }
        end+=s.count;
    }
    if(end!=records.size())return false;
    for(uint32_t i=0;i<images;++i)if(!image_used[i])return false;
    return true;
}
}
