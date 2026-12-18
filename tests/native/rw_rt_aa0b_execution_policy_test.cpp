#include "../../engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_aa0b_execution_receipt.h"
#include <cassert>
#include <string_view>
int main(){
 using namespace rw_rt_aa0b;
 Receipt r{};assert(coherent(r));assert(std::string_view(status(r))=="NOT_INTERACTIVE");
 r.interactive=true;r.eligible=true;assert(std::string_view(status(r))=="DXIL_MISSING_FALLBACK");
 r.shaderLoaded=true;r.psoCreated=true;r.dispatchRecorded=true;
 r.outputSelected=true;r.copyRecorded=true;r.fenceCompleted=true;r.presentedFrames=1;
 assert(coherent(r));assert(std::string_view(status(r))=="PRESENT_COPY_FENCE_COMPLETED");
 r.psoCreated=false;assert(!coherent(r));assert(std::string_view(status(r))=="INVALID_RECEIPT");
}
