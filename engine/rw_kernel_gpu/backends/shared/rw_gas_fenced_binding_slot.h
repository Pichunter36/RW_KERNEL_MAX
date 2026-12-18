#pragma once
// S236 WB32: a single immutable, session-local resident binding. The renderer
// owns the command queue and supplies an actually confirmed completion value.
// This type does not submit work, authenticate content, or infer GPU completion.
#include <cstdint>
#include <memory>
#include <stdexcept>
namespace rw_gas_execution {
template<class Source,class Binding> class FencedBindingSlot {
 std::shared_ptr<const Source> source_;
 std::shared_ptr<const Binding> binding_;
 uint64_t fence_{};
 static void require(bool valid){if(!valid)throw std::runtime_error("RW_GAS_RESIDENCY_FENCE_REQUIRED_SESSION_REOPEN_REQUIRED");}
 void check(uint64_t completed)const{require(completed!=UINT64_MAX&&completed>=fence_);}
public:
 FencedBindingSlot()=default;
 FencedBindingSlot(const FencedBindingSlot&)=delete;
 FencedBindingSlot& operator=(const FencedBindingSlot&)=delete;
 bool occupied()const noexcept{return bool(binding_);}
 uint64_t last_fence()const noexcept{return fence_;}
 std::shared_ptr<const Binding> find(const std::shared_ptr<const Source>& source,uint64_t completed)const{
  check(completed);return source&&source==source_?binding_:nullptr;
 }
 // Retire only after the previous GPU use was confirmed. An older CPU
 // capture can remain alive independently, and may be staged again later.
 bool retire(uint64_t completed){
  check(completed);const bool was=occupied();binding_.reset();source_.reset();return was;
 }
 // Publish only AFTER the actual draw's fence. A candidate is retained by
 // the frame transaction before this point; uncertain submits never commit.
 void commit(const std::shared_ptr<const Source>& source,const std::shared_ptr<const Binding>& binding,uint64_t completed){
  check(completed);require(source&&binding&&completed>fence_&&(!occupied()||(source==source_&&binding==binding_)));
  source_=source;binding_=binding;fence_=completed;
 }
};
}
