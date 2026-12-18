// RC17 production DLL: one process, one DocumentState, one DirectComposition tree.
// Reuses the RC15 hardware-accepted composition implementation verbatim,
// switches only the document transport from child pipes to in-process C ABI.
#define RW_RC17_IN_PROCESS 1
#define RW_RC17_BUILD_DLL 1
#include "../../tests/rw_gpu_webview2_editor_host_rust_windows.cpp"
