#pragma once
// Fixed storage; caller serializes access. No allocation, I/O or waiting.
#include <array>
#include <cstddef>
#include <cstdint>
namespace rw_gpu_telemetry {
template<class T,size_t N> class Ring {
    static_assert(N>0,"telemetry ring capacity");
    std::array<T,N> rows_{};size_t head_=0,size_=0;
public:
    bool push(const T& value) noexcept {
        if(size_==N)return false;
        rows_[(head_+size_)%N]=value;++size_;return true;
    }
    const T* front()const noexcept{return size_?&rows_[head_]:nullptr;}
    bool pop(T& value) noexcept {
        if(!size_)return false;
        value=rows_[head_];head_=(head_+1)%N;--size_;return true;
    }
    size_t size()const noexcept{return size_;}
};
// Priority reservation: a burst of ordinary receipts cannot exhaust the error
// lane. Drain by accepted sequence to retain local chronological correlation.
template<class T,size_t Normal,size_t Priority> class Queue {
    struct Item{uint64_t sequence=0;T value{};};
    Ring<Item,Normal> normal_;Ring<Item,Priority> priority_;uint64_t sequence_=0;
public:
    bool push(const T& value,bool priority) noexcept {
        const Item item{++sequence_,value};
        return priority?priority_.push(item):normal_.push(item);
    }
    bool pop(T& value) noexcept {
        const auto* a=normal_.front();const auto* b=priority_.front();
        if(!a&&!b)return false;
        Item item{};
        if(b&&(!a||b->sequence<a->sequence))priority_.pop(item);else normal_.pop(item);
        value=item.value;return true;
    }
    size_t size()const noexcept{return normal_.size()+priority_.size();}
};
}
