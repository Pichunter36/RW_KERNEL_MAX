// Portable ABI assertions — no Windows SDK required.
#include "../../engine/rw_kernel_gpu/backends/dxr/rw_gpu_backend_abi.h"
#include <type_traits>
#include <cstddef>
#include <cstdio>
static_assert(sizeof(void*)==8,"RW_KERNEL_GPU composition C ABI requires 64-bit host");
static_assert(std::is_standard_layout<RwGpuCompositionAttachV3>::value,"POD ABI");
static_assert(std::is_trivially_copyable<RwGpuCompositionAttachV3>::value,"POD ABI");
static_assert(sizeof(RwGpuCompositionAttachV3)==40,"Attach v3 layout");
static_assert(offsetof(RwGpuCompositionAttachV3,session_id)==8,"session field offset");
static_assert(offsetof(RwGpuCompositionAttachV3,hwnd_value)==16,"HWND field offset");
static_assert(offsetof(RwGpuCompositionAttachV3,width)==24,"width field offset");
static_assert(offsetof(RwGpuCompositionAttachV3,flags)==32,"flags field offset");
static_assert(sizeof(RwGpuPersistentBatchRequestV2)==72,"v2 batch compatibility");
static_assert(sizeof(RwGpuRenderFrameResultV1)==288,"result ABI compatibility");
static_assert(offsetof(RwGpuCompositionVisualAttachV4,visual_value)==16,"v4 visual pointer field");
static_assert(offsetof(RwGpuCompositionVisualAttachV4,width)==24,"v4 width");
int main(){std::puts("[PASS] RW_GPU_COMPOSITION_V3_V4_POD_LAYOUT");}

static_assert(sizeof(RwGpuCompositionVisualAttachV4)==40,"RC12 v4 fixed-width layout");
