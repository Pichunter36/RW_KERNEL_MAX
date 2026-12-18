#pragma once
#include "rw_raster_base_color_texture.h"
#include <stdexcept>
#include <utility>
// S194: exact, owned image identity independent of optical/mapping records.
// The current native packet budget is 96 MiB; retain at most one packet.
// Keep live and FINAL domains distinct, including their descriptor counts.
namespace rw_material_image_residency {
class Key {
    struct Image {
        uint32_t width,height,mips;
        std::vector<uint8_t> bytes;
        bool matches(const RwRasterBaseColorImageV1& src) const noexcept {
            return width==src.width&&height==src.height&&mips==src.mip_count&&
                bytes.size()==src.byte_count&&src.bytes&&
                std::memcmp(bytes.data(),src.bytes,bytes.size())==0;
        }
    };
    std::vector<Image> images_;
    uint32_t instances_=0;
    bool final_=false;
public:
    bool matches(const RwRasterMaterialSetV7& src,bool finalReference) const noexcept {
        if(images_.empty()||!src.images||images_.size()!=src.image_count||
           instances_!=src.instance_count||final_!=finalReference)return false;
        for(size_t i=0;i<images_.size();++i)if(!images_[i].matches(src.images[i]))return false;
        return true;
    }
    void reset() noexcept {std::vector<Image>().swap(images_);instances_=0;final_=false;}
    // Caller resets the retired key before capture and publishes ready only
    // after the upload fence and descriptor heap creation succeed.
    void capture(const RwRasterMaterialSetV7& src,bool finalReference) {
        if(!rw_base_color::valid(src,src.instance_count))throw std::runtime_error("RW_MAT194_IMAGE_KEY_INVALID");
        std::vector<Image> next;next.reserve(src.image_count);
        for(uint32_t i=0;i<src.image_count;++i){const auto& s=src.images[i];
            if(!rw_base_color::texels_valid(s))throw std::runtime_error("RW_MAT194_IMAGE_KEY_TEXELS_INVALID");
            next.push_back({s.width,s.height,s.mip_count,std::vector<uint8_t>(s.bytes,s.bytes+size_t(s.byte_count))});
        }
        images_=std::move(next);instances_=src.instance_count;final_=finalReference;
    }
};
}
