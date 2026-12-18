#pragma once
#include "../../backends/d3d12_raster/rw_raster_base_color_texture.h"
#include <stdexcept>
#include <utility>
// Preview renders unrelated library materials through one native session. A
// scene revision must identify the actual immutable upload, not the preview
// mesh or number of slots. Compare exact bytes (including deterministic
// padding); retain only the previous upload. Mapping-only edits reuse images.
namespace rw08_preview {
class TextureRevision {
    struct Image {
        uint32_t width,height,mips;
        std::vector<uint8_t> bytes;
        bool matches(const RwRasterBaseColorImageV1& src) const {
            return width==src.width&&height==src.height&&mips==src.mip_count&&
                bytes.size()==src.byte_count&&std::memcmp(bytes.data(),src.bytes,bytes.size())==0;
        }
    };
    std::vector<Image> images_;
    uint64_t revision_=1;
public:
    template<class Set> uint64_t update(const Set* src){
        if(src&&!rw_base_color::valid(*src,1))throw std::runtime_error("RW_MAT149_PREVIEW_TEXTURE_SET_INVALID");
        const size_t count=src?src->image_count:0;
        bool same=images_.size()==count;
        if(same)for(size_t i=0;i<count;++i)if(!images_[i].matches(src->images[i])){same=false;break;}
        if(same)return revision_;
        if(revision_==UINT64_MAX)throw std::runtime_error("RW_MAT149_PREVIEW_REVISION_EXHAUSTED");
        std::vector<Image> next;next.reserve(count);
        for(size_t i=0;i<count;++i){const auto& s=src->images[i];
            next.push_back({s.width,s.height,s.mip_count,std::vector<uint8_t>(s.bytes,s.bytes+size_t(s.byte_count))});}
        images_=std::move(next);return ++revision_;
    }
    uint64_t update(std::nullptr_t){return update(static_cast<const RwRasterMaterialSetV7*>(nullptr));}
    void reset() noexcept {images_.clear();revision_=1;}
};
}
