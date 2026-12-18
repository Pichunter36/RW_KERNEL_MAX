#pragma once
// R8-RC63 / VS4-AA1D-A: transactional identity for private GPU HDR/depth history.
// Pure C++17; no D3D12/Wry/Rust dependencies. No color blending or reprojection.
#include <cstdint>
#include <optional>
namespace rw_raster_temporal_history {
struct Identity {
  uint64_t host_sequence=0,viewport_epoch=0,scene_revision=0;
  uint64_t frame_sequence=0,completed_fence=0;
  uint32_t width=0,height=0,mode=0;
};
enum class Settlement {Committed,Rejected,Mismatch};
class Ledger {
  std::optional<Identity> accepted_,pending_;
 public:
  const std::optional<Identity>& accepted() const noexcept{return accepted_;}
  const std::optional<Identity>& pending() const noexcept{return pending_;}
  void invalidate() noexcept {accepted_.reset();pending_.reset();}
  // An unacknowledged previous frame cannot be consumed as history. Reset flag,
  // mode/viewport/extent changes invalidate accepted history without losing
  // the opportunity to stage the *current* GPU frame.
  void stage(Identity id,bool reset) noexcept {
    if(!id.viewport_epoch||
       !id.frame_sequence||!id.completed_fence||!id.width||!id.height||!id.mode){
      invalidate();return;
    }
    if(pending_||reset||(accepted_ &&
        (accepted_->viewport_epoch>id.viewport_epoch||
         accepted_->width!=id.width||accepted_->height!=id.height||
         accepted_->mode!=id.mode||accepted_->host_sequence>=id.host_sequence)))
      accepted_.reset();
    pending_=id;
  }
  Settlement settle(const Identity& receipt,bool approve) noexcept {
    if(!pending_||receipt.host_sequence!=pending_->host_sequence||
       receipt.viewport_epoch!=pending_->viewport_epoch||
       receipt.scene_revision!=pending_->scene_revision||
       receipt.width!=pending_->width||receipt.height!=pending_->height||
       receipt.mode!=pending_->mode||receipt.frame_sequence<pending_->frame_sequence||
       receipt.completed_fence<pending_->completed_fence)return Settlement::Mismatch;
    if(!approve){invalidate();return Settlement::Rejected;}
    accepted_=receipt;pending_.reset();return Settlement::Committed;
  }
  // JS can advance epoch during an asynchronous ACK. Never damage a newer frame.
  bool invalidate_accepted(uint64_t exact_host_sequence) noexcept {
    if(pending_||!accepted_||accepted_->host_sequence!=exact_host_sequence)return false;
    accepted_.reset();return true;
  }
};
} // namespace rw_raster_temporal_history
