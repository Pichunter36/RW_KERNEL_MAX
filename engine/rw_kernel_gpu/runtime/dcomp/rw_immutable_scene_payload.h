#pragma once
// S196: immutable, byte-exact, copy-owned buffers shared across DComp snapshots.
// Inputs remain borrowed only during capture; no caller address is retained.
// This is storage identity, NOT mesh/asset semantic identity or a validation API.
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <limits>
#include <memory>
#include <stdexcept>
#include <type_traits>
#include <vector>

namespace rw_immutable_scene_payload {
struct Counters {
    uint64_t copied=0,reused=0;
    void add(size_t bytes,bool hit) noexcept {
        if(hit)reused+=uint64_t(bytes);else copied+=uint64_t(bytes);
    }
};
template<class T> class Buffer {
    static_assert(std::is_trivially_copyable<T>::value,"byte-exact payload requires trivial element");
    std::shared_ptr<const std::vector<T>> owned_;
public:
    size_t size() const noexcept {return owned_?owned_->size():0;}
    bool empty() const noexcept {return size()==0;}
    const T* data() const noexcept {return owned_?owned_->data():nullptr;}
    static Buffer capture(const T* source,size_t count,const Buffer* prior,Counters& counters){
        if(!count)return {};
        if(!source||count>(std::numeric_limits<size_t>::max)()/sizeof(T))
            throw std::invalid_argument("RW_MAT196_PAYLOAD_INPUT_INVALID");
        const size_t bytes=count*sizeof(T);
        if(prior&&prior->size()==count&&std::memcmp(prior->data(),source,bytes)==0){
            counters.add(bytes,true);return *prior;
        }
        auto storage=std::make_shared<std::vector<T>>(count);
        std::memcpy(storage->data(),source,bytes);
        Buffer result;result.owned_=std::move(storage);
        counters.add(bytes,false);return result;
    }
};
struct Mesh {
    Buffer<float> xyz;
    Buffer<uint32_t> triangles;
    static Mesh capture(const float* xyz,size_t xyz_count,const uint32_t* triangles,size_t index_count,
                        const Mesh* prior,Counters& counters){
        return {Buffer<float>::capture(xyz,xyz_count,prior?&prior->xyz:nullptr,counters),
                Buffer<uint32_t>::capture(triangles,index_count,prior?&prior->triangles:nullptr,counters)};
    }
};
struct Image {
    uint32_t width,height,mip_count;
    Buffer<uint8_t> bytes;
    static Image capture(uint32_t width,uint32_t height,uint32_t mip_count,
                         const uint8_t* bytes,size_t byte_count,const Image* prior,Counters& counters){
        const bool compatible=prior&&prior->width==width&&prior->height==height&&prior->mip_count==mip_count;
        return {width,height,mip_count,Buffer<uint8_t>::capture(bytes,byte_count,compatible?&prior->bytes:nullptr,counters)};
    }
};
} // namespace rw_immutable_scene_payload
