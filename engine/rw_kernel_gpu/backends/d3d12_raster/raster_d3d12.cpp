// RW_KERNEL_GPU 0.8 / I2 — standalone hardware D3D12 raster provider.
// No RW_KERNEL, MAX, Tauri/Wry/WebGL or second DXR renderer. No production CPU readback.
// This first slice renders an independent offscreen GPU surface, NOT the MAX viewport.
#define RW_RASTER_BUILD
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include "rw_raster_backend_abi.h"
#include "rw_gas_reflection_aov.h"
#include "typed_texture/rw_d3d12_artifact_stage.h"
#include "../../runtime/dcomp/rw_final_material_policy.h"
#include "../../runtime/dcomp/rw_owned_regional_material.h"
#include "rw_raster_matrix.h"
#include "rw_raster_overlay_math.h"
#include "rw_raster_autosmooth.h"
#include "rw_authored_uv_cache.h"
#include "rw_authored_raster_frames.h"
#include "rw_authored_uv_route.h"
#include "rw_beauty_reflection_maps.h"
#include "rw_beauty_reflection_cache.h"
#include "rw_raster_material_records.h"
#include "material_execution/rw_material_execution_d3d12.h"
#include "rw_material_repeat_axes_v8.h"
#include "rw_material_image_residency.h"
#include "../../contracts/texture/rw_material_residency_plan.h"
#include "rw_raster_mesh_snapshot.h"
#include "rw_raster_facing_policy.h"
#include "rw_raster_temporal_foundation.h"
#include "rw_raster_temporal_metadata.h"
#include "rw_raster_temporal_velocity.h"
#include "rw_raster_temporal_jitter.h"
#include "rw_raster_rt_dlaa_input_contract.h"
#include "rw_raster_temporal_history.h"
#include "rw_raster_temporal_reprojection.h"
#include "rw_raster_reflection_budget.h"
#include "rw_raster_grid_policy.h"
#include "rw_raster_shadow_camera.h"
#include "rw_raster_unified_rt.h"
#include "rw_material_hit_provenance.h"
#include "rw_compiled_binding_layout.h"
#include "rw_raster_unified_ray.h"
#include "rw_raster_rt3d_diagnostic.h"
#include "../shared/rw_gas_execution_d3d12.h"
#include "../shared/rw_gas_fenced_binding_slot.h"
#include "../rt_beauty/rt1b_shared_device.h"
#include "../rt_beauty/rt_rr_validity_stats.h"
#include "rw_s20f0b_memory_telemetry.h"
#include "rw_raster_nvidia_streamline.h"
#include "../rt_beauty/rt_canonical_init_policy.h"
#include "rw_gpu_recording_transaction.h"
#include "../../runtime/rw_gpu_runtime_log.h"
#include "rw_rr_temporal_capture.h"
#include "rw_raster_nvidia_background.h"
#include "rw_raster_nvidia_dlaa_contract.h"
#include "rw_raster_nvidia_camera.h"
#include "rw_raster_rt_dlaa_stability.h"
#include <windows.h>
#include <wrl/client.h>
#include <d3d12.h>
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
#include <d3d12sdklayers.h>
#endif
#include <dxgi1_6.h>
#include <d3dcompiler.h>
#include <array>
#include <chrono>
#include <algorithm>
#include <climits>
#include <utility>
#include <atomic>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <cstdio>
#include <filesystem>
#include <fstream>
#include <iterator>
#include <iomanip>
#include <limits>
#include <memory>
#include <optional>
#include <mutex>
#include <stdexcept>
#include <string>
#include <unordered_map>
#include <vector>

namespace {
using Microsoft::WRL::ComPtr;
namespace fs = std::filesystem;
constexpr uint32_t kCapabilities = RW_RASTER_CAP_SOLID | RW_RASTER_CAP_TRIANGLE_WIRE | RW_RASTER_CAP_DEPTH |
    RW_RASTER_CAP_NATIVE_STROKE_OVERLAY | RW_RASTER_CAP_NATIVE_GIZMO |
    RW_RASTER_CAP_SOLID_TRIANGLE_WIRE | RW_RASTER_CAP_CREASE_EDGES | RW_RASTER_CAP_HIDDEN_LINE |
    RW_RASTER_CAP_TRANSPARENT | RW_RASTER_CAP_CLAY | RW_RASTER_CAP_BEAUTY_STUDIO;
constexpr uint64_t kPixelBudget = 16'777'216ULL;
constexpr uint64_t kTriangleBudget = 2'000'000ULL;
// S158: Beauty b0 ends at cameraPosition.w (map-set enable). All map
// parameters now reside in the structured t7 record. One SRV table and
// root CBV b1: total 56+1+2 = 59 DWORD, with 5 DWORD spare.
constexpr UINT kBeautyRootConstantDwords=rw_raster_material_records::root_constant_dwords;
constexpr UINT kBeautyRootSrvDwords=4u;
constexpr uint32_t kShadowMapSize=2048u;
constexpr UINT kEnvironmentRotationConstantIndex=46u; // beautyRim.z
static_assert(kBeautyRootConstantDwords+kBeautyRootSrvDwords<=64u,
              "RW_RASTER_BEAUTY_ROOT_SIGNATURE_BUDGET");
static_assert(kEnvironmentRotationConstantIndex<kBeautyRootConstantDwords,
              "RW_RASTER_ENVIRONMENT_ROTATION_OUTSIDE_ROOT_CONSTANTS");

void check(HRESULT hr,const char* where) {
    if(FAILED(hr)) {
        char buffer[180]{};
        std::snprintf(buffer,sizeof(buffer),"%s failed HRESULT=0x%08X",where,(unsigned)hr);
        throw std::runtime_error(buffer);
    }
}
void diag(char output[128],const char* message) noexcept {
    if(!output)return;
    std::snprintf(output,128,"%.127s",message ? message : "UNKNOWN");
}
D3D12_HEAP_PROPERTIES heap(D3D12_HEAP_TYPE type) {
    D3D12_HEAP_PROPERTIES prop{};
    prop.Type=type;
    prop.CPUPageProperty=D3D12_CPU_PAGE_PROPERTY_UNKNOWN;
    prop.MemoryPoolPreference=D3D12_MEMORY_POOL_UNKNOWN;
    prop.CreationNodeMask=1;
    prop.VisibleNodeMask=1;
    return prop;
}
D3D12_RESOURCE_DESC buffer_desc(uint64_t bytes) {
    D3D12_RESOURCE_DESC desc{};
    desc.Dimension=D3D12_RESOURCE_DIMENSION_BUFFER;
    desc.Width=bytes;
    desc.Height=1;
    desc.DepthOrArraySize=1;
    desc.MipLevels=1;
    desc.Format=DXGI_FORMAT_UNKNOWN;
    desc.SampleDesc.Count=1;
    desc.Layout=D3D12_TEXTURE_LAYOUT_ROW_MAJOR;
    return desc;
}
D3D12_RESOURCE_DESC texture_desc(uint32_t width,uint32_t height,DXGI_FORMAT format,D3D12_RESOURCE_FLAGS flags) {
    D3D12_RESOURCE_DESC desc{};
    desc.Dimension=D3D12_RESOURCE_DIMENSION_TEXTURE2D;
    desc.Width=width;
    desc.Height=height;
    desc.DepthOrArraySize=1;
    desc.MipLevels=1;
    desc.Format=format;
    desc.SampleDesc.Count=1;
    desc.Layout=D3D12_TEXTURE_LAYOUT_UNKNOWN;
    desc.Flags=flags;
    return desc;
}
std::vector<uint8_t> shader(const fs::path& path) {
    std::ifstream in(path,std::ios::binary);
    if(!in)throw std::runtime_error("RW_RASTER_SHADER_NOT_FOUND");
    std::vector<uint8_t> bytes(std::istreambuf_iterator<char>{in},std::istreambuf_iterator<char>{});
    if(bytes.empty())throw std::runtime_error("RW_RASTER_SHADER_EMPTY");
    return bytes;
}
// RT_AA_0A-HF1: the edge pass is not a prerequisite for an RT3D session.
// Probe its staged DXIL in BOTH startup paths (legacy opt-in and RT5-B lazy).
// If absent, preserve RELAX and the 2.5D motion baseline without edge AA.
std::vector<uint8_t> optional_rt_edge_aa(const fs::path& path) {
    std::error_code ec;
    if(!fs::is_regular_file(path,ec)||ec){
        std::fputs("[WARN] RW_RT_AA0_DXIL_UNAVAILABLE; edge AA disabled; RT3D retained\n",stderr);
        return {};
    }
    return shader(path); // present but unreadable/corrupt is an actual release error
}
// RT_AA_0C.2-HF1: preserve hardware-only selection, but carry the actual
// D3D12CreateDevice rejection back through the existing 128-byte native
// diagnostic. Earlier versions discarded every HRESULT and left only the
// ambiguous _UNAVAILABLE label, even before any AA/DXR shader was loaded.
ComPtr<ID3D12Device> create_hardware_device() {
    ComPtr<IDXGIFactory4> factory;
    check(CreateDXGIFactory1(IID_PPV_ARGS(factory.GetAddressOf())),"CreateDXGIFactory1");
    ComPtr<ID3D12Device> device;
    unsigned hardware_count=0u, software_count=0u, device_failures=0u;
    HRESULT last_failure=S_OK;
    UINT last_vendor=0u, last_device=0u;
    for(UINT i=0;;++i) {
        ComPtr<IDXGIAdapter1> adapter;
        const HRESULT found=factory->EnumAdapters1(i,adapter.GetAddressOf());
        if(found==DXGI_ERROR_NOT_FOUND)break;
        check(found,"EnumAdapters1");
        DXGI_ADAPTER_DESC1 info{};
        check(adapter->GetDesc1(&info),"GetDesc1");
        if(info.Flags & DXGI_ADAPTER_FLAG_SOFTWARE){++software_count;continue;}
        ++hardware_count;
        const HRESULT hr=D3D12CreateDevice(adapter.Get(),D3D_FEATURE_LEVEL_11_0,
                                           IID_PPV_ARGS(device.GetAddressOf()));
        if(SUCCEEDED(hr))return device;
        // The next adapter must start with a null output pointer.
        device.Reset();
        ++device_failures;
        last_failure=hr;
        last_vendor=info.VendorId;
        last_device=info.DeviceId;
        char line[192]{};
        std::snprintf(line,sizeof(line),
            "[WARN] RW_RASTER_D3D12_DEVICE_REJECTED:index=%u:vendor=0x%04X:device=0x%04X:hr=0x%08X\n",
            unsigned(i),unsigned(info.VendorId),unsigned(info.DeviceId),unsigned(hr));
        rw_gpu_runtime_log::write("raster","%s",line);
        OutputDebugStringA(line);
    }
    // At most 127 characters: survives raster -> host -> DCOMP -> Rust.
    char diagnostic[128]{};
    std::snprintf(diagnostic,sizeof(diagnostic),
        "RW_RASTER_HARDWARE_D3D12_UNAVAILABLE:hw=%u:sw=%u:fail=%u:hr=0x%08X:vid=0x%04X:did=0x%04X",
        hardware_count,software_count,device_failures,
        unsigned(last_failure),unsigned(last_vendor),unsigned(last_device));
    throw std::runtime_error(diagnostic);
}
// RC54-HF2: read only at native GPU session initialization. Diagnostic
// isolation is opt-in and does not change any public ABI / persistent settings.
// Fail closed on a misspelled mode instead of silently displaying the baseline.
uint32_t primary_hdri_diagnostic_variant() {
    wchar_t value[32]{};
    const DWORD length=GetEnvironmentVariableW(L"RW_HDRI_DIAG",value,32u);
    if(length==0u)return 0u;
    if(length>=32u)throw std::runtime_error("RW_RASTER_HDRI_DIAG_INVALID");
    const std::wstring mode(value);
    if(mode==L"OFF")return 0u;
    if(mode==L"CONSTANT")return 1u;
    if(mode==L"DIFFUSE")return 2u;
    if(mode==L"SPECULAR")return 3u;
    if(mode==L"FINITE")return 4u;
    if(mode==L"SPEC_CONST")return 5u;
    if(mode==L"MIP4")return 6u;
    if(mode==L"MIP8")return 7u;
    if(mode==L"F0_CONST")return 8u;
    if(mode==L"FIXED_NV")return 9u;
    if(mode==L"FACING_MAP")return 10u;
    if(mode==L"CENTROID")return 11u;
    if(mode==L"SAMPLE4")return 12u;
    if(mode==L"ABS_NV")return 13u;
    if(mode==L"GEO_NV")return 14u;
    if(mode==L"FACE_CLASS")return 15u;
    if(mode==L"LEGACY_NV")return 16u;
    if(mode==L"CULL_FRONT")return 17u;
    if(mode==L"CULL_BACK")return 18u;
    if(mode==L"FACE_PROBE")return 19u;
    if(mode==L"LEGACY_FACING")return 20u; // full HDRI, no production closed-solid culling
    throw std::runtime_error("RW_RASTER_HDRI_DIAG_INVALID");
}
const wchar_t* primary_hdri_diagnostic_shader(uint32_t variant) {
    switch(variant){
        case 1u:return L"rw_raster_beauty_hdr_diag_constant.dxil";
        case 2u:return L"rw_raster_beauty_hdr_diag_diffuse.dxil";
        case 3u:return L"rw_raster_beauty_hdr_diag_specular.dxil";
        case 4u:return L"rw_raster_beauty_hdr_diag_finite.dxil";
        case 5u:return L"rw_raster_beauty_hdr_diag_spec_const.dxil";
        case 6u:return L"rw_raster_beauty_hdr_diag_mip4.dxil";
        case 7u:return L"rw_raster_beauty_hdr_diag_mip8.dxil";
        case 8u:return L"rw_raster_beauty_hdr_diag_f0_const.dxil";
        case 9u:return L"rw_raster_beauty_hdr_diag_fixed_nv.dxil";
        case 10u:return L"rw_raster_beauty_hdr_diag_facing_map.dxil";
        // CENTROID/SAMPLE4 use standard SPEC_CONST for their 1x fallback.
        case 11u:case 12u:return L"rw_raster_beauty_hdr_diag_spec_const.dxil";
        case 13u:return L"rw_raster_beauty_hdr_diag_abs_nv.dxil";
        case 14u:return L"rw_raster_beauty_hdr_diag_geo_nv.dxil";
        case 15u:return L"rw_raster_beauty_hdr_diag_face_class.dxil";
        case 16u:return L"rw_raster_beauty_hdr_diag_legacy_nv.dxil";
        case 19u:return L"rw_raster_beauty_hdr_diag_face_probe.dxil";
        default:throw std::runtime_error("RW_RASTER_HDRI_DIAG_INVALID");
    }
}
ComPtr<ID3D12Resource> upload(ID3D12Device* dev,const void* bytes,uint64_t count) {
    if(!bytes||!count)throw std::runtime_error("RW_RASTER_UPLOAD_INVALID");
    ComPtr<ID3D12Resource> resource;
    const auto hp=heap(D3D12_HEAP_TYPE_UPLOAD);
    const auto desc=buffer_desc(count);
    check(dev->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&desc,
        D3D12_RESOURCE_STATE_GENERIC_READ,nullptr,IID_PPV_ARGS(resource.GetAddressOf())),"CreateUpload");
    void* mapped=nullptr;
    check(resource->Map(0,nullptr,&mapped),"MapUpload");
    std::memcpy(mapped,bytes,static_cast<size_t>(count));
    resource->Unmap(0,nullptr);
    return resource;
}
struct UploadedMesh {
    ComPtr<ID3D12Resource> vertices,indices;
    D3D12_VERTEX_BUFFER_VIEW vb{};
    D3D12_INDEX_BUFFER_VIEW ib{};
    uint32_t index_count=0;
    bool closed_outward=false; // derived working-only mesh property; no ABI growth
};
struct FrameLease {
    ComPtr<ID3D12Resource> texture;
    HANDLE texture_handle=nullptr, fence_handle=nullptr;
    ~FrameLease(){if(texture_handle)CloseHandle(texture_handle);if(fence_handle)CloseHandle(fence_handle);}
};
// Private synchronous workbench ingress. The snapshot pins the exact native
// draw; the borrowed witness is used only while publishing the frame.
struct GasDrawContext {
    std::shared_ptr<const rw_gas_execution::Snapshot> source;
    std::vector<rw_regional_material_plan::InstanceRow> rows;
    std::vector<rw_regional_material_plan::Span> spans;
    std::vector<rw_immutable_scene_payload::Mesh> geometry;
    rw_gas_execution::ScenePin pin;
    std::vector<std::string> instance_uids,mesh_uids;
};
struct GasFrame {
    std::shared_ptr<const rw_gas_execution::d3d12::Binding> binding;
    ComPtr<ID3D12DescriptorHeap> descriptors,dxr_staging,reflection_staging;
    ComPtr<ID3D12Resource> reflection_surfaces,reflection_normals,reflection_offsets,reflection_corners,reflection_materials;
    ComPtr<ID3D12Resource> draw_cb,disabled_maps,shadow_cb,ibl,shadow;
    std::vector<UploadedMesh> meshes;
};
struct Session {
    uint64_t diagnostic_session_id=0; // S206: process-local log correlation only
    std::mutex mutex;
    ComPtr<ID3D12Device> device;
    rw_raster_nvidia::Bridge nvidia_streamline; // SDK bound to this very D3D12 device
    bool nvidia_dlaa_requested=false;
    bool nvidia_dlaa_execute=false; // SDK execution enabled at launch; UI selects it per Beauty frame
    bool nvidia_present_manually_attested=false; // NOT runtime proof of presentCommon
    bool nvidia_dlaa_frame_output=false;
    bool nvidia_sr_frame_output=false; // Quality SR evaluated, GPU fence completed after submit
    bool rr1d_frame_output=false,rr1e_last_active=false,rr_runtime_failed=false;
    bool rr_recording_started=false;
    uint32_t rr1d_last_quality=~0u,rr1d_last_width=0u,rr1d_last_height=0u;
    bool nvidia_proxy_present_observed=false; // previous real DComp proxy Present, NOT presentCommon debug proof
    bool nvidia_sr_frame_log=false;
    bool nvidia_dlaa_frame_log=false; // exclusively a completed SDK GPU frame
    bool nvidia_dlaa_qa_telemetry=false; // RC75-HF5 receipts per QA frame, not production
    uint32_t nvidia_dlaa_qa_completed=0; // RC75-HF6 bounded post-fence evidence: 1, 8, 24
    std::optional<rw_raster_nvidia::FrameDecision> nvidia_last_frame_decision;
    ComPtr<ID3D12Resource> nvidia_dlaa_output; // native 1x RGBA16F UAV / SRV
    rw_raster_nvidia::DlaaGate nvidia_dlaa_gate=rw_raster_nvidia::DlaaGate::NotRequested;
    bool nvidia_dlaa_gate_logged=false;
    std::optional<rw_raster_nvidia::CameraState> staged_dlaa_camera;
    std::optional<rw_raster_nvidia::CameraState> prepared_dlaa_camera;
    bool dlaa_camera_failure_logged=false;
    ComPtr<ID3D12CommandQueue> queue;
    // VS3-C2B0: only the raster session creates device/queue and submits work.
    rw_raster_unified_rt::RtScene unified_rt;
    // Keep AS uploads/targets alive across an uncertain submit; only a
    // confirmed fence or a successfully discarded unsent list retires them.
    std::optional<rw_raster_unified_rt::StagedScene> rt_pending_stage;
    rw_raster_unified_ray::RayQuery unified_ray;
    rw_rt1b::SharedIntegrator rt1b;
    rw_s20f0b::Reporter s20f0b_memory; // read-only; opt-in JSON after the existing frame fence
    bool aa0b_log_seen=false;
    uint32_t aa0b_previous_status=~0u;
    bool rt1b_experimental=false; // private opt-in, never in production by default
    bool rt2_experimental=false; // alternative RT2 physically based shader, same borrowed device
    bool rt2b_experimental=false; // alias HDR + layered clearcoat, private GPU-only opt-in
    bool rt3b_experimental=false; // extra GPU AOV textures, private probe; no NRD execution
    bool rt3c2_experimental=false; // accepted front-end AOV only
    bool rt3c2b_experimental=false; // optional private NRD GPU bridge; no editor ABI
    bool rt3d_experimental=false; // session capability initialized at OPEN
    bool rt3d_selected=false; // RT5-A: explicit mode selection, independent from env
    bool rt_mode_explicit=false; // preserve direct RT3D smoke clients that only use env
    bool rt5b_lazy_failed=false; // failed initialization is terminal for this session
    std::string rt5b_lazy_diagnostic; // report exact failure; Raster remains viable
    ComPtr<ID3D12CommandAllocator> allocator;
    ComPtr<ID3D12GraphicsCommandList> list;
    // S20F38: an exception during prepare can abandon a still-recording list.
    // The next ResetAllocator must not hide that FIRST error with E_FAIL.
    bool command_list_recording=false;
    rw_gpu_recording::Transaction recording_transaction;
    // TX.5B.1 transient upload proof only. Retained on uncertain submission.
    rw_typed_texture::d3d12::UploadResult artifact_probe_pending;
    ComPtr<ID3D12DescriptorHeap> artifact_probe_heap;
    ComPtr<ID3D12Fence> fence;
    ComPtr<ID3D12RootSignature> root;
    std::array<ComPtr<ID3D12PipelineState>,3> pso;
    ComPtr<ID3D12PipelineState> solid_wire_pso; // depth-tested, depth-read-only triangle edges
    ComPtr<ID3D12PipelineState> technical_depth_pso; // depth write WITHOUT color for Hidden Line
    std::array<ComPtr<ID3D12PipelineState>,3> working_pso; // X-Ray, Ghost, Clay
    ComPtr<ID3D12RootSignature> beauty_root;
    ComPtr<ID3D12PipelineState> beauty_pso;
    // RC52: Beauty-only linear FP16 MRT; technical/working material modes retain SDR.
    ComPtr<ID3D12PipelineState> beauty_hdr_pso,msaa_beauty_hdr_pso;
    ComPtr<ID3D12RootSignature> gas_raster_root;
    std::array<ComPtr<ID3D12PipelineState>,3> gas_raster_pso; // none/front/back
    // Keep every contextual draw-owned resource until the common fence or
    // a confirmed discard. Uncertain submit poisons the existing Session.
    std::unique_ptr<GasFrame> gas_frame;
    rw_gas_execution::FencedBindingSlot<rw_gas_execution::Snapshot,rw_gas_execution::d3d12::Binding> gas_resident;
    bool gas_frame_reused=false;
    bool gas_recording_uncertain=false;
    // HF2-I: same primary HDR shader, selectively cull hidden faces on
    // topologically proven outward-oriented solids (incl. mirrored instances).
    ComPtr<ID3D12PipelineState> closed_front_hdr_pso,closed_back_hdr_pso;
    ComPtr<ID3D12PipelineState> msaa_closed_front_hdr_pso,msaa_closed_back_hdr_pso;
    // Only created when RW_HDRI_DIAG explicitly requests a diagnostic variant.
    ComPtr<ID3D12PipelineState> hdri_diag_hdr_pso,hdri_diag_msaa_hdr_pso;
    uint32_t hdri_diag_variant=0u;
    ComPtr<ID3D12Resource> beauty_hdr,beauty_normals,beauty_hdr_msaa,beauty_normals_msaa;
    ComPtr<ID3D12Resource> gas_reflection_frames,gas_reflection_weights;
    // VS4-AA1C/RC60: 1x native velocity is a private, opt-in GPU target.
    ComPtr<ID3D12RootSignature> velocity_root;
    std::array<ComPtr<ID3D12PipelineState>,3> velocity_pso; // None, Front, Back
    ComPtr<ID3D12Resource> velocity_target; // 1x resolved R16G16_FLOAT (diagnostic)
    // RC62 AA1C-C: 4x velocity follows the exact primary MSAA depth samples.
    ComPtr<ID3D12Resource> velocity_msaa,velocity_coverage;
    std::array<ComPtr<ID3D12PipelineState>,3> velocity_msaa_pso;
    ComPtr<ID3D12RootSignature> velocity_resolve_root;
    ComPtr<ID3D12PipelineState> velocity_resolve_pso;
    ComPtr<ID3D12DescriptorHeap> velocity_resolve_srv_heap;

    bool msaa_hdr_supported=false;
    ComPtr<ID3D12PipelineState> shadow_depth_pso;
    ComPtr<ID3D12Resource> shadow_depth;
    ComPtr<ID3D12DescriptorHeap> shadow_dsv_heap,beauty_resource_heap,beauty_common_cpu_heap;
    // Strong refs prevent pointer ABA between exact descriptor identities.
    ComPtr<ID3D12Resource> beauty_bound_ibl,beauty_bound_shadow;
    uint64_t beauty_common_generation=0,compiled_common_generation=0;
    rw_compiled_binding_layout::Layout compiled_table_layout;
    uint32_t perf_compiled_record_upload=0,perf_compiled_table_writes=0,perf_common_copies=0;
    // MAT-1H.1 owned on the existing session. Retain uploads on uncertain
    // submission; release only after the common fence or session teardown.
    std::vector<ComPtr<ID3D12Resource>> base_color_images,base_color_uploads;
    ComPtr<ID3D12DescriptorHeap> base_color_heap;
    uint64_t base_color_revision=0,base_color_logged_revision=UINT64_MAX;
    uint64_t reflection_map_logged_revision=UINT64_MAX;
    bool reflection_map_logged_active=false;
    // S158: same immutable record buffer for primary and reflected Beauty.
    // Exact bytes, not scene revision, control reuse; frame fence owns lifetime.
    ComPtr<ID3D12Resource> material_record_buffer,reflection_cached_corner,dynamic_material_buffer,primary_property_index_buffer;
    ComPtr<ID3D12Resource> empty_index_buffer,empty_dynamic_buffer;
    std::vector<uint8_t> primary_property_index_bytes;
    std::vector<uint32_t> dynamic_material_words;
    rw_material_repeat_axes::ExecutionKey material_record_key;
    rw_material_image_residency::Key base_color_image_key;
    uint64_t reflection_cached_corner_count=0;
    uint32_t reflection_cache_last_flags=UINT32_MAX,material_record_last_flags=UINT32_MAX;
    bool base_color_ready=false,base_color_final_reference=false;
    struct CompiledImageIdentity {std::array<uint8_t,64> hash;uint32_t width,height,mips,format;};
    std::vector<CompiledImageIdentity> compiled_image_keys;
    uint32_t compiled_instance_count=0;
    bool resident_preview_session=false;
    uint64_t compiled_resident_token=0;
    bool compiled_resident_final=false;
    uint64_t compiled_rt_binding_generation=0,compiled_rt_binding_serial=0;
    uint64_t perf_resident_frames=0;
    ComPtr<ID3D12Resource> preview_readback;
    uint64_t preview_readback_capacity=0;
    // R8-RC42 VS3: GPU-only spatial/SSAO/contact post, before native CAD overlay.
    ComPtr<ID3D12RootSignature> post_root,gas_post_root;
    ComPtr<ID3D12PipelineState> gas_post_pso;
    ComPtr<ID3D12PipelineState> post_pso;
    ComPtr<ID3D12PipelineState> post_dxr_pso; // optional SM6.5, one raster device
    ComPtr<ID3D12PipelineState> post_hdr_pso,post_hdr_dxr_pso; // RC80 linear pre-DLAA SSR/DXR
    ComPtr<ID3D12PipelineState> beauty_edge_aa_pso; // RC54: Beauty-only spatial reconstruction
    ComPtr<ID3D12DescriptorHeap> beauty_edge_aa_srv_heap; // never overwrite in-flight post SRVs
    // VS3 quality: 4x hardware coverage MSAA, resolved to the existing 1x
    // DirectComposition color and semantic depth before CAD strokes.
    bool msaa4_supported=false;
    std::array<ComPtr<ID3D12PipelineState>,3> msaa_pso;
    std::array<ComPtr<ID3D12PipelineState>,3> msaa_working_pso;
    ComPtr<ID3D12PipelineState> msaa_beauty_pso;
    ComPtr<ID3D12Resource> msaa_color,msaa_depth;
    ComPtr<ID3D12RootSignature> msaa_depth_resolve_root;
    ComPtr<ID3D12PipelineState> msaa_depth_resolve_pso;
    ComPtr<ID3D12DescriptorHeap> msaa_depth_srv_heap;
    ComPtr<ID3D12Resource> post_color;
    ComPtr<ID3D12DescriptorHeap> post_srv_heap,post_cpu_heap;
    ComPtr<ID3D12DescriptorHeap> hdr_compose_srv_heap; // immutable t0..9 for pre-DLAA draw
    ComPtr<ID3D12Resource> beauty_reflected_hdr; // optional 1x linear HDR intermediate
    bool nvidia_hdr_composed_this_frame=false;
    struct EffectQuality {uint32_t flags=0;float ao_strength=.55f,ao_radius=8.0f,contact_strength=.5f;
                          bool shadows=false;float shadow_strength=.85f;
                          bool reflections=false;float reflection_strength=.85f,reflection_distance=25.f,reflection_roughness=.55f;uint32_t reflection_steps=32;};
    std::array<EffectQuality,11> effect_modes{};
    // Loaded lazily on the first material pass; zero cost for technical view modes.
    ComPtr<ID3D12Resource> studio_ibl_gpu;
    std::vector<uint8_t> studio_ibl_payload; // exact validated RWIB data after header; RT2B only
    ComPtr<ID3D12Resource> empty_studio_ibl_gpu; // valid t0 for pure Studio; never sample HDRI
    float environment_rotation_deg=0.0f; // 0..360; per-session, GPU-only
    fs::path custom_environment_asset; // empty = built-in Studio RWIB
    fs::path shader_directory;
    ComPtr<ID3D12RootSignature> grid_root;
    ComPtr<ID3D12PipelineState> grid_pso;
    ComPtr<ID3D12RootSignature> overlay_root;
    std::array<ComPtr<ID3D12PipelineState>,2> overlay_pso; // depth-tested, always-visible
    std::vector<RwRasterOverlayStrokeV1> overlay_strokes;
    std::array<float,16> last_camera{};
    uint64_t overlay_revision=0;

    std::unordered_map<uint64_t,std::unique_ptr<FrameLease>> leases;
    uint64_t next_lease=1, frame_sequence=0, scene_revision=0;
    uint32_t nvidia_render_sequence=0; // one ID per SDK evaluate, never for overlay/leases
    uint64_t rr_log_frames=0;
    uint64_t rr_fenced_material_key=0;
    uint64_t compiled_scene_logged_revision=UINT64_MAX;
    bool compiled_scene_logged_final=false,compiled_scene_logged_rt=false;
    rw_rr_capture::Capture rr_capture;
    // Explicit VALIDITY view only, sampled on the ordinary list/fence.
    ComPtr<ID3D12Resource> rr_validity_readback;
    D3D12_PLACED_SUBRESOURCE_FOOTPRINT rr_validity_footprint{};
    uint64_t rr_validity_bytes=0;
    bool rr_validity_pending=false,rr_validity_view_active=false;
    uint32_t log_mode=~0u,log_view=~0u,log_width=0u,log_height=0u;
    ComPtr<ID3D12Resource> color,depth;
    // RC79-HF1: frozen final SDR scene (after DLAA/Beauty/Grid, before CAD).
    // Overlay hover re-composes from this texture without another temporal draw.
    ComPtr<ID3D12Resource> overlay_base_color;
    bool overlay_base_valid=false,overlay_base_copy_source=false;
    ComPtr<ID3D12DescriptorHeap> rtv_heap,dsv_heap;
    uint32_t width=0,height=0; // native DComp/overlay/output extent
    uint32_t internal_width=0,internal_height=0; // RC81 internal Beauty extent
    ComPtr<ID3D12Resource> native_depth,sr_depth; // native CAD Z + SR input Z
    uint64_t next_fence=1, completed_fence=0;
    bool frame_ready=false;
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
    // WB27: private diagnostic of the actual completed primary MRTs.
    uint64_t gas_qa_primary_fence=0,gas_qa_frame_sequence=0;
    bool gas_qa_coat_guides=false;
    ComPtr<ID3D12Resource> gas_qa_readback_pending;
    ComPtr<ID3D12Resource> gas_reflection_aov;
    uint64_t gas_reflection_aov_capacity=0,gas_reflection_aov_bytes=0;
    static bool gas_reflection_aov_enabled(){wchar_t a[2]{},q[2]{};return GetEnvironmentVariableW(L"RW_GPU_GAS_REFLECTION_AOV",a,2u)==1u&&a[0]==L'1'&&GetEnvironmentVariableW(L"RW_GPU_GAS_QA_DIAGNOSTICS",q,2u)==1u&&q[0]==L'1';}
    void ensure_gas_reflection_aov(uint64_t bytes){
        const uint64_t capacity=bytes?bytes:16u;
        const uint64_t observed=fence->GetCompletedValue();
        if(gas_recording_uncertain||recording_transaction.in_flight()||command_list_recording||observed==UINT64_MAX||observed<completed_fence||FAILED(device->GetDeviceRemovedReason()))throw std::runtime_error("RW_GAS_REFLECTION_AOV_UNCERTAIN");
        if(gas_reflection_aov&&gas_reflection_aov_capacity==capacity)return;
        auto desc=buffer_desc(capacity);desc.Flags=D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS;
        const auto hp=heap(D3D12_HEAP_TYPE_DEFAULT);ComPtr<ID3D12Resource> next;
        check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&desc,D3D12_RESOURCE_STATE_UNORDERED_ACCESS,nullptr,IID_PPV_ARGS(next.GetAddressOf())),"RW_GAS_REFLECTION_AOV_ALLOC");
        gas_reflection_aov=std::move(next);gas_reflection_aov_capacity=capacity;
    }
#endif
    bool hdri_capture_attempted=false; // debug-only opt-in: at most one readback/session
    // VS4-AA1/A: passive, opt-in temporal camera tracker. NEVER binds jittered
    // matrices to the visible main Beauty/CAD viewport in this foundation stage.
    rw_raster_temporal::Tracker temporal_camera;
    // AA1B/B transport is copied on stage, consumed by next exact draw, and
    // never interpreted as accepted frame history before the Wry Present ACK.
    std::optional<rw_raster_temporal_metadata::Packet> staged_temporal;
    std::optional<rw_raster_temporal_metadata::Packet> prepared_temporal;
    std::optional<rw_raster_temporal_velocity::FrameInput> prepared_velocity;
    bool aa1_trace=false;
    bool aa1_velocity=false;
    bool aa1_jitter=false; // RC61 AA1C/B developer-only, NEVER production default
    bool aa1_jitter_applied=false;
    std::array<float,2> aa1_jitter_px{};
    // Distinguish accepted DLAA SDK history from TEST and motion-gated phases.
    uint32_t last_rt_dlaa_qa=0u;
    bool last_rt_dlaa_jitter_active=false;
    bool aa1_velocity_capture_attempted=false;
    bool aa1_velocity_rendered=false;
    bool aa1_velocity_msaa_rendered=false; // same-frame 4x resolve + coverage proof

    // RC63 AA1D-A: private GPU HDR/depth copies. Only Gateway ACK swaps the
    // pending slot into accepted history. Neither slot is sampled yet.
    struct GpuHistorySlot {
        ComPtr<ID3D12Resource> hdr,depth;
        bool populated=false;
        std::array<float,2> jitter_px{};
    };
    GpuHistorySlot accepted_history,pending_history;
    rw_raster_temporal_history::Ledger history_ledger;
    bool aa1_history=false; // explicit RW_VS4_AA1_HISTORY=1, never production default
    bool aa1_reprojection=false; // RC64: explicit opt-in; NEVER production output
    bool aa1_reprojection_rendered=false;
    bool aa1_reprojection_capture_attempted=false;
    // RC65 AA1D-B2: opt-in experimental HDR output before tone mapping.
    // The RC64 probe and its alpha acceptance diagnostic remain separate.
    bool aa1_color_reconstruction=false;
    bool aa1_stabilize=false; // RC66 opt-in; RC65 A/B remains identical
    bool aa1_color_reconstructed=false;
    ComPtr<ID3D12PipelineState> reconstruction_pso;
    ComPtr<ID3D12PipelineState> reconstruction_stable_pso;
    ComPtr<ID3D12Resource> reconstruction_target;
    ComPtr<ID3D12RootSignature> reprojection_root;
    ComPtr<ID3D12PipelineState> reprojection_pso;
    ComPtr<ID3D12DescriptorHeap> reprojection_srv_heap,reprojection_rtv_heap;
    ComPtr<ID3D12Resource> reprojection_target;
    // RC67 AA1D-C2: independently opt-in GPU timestamps and paired HDR evidence.
    // No readback, timestamps or file I/O in production Beauty.
    bool aa1_quality=false,aa1_quality_recorded=false;
    bool aa1_quality_sample_valid=false;
    double aa1_quality_gpu_ms=0.0;
    uint64_t aa1_quality_timestamp_frequency=0;
    ComPtr<ID3D12QueryHeap> aa1_quality_query;
    ComPtr<ID3D12Resource> aa1_quality_query_readback;
    // RC81-HF4: pair of real D3D12 timestamps covering the main Beauty GPU
    // command list. No extra queue, flush or fence: reuse existing submit().
    // The 16-byte READBACK buffer is only mapped AFTER that fence completes.
    bool beauty_profile_attempted=false;
    uint64_t beauty_timestamp_frequency=0;
    ComPtr<ID3D12QueryHeap> beauty_timestamp_query;
    ComPtr<ID3D12Resource> beauty_timestamp_readback;
    double last_beauty_gpu_ms=-1.0;
    double last_beauty_record_ms=-1.0;
    double last_beauty_fence_wait_ms=-1.0;
    double last_fence_wait_ms=0.0;

    // RC81-HF5: session-owned, immutable mesh buffers. submit() waits on the
    // raster fence, so a replaced mesh is never released while GPU still reads it.
    // Byte-exact input snapshots invalidate cache on edits even if scene_revision
    // was accidentally reused. The cache is bounded and optional.
    std::vector<rw_raster_mesh_snapshot::Snapshot> mesh_cache_sources;
    rw_authored_uv_cache::Cache mesh_cache_uv;
    rw_authored_frame_cache::Cache mesh_cache_frames;
    std::vector<rw_raster_autosmooth::Mesh> mesh_cache_derived;
    std::vector<UploadedMesh> mesh_cache_gpu;
    struct RtDerivedStreams {
        std::vector<float> normals;
        std::vector<uint32_t> offsets,groups;
        std::vector<rw_authored_ray_corner::CornerV3> corners;
        std::vector<rw_beauty_reflection_maps::CornerV3> reflected;
        bool valid=false,rt_corners=false,reflected_corners=false;
        uint64_t generation=0,mesh_generation=0;
    } rt_stream_cache;
    uint64_t rt_stream_serial=0;
    static constexpr uint64_t kRtDerivedCacheBytes=32ull*1024*1024;
    bool mesh_cache_valid=false;
    uint64_t mesh_cache_generation=0,mesh_cache_serial=0;
    double mesh_cache_smooth_degrees=rw_raster_autosmooth::kWorkingSmoothDegrees;

    uint64_t environment_content_epoch=0;

    HANDLE fence_event=nullptr;
    ~Session(){nvidia_streamline.stop();if(fence_event)CloseHandle(fence_event);}

    // One canonical RT asset/configuration path for both cold and lazy timing.
    // Optional bytecode is not backend readiness; RR resources are created only on record.
    void initialize_canonical_rt(bool temporal){
        const auto bridge=(shader_directory/L"rw_rt3c2b_nrd_bridge.dll").wstring();
        auto required=[&](const wchar_t* name){return shader(shader_directory/name);};
        auto optional=[&](const wchar_t* name){return optional_rt_edge_aa(shader_directory/name);};
        auto optional_rr=[&](const wchar_t* name)->rw_rt_init::Bytes{
            try{return optional(name);}
            catch(const std::exception& e){
                std::fprintf(stderr,"[WARN] RW_RT_RR_OPTIONAL_ASSET_UNAVAILABLE:%s\n",e.what());
                return {};
            }
        };
        const auto assets=rw_rt_init::load(temporal,required,optional,optional_rr);
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
        if(temporal)rt1b.configure_gas_dxil(shader(shader_directory/L"gas_candidate"/L"dxr.dxil"));
#endif
        rw_rt_init::initialize(rt1b,device.Get(),queue.Get(),bridge.c_str(),assets);
        std::fprintf(stderr,"[INFO] RW_RT_CANONICAL_INIT; temporal=%u; rrBytecode=%u; rrReady=0\n",
            unsigned(temporal),unsigned(assets.rr_bytecode_ready()));
        if(!rt1b.available())throw std::runtime_error("RW_RT5_B_CANONICAL_RT_INIT_INCOMPLETE");
    }
    void init(const fs::path& shaders, bool inherit_rt_opt_ins) {
        shader_directory=shaders;
        // Managed host is vendor-neutral. The engine owns discovery and defaults.
        // A missing/unsupported SDK is optional, not a session startup error.
        nvidia_dlaa_requested=rw_raster_nvidia::runtime_installed();
        nvidia_dlaa_execute=nvidia_dlaa_requested;
        aa1_velocity=nvidia_dlaa_requested;
        aa1_jitter=nvidia_dlaa_requested;
        hdri_diag_variant=primary_hdri_diagnostic_variant();
        wchar_t aa1_option[8]{};
        const DWORD aa1_length=GetEnvironmentVariableW(L"RW_VS4_AA1_TRACE",aa1_option,8u);
        if(aa1_length!=0u){
            if(aa1_length!=1u || aa1_option[0]!=L'1')
                throw std::runtime_error("RW_VS4_AA1_TRACE_INVALID_USE_1");
            aa1_trace=true;
            std::fputs("[INFO] RW08_RC56_VS4_AA1A_TRACE_ENABLED; jitterApplied=0; motionVectors=0\n",stderr);
        }
        wchar_t velocity_option[8]{};
        const DWORD velocity_length=GetEnvironmentVariableW(L"RW_VS4_AA1_VELOCITY",velocity_option,8u);
        if(velocity_length){
            if(velocity_length!=1u||velocity_option[0]!=L'1')
                throw std::runtime_error("RW_VS4_AA1_VELOCITY_INVALID_USE_1");
            aa1_velocity=true;
            std::fputs("[INFO] RW08_RC62_AA1CC_VELOCITY_ENABLED; 1xOrMSAA4Beauty=1; productionImageUnchanged=1\n",stderr);
        }
        wchar_t jitter_option[8]{};
        const DWORD jitter_length=GetEnvironmentVariableW(L"RW_VS4_AA1_JITTER",jitter_option,8u);
        if(jitter_length){
            if(jitter_length!=1u||jitter_option[0]!=L'1'||!aa1_velocity)
                throw std::runtime_error("RW_VS4_AA1_JITTER_REQUIRES_VELOCITY_1");
            aa1_jitter=true;
            std::fputs("[INFO] RW08_RC62_AA1CC_JITTER_ENABLED; experimental=1; defaultImageUnchanged=1; MSAA4=matchedCoverage\n",stderr);
        }
        wchar_t history_option[8]{};
        const DWORD history_length=GetEnvironmentVariableW(L"RW_VS4_AA1_HISTORY",history_option,8u);
        if(history_length){
            if(history_length!=1u||history_option[0]!=L'1'||!aa1_velocity)
                throw std::runtime_error("RW_VS4_AA1_HISTORY_REQUIRES_VELOCITY_1");
            aa1_history=true;
            std::fputs("[INFO] RW08_RC63_AA1DA_HISTORY_ENABLED; gpuOnly=1; ackGated=1; reprojection=0\n",stderr);
        }
        wchar_t reprojection_opt[8]{};
        const DWORD reprojection_len=GetEnvironmentVariableW(L"RW_VS4_AA1_REPROJECT",reprojection_opt,8u);
        if(reprojection_len){
            if(reprojection_len!=1u||reprojection_opt[0]!=L'1'||!aa1_history)
                throw std::runtime_error("RW08_RC64_REPROJECT_REQUIRES_HISTORY_1");
            aa1_reprojection=true;
            std::fputs("[INFO] RW08_RC64_AA1DB1_REPROJECTION_ENABLED; privateOnly=1; productionImage=UNCHANGED\n",stderr);
        }
        wchar_t reconstruction_opt[8]{};
        const DWORD reconstruction_len=GetEnvironmentVariableW(L"RW_VS4_AA1_RECONSTRUCT",reconstruction_opt,8u);
        if(reconstruction_len){
            if(reconstruction_len!=1u||reconstruction_opt[0]!=L'1'||
               !aa1_reprojection||!aa1_jitter||!aa1_velocity)
                throw std::runtime_error("RW08_RC65_RECONSTRUCT_REQUIRES_REPROJECT_JITTER_VELOCITY_1");
            aa1_color_reconstruction=true;
            std::fputs("[INFO] RW08_RC65_AA1DB2_RECONSTRUCTION_ENABLED; experimental=1; userOptIn=1; defaultBeautyUnchanged=1\n",stderr);
        }
        // RC66 stable shading is a separate opt-in PSO, never a silent
        // replacement for the still-unaccepted RC65 reconstruction baseline.
        wchar_t stabilize_opt[8]{};
        const DWORD stabilize_len=GetEnvironmentVariableW(L"RW_VS4_AA1_STABILIZE",stabilize_opt,8u);
        if(stabilize_len){
            if(stabilize_len!=1u||stabilize_opt[0]!=L'1'||!aa1_color_reconstruction)
                throw std::runtime_error("RW08_RC66_STABILIZE_REQUIRES_RECONSTRUCT_1");
            aa1_stabilize=true;
            std::fputs("[INFO] RW08_RC66_AA1DC_STABILIZATION_ENABLED; quality=conservative; baseline=RC65; optIn=1\n",stderr);
        }
        // C2 instrumentation is independent of RC65/RC66 shader selection.
        wchar_t quality_opt[8]{};
        const DWORD quality_len=GetEnvironmentVariableW(L"RW_VS4_AA1_QUALITY",quality_opt,8u);
        if(quality_len){
            if(quality_len!=1u||quality_opt[0]!=L'1'||!aa1_color_reconstruction)
                throw std::runtime_error("RW08_RC67_QUALITY_REQUIRES_RECONSTRUCT_1");
            aa1_quality=true;
            std::fprintf(stderr,"[INFO] RW08_RC67_AA1DC2_QUALITY_ENABLED; variant=%s; timestamp=GPU; readback=optInFlagOnly\n",
                aa1_stabilize?"RC66":"RC65");
        }
        if(hdri_diag_variant!=0u){
            const char* names[]={"OFF","CONSTANT","DIFFUSE","SPECULAR","FINITE", "SPEC_CONST","MIP4","MIP8",
                "F0_CONST","FIXED_NV","FACING_MAP","CENTROID","SAMPLE4",
                "ABS_NV","GEO_NV","FACE_CLASS","LEGACY_NV",
                "CULL_FRONT","CULL_BACK","FACE_PROBE"};
            char message[160]{};
            std::snprintf(message,sizeof(message),
                "[INFO] RW08_RC54_HF2_PRIMARY_HDRI_DIAG; mode=%s; primaryOnly=1\n",
                names[hdri_diag_variant]);
            std::fputs(message,stderr);
            OutputDebugStringA(message); // GUI-subsystem EXE may have no console.
        }
        device=create_hardware_device();
        // S20F112: the engine discovers the verified staged SDK, independent of the client.
        nvidia_streamline.start(device.Get());
        nvidia_dlaa_requested=nvidia_streamline.status().dlss_supported;
        nvidia_dlaa_execute=nvidia_dlaa_requested;
        if(!nvidia_dlaa_requested)nvidia_streamline.stop();
        if(nvidia_streamline.status().requested){
            const auto& nv=nvidia_streamline.status();
            std::fprintf(stderr,"[INFO] RW08_RC70_AA2S0_STREAMLINE; compiled=%u; loaded=%u; initialized=%u; deviceBound=%u; dlssSupported=%u; dlssEvaluated=%u; sdkResult=%d; diagnostic=%s\n",
                unsigned(nv.compiled),unsigned(nv.loaded),unsigned(nv.initialized),
                unsigned(nv.device_bound),unsigned(nv.dlss_supported),
                unsigned(nv.dlss_evaluated),int(nv.sdk_result),nv.detail);
        }
        const auto& nv_runtime=nvidia_streamline.status();
        rw_gpu_runtime_log::write("raster","[INFO] RW_GPU_RUNTIME_INIT; dlssSupported=%u rrSupported=%u sdkResult=%d detail=%s\n",
            unsigned(nv_runtime.dlss_supported),unsigned(nv_runtime.rr_supported),int(nv_runtime.sdk_result),nv_runtime.detail);
        D3D12_FEATURE_DATA_MULTISAMPLE_QUALITY_LEVELS ms_color{};
        ms_color.Format=DXGI_FORMAT_R8G8B8A8_UNORM;ms_color.SampleCount=4;
        D3D12_FEATURE_DATA_MULTISAMPLE_QUALITY_LEVELS ms_hdr{};
        ms_hdr.Format=DXGI_FORMAT_R16G16B16A16_FLOAT;ms_hdr.SampleCount=4;
        D3D12_FEATURE_DATA_MULTISAMPLE_QUALITY_LEVELS ms_normal{};
        ms_normal.Format=DXGI_FORMAT_R16G16_FLOAT;ms_normal.SampleCount=4;
        msaa_hdr_supported=SUCCEEDED(device->CheckFeatureSupport(D3D12_FEATURE_MULTISAMPLE_QUALITY_LEVELS,
            &ms_hdr,sizeof(ms_hdr)))&&ms_hdr.NumQualityLevels>0&&
            SUCCEEDED(device->CheckFeatureSupport(D3D12_FEATURE_MULTISAMPLE_QUALITY_LEVELS,
            &ms_normal,sizeof(ms_normal)))&&ms_normal.NumQualityLevels>0;
        D3D12_FEATURE_DATA_MULTISAMPLE_QUALITY_LEVELS ms_depth{};
        ms_depth.Format=DXGI_FORMAT_D32_FLOAT;ms_depth.SampleCount=4;
        msaa4_supported=SUCCEEDED(device->CheckFeatureSupport(D3D12_FEATURE_MULTISAMPLE_QUALITY_LEVELS,
            &ms_color,sizeof(ms_color)))&&ms_color.NumQualityLevels>0 &&
            SUCCEEDED(device->CheckFeatureSupport(D3D12_FEATURE_MULTISAMPLE_QUALITY_LEVELS,
            &ms_depth,sizeof(ms_depth)))&&ms_depth.NumQualityLevels>0&&msaa_hdr_supported;
        D3D12_COMMAND_QUEUE_DESC queue_desc{};
        queue_desc.Type=D3D12_COMMAND_LIST_TYPE_DIRECT;
        check(device->CreateCommandQueue(&queue_desc,IID_PPV_ARGS(queue.GetAddressOf())),"CreateCommandQueue");
        unified_rt.initialize(device.Get(),queue.Get());
        // RC83 RT2-A: alternative DXIL on the same borrowed device, no new
        // session/queue/worker, public ABI unchanged. Both opt-ins fail closed.
        wchar_t rt1b_opt[8]{},rt2_opt[8]{},rt2b_opt[8]{},rt3b_opt[8]{},rt3c2_opt[8]{},rt3c2b_opt[8]{},rt3d_opt[8]{};
        const DWORD rt1b_len=inherit_rt_opt_ins?GetEnvironmentVariableW(L"RW_GPU_RT1B_EXPERIMENTAL",rt1b_opt,8u):0u;
        const DWORD rt2_len=inherit_rt_opt_ins?GetEnvironmentVariableW(L"RW_GPU_RT2_EXPERIMENTAL",rt2_opt,8u):0u;
        const DWORD rt2b_len=inherit_rt_opt_ins?GetEnvironmentVariableW(L"RW_GPU_RT2B_EXPERIMENTAL",rt2b_opt,8u):0u;
        const DWORD rt3b_len=inherit_rt_opt_ins?GetEnvironmentVariableW(L"RW_GPU_RT3B_EXPERIMENTAL",rt3b_opt,8u):0u;
        const DWORD rt3c2_len=inherit_rt_opt_ins?GetEnvironmentVariableW(L"RW_GPU_RT3C2_EXPERIMENTAL",rt3c2_opt,8u):0u;
        const DWORD rt3c2b_len=inherit_rt_opt_ins?GetEnvironmentVariableW(L"RW_GPU_RT3C2B_EXPERIMENTAL",rt3c2b_opt,8u):0u;
        const DWORD rt3d_len=inherit_rt_opt_ins?GetEnvironmentVariableW(L"RW_GPU_RT3D_EXPERIMENTAL",rt3d_opt,8u):0u;
        if(rt1b_len||rt2_len||rt2b_len||rt3b_len||rt3c2_len||rt3c2b_len||rt3d_len){
            if(rt1b_len&&(rt1b_len!=1u||!rw_rt1b::flag(rt1b_opt)))
                throw std::runtime_error("RC83_RT1B_OPT_IN_MUST_EQUAL_1");
            if(rt2_len&&(rt2_len!=1u||!rw_rt1b::flag(rt2_opt)))
                throw std::runtime_error("RC83_RT2_OPT_IN_MUST_EQUAL_1");
            if(rt2b_len&&(rt2b_len!=1u||!rw_rt1b::flag(rt2b_opt)))
                throw std::runtime_error("RC83_RT2B_OPT_IN_MUST_EQUAL_1");
            if(rt3b_len&&(rt3b_len!=1u||!rw_rt1b::flag(rt3b_opt)))
                throw std::runtime_error("RC83_RT3B_OPT_IN_MUST_EQUAL_1");
            if(rt3c2_len&&(rt3c2_len!=1u||!rw_rt1b::flag(rt3c2_opt)))
                throw std::runtime_error("RC83_RT3C2_OPT_IN_MUST_EQUAL_1");
            if(rt3c2b_len&&(rt3c2b_len!=1u||!rw_rt1b::flag(rt3c2b_opt)))
                throw std::runtime_error("RC83_RT3C2B_OPT_IN_MUST_EQUAL_1");
            if(rt3d_len&&(rt3d_len!=1u||!rw_rt1b::flag(rt3d_opt)))
                throw std::runtime_error("RC83_RT3D_OPT_IN_MUST_EQUAL_1");
            if((rt1b_len?1:0)+(rt2_len?1:0)+(rt2b_len?1:0)+(rt3b_len?1:0)+(rt3c2_len?1:0)+(rt3c2b_len?1:0)+(rt3d_len?1:0)>1)
                throw std::runtime_error("RC83_RT_CONFLICTING_GPU_OPT_INS");
            if(!unified_rt.supported())
                throw std::runtime_error("RC83_RT_SHARED_DXR_UNAVAILABLE");
            if(rt3c2b_len||rt3d_len){
                initialize_canonical_rt(rt3d_len!=0);
            }else{
                const auto rt_dxil=shader(shaders/(rt3c2_len?L"rw_raster_rt3c2_pathtrace.dxil":
                    rt3b_len?L"rw_raster_rt3b_pathtrace.dxil":
                    rt2b_len?L"rw_raster_rt2b_pathtrace.dxil":
                    rt2_len?L"rw_raster_rt2_pathtrace.dxil":L"rw_raster_rt1b_pathtrace.dxil"));
                if(rt3c2_len)rt1b.initialize(device.Get(),rt_dxil.data(),rt_dxil.size(),5u,true,true,true);
                else if(rt3b_len)rt1b.initialize(device.Get(),rt_dxil.data(),rt_dxil.size(),5u,true,true);
                else if(rt2b_len)rt1b.initialize(device.Get(),rt_dxil.data(),rt_dxil.size(),5u,true);
                else rt1b.initialize(device.Get(),rt_dxil.data(),rt_dxil.size(),rt2_len?5u:4u);
            }
            rt1b_experimental=rt1b_len!=0;
            rt2_experimental=rt2_len!=0;
            rt2b_experimental=rt2b_len!=0;
            rt3b_experimental=rt3b_len!=0;
            rt3c2_experimental=rt3c2_len!=0;
            rt3c2b_experimental=rt3c2b_len!=0;
            rt3d_experimental=rt3d_len!=0;
            std::fprintf(stderr,"[INFO] RC83_%s_SHARED_DEVICE_ENABLED; noSecondDevice=1; publicAbiUnchanged=1\n",
                rt3d_experimental?"RT3D":(rt3c2b_experimental?"RT3C2B":(rt3c2_experimental?"RT3C2":(rt3b_experimental?"RT3B":(rt2b_experimental?"RT2B":(rt2_experimental?"RT2":"RT1B"))))));
        }
        if(unified_rt.supported()&&unified_rt.tier()>=D3D12_RAYTRACING_TIER_1_1){
            // DXR-capable machines use one additional compute PSO, not another GPU owner.
            // Shader payload is staged beside existing raster DXIL assets.
            const auto ray_dxil=shader(shaders/L"rw_raster_unified_ray_cs.dxil");
            unified_ray.initialize(device.Get(),ray_dxil.data(),ray_dxil.size());
        }
        check(device->CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT,
                     IID_PPV_ARGS(allocator.GetAddressOf())),"CreateCommandAllocator");
        check(device->CreateCommandList(0,D3D12_COMMAND_LIST_TYPE_DIRECT,allocator.Get(),nullptr,
                     IID_PPV_ARGS(list.GetAddressOf())),"CreateCommandList");
        check(list->Close(),"CloseCommandListInit");
        check(device->CreateFence(0,D3D12_FENCE_FLAG_SHARED,IID_PPV_ARGS(fence.GetAddressOf())),"CreateFence");
        fence_event=CreateEventW(nullptr,FALSE,FALSE,nullptr);
        if(!fence_event)throw std::runtime_error("RW_RASTER_FENCE_EVENT_FAILED");
        D3D12_ROOT_PARAMETER root_parameter{};
        root_parameter.ParameterType=D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;
        root_parameter.ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
        root_parameter.Constants.ShaderRegister=0;
        root_parameter.Constants.Num32BitValues=36; // model + viewProjection + baseRGBA
        D3D12_ROOT_SIGNATURE_DESC root_desc{};
        root_desc.NumParameters=1;
        root_desc.pParameters=&root_parameter;
        root_desc.Flags=D3D12_ROOT_SIGNATURE_FLAG_ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT;
        ComPtr<ID3DBlob> signature,error;
        const HRESULT encoded=D3D12SerializeRootSignature(&root_desc,D3D_ROOT_SIGNATURE_VERSION_1,
                                        signature.GetAddressOf(),error.GetAddressOf());
        check(encoded,"SerializeRootSignature");
        check(device->CreateRootSignature(0,signature->GetBufferPointer(),signature->GetBufferSize(),
                                        IID_PPV_ARGS(root.GetAddressOf())),"CreateRootSignature");
        const auto vs=shader(shaders/L"rw_raster_vs.dxil");
        const auto solid=shader(shaders/L"rw_raster_solid.dxil");
        const auto wire=shader(shaders/L"rw_raster_wire.dxil");
        const auto depth_ps=shader(shaders/L"rw_raster_depth.dxil");
        const auto xray_ps=shader(shaders/L"rw_raster_xray.dxil");
        const auto ghost_ps=shader(shaders/L"rw_raster_ghost.dxil");
        const auto clay_ps=shader(shaders/L"rw_raster_clay.dxil");
        const auto beauty_ps=shader(shaders/L"rw_raster_beauty.dxil");
        const auto beauty_hdr_ps=shader(shaders/L"rw_raster_beauty_hdr.dxil");
        // Derived per-corner normals are internal to this D3D12 provider;
        // public mesh request POD/ABI still transfers only XYZ and indices.
        const D3D12_INPUT_ELEMENT_DESC input[]={
            {"POSITION",0,DXGI_FORMAT_R32G32B32_FLOAT,0,0,D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA,0},
            {"NORMAL",0,DXGI_FORMAT_R32G32B32_FLOAT,0,3*sizeof(float),D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA,0},
            {"TEXCOORD",0,DXGI_FORMAT_R32G32_FLOAT,0,6*sizeof(float),D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA,0},
            {"TANGENT",0,DXGI_FORMAT_R32G32B32_FLOAT,0,8*sizeof(float),D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA,0},
            {"BINORMAL",0,DXGI_FORMAT_R32G32B32_FLOAT,0,11*sizeof(float),D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA,0},
            {"TEXCOORD",1,DXGI_FORMAT_R32_FLOAT,0,14*sizeof(float),D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA,0}
        };
        // RC61: separate 56-DWORD velocity b0 with physical-pixel jitter; Beauty b0 is independent (S158: 52 DWORD).
        // Shader is loaded only in explicit AA1C diagnostic mode.
        if(aa1_velocity){
            D3D12_ROOT_PARAMETER velocity_parameter{};
            velocity_parameter.ParameterType=D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;
            velocity_parameter.ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
            velocity_parameter.Constants.ShaderRegister=0u;
            velocity_parameter.Constants.Num32BitValues=56u;
            D3D12_ROOT_SIGNATURE_DESC velocity_desc{};
            velocity_desc.NumParameters=1u;velocity_desc.pParameters=&velocity_parameter;
            velocity_desc.Flags=D3D12_ROOT_SIGNATURE_FLAG_ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT;
            ComPtr<ID3DBlob> velocity_sig,velocity_error;
            check(D3D12SerializeRootSignature(&velocity_desc,D3D_ROOT_SIGNATURE_VERSION_1,
                velocity_sig.GetAddressOf(),velocity_error.GetAddressOf()),"SerializeVelocityRoot");
            check(device->CreateRootSignature(0,velocity_sig->GetBufferPointer(),
                velocity_sig->GetBufferSize(),IID_PPV_ARGS(velocity_root.GetAddressOf())),"CreateVelocityRoot");
            const auto velocity_vs=shader(shaders/L"rw_raster_velocity_vs.dxil");
            const auto velocity_ps=shader(shaders/L"rw_raster_velocity_ps.dxil");
            D3D12_GRAPHICS_PIPELINE_STATE_DESC velocity_desc_pso{};
            velocity_desc_pso.pRootSignature=velocity_root.Get();
            velocity_desc_pso.VS={velocity_vs.data(),velocity_vs.size()};
            velocity_desc_pso.PS={velocity_ps.data(),velocity_ps.size()};
            velocity_desc_pso.InputLayout={input,2};
            velocity_desc_pso.RasterizerState.FillMode=D3D12_FILL_MODE_SOLID;
            velocity_desc_pso.RasterizerState.DepthClipEnable=TRUE;
            velocity_desc_pso.BlendState.RenderTarget[0].RenderTargetWriteMask=D3D12_COLOR_WRITE_ENABLE_ALL;
            velocity_desc_pso.DepthStencilState.DepthEnable=TRUE;
            velocity_desc_pso.DepthStencilState.DepthWriteMask=D3D12_DEPTH_WRITE_MASK_ZERO;
            velocity_desc_pso.DepthStencilState.DepthFunc=D3D12_COMPARISON_FUNC_EQUAL;
            velocity_desc_pso.SampleMask=UINT_MAX;
            velocity_desc_pso.PrimitiveTopologyType=D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE;
            velocity_desc_pso.NumRenderTargets=1;
            velocity_desc_pso.RTVFormats[0]=DXGI_FORMAT_R16G16_FLOAT;
            velocity_desc_pso.DSVFormat=DXGI_FORMAT_D32_FLOAT;
            velocity_desc_pso.SampleDesc.Count=1u;
            for(uint32_t facing=0u;facing<3u;++facing){
                velocity_desc_pso.RasterizerState.CullMode=facing==1u?
                    D3D12_CULL_MODE_FRONT:(facing==2u?D3D12_CULL_MODE_BACK:D3D12_CULL_MODE_NONE);
                check(device->CreateGraphicsPipelineState(&velocity_desc_pso,
                    IID_PPV_ARGS(velocity_pso[facing].GetAddressOf())),"CreateRC60VelocityPSO");
                if(msaa4_supported){
                    // Sample-frequency velocity interpolation, same 4x depth and culling as Beauty.
                    const auto velocity_msaa_ps=shader(shaders/L"rw_raster_velocity_msaa_ps.dxil");
                    velocity_desc_pso.PS={velocity_msaa_ps.data(),velocity_msaa_ps.size()};
                    velocity_desc_pso.SampleDesc.Count=4u;
                    velocity_desc_pso.SampleDesc.Quality=0u;
                    check(device->CreateGraphicsPipelineState(&velocity_desc_pso,
                        IID_PPV_ARGS(velocity_msaa_pso[facing].GetAddressOf())),"CreateRC62VelocityMSAAPSO");
                    velocity_desc_pso.PS={velocity_ps.data(),velocity_ps.size()};
                    velocity_desc_pso.SampleDesc.Count=1u;
                }
            }
            if(msaa4_supported){
                D3D12_DESCRIPTOR_RANGE resolve_range{};
                resolve_range.RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_SRV;
                resolve_range.NumDescriptors=2u;resolve_range.BaseShaderRegister=0u;
                D3D12_ROOT_PARAMETER resolve_param{};
                resolve_param.ParameterType=D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE;
                resolve_param.DescriptorTable.NumDescriptorRanges=1u;
                resolve_param.DescriptorTable.pDescriptorRanges=&resolve_range;
                resolve_param.ShaderVisibility=D3D12_SHADER_VISIBILITY_PIXEL;
                D3D12_ROOT_SIGNATURE_DESC resolve_root_desc{};
                resolve_root_desc.NumParameters=1u;resolve_root_desc.pParameters=&resolve_param;
                resolve_root_desc.Flags=D3D12_ROOT_SIGNATURE_FLAG_ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT;
                ComPtr<ID3DBlob> rs_blob,rs_error;
                check(D3D12SerializeRootSignature(&resolve_root_desc,D3D_ROOT_SIGNATURE_VERSION_1,
                    rs_blob.GetAddressOf(),rs_error.GetAddressOf()),"SerializeRC62VelocityResolveRoot");
                check(device->CreateRootSignature(0u,rs_blob->GetBufferPointer(),rs_blob->GetBufferSize(),
                    IID_PPV_ARGS(velocity_resolve_root.GetAddressOf())),"CreateRC62VelocityResolveRoot");
                const auto resolve_vs=shader(shaders/L"rw_raster_post_vs.dxil");
                const auto resolve_ps=shader(shaders/L"rw_raster_velocity_resolve_ps.dxil");
                D3D12_GRAPHICS_PIPELINE_STATE_DESC resolve_desc{};
                resolve_desc.pRootSignature=velocity_resolve_root.Get();
                resolve_desc.VS={resolve_vs.data(),resolve_vs.size()};
                resolve_desc.PS={resolve_ps.data(),resolve_ps.size()};
                resolve_desc.RasterizerState.FillMode=D3D12_FILL_MODE_SOLID;
                resolve_desc.RasterizerState.CullMode=D3D12_CULL_MODE_NONE;
                resolve_desc.RasterizerState.DepthClipEnable=FALSE;
                for(auto& blend:resolve_desc.BlendState.RenderTarget)
                    blend.RenderTargetWriteMask=D3D12_COLOR_WRITE_ENABLE_ALL;
                resolve_desc.SampleMask=UINT_MAX;
                resolve_desc.PrimitiveTopologyType=D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE;
                resolve_desc.NumRenderTargets=2u;
                resolve_desc.RTVFormats[0]=DXGI_FORMAT_R16G16_FLOAT;
                resolve_desc.RTVFormats[1]=DXGI_FORMAT_R8G8_UNORM;
                resolve_desc.SampleDesc.Count=1u;
                check(device->CreateGraphicsPipelineState(&resolve_desc,
                    IID_PPV_ARGS(velocity_resolve_pso.GetAddressOf())),"CreateRC62VelocityResolvePSO");
                D3D12_DESCRIPTOR_HEAP_DESC descriptor_heap{};
                descriptor_heap.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
                descriptor_heap.NumDescriptors=2u;
                descriptor_heap.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
                check(device->CreateDescriptorHeap(&descriptor_heap,
                    IID_PPV_ARGS(velocity_resolve_srv_heap.GetAddressOf())),"CreateRC62VelocityResolveHeap");
            }
        }
        for(size_t i=0;i<pso.size();++i){
            const auto& pixel=(i==0?solid:(i==1?wire:depth_ps));
            D3D12_GRAPHICS_PIPELINE_STATE_DESC desc{};
            desc.pRootSignature=root.Get();
            desc.VS={vs.data(),vs.size()};
            desc.PS={pixel.data(),pixel.size()};
            desc.InputLayout={input,6};
            desc.RasterizerState.FillMode=(i==1)?D3D12_FILL_MODE_WIREFRAME:D3D12_FILL_MODE_SOLID;
            desc.RasterizerState.CullMode=D3D12_CULL_MODE_NONE;
            desc.RasterizerState.DepthClipEnable=TRUE;
            desc.BlendState.RenderTarget[0].RenderTargetWriteMask=D3D12_COLOR_WRITE_ENABLE_ALL;
            desc.DepthStencilState.DepthEnable=TRUE;
            desc.DepthStencilState.DepthWriteMask=D3D12_DEPTH_WRITE_MASK_ALL;
            desc.DepthStencilState.DepthFunc=D3D12_COMPARISON_FUNC_LESS_EQUAL;
            desc.SampleMask=UINT_MAX;
            desc.PrimitiveTopologyType=D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE;
            desc.NumRenderTargets=1;
            desc.RTVFormats[0]=DXGI_FORMAT_R8G8B8A8_UNORM;
            desc.DSVFormat=DXGI_FORMAT_D32_FLOAT;
            desc.SampleDesc.Count=1;
            check(device->CreateGraphicsPipelineState(&desc,IID_PPV_ARGS(pso[i].GetAddressOf())),
                  "CreateRasterPipelineState");
            if(msaa4_supported){
                desc.SampleDesc.Count=4;desc.SampleDesc.Quality=0;
                check(device->CreateGraphicsPipelineState(&desc,IID_PPV_ARGS(msaa_pso[i].GetAddressOf())),
                    "CreateMSAARasterPipelineState");
            }
        }
        // VS3-B genuine depth-only shadow caster pipeline. No pixel shader,
        // no color RT, and no dependence on the active viewer MSAA setting.
        D3D12_GRAPHICS_PIPELINE_STATE_DESC sp{};
        sp.pRootSignature=root.Get();sp.VS={vs.data(),vs.size()};
        sp.InputLayout={input,6};
        sp.RasterizerState.FillMode=D3D12_FILL_MODE_SOLID;
        sp.RasterizerState.CullMode=D3D12_CULL_MODE_NONE;
        sp.RasterizerState.DepthClipEnable=TRUE;
        sp.RasterizerState.DepthBias=450;
        sp.RasterizerState.SlopeScaledDepthBias=1.25f;
        sp.DepthStencilState.DepthEnable=TRUE;
        sp.DepthStencilState.DepthWriteMask=D3D12_DEPTH_WRITE_MASK_ALL;
        sp.DepthStencilState.DepthFunc=D3D12_COMPARISON_FUNC_LESS_EQUAL;
        sp.SampleMask=UINT_MAX;sp.PrimitiveTopologyType=D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE;
        sp.NumRenderTargets=0;sp.DSVFormat=DXGI_FORMAT_D32_FLOAT;
        sp.SampleDesc.Count=1;
        check(device->CreateGraphicsPipelineState(&sp,IID_PPV_ARGS(shadow_depth_pso.GetAddressOf())),
              "CreateStudioKeyShadowDepthPSO");
        // II3-A: Solid + Wire uses the exact solid depth buffer from the first pass.
        // This is a *triangle-wire* diagnostic mode, NOT semantic feature/crease edges.
        // We do not change the existing Solid/Wire/Depth PSOs or any POD ABI.
        D3D12_GRAPHICS_PIPELINE_STATE_DESC solid_wire_desc{};
        solid_wire_desc.pRootSignature=root.Get();
        solid_wire_desc.VS={vs.data(),vs.size()};
        solid_wire_desc.PS={wire.data(),wire.size()};
        solid_wire_desc.InputLayout={input,6};
        solid_wire_desc.RasterizerState.FillMode=D3D12_FILL_MODE_WIREFRAME;
        solid_wire_desc.RasterizerState.CullMode=D3D12_CULL_MODE_NONE;
        solid_wire_desc.RasterizerState.DepthClipEnable=TRUE;
        // Slight pull toward the camera to avoid self z-fighting, but depth-test
        // against the completed solid pass still occludes truly hidden edges.
        solid_wire_desc.RasterizerState.DepthBias=-1;
        solid_wire_desc.RasterizerState.SlopeScaledDepthBias=-0.25f;
        solid_wire_desc.BlendState.RenderTarget[0].RenderTargetWriteMask=D3D12_COLOR_WRITE_ENABLE_ALL;
        solid_wire_desc.DepthStencilState.DepthEnable=TRUE;
        solid_wire_desc.DepthStencilState.DepthWriteMask=D3D12_DEPTH_WRITE_MASK_ZERO;
        solid_wire_desc.DepthStencilState.DepthFunc=D3D12_COMPARISON_FUNC_LESS_EQUAL;
        solid_wire_desc.SampleMask=UINT_MAX;
        solid_wire_desc.PrimitiveTopologyType=D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE;
        solid_wire_desc.NumRenderTargets=1;
        solid_wire_desc.RTVFormats[0]=DXGI_FORMAT_R8G8B8A8_UNORM;
        solid_wire_desc.DSVFormat=DXGI_FORMAT_D32_FLOAT;
        solid_wire_desc.SampleDesc.Count=1;
        check(device->CreateGraphicsPipelineState(&solid_wire_desc,
            IID_PPV_ARGS(solid_wire_pso.GetAddressOf())),"CreateSolidWirePipelineState");
        // II3-B1: Hidden Line requires an occluder depth prepass that leaves
        // the background untouched. The depth-tested topology overlay is
        // already rendered later on the very same native D3D12 surface.
        D3D12_GRAPHICS_PIPELINE_STATE_DESC technical_desc{};
        technical_desc.pRootSignature=root.Get();
        technical_desc.VS={vs.data(),vs.size()};
        technical_desc.PS={solid.data(),solid.size()};
        technical_desc.InputLayout={input,6};
        technical_desc.RasterizerState.FillMode=D3D12_FILL_MODE_SOLID;
        technical_desc.RasterizerState.CullMode=D3D12_CULL_MODE_NONE;
        technical_desc.RasterizerState.DepthClipEnable=TRUE;
        technical_desc.BlendState.RenderTarget[0].RenderTargetWriteMask=0; // depth ONLY
        technical_desc.DepthStencilState.DepthEnable=TRUE;
        technical_desc.DepthStencilState.DepthWriteMask=D3D12_DEPTH_WRITE_MASK_ALL;
        technical_desc.DepthStencilState.DepthFunc=D3D12_COMPARISON_FUNC_LESS_EQUAL;
        technical_desc.SampleMask=UINT_MAX;
        technical_desc.PrimitiveTopologyType=D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE;
        technical_desc.NumRenderTargets=1;
        technical_desc.RTVFormats[0]=DXGI_FORMAT_R8G8B8A8_UNORM;
        technical_desc.DSVFormat=DXGI_FORMAT_D32_FLOAT;
        technical_desc.SampleDesc.Count=1;
        check(device->CreateGraphicsPipelineState(&technical_desc,
            IID_PPV_ARGS(technical_depth_pso.GetAddressOf())),"CreateHiddenLineDepthPipelineState");
        // II3-B2C: real GPU render modes, not a legacy WebGL emulation.
        // X-Ray and Ghost intentionally use standard alpha composition, with
        // depth writes disabled. Exact per-triangle OIT is NOT promised.
        for(size_t i=0;i<working_pso.size();++i){
            D3D12_GRAPHICS_PIPELINE_STATE_DESC working=technical_desc;
            const auto& pixel=(i==0?xray_ps:(i==1?ghost_ps:clay_ps));
            working.PS={pixel.data(),pixel.size()};
            working.BlendState.RenderTarget[0].RenderTargetWriteMask=D3D12_COLOR_WRITE_ENABLE_ALL;
            if(i<2){
                auto& blend=working.BlendState.RenderTarget[0];
                blend.BlendEnable=TRUE;
                blend.SrcBlend=D3D12_BLEND_SRC_ALPHA;
                blend.DestBlend=D3D12_BLEND_INV_SRC_ALPHA;
                blend.BlendOp=D3D12_BLEND_OP_ADD;
                blend.SrcBlendAlpha=D3D12_BLEND_ONE;
                blend.DestBlendAlpha=D3D12_BLEND_ZERO;
                blend.BlendOpAlpha=D3D12_BLEND_OP_ADD;
                working.DepthStencilState.DepthEnable=FALSE;
                working.DepthStencilState.DepthWriteMask=D3D12_DEPTH_WRITE_MASK_ZERO;
                working.DepthStencilState.DepthFunc=D3D12_COMPARISON_FUNC_ALWAYS;
            }
            check(device->CreateGraphicsPipelineState(&working,
                IID_PPV_ARGS(working_pso[i].GetAddressOf())),"CreateWorkingModePipelineState");
            if(msaa4_supported){
                working.SampleDesc.Count=4;working.SampleDesc.Quality=0;
                check(device->CreateGraphicsPipelineState(&working,
                    IID_PPV_ARGS(msaa_working_pso[i].GetAddressOf())),"CreateMSAAWorkingPipelineState");
            }
        }
        // II4-M1: dedicated root signature; no V1 root/pipeline mutation.
        // S158: 57 constants + two SRV tables + shadow root CBV = 61/64 DWORD.
        // External Beauty V1 unchanged; V6 is additive to the legacy texture V1–V4 packets.
        // RC39-HF1: D3D12 root constants MUST match the count uploaded in draw().
        // Environment yaw occupies previously unused beautyRim.z (constant 46).
        D3D12_DESCRIPTOR_RANGE beauty_srvs{};
        beauty_srvs.RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_SRV;
        beauty_srvs.NumDescriptors=rw_raster_material_records::descriptor_count;beauty_srvs.BaseShaderRegister=0;
        beauty_srvs.OffsetInDescriptorsFromTableStart=D3D12_DESCRIPTOR_RANGE_OFFSET_APPEND;
        D3D12_DESCRIPTOR_RANGE dynamic_srvs{};dynamic_srvs.RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_SRV;
        dynamic_srvs.NumDescriptors=rw_raster_material_records::dynamic_descriptor_count;dynamic_srvs.BaseShaderRegister=9;
        dynamic_srvs.OffsetInDescriptorsFromTableStart=0;
        D3D12_ROOT_PARAMETER beauty_params[4]{};
        beauty_params[0]=root_parameter;
        beauty_params[0].Constants.Num32BitValues=kBeautyRootConstantDwords;
        beauty_params[1].ParameterType=D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE;
        beauty_params[1].DescriptorTable.NumDescriptorRanges=1;
        beauty_params[1].DescriptorTable.pDescriptorRanges=&beauty_srvs;
        beauty_params[1].ShaderVisibility=D3D12_SHADER_VISIBILITY_PIXEL;
        beauty_params[2].ParameterType=D3D12_ROOT_PARAMETER_TYPE_CBV;
        beauty_params[2].Descriptor.ShaderRegister=1;
        beauty_params[2].ShaderVisibility=D3D12_SHADER_VISIBILITY_PIXEL;
        D3D12_ROOT_SIGNATURE_DESC beauty_desc=root_desc;
        beauty_params[3].ParameterType=D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE;
        beauty_params[3].DescriptorTable.NumDescriptorRanges=1;beauty_params[3].DescriptorTable.pDescriptorRanges=&dynamic_srvs;
        beauty_params[3].ShaderVisibility=D3D12_SHADER_VISIBILITY_PIXEL;
        beauty_desc.NumParameters=4;
        beauty_desc.pParameters=beauty_params;
        D3D12_STATIC_SAMPLER_DESC material_sampler{};
        material_sampler.Filter=D3D12_FILTER_MIN_MAG_MIP_LINEAR;
        material_sampler.AddressU=material_sampler.AddressV=material_sampler.AddressW=D3D12_TEXTURE_ADDRESS_MODE_WRAP;
        material_sampler.MaxAnisotropy=1;material_sampler.ComparisonFunc=D3D12_COMPARISON_FUNC_ALWAYS;
        material_sampler.BorderColor=D3D12_STATIC_BORDER_COLOR_TRANSPARENT_BLACK;
        material_sampler.MaxLOD=D3D12_FLOAT32_MAX;material_sampler.ShaderRegister=0;
        material_sampler.ShaderVisibility=D3D12_SHADER_VISIBILITY_PIXEL;
        D3D12_STATIC_SAMPLER_DESC material_samplers[3]={material_sampler,material_sampler,material_sampler};
        material_samplers[1].ShaderRegister=1;material_samplers[1].AddressU=material_samplers[1].AddressV=material_samplers[1].AddressW=D3D12_TEXTURE_ADDRESS_MODE_CLAMP;
        material_samplers[2].ShaderRegister=2;material_samplers[2].AddressU=material_samplers[2].AddressV=material_samplers[2].AddressW=D3D12_TEXTURE_ADDRESS_MODE_MIRROR;
        beauty_desc.NumStaticSamplers=3;beauty_desc.pStaticSamplers=material_samplers;
        signature.Reset();error.Reset();
        check(D3D12SerializeRootSignature(&beauty_desc,D3D_ROOT_SIGNATURE_VERSION_1,
            signature.GetAddressOf(),error.GetAddressOf()),"SerializeBeautyRootSignature");
        check(device->CreateRootSignature(0,signature->GetBufferPointer(),
            signature->GetBufferSize(),IID_PPV_ARGS(beauty_root.GetAddressOf())),
            "CreateBeautyRootSignature");
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
        D3D12_FEATURE_DATA_D3D12_OPTIONS3 gas_options{};
        if(SUCCEEDED(device->CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS3,&gas_options,sizeof(gas_options)))&&gas_options.BarycentricsSupported)
            gas_raster_root=rw_gas_execution::d3d12::raster_root(device.Get(),beauty_desc);
#endif
        D3D12_GRAPHICS_PIPELINE_STATE_DESC beauty_desc_pso=technical_desc;
        beauty_desc_pso.pRootSignature=beauty_root.Get();
        beauty_desc_pso.PS={beauty_ps.data(),beauty_ps.size()};
        beauty_desc_pso.BlendState.RenderTarget[0].RenderTargetWriteMask=D3D12_COLOR_WRITE_ENABLE_ALL;
        check(device->CreateGraphicsPipelineState(&beauty_desc_pso,
            IID_PPV_ARGS(beauty_pso.GetAddressOf())),"CreateBeautyPipelineState");
        D3D12_GRAPHICS_PIPELINE_STATE_DESC hdr_desc=beauty_desc_pso;
        hdr_desc.PS={beauty_hdr_ps.data(),beauty_hdr_ps.size()};
        hdr_desc.NumRenderTargets=2;
        hdr_desc.RTVFormats[0]=DXGI_FORMAT_R16G16B16A16_FLOAT;
        hdr_desc.RTVFormats[1]=DXGI_FORMAT_R16G16_FLOAT;
        hdr_desc.BlendState.RenderTarget[1].RenderTargetWriteMask=D3D12_COLOR_WRITE_ENABLE_ALL;
        check(device->CreateGraphicsPipelineState(&hdr_desc,
            IID_PPV_ARGS(beauty_hdr_pso.GetAddressOf())),"CreateHDRBeautyPipelineState");
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
        if(gas_raster_root){
            const auto gas_ps=shader(shaders/L"gas_candidate"/L"raster.dxil");
            auto gas_desc=hdr_desc;gas_desc.pRootSignature=gas_raster_root.Get();
            gas_desc.PS={gas_ps.data(),gas_ps.size()};
            gas_desc.NumRenderTargets=4;
            gas_desc.RTVFormats[2]=DXGI_FORMAT_R16G16B16A16_FLOAT;
            gas_desc.RTVFormats[3]=DXGI_FORMAT_R16G16_FLOAT;
            gas_desc.BlendState.RenderTarget[2].RenderTargetWriteMask=D3D12_COLOR_WRITE_ENABLE_ALL;
            gas_desc.BlendState.RenderTarget[3].RenderTargetWriteMask=D3D12_COLOR_WRITE_ENABLE_ALL;
            const D3D12_CULL_MODE culls[]={D3D12_CULL_MODE_NONE,D3D12_CULL_MODE_FRONT,D3D12_CULL_MODE_BACK};
            for(size_t i=0;i<gas_raster_pso.size();++i){gas_desc.RasterizerState.CullMode=culls[i];
                check(device->CreateGraphicsPipelineState(&gas_desc,IID_PPV_ARGS(gas_raster_pso[i].GetAddressOf())),"RW_GAS_RASTER_PSO");}
        }
#endif
        // HF2-I: create opt-in-per-instance closed-solid PSOs. Do not change
        // production double-sided default or any technical/working PSO.
        D3D12_GRAPHICS_PIPELINE_STATE_DESC closed_desc=hdr_desc;
        closed_desc.RasterizerState.CullMode=D3D12_CULL_MODE_FRONT;
        check(device->CreateGraphicsPipelineState(&closed_desc,
            IID_PPV_ARGS(closed_front_hdr_pso.GetAddressOf())),"CreateClosedFrontCullHDRPSO");
        closed_desc.RasterizerState.CullMode=D3D12_CULL_MODE_BACK;
        check(device->CreateGraphicsPipelineState(&closed_desc,
            IID_PPV_ARGS(closed_back_hdr_pso.GetAddressOf())),"CreateClosedBackCullHDRPSO");
        if(msaa4_supported){
            closed_desc.SampleDesc.Count=4;closed_desc.SampleDesc.Quality=0;
            closed_desc.RasterizerState.CullMode=D3D12_CULL_MODE_FRONT;
            check(device->CreateGraphicsPipelineState(&closed_desc,
                IID_PPV_ARGS(msaa_closed_front_hdr_pso.GetAddressOf())),"CreateMSAAClosedFrontCullHDRPSO");
            closed_desc.RasterizerState.CullMode=D3D12_CULL_MODE_BACK;
            check(device->CreateGraphicsPipelineState(&closed_desc,
                IID_PPV_ARGS(msaa_closed_back_hdr_pso.GetAddressOf())),"CreateMSAAClosedBackCullHDRPSO");
        }
        if(hdri_diag_variant!=0u){
            // HF2-G: do NOT substitute a diagnostic pixel shader for culling A/B.
            // Keep the exact primary Beauty HDRI PS, materials, lighting and root
            // signature. Only front/back triangle rejection changes on this PSO.
            const bool face_cull_diag=hdri_diag_variant==17u||hdri_diag_variant==18u||hdri_diag_variant==20u;
            std::vector<uint8_t> diag_hdr_ps;
            if(face_cull_diag){
                hdr_desc.RasterizerState.CullMode=hdri_diag_variant==20u?
                    D3D12_CULL_MODE_NONE:(hdri_diag_variant==17u?
                    D3D12_CULL_MODE_FRONT:D3D12_CULL_MODE_BACK);
                // hdr_desc.PS still points to beauty_hdr_ps (production DXIL).
            }else{
                diag_hdr_ps=shader(shaders/primary_hdri_diagnostic_shader(hdri_diag_variant));
                hdr_desc.PS={diag_hdr_ps.data(),diag_hdr_ps.size()};
            }
            check(device->CreateGraphicsPipelineState(&hdr_desc,
                IID_PPV_ARGS(hdri_diag_hdr_pso.GetAddressOf())),"CreateHDRIDiagnosticBeautyPSO");
            if(msaa4_supported){
                // HF2-C: CENTROID/SAMPLE4 modify only PS interpolation mode;
                // opt-in per-sample PS never overrides non-MSAA pipelines.
                std::vector<uint8_t> diag_msaa_ps;
                if(hdri_diag_variant==11u){
                    diag_msaa_ps=shader(shaders/L"rw_raster_beauty_hdr_diag_centroid.dxil");
                }else if(hdri_diag_variant==12u){
                    diag_msaa_ps=shader(shaders/L"rw_raster_beauty_hdr_diag_sample4.dxil");
                }
                if(!diag_msaa_ps.empty())hdr_desc.PS={diag_msaa_ps.data(),diag_msaa_ps.size()};
                hdr_desc.SampleDesc.Count=4;hdr_desc.SampleDesc.Quality=0;
                check(device->CreateGraphicsPipelineState(&hdr_desc,
                    IID_PPV_ARGS(hdri_diag_msaa_hdr_pso.GetAddressOf())),"CreateHDRIDiagnosticBeautyMSAAPSO");
            }
            // Do not leak diagnostic culling/shading into the production MSAA PSO.
            hdr_desc.PS={beauty_hdr_ps.data(),beauty_hdr_ps.size()};
            hdr_desc.RasterizerState.CullMode=D3D12_CULL_MODE_NONE;
            hdr_desc.SampleDesc.Count=1;
        }
        if(msaa4_supported){
            beauty_desc_pso.SampleDesc.Count=4;beauty_desc_pso.SampleDesc.Quality=0;
            check(device->CreateGraphicsPipelineState(&beauty_desc_pso,
                IID_PPV_ARGS(msaa_beauty_pso.GetAddressOf())),"CreateMSAABeautyPipelineState");
            hdr_desc.SampleDesc.Count=4;hdr_desc.SampleDesc.Quality=0;
            check(device->CreateGraphicsPipelineState(&hdr_desc,
                IID_PPV_ARGS(msaa_beauty_hdr_pso.GetAddressOf())),"CreateMSAAHDRBeautyPipelineState");
        }
        // One shader-visible table shares t0 RWIB and t1 depth shadow map.
        D3D12_DESCRIPTOR_HEAP_DESC bh{};
        bh.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        bh.NumDescriptors=rw_raster_material_records::heap_count(1u);bh.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
        check(device->CreateDescriptorHeap(&bh,IID_PPV_ARGS(beauty_resource_heap.GetAddressOf())),
              "CreateBeautyResourceSRVHeap");
        bh.NumDescriptors=2u;bh.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_NONE;
        check(device->CreateDescriptorHeap(&bh,IID_PPV_ARGS(beauty_common_cpu_heap.GetAddressOf())),
              "CreateBeautyCommonCPUHeap");
        // VS3 effect shader: two SRV textures, 8 DWORD config; one fullscreen
        // triangle, never receives document data or touches picking/overlays.
        const auto post_vs=shader(shaders/L"rw_raster_post_vs.dxil");
        const auto post_ps=shader(shaders/L"rw_raster_post_ps.dxil");
        D3D12_DESCRIPTOR_RANGE post_range{};
        post_range.RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_SRV;
        // t0=color, t1=depth, t2=TLAS, t3=instance material. Plain post
        // references only t0/t1; one descriptor table and no root growth.
        post_range.NumDescriptors=rw_beauty_reflection_maps::descriptor_count;post_range.BaseShaderRegister=0; // 8=MS depth, 9=MS receiver normals, 10=debug uint
        post_range.OffsetInDescriptorsFromTableStart=D3D12_DESCRIPTOR_RANGE_OFFSET_APPEND;
        D3D12_ROOT_PARAMETER post_params[2]{};
        post_params[0].ParameterType=D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;
        post_params[0].Constants.ShaderRegister=0;
        post_params[0].Constants.Num32BitValues=52; // 8 settings + 2 matrices + 12 shared PBR settings
        post_params[0].ShaderVisibility=D3D12_SHADER_VISIBILITY_PIXEL;
        post_params[1].ParameterType=D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE;
        post_params[1].DescriptorTable.NumDescriptorRanges=1;
        post_params[1].DescriptorTable.pDescriptorRanges=&post_range;
        post_params[1].ShaderVisibility=D3D12_SHADER_VISIBILITY_PIXEL;
        D3D12_ROOT_SIGNATURE_DESC post_desc{};
        post_desc.NumParameters=2;post_desc.pParameters=post_params;
        post_desc.NumStaticSamplers=3;post_desc.pStaticSamplers=material_samplers;
        post_desc.Flags=D3D12_ROOT_SIGNATURE_FLAG_ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT;
        signature.Reset();error.Reset();
        check(D3D12SerializeRootSignature(&post_desc,D3D_ROOT_SIGNATURE_VERSION_1,
            signature.GetAddressOf(),error.GetAddressOf()),"SerializePostRootSignature");
        check(device->CreateRootSignature(0,signature->GetBufferPointer(),
            signature->GetBufferSize(),IID_PPV_ARGS(post_root.GetAddressOf())),"CreatePostRootSignature");
        D3D12_GRAPHICS_PIPELINE_STATE_DESC pp{};
        pp.pRootSignature=post_root.Get();
        pp.VS={post_vs.data(),post_vs.size()};pp.PS={post_ps.data(),post_ps.size()};
        pp.RasterizerState.FillMode=D3D12_FILL_MODE_SOLID;
        pp.RasterizerState.CullMode=D3D12_CULL_MODE_NONE;
        pp.RasterizerState.DepthClipEnable=FALSE;
        pp.BlendState.RenderTarget[0].RenderTargetWriteMask=D3D12_COLOR_WRITE_ENABLE_ALL;
        pp.SampleMask=UINT_MAX;pp.PrimitiveTopologyType=D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE;
        pp.NumRenderTargets=1;pp.RTVFormats[0]=DXGI_FORMAT_R8G8B8A8_UNORM;
        pp.SampleDesc.Count=1;
        check(device->CreateGraphicsPipelineState(&pp,IID_PPV_ARGS(post_pso.GetAddressOf())),
              "CreateViewportEffectsPipelineState");
        // RC80: linear HDR effects before Streamline (same root and shader math).
        // The 8-bit post PSOs above remain unchanged for Off/Spatial/fallback.
        const auto hdr_ps=shader(shaders/L"rw_raster_post_hdr_ps.dxil");
        pp.PS={hdr_ps.data(),hdr_ps.size()};
        pp.RTVFormats[0]=DXGI_FORMAT_R16G16B16A16_FLOAT;
        check(device->CreateGraphicsPipelineState(&pp,IID_PPV_ARGS(post_hdr_pso.GetAddressOf())),
            "CreatePreDlaaHDRCompositionPSO");
        if(unified_ray.available()){
            const auto dxr_ps=shader(shaders/L"rw_raster_post_dxr_ps.dxil");
            pp.PS={dxr_ps.data(),dxr_ps.size()};
            pp.RTVFormats[0]=DXGI_FORMAT_R8G8B8A8_UNORM;
            check(device->CreateGraphicsPipelineState(&pp,IID_PPV_ARGS(post_dxr_pso.GetAddressOf())),
                "CreateUnifiedDXRBeautyPostPipelineState");
            const auto hdr_dxr_ps=shader(shaders/L"rw_raster_post_hdr_dxr_ps.dxil");
            pp.PS={hdr_dxr_ps.data(),hdr_dxr_ps.size()};
            pp.RTVFormats[0]=DXGI_FORMAT_R16G16B16A16_FLOAT;
            check(device->CreateGraphicsPipelineState(&pp,IID_PPV_ARGS(post_hdr_dxr_pso.GetAddressOf())),
                "CreatePreDlaaDXRCompositionPSO");
        }
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
        if(gas_raster_root&&unified_ray.available()){
            auto gas_range=post_range;gas_range.NumDescriptors=rw_gas_execution::layout::reflection_post_count;
            D3D12_ROOT_PARAMETER gas_params[3]={post_params[0],post_params[1],{}};
            gas_params[1].DescriptorTable.pDescriptorRanges=&gas_range;
            gas_params[2].ParameterType=D3D12_ROOT_PARAMETER_TYPE_UAV;
            gas_params[2].Descriptor.ShaderRegister=0u;gas_params[2].ShaderVisibility=D3D12_SHADER_VISIBILITY_PIXEL;
            auto gas_desc=post_desc;gas_desc.NumParameters=3u;gas_desc.pParameters=gas_params;
            gas_post_root=rw_gas_execution::d3d12::serialize_root(device.Get(),gas_desc);
            auto gas_pp=pp;gas_pp.pRootSignature=gas_post_root.Get();gas_pp.RTVFormats[0]=DXGI_FORMAT_R8G8B8A8_UNORM;
            const auto code=shader(shaders/L"gas_candidate"/L"reflection.dxil");gas_pp.PS={code.data(),code.size()};
            check(device->CreateGraphicsPipelineState(&gas_pp,IID_PPV_ARGS(gas_post_pso.GetAddressOf())),"RW_GAS_REFLECTION_PSO");
        }
#endif
        // RC64: strictly opt-in non-publishing reprojection probe. Neither
        // production output nor the RC63 Gateway ACK history is modified.
        if(aa1_reprojection){
            D3D12_DESCRIPTOR_RANGE range{};
            range.RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_SRV;
            range.BaseShaderRegister=0u;range.NumDescriptors=6u;
            range.OffsetInDescriptorsFromTableStart=D3D12_DESCRIPTOR_RANGE_OFFSET_APPEND;
            D3D12_ROOT_PARAMETER params[2]{};
            params[0].ParameterType=D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;
            params[0].Constants.ShaderRegister=0u;
            params[0].Constants.Num32BitValues=8u;
            params[0].ShaderVisibility=D3D12_SHADER_VISIBILITY_PIXEL;
            params[1].ParameterType=D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE;
            params[1].DescriptorTable.NumDescriptorRanges=1u;
            params[1].DescriptorTable.pDescriptorRanges=&range;
            params[1].ShaderVisibility=D3D12_SHADER_VISIBILITY_PIXEL;
            D3D12_ROOT_SIGNATURE_DESC rs{};rs.NumParameters=2u;rs.pParameters=params;
            rs.Flags=D3D12_ROOT_SIGNATURE_FLAG_ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT;
            signature.Reset();error.Reset();
            check(D3D12SerializeRootSignature(&rs,D3D_ROOT_SIGNATURE_VERSION_1,
                signature.GetAddressOf(),error.GetAddressOf()),"RC64SerializeReprojectionRoot");
            check(device->CreateRootSignature(0,signature->GetBufferPointer(),
                signature->GetBufferSize(),IID_PPV_ARGS(reprojection_root.GetAddressOf())),
                "RC64CreateReprojectionRoot");
            const auto reprojection_ps=shader(shaders/L"rw_raster_temporal_reproject_ps.dxil");
            auto probe=pp;probe.pRootSignature=reprojection_root.Get();
            probe.PS={reprojection_ps.data(),reprojection_ps.size()};
            probe.RTVFormats[0]=DXGI_FORMAT_R16G16B16A16_FLOAT;
            check(device->CreateGraphicsPipelineState(&probe,IID_PPV_ARGS(reprojection_pso.GetAddressOf())),
                "RC64CreateReprojectionPSO");
            if(aa1_color_reconstruction){
                const auto reconstruct_ps=shader(shaders/L"rw_raster_temporal_reconstruct_ps.dxil");
                probe.PS={reconstruct_ps.data(),reconstruct_ps.size()};
                check(device->CreateGraphicsPipelineState(&probe,IID_PPV_ARGS(reconstruction_pso.GetAddressOf())),
                    "RC65CreateReconstructionPSO");
                if(aa1_stabilize){
                    const auto stable_ps=shader(shaders/L"rw_raster_temporal_reconstruct_stable_ps.dxil");
                    probe.PS={stable_ps.data(),stable_ps.size()};
                    check(device->CreateGraphicsPipelineState(&probe,
                        IID_PPV_ARGS(reconstruction_stable_pso.GetAddressOf())),
                        "RC66CreateStabilizedReconstructionPSO");
                }
            }
            D3D12_DESCRIPTOR_HEAP_DESC sh{};sh.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
            sh.NumDescriptors=6u;sh.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
            check(device->CreateDescriptorHeap(&sh,IID_PPV_ARGS(reprojection_srv_heap.GetAddressOf())),
                "RC64CreateReprojectionSRVHeap");
            D3D12_DESCRIPTOR_HEAP_DESC rh{};rh.Type=D3D12_DESCRIPTOR_HEAP_TYPE_RTV;
            rh.NumDescriptors=aa1_color_reconstruction?2u:1u;
            check(device->CreateDescriptorHeap(&rh,IID_PPV_ARGS(reprojection_rtv_heap.GetAddressOf())),
                "RC64CreateReprojectionRTVHeap");
        }
        // Beauty-only morphological edge reconstruction. It is deliberately
        // separate from NVIDIA DLAA (which needs motion vectors/history).
        const auto edge_ps=shader(shaders/L"rw_raster_beauty_edge_aa_ps.dxil");
        pp.PS={edge_ps.data(),edge_ps.size()};
        check(device->CreateGraphicsPipelineState(&pp,IID_PPV_ARGS(beauty_edge_aa_pso.GetAddressOf())),
            "CreateBeautyEdgeAAPipelineState");
        D3D12_DESCRIPTOR_HEAP_DESC edge_heap_desc{};
        edge_heap_desc.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        edge_heap_desc.NumDescriptors=rw_beauty_reflection_maps::descriptor_count;edge_heap_desc.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
        check(device->CreateDescriptorHeap(&edge_heap_desc,
            IID_PPV_ARGS(beauty_edge_aa_srv_heap.GetAddressOf())),"CreateBeautyEdgeAASRVHeap");
        D3D12_DESCRIPTOR_HEAP_DESC post_heap_desc{};
        post_heap_desc.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        post_heap_desc.NumDescriptors=gas_post_pso?rw_gas_execution::layout::reflection_post_count:rw_beauty_reflection_maps::descriptor_count;
        post_heap_desc.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
        check(device->CreateDescriptorHeap(&post_heap_desc,
            IID_PPV_ARGS(post_srv_heap.GetAddressOf())),"CreateViewportEffectsSRVHeap");
        // A separate table prevents later t0=DLAA SRV writes from mutating
        // descriptors already referenced by the pre-DLAA HDR command list.
        check(device->CreateDescriptorHeap(&post_heap_desc,
            IID_PPV_ARGS(hdr_compose_srv_heap.GetAddressOf())),"CreatePreDlaaHDRSRVHeap");
        post_heap_desc.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_NONE;
        check(device->CreateDescriptorHeap(&post_heap_desc,IID_PPV_ARGS(post_cpu_heap.GetAddressOf())),
              "CreatePostCPUHeap");
        // All three users of post_root have the same descriptor range. Initialize
        // its extension even when the selected shader does not read maps.
        for(auto* table:{post_cpu_heap.Get(),post_srv_heap.Get(),hdr_compose_srv_heap.Get(),beauty_edge_aa_srv_heap.Get()}){
            const UINT inc=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
            auto slot=table->GetCPUDescriptorHandleForHeapStart();slot.ptr+=rw_beauty_reflection_maps::map_slot*inc;
            D3D12_SHADER_RESOURCE_VIEW_DESC view{};view.Format=DXGI_FORMAT_UNKNOWN;
            view.ViewDimension=D3D12_SRV_DIMENSION_BUFFER;view.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
            view.Buffer.NumElements=1;view.Buffer.StructureByteStride=sizeof(RwRasterMaterialInstanceV8);
            device->CreateShaderResourceView(nullptr,&view,slot);slot.ptr+=inc;
            view.Buffer.StructureByteStride=sizeof(rw_beauty_reflection_maps::CornerV3);
            device->CreateShaderResourceView(nullptr,&view,slot);slot.ptr+=inc;
            view={};view.Format=DXGI_FORMAT_R32G32B32A32_FLOAT;view.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;
            view.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;view.Texture2D.MipLevels=1u;
            for(uint32_t i=0;i<rw_beauty_reflection_maps::image_count;++i){
                device->CreateShaderResourceView(nullptr,&view,slot);slot.ptr+=inc;
            }
            rw_material_execution::bind(device.Get(),slot,dynamic_bank(nullptr,nullptr),nullptr,[](uint32_t)->ID3D12Resource*{return nullptr;});
            slot=table->GetCPUDescriptorHandleForHeapStart();slot.ptr+=rw_beauty_reflection_maps::property_index_slot*inc;
            bind_reflection_property_index(slot,nullptr);
        }
        // Depth resolve cannot use ResolveSubresource(D32_FLOAT) on D3D12.
        // Use a depth-only pixel shader that writes the closest MSAA sample
        // into the original 1x D32 texture for native grid/CAD/picking.
        if(msaa4_supported){
            const auto msaa_resolve_depth_shader=shader(shaders/L"rw_raster_msaa_depth_ps.dxil");
            D3D12_DESCRIPTOR_RANGE ms_range{};
            ms_range.RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_SRV;
            ms_range.NumDescriptors=1;ms_range.BaseShaderRegister=2;
            D3D12_ROOT_PARAMETER ms_param{};
            ms_param.ParameterType=D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE;
            ms_param.DescriptorTable.NumDescriptorRanges=1;
            ms_param.DescriptorTable.pDescriptorRanges=&ms_range;
            ms_param.ShaderVisibility=D3D12_SHADER_VISIBILITY_PIXEL;
            D3D12_ROOT_SIGNATURE_DESC ms_root{};
            ms_root.NumParameters=1;ms_root.pParameters=&ms_param;
            ms_root.Flags=D3D12_ROOT_SIGNATURE_FLAG_ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT;
            signature.Reset();error.Reset();
            check(D3D12SerializeRootSignature(&ms_root,D3D_ROOT_SIGNATURE_VERSION_1,
                signature.GetAddressOf(),error.GetAddressOf()),"SerializeMSAADepthRootSignature");
            check(device->CreateRootSignature(0,signature->GetBufferPointer(),
                signature->GetBufferSize(),IID_PPV_ARGS(msaa_depth_resolve_root.GetAddressOf())),
                "CreateMSAADepthRootSignature");
            D3D12_GRAPHICS_PIPELINE_STATE_DESC ms_ps{};
            ms_ps.pRootSignature=msaa_depth_resolve_root.Get();
            ms_ps.VS={post_vs.data(),post_vs.size()};
            ms_ps.PS={msaa_resolve_depth_shader.data(),msaa_resolve_depth_shader.size()};
            ms_ps.RasterizerState.FillMode=D3D12_FILL_MODE_SOLID;
            ms_ps.RasterizerState.CullMode=D3D12_CULL_MODE_NONE;
            ms_ps.RasterizerState.DepthClipEnable=FALSE;
            ms_ps.DepthStencilState.DepthEnable=TRUE;
            ms_ps.DepthStencilState.DepthWriteMask=D3D12_DEPTH_WRITE_MASK_ALL;
            ms_ps.DepthStencilState.DepthFunc=D3D12_COMPARISON_FUNC_ALWAYS;
            ms_ps.SampleMask=UINT_MAX;
            ms_ps.PrimitiveTopologyType=D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE;
            ms_ps.NumRenderTargets=0;ms_ps.DSVFormat=DXGI_FORMAT_D32_FLOAT;
            ms_ps.SampleDesc.Count=1;
            check(device->CreateGraphicsPipelineState(&ms_ps,
                IID_PPV_ARGS(msaa_depth_resolve_pso.GetAddressOf())),"CreateMSAADepthResolvePSO");
            D3D12_DESCRIPTOR_HEAP_DESC md{};
            md.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
            md.NumDescriptors=1;md.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
            check(device->CreateDescriptorHeap(&md,
                IID_PPV_ARGS(msaa_depth_srv_heap.GetAddressOf())),"CreateMSAADepthSRVHeap");
        }
        // Separate fullscreen raster overlay PSO, explicitly depth-tested.
        D3D12_ROOT_PARAMETER grid_param{};
        grid_param.ParameterType=D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;
        grid_param.ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
        grid_param.Constants.ShaderRegister=0;grid_param.Constants.Num32BitValues=40;
        D3D12_ROOT_SIGNATURE_DESC grid_desc{};
        grid_desc.NumParameters=1;grid_desc.pParameters=&grid_param;
        grid_desc.Flags=D3D12_ROOT_SIGNATURE_FLAG_ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT;
        signature.Reset();error.Reset();
        check(D3D12SerializeRootSignature(&grid_desc,D3D_ROOT_SIGNATURE_VERSION_1,
            signature.GetAddressOf(),error.GetAddressOf()),"SerializeGridRootSignature");
        check(device->CreateRootSignature(0,signature->GetBufferPointer(),
            signature->GetBufferSize(),IID_PPV_ARGS(grid_root.GetAddressOf())),"CreateGridRootSignature");
        const auto grid_vs=shader(shaders/L"rw_raster_grid_vs.dxil");
        const auto grid_ps=shader(shaders/L"rw_raster_grid_ps.dxil");
        D3D12_GRAPHICS_PIPELINE_STATE_DESC gp{};
        gp.pRootSignature=grid_root.Get();gp.VS={grid_vs.data(),grid_vs.size()};
        gp.PS={grid_ps.data(),grid_ps.size()};
        gp.RasterizerState.FillMode=D3D12_FILL_MODE_SOLID;
        gp.RasterizerState.CullMode=D3D12_CULL_MODE_NONE;
        gp.RasterizerState.DepthClipEnable=TRUE;
        gp.BlendState.RenderTarget[0].BlendEnable=TRUE;
        gp.BlendState.RenderTarget[0].SrcBlend=D3D12_BLEND_SRC_ALPHA;
        gp.BlendState.RenderTarget[0].DestBlend=D3D12_BLEND_INV_SRC_ALPHA;
        gp.BlendState.RenderTarget[0].BlendOp=D3D12_BLEND_OP_ADD;
        gp.BlendState.RenderTarget[0].SrcBlendAlpha=D3D12_BLEND_ONE;
        gp.BlendState.RenderTarget[0].DestBlendAlpha=D3D12_BLEND_ZERO;
        gp.BlendState.RenderTarget[0].BlendOpAlpha=D3D12_BLEND_OP_ADD;
        gp.BlendState.RenderTarget[0].RenderTargetWriteMask=D3D12_COLOR_WRITE_ENABLE_ALL;
        gp.DepthStencilState.DepthEnable=TRUE;
        gp.DepthStencilState.DepthWriteMask=D3D12_DEPTH_WRITE_MASK_ZERO;
        gp.DepthStencilState.DepthFunc=D3D12_COMPARISON_FUNC_LESS_EQUAL;
        gp.SampleMask=UINT_MAX;gp.PrimitiveTopologyType=D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE;
        gp.NumRenderTargets=1;gp.RTVFormats[0]=DXGI_FORMAT_R8G8B8A8_UNORM;
        gp.DSVFormat=DXGI_FORMAT_D32_FLOAT;gp.SampleDesc.Count=1;
        check(device->CreateGraphicsPipelineState(&gp,IID_PPV_ARGS(grid_pso.GetAddressOf())),
            "CreateGridPipelineState");
        // I4: independent native semantic-line and screen-anchored gizmo PSO.
        // Each stroke is expanded into a camera-correct physical-pixel quad in VS.
        D3D12_ROOT_PARAMETER overlay_param{};
        overlay_param.ParameterType=D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;
        overlay_param.ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
        overlay_param.Constants.ShaderRegister=0;
        overlay_param.Constants.Num32BitValues=36;
        D3D12_ROOT_SIGNATURE_DESC overlay_desc{};
        overlay_desc.NumParameters=1;overlay_desc.pParameters=&overlay_param;
        overlay_desc.Flags=D3D12_ROOT_SIGNATURE_FLAG_ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT;
        signature.Reset();error.Reset();
        check(D3D12SerializeRootSignature(&overlay_desc,D3D_ROOT_SIGNATURE_VERSION_1,
            signature.GetAddressOf(),error.GetAddressOf()),"SerializeOverlayRootSignature");
        check(device->CreateRootSignature(0,signature->GetBufferPointer(),
            signature->GetBufferSize(),IID_PPV_ARGS(overlay_root.GetAddressOf())),
            "CreateOverlayRootSignature");
        const auto stroke_vs=shader(shaders/L"rw_raster_overlay_vs.dxil");
        const auto stroke_ps=shader(shaders/L"rw_raster_overlay_ps.dxil");
        for(size_t i=0;i<overlay_pso.size();++i){
            D3D12_GRAPHICS_PIPELINE_STATE_DESC op{};
            op.pRootSignature=overlay_root.Get();
            op.VS={stroke_vs.data(),stroke_vs.size()};
            op.PS={stroke_ps.data(),stroke_ps.size()};
            op.RasterizerState.FillMode=D3D12_FILL_MODE_SOLID;
            op.RasterizerState.CullMode=D3D12_CULL_MODE_NONE;
            op.RasterizerState.DepthClipEnable=TRUE;
            op.BlendState.RenderTarget[0].BlendEnable=TRUE;
            op.BlendState.RenderTarget[0].SrcBlend=D3D12_BLEND_SRC_ALPHA;
            op.BlendState.RenderTarget[0].DestBlend=D3D12_BLEND_INV_SRC_ALPHA;
            op.BlendState.RenderTarget[0].BlendOp=D3D12_BLEND_OP_ADD;
            op.BlendState.RenderTarget[0].SrcBlendAlpha=D3D12_BLEND_ONE;
            op.BlendState.RenderTarget[0].DestBlendAlpha=D3D12_BLEND_INV_SRC_ALPHA;
            op.BlendState.RenderTarget[0].BlendOpAlpha=D3D12_BLEND_OP_ADD;
            op.BlendState.RenderTarget[0].RenderTargetWriteMask=D3D12_COLOR_WRITE_ENABLE_ALL;
            op.DepthStencilState.DepthEnable=i==0;
            op.DepthStencilState.DepthWriteMask=D3D12_DEPTH_WRITE_MASK_ZERO;
            op.DepthStencilState.DepthFunc=D3D12_COMPARISON_FUNC_LESS_EQUAL;
            op.SampleMask=UINT_MAX;
            op.PrimitiveTopologyType=D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE;
            op.NumRenderTargets=1;op.RTVFormats[0]=DXGI_FORMAT_R8G8B8A8_UNORM;
            op.DSVFormat=DXGI_FORMAT_D32_FLOAT;op.SampleDesc.Count=1;
            check(device->CreateGraphicsPipelineState(&op,IID_PPV_ARGS(overlay_pso[i].GetAddressOf())),
                "CreateOverlayPipelineState");
        }
        D3D12_DESCRIPTOR_HEAP_DESC rtv{};rtv.Type=D3D12_DESCRIPTOR_HEAP_TYPE_RTV;rtv.NumDescriptors=12;
        D3D12_DESCRIPTOR_HEAP_DESC dsv{};dsv.Type=D3D12_DESCRIPTOR_HEAP_TYPE_DSV;dsv.NumDescriptors=3;
        check(device->CreateDescriptorHeap(&rtv,IID_PPV_ARGS(rtv_heap.GetAddressOf())),"CreateRTVHeap");
        check(device->CreateDescriptorHeap(&dsv,IID_PPV_ARGS(dsv_heap.GetAddressOf())),"CreateDSVHeap");
    }
    void resize(uint32_t w,uint32_t h,uint32_t rw=0u,uint32_t rh=0u) {
        if(gas_recording_uncertain||recording_transaction.in_flight())throw std::runtime_error("RW_GPU_SUBMISSION_UNCERTAIN_SESSION_REOPEN_REQUIRED");
        if(!rw)rw=w;if(!rh)rh=h;
        if(!rw||!rh||rw>w||rh>h)throw std::runtime_error("RC81_INVALID_RENDER_EXTENT");
        if(color&&width==w&&height==h&&internal_width==rw&&internal_height==rh)return;
        color.Reset();depth.Reset();native_depth.Reset();sr_depth.Reset();
        post_color.Reset();msaa_color.Reset();msaa_depth.Reset();
        overlay_base_color.Reset();overlay_base_valid=false;overlay_base_copy_source=false;
        beauty_hdr.Reset();beauty_normals.Reset();beauty_hdr_msaa.Reset();beauty_normals_msaa.Reset();
        gas_reflection_frames.Reset();gas_reflection_weights.Reset();
        beauty_reflected_hdr.Reset();nvidia_hdr_composed_this_frame=false;
        if(!nvidia_streamline.release_frame_resources())
            throw std::runtime_error("RW08_RC75_NV_RESIZE_FREE_FAILED");
        nvidia_dlaa_output.Reset();nvidia_dlaa_frame_output=false;
        velocity_target.Reset();velocity_msaa.Reset();velocity_coverage.Reset();
        accepted_history=GpuHistorySlot{};pending_history=GpuHistorySlot{};
        history_ledger.invalidate();
        reprojection_target.Reset();reconstruction_target.Reset();
        aa1_reprojection_rendered=false;aa1_color_reconstructed=false;
        aa1_velocity_rendered=false;aa1_velocity_msaa_rendered=false;
        frame_ready=false;
        overlay_strokes.clear();overlay_revision=0;
        const auto hp=heap(D3D12_HEAP_TYPE_DEFAULT);
        const auto color_desc=texture_desc(w,h,DXGI_FORMAT_R8G8B8A8_UNORM,
                                            D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET);
        D3D12_CLEAR_VALUE cc{};cc.Format=DXGI_FORMAT_R8G8B8A8_UNORM;
        cc.Color[0]=0.085f;cc.Color[1]=0.105f;cc.Color[2]=0.13f;cc.Color[3]=1.0f;
        check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&color_desc,
            D3D12_RESOURCE_STATE_RENDER_TARGET,&cc,IID_PPV_ARGS(color.GetAddressOf())),"CreateColorRT");
        device->CreateRenderTargetView(color.Get(),nullptr,rtv_heap->GetCPUDescriptorHandleForHeapStart());
        // OFF uses the original single color target. Optional post RT is
        // created lazily only after a supported mode enables an effect.
        D3D12_SHADER_RESOURCE_VIEW_DESC color_srv{};
        color_srv.Format=DXGI_FORMAT_R8G8B8A8_UNORM;
        color_srv.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;
        color_srv.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
        color_srv.Texture2D.MipLevels=1;
        auto srv=post_cpu_heap->GetCPUDescriptorHandleForHeapStart();
        device->CreateShaderResourceView(color.Get(),&color_srv,srv);
        srv.ptr+=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        const auto depth_desc=texture_desc(w,h,DXGI_FORMAT_R32_TYPELESS,
                                            D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL);
        D3D12_CLEAR_VALUE dc{};dc.Format=DXGI_FORMAT_D32_FLOAT;dc.DepthStencil.Depth=1.0f;
        check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&depth_desc,
            D3D12_RESOURCE_STATE_DEPTH_WRITE,&dc,IID_PPV_ARGS(depth.GetAddressOf())),"CreateDepthRT");
        D3D12_DEPTH_STENCIL_VIEW_DESC depth_dsv{};
        depth_dsv.Format=DXGI_FORMAT_D32_FLOAT;
        depth_dsv.ViewDimension=D3D12_DSV_DIMENSION_TEXTURE2D;
        device->CreateDepthStencilView(depth.Get(),&depth_dsv,dsv_heap->GetCPUDescriptorHandleForHeapStart());
        D3D12_SHADER_RESOURCE_VIEW_DESC depth_srv{};
        depth_srv.Format=DXGI_FORMAT_R32_FLOAT;
        depth_srv.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;
        depth_srv.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
        depth_srv.Texture2D.MipLevels=1;
        device->CreateShaderResourceView(depth.Get(),&depth_srv,srv);
        // Technical modes do not allocate Beauty normals. Keep t7 a valid
        // typed null SRV until ensure_beauty_hdr installs the real normal;
        // HLSL will not dereference it outside Beauty, but descriptor tables
        // must remain well-formed even on non-Beauty and after resize.
        D3D12_SHADER_RESOURCE_VIEW_DESC null_normal{};
        null_normal.Format=DXGI_FORMAT_R16G16_FLOAT;
        null_normal.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;
        null_normal.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
        null_normal.Texture2D.MipLevels=1;
        auto normal_slot=post_cpu_heap->GetCPUDescriptorHandleForHeapStart();
        normal_slot.ptr+=7u*device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        device->CreateShaderResourceView(nullptr,&null_normal,normal_slot);
        // Null-safe optional MSAA descriptors. A resize must never leave
        // stale t8/t9 references to released multisampled targets when
        // Beauty AA is OFF or DXR runs without MSAA.
        const UINT srv_step=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        D3D12_SHADER_RESOURCE_VIEW_DESC null_ms{};
        null_ms.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2DMS;
        null_ms.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
        auto optional_ms=post_cpu_heap->GetCPUDescriptorHandleForHeapStart();
        optional_ms.ptr+=8u*srv_step;
        null_ms.Format=DXGI_FORMAT_R32_FLOAT;
        device->CreateShaderResourceView(nullptr,&null_ms,optional_ms);
        optional_ms.ptr+=srv_step;
        null_ms.Format=DXGI_FORMAT_R16G16_FLOAT;
        device->CreateShaderResourceView(nullptr,&null_ms,optional_ms);
        width=w;height=h;internal_width=rw;internal_height=rh;
        if(rw!=w||rh!=h){
            native_depth=depth;
            const auto low_desc=texture_desc(rw,rh,DXGI_FORMAT_R32_TYPELESS,
                D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL);
            check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&low_desc,
                D3D12_RESOURCE_STATE_DEPTH_WRITE,&dc,IID_PPV_ARGS(sr_depth.GetAddressOf())),
                "RC81_CreateLowResolutionDepth");
            // Immutable DSV slot 2 is dedicated to low-res SR. Rewriting DSV
            // slot 0 during an in-flight command list would retroactively
            // retarget the earlier Beauty draw at the wrong depth resource.
            D3D12_DEPTH_STENCIL_VIEW_DESC low_dsv{};
            low_dsv.Format=DXGI_FORMAT_D32_FLOAT;
            low_dsv.ViewDimension=D3D12_DSV_DIMENSION_TEXTURE2D;
            auto handle=dsv_heap->GetCPUDescriptorHandleForHeapStart();
            handle.ptr+=2u*device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_DSV);
            device->CreateDepthStencilView(sr_depth.Get(),&low_dsv,handle);
        }
    }
    // Depth for CAD strokes stays full-size. During SR Beauty, DSV/t1 point
    // to the reduced depth; after upscaling restore native DSV/t1, then draw
    // an unjittered depth-only pass so CAD occlusion remains exact.
    void bind_beauty_depth(ID3D12Resource* target){
        depth=target;
        D3D12_SHADER_RESOURCE_VIEW_DESC sr{};
        sr.Format=DXGI_FORMAT_R32_FLOAT;
        sr.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;
        sr.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
        sr.Texture2D.MipLevels=1;
        auto h=post_cpu_heap->GetCPUDescriptorHandleForHeapStart();
        h.ptr+=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        device->CreateShaderResourceView(target,&sr,h);
    }
    D3D12_CPU_DESCRIPTOR_HANDLE active_dsv() const {
        auto h=dsv_heap->GetCPUDescriptorHandleForHeapStart();
        if(sr_depth && depth.Get()==sr_depth.Get())
            h.ptr+=2u*device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_DSV);
        return h;
    }
    void ensure_msaa(uint32_t w,uint32_t h){
        if(!msaa4_supported)throw std::runtime_error("RW_RASTER_MSAA4_UNSUPPORTED");
        if(msaa_color&&msaa_depth)return;
        const auto hp=heap(D3D12_HEAP_TYPE_DEFAULT);
        auto color_desc=texture_desc(w,h,DXGI_FORMAT_R8G8B8A8_UNORM,
            D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET);
        color_desc.SampleDesc.Count=4;
        D3D12_CLEAR_VALUE cc{};cc.Format=DXGI_FORMAT_R8G8B8A8_UNORM;
        cc.Color[0]=.085f;cc.Color[1]=.105f;cc.Color[2]=.13f;cc.Color[3]=1.f;
        check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&color_desc,
            D3D12_RESOURCE_STATE_RENDER_TARGET,&cc,IID_PPV_ARGS(msaa_color.GetAddressOf())),
            "CreateMSAAColorRT");
        auto rtv=rtv_heap->GetCPUDescriptorHandleForHeapStart();
        rtv.ptr+=2*device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV);
        device->CreateRenderTargetView(msaa_color.Get(),nullptr,rtv);
        auto depth_desc=texture_desc(w,h,DXGI_FORMAT_R32_TYPELESS,
            D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL);
        depth_desc.SampleDesc.Count=4;
        D3D12_CLEAR_VALUE dc{};dc.Format=DXGI_FORMAT_D32_FLOAT;dc.DepthStencil.Depth=1.f;
        check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&depth_desc,
            D3D12_RESOURCE_STATE_DEPTH_WRITE,&dc,IID_PPV_ARGS(msaa_depth.GetAddressOf())),
            "CreateMSAADepthRT");
        auto dsv=dsv_heap->GetCPUDescriptorHandleForHeapStart();
        dsv.ptr+=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_DSV);
        D3D12_DEPTH_STENCIL_VIEW_DESC dsv_desc{};
        dsv_desc.Format=DXGI_FORMAT_D32_FLOAT;
        dsv_desc.ViewDimension=D3D12_DSV_DIMENSION_TEXTURE2DMS;
        device->CreateDepthStencilView(msaa_depth.Get(),&dsv_desc,dsv);
        D3D12_SHADER_RESOURCE_VIEW_DESC srv{};
        srv.Format=DXGI_FORMAT_R32_FLOAT;
        srv.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2DMS;
        srv.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
        device->CreateShaderResourceView(msaa_depth.Get(),&srv,
            msaa_depth_srv_heap->GetCPUDescriptorHandleForHeapStart());
        // Spatial MSAA4 ONLY: DLAA uses 1x depth and no 4x coverage work.
        // RC54: post shader uses exact per-sample foreground coverage, not
        // nearest depth + averaged 1x color treated as full coverage.
        const UINT srv_step=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        auto post_slot=post_cpu_heap->GetCPUDescriptorHandleForHeapStart();post_slot.ptr+=8u*srv_step;
        device->CreateShaderResourceView(msaa_depth.Get(),&srv,post_slot); // t8
    }
    void ensure_gas_reflection_guides(){
        if(gas_reflection_frames&&gas_reflection_weights)return;
        // GAS-only 1x MRTs; total primary HDR/normal/guide budget remains bounded.
        if(uint64_t(width)*height*24u>512ULL*1024ULL*1024ULL)
            throw std::runtime_error("RW_GAS_REFLECTION_GUIDE_VRAM_BUDGET");
        const auto hp=heap(D3D12_HEAP_TYPE_DEFAULT);
        const UINT stride=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV);
        const UINT inc=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        auto create=[&](ComPtr<ID3D12Resource>& res,DXGI_FORMAT format,UINT rt,UINT reg){
            if(res)return;
            auto desc=texture_desc(width,height,format,D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET);
            D3D12_CLEAR_VALUE clear{};clear.Format=format;
            check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&desc,D3D12_RESOURCE_STATE_RENDER_TARGET,
                &clear,IID_PPV_ARGS(res.GetAddressOf())),"RW_GAS_REFLECTION_GUIDE_CREATE");
            auto dst=rtv_heap->GetCPUDescriptorHandleForHeapStart();dst.ptr+=rt*stride;
            device->CreateRenderTargetView(res.Get(),nullptr,dst);
            if(gas_post_pso){
                D3D12_SHADER_RESOURCE_VIEW_DESC sr{};sr.Format=format;sr.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;
                sr.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;sr.Texture2D.MipLevels=1u;
                auto slot=post_cpu_heap->GetCPUDescriptorHandleForHeapStart();slot.ptr+=reg*inc;
                device->CreateShaderResourceView(res.Get(),&sr,slot);
            }
        };
        create(gas_reflection_frames,DXGI_FORMAT_R16G16B16A16_FLOAT,10u,rw_gas_execution::layout::reflection_frames_slot);
        create(gas_reflection_weights,DXGI_FORMAT_R16G16_FLOAT,11u,rw_gas_execution::layout::reflection_weights_slot);
    }
    void ensure_beauty_hdr(bool multisampled){
        if(beauty_hdr&&beauty_normals&&(!multisampled||(beauty_hdr_msaa&&beauty_normals_msaa)))return;
        // 8 B HDR + 4 B geometric normals, optionally 4x MSAA companions.
        // Bound allocation instead of silently consuming excessive VRAM.
        const uint64_t hdr_bytes=uint64_t(width)*height*12u*(multisampled?5u:1u);
        if(hdr_bytes>512ULL*1024ULL*1024ULL)
            throw std::runtime_error("RW_RASTER_BEAUTY_HDR_INTERMEDIATE_VRAM_BUDGET");
        const auto hp=heap(D3D12_HEAP_TYPE_DEFAULT);
        const UINT stride=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV);
        const UINT srv_step=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        auto rtv=rtv_heap->GetCPUDescriptorHandleForHeapStart();
        D3D12_SHADER_RESOURCE_VIEW_DESC sr{};sr.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;
        sr.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;sr.Texture2D.MipLevels=1;
        if(!beauty_hdr){
            auto desc=texture_desc(width,height,DXGI_FORMAT_R16G16B16A16_FLOAT,D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET);
            D3D12_CLEAR_VALUE clear{};clear.Format=DXGI_FORMAT_R16G16B16A16_FLOAT;clear.Color[3]=0.f;
            check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&desc,D3D12_RESOURCE_STATE_RENDER_TARGET,
                &clear,IID_PPV_ARGS(beauty_hdr.GetAddressOf())),"CreateBeautyHDRTarget");
            auto dst=rtv;dst.ptr+=3*stride;device->CreateRenderTargetView(beauty_hdr.Get(),nullptr,dst);
            sr.Format=DXGI_FORMAT_R16G16B16A16_FLOAT;
            auto srv=post_cpu_heap->GetCPUDescriptorHandleForHeapStart();
            device->CreateShaderResourceView(beauty_hdr.Get(),&sr,srv); // t0 beauty HDR
        }
        if(!beauty_normals){
            auto desc=texture_desc(width,height,DXGI_FORMAT_R16G16_FLOAT,D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET);
            D3D12_CLEAR_VALUE clear{};clear.Format=DXGI_FORMAT_R16G16_FLOAT;
            check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&desc,D3D12_RESOURCE_STATE_RENDER_TARGET,
                &clear,IID_PPV_ARGS(beauty_normals.GetAddressOf())),"CreateBeautyNormalsTarget");
            auto dst=rtv;dst.ptr+=4*stride;device->CreateRenderTargetView(beauty_normals.Get(),nullptr,dst);
            sr.Format=DXGI_FORMAT_R16G16_FLOAT;
            auto srv=post_cpu_heap->GetCPUDescriptorHandleForHeapStart();srv.ptr+=7*srv_step;
            device->CreateShaderResourceView(beauty_normals.Get(),&sr,srv); // t7 geometric normal
        }
        if(multisampled&&!beauty_hdr_msaa){
            auto desc=texture_desc(width,height,DXGI_FORMAT_R16G16B16A16_FLOAT,D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET);
            desc.SampleDesc.Count=4;
            D3D12_CLEAR_VALUE clear{};clear.Format=DXGI_FORMAT_R16G16B16A16_FLOAT;clear.Color[3]=0.f; // uncovered sample must not claim reflective material
            check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&desc,D3D12_RESOURCE_STATE_RENDER_TARGET,
                &clear,IID_PPV_ARGS(beauty_hdr_msaa.GetAddressOf())),"CreateBeautyHDRMSAA");
            auto dst=rtv;dst.ptr+=5*stride;device->CreateRenderTargetView(beauty_hdr_msaa.Get(),nullptr,dst);
            desc.Format=DXGI_FORMAT_R16G16_FLOAT;clear.Format=DXGI_FORMAT_R16G16_FLOAT;
            check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&desc,D3D12_RESOURCE_STATE_RENDER_TARGET,
                &clear,IID_PPV_ARGS(beauty_normals_msaa.GetAddressOf())),"CreateBeautyNormalsMSAA");
            dst=rtv;dst.ptr+=6*stride;device->CreateRenderTargetView(beauty_normals_msaa.Get(),nullptr,dst);
            D3D12_SHADER_RESOURCE_VIEW_DESC normal_ms_srv{};
            normal_ms_srv.Format=DXGI_FORMAT_R16G16_FLOAT;
            normal_ms_srv.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2DMS;
            normal_ms_srv.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
            auto post_slot=post_cpu_heap->GetCPUDescriptorHandleForHeapStart();
            post_slot.ptr+=9u*srv_step;
            device->CreateShaderResourceView(beauty_normals_msaa.Get(),&normal_ms_srv,post_slot); // t9
        }
    }
    void ensure_nvidia_dlaa_output(){
        if(nvidia_dlaa_output)return;
        if(!width||!height||uint64_t(width)*height>16777216ULL)
            throw std::runtime_error("RW08_RC75_DLAA_OUTPUT_BUDGET");
        const auto hp=heap(D3D12_HEAP_TYPE_DEFAULT);
        auto desc=texture_desc(width,height,DXGI_FORMAT_R16G16B16A16_FLOAT,
            D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS);
        check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&desc,
            D3D12_RESOURCE_STATE_UNORDERED_ACCESS,nullptr,
            IID_PPV_ARGS(nvidia_dlaa_output.GetAddressOf())),"RW08_RC75_CreateDLAAOutputUAV");
    }
    void ensure_pre_dlaa_hdr(){
        if(beauty_reflected_hdr)return;
        if(!width||!height||uint64_t(width)*height>kPixelBudget)
            throw std::runtime_error("RW08_RC80_HDR_REFLECTION_BUDGET");
        const auto hp=heap(D3D12_HEAP_TYPE_DEFAULT);
        const auto desc=texture_desc(width,height,DXGI_FORMAT_R16G16B16A16_FLOAT,
            D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET);
        D3D12_CLEAR_VALUE clear{};clear.Format=DXGI_FORMAT_R16G16B16A16_FLOAT;
        check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&desc,
            D3D12_RESOURCE_STATE_RENDER_TARGET,&clear,
            IID_PPV_ARGS(beauty_reflected_hdr.GetAddressOf())),"CreatePreDlaaHDRCompositionRT");
        auto rtv=rtv_heap->GetCPUDescriptorHandleForHeapStart();
        rtv.ptr+=9u*device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV);
        device->CreateRenderTargetView(beauty_reflected_hdr.Get(),nullptr,rtv);
    }
    // RC64 AA1D-B1: GPU-only history probe, no publication. Reprojection
    // samples only an ACK-accepted history. Rejection is encoded in alpha.
    void record_reprojection_probe(const RwRasterDrawRequestV1& request){
        aa1_reprojection_rendered=false;aa1_color_reconstructed=false;
        aa1_quality_recorded=false;aa1_quality_sample_valid=false;
        if(!aa1_reprojection||!aa1_history||!aa1_velocity_rendered||
           (aa1_color_reconstruction&&!aa1_jitter_applied)||!prepared_temporal||!reprojection_pso||!reprojection_root||
           !reprojection_srv_heap||!reprojection_rtv_heap||!beauty_hdr||
           !velocity_target||!depth||!accepted_history.populated||
           !history_ledger.accepted()||history_ledger.pending())return;
        const auto& accepted=*history_ledger.accepted();
        if(accepted.mode!=RW_RASTER_MODE_BEAUTY||
           accepted.width!=width||accepted.height!=height||
           accepted.scene_revision!=request.scene_revision||
           accepted.viewport_epoch>prepared_temporal->viewport_epoch||
           accepted.host_sequence>=prepared_temporal->sequence||
           (prepared_temporal->flags&RW_RASTER_TEMPORAL_FLAG_RESET))return;
        if(!std::isfinite(aa1_jitter_px[0])||!std::isfinite(aa1_jitter_px[1]))return;
        if(!reprojection_target){
            const auto hp=heap(D3D12_HEAP_TYPE_DEFAULT);
            const auto desc=texture_desc(width,height,DXGI_FORMAT_R16G16B16A16_FLOAT,
                D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET);
            D3D12_CLEAR_VALUE cv{};cv.Format=DXGI_FORMAT_R16G16B16A16_FLOAT;
            check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&desc,
                D3D12_RESOURCE_STATE_RENDER_TARGET,&cv,
                IID_PPV_ARGS(reprojection_target.GetAddressOf())),"RC64CreateReprojectionRT");
            device->CreateRenderTargetView(reprojection_target.Get(),nullptr,
                reprojection_rtv_heap->GetCPUDescriptorHandleForHeapStart());
        }
        if(aa1_color_reconstruction&&!reconstruction_target){
            const auto hp=heap(D3D12_HEAP_TYPE_DEFAULT);
            const auto desc=texture_desc(width,height,DXGI_FORMAT_R16G16B16A16_FLOAT,
                D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET);
            D3D12_CLEAR_VALUE cv{};cv.Format=DXGI_FORMAT_R16G16B16A16_FLOAT;
            check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&desc,
                D3D12_RESOURCE_STATE_RENDER_TARGET,&cv,
                IID_PPV_ARGS(reconstruction_target.GetAddressOf())),"RC65CreateReconstructionRT");
            auto rt=reprojection_rtv_heap->GetCPUDescriptorHandleForHeapStart();
            rt.ptr+=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV);
            device->CreateRenderTargetView(reconstruction_target.Get(),nullptr,rt);
        }
        const auto inc=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        auto handle=reprojection_srv_heap->GetCPUDescriptorHandleForHeapStart();
        const std::array<ID3D12Resource*,6> inputs={beauty_hdr.Get(),depth.Get(),velocity_target.Get(),
            accepted_history.hdr.Get(),accepted_history.depth.Get(),
            aa1_velocity_msaa_rendered?velocity_coverage.Get():nullptr};
        const std::array<DXGI_FORMAT,6> formats={DXGI_FORMAT_R16G16B16A16_FLOAT,
            DXGI_FORMAT_R32_FLOAT,DXGI_FORMAT_R16G16_FLOAT,DXGI_FORMAT_R16G16B16A16_FLOAT,
            DXGI_FORMAT_R32_FLOAT,DXGI_FORMAT_R8G8_UNORM};
        for(uint32_t i=0u;i<6u;++i){
            D3D12_SHADER_RESOURCE_VIEW_DESC sr{};sr.Format=formats[i];
            sr.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;
            sr.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
            sr.Texture2D.MipLevels=1u;
            device->CreateShaderResourceView(inputs[i],&sr,handle);handle.ptr+=inc;
        }
        const auto transition=[&](ID3D12Resource* resource,D3D12_RESOURCE_STATES before,
                                   D3D12_RESOURCE_STATES after){
            D3D12_RESOURCE_BARRIER bar{};bar.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
            bar.Transition.pResource=resource;bar.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
            bar.Transition.StateBefore=before;bar.Transition.StateAfter=after;list->ResourceBarrier(1u,&bar);
        };
        transition(beauty_hdr.Get(),D3D12_RESOURCE_STATE_RENDER_TARGET,
            D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE);
        transition(depth.Get(),D3D12_RESOURCE_STATE_DEPTH_WRITE,
            D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE);
        transition(velocity_target.Get(),D3D12_RESOURCE_STATE_RENDER_TARGET,
            D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE);
        if(aa1_velocity_msaa_rendered)transition(velocity_coverage.Get(),D3D12_RESOURCE_STATE_RENDER_TARGET,
            D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE);
        const FLOAT clear[4]={0.f,0.f,0.f,0.f};
        const auto rt=reprojection_rtv_heap->GetCPUDescriptorHandleForHeapStart();
        list->ClearRenderTargetView(rt,clear,0u,nullptr);
        list->OMSetRenderTargets(1u,&rt,FALSE,nullptr);
        list->SetGraphicsRootSignature(reprojection_root.Get());
        list->SetPipelineState(reprojection_pso.Get());
        ID3D12DescriptorHeap* heaps[]={reprojection_srv_heap.Get()};
        list->SetDescriptorHeaps(1u,heaps);
        const D3D12_VIEWPORT viewport{0,0,float(width),float(height),0,1};
        const D3D12_RECT scissor{0,0,LONG(width),LONG(height)};
        list->RSSetViewports(1,&viewport);list->RSSetScissorRects(1,&scissor);
        const float constants[8]={float(width),float(height),aa1_jitter_px[0],aa1_jitter_px[1],
            accepted_history.jitter_px[0],accepted_history.jitter_px[1],
            aa1_velocity_msaa_rendered?1.f:0.f,0.004f};
        list->SetGraphicsRoot32BitConstants(0u,8u,constants,0u);
        list->SetGraphicsRootDescriptorTable(1u,reprojection_srv_heap->GetGPUDescriptorHandleForHeapStart());
        list->IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        list->DrawInstanced(3u,1u,0u,0u);
        // RC65: independent HDR reconstruction output. It preserves the
        // original Beauty HDR alpha (coverage/material mask), unlike the
        // RC64 probe where alpha is the history acceptance diagnostic.
        if(aa1_color_reconstruction&&reconstruction_pso&&reconstruction_target){
            auto reconstruct_rt=reprojection_rtv_heap->GetCPUDescriptorHandleForHeapStart();
            reconstruct_rt.ptr+=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV);
            list->ClearRenderTargetView(reconstruct_rt,clear,0u,nullptr);
            list->OMSetRenderTargets(1u,&reconstruct_rt,FALSE,nullptr);
            list->SetPipelineState((aa1_stabilize?reconstruction_stable_pso:reconstruction_pso).Get());
            if(aa1_quality){
                if(!aa1_quality_query){
                    D3D12_QUERY_HEAP_DESC q{};q.Type=D3D12_QUERY_HEAP_TYPE_TIMESTAMP;q.Count=2u;
                    check(device->CreateQueryHeap(&q,IID_PPV_ARGS(aa1_quality_query.GetAddressOf())),
                        "RC67CreateTimestampQuery");
                    const auto hp=heap(D3D12_HEAP_TYPE_READBACK);
                    const auto desc=buffer_desc(16u);
                    check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&desc,
                        D3D12_RESOURCE_STATE_COPY_DEST,nullptr,
                        IID_PPV_ARGS(aa1_quality_query_readback.GetAddressOf())),"RC67CreateTimestampReadback");
                    check(queue->GetTimestampFrequency(&aa1_quality_timestamp_frequency),
                        "RC67GetTimestampFrequency");
                    if(!aa1_quality_timestamp_frequency)
                        throw std::runtime_error("RC67_TIMESTAMP_FREQUENCY_ZERO");
                }
                list->EndQuery(aa1_quality_query.Get(),D3D12_QUERY_TYPE_TIMESTAMP,0u);
            }
            list->DrawInstanced(3u,1u,0u,0u);
            if(aa1_quality){
                list->EndQuery(aa1_quality_query.Get(),D3D12_QUERY_TYPE_TIMESTAMP,1u);
                list->ResolveQueryData(aa1_quality_query.Get(),D3D12_QUERY_TYPE_TIMESTAMP,
                    0u,2u,aa1_quality_query_readback.Get(),0u);
                aa1_quality_recorded=true;
            }
            aa1_color_reconstructed=true;
            if(aa1_stabilize){
                std::fprintf(stderr,"[INFO] RW08_RC66_AA1DC_STABILIZATION_PASS; frame=%llu; policy=depthAwareMotionDivergence; maxWeight=0.72; publishedHDR=1\n",
                    (unsigned long long)(frame_sequence+1u));
            }
            if(aa1_trace)std::fprintf(stderr,
                "[INFO] RW08_RC65_AA1DB2_RECONSTRUCTION_PASS; frame=%llu; historyHostSequence=%llu; output=HDR16F; colorAlpha=preserved; msaa4=%u\n",
                (unsigned long long)(frame_sequence+1u),
                (unsigned long long)accepted.host_sequence,aa1_velocity_msaa_rendered?1u:0u);
        }
        if(aa1_velocity_msaa_rendered)transition(velocity_coverage.Get(),D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
            D3D12_RESOURCE_STATE_RENDER_TARGET);
        transition(velocity_target.Get(),D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
            D3D12_RESOURCE_STATE_RENDER_TARGET);
        transition(depth.Get(),D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
            D3D12_RESOURCE_STATE_DEPTH_WRITE);
        transition(beauty_hdr.Get(),D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
            D3D12_RESOURCE_STATE_RENDER_TARGET);
        aa1_reprojection_rendered=true;
        if(aa1_trace)std::fprintf(stderr,
            "[INFO] RW08_RC64_AA1DB1_REPROJECTION_PASS; frame=%llu; acceptedHostSequence=%llu; presentImageUnchanged=%u; output=RGBA16F; alpha=acceptMask; msaa4=%u\n",
            (unsigned long long)(frame_sequence+1u),(unsigned long long)accepted.host_sequence,
            aa1_color_reconstructed?0u:1u,aa1_velocity_msaa_rendered?1u:0u);
    }
    // RC63 AA1D-A: capture the *linear* 1x resolved HDR beauty and the same
    // 1x native depth used for CAD. This is before grid/gizmo/triangle overlays.
    // CopyResource is on the owning raster device, queue and fence. Two slots
    // are reused; only an explicit Gateway ACK may promote the pending slot.
    void record_temporal_history(const RwRasterDrawRequestV1& req){
        if(!aa1_history||!prepared_temporal||!beauty_hdr||!depth)return;
        if(!width||!height||uint64_t(width)*height>kPixelBudget||
           uint64_t(width)*height*24u>512ULL*1024ULL*1024ULL)
            throw std::runtime_error("RW08_RC63_HISTORY_VRAM_BUDGET");
        const auto hp=heap(D3D12_HEAP_TYPE_DEFAULT);
        const bool reuse=pending_history.hdr&&pending_history.depth;
        if(!reuse){
            const auto hdr_desc=texture_desc(width,height,DXGI_FORMAT_R16G16B16A16_FLOAT,D3D12_RESOURCE_FLAG_NONE);
            const auto depth_desc=texture_desc(width,height,DXGI_FORMAT_R32_TYPELESS,D3D12_RESOURCE_FLAG_NONE);
            check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&hdr_desc,
                D3D12_RESOURCE_STATE_COPY_DEST,nullptr,IID_PPV_ARGS(pending_history.hdr.GetAddressOf())),
                "RW08_RC63_CreatePendingHDR");
            check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&depth_desc,
                D3D12_RESOURCE_STATE_COPY_DEST,nullptr,IID_PPV_ARGS(pending_history.depth.GetAddressOf())),
                "RW08_RC63_CreatePendingDepth");
        }
        const auto barrier=[&](ID3D12Resource* resource,D3D12_RESOURCE_STATES before,
                               D3D12_RESOURCE_STATES after){
            D3D12_RESOURCE_BARRIER b{};b.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
            b.Transition.pResource=resource;b.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
            b.Transition.StateBefore=before;b.Transition.StateAfter=after;list->ResourceBarrier(1,&b);
        };
        // Reused pending slots are SRV-ready after their previous copy.
        if(reuse){
            barrier(pending_history.hdr.Get(),D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,D3D12_RESOURCE_STATE_COPY_DEST);
            barrier(pending_history.depth.Get(),D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,D3D12_RESOURCE_STATE_COPY_DEST);
        }
        ID3D12Resource* history_color=(aa1_color_reconstructed&&reconstruction_target)?
            reconstruction_target.Get():beauty_hdr.Get();
        barrier(history_color,D3D12_RESOURCE_STATE_RENDER_TARGET,D3D12_RESOURCE_STATE_COPY_SOURCE);
        barrier(depth.Get(),D3D12_RESOURCE_STATE_DEPTH_WRITE,D3D12_RESOURCE_STATE_COPY_SOURCE);
        // Store the reconstructed linear HDR frame, not the raw source,
        // otherwise temporal accumulation silently stops at one frame.
        list->CopyResource(pending_history.hdr.Get(),history_color);
        // Both resources have R32_TYPELESS storage; source is D32_FLOAT DSV,
        // future history SRV will use R32_FLOAT (same DXGI typeless family).
        list->CopyResource(pending_history.depth.Get(),depth.Get());
        barrier(depth.Get(),D3D12_RESOURCE_STATE_COPY_SOURCE,D3D12_RESOURCE_STATE_DEPTH_WRITE);
        barrier(history_color,D3D12_RESOURCE_STATE_COPY_SOURCE,D3D12_RESOURCE_STATE_RENDER_TARGET);
        barrier(pending_history.hdr.Get(),D3D12_RESOURCE_STATE_COPY_DEST,D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE);
        barrier(pending_history.depth.Get(),D3D12_RESOURCE_STATE_COPY_DEST,D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE);
        pending_history.populated=true;
        pending_history.jitter_px=aa1_jitter_applied?aa1_jitter_px:std::array<float,2>{};
        // GPU fence and raster frame sequence are attached only AFTER submit.
        (void)req;
    }
    void finish_temporal_history(const RwRasterDrawRequestV1& req){
        if(!aa1_history)return;
        if(!prepared_temporal||!pending_history.populated){history_ledger.invalidate();return;}
        rw_raster_temporal_history::Identity id{};
        id.host_sequence=prepared_temporal->sequence;id.viewport_epoch=prepared_temporal->viewport_epoch;
        id.scene_revision=req.scene_revision;id.frame_sequence=frame_sequence+1u;
        id.completed_fence=completed_fence;id.width=width;id.height=height;id.mode=req.mode;
        const bool had_pending=history_ledger.pending().has_value();
        history_ledger.stage(id,(prepared_temporal->flags&RW_RASTER_TEMPORAL_FLAG_RESET)!=0u);
        if(aa1_trace)std::fprintf(stderr,
           "[INFO] RW08_RC63_AA1DA_HISTORY_STAGED; hostSequence=%llu; viewportEpoch=%llu; scene=%llu; frame=%llu; gpuFence=%llu; acceptedBefore=%u; superseded=%u; hdr=RGBA16F; depth=R32_TYPELESS; reprojection=0\n",
           (unsigned long long)id.host_sequence,(unsigned long long)id.viewport_epoch,
           (unsigned long long)id.scene_revision,(unsigned long long)id.frame_sequence,
           (unsigned long long)id.completed_fence,history_ledger.accepted()?1u:0u,had_pending?1u:0u);
    }
    int settle_temporal_history(bool accepted,rw_raster_temporal_history::Identity receipt){
        if(!aa1_history)return 0;
        // Technical and non-Beauty frames are real presentations but never
        // produce a Beauty history slot. They break the temporal sequence.
        if(receipt.mode!=RW_RASTER_MODE_BEAUTY){reset_temporal_history();return 0;}
        const auto result=history_ledger.settle(receipt,accepted);
        if(result==rw_raster_temporal_history::Settlement::Mismatch)return -2;
        if(result==rw_raster_temporal_history::Settlement::Rejected){
            pending_history.populated=false;
            if(aa1_trace)std::fputs("[INFO] RW08_RC63_AA1DA_HISTORY_REJECTED; historyValid=0\n",stderr);
            return 0;
        }
        // The accepted slot is immutable until the next exact ACK; the old
        // accepted slot becomes the writable pending slot, never sampled now.
        std::swap(accepted_history,pending_history);
        pending_history.populated=false;
        if(aa1_trace)std::fprintf(stderr,
            "[INFO] RW08_RC63_AA1DA_HISTORY_COMMITTED; hostSequence=%llu; frame=%llu; completedFence=%llu; acceptedHDR=1; acceptedDepth=1\n",
            (unsigned long long)receipt.host_sequence,(unsigned long long)receipt.frame_sequence,
            (unsigned long long)receipt.completed_fence);
        return 0;
    }
    void reset_temporal_history(){
        history_ledger.invalidate();pending_history.populated=false;
        accepted_history.populated=false;
    }
    // RC61: private GPU velocity target. Optional jitter only in AA1C-B, no history read,
    // no depth write, no CAD/picking modification and no output-surface mutation.
    void ensure_velocity_target(){
        if(velocity_target)return;
        if(!aa1_velocity||!width||!height||uint64_t(width)*height>kPixelBudget)
            throw std::runtime_error("RW08_RC60_VELOCITY_ALLOCATION_INVALID");
        const uint64_t bytes=uint64_t(width)*height*4u;
        if(bytes>96ULL*1024ULL*1024ULL)
            throw std::runtime_error("RW08_RC60_VELOCITY_BUDGET");
        const auto desc=texture_desc(width,height,DXGI_FORMAT_R16G16_FLOAT,
            D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET);
        D3D12_CLEAR_VALUE clear{};
        clear.Format=DXGI_FORMAT_R16G16_FLOAT;
        clear.Color[0]=65504.f;clear.Color[1]=65504.f;
        const auto hp=heap(D3D12_HEAP_TYPE_DEFAULT);
        check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&desc,
            D3D12_RESOURCE_STATE_RENDER_TARGET,&clear,
            IID_PPV_ARGS(velocity_target.GetAddressOf())),"CreateRC60VelocityTarget");
        auto rtv=rtv_heap->GetCPUDescriptorHandleForHeapStart();
        rtv.ptr+=7u*device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV);
        device->CreateRenderTargetView(velocity_target.Get(),nullptr,rtv);
    }
    void ensure_msaa_velocity(){
        ensure_velocity_target();
        if(velocity_msaa&&velocity_coverage)return;
        if(!msaa4_supported||!msaa_depth||!velocity_resolve_pso||!velocity_resolve_srv_heap)
            throw std::runtime_error("RW08_RC62_MSAA_VELOCITY_UNAVAILABLE");
        const uint64_t bytes=uint64_t(width)*height*(4u*4u+2u);
        if(bytes>320ULL*1024ULL*1024ULL)
            throw std::runtime_error("RW08_RC62_MSAA_VELOCITY_BUDGET");
        const auto hp=heap(D3D12_HEAP_TYPE_DEFAULT);
        auto multi=texture_desc(width,height,DXGI_FORMAT_R16G16_FLOAT,
            D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET);
        multi.SampleDesc.Count=4u;multi.SampleDesc.Quality=0u;
        D3D12_CLEAR_VALUE clear{};clear.Format=DXGI_FORMAT_R16G16_FLOAT;
        clear.Color[0]=65504.f;clear.Color[1]=65504.f;
        check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&multi,
            D3D12_RESOURCE_STATE_RENDER_TARGET,&clear,
            IID_PPV_ARGS(velocity_msaa.GetAddressOf())),"CreateRC62MSAAVelocityTarget");
        const UINT step=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV);
        auto rtv=rtv_heap->GetCPUDescriptorHandleForHeapStart();rtv.ptr+=8u*step;
        device->CreateRenderTargetView(velocity_msaa.Get(),nullptr,rtv);
        const auto coverage=texture_desc(width,height,DXGI_FORMAT_R8G8_UNORM,
            D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET);
        D3D12_CLEAR_VALUE coverage_clear{};coverage_clear.Format=DXGI_FORMAT_R8G8_UNORM;
        check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&coverage,
            D3D12_RESOURCE_STATE_RENDER_TARGET,&coverage_clear,
            IID_PPV_ARGS(velocity_coverage.GetAddressOf())),"CreateRC62CoverageTarget");
        rtv.ptr+=step;device->CreateRenderTargetView(velocity_coverage.Get(),nullptr,rtv);
        D3D12_SHADER_RESOURCE_VIEW_DESC sr{};
        sr.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2DMS;
        sr.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
        sr.Format=DXGI_FORMAT_R16G16_FLOAT;
        auto srv=velocity_resolve_srv_heap->GetCPUDescriptorHandleForHeapStart();
        device->CreateShaderResourceView(velocity_msaa.Get(),&sr,srv);
        srv.ptr+=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        sr.Format=DXGI_FORMAT_R32_FLOAT;
        device->CreateShaderResourceView(msaa_depth.Get(),&sr,srv);
    }
    void record_velocity(const RwRasterDrawRequestV1& request,
                         const std::vector<UploadedMesh>& uploaded,
                         const std::array<float,16>& beauty_vp,
                         const std::array<float,2>& raster_displacement_px,bool multisampled,
                         bool rt_dlaa_input=false){
        aa1_velocity_rendered=false;aa1_velocity_msaa_rendered=false;
        if(!aa1_velocity||!prepared_velocity||!velocity_root||
           prepared_velocity->instances.size()!=request.instance_count)return;
        if(multisampled)ensure_msaa_velocity();else ensure_velocity_target();
        auto velocity_rtv=rtv_heap->GetCPUDescriptorHandleForHeapStart();
        const UINT rtv_step=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV);
        velocity_rtv.ptr+=(multisampled?8u:7u)*rtv_step;
        // Streamline must never read RW's private half-float INVALID sentinel.
        // Background receives zero motion for now; camera-rotation background
        // reprojection is an explicitly separate follow-up quality gate.
        const FLOAT invalid[4]={rt_dlaa_input?0.f:65504.f,rt_dlaa_input?0.f:65504.f,0.f,0.f};
        list->ClearRenderTargetView(velocity_rtv,invalid,0u,nullptr);
        auto dsv=active_dsv();
        if(multisampled)
            dsv.ptr+=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_DSV);
        list->OMSetRenderTargets(1u,&velocity_rtv,FALSE,&dsv);
        list->SetGraphicsRootSignature(velocity_root.Get());
        ID3D12PipelineState* active=nullptr;
        float vp_row[16]{};
        rw_raster_math::column_to_row(beauty_vp.data(),vp_row);
        uint32_t valid=0u;
        for(uint32_t i=0;i<request.instance_count;++i){
            const auto& instance=request.instances[i];
            const auto& mesh=uploaded[instance.mesh_index];
            const auto& motion=prepared_velocity->instances[i];
            // Pixel coverage/culling must be identical to primary Beauty.
            uint32_t face_index=0u;
            if(hdri_diag_variant==17u)face_index=1u;
            else if(hdri_diag_variant==18u)face_index=2u;
            else if(hdri_diag_variant==0u){
                const auto facing=rw_raster_facing::select(mesh.closed_outward,instance.model_column_major);
                if(facing==rw_raster_facing::Cull::Front)face_index=1u;
                else if(facing==rw_raster_facing::Cull::Back)face_index=2u;
            }
            auto* candidate=(multisampled?velocity_msaa_pso[face_index]:velocity_pso[face_index]).Get();
            if(candidate!=active){
                active=candidate;list->SetPipelineState(active);
            }
            float constants[56]{};
            rw_raster_math::column_to_row(instance.model_column_major,constants);
            std::memcpy(constants+16,vp_row,sizeof(vp_row));
            rw_raster_math::column_to_row(motion.previous_mvp.data(),constants+32);
            constants[48]=float(width);constants[49]=float(height);
            constants[50]=motion.history_valid?1.f:0.f;
            // The velocity target stores *unjittered* motion. Subtract the
            // current Beauty subpixel offset from SV_Position in PSVelocity;
            // raster coverage/depth still use the exact jittered primary VP.
            constants[52]=raster_displacement_px[0];constants[53]=raster_displacement_px[1];
            constants[54]=rt_dlaa_input?1.f:0.f;
            valid+=motion.history_valid?1u:0u;
            list->SetGraphicsRoot32BitConstants(0u,56u,constants,0u);
            list->IASetVertexBuffers(0u,1u,&mesh.vb);
            list->IASetIndexBuffer(&mesh.ib);
            list->DrawIndexedInstanced(mesh.index_count,1u,0u,0,0u);
        }
        if(multisampled){
            // Resolve using the SAME nearest-covered-depth sample as PSResolveDepth.
            // No averaged velocity across foreground and background/occlusion edges.
            const auto transition=[&](ID3D12Resource* res,D3D12_RESOURCE_STATES from,D3D12_RESOURCE_STATES to){
                D3D12_RESOURCE_BARRIER b{};b.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
                b.Transition.pResource=res;b.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
                b.Transition.StateBefore=from;b.Transition.StateAfter=to;
                list->ResourceBarrier(1u,&b);
            };
            transition(velocity_msaa.Get(),D3D12_RESOURCE_STATE_RENDER_TARGET,
                D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE);
            transition(msaa_depth.Get(),D3D12_RESOURCE_STATE_DEPTH_WRITE,
                D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE);
            const auto base=rtv_heap->GetCPUDescriptorHandleForHeapStart();
            D3D12_CPU_DESCRIPTOR_HANDLE resolved_targets[2]={base,base};
            resolved_targets[0].ptr+=7u*rtv_step;
            resolved_targets[1].ptr+=9u*rtv_step;
            list->OMSetRenderTargets(2u,resolved_targets,FALSE,nullptr);
            list->SetGraphicsRootSignature(velocity_resolve_root.Get());
            list->SetPipelineState(velocity_resolve_pso.Get());
            ID3D12DescriptorHeap* heaps[]={velocity_resolve_srv_heap.Get()};
            list->SetDescriptorHeaps(1u,heaps);
            list->SetGraphicsRootDescriptorTable(0u,
                velocity_resolve_srv_heap->GetGPUDescriptorHandleForHeapStart());
            list->IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            list->DrawInstanced(3u,1u,0u,0u);
            transition(msaa_depth.Get(),D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
                D3D12_RESOURCE_STATE_DEPTH_WRITE);
            transition(velocity_msaa.Get(),D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
                D3D12_RESOURCE_STATE_RENDER_TARGET);
            aa1_velocity_msaa_rendered=true;
            if(aa1_trace)std::fprintf(stderr,
                "[INFO] RW08_RC62_AA1CC_MSAA_VELOCITY; frame=%llu; samples=4; depthEqual=1; nearestDepthResolve=1; jitterApplied=%u\n",
                static_cast<unsigned long long>(frame_sequence+1u),aa1_jitter_applied?1u:0u);
        }
        aa1_velocity_rendered=true;
        if(aa1_trace){
            char message[240]{};
            std::snprintf(message,sizeof(message),
                "[INFO] RW08_RC60_AA1C_VELOCITY_PASS; frame=%llu; width=%u; height=%u; instances=%u; historyValid=%u; format=R16G16_FLOAT; jitterApplied=%u; depthEqual=1\n",
                static_cast<unsigned long long>(frame_sequence+1u),width,height,
                request.instance_count,valid,aa1_jitter_applied?1u:0u);
            std::fputs(message,stderr);OutputDebugStringA(message);
        }
    }
    void resolve_msaa(bool beauty_mode){
        const auto transition=[&](ID3D12Resource* res,D3D12_RESOURCE_STATES from,D3D12_RESOURCE_STATES to){
            D3D12_RESOURCE_BARRIER b{};b.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
            b.Transition.pResource=res;b.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
            b.Transition.StateBefore=from;b.Transition.StateAfter=to;
            list->ResourceBarrier(1,&b);
        };
        if(beauty_mode){
            const struct Pair {ID3D12Resource* multisample;ID3D12Resource* single;DXGI_FORMAT format;} pairs[]={
                {beauty_hdr_msaa.Get(),beauty_hdr.Get(),DXGI_FORMAT_R16G16B16A16_FLOAT},
                {beauty_normals_msaa.Get(),beauty_normals.Get(),DXGI_FORMAT_R16G16_FLOAT}};
            for(const auto& pair:pairs){
                transition(pair.multisample,D3D12_RESOURCE_STATE_RENDER_TARGET,D3D12_RESOURCE_STATE_RESOLVE_SOURCE);
                transition(pair.single,D3D12_RESOURCE_STATE_RENDER_TARGET,D3D12_RESOURCE_STATE_RESOLVE_DEST);
                list->ResolveSubresource(pair.single,0,pair.multisample,0,pair.format);
                transition(pair.single,D3D12_RESOURCE_STATE_RESOLVE_DEST,D3D12_RESOURCE_STATE_RENDER_TARGET);
                transition(pair.multisample,D3D12_RESOURCE_STATE_RESOLVE_SOURCE,D3D12_RESOURCE_STATE_RENDER_TARGET);
            }
        }else{
            transition(msaa_color.Get(),D3D12_RESOURCE_STATE_RENDER_TARGET,D3D12_RESOURCE_STATE_RESOLVE_SOURCE);
            transition(color.Get(),D3D12_RESOURCE_STATE_RENDER_TARGET,D3D12_RESOURCE_STATE_RESOLVE_DEST);
            list->ResolveSubresource(color.Get(),0,msaa_color.Get(),0,DXGI_FORMAT_R8G8B8A8_UNORM);
            transition(color.Get(),D3D12_RESOURCE_STATE_RESOLVE_DEST,D3D12_RESOURCE_STATE_RENDER_TARGET);
            transition(msaa_color.Get(),D3D12_RESOURCE_STATE_RESOLVE_SOURCE,D3D12_RESOURCE_STATE_RENDER_TARGET);
        }
        transition(msaa_depth.Get(),D3D12_RESOURCE_STATE_DEPTH_WRITE,D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE);
        const auto dsv=dsv_heap->GetCPUDescriptorHandleForHeapStart();
        list->OMSetRenderTargets(0,nullptr,FALSE,&dsv);
        list->SetGraphicsRootSignature(msaa_depth_resolve_root.Get());
        list->SetPipelineState(msaa_depth_resolve_pso.Get());
        ID3D12DescriptorHeap* heaps[]={msaa_depth_srv_heap.Get()};
        list->SetDescriptorHeaps(1,heaps);
        list->SetGraphicsRootDescriptorTable(0,
            msaa_depth_srv_heap->GetGPUDescriptorHandleForHeapStart());
        list->IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        list->DrawInstanced(3,1,0,0);
        transition(msaa_depth.Get(),D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,D3D12_RESOURCE_STATE_DEPTH_WRITE);
        const auto rtv=rtv_heap->GetCPUDescriptorHandleForHeapStart();
        list->OMSetRenderTargets(1,&rtv,FALSE,&dsv);
    }
    // Optional diagnostics: failure to obtain timestamps never blocks rendering.
    // Query resources are persistent and reused across the already-serialized
    // raster submissions. Timestamp covers Beauty command execution, not grid,
    // CAD overlays, presenter copy, or CPU preparations.
    void ensure_beauty_gpu_profile() noexcept {
        if(beauty_profile_attempted)return;
        beauty_profile_attempted=true;
        try {
            D3D12_QUERY_HEAP_DESC q{};
            q.Type=D3D12_QUERY_HEAP_TYPE_TIMESTAMP;q.Count=2;
            check(device->CreateQueryHeap(&q,IID_PPV_ARGS(beauty_timestamp_query.GetAddressOf())),
                "RC81_HF4_CreateTimestampQuery");
            const auto hp=heap(D3D12_HEAP_TYPE_READBACK);
            const auto desc=buffer_desc(16);
            check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&desc,
                D3D12_RESOURCE_STATE_COPY_DEST,nullptr,
                IID_PPV_ARGS(beauty_timestamp_readback.GetAddressOf())),
                "RC81_HF4_CreateTimestampReadback");
            check(queue->GetTimestampFrequency(&beauty_timestamp_frequency),
                "RC81_HF4_GetTimestampFrequency");
            if(!beauty_timestamp_frequency)throw std::runtime_error("RC81_HF4_TIMESTAMP_FREQUENCY_ZERO");
        }catch(...){
            beauty_timestamp_query.Reset();beauty_timestamp_readback.Reset();
            beauty_timestamp_frequency=0;
        }
    }
    void finish_beauty_gpu_profile() noexcept {
        last_beauty_gpu_ms=-1.0;
        if(!beauty_timestamp_frequency||!beauty_timestamp_readback)return;
        void* data=nullptr;
        const D3D12_RANGE read_range{0u,16u};
        if(FAILED(beauty_timestamp_readback->Map(0,&read_range,&data))||!data)return;
        uint64_t ticks[2]{};
        std::memcpy(ticks,data,sizeof(ticks));
        const D3D12_RANGE written_range{0u,0u};
        beauty_timestamp_readback->Unmap(0,&written_range);
        if(ticks[1]>ticks[0]){
            const double ms=1000.0*double(ticks[1]-ticks[0])/double(beauty_timestamp_frequency);
            if(std::isfinite(ms)&&ms>=0.&&ms<30000.)last_beauty_gpu_ms=ms;
        }
    }
    HRESULT discard_abandoned_recording() noexcept {
        // begin() calls this on every clean draw, grid and overlay acquisition.
        // Abort a sequence only for an actual abandoned or uncertain recording.
        if(const char* reason=rw_rr_capture::abandoned_recording_capture_error(
                command_list_recording,recording_transaction.in_flight()))
            rr_capture.abort(reason);
        if(!command_list_recording){
            if(rr_recording_started&&recording_transaction.in_flight())rr_runtime_failed=true;
            return S_OK;
        }
        const HRESULT closed=list->Close();
        command_list_recording=false;
        recording_transaction.discard();
        rt1b.discard_rr_recording();
        if(rr_recording_started){
            rt1b.reset_progressive_history();
            rr_recording_started=false;rr1d_frame_output=false;rr_runtime_failed=true;
            // No submitted GPU work: discard command list before SDK cleanup.
            if(SUCCEEDED(closed)&&!recording_transaction.in_flight())(void)nvidia_streamline.release_rr_resources();
            std::fputs("[ERROR] RW_RR2B_FRAME_DISCARDED; RR disabled for this session\n",stderr);
        }
        if(FAILED(closed))std::fprintf(stderr,
            "[ERROR] RW_RASTER_ABANDONED_LIST_CLOSE_FAILED hr=0x%08X\n",
            static_cast<unsigned>(closed));
        else std::fputs("[WARN] RW_RASTER_ABANDONED_RECORDING_DISCARDED\n",stderr);
        if(SUCCEEDED(closed)&&!recording_transaction.in_flight())rt_pending_stage.reset();
        // Never submit commands from a failed/partial render pass.
        return closed;
    }
    void close_recording(const char* operation) {
        check(list->Close(),operation);
        command_list_recording=false;
        recording_transaction.close();
    }
    void begin() {
        // No active recording may reference this allocator when it is reset.
        // Already submitted work is separately fenced by submit().
        if(recording_transaction.in_flight())throw std::runtime_error("RW_GPU_SUBMISSION_UNCERTAIN_SESSION_REOPEN_REQUIRED");
        const HRESULT closed=discard_abandoned_recording();
        if(FAILED(closed))throw std::runtime_error("RW_RASTER_ABANDONED_LIST_INVALID");
        const HRESULT removed=device->GetDeviceRemovedReason();
        if(FAILED(removed)){
            char failure[160]{};
            std::snprintf(failure,sizeof(failure),
                "RW_RASTER_DEVICE_REMOVED reason=0x%08X",static_cast<unsigned>(removed));
            throw std::runtime_error(failure);
        }
        const HRESULT reset=allocator->Reset();
        if(FAILED(reset)){
            const HRESULT deviceReason=device->GetDeviceRemovedReason();
            char failure[180]{};
            std::snprintf(failure,sizeof(failure),
                "ResetAllocator failed HRESULT=0x%08X deviceReason=0x%08X",
                static_cast<unsigned>(reset),static_cast<unsigned>(deviceReason));
            throw std::runtime_error(failure);
        }
        check(list->Reset(allocator.Get(),nullptr),"ResetCommandList");
        command_list_recording=true;
        recording_transaction.begin();
    }
    void submit() {
        close_recording("CloseCommandList");
        ID3D12CommandList* command_lists[]={list.Get()};
        recording_transaction.submitted();
        queue->ExecuteCommandLists(1,command_lists);
        const uint64_t value=next_fence++;
        // Once ExecuteCommandLists has returned, EVERY unsuccessful signal,
        // event registration or wait is an uncertain submission, even if the
        // driver has not yet reported a removed device. Do not retry/reset it.
        const HRESULT signalResult=queue->Signal(fence.Get(),value);
        const auto fence_wait_begin=std::chrono::steady_clock::now();
        HRESULT eventResult=S_OK;DWORD waitResult=WAIT_OBJECT_0;
        if(SUCCEEDED(signalResult)&&fence->GetCompletedValue()<value){
            eventResult=fence->SetEventOnCompletion(value,fence_event);
            if(SUCCEEDED(eventResult))waitResult=WaitForSingleObject(fence_event,30'000);
        }
        last_fence_wait_ms=std::chrono::duration<double,std::milli>(
            std::chrono::steady_clock::now()-fence_wait_begin).count();
        const uint64_t observed=fence->GetCompletedValue();
        const HRESULT deviceReason=device->GetDeviceRemovedReason();
        if(observed==UINT64_MAX||observed<value||FAILED(deviceReason)||FAILED(signalResult)||FAILED(eventResult)||waitResult!=WAIT_OBJECT_0){
            rw_gpu_runtime_log::write("raster","[ERROR] RW_MAT149_FENCE_FAILED; expected=%llu observed=%llu deviceReason=0x%08X\n",
                (unsigned long long)value,(unsigned long long)observed,(unsigned)deviceReason);
            rw_gpu_runtime_log::write("raster","[ERROR] RW_GPU_SUBMISSION_STAGE; signal=0x%08X event=0x%08X wait=0x%08X\n",
                static_cast<unsigned>(signalResult),static_cast<unsigned>(eventResult),static_cast<unsigned>(waitResult));
            char detail[128]{};
            std::snprintf(detail,sizeof(detail),"RW_GPU_FENCE_NOT_CONFIRMED_SESSION_REOPEN_REQUIRED;hr=0x%08X;exp=%llu;obs=%llu",
                static_cast<unsigned>(deviceReason),static_cast<unsigned long long>(value),static_cast<unsigned long long>(observed));
            wchar_t gasQa[2]{},finalQa[2]{},rtFenceQa[2]{};
            const bool qa=(GetEnvironmentVariableW(L"RW_GPU_GAS_QA_DIAGNOSTICS",gasQa,2u)==1u&&gasQa[0]==L'1')||
                (GetEnvironmentVariableW(L"RW_GPU_FINAL_QA_DIAGNOSTICS",finalQa,2u)==1u&&finalQa[0]==L'1')||
                (GetEnvironmentVariableW(L"RW_GPU_RT_FENCE_QA",rtFenceQa,2u)==1u&&rtFenceQa[0]==L'1');
            try { // Diagnostics must never replace the first submission failure.
            if(qa){
                // Synchronous QA-only receipt: the deferred log may be lost on child exit.
                std::fprintf(stderr,"[GPU FENCE] %s signal=0x%08X event=0x%08X wait=0x%08X\n",detail,
                    static_cast<unsigned>(signalResult),static_cast<unsigned>(eventResult),static_cast<unsigned>(waitResult));
                ComPtr<ID3D12InfoQueue> messages;
                if(SUCCEEDED(device.As(&messages))){
                    const UINT64 count=messages->GetNumStoredMessagesAllowedByRetrievalFilter();
                    for(UINT64 i=count>16u?count-16u:0u;i<count;++i){
                        SIZE_T bytes=0;
                        if(FAILED(messages->GetMessage(i,nullptr,&bytes))||!bytes||bytes>65536u)continue;
                        std::vector<uint8_t> storage(bytes);
                        auto* msg=reinterpret_cast<D3D12_MESSAGE*>(storage.data());
                        if(SUCCEEDED(messages->GetMessage(i,msg,&bytes))&&msg->pDescription)
                            std::fprintf(stderr,"[GAS D3D12] severity=%u id=%u %s\n",static_cast<unsigned>(msg->Severity),static_cast<unsigned>(msg->ID),msg->pDescription);
                    }
                }
            }
            // Live runtime may already have DRED enabled by the OS/debugger.
            // Never fabricate a breadcrumb if it is unavailable. Bounded output.
            if(FAILED(deviceReason)){
                ComPtr<ID3D12DeviceRemovedExtendedData> dred;
                if(SUCCEEDED(device.As(&dred))){
                    D3D12_DRED_AUTO_BREADCRUMBS_OUTPUT crumbs{};
                    if(SUCCEEDED(dred->GetAutoBreadcrumbsOutput(&crumbs))){
                        unsigned nodes=0;
                        for(auto* node=crumbs.pHeadAutoBreadcrumbNode;node&&nodes<8u;node=node->pNext,++nodes){
                            const UINT last=node->pLastBreadcrumbValue?*node->pLastBreadcrumbValue:0u;
                            const UINT op=node->pCommandHistory&&last<node->BreadcrumbCount?static_cast<UINT>(node->pCommandHistory[last]):UINT_MAX;
                            rw_gpu_runtime_log::write("raster","[ERROR] RW_GPU_DRED_BREADCRUMB; node=%u last=%u count=%u next_op=%u\n",nodes,last,node->BreadcrumbCount,op);
                            if(qa)std::fprintf(stderr,"[GPU DRED] node=%u last=%u count=%u next_op=%u\n",nodes,last,node->BreadcrumbCount,op);
                        }
                        if(!nodes){rw_gpu_runtime_log::write("raster","[ERROR] RW_GPU_DRED_NO_BREADCRUMBS\n");if(qa)std::puts("[GPU DRED] no breadcrumb nodes");}
                    }else if(qa)std::puts("[GPU DRED] breadcrumbs unavailable");
                    D3D12_DRED_PAGE_FAULT_OUTPUT fault{};
                    if(SUCCEEDED(dred->GetPageFaultAllocationOutput(&fault))){
                        rw_gpu_runtime_log::write("raster","[ERROR] RW_GPU_DRED_PAGE_FAULT; va=0x%llX\n",static_cast<unsigned long long>(fault.PageFaultVA));
                        if(qa)std::fprintf(stderr,"[GPU DRED] page_fault_va=0x%llX\n",static_cast<unsigned long long>(fault.PageFaultVA));
                    }else if(qa)std::puts("[GPU DRED] page fault data unavailable");
                }else if(qa)std::puts("[GPU DRED] interface unavailable");
            }
            } catch(...) { if(qa)std::fputs("[GPU DRED] diagnostic collection failed\n",stderr); }
            if(qa){std::fflush(stderr);std::fflush(stdout);}
            throw std::runtime_error(detail);
        }
        completed_fence=value;
        recording_transaction.fenced(value);
    }
    void artifact_upload_proof(const rw_artifact_ffi::Request& r,rw_artifact_ffi::Receipt& out) {
        if(frame_sequence!=0||staged_temporal||staged_dlaa_camera||rr_recording_started||
           recording_transaction.in_flight()||command_list_recording||artifact_probe_pending.texture||artifact_probe_heap)
            throw std::runtime_error("RW_TX_FFI_SESSION_BUSY_OR_UNCERTAIN");
        try {
            D3D12_DESCRIPTOR_HEAP_DESC hd{};hd.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;hd.NumDescriptors=1;
            check(device->CreateDescriptorHeap(&hd,IID_PPV_ARGS(artifact_probe_heap.GetAddressOf())),"RW_TX_FFI_CreateDescriptorHeap");
            begin();
            check(rw_artifact_stage::d3d12::record_artifact_upload(device.Get(),list.Get(),rw_artifact_ffi::view(r),
                r.max_tight,r.max_copy,r.max_texture_allocation,r.max_upload_allocation,
                artifact_probe_heap->GetCPUDescriptorHandleForHeapStart(),artifact_probe_pending),"RW_TX_FFI_ARTIFACT_UPLOAD");
            submit();
            out.completed_fence=completed_fence;
            out.dxgi_format=static_cast<uint32_t>(artifact_probe_pending.format);
            out.tight_bytes=artifact_probe_pending.tight_bytes;out.upload_bytes=artifact_probe_pending.upload_bytes;
            out.texture_allocation=artifact_probe_pending.texture_allocation_bytes;out.upload_allocation=artifact_probe_pending.upload_allocation_bytes;
            std::memcpy(out.compile_key,r.compile_key,32);std::memcpy(out.payload_sha256,r.payload_sha256,32);
            artifact_probe_pending=rw_typed_texture::d3d12::UploadResult{};artifact_probe_heap.Reset();
        } catch(...) {
            // Never drop command-referenced allocations after an uncertain submit.
            if(!recording_transaction.in_flight()&&SUCCEEDED(discard_abandoned_recording())){
                artifact_probe_pending=rw_typed_texture::d3d12::UploadResult{};artifact_probe_heap.Reset();
            }
            throw;
        }
    }
    // Same-frame readback only when the user selects VALIDITY. No new submit,
    // no readback in BEAUTY, and no diagnostic buffer used as an SDK input.
    void record_rr_validity_stats(ID3D12Resource* source) noexcept {
        if(!source)return;
        const auto desc=source->GetDesc();
        if(desc.Dimension!=D3D12_RESOURCE_DIMENSION_TEXTURE2D||desc.Format!=DXGI_FORMAT_R32_UINT||
           !desc.Width||!desc.Height||desc.Width*desc.Height>8'847'360ull)return;
        UINT rows=0;UINT64 rowBytes=0,total=0;
        D3D12_PLACED_SUBRESOURCE_FOOTPRINT fp{};
        device->GetCopyableFootprints(&desc,0,1,0,&fp,&rows,&rowBytes,&total);
        if(rows!=desc.Height||rowBytes!=desc.Width*4u||!total||total>64ull*1024ull*1024ull||
           fp.Footprint.RowPitch<rowBytes||total<fp.Offset+uint64_t(rows-1u)*fp.Footprint.RowPitch+rowBytes)return;
        if(!rr_validity_readback||rr_validity_bytes!=total){
            const auto hp=heap(D3D12_HEAP_TYPE_READBACK);
            const auto buf=buffer_desc(total);
            ComPtr<ID3D12Resource> next;
            if(FAILED(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&buf,
                D3D12_RESOURCE_STATE_COPY_DEST,nullptr,IID_PPV_ARGS(next.GetAddressOf())))){
                rw_gpu_runtime_log::write("raster","[WARN] RW_RR_GUIDE_VALIDITY_READBACK_ALLOC_FAILED\n");return;
            }
            rr_validity_readback=std::move(next);rr_validity_bytes=total;
        }
        rr_validity_footprint=fp;
        D3D12_RESOURCE_BARRIER b{};b.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
        b.Transition.pResource=source;b.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
        b.Transition.StateBefore=D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
        b.Transition.StateAfter=D3D12_RESOURCE_STATE_COPY_SOURCE;
        list->ResourceBarrier(1,&b);
        D3D12_TEXTURE_COPY_LOCATION from{},to{};
        from.pResource=source;from.Type=D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX;
        to.pResource=rr_validity_readback.Get();to.Type=D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT;to.PlacedFootprint=fp;
        list->CopyTextureRegion(&to,0,0,0,&from,nullptr);
        std::swap(b.Transition.StateBefore,b.Transition.StateAfter);list->ResourceBarrier(1,&b);
        rr_validity_pending=true;
    }
    void finish_rr_validity_stats() noexcept {
        if(!rr_validity_pending||!rr_validity_readback)return;
        rr_validity_pending=false;
        const D3D12_RANGE range{0,static_cast<SIZE_T>(rr_validity_bytes)};
        void* mapped=nullptr;
        if(FAILED(rr_validity_readback->Map(0,&range,&mapped))||!mapped){
            rw_gpu_runtime_log::write("raster","[WARN] RW_RR_GUIDE_VALIDITY_MAP_FAILED\n");return;
        }
        const auto& fp=rr_validity_footprint.Footprint;
        const auto stats=rw_rr_validity::count(static_cast<const unsigned char*>(mapped)+rr_validity_footprint.Offset,
            fp.Width,fp.Height,fp.RowPitch);
        const D3D12_RANGE empty{0,0};rr_validity_readback->Unmap(0,&empty);
        rw_gpu_runtime_log::write("raster","[INFO] RW_RR_GUIDE_VALIDITY; frame=%llu sdkFrame=%u size=%ux%u pixels=%llu primary=%llu motion=%llu sky=%llu spec=%llu zero=%llu badMaterialIndex=%llu badRadiance=%llu badNormal=%llu badDepth=%llu badMotion=%llu badMaterial=%llu\n",
            (unsigned long long)(frame_sequence+1u),nvidia_render_sequence,fp.Width,fp.Height,
            (unsigned long long)stats.pixels,(unsigned long long)stats.primary,(unsigned long long)stats.motion,
            (unsigned long long)stats.sky,(unsigned long long)stats.spec,(unsigned long long)stats.missing,
            (unsigned long long)stats.badMaterialIndex,(unsigned long long)stats.badRadiance,(unsigned long long)stats.badNormal,
            (unsigned long long)stats.badDepth,(unsigned long long)stats.badMotion,(unsigned long long)stats.badMaterial);
    }
    void set_effects(uint32_t mode,uint32_t flags,float ao_strength,float radius,float contact_strength){
        if(mode<1||mode>10||flags>31u||!std::isfinite(ao_strength)||
           !std::isfinite(radius)||!std::isfinite(contact_strength)||
           ao_strength<0||ao_strength>1||radius<2||radius>24||
           contact_strength<0||contact_strength>1)
            throw std::runtime_error("RW_RASTER_EFFECTS_INVALID");
        // Explicit capabilities: opaque raster gets 3D AO; transparent and
        // wire get MSAA only. Hidden Line remains exact and AA-free.
        const bool opaque=(mode==1||mode==4||mode==5||mode==9||mode==10);
        const bool aa_allowed=mode!=3&&mode!=6;
        if((flags&(RW_RASTER_EFFECT_NVIDIA_DLAA|RW_RASTER_EFFECT_NVIDIA_DLSS_SR)) &&
           (mode!=RW_RASTER_MODE_BEAUTY||(flags&RW_RASTER_EFFECT_FXAA)||
            ((flags&RW_RASTER_EFFECT_NVIDIA_DLAA)&&(flags&RW_RASTER_EFFECT_NVIDIA_DLSS_SR))))
            throw std::runtime_error("RC81_NVIDIA_AA_EXCLUSIVE_BEAUTY_ONLY");
        if((flags&6u)&&!opaque)throw std::runtime_error("RW_RASTER_EFFECT_UNSUPPORTED_MODE");
        if((flags&1u)&&!aa_allowed)throw std::runtime_error("RW_RASTER_AA_UNSUPPORTED_MODE");
        if((flags&1u)&&!msaa4_supported)throw std::runtime_error("RW_RASTER_MSAA4_UNSUPPORTED");
        if(flags&4u)throw std::runtime_error("RW_RASTER_CONTACT_PENDING_SHADOW_MAPS");
        auto& e=effect_modes[mode];
        e.flags=flags;e.ao_strength=ao_strength;e.ao_radius=radius;e.contact_strength=contact_strength;
    }
    void set_shadows(uint32_t mode,uint32_t enabled,float strength){
        if(mode<1||mode>10||enabled>1||!std::isfinite(strength)||strength<0||strength>1)
            throw std::runtime_error("RW_RASTER_SHADOWS_INVALID");
        if(enabled&&!(mode==1||mode==4||mode==5||mode==10))
            throw std::runtime_error("RW_RASTER_SHADOWS_UNSUPPORTED_MODE");
        auto& e=effect_modes[mode];e.shadows=enabled!=0;e.shadow_strength=strength;
    }
    void set_reflections(uint32_t mode,uint32_t enabled,float strength,float distance,float roughness,uint32_t steps){
        if(mode<1||mode>10||enabled>1||!std::isfinite(strength)||strength<0.f||strength>1.f||
           !std::isfinite(distance)||distance<.5f||distance>100.f||
           !std::isfinite(roughness)||roughness<.08f||roughness>.9f||
           !(steps==16||steps==32||steps==48||steps==64))
            throw std::runtime_error("RW_RASTER_SSR_POLICY_INVALID");
        if(enabled&&mode!=RW_RASTER_MODE_BEAUTY)
            throw std::runtime_error("RW_RASTER_SSR_BEAUTY_ONLY");
        auto& e=effect_modes[mode];e.reflections=enabled!=0;
        e.reflection_strength=strength;e.reflection_distance=distance;
        e.reflection_roughness=roughness;e.reflection_steps=steps;
    }
    // Explicit zero headers, never shader GetDimensions/Load on a null raw SRV.
    // Session owns these immutable upload resources for all outstanding draws.
    ID3D12Resource* empty_property_index(){
        if(!empty_index_buffer){const uint32_t zero[8]={};empty_index_buffer=upload(device.Get(),zero,sizeof(zero));}
        return empty_index_buffer.Get();
    }
    ID3D12Resource* dynamic_bank(ID3D12Resource* buffer,const rw_material_execution::Request* execution){
        if(execution){if(!buffer)throw std::runtime_error("RW_DYNAMIC_EXPECTED_BANK_MISSING");return buffer;}
        if(!empty_dynamic_buffer){const uint32_t zero[4]={};empty_dynamic_buffer=upload(device.Get(),zero,sizeof(zero));}
        return empty_dynamic_buffer.Get();
    }
    void bind_reflection_property_index(D3D12_CPU_DESCRIPTOR_HANDLE slot,ID3D12Resource* buffer){
        auto* bound=buffer?buffer:empty_property_index();
        D3D12_SHADER_RESOURCE_VIEW_DESC view{};view.Format=DXGI_FORMAT_R32_TYPELESS;view.ViewDimension=D3D12_SRV_DIMENSION_BUFFER;
        view.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;view.Buffer.NumElements=static_cast<UINT>(bound->GetDesc().Width/4u);
        view.Buffer.Flags=D3D12_BUFFER_SRV_FLAG_RAW;device->CreateShaderResourceView(bound,&view,slot);
    }
    struct ReflectionMapBindings {
        ID3D12Resource* maps=nullptr;
        ID3D12Resource* corners=nullptr;
        bool recorded=false;
        const rw_material_execution::Request* execution=nullptr;
        ID3D12Resource* indexed=nullptr;
        ID3D12DescriptorHeap* gas_staging=nullptr;
    };
    void postprocess(uint32_t mode,ID3D12Resource* reflection_tlas=nullptr,
                     ID3D12Resource* reflection_materials=nullptr,uint32_t material_count=0,
                     ID3D12Resource* triangle_normals=nullptr,ID3D12Resource* normal_offsets=nullptr,
                     uint32_t normal_count=0,const RwRasterBeautyRequestV1* beauty=nullptr,
                     ID3D12Resource* temporal_hdr=nullptr,
                     bool hdr_prepass=false,bool precomposed_hdr=false,
                     const float* effect_camera_override=nullptr,
                     ID3D12Resource* debug_source=nullptr,uint32_t debug_view=0u,
                     D3D12_RESOURCE_STATES debug_state=D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                     ReflectionMapBindings* reflected_maps=nullptr){
        // Physical AA is resolved from 4x geometry coverage, not an image blur.
        if(mode>=effect_modes.size()||(mode!=RW_RASTER_MODE_BEAUTY&&
            !(effect_modes[mode].flags&2u)))return;
        if(!post_root||!post_pso||!post_srv_heap||(hdr_prepass&&
            (!post_hdr_pso||!hdr_compose_srv_heap||!beauty_reflected_hdr)))
            throw std::runtime_error("RW_RASTER_POST_NOT_READY");
        if(hdr_prepass&&(mode!=RW_RASTER_MODE_BEAUTY||temporal_hdr||precomposed_hdr||
            (effect_modes[mode].flags&1u)!=0u))
            throw std::runtime_error("RW08_RC80_HDR_COMPOSE_POLICY_INVALID");
        if(!post_color&&!hdr_prepass){
            const auto hp=heap(D3D12_HEAP_TYPE_DEFAULT);
            const auto desc=texture_desc(width,height,DXGI_FORMAT_R8G8B8A8_UNORM,
                D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET);
            D3D12_CLEAR_VALUE cc{};cc.Format=DXGI_FORMAT_R8G8B8A8_UNORM;
            cc.Color[0]=.085f;cc.Color[1]=.105f;cc.Color[2]=.13f;cc.Color[3]=1.f;
            check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&desc,
                D3D12_RESOURCE_STATE_RENDER_TARGET,&cc,
                IID_PPV_ARGS(post_color.GetAddressOf())),"CreateViewportPostRT");
            auto new_rtv=rtv_heap->GetCPUDescriptorHandleForHeapStart();
            new_rtv.ptr+=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV);
            device->CreateRenderTargetView(post_color.Get(),nullptr,new_rtv);
            D3D12_SHADER_RESOURCE_VIEW_DESC aa_srv{};
            aa_srv.Format=DXGI_FORMAT_R8G8B8A8_UNORM;
            aa_srv.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;
            aa_srv.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
            aa_srv.Texture2D.MipLevels=1;
            auto slot=beauty_edge_aa_srv_heap->GetCPUDescriptorHandleForHeapStart();
            device->CreateShaderResourceView(post_color.Get(),&aa_srv,slot);
            slot.ptr+=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
            aa_srv.Format=DXGI_FORMAT_R32_FLOAT;
            device->CreateShaderResourceView(depth.Get(),&aa_srv,slot);
        }
        const auto fx=effect_modes[mode];
        // Always restore t0 for the active mode. Once technical mode wrote
        // the R8 descriptor, merely switching back to existing Beauty HDR
        // would otherwise keep reading the wrong target from the SRV heap.
        D3D12_SHADER_RESOURCE_VIEW_DESC source_srv{};
        source_srv.Format=mode==RW_RASTER_MODE_BEAUTY?
            DXGI_FORMAT_R16G16B16A16_FLOAT:DXGI_FORMAT_R8G8B8A8_UNORM;
        source_srv.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;
        source_srv.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
        source_srv.Texture2D.MipLevels=1;
        ID3D12Resource* temporal_source=(mode==RW_RASTER_MODE_BEAUTY&&temporal_hdr)?
            temporal_hdr:nullptr;
        const bool debug_uint=debug_view>=9u;
        if(debug_view && (!rr1d_frame_output||!debug_source||debug_view>10u||!precomposed_hdr))
            throw std::runtime_error("RW_GPU_DEBUG_SOURCE_UNAVAILABLE");
        if(debug_view && !debug_uint){temporal_source=debug_source;source_srv.Format=debug_source->GetDesc().Format;}
        // A typed UINT SRV is required; never reinterpret uint IDs as float pixels.
        auto debug_slot=post_cpu_heap->GetCPUDescriptorHandleForHeapStart();
        debug_slot.ptr+=10u*device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        D3D12_SHADER_RESOURCE_VIEW_DESC debug_uint_srv=source_srv;
        debug_uint_srv.Format=DXGI_FORMAT_R32_UINT;
        device->CreateShaderResourceView(debug_uint?debug_source:nullptr,&debug_uint_srv,debug_slot);
        device->CreateShaderResourceView(temporal_source?temporal_source:
            (mode==RW_RASTER_MODE_BEAUTY?beauty_hdr.Get():color.Get()),
            &source_srv,post_cpu_heap->GetCPUDescriptorHandleForHeapStart());
        const bool dxr_reflection=mode==RW_RASTER_MODE_BEAUTY&&fx.reflections&&
            !precomposed_hdr&&reflection_tlas&&reflection_materials&&triangle_normals&&normal_offsets&&
            (hdr_prepass?post_hdr_dxr_pso.Get()!=nullptr:post_dxr_pso.Get()!=nullptr)&&
            material_count&&normal_count&&beauty;
        const bool gas_reflection=reflected_maps&&reflected_maps->gas_staging;
        if(gas_reflection&&(!dxr_reflection||hdr_prepass||precomposed_hdr||!gas_post_pso||!gas_post_root))throw std::runtime_error("RW_GAS_REFLECTION_POST_SCOPE");
        if(dxr_reflection){
            const UINT inc=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
            auto slot=post_cpu_heap->GetCPUDescriptorHandleForHeapStart();slot.ptr+=2*inc;
            D3D12_SHADER_RESOURCE_VIEW_DESC tlas_srv{};
            tlas_srv.ViewDimension=D3D12_SRV_DIMENSION_RAYTRACING_ACCELERATION_STRUCTURE;
            tlas_srv.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
            tlas_srv.RaytracingAccelerationStructure.Location=reflection_tlas->GetGPUVirtualAddress();
            device->CreateShaderResourceView(nullptr,&tlas_srv,slot);
            slot.ptr+=inc;
            D3D12_SHADER_RESOURCE_VIEW_DESC colors_srv{};
            colors_srv.Format=DXGI_FORMAT_UNKNOWN;
            colors_srv.ViewDimension=D3D12_SRV_DIMENSION_BUFFER;
            colors_srv.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
            colors_srv.Buffer.NumElements=material_count*3;
            colors_srv.Buffer.StructureByteStride=sizeof(float)*4;
            device->CreateShaderResourceView(reflection_materials,&colors_srv,slot);
            slot.ptr+=inc;
            colors_srv.Buffer.NumElements=normal_count;
            colors_srv.Buffer.StructureByteStride=sizeof(float)*3;
            device->CreateShaderResourceView(triangle_normals,&colors_srv,slot); // t4: float3 / triangle corner
            slot.ptr+=inc;
            colors_srv.Buffer.NumElements=material_count;
            colors_srv.Buffer.StructureByteStride=sizeof(uint32_t);
            device->CreateShaderResourceView(normal_offsets,&colors_srv,slot); // t5
            slot.ptr+=inc;
            D3D12_SHADER_RESOURCE_VIEW_DESC ibl{};
            ibl.Format=DXGI_FORMAT_R32_TYPELESS;ibl.ViewDimension=D3D12_SRV_DIMENSION_BUFFER;
            ibl.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
            ibl.Buffer.NumElements=UINT((beauty->lighting_mode==1||beauty->environment==0?16u:
                (studio_ibl_gpu?studio_ibl_gpu->GetDesc().Width:16u))/4u);
            ibl.Buffer.Flags=D3D12_BUFFER_SRV_FLAG_RAW;
            ID3D12Resource* ibl_gpu=(beauty->lighting_mode==1||beauty->environment==0)?
                empty_studio_ibl_gpu.Get():studio_ibl_gpu.Get();
            device->CreateShaderResourceView(ibl_gpu,&ibl,slot); // t6 identical RWIB asset as primary
            // S153: bind the exact existing GPU images, not a second texture upload.
            const bool mapped=reflected_maps&&reflected_maps->maps&&reflected_maps->corners;
            slot=post_cpu_heap->GetCPUDescriptorHandleForHeapStart();
            slot.ptr+=rw_beauty_reflection_maps::map_slot*inc;
            colors_srv.Buffer.NumElements=mapped&&!gas_reflection?material_count:1u;
            colors_srv.Buffer.StructureByteStride=sizeof(RwRasterMaterialInstanceV8);
            device->CreateShaderResourceView(mapped?reflected_maps->maps:nullptr,&colors_srv,slot);
            slot.ptr+=inc;
            colors_srv.Buffer.NumElements=mapped?normal_count:1u;
            colors_srv.Buffer.StructureByteStride=sizeof(rw_beauty_reflection_maps::CornerV3);
            device->CreateShaderResourceView(mapped?reflected_maps->corners:nullptr,&colors_srv,slot);
            slot.ptr+=inc;
            if(gas_reflection){
                // Copy exact material/VM/GAS/region descriptors from CPU-only staging.
                const auto table=rw_gas_execution::layout::reflection();
                auto from=reflected_maps->gas_staging->GetCPUDescriptorHandleForHeapStart();from.ptr+=table.fixed.first*inc;
                device->CopyDescriptorsSimple(table.count-table.fixed.first,slot,from,D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
            }else{
            for(uint32_t i=0;i<rw_beauty_reflection_maps::image_count;++i){
                ID3D12Resource* image=mapped&&i<base_color_images.size()?base_color_images[i].Get():nullptr;
                D3D12_SHADER_RESOURCE_VIEW_DESC view{};view.Format=image?image->GetDesc().Format:DXGI_FORMAT_R32G32B32A32_FLOAT;
                view.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;
                view.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
                view.Texture2D.MipLevels=image?image->GetDesc().MipLevels:1u;
                device->CreateShaderResourceView(image,&view,slot);slot.ptr+=inc;
            }
            const auto* execution=mapped?reflected_maps->execution:nullptr;
            rw_material_execution::bind(device.Get(),slot,dynamic_bank(dynamic_material_buffer.Get(),execution),execution,[&](uint32_t index){return base_color_images[index].Get();});
            slot=post_cpu_heap->GetCPUDescriptorHandleForHeapStart();slot.ptr+=rw_beauty_reflection_maps::property_index_slot*inc;
            bind_reflection_property_index(slot,mapped?reflected_maps->indexed:nullptr);
            }
        }
        {
            // Publish only initialized active ranges from CPU-only descriptors.
            // The HDR and ordinary post tables remain distinct for a command list.
            const UINT inc=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
            const auto src=post_cpu_heap->GetCPUDescriptorHandleForHeapStart();
            const auto dst=(hdr_prepass?hdr_compose_srv_heap.Get():post_srv_heap.Get())->GetCPUDescriptorHandleForHeapStart();
            device->CopyDescriptorsSimple(2u,dst,src,D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
            if(dxr_reflection){
                auto from=src,to=dst;from.ptr+=2u*inc;to.ptr+=2u*inc;
                device->CopyDescriptorsSimple(5u,to,from,D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
                from=src;to=dst;from.ptr+=rw_beauty_reflection_maps::map_slot*inc;to.ptr+=rw_beauty_reflection_maps::map_slot*inc;
                device->CopyDescriptorsSimple((gas_reflection?rw_gas_execution::layout::reflection().count:rw_beauty_reflection_maps::descriptor_count)-rw_beauty_reflection_maps::map_slot,to,from,D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
                if(gas_reflection){
                    if(!gas_reflection_frames||!gas_reflection_weights)throw std::runtime_error("RW_GAS_REFLECTION_GUIDE_MISSING");
                    from=src;to=dst;from.ptr+=rw_gas_execution::layout::reflection_frames_slot*inc;to.ptr+=rw_gas_execution::layout::reflection_frames_slot*inc;
                    device->CopyDescriptorsSimple(2u,to,from,D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
                }
            }
            // AO in BOTH raster and DXR Beauty reads the existing geometric
            // normal at t7. Copy it to the immutable pre-DLAA descriptor table
            // independently of whether ray-traced reflections are enabled.
            {
                auto from=src,to=dst;from.ptr+=7u*inc;to.ptr+=7u*inc;
                device->CopyDescriptorsSimple(1u,to,from,D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
            }
            auto from=src,to=dst;from.ptr+=8u*inc;to.ptr+=8u*inc;
            device->CopyDescriptorsSimple(3u,to,from,D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        }
        const auto transition=[&](ID3D12Resource* res,D3D12_RESOURCE_STATES before,
                                   D3D12_RESOURCE_STATES after){
            D3D12_RESOURCE_BARRIER b{};b.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
            b.Transition.pResource=res;
            b.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
            b.Transition.StateBefore=before;b.Transition.StateAfter=after;
            list->ResourceBarrier(1,&b);
        };
        if(gas_reflection){
            transition(gas_reflection_frames.Get(),D3D12_RESOURCE_STATE_RENDER_TARGET,D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE);
            transition(gas_reflection_weights.Get(),D3D12_RESOURCE_STATE_RENDER_TARGET,D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE);
        }
        const bool beauty_hdr_mode=mode==RW_RASTER_MODE_BEAUTY;
        const bool beauty_msaa=beauty_hdr_mode&&(fx.flags&1u)!=0u && !rr1d_frame_output;
        if(beauty_msaa){
            transition(msaa_depth.Get(),D3D12_RESOURCE_STATE_DEPTH_WRITE,D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE);
            transition(beauty_normals_msaa.Get(),D3D12_RESOURCE_STATE_RENDER_TARGET,D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE);
        }
        ID3D12Resource* source_color=temporal_source?temporal_source:
            (beauty_hdr_mode?beauty_hdr.Get():color.Get());
        const bool nvidia_source=beauty_hdr_mode &&
            (nvidia_dlaa_frame_output||rr1d_frame_output) &&
            source_color==nvidia_dlaa_output.Get();
        const auto src_state=(debug_view&&!debug_uint)?debug_state:nvidia_source?D3D12_RESOURCE_STATE_UNORDERED_ACCESS:
            D3D12_RESOURCE_STATE_RENDER_TARGET;
        if(debug_uint)transition(debug_source,debug_state,D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE);
        transition(source_color,src_state,D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE);
        // The final NVIDIA HDR pass only tone-maps pixels; it does not read
        // depth/normals. Avoid unnecessary D3D12 barriers and post-DLAA masks.
        if(!precomposed_hdr){
            if(beauty_hdr_mode)transition(beauty_normals.Get(),D3D12_RESOURCE_STATE_RENDER_TARGET,
                D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE);
            transition(depth.Get(),D3D12_RESOURCE_STATE_DEPTH_WRITE,D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE);
        }
        const UINT stride=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV);
        auto rtv=rtv_heap->GetCPUDescriptorHandleForHeapStart();
        rtv.ptr+=(hdr_prepass?9u:1u)*stride;
        list->OMSetRenderTargets(1,&rtv,FALSE,nullptr);
        list->SetGraphicsRootSignature(gas_reflection?gas_post_root.Get():post_root.Get());
        list->SetPipelineState(gas_reflection?gas_post_pso.Get():hdr_prepass?
            (dxr_reflection?post_hdr_dxr_pso.Get():post_hdr_pso.Get()):
            (dxr_reflection?post_dxr_pso.Get():post_pso.Get()));
        ID3D12DescriptorHeap* heaps[]={hdr_prepass?
            hdr_compose_srv_heap.Get():post_srv_heap.Get()};
        list->SetDescriptorHeaps(1,heaps);
        // Bit 32 is INTERNAL post policy: successful NVIDIA HDR output already
        // includes reconstructed background/silhouette; never re-cut with D32.
        const uint32_t effect_flags=precomposed_hdr?(rr1d_frame_output?0u:(fx.flags&1u)):
            ((fx.flags&3u)|(fx.reflections?8u:0u));
        uint32_t aov_flag=0u;
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
        if(gas_reflection&&gas_reflection_aov_bytes)aov_flag=RW_GAS_REFLECTION_AOV_FLAG;
#endif
        float constants[52]={float(width),float(height),float(effect_flags|aov_flag|
            (beauty_hdr_mode?16u:0u)|(nvidia_source?32u:0u)),
            precomposed_hdr?0.0f:fx.ao_strength,
            fx.ao_radius,fx.reflection_strength,fx.reflection_distance,
            float(dxr_reflection?rw_raster_reflection_budget::dxr_samples(width,height,fx.reflection_steps):
                fx.reflection_steps)};
        // The pre-DLAA receiver depth is rasterized with the jittered
        // primary VP. Its SSR/AO ray reconstruction MUST use the same VP;
        // the final post (after DLAA) keeps the unjittered editor camera.
        const float* effect_camera=effect_camera_override?effect_camera_override:last_camera.data();
        if(!precomposed_hdr){
            float inverse[16]{},inverse_row[16]{};
            if(!rw_raster_math::inverse_column(effect_camera,inverse))
                throw std::runtime_error("RW_RASTER_AO_INVERSE_VIEW_PROJECTION_FAILED");
            rw_raster_math::column_to_row(inverse,inverse_row);
            std::copy(inverse_row,inverse_row+16,constants+8);
            float vp_row[16]{};rw_raster_math::column_to_row(effect_camera,vp_row);
            std::copy(vp_row,vp_row+16,constants+24);
        }
        if(beauty){
            constants[40]=beauty->ambient;constants[41]=beauty->environment;
            constants[42]=beauty->key;constants[43]=beauty->fill;
            constants[44]=beauty->rim;constants[45]=beauty->exposure;
            constants[46]=float(beauty->lighting_mode);
            constants[47]=environment_rotation_deg*0.01745329251994329577f;
            std::copy(beauty->camera_position_xyz,beauty->camera_position_xyz+3,constants+48);
        }
        constants[51]=float(debug_view);
        list->SetGraphicsRoot32BitConstants(0,52,constants,0);
        list->SetGraphicsRootDescriptorTable(1,
            heaps[0]->GetGPUDescriptorHandleForHeapStart());
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
        if(gas_reflection){
            if(!gas_reflection_aov)throw std::runtime_error("RW_GAS_REFLECTION_AOV_MISSING");
            list->SetGraphicsRootUnorderedAccessView(2,gas_reflection_aov->GetGPUVirtualAddress());
        }
#endif
        list->IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        list->DrawInstanced(3,1,0,0);
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
        if(gas_reflection&&gas_reflection_aov_bytes){D3D12_RESOURCE_BARRIER barrier{};barrier.Type=D3D12_RESOURCE_BARRIER_TYPE_UAV;barrier.UAV.pResource=gas_reflection_aov.Get();list->ResourceBarrier(1,&barrier);}
#endif
        if(gas_reflection){
            transition(gas_reflection_frames.Get(),D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,D3D12_RESOURCE_STATE_RENDER_TARGET);
            transition(gas_reflection_weights.Get(),D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,D3D12_RESOURCE_STATE_RENDER_TARGET);
        }
        if(dxr_reflection&&reflected_maps&&reflected_maps->maps&&reflected_maps->corners)reflected_maps->recorded=true;
        if(hdr_prepass){
            // Destination stays RENDER_TARGET, the exact state required by
            // Streamline's ScalingInputColor tag on this same command list.
            transition(depth.Get(),D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,D3D12_RESOURCE_STATE_DEPTH_WRITE);
            transition(beauty_normals.Get(),D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,D3D12_RESOURCE_STATE_RENDER_TARGET);
            transition(source_color,D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,src_state);
            auto main_rtv=rtv_heap->GetCPUDescriptorHandleForHeapStart();
            // SR HDR is low-res while the native color RT is full-size.
            // Do not bind a mismatched low-resolution DSV to that RTV.
            list->OMSetRenderTargets(1,&main_rtv,FALSE,nullptr);
            return;
        }
        if(beauty_msaa){
            // Post and AA are independent descriptor heaps. Updating t0 of
            // the in-flight post heap would silently redirect BOTH draws.
            transition(post_color.Get(),D3D12_RESOURCE_STATE_RENDER_TARGET,
                D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE);
            auto main_rtv=rtv_heap->GetCPUDescriptorHandleForHeapStart();
            list->OMSetRenderTargets(1,&main_rtv,FALSE,nullptr);
            list->SetPipelineState(beauty_edge_aa_pso.Get());
            ID3D12DescriptorHeap* aa_heaps[]={beauty_edge_aa_srv_heap.Get()};
            list->SetDescriptorHeaps(1,aa_heaps);
            list->SetGraphicsRootDescriptorTable(1,
                beauty_edge_aa_srv_heap->GetGPUDescriptorHandleForHeapStart());
            list->DrawInstanced(3,1,0,0);
            transition(post_color.Get(),D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
                D3D12_RESOURCE_STATE_RENDER_TARGET);
        }else{
            transition(post_color.Get(),D3D12_RESOURCE_STATE_RENDER_TARGET,D3D12_RESOURCE_STATE_COPY_SOURCE);
            transition(color.Get(),beauty_hdr_mode?D3D12_RESOURCE_STATE_RENDER_TARGET:
                D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,D3D12_RESOURCE_STATE_COPY_DEST);
            list->CopyResource(color.Get(),post_color.Get());
            transition(color.Get(),D3D12_RESOURCE_STATE_COPY_DEST,D3D12_RESOURCE_STATE_RENDER_TARGET);
            transition(post_color.Get(),D3D12_RESOURCE_STATE_COPY_SOURCE,D3D12_RESOURCE_STATE_RENDER_TARGET);
        }
        if(!precomposed_hdr){
            transition(depth.Get(),D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,D3D12_RESOURCE_STATE_DEPTH_WRITE);
            if(beauty_hdr_mode)transition(beauty_normals.Get(),D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
                D3D12_RESOURCE_STATE_RENDER_TARGET);
        }
        if(beauty_msaa){
            transition(msaa_depth.Get(),D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,D3D12_RESOURCE_STATE_DEPTH_WRITE);
            transition(beauty_normals_msaa.Get(),D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,D3D12_RESOURCE_STATE_RENDER_TARGET);
        }
        if(beauty_hdr_mode)transition(source_color,D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,src_state);
        if(debug_uint)transition(debug_source,D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,debug_state);
        // Non-Beauty source_color equals color, which is already restored above.
        // Restore the original target for triangle wire, grid and native strokes.
        rtv=rtv_heap->GetCPUDescriptorHandleForHeapStart();
        const auto dsv=active_dsv();
        list->OMSetRenderTargets(1,&rtv,FALSE,&dsv);
    }
    void ensure_shadow_map(){
        if(shadow_depth)return;
        const auto hp=heap(D3D12_HEAP_TYPE_DEFAULT);
        auto desc=texture_desc(kShadowMapSize,kShadowMapSize,DXGI_FORMAT_R32_TYPELESS,
            D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL);
        D3D12_CLEAR_VALUE clear{};clear.Format=DXGI_FORMAT_D32_FLOAT;
        clear.DepthStencil.Depth=1.0f;
        check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&desc,
            D3D12_RESOURCE_STATE_DEPTH_WRITE,&clear,
            IID_PPV_ARGS(shadow_depth.GetAddressOf())),"CreateKeyShadowMap");
        D3D12_DESCRIPTOR_HEAP_DESC hd{};hd.Type=D3D12_DESCRIPTOR_HEAP_TYPE_DSV;
        hd.NumDescriptors=1;
        check(device->CreateDescriptorHeap(&hd,IID_PPV_ARGS(shadow_dsv_heap.GetAddressOf())),
              "CreateKeyShadowDSVHeap");
        D3D12_DEPTH_STENCIL_VIEW_DESC dsv{};dsv.Format=DXGI_FORMAT_D32_FLOAT;
        dsv.ViewDimension=D3D12_DSV_DIMENSION_TEXTURE2D;
        device->CreateDepthStencilView(shadow_depth.Get(),&dsv,
            shadow_dsv_heap->GetCPUDescriptorHandleForHeapStart());
    }
    void configure_beauty_resources(bool needs_ibl,bool shadows){
        // RAW ByteAddressBuffer t0 (not a structured or typed texture).
        ID3D12Resource* ibl=(needs_ibl?studio_ibl_gpu:empty_studio_ibl_gpu).Get();
        // RT6-1A HF2: Studio-only must bind a real dummy IBL buffer.
        // Fail closed with a diagnostic rather than dereferencing nullptr.
        if(!ibl)throw std::runtime_error("RW_RT6_STUDIO_IBL_BINDING_MISSING");
        auto* shadow=shadows?shadow_depth.Get():nullptr;
        if(beauty_common_generation&&beauty_bound_ibl.Get()==ibl&&beauty_bound_shadow.Get()==shadow)return;
        // Descriptors describe identity/layout, not current texture contents.
        // Frame-to-frame shadow writes do not require new descriptors.
        D3D12_SHADER_RESOURCE_VIEW_DESC raw{};
        raw.Format=DXGI_FORMAT_R32_TYPELESS;
        raw.ViewDimension=D3D12_SRV_DIMENSION_BUFFER;
        raw.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
        raw.Buffer.NumElements=UINT(ibl->GetDesc().Width/4);
        raw.Buffer.Flags=D3D12_BUFFER_SRV_FLAG_RAW;
        auto common=beauty_common_cpu_heap->GetCPUDescriptorHandleForHeapStart();
        device->CreateShaderResourceView(ibl,&raw,common);
        common.ptr+=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        D3D12_SHADER_RESOURCE_VIEW_DESC depth_view{};
        depth_view.Format=DXGI_FORMAT_R32_FLOAT;
        depth_view.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;
        depth_view.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
        depth_view.Texture2D.MipLevels=1;
        // A valid null SRV is used when shadows are off; the shader never samples it.
        device->CreateShaderResourceView(shadows?shadow_depth.Get():nullptr,&depth_view,common);
        auto cpu=beauty_resource_heap->GetCPUDescriptorHandleForHeapStart();
        const UINT common_step=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        device->CopyDescriptorsSimple(2u,cpu,beauty_common_cpu_heap->GetCPUDescriptorHandleForHeapStart(),D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        cpu.ptr+=2u*common_step;
        D3D12_SHADER_RESOURCE_VIEW_DESC null_color{};null_color.Format=DXGI_FORMAT_R32G32B32A32_FLOAT;
        null_color.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;null_color.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;null_color.Texture2D.MipLevels=1;
        for(uint32_t slot=0;slot<rw_raster_material_records::texture_slots;++slot){device->CreateShaderResourceView(nullptr,&null_color,cpu);cpu.ptr+=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);}
        // t7 is initialized even for legacy untextured draws; shader guards access.
        D3D12_SHADER_RESOURCE_VIEW_DESC null_maps{};null_maps.Format=DXGI_FORMAT_UNKNOWN;
        null_maps.ViewDimension=D3D12_SRV_DIMENSION_BUFFER;
        null_maps.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
        null_maps.Buffer.NumElements=1u;null_maps.Buffer.StructureByteStride=sizeof(RwRasterMaterialInstanceV8);
        device->CreateShaderResourceView(nullptr,&null_maps,cpu);
        cpu.ptr+=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        rw_material_execution::bind(device.Get(),cpu,dynamic_bank(nullptr,nullptr),nullptr,[](uint32_t)->ID3D12Resource*{return nullptr;});
        bind_primary_property_index(cpu,nullptr);
        beauty_bound_ibl=ibl;beauty_bound_shadow=shadow;
        if(beauty_common_generation==UINT64_MAX){beauty_common_generation=0;compiled_common_generation=0;}
        ++beauty_common_generation;
    }
    // RC54-HF2-F: explicit one-shot, diagnostic-only Primary Beauty pixel capture.
    // NEVER used in production: requires RW_HDRI_CAPTURE=1 AND a sentinel file
    // created by the artist in the source working directory. No new GPU owner,
    // global resource, readback ABI, or automatic capture on ordinary frames.
    void capture_primary_hdri_if_requested(const RwRasterDrawRequestV1& request,
                                           const RwRasterBeautyRequestV1* beauty,
                                           const std::vector<UploadedMesh>& uploaded){
        if(hdri_capture_attempted||request.mode!=RW_RASTER_MODE_BEAUTY||!beauty||
           !beauty_hdr||!color||!depth||request.instance_count==0u||
           beauty->environment<=0.0f||
           !(beauty->lighting_mode==0u||beauty->lighting_mode==2u))return;
        wchar_t enabled[8]{};
        if(GetEnvironmentVariableW(L"RW_HDRI_CAPTURE",enabled,8u)!=1u||enabled[0]!=L'1')return;
        const fs::path trigger=L"RW_HDRI_CAPTURE_NOW.flag";
        std::error_code ec;
        if(!fs::exists(trigger,ec)||ec)return;
        hdri_capture_attempted=true; // do not spam a broken debug capture per frame
        try{
            // The probe repurposes the existing R16G16_FLOAT normal target.
            // MSAA resolve and reflection sampling would corrupt its metadata;
            // require exact 1x primary pixels with reflections disabled.
            const bool face_probe=hdri_diag_variant==19u;
            if(face_probe&&((effect_modes[request.mode].flags&1u)!=0u||
               effect_modes[request.mode].reflections))
                throw std::runtime_error("RW_HDRI_FACE_PROBE_REQUIRES_AA_AND_REFLECTIONS_OFF");
            const uint32_t count=face_probe?4u:3u;
            const std::array<ID3D12Resource*,4> source={beauty_hdr.Get(),color.Get(),depth.Get(),beauty_normals.Get()};
            const std::array<D3D12_RESOURCE_STATES,4> states={
                D3D12_RESOURCE_STATE_RENDER_TARGET,D3D12_RESOURCE_STATE_RENDER_TARGET,
                D3D12_RESOURCE_STATE_DEPTH_WRITE,D3D12_RESOURCE_STATE_RENDER_TARGET};
            const std::array<uint32_t,4> bytes_per_pixel={8u,4u,4u,4u};
            const std::array<const char*,4> suffix={"hdr_rgba16f","final_rgba8","depth_f32","face_probe_rg16f"};
            std::array<D3D12_PLACED_SUBRESOURCE_FOOTPRINT,4> fp{};
            std::array<UINT64,4> copy_bytes{};
            std::array<ComPtr<ID3D12Resource>,4> staging{};
            const auto hp=heap(D3D12_HEAP_TYPE_READBACK);
            for(uint32_t i=0u;i<count;++i){
                const auto desc=source[i]->GetDesc();
                if(desc.Width!=width||desc.Height!=height||desc.SampleDesc.Count!=1u)
                    throw std::runtime_error("RW_HDRI_CAPTURE_SOURCE_FORMAT");
                UINT rows=0u;UINT64 row_bytes=0u,total=0u;
                device->GetCopyableFootprints(&desc,0u,1u,0u,&fp[i],&rows,&row_bytes,&total);
                if(rows!=height||row_bytes!=uint64_t(width)*bytes_per_pixel[i]||
                   total>256ULL*1024ULL*1024ULL)
                    throw std::runtime_error("RW_HDRI_CAPTURE_FOOTPRINT_INVALID");
                copy_bytes[i]=total;
                const auto sd=buffer_desc(total);
                check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&sd,
                    D3D12_RESOURCE_STATE_COPY_DEST,nullptr,
                    IID_PPV_ARGS(staging[i].GetAddressOf())),"HDRICaptureReadback");
            }
            // Copy resolved linear FP16 BEFORE tone mapping, final SDR BEFORE
            // grid/CAD overlay, and the resolved/native single-sample depth.
            // Executed on the existing D3D12 queue/fence only.
            begin();
            for(uint32_t i=0u;i<count;++i){
                D3D12_RESOURCE_BARRIER b{};
                b.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
                b.Transition.pResource=source[i];
                b.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
                b.Transition.StateBefore=states[i];
                b.Transition.StateAfter=D3D12_RESOURCE_STATE_COPY_SOURCE;
                list->ResourceBarrier(1u,&b);
                D3D12_TEXTURE_COPY_LOCATION from{},to{};
                from.pResource=source[i];from.Type=D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX;
                from.SubresourceIndex=0u;
                to.pResource=staging[i].Get();to.Type=D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT;
                to.PlacedFootprint=fp[i];
                list->CopyTextureRegion(&to,0u,0u,0u,&from,nullptr);
                std::swap(b.Transition.StateBefore,b.Transition.StateAfter);
                list->ResourceBarrier(1u,&b);
            }
            submit();
            const fs::path folder=L"logs";
            fs::create_directories(folder,ec);
            if(ec)throw std::runtime_error("RW_HDRI_CAPTURE_LOG_DIRECTORY");
            const std::string prefix="RW08_HF2F_CAPTURE_"+std::to_string(frame_sequence+1u);
            for(uint32_t i=0u;i<count;++i){
                const auto output=folder/(prefix+"_"+suffix[i]+".raw");
                std::ofstream file(output,std::ios::binary|std::ios::trunc);
                if(!file)throw std::runtime_error("RW_HDRI_CAPTURE_FILE_OPEN");
                D3D12_RANGE range{0u,static_cast<SIZE_T>(copy_bytes[i])};
                void* mapped=nullptr;
                check(staging[i]->Map(0u,&range,&mapped),"HDRICaptureMap");
                const auto* data=static_cast<const uint8_t*>(mapped);
                for(uint32_t y=0u;y<height;++y)
                    file.write(reinterpret_cast<const char*>(data+uint64_t(y)*fp[i].Footprint.RowPitch),
                               std::streamsize(uint64_t(width)*bytes_per_pixel[i]));
                const D3D12_RANGE no_write{0u,0u};staging[i]->Unmap(0u,&no_write);
                if(!file)throw std::runtime_error("RW_HDRI_CAPTURE_FILE_WRITE");
            }
            const auto receipt=folder/(prefix+"_receipt.json");
            std::ofstream json(receipt,std::ios::trunc);
            if(!json)throw std::runtime_error("RW_HDRI_CAPTURE_RECEIPT_OPEN");
            // Diagnostic provenance: count the *actual* per-instance visibility
            // policy. A clean image without an eligible closed mesh is not a
            // valid acceptance of HF2-I. Only emit this in explicit captures.
            uint32_t closed_front=0u,closed_back=0u,two_sided=0u;
            for(uint32_t i=0;i<request.instance_count;++i){
                const auto& inst=request.instances[i];
                const auto side=hdri_diag_variant==0u?
                    rw_raster_facing::select(uploaded[inst.mesh_index].closed_outward,
                        inst.model_column_major):rw_raster_facing::Cull::None;
                if(side==rw_raster_facing::Cull::Front)++closed_front;
                else if(side==rw_raster_facing::Cull::Back)++closed_back;
                else ++two_sided;
            }
            json<<std::setprecision(9);
            json<<"{\n  \"contract\": \"RW08_HF2F_PRIMARY_HDRI_CAPTURE_0.1\",\n"
                <<"  \"width\": "<<width<<", \"height\": "<<height<<",\n"
                <<"  \"frameSequence\": "<<(frame_sequence+1u)<<",\n"
                <<"  \"sceneRevision\": "<<request.scene_revision<<",\n"
                <<"  \"diagnosticVariant\": "<<hdri_diag_variant<<",\n"
                <<"  \"beautyFacingPolicy\": \"HF2_I_CLOSED_OUTWARD_V1\",\n"
                <<"  \"closedCullFrontInstances\": "<<closed_front<<",\n"
                <<"  \"closedCullBackInstances\": "<<closed_back<<",\n"
                <<"  \"twoSidedInstances\": "<<two_sided<<",\n"
                <<"  \"msaa4\": "<<(((effect_modes[request.mode].flags&1u)!=0u)?"true":"false")<<",\n"
                <<"  \"lightingMode\": "<<beauty->lighting_mode<<",\n"
                <<"  \"environmentStrength\": "<<beauty->environment<<",\n"
                <<"  \"exposure\": "<<beauty->exposure<<",\n"
                <<"  \"hdr\": \""<<prefix<<"_hdr_rgba16f.raw\",\n"
                <<"  \"final\": \""<<prefix<<"_final_rgba8.raw\",\n"
                <<"  \"depth\": \""<<prefix<<"_depth_f32.raw\",\n"
                <<"  \"encoding\": \"tightly packed top-down little-endian RGBA16F/RGBA8/F32; no row padding\",\n"
                <<"  \"phase\": \"HDR resolved pre-tonemap; final SDR pre-grid/pre-CAD-overlay\"";
            if(face_probe){
                json<<",\n  \"faceProbe\": \""<<prefix<<"_face_probe_rg16f.raw\",\n"
                    <<"  \"faceProbeEncoding\": \"R16F signed NdotV (or -2 invalid); G16F signed (SV_PrimitiveID+1), sign = SV_IsFrontFace, magnitude 2048 = overflow sentinel\",\n"
                    <<"  \"faceProbePrimitiveIdExactMax\": 2046";
            }
            json<<"\n}\n";
            if(!json)throw std::runtime_error("RW_HDRI_CAPTURE_RECEIPT_WRITE");
            json.close();
            fs::remove(trigger,ec); // do not discard useful evidence if flag deletion fails
            std::fprintf(stderr,"[INFO] RW08_HF2F_HDRI_CAPTURE_READY receipt=%s\n",receipt.string().c_str());
            OutputDebugStringA("[INFO] RW08_HF2F_HDRI_CAPTURE_READY\n");
        }catch(const std::exception& e){
            std::fprintf(stderr,"[FAIL] RW08_HF2F_HDRI_CAPTURE reason=%s\n",e.what());
            OutputDebugStringA("[FAIL] RW08_HF2F_HDRI_CAPTURE\n");
            // A failed optional capture must not invalidate the ordinary frame.
        }
    }
    // RC67: the D3D12 timestamp pair measures the reconstruction draw ONLY,
    // excluding color/depth passes, postprocess, CAD and CPU file I/O.
    // submit() has already waited for the same raster fence; no new GPU owner.
    void finish_quality_timing(){
        if(!aa1_quality||!aa1_quality_recorded||!aa1_quality_query_readback)return;
        aa1_quality_recorded=false;
        const D3D12_RANGE range{0u,16u};
        void* mapped=nullptr;
        check(aa1_quality_query_readback->Map(0u,&range,&mapped),"RC67MapTimestamp");
        std::array<uint64_t,2> ticks{};
        std::memcpy(ticks.data(),mapped,16u);
        const D3D12_RANGE written{0u,0u};
        aa1_quality_query_readback->Unmap(0u,&written);
        if(ticks[1]<=ticks[0]||!aa1_quality_timestamp_frequency){
            aa1_quality_sample_valid=false;
            std::fputs("[WARN] RW08_RC67_AA1DC2_TIMESTAMP_INVALID\n",stderr);
            return;
        }
        const double ms=1000.0*double(ticks[1]-ticks[0])/double(aa1_quality_timestamp_frequency);
        if(!std::isfinite(ms)||ms<=0.0||ms>=1000.0){
            aa1_quality_sample_valid=false;
            return;
        }
        aa1_quality_gpu_ms=ms;
        aa1_quality_sample_valid=true;
        std::error_code ec;
        fs::create_directories(L"logs",ec);
        if(!ec){
            const auto path=fs::path(L"logs")/(aa1_stabilize?
                L"RW08_RC67_GPU_TIMING_RC66.csv":L"RW08_RC67_GPU_TIMING_RC65.csv");
            const bool header=!fs::exists(path,ec)||fs::file_size(path,ec)==0u;
            std::ofstream csv(path,std::ios::app);
            if(csv){
                if(header)csv<<"frame,width,height,msaa4,reconstructionGpuMs\n";
                csv<<(frame_sequence+1u)<<","<<width<<","<<height<<","<<
                    (aa1_velocity_msaa_rendered?1:0)<<","<<std::fixed<<std::setprecision(6)<<ms<<"\n";
            }
        }
        if(aa1_trace)std::fprintf(stderr,
            "[INFO] RW08_RC67_AA1DC2_GPU_TIMESTAMP; frame=%llu; variant=%s; ms=%.6f; scope=reconstructionDrawOnly\n",
            (unsigned long long)(frame_sequence+1u),aa1_stabilize?"RC66":"RC65",ms);
    }
    // RC75-HF6: post-fence NVIDIA evidence, only under the explicit Windows QA
    // opt-in. Copies the SAME frame's pre-DLAA HDR, DLAA output, Beauty SDR,
    // depth and velocity. Uses the existing D3D12 device/queue/fence and is
    // never part of production or ordinary interactive Beauty rendering.
    // The receipt is written LAST and is not a visual quality acceptance.
    void capture_nvidia_dlaa_qa_if_requested(const RwRasterDrawRequestV1& request){
        if(!nvidia_dlaa_qa_telemetry||!nvidia_dlaa_frame_output||
           (nvidia_dlaa_qa_completed!=1u&&nvidia_dlaa_qa_completed!=8u&&
            nvidia_dlaa_qa_completed!=24u))return;
        constexpr uint32_t count=5u;
        const std::array<ID3D12Resource*,count> source={
            nvidia_hdr_composed_this_frame?beauty_reflected_hdr.Get():beauty_hdr.Get(),
            nvidia_dlaa_output.Get(),color.Get(),depth.Get(),velocity_target.Get()};
        const std::array<DXGI_FORMAT,count> formats={
            DXGI_FORMAT_R16G16B16A16_FLOAT,DXGI_FORMAT_R16G16B16A16_FLOAT,
            DXGI_FORMAT_R8G8B8A8_UNORM,DXGI_FORMAT_R32_TYPELESS,DXGI_FORMAT_R16G16_FLOAT};
        const std::array<D3D12_RESOURCE_STATES,count> states={
            D3D12_RESOURCE_STATE_RENDER_TARGET,D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
            D3D12_RESOURCE_STATE_RENDER_TARGET,D3D12_RESOURCE_STATE_DEPTH_WRITE,
            D3D12_RESOURCE_STATE_RENDER_TARGET};
        const std::array<uint32_t,count> bpp={8u,8u,4u,4u,4u};
        const std::array<const char*,count> fields={"currentHdr","dlaaHdr","beautySdr","depth","velocity"};
        wchar_t dir_value[32768]{};
        const DWORD n=GetEnvironmentVariableW(L"RW08_TEMPORAL_AUTO_DIR",dir_value,32768u);
        const uint64_t id=frame_sequence+1u;
        const std::string prefix="RW08_RC75_DLAA_GPU_"+std::to_string(id);
        std::array<fs::path,count> outputs{};
        fs::path receipt;
        try{
            if(!n||n>=32768u)throw std::runtime_error("RC75_HF6_QA_FOLDER_REQUIRED");
            const fs::path dir(dir_value);
            if(!dir.is_absolute()||!fs::is_directory(dir))
                throw std::runtime_error("RC75_HF6_QA_FOLDER_INVALID");
            receipt=dir/(prefix+"_receipt.json");
            if(!width||!height||uint64_t(width)*height*28ULL>128ULL*1024ULL*1024ULL)
                throw std::runtime_error("RC75_HF6_CAPTURE_BUDGET_128MB");
            std::array<D3D12_PLACED_SUBRESOURCE_FOOTPRINT,count> fp{};
            std::array<UINT64,count> total{},row_bytes{};
            std::array<ComPtr<ID3D12Resource>,count> staging{};
            for(uint32_t i=0;i<count;++i){
                if(!source[i])throw std::runtime_error("RC75_HF6_CAPTURE_MISSING_SOURCE");
                const auto d=source[i]->GetDesc();
                if(d.Dimension!=D3D12_RESOURCE_DIMENSION_TEXTURE2D||
                   d.Width!=width||d.Height!=height||d.Format!=formats[i]||
                   d.SampleDesc.Count!=1u||d.DepthOrArraySize!=1u)
                    throw std::runtime_error("RC75_HF6_CAPTURE_FORMAT_MISMATCH");
                UINT rows=0;
                device->GetCopyableFootprints(&d,0u,1u,0u,&fp[i],&rows,&row_bytes[i],&total[i]);
                const UINT64 exact=uint64_t(width)*bpp[i];
                const UINT64 last=uint64_t(height-1u)*fp[i].Footprint.RowPitch+exact;
                if(rows!=height||row_bytes[i]!=exact||total[i]<last||
                   total[i]>128ULL*1024ULL*1024ULL)
                    throw std::runtime_error("RC75_HF6_CAPTURE_FOOTPRINT_INVALID");
                const auto hp=heap(D3D12_HEAP_TYPE_READBACK);
                const auto bd=buffer_desc(total[i]);
                check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&bd,
                    D3D12_RESOURCE_STATE_COPY_DEST,nullptr,
                    IID_PPV_ARGS(staging[i].GetAddressOf())),"RC75HF6CreateReadback");
            }
            // The main frame was submitted and its fence completed before
            // entering this function. A second QA-only submit copies 5 images.
            begin();
            for(uint32_t i=0;i<count;++i){
                D3D12_RESOURCE_BARRIER barrier{};
                barrier.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
                barrier.Transition.pResource=source[i];
                barrier.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
                barrier.Transition.StateBefore=states[i];
                barrier.Transition.StateAfter=D3D12_RESOURCE_STATE_COPY_SOURCE;
                list->ResourceBarrier(1u,&barrier);
                D3D12_TEXTURE_COPY_LOCATION from{},to{};
                from.pResource=source[i];from.Type=D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX;
                to.pResource=staging[i].Get();to.Type=D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT;
                to.PlacedFootprint=fp[i];
                list->CopyTextureRegion(&to,0u,0u,0u,&from,nullptr);
                std::swap(barrier.Transition.StateBefore,barrier.Transition.StateAfter);
                list->ResourceBarrier(1u,&barrier);
            }
            submit();
            // Write raw files without row padding and without a CPU-side
            // reconstruction of SDK output. All five belong to the same frame.
            for(uint32_t i=0;i<count;++i){
                outputs[i]=dir/(prefix+"_"+fields[i]+".raw");
                const D3D12_RANGE range{0u,static_cast<SIZE_T>(total[i])};
                void* ptr=nullptr;
                check(staging[i]->Map(0u,&range,&ptr),"RC75HF6CaptureMap");
                std::ofstream out(outputs[i],std::ios::binary|std::ios::trunc);
                if(!out){const D3D12_RANGE zero{0u,0u};staging[i]->Unmap(0u,&zero);
                    throw std::runtime_error("RC75_HF6_RAW_OPEN_FAILED");}
                for(uint32_t y=0;y<height;++y)
                    out.write(reinterpret_cast<const char*>(static_cast<const uint8_t*>(ptr)+
                        uint64_t(y)*fp[i].Footprint.RowPitch),std::streamsize(row_bytes[i]));
                out.close();
                const D3D12_RANGE zero{0u,0u};staging[i]->Unmap(0u,&zero);
                if(!out||fs::file_size(outputs[i])!=uint64_t(width)*height*bpp[i])
                    throw std::runtime_error("RC75_HF6_RAW_SIZE_INVALID");
            }
            std::ofstream json(receipt,std::ios::trunc);
            if(!json)throw std::runtime_error("RC75_HF6_RECEIPT_OPEN_FAILED");
            json<<"{\n  \"contract\": \"RW08_RC75_DLAA_HDR_CAPTURE_0.1\",\n"
                <<"  \"frameSequence\": "<<id<<", \"sdkFrameOrdinal\": "
                <<nvidia_dlaa_qa_completed<<",\n"
                <<"  \"sceneRevision\": "<<request.scene_revision<<",\n"
                <<"  \"gpuCopyFence\": "<<completed_fence<<",\n"
                <<"  \"width\": "<<width<<", \"height\": "<<height<<",\n"
                <<"  \"msaa4\": false,\n"
                <<"  \"hdrConvention\": \"native linear RGBA16F, actual SDK output\",\n"
                <<"  \"files\": {\n";
            for(uint32_t i=0;i<count;++i){
                json<<"    \""<<fields[i]<<"\": \""<<outputs[i].filename().string()<<"\""
                    <<(i+1u<count?",\n":"\n");
            }
            json<<"  }\n}\n";
            json.close();
            if(!json)throw std::runtime_error("RC75_HF6_RECEIPT_WRITE_FAILED");
            std::fprintf(stderr,"[INFO] RW08_RC75_NV_HDR_CAPTURE_READY; frame=%llu; ordinal=%u; gpuFence=%llu\n",
                (unsigned long long)id,nvidia_dlaa_qa_completed,
                (unsigned long long)completed_fence);
        }catch(const std::exception& e){
            std::error_code ec;
            for(auto& f:outputs)if(!f.empty())fs::remove(f,ec);
            if(!receipt.empty())fs::remove(receipt,ec);
            std::fprintf(stderr,"[WARN] RW08_RC75_NV_HDR_CAPTURE_FAILED; frame=%llu; reason=%s\n",
                (unsigned long long)id,e.what());
            // Capture is observational: never turn a valid SDK GPU frame into
            // a production draw error, but the JS evidence gate must fail.
        }
    }
    // Paired GPU evidence: original HDR, actual published reconstruction, RC64
    // mask, 1x depth + velocity, optional 1x MSAA coverage, all SAME frame.
    // Never call from ordinary production or before GPU submit/fence.
    void capture_quality_if_requested(const RwRasterDrawRequestV1& request){
        if(!aa1_quality||!aa1_color_reconstructed||
           !beauty_hdr||!reconstruction_target||!reprojection_target||!depth||!velocity_target)return;
        wchar_t opt[8]{};
        if(GetEnvironmentVariableW(L"RW_VS4_AA1_QUALITY_CAPTURE",opt,8u)!=1u||opt[0]!=L'1')return;
        const fs::path flag=L"RW_VS4_AA1_QUALITY_CAPTURE_NOW.flag";
        std::error_code ec;
        if(!fs::exists(flag,ec)||ec)return;
        // RC68-HF1: raw GPU frame IDs and Wry Present sequence IDs are NOT
        // interchangeable. The closed QA controller sends an opaque request
        // token; we bind this exact one-shot capture to it on disk.
        std::string qa_capture_token;
        wchar_t auto_qa[8]{};
        if(GetEnvironmentVariableW(L"RW08_TEMPORAL_AUTO_QA",auto_qa,8u)==1u&&auto_qa[0]==L'1'){
            std::ifstream request_token(flag,std::ios::binary);
            if(!request_token||!std::getline(request_token,qa_capture_token)||
               qa_capture_token.size()<15u||qa_capture_token.size()>96u||
               qa_capture_token.compare(0u,9u,"RW08RC68_")!=0||
               !std::all_of(qa_capture_token.begin(),qa_capture_token.end(),[](unsigned char ch){
                   return (ch>='0'&&ch<='9')||(ch>='A'&&ch<='Z')||
                          (ch>='a'&&ch<='z')||ch=='_';
               })){
                fs::remove(flag,ec);
                std::fputs("[FAIL] RW08_RC68_AUTO_CAPTURE_TOKEN_INVALID\n",stderr);
                return;
            }
        }
        const std::string prefix="RW08_RC67_QUALITY_"+std::to_string(frame_sequence+1u);
        const fs::path dir=L"logs";
        const std::array<const char*,6> suffix={"_current_hdr_rgba16f.raw",
            "_reconstructed_hdr_rgba16f.raw","_probe_rgba16f.raw","_depth_f32.raw",
            "_velocity_rg16f.raw","_coverage_rg8.raw"};
        const std::array<ID3D12Resource*,6> source={beauty_hdr.Get(),reconstruction_target.Get(),
            reprojection_target.Get(),depth.Get(),velocity_target.Get(),velocity_coverage.Get()};
        const std::array<D3D12_RESOURCE_STATES,6> states={D3D12_RESOURCE_STATE_RENDER_TARGET,
            D3D12_RESOURCE_STATE_RENDER_TARGET,D3D12_RESOURCE_STATE_RENDER_TARGET,
            D3D12_RESOURCE_STATE_DEPTH_WRITE,D3D12_RESOURCE_STATE_RENDER_TARGET,
            D3D12_RESOURCE_STATE_RENDER_TARGET};
        const std::array<uint32_t,6> bpp={8u,8u,8u,4u,4u,2u};
        const uint32_t count=aa1_velocity_msaa_rendered?6u:5u;
        std::array<fs::path,6> files{};
        const fs::path receipt=dir/(prefix+"_receipt.json");
        const fs::path qa_pointer=qa_capture_token.empty()?fs::path{}:
            dir/("RW08_RC68_AUTO_CAPTURE_"+qa_capture_token+".txt");
        try{
            if(!width||!height||uint64_t(width)*height*34u>320ULL*1024ULL*1024ULL)
                throw std::runtime_error("RC67_CAPTURE_BUDGET");
            std::array<D3D12_PLACED_SUBRESOURCE_FOOTPRINT,6> fp{};
            std::array<UINT64,6> total{},row_bytes{};
            std::array<ComPtr<ID3D12Resource>,6> staging{};
            for(uint32_t i=0;i<count;++i){
                if(!source[i])throw std::runtime_error("RC67_CAPTURE_MISSING_SOURCE");
                const auto d=source[i]->GetDesc();
                const DXGI_FORMAT fmt=i<3u?DXGI_FORMAT_R16G16B16A16_FLOAT:
                    (i==3u?DXGI_FORMAT_R32_TYPELESS:(i==4u?DXGI_FORMAT_R16G16_FLOAT:DXGI_FORMAT_R8G8_UNORM));
                if(d.Width!=width||d.Height!=height||d.SampleDesc.Count!=1u||d.Format!=fmt)
                    throw std::runtime_error("RC67_CAPTURE_SOURCE_FORMAT");
                UINT rows=0u;
                device->GetCopyableFootprints(&d,0u,1u,0u,&fp[i],&rows,&row_bytes[i],&total[i]);
                const UINT64 exact=UINT64(width)*bpp[i];
                const UINT64 last=UINT64(height-1u)*fp[i].Footprint.RowPitch+exact;
                if(rows!=height||row_bytes[i]!=exact||total[i]<last||
                   total[i]>128ULL*1024ULL*1024ULL)
                    throw std::runtime_error("RC67_CAPTURE_FOOTPRINT");
                const auto hp=heap(D3D12_HEAP_TYPE_READBACK);
                const auto bd=buffer_desc(total[i]);
                check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&bd,
                    D3D12_RESOURCE_STATE_COPY_DEST,nullptr,
                    IID_PPV_ARGS(staging[i].GetAddressOf())),"RC67CaptureReadback");
            }
            begin();
            for(uint32_t i=0;i<count;++i){
                D3D12_RESOURCE_BARRIER barrier{};
                barrier.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
                barrier.Transition.pResource=source[i];
                barrier.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
                barrier.Transition.StateBefore=states[i];
                barrier.Transition.StateAfter=D3D12_RESOURCE_STATE_COPY_SOURCE;
                list->ResourceBarrier(1u,&barrier);
                D3D12_TEXTURE_COPY_LOCATION from{},to{};
                from.pResource=source[i];from.Type=D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX;
                to.pResource=staging[i].Get();to.Type=D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT;
                to.PlacedFootprint=fp[i];
                list->CopyTextureRegion(&to,0u,0u,0u,&from,nullptr);
                std::swap(barrier.Transition.StateBefore,barrier.Transition.StateAfter);
                list->ResourceBarrier(1u,&barrier);
            }
            submit();
            fs::create_directories(dir,ec);
            if(ec)throw std::runtime_error("RC67_CAPTURE_LOG_DIR");
            for(uint32_t i=0;i<count;++i){
                files[i]=dir/(prefix+suffix[i]);
                const D3D12_RANGE range{0u,static_cast<SIZE_T>(total[i])};
                void* ptr=nullptr;
                check(staging[i]->Map(0u,&range,&ptr),"RC67CaptureMap");
                {
                    std::ofstream out(files[i],std::ios::binary|std::ios::trunc);
                    if(!out){const D3D12_RANGE zero{0u,0u};staging[i]->Unmap(0u,&zero);
                        throw std::runtime_error("RC67_CAPTURE_RAW_OPEN");}
                    for(uint32_t y=0;y<height;++y)
                        out.write(reinterpret_cast<const char*>(static_cast<const uint8_t*>(ptr)+
                            uint64_t(y)*fp[i].Footprint.RowPitch),std::streamsize(row_bytes[i]));
                    out.close();
                    const D3D12_RANGE zero{0u,0u};staging[i]->Unmap(0u,&zero);
                    if(!out)throw std::runtime_error("RC67_CAPTURE_RAW_WRITE");
                }
                if(fs::file_size(files[i],ec)!=uint64_t(width)*height*bpp[i]||ec)
                    throw std::runtime_error("RC67_CAPTURE_RAW_SIZE");
            }
            std::ofstream json(receipt,std::ios::trunc);
            if(!json)throw std::runtime_error("RC67_CAPTURE_RECEIPT_OPEN");
            json<<"{\n  \"contract\": \"RW08_RC67_TEMPORAL_QUALITY_CAPTURE_0.1\",\n"
                <<"  \"variant\": \""<<(aa1_stabilize?"RC66":"RC65")<<"\",\n"
                <<"  \"frameSequence\": "<<(frame_sequence+1u)<<",\n"
                <<"  \"sceneRevision\": "<<request.scene_revision<<",\n"
                <<"  \"width\": "<<width<<", \"height\": "<<height<<",\n"
                <<"  \"msaa4\": "<<(aa1_velocity_msaa_rendered?"true":"false")<<",\n"
                <<"  \"gpuReconstructionMs\": "<<(aa1_quality_sample_valid?aa1_quality_gpu_ms:0.0)<<",\n"
                <<"  \"timingValid\": "<<(aa1_quality_sample_valid?"true":"false")<<",\n"
                <<"  \"current\": \""<<prefix<<suffix[0]<<"\",\n"
                <<"  \"reconstructed\": \""<<prefix<<suffix[1]<<"\",\n"
                <<"  \"probe\": \""<<prefix<<suffix[2]<<"\",\n"
                <<"  \"depth\": \""<<prefix<<suffix[3]<<"\",\n"
                <<"  \"velocity\": \""<<prefix<<suffix[4]<<"\"";
            if(count==6u)json<<",\n  \"coverage\": \""<<prefix<<suffix[5]<<"\"";
            if(!qa_capture_token.empty())json<<",\n  \"autoQaToken\": \""<<qa_capture_token<<"\"";
            json<<",\n  \"hdrConvention\": \"linear RGBA16F before tonemap; current/reconstruction same frame\",\n"
                <<"  \"probeAlpha\": \"RC64 history-acceptance mask (not published HDR alpha)\"\n}\n";
            json.close();if(!json)throw std::runtime_error("RC67_CAPTURE_RECEIPT_WRITE");
            if(!qa_pointer.empty()){
                // The pointer is published LAST, after the RAW and receipt
                // are fully written. This is the request->GPU-frame bridge.
                std::ofstream pointer(qa_pointer,std::ios::trunc);
                if(!pointer)throw std::runtime_error("RC68_CAPTURE_POINTER_OPEN");
                pointer<<prefix<<"_receipt.json\n";
                pointer.close();
                if(!pointer)throw std::runtime_error("RC68_CAPTURE_POINTER_WRITE");
            }
            fs::remove(flag,ec);
            std::fprintf(stderr,"[INFO] RW08_RC67_AA1DC2_CAPTURE_READY; variant=%s; receipt=%s; qaToken=%s\n",
                aa1_stabilize?"RC66":"RC65",receipt.string().c_str(),
                qa_capture_token.empty()?"none":qa_capture_token.c_str());
        }catch(const std::exception& e){
            for(auto& f:files)if(!f.empty())fs::remove(f,ec);
            fs::remove(receipt,ec);
            if(!qa_pointer.empty())fs::remove(qa_pointer,ec);
            fs::remove(flag,ec); // Do not retry a failed one-shot on every later frame.
            fs::create_directories(dir,ec);
            std::ofstream error_file(dir/(prefix+"_failure.txt"));
            if(error_file)error_file<<e.what()<<"\n";
            std::fprintf(stderr,"[FAIL] RW08_RC67_AA1DC2_CAPTURE reason=%s\n",e.what());
        }
    }
    // RC64: optional one-shot readback of the *private* reprojection target.
    // Never copies the production Beauty color or mutates Gateway ACK state.
    void capture_reprojection_if_requested(const RwRasterDrawRequestV1& request){
        if(!aa1_reprojection_rendered||aa1_reprojection_capture_attempted||!reprojection_target)return;
        wchar_t option[8]{};
        if(GetEnvironmentVariableW(L"RW_VS4_AA1_REPROJECT_CAPTURE",option,8u)!=1u||option[0]!=L'1')return;
        const fs::path flag=L"RW_VS4_AA1_REPROJECTION_CAPTURE_NOW.flag";
        std::error_code ec;
        if(!fs::exists(flag,ec)||ec)return;
        aa1_reprojection_capture_attempted=true;
        const auto prefix="RW08_RC64_REPROJECTION_"+std::to_string(frame_sequence+1u);
        const auto raw=fs::path(L"logs")/(prefix+"_rgba16f.raw");
        const auto receipt=fs::path(L"logs")/(prefix+"_receipt.json");
        try{
            const auto src=reprojection_target->GetDesc();
            if(src.Width!=width||src.Height!=height||src.SampleDesc.Count!=1u||
               src.Format!=DXGI_FORMAT_R16G16B16A16_FLOAT||!width||!height)
                throw std::runtime_error("RC64_CAPTURE_INVALID_TARGET");
            D3D12_PLACED_SUBRESOURCE_FOOTPRINT fp{};
            UINT rows=0u;UINT64 row_bytes=0u,total=0u;
            device->GetCopyableFootprints(&src,0u,1u,0u,&fp,&rows,&row_bytes,&total);
            const uint64_t bytes_per_row=uint64_t(width)*8u;
            const uint64_t last=uint64_t(height-1u)*fp.Footprint.RowPitch+bytes_per_row;
            if(rows!=height||row_bytes!=bytes_per_row||total<last||total>256ULL*1024ULL*1024ULL)
                throw std::runtime_error("RC64_CAPTURE_FOOTPRINT_INVALID");
            const auto hp=heap(D3D12_HEAP_TYPE_READBACK);
            const auto desc=buffer_desc(total);
            ComPtr<ID3D12Resource> cpu;
            check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&desc,
                D3D12_RESOURCE_STATE_COPY_DEST,nullptr,IID_PPV_ARGS(cpu.GetAddressOf())),
                "RC64CreateReadback");
            begin();
            D3D12_RESOURCE_BARRIER bar{};bar.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
            bar.Transition.pResource=reprojection_target.Get();
            bar.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
            bar.Transition.StateBefore=D3D12_RESOURCE_STATE_RENDER_TARGET;
            bar.Transition.StateAfter=D3D12_RESOURCE_STATE_COPY_SOURCE;
            list->ResourceBarrier(1u,&bar);
            D3D12_TEXTURE_COPY_LOCATION from{},to{};
            from.pResource=reprojection_target.Get();from.Type=D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX;
            to.pResource=cpu.Get();to.Type=D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT;
            to.PlacedFootprint=fp;
            list->CopyTextureRegion(&to,0u,0u,0u,&from,nullptr);
            std::swap(bar.Transition.StateBefore,bar.Transition.StateAfter);
            list->ResourceBarrier(1u,&bar);
            submit();
            fs::create_directories(L"logs",ec);
            if(ec)throw std::runtime_error("RC64_CAPTURE_LOG_DIRECTORY");
            const D3D12_RANGE read_range{0u,static_cast<SIZE_T>(total)};
            void* mapped=nullptr;
            check(cpu->Map(0u,&read_range,&mapped),"RC64MapReprojection");
            struct UnmapGuard{ID3D12Resource* resource;~UnmapGuard(){
                const D3D12_RANGE zero{0u,0u};resource->Unmap(0u,&zero);
            }} unmap{cpu.Get()};
            std::ofstream out(raw,std::ios::binary|std::ios::trunc);
            if(!out)throw std::runtime_error("RC64_CAPTURE_RAW_OPEN");
            const auto* ptr=static_cast<const uint8_t*>(mapped);
            for(uint32_t y=0u;y<height;++y)
                out.write(reinterpret_cast<const char*>(ptr+uint64_t(y)*fp.Footprint.RowPitch),
                          std::streamsize(bytes_per_row));
            out.close();
            if(!out||fs::file_size(raw,ec)!=uint64_t(width)*height*8u||ec)
                throw std::runtime_error("RC64_CAPTURE_RAW_SHORT_WRITE");
            std::ofstream json(receipt,std::ios::trunc);
            if(!json)throw std::runtime_error("RC64_CAPTURE_RECEIPT_OPEN");
            json<<"{\n  \"contract\": \"RW08_RC64_REPROJECTION_PROBE_0.1\",\n"
                <<"  \"width\": "<<width<<", \"height\": "<<height<<",\n"
                <<"  \"frameSequence\": "<<(frame_sequence+1u)<<",\n"
                <<"  \"sceneRevision\": "<<request.scene_revision<<",\n"
                <<"  \"raw\": \""<<prefix<<"_rgba16f.raw\",\n"
                <<"  \"bytesPerPixel\": 8,\n"
                <<"  \"encoding\": \"RGBA16F top-down little-endian, alpha=historyAcceptedMask\",\n"
                <<"  \"productionImageUnchanged\": "<<(aa1_color_reconstructed?"false":"true")<<",\n"
                <<"  \"reconstructionPublished\": "<<(aa1_color_reconstructed?"true":"false")<<"\n}\n";
            json.close();if(!json)throw std::runtime_error("RC64_CAPTURE_RECEIPT_WRITE");
            fs::remove(flag,ec);
            std::fprintf(stderr,"[INFO] RW08_RC64_AA1DB1_CAPTURE_READY; receipt=%s\n",receipt.string().c_str());
        }catch(const std::exception& err){
            fs::remove(raw,ec);fs::remove(receipt,ec);
            fs::create_directories(L"logs",ec);
            std::ofstream reason(fs::path(L"logs")/(prefix+"_failure.txt"));
            if(reason)reason<<err.what()<<"\n";
            std::fprintf(stderr,"[FAIL] RW08_RC64_AA1DB1_CAPTURE reason=%s\n",err.what());
        }
    }
    // RC60 one-shot diagnostic readback, only when both the velocity mode and
    // an explicit external flag are set. Normal viewport is GPU-only.
    void capture_velocity_if_requested(const RwRasterDrawRequestV1& request){
        if(!aa1_velocity_rendered||aa1_velocity_capture_attempted||!velocity_target||!depth)return;
        wchar_t option[8]{};
        if(GetEnvironmentVariableW(L"RW_VS4_AA1_VELOCITY_CAPTURE",option,8u)!=1u||option[0]!=L'1')return;
        const fs::path trigger=L"RW_VS4_AA1_VELOCITY_CAPTURE_NOW.flag";
        std::error_code ec;
        if(!fs::exists(trigger,ec)||ec)return;
        aa1_velocity_capture_attempted=true;
        const std::string prefix="RW08_RC60_VELOCITY_"+std::to_string(frame_sequence+1u);
        std::array<fs::path,3> output_paths{};
        fs::path receipt_path;
        try{
            const uint32_t capture_count=aa1_velocity_msaa_rendered?3u:2u;
            const std::array<ID3D12Resource*,3> source={velocity_target.Get(),depth.Get(),
                velocity_coverage.Get()};
            const std::array<D3D12_RESOURCE_STATES,3> state={
                D3D12_RESOURCE_STATE_RENDER_TARGET,D3D12_RESOURCE_STATE_DEPTH_WRITE,
                D3D12_RESOURCE_STATE_RENDER_TARGET};
            const std::array<uint32_t,3> bpp={4u,4u,2u};
            std::array<D3D12_PLACED_SUBRESOURCE_FOOTPRINT,3> footprint{};
            // GetCopyableFootprints returns the actual readback allocation size.
            // RowPitch * height is NOT the allocation size: the last row need
            // not contain trailing padding (946x550 RG16F differs by 56 B).
            std::array<UINT64,3> copy_bytes{};
            std::array<ComPtr<ID3D12Resource>,3> staging{};
            for(uint32_t i=0;i<capture_count;++i){
                const auto desc=source[i]->GetDesc();
                if(desc.Width!=width||desc.Height!=height||desc.SampleDesc.Count!=1u)
                    throw std::runtime_error("RW08_RC60_CAPTURE_INVALID_TEXTURE");
                UINT rows=0u;UINT64 row_bytes=0u,total=0u;
                device->GetCopyableFootprints(&desc,0u,1u,0u,&footprint[i],&rows,&row_bytes,&total);
                const uint64_t last_row_end=uint64_t(height-1u)*footprint[i].Footprint.RowPitch+
                    uint64_t(width)*bpp[i];
                if(rows!=height||row_bytes!=uint64_t(width)*bpp[i]||
                   total<last_row_end||total>128ULL*1024ULL*1024ULL)
                    throw std::runtime_error("RW08_RC60_CAPTURE_FOOTPRINT");
                copy_bytes[i]=total;
                const auto desc_buffer=buffer_desc(total);
                const auto hp=heap(D3D12_HEAP_TYPE_READBACK);
                check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&desc_buffer,
                    D3D12_RESOURCE_STATE_COPY_DEST,nullptr,
                    IID_PPV_ARGS(staging[i].GetAddressOf())),"RC60VelocityReadback");
            }
            begin();
            for(uint32_t i=0;i<capture_count;++i){
                D3D12_RESOURCE_BARRIER barrier{};
                barrier.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
                barrier.Transition.pResource=source[i];
                barrier.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
                barrier.Transition.StateBefore=state[i];
                barrier.Transition.StateAfter=D3D12_RESOURCE_STATE_COPY_SOURCE;
                list->ResourceBarrier(1u,&barrier);
                D3D12_TEXTURE_COPY_LOCATION from{},to{};
                from.pResource=source[i];from.Type=D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX;
                from.SubresourceIndex=0u;
                to.pResource=staging[i].Get();to.Type=D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT;
                to.PlacedFootprint=footprint[i];
                list->CopyTextureRegion(&to,0u,0u,0u,&from,nullptr);
                std::swap(barrier.Transition.StateBefore,barrier.Transition.StateAfter);
                list->ResourceBarrier(1u,&barrier);
            }
            submit();
            const fs::path folder=L"logs";
            fs::create_directories(folder,ec);
            if(ec)throw std::runtime_error("RW08_RC60_CAPTURE_LOG_FOLDER");
            for(uint32_t i=0;i<capture_count;++i){
                // Map only the actual allocated footprint, not a padded final row.
                D3D12_RANGE read_range{0u,static_cast<SIZE_T>(copy_bytes[i])};
                void* mapped=nullptr;
                check(staging[i]->Map(0u,&read_range,&mapped),"RC60VelocityMap");
                // Scoped Unmap even if opening/writing a file throws.
                struct MappedReadback {
                    ID3D12Resource* resource;
                    ~MappedReadback(){
                        const D3D12_RANGE no_write{0u,0u};
                        resource->Unmap(0u,&no_write);
                    }
                } mapped_guard{staging[i].Get()};
                const auto out_path=folder/(prefix+(i==0u?"_velocity_rg16f.raw":
                    (i==1u?"_depth_f32.raw":"_coverage_rg8.raw")));
                output_paths[i]=out_path;
                std::ofstream file(out_path,std::ios::binary|std::ios::trunc);
                if(!file)throw std::runtime_error("RW08_RC60_CAPTURE_OPEN");
                const auto* bytes=static_cast<const uint8_t*>(mapped);
                for(uint32_t y=0;y<height;++y)
                    file.write(reinterpret_cast<const char*>(bytes+uint64_t(y)*footprint[i].Footprint.RowPitch),
                        std::streamsize(uint64_t(width)*bpp[i]));
                file.close();
                if(!file)throw std::runtime_error("RW08_RC60_CAPTURE_WRITE");
                ec.clear();
                if(fs::file_size(out_path,ec)!=uint64_t(width)*height*bpp[i]||ec)
                    throw std::runtime_error("RW08_RC60_CAPTURE_BYTE_COUNT");
            }
            const auto receipt=folder/(prefix+"_receipt.json");
            receipt_path=receipt;
            std::ofstream out(receipt,std::ios::trunc);
            if(!out)throw std::runtime_error("RW08_RC60_CAPTURE_RECEIPT_OPEN");
            out<<"{\n  \"contract\": \"RW08_RC60_VELOCITY_CAPTURE_0.1\",\n"
               <<"  \"width\": "<<width<<", \"height\": "<<height<<",\n"
               <<"  \"frameSequence\": "<<(frame_sequence+1u)<<",\n"
               <<"  \"sceneRevision\": "<<request.scene_revision<<",\n"
               <<"  \"hostSequence\": "<<(prepared_velocity?prepared_velocity->host_sequence:0u)<<",\n"
               <<"  \"velocity\": \""<<prefix<<"_velocity_rg16f.raw\",\n"
               <<"  \"depth\": \""<<prefix<<"_depth_f32.raw\",\n"
               <<"  \"invalidSentinel\": 65504,\n"
               <<"  \"encoding\": \"top-down RG16F velocity pixel delta + F32 depth, little endian, no padding\",\n"
               <<"  \"jitterApplied\": "<<(aa1_jitter_applied?"true":"false")<<",\n"
               <<"  \"jitterPx\": ["<<aa1_jitter_px[0]<<", "<<aa1_jitter_px[1]<<"],\n"
               <<"  \"velocityConvention\": \"currentUnjitteredMinusPreviousUnjitteredPx\",\n"
               <<"  \"msaa4\": "<<(aa1_velocity_msaa_rendered?"true":"false");
            if(aa1_velocity_msaa_rendered)
                out<<",\n  \"coverage\": \""<<prefix<<"_coverage_rg8.raw\",\n"
                   <<"  \"coverageEncoding\": \"R8 coveredSamples/4, G8 closestDepthSample/3; same nearest sample as native D32 resolve\"";
            out<<"\n}\n";
            if(!out)throw std::runtime_error("RW08_RC60_CAPTURE_RECEIPT_WRITE");
            out.close();
            if(!out)throw std::runtime_error("RW08_RC60_CAPTURE_RECEIPT_FLUSH");
            ec.clear();fs::remove(fs::path(L"logs")/(prefix+"_failure.txt"),ec);
            ec.clear();fs::remove(trigger,ec);
            std::fprintf(stderr,"[INFO] RW08_RC60_VELOCITY_CAPTURE_READY receipt=%s\n",receipt.string().c_str());
        }catch(const std::exception& e){
            // Do not leave zero-byte or partial RAW files that look like evidence.
            for(const auto& path:output_paths){
                if(!path.empty()){ec.clear();fs::remove(path,ec);}
            }
            if(!receipt_path.empty()){ec.clear();fs::remove(receipt_path,ec);}
            const fs::path failed=fs::path(L"logs")/(prefix+"_failure.txt");
            std::ofstream report(failed,std::ios::trunc);
            if(report)report<<"RW08_RC60_VELOCITY_CAPTURE_FAILED\n"
                            <<"frame="<<(frame_sequence+1u)<<"\nreason="<<e.what()<<"\n";
            std::fprintf(stderr,"[FAIL] RW08_RC60_VELOCITY_CAPTURE frame=%llu reason=%s\n",
                static_cast<unsigned long long>(frame_sequence+1u),e.what());
            OutputDebugStringA("[FAIL] RW08_RC60_VELOCITY_CAPTURE\n");
            // Optional diagnostic must not break an otherwise valid GPU frame.
        }
    }
    void render_shadow_depth(const RwRasterDrawRequestV1 &request,
                             const std::vector<UploadedMesh>& uploaded,
                             const rw_raster_shadow::Camera& cam){
        const D3D12_VIEWPORT viewport{0,0,float(kShadowMapSize),float(kShadowMapSize),0,1};
        const D3D12_RECT scissor{0,0,LONG(kShadowMapSize),LONG(kShadowMapSize)};
        list->RSSetViewports(1,&viewport);list->RSSetScissorRects(1,&scissor);
        const auto dsv=shadow_dsv_heap->GetCPUDescriptorHandleForHeapStart();
        list->ClearDepthStencilView(dsv,D3D12_CLEAR_FLAG_DEPTH,1.0f,0,0,nullptr);
        list->OMSetRenderTargets(0,nullptr,FALSE,&dsv);
        list->SetGraphicsRootSignature(root.Get());
        list->SetPipelineState(shadow_depth_pso.Get());
        list->IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        float light_row[16]{};rw_raster_math::column_to_row(cam.vp.data(),light_row);
        for(uint32_t i=0;i<request.instance_count;++i){
            const auto& instance=request.instances[i];
            const auto& mesh=uploaded[instance.mesh_index];
            float constants[36]{};
            rw_raster_math::column_to_row(instance.model_column_major,constants);
            std::copy(light_row,light_row+16,constants+16);
            list->SetGraphicsRoot32BitConstants(0,36,constants,0);
            list->IASetVertexBuffers(0,1,&mesh.vb);
            list->IASetIndexBuffer(&mesh.ib);
            list->DrawIndexedInstanced(mesh.index_count,1,0,0,0);
        }
        D3D12_RESOURCE_BARRIER barrier{};barrier.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
        barrier.Transition.pResource=shadow_depth.Get();
        barrier.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
        barrier.Transition.StateBefore=D3D12_RESOURCE_STATE_DEPTH_WRITE;
        barrier.Transition.StateAfter=D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE;
        list->ResourceBarrier(1,&barrier);
    }
    void ensure_studio_ibl(){
        if(studio_ibl_gpu)return;
        // Same generated RWIB as the DXR preview. The raster DLL only reads
        // this bounded, versioned resource from the supplied shader directory.
        const auto path=shader_directory/L"rw_kernel_gpu_raster_studio_ibl.rwib";
        std::ifstream in(path,std::ios::binary|std::ios::ate);
        if(!in)throw std::runtime_error("RW_RASTER_STUDIO_IBL_MISSING");
        const auto length=in.tellg();
        constexpr size_t kSpecBytes=349528,kDiffBytes=32*16*8;
        constexpr size_t kAssetBytes=32+kSpecBytes+kDiffBytes;
        if(length!=static_cast<std::streamoff>(kAssetBytes))
            throw std::runtime_error("RW_RASTER_STUDIO_IBL_SIZE_INVALID");
        std::vector<uint8_t> bytes(kAssetBytes);
        in.seekg(0,std::ios::beg);
        if(!in.read(reinterpret_cast<char*>(bytes.data()),bytes.size()))
            throw std::runtime_error("RW_RASTER_STUDIO_IBL_READ_FAILED");
        const auto u32=[&](size_t byte){
            return uint32_t(bytes[byte])|(uint32_t(bytes[byte+1])<<8)|
                   (uint32_t(bytes[byte+2])<<16)|(uint32_t(bytes[byte+3])<<24);
        };
        if(std::memcmp(bytes.data(),"RWIB",4)!=0||u32(4)!=1||
           u32(8)!=256||u32(12)!=128||u32(16)!=9||
           u32(20)!=32||u32(24)!=16||u32(28)!=kSpecBytes)
            throw std::runtime_error("RW_RASTER_STUDIO_IBL_HEADER_INVALID");
        auto stagedPayload=std::vector<uint8_t>(bytes.begin()+32,bytes.end());
        auto stagedGpu=upload(device.Get(),stagedPayload.data(),stagedPayload.size());
        studio_ibl_gpu=std::move(stagedGpu);
        studio_ibl_payload=std::move(stagedPayload);
    }
    void set_environment_asset(const wchar_t* path){
        const fs::path candidate=(path&&path[0])?fs::path(path):fs::path{};
        if(candidate==custom_environment_asset)return;
        if(candidate.empty()){
            // Previous GPU commands are synchronously fenced by submit().
            studio_ibl_gpu.Reset();studio_ibl_payload.clear();custom_environment_asset.clear();
            ++environment_content_epoch;temporal_camera.reset();reset_temporal_history();return;
        }
        if(!candidate.is_absolute()||candidate.extension()!=L".rwib")
            throw std::runtime_error("RW_RASTER_USER_IBL_PATH_INVALID");
        constexpr size_t spec=349528,irr=32*16*8,total=32+spec+irr;
        std::ifstream in(candidate,std::ios::binary|std::ios::ate);
        if(!in||in.tellg()!=static_cast<std::streamoff>(total))
            throw std::runtime_error("RW_RASTER_USER_IBL_SIZE_INVALID");
        std::vector<uint8_t> data(total);
        in.seekg(0,std::ios::beg);
        if(!in.read(reinterpret_cast<char*>(data.data()),static_cast<std::streamsize>(total)))
            throw std::runtime_error("RW_RASTER_USER_IBL_READ_FAILED");
        const auto u32=[&](size_t offset){
            return uint32_t(data[offset])|(uint32_t(data[offset+1])<<8)|
                   (uint32_t(data[offset+2])<<16)|(uint32_t(data[offset+3])<<24);
        };
        if(std::memcmp(data.data(),"RWIB",4)!=0||u32(4)!=1||u32(8)!=256||
           u32(12)!=128||u32(16)!=9||u32(20)!=32||u32(24)!=16||u32(28)!=spec)
            throw std::runtime_error("RW_RASTER_USER_IBL_HEADER_INVALID");
        // Stage fully before committing. Existing resource survives any error.
        auto stagedPayload=std::vector<uint8_t>(data.begin()+32,data.end());
        auto replacement=upload(device.Get(),stagedPayload.data(),stagedPayload.size());
        studio_ibl_gpu=std::move(replacement);
        studio_ibl_payload=std::move(stagedPayload);
        custom_environment_asset=candidate;
        ++environment_content_epoch;temporal_camera.reset();reset_temporal_history();
    }
    // RT5-B: a pure readiness query. Probing does not construct PSOs, load NRD,
    // change renderer state, or allocate a second device/queue.
    int32_t reconstruction_status(char* message,uint32_t capacity) const {
        if(!message||capacity<2u)return -1;
        const char* reason="RW_RR2B_READY_GPU_UNVERIFIED";int32_t code=0;
        if(!nvidia_streamline.status().rr_supported){reason="RW_RR2B_SDK_UNSUPPORTED";code=2;}
        else if(rr_runtime_failed){reason="RW_RR2B_PREVIOUS_FRAME_FAILED_REOPEN_REQUIRED";code=3;}
        else if(!rt1b.available()){reason="RW_RR2B_ENTER_INTERACTIVE_RT_FIRST";code=1;}
        else if(!rt1b.rr_guides_configured()){reason="RW_RR2B_GUIDE_ASSET_UNAVAILABLE";code=2;}
        std::snprintf(message,capacity,"%s",reason);return code;
    }
    int32_t rt5b_progressive_status(char* message,uint32_t capacity) const {
        if(!message||capacity<2u)return -1;
        const char* reason="RW_RT5_B_CAN_LAZY_INIT";
        int32_t state=1; // available for explicit initialization, NOT READY
        if(rt3d_experimental&&rt1b.available()){
            state=0;reason="RW_RT5_B_DXR_RECON_READY";
        }else if(rt5b_lazy_failed){
            state=3;reason=rt5b_lazy_diagnostic.c_str();
        }else if(rt1b_experimental||rt2_experimental||rt2b_experimental||
                 rt3b_experimental||rt3c2_experimental||rt3c2b_experimental){
            state=2;reason="RW_RT5_B_LEGACY_RT_MODE_CONFLICT";
        }else if(!unified_rt.supported()||unified_rt.tier()<D3D12_RAYTRACING_TIER_1_1){
            state=2;reason="RW_RT5_B_DXR_TIER_UNSUPPORTED";
        }else if([&]() noexcept {
            // std::filesystem throwing overloads are forbidden in a noexcept ABI.
            const auto exists=[](const fs::path& path) noexcept {
                std::error_code ec;
                return fs::is_regular_file(path,ec)&&!ec;
            };
            // All native-only assets are sufficient for Progressive startup.
            // Vendor DLLs/adapter are required only when RELAX/REBLUR is selected.
            return !exists(shader_directory/L"rw_raster_rt3c2b_pathtrace.dxil")||
                   !exists(shader_directory/L"rw_raster_final_short.dxil")||
                   !exists(shader_directory/L"rw_raster_final_long.dxil")||
                   !exists(shader_directory/L"rw_raster_rt3c2b_compose.dxil");
        }()){
            state=2;reason="RW_RT5_B_CANONICAL_RT_DXIL_ASSET_MISSING";
        }
        std::snprintf(message,capacity,"%s",reason);
        return state;
    }
    // Called in a suspended/batched session update BEFORE publishing mode 11.
    // Existing Raster device, command queue, fence and DirectComposition visual
    // remain the sole GPU owners. A failed lazy init never selects Progressive.
    void ensure_rt5b_progressive(){
        if(rt3d_experimental&&rt1b.available())return; // legacy RT opt-in
        char reason[192]{};
        if(rt5b_progressive_status(reason,sizeof(reason))!=1)
            throw std::runtime_error(reason);
        try {
            const auto rtColdBegin=std::chrono::steady_clock::now();
            initialize_canonical_rt(true);
            std::fprintf(stderr,"[INFO] RW_RT_STARTUP_CANONICAL_INIT_MS=%.2f\n",
                std::chrono::duration<double,std::milli>(std::chrono::steady_clock::now()-rtColdBegin).count());
            rt3d_experimental=true; // Ready only after real native setup succeeds
            std::fputs("[PASS] RW_RT5_B_LAZY_DXR_RECON_READY; sameDeviceQueue=1; vendorOptional=1\n",stderr);
        }catch(const std::exception& e){
            rt5b_lazy_failed=true;
            rt5b_lazy_diagnostic=std::string("RW_RT5_B_LAZY_INIT_FAILED:")+e.what();
            std::fprintf(stderr,"[ERROR] %s\n",rt5b_lazy_diagnostic.c_str());
            throw std::runtime_error(rt5b_lazy_diagnostic);
        }
    }
    void set_rt_render_profile(uint32_t profile){
        if(profile>1u)throw std::runtime_error("RW_RT_PROFILE_REQUEST_INVALID");
        rt1b.set_managed_render_profile(profile);
    }
    void set_rt_progressive(uint32_t enabled){
        if(enabled>1u)throw std::runtime_error("RW_RT5_A_MODE_FLAG_INVALID");
        if(enabled)ensure_rt5b_progressive();
        const bool previous_active=rt3d_experimental&&(!rt_mode_explicit||rt3d_selected);
        rt_mode_explicit=true;
        const bool next_active=rt3d_experimental&&(enabled!=0u);
        if(previous_active!=next_active||rt3d_selected!=(enabled!=0u)){
            rt1b.reset_progressive_history();
            temporal_camera.reset();reset_temporal_history();
        }
        rt3d_selected=enabled!=0u;
    }
    void prepare_base_color(const RwRasterDrawRequestV1& request,const RwRasterMaterialSetV7* textures,bool finalReference,const RwRasterMaterialSetV8* axes){
        if(!textures)return;
        dynamic_material_buffer.Reset();dynamic_material_words.clear();primary_property_index_buffer.Reset();primary_property_index_bytes.clear();
        if(compiled_instance_count){base_color_ready=false;compiled_image_keys.clear();compiled_instance_count=0;}
        if(!rw_base_color::valid(*textures,request.instance_count))throw std::runtime_error("RW_MAT139_TEXTURE_SET_INVALID");
        const auto step=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        const bool revision_changed=base_color_revision!=request.scene_revision||base_color_final_reference!=finalReference;
        // Same-revision fast path retains the existing immutable packet contract.
        // On a new revision compare actual bytes, not a lossy hash or map records.
        const bool reuse_images=base_color_ready&&(!revision_changed||base_color_image_key.matches(*textures,finalReference));
        if(!reuse_images){
            // A separate copy submission on the SAME command list/queue/fence
            // only on a changed image packet or live/FINAL domain transition.
            // S164: FINAL can include coat-only images absent from the live packet.
            D3D12_FEATURE_DATA_FORMAT_SUPPORT support{DXGI_FORMAT_R32G32B32A32_FLOAT};
            check(device->CheckFeatureSupport(D3D12_FEATURE_FORMAT_SUPPORT,&support,sizeof(support)),"RW_MAT139_TextureFormat");
            if(!(support.Support1&D3D12_FORMAT_SUPPORT1_SHADER_SAMPLE))throw std::runtime_error("RW_MAT139_LINEAR_TEXTURE_SAMPLE_UNSUPPORTED");
            begin();base_color_ready=false;base_color_image_key.reset();base_color_images.clear();base_color_uploads.clear();base_color_heap.Reset();
            for(uint32_t i=0;i<textures->image_count;++i){
                const auto& src=textures->images[i];
                if(!rw_base_color::texels_valid(src))throw std::runtime_error("RW_MAT139_TEXTURE_TEXELS_INVALID");
                D3D12_RESOURCE_DESC desc{};desc.Dimension=D3D12_RESOURCE_DIMENSION_TEXTURE2D;
                desc.Width=src.width;desc.Height=src.height;desc.DepthOrArraySize=1;desc.MipLevels=static_cast<UINT16>(src.mip_count);
                desc.Format=DXGI_FORMAT_R32G32B32A32_FLOAT;desc.SampleDesc.Count=1;desc.Layout=D3D12_TEXTURE_LAYOUT_UNKNOWN;
                std::vector<D3D12_PLACED_SUBRESOURCE_FOOTPRINT> fp(src.mip_count);std::vector<UINT> rows(src.mip_count);std::vector<UINT64> row_bytes(src.mip_count);UINT64 total=0;
                device->GetCopyableFootprints(&desc,0,src.mip_count,0,fp.data(),rows.data(),row_bytes.data(),&total);
                uint64_t expected=0;uint32_t w=src.width,h=src.height;
                for(uint32_t m=0;m<src.mip_count;++m){
                    expected=rw_base_color::align(expected,512);const uint64_t pitch=rw_base_color::align(uint64_t(w)*16,256);
                    if(fp[m].Offset!=expected||fp[m].Footprint.RowPitch!=pitch||rows[m]!=h||row_bytes[m]!=uint64_t(w)*16||fp[m].Footprint.Width!=w||fp[m].Footprint.Height!=h)throw std::runtime_error("RW_MAT139_COPY_FOOTPRINT_MISMATCH");
                    expected+=pitch*h;w=std::max(1u,w/2);h=std::max(1u,h/2);
                }
                if(expected!=src.byte_count||total>src.byte_count)throw std::runtime_error("RW_MAT139_COPY_FOOTPRINT_SIZE");
                auto hp=heap(D3D12_HEAP_TYPE_DEFAULT);ComPtr<ID3D12Resource> image;
                check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&desc,D3D12_RESOURCE_STATE_COPY_DEST,nullptr,IID_PPV_ARGS(image.GetAddressOf())),"RW_MAT139_CreateTexture");
                base_color_images.push_back(image);base_color_uploads.push_back(upload(device.Get(),src.bytes,src.byte_count));
                for(uint32_t m=0;m<src.mip_count;++m){
                    D3D12_TEXTURE_COPY_LOCATION dst{};dst.pResource=image.Get();dst.Type=D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX;dst.SubresourceIndex=m;
                    D3D12_TEXTURE_COPY_LOCATION from{};from.pResource=base_color_uploads.back().Get();from.Type=D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT;from.PlacedFootprint=fp[m];
                    list->CopyTextureRegion(&dst,0,0,0,&from,nullptr);
                }
                D3D12_RESOURCE_BARRIER barrier{};barrier.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;barrier.Transition.pResource=image.Get();barrier.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;barrier.Transition.StateBefore=D3D12_RESOURCE_STATE_COPY_DEST;barrier.Transition.StateAfter=D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE|D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
                list->ResourceBarrier(1,&barrier);
            }
            submit();base_color_uploads.clear();
            D3D12_DESCRIPTOR_HEAP_DESC hd{};hd.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;hd.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;hd.NumDescriptors=rw_raster_material_records::heap_count(textures->instance_count);
            check(device->CreateDescriptorHeap(&hd,IID_PPV_ARGS(base_color_heap.GetAddressOf())),"RW_MAT139_CreateTextureSRVHeap");
            base_color_image_key.capture(*textures,finalReference);
            base_color_revision=request.scene_revision;base_color_final_reference=finalReference;base_color_ready=true;
            rw_gpu_runtime_log::write("raster","[INFO] RW_MAT194_TEXTURE_UPLOAD; rasterSession=%llu scene=%llu images=%u final=%u fence=%llu\n",
                (unsigned long long)diagnostic_session_id,(unsigned long long)request.scene_revision,textures->image_count,unsigned(finalReference),(unsigned long long)completed_fence);
        }else if(revision_changed){
            base_color_revision=request.scene_revision;
            rw_gpu_runtime_log::write("raster","[INFO] RW_MAT194_TEXTURE_REUSE; rasterSession=%llu scene=%llu images=%u final=%u\n",
                (unsigned long long)diagnostic_session_id,(unsigned long long)request.scene_revision,textures->image_count,unsigned(finalReference));
        }
        if(base_color_images.size()!=textures->image_count||base_color_heap->GetDesc().NumDescriptors!=rw_raster_material_records::heap_count(textures->instance_count))throw std::runtime_error("RW_MAT139_REVISION_MISMATCH");
        // Fail before writing a mismatched SRV (e.g. stale 128px image with
        // a 512px mip descriptor). Never submit an invalid view to D3D12.
        for(uint32_t i=0;i<textures->image_count;++i){
            const auto actual=base_color_images[i]->GetDesc();const auto& wanted=textures->images[i];
            if(actual.Width!=wanted.width||actual.Height!=wanted.height||actual.MipLevels!=wanted.mip_count)
                throw std::runtime_error("RW_MAT149_TEXTURE_RESOURCE_LAYOUT_MISMATCH");
        }
        // Record uploads are independent of texture resource revisions. Keep
        // the prior buffer until a new exact record snapshot is ready. The
        // synchronous draw entry has rejected uncertain prior submissions.
        if(!material_record_buffer||!material_record_key.matches(textures->maps,textures->instance_count,axes)){
            std::vector<RwRasterMaterialInstanceV8> gpu_records(textures->instance_count);
            for(uint32_t i=0;i<textures->instance_count;++i)gpu_records[i]=axes?rw_material_repeat_axes::gpu_record(axes->maps[i]):rw_material_repeat_axes::gpu_record(textures->maps[i]);
            auto next=upload(device.Get(),gpu_records.data(),uint64_t(gpu_records.size())*sizeof(RwRasterMaterialInstanceV8));
            material_record_key.capture(gpu_records.data(),gpu_records.size());
            material_record_buffer=std::move(next);
        }
        // Per-instance table: t0/t1, six textures, t8 one private V8 record.
        // Null descriptors are explicit. Prior frame has completed before rewrite.
        for(uint32_t i=0;i<textures->instance_count;++i){
            auto cpu=base_color_heap->GetCPUDescriptorHandleForHeapStart();cpu.ptr+=size_t(rw_raster_material_records::descriptor_offset(i))*step;
            device->CopyDescriptorsSimple(2,cpu,beauty_common_cpu_heap->GetCPUDescriptorHandleForHeapStart(),D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);cpu.ptr+=2u*step;
            for(const auto& map:textures->maps[i].slots){
                const bool bound=map.image_index!=RW_RASTER_BASE_COLOR_NONE;
                D3D12_SHADER_RESOURCE_VIEW_DESC view{};view.Format=DXGI_FORMAT_R32G32B32A32_FLOAT;view.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;view.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;view.Texture2D.MipLevels=bound?textures->images[map.image_index].mip_count:1u;
                device->CreateShaderResourceView(bound?base_color_images[map.image_index].Get():nullptr,&view,cpu);cpu.ptr+=step;
            }
            D3D12_SHADER_RESOURCE_VIEW_DESC record{};record.Format=DXGI_FORMAT_UNKNOWN;
            record.ViewDimension=D3D12_SRV_DIMENSION_BUFFER;
            record.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
            record.Buffer.FirstElement=i;record.Buffer.NumElements=1u;
            record.Buffer.StructureByteStride=sizeof(RwRasterMaterialInstanceV8);
            device->CreateShaderResourceView(material_record_buffer.Get(),&record,cpu);
        }
        auto dynamic=base_color_heap->GetCPUDescriptorHandleForHeapStart();dynamic.ptr+=rw_raster_material_records::descriptor_offset(textures->instance_count)*step;
        rw_material_execution::bind(device.Get(),dynamic,dynamic_bank(nullptr,nullptr),nullptr,[](uint32_t)->ID3D12Resource*{return nullptr;});
        bind_primary_property_index(dynamic,nullptr);
    }
    // TX.5B.2a: same material descriptor table and V8 GPU record, but
    // actual typed SRV. No legacy packet, no secondary renderer or GPU cache.
    void prepare_typed_preview(const rw_typed_preview::Request& typed){
        if(!rw_typed_preview::admit(typed)||artifact_probe_pending.texture||artifact_probe_heap)
            throw std::runtime_error("RW_TX_PREVIEW_INVALID_OR_PENDING");
        check(discard_abandoned_recording(),"RW_TX_PREVIEW_DiscardBeforeRelease");
        compiled_image_keys.clear();compiled_instance_count=0;
        base_color_ready=false;base_color_image_key.reset();base_color_images.clear();base_color_uploads.clear();base_color_heap.Reset();
        material_record_buffer.Reset();material_record_key.reset();dynamic_material_buffer.Reset();dynamic_material_words.clear();primary_property_index_buffer.Reset();primary_property_index_bytes.clear();
        const auto step=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        D3D12_DESCRIPTOR_HEAP_DESC hd{};hd.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;hd.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
        hd.NumDescriptors=rw_raster_material_records::heap_count(1u);
        check(device->CreateDescriptorHeap(&hd,IID_PPV_ARGS(base_color_heap.GetAddressOf())),"RW_TX_PREVIEW_Heap");
        auto cpu=base_color_heap->GetCPUDescriptorHandleForHeapStart();
        device->CopyDescriptorsSimple(2,cpu,beauty_common_cpu_heap->GetCPUDescriptorHandleForHeapStart(),D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);cpu.ptr+=2u*step;
        // Preallocate record/ownership before recording commands.
        auto rec=rw_material_repeat_axes::gpu_disabled();
        rec.slots[0]={{0u,typed.repeat_u_mm,0u,1.f,0.f,1.f,0.f,0.f,0.f,0u},typed.repeat_v_mm};
        material_record_buffer=upload(device.Get(),&rec,sizeof(rec));
        base_color_images.reserve(1);
        const auto& a=*typed.artifact;
        try {
            begin();
            check(rw_artifact_stage::d3d12::record_artifact_upload(device.Get(),list.Get(),rw_artifact_ffi::view(a),
                a.max_tight,a.max_copy,a.max_texture_allocation,a.max_upload_allocation,cpu,artifact_probe_pending),"RW_TX_PREVIEW_Upload");
            submit();
            base_color_images.push_back(std::move(artifact_probe_pending.texture));
            artifact_probe_pending=rw_typed_texture::d3d12::UploadResult{};
        }catch(...){
            if(!recording_transaction.in_flight()&&SUCCEEDED(discard_abandoned_recording()))
                artifact_probe_pending=rw_typed_texture::d3d12::UploadResult{};
            throw;
        }
        cpu.ptr+=step;
        D3D12_SHADER_RESOURCE_VIEW_DESC null_view{};null_view.Format=DXGI_FORMAT_R32G32B32A32_FLOAT;
        null_view.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;null_view.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;null_view.Texture2D.MipLevels=1u;
        for(uint32_t slot=1;slot<6;++slot){device->CreateShaderResourceView(nullptr,&null_view,cpu);cpu.ptr+=step;}
        D3D12_SHADER_RESOURCE_VIEW_DESC record{};record.Format=DXGI_FORMAT_UNKNOWN;record.ViewDimension=D3D12_SRV_DIMENSION_BUFFER;
        record.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;record.Buffer.NumElements=1u;record.Buffer.StructureByteStride=sizeof(rec);
        device->CreateShaderResourceView(material_record_buffer.Get(),&record,cpu);cpu.ptr+=step;
        rw_material_execution::bind(device.Get(),cpu,dynamic_bank(nullptr,nullptr),nullptr,[](uint32_t)->ID3D12Resource*{return nullptr;});
        bind_primary_property_index(cpu,nullptr);
    }
    // TA.2d: same descriptor layout and shader records, native typed SRVs.
    // All hashes and actual D3D12 allocations are checked before uploads.
    // One upload at a time; the session owns pending resources across uncertain fences.
    void bind_primary_property_index(D3D12_CPU_DESCRIPTOR_HANDLE cpu,ID3D12Resource* buffer,const rw_compiled_material::Request* packet=nullptr){
        const auto step=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        cpu.ptr+=uint64_t(rw_raster_material_records::property_index_offset)*step;
        D3D12_SHADER_RESOURCE_VIEW_DESC view{};view.Format=DXGI_FORMAT_R32_TYPELESS;view.ViewDimension=D3D12_SRV_DIMENSION_BUFFER;view.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
        auto* bound=buffer?buffer:empty_property_index();
        view.Buffer.NumElements=static_cast<UINT>(bound->GetDesc().Width/4u);view.Buffer.Flags=D3D12_BUFFER_SRV_FLAG_RAW;
        device->CreateShaderResourceView(bound,&view,cpu);
        // Exact packet-local image indices, shared with Reflection and RAW107.
        // All unused descriptors are explicit nulls, including legacy routes.
        for(uint32_t i=0;i<rw_raster_material_records::property_image_count;++i){
            cpu.ptr+=step;
            const bool live=buffer&&packet&&i<packet->image_count;
            auto* image=live?base_color_images[i].Get():nullptr;
            D3D12_SHADER_RESOURCE_VIEW_DESC tex{};tex.Format=image?image->GetDesc().Format:DXGI_FORMAT_R32G32B32A32_FLOAT;
            tex.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;tex.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
            tex.Texture2D.MipLevels=live?packet->images[i].artifact.header->mip_count:1u;
            device->CreateShaderResourceView(image,&tex,cpu);
        }
    }
    // Private candidate staging on the existing Session queue/residency.
    // Never alters the ordinary image bank or the live descriptor heap.
    std::shared_ptr<const rw_gas_execution::d3d12::Binding> stage_gas_binding(std::shared_ptr<const rw_gas_execution::Snapshot> source){
        namespace gas=rw_gas_execution;
        if(!source||!source->native_bound()||recording_transaction.in_flight()||command_list_recording||artifact_probe_pending.texture||artifact_probe_heap)throw std::runtime_error("RW_GAS_STAGE_NATIVE_SCOPE");
        constexpr uint64_t image_alloc=128ull*1024u*1024u,total_alloc=512ull*1024u*1024u;
        uint64_t textures=0,uploads=0;
        std::vector<gas::d3d12::ImageLease> image_leases;image_leases.reserve(source->images().size());
        // Preflight every exact image before recording any upload.
        for(const auto& image:source->images()){
            const auto v=image->view();const auto& a=v.artifact;const auto& h=*a.header;
            if(!(a.max_tight<=96ull*1024u*1024u&&a.max_copy<=100ull*1024u*1024u&&a.max_texture_allocation<=image_alloc&&a.max_upload_allocation<=image_alloc))throw std::runtime_error("RW_GAS_STAGE_IMAGE_BUDGET");
            if(!rw_artifact_stage::d3d12::verify_payload_sha256(rw_artifact_ffi::view(a)))throw std::runtime_error("RW_GAS_STAGE_IMAGE_HASH");
            const auto format=rw_typed_texture::d3d12::dxgi_format(h.format);
            check(rw_typed_texture::d3d12::check_sample_support(device.Get(),format),"RW_GAS_FORMAT");
            D3D12_RESOURCE_DESC desc{};desc.Dimension=D3D12_RESOURCE_DIMENSION_TEXTURE2D;desc.Width=h.width;desc.Height=h.height;desc.DepthOrArraySize=1;desc.MipLevels=static_cast<UINT16>(h.mip_count);desc.Format=format;desc.SampleDesc.Count=1;desc.Layout=D3D12_TEXTURE_LAYOUT_UNKNOWN;
            UINT64 total=0;device->GetCopyableFootprints(&desc,0,h.mip_count,0,nullptr,nullptr,nullptr,&total);
            if(!total||total>a.max_copy)throw std::runtime_error("RW_GAS_STAGE_COPY_BUDGET");
            const auto upload_desc=rw_typed_texture::d3d12::buffer_desc(total);
            const auto ta=device->GetResourceAllocationInfo(0,1,&desc).SizeInBytes,ua=device->GetResourceAllocationInfo(0,1,&upload_desc).SizeInBytes;
            if(!(ta&&ua&&ta<=a.max_texture_allocation&&ua<=a.max_upload_allocation&&ta<=total_alloc-textures&&ua<=total_alloc-uploads))throw std::runtime_error("RW_GAS_STAGE_ALLOCATION_BUDGET");
            textures+=ta;uploads+=ua;
            gas::d3d12::ImageLease lease{};lease.image=image;lease.fence=fence;
            if(compiled_instance_count&&base_color_heap&&compiled_image_keys.size()==base_color_images.size()&&completed_fence){
                for(size_t i=0;i<compiled_image_keys.size();++i){const auto& k=compiled_image_keys[i];
                    if(base_color_images[i]&&!std::memcmp(k.hash.data(),a.compile_key,32)&&!std::memcmp(k.hash.data()+32,a.payload_sha256,32)&&k.width==h.width&&k.height==h.height&&k.mips==h.mip_count&&k.format==h.format){lease.resource=base_color_images[i];lease.completed_fence=completed_fence;break;}
                }
            }
            image_leases.push_back(std::move(lease));
        }
        try{
            for(auto& lease:image_leases){if(lease.resource)continue;
                const auto v=lease.image->view();const auto& a=v.artifact;
                D3D12_DESCRIPTOR_HEAP_DESC hd{};hd.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;hd.NumDescriptors=1;
                check(device->CreateDescriptorHeap(&hd,IID_PPV_ARGS(artifact_probe_heap.GetAddressOf())),"RW_GAS_TEXTURE_STAGE_HEAP");
                begin();check(rw_artifact_stage::d3d12::record_artifact_upload(device.Get(),list.Get(),rw_artifact_ffi::view(a),a.max_tight,a.max_copy,a.max_texture_allocation,a.max_upload_allocation,artifact_probe_heap->GetCPUDescriptorHandleForHeapStart(),artifact_probe_pending),"RW_GAS_TEXTURE_UPLOAD");
                submit();lease.resource=std::move(artifact_probe_pending.texture);lease.completed_fence=completed_fence;
                artifact_probe_pending=rw_typed_texture::d3d12::UploadResult{};artifact_probe_heap.Reset();
            }
            return gas::d3d12::Binding::create(device.Get(),std::move(source),std::move(image_leases));
        }catch(...){if(!recording_transaction.in_flight()&&SUCCEEDED(discard_abandoned_recording())){artifact_probe_pending=rw_typed_texture::d3d12::UploadResult{};artifact_probe_heap.Reset();}else gas_recording_uncertain=true;throw;}
    }
    // A hit is the identical owned capture, not a revision/digest/token match.
    // Never use a cache to weaken the ordinary draw/scene witness checks.
    void gas_residency_receipt(const char* event,uint64_t revision,uint64_t use_fence){
        wchar_t qa[2]{};
        if(GetEnvironmentVariableW(L"RW_GPU_GAS_QA_DIAGNOSTICS",qa,2u)==1u&&qa[0]==L'1')
            std::fprintf(stderr,"[GAS RESIDENCY] event=%s scene=%llu fence=%llu\n",event,(unsigned long long)revision,(unsigned long long)use_fence);
        if(std::strcmp(event,"reuse")!=0)rw_gpu_runtime_log::write("raster","[INFO] RW_GAS_RESIDENCY; event=%s scene=%llu fence=%llu\n",event,(unsigned long long)revision,(unsigned long long)use_fence);
    }
    std::shared_ptr<const rw_gas_execution::d3d12::Binding> acquire_gas_binding(const GasDrawContext& gas){
        if(!fence||gas_recording_uncertain||recording_transaction.in_flight()||command_list_recording||artifact_probe_pending.texture||artifact_probe_heap)
            throw std::runtime_error("RW_GAS_STAGE_NATIVE_SCOPE");
        const auto observed=fence->GetCompletedValue();
        if(observed==UINT64_MAX||observed<completed_fence||FAILED(device->GetDeviceRemovedReason())){
            gas_recording_uncertain=true;throw std::runtime_error("RW_GPU_SUBMISSION_UNCERTAIN_SESSION_REOPEN_REQUIRED");
        }
        if(auto binding=gas_resident.find(gas.source,observed)){gas_frame_reused=true;return binding;}
        gas_frame_reused=false;
        // Bounded one-slot residency: retire old GPU storage before staging
        // a different capture, without revoking its independent CPU lease.
        if(gas_resident.retire(observed))gas_residency_receipt("retire-replace",gas.pin.revision,observed);
        return stage_gas_binding(gas.source);
    }
    void prepare_compiled_material(const rw_compiled_material::Request& packet,uint64_t token=0,bool final_scope=false){
        constexpr uint64_t image_tight=96ull*1024*1024,image_copy=100ull*1024*1024;
        constexpr uint64_t image_alloc=128ull*1024*1024,total_alloc=512ull*1024*1024;
        if(!rw_compiled_material::admit(packet)||packet.max_total_tight>total_alloc||packet.max_total_copy>total_alloc||artifact_probe_pending.texture||artifact_probe_heap)
            throw std::runtime_error("RW_TX_MATERIAL_NATIVE_ADMISSION");
        // Token comes only from the isolated preview or native DComp owner.
        // The first use independently verifies payload and allocation budgets;
        // a matching immutable projection token may reuse that verification.
        const bool same_token=token&&compiled_resident_token==token&&compiled_resident_final==final_scope&&
            compiled_image_keys.size()==packet.image_count&&base_color_images.size()==packet.image_count&&base_color_heap&&
            compiled_instance_count==packet.instance_count&&material_record_buffer&&
            compiled_table_layout.owner_to_table.size()==packet.instance_count&&!compiled_table_layout.representatives.empty();
        bool verified=same_token;
        if(verified)for(uint32_t i=0;i<packet.image_count;++i){const auto& a=packet.images[i].artifact;const auto& h=*a.header;const auto& k=compiled_image_keys[i];
            if(!base_color_images[i]||std::memcmp(k.hash.data(),a.compile_key,32)||std::memcmp(k.hash.data()+32,a.payload_sha256,32)||k.width!=h.width||k.height!=h.height||k.mips!=h.mip_count||k.format!=h.format){verified=false;break;}}
        const auto previous_rt_generation=compiled_rt_binding_generation;
        compiled_rt_binding_generation=0;
        compiled_resident_token=0; // publish only after successful preparation
        std::vector<CompiledImageIdentity> keys;keys.reserve(packet.image_count);
        uint64_t actual_texture_total=0,actual_upload_total=0;
        for(uint32_t i=0;i<packet.image_count;++i){
            const auto& a=packet.images[i].artifact;const auto& h=*a.header;
            if(a.max_tight>image_tight||a.max_copy>image_copy||a.max_texture_allocation>image_alloc||a.max_upload_allocation>image_alloc||(!verified&&!rw_artifact_stage::d3d12::verify_payload_sha256(rw_artifact_ffi::view(a))))
                throw std::runtime_error("RW_TX_MATERIAL_NATIVE_HASH_OR_BUDGET");
            CompiledImageIdentity key{};std::memcpy(key.hash.data(),a.compile_key,32);std::memcpy(key.hash.data()+32,a.payload_sha256,32);
            key.width=h.width;key.height=h.height;key.mips=h.mip_count;key.format=h.format;keys.push_back(key);
            if(verified)continue; // existing validated residency, no new allocation
            const auto format=rw_typed_texture::d3d12::dxgi_format(h.format);
            check(rw_typed_texture::d3d12::check_sample_support(device.Get(),format),"RW_TX_MATERIAL_FORMAT");
            D3D12_RESOURCE_DESC desc{};desc.Dimension=D3D12_RESOURCE_DIMENSION_TEXTURE2D;desc.Width=h.width;desc.Height=h.height;desc.DepthOrArraySize=1;desc.MipLevels=static_cast<UINT16>(h.mip_count);desc.Format=format;desc.SampleDesc.Count=1;desc.Layout=D3D12_TEXTURE_LAYOUT_UNKNOWN;
            UINT64 total=0;device->GetCopyableFootprints(&desc,0,h.mip_count,0,nullptr,nullptr,nullptr,&total);
            if(!total||total>a.max_copy)throw std::runtime_error("RW_TX_MATERIAL_NATIVE_COPY_BUDGET");
            const auto upload_desc=rw_typed_texture::d3d12::buffer_desc(total);
            const auto ta=device->GetResourceAllocationInfo(0,1,&desc).SizeInBytes;
            const auto ua=device->GetResourceAllocationInfo(0,1,&upload_desc).SizeInBytes;
            if(!ta||!ua||ta>a.max_texture_allocation||ua>a.max_upload_allocation||ta>total_alloc-actual_texture_total||ua>total_alloc-actual_upload_total)
                throw std::runtime_error("RW_TX_MATERIAL_NATIVE_ALLOCATION_BUDGET");
            actual_texture_total+=ta;actual_upload_total+=ua;
        }
        bool reuse=compiled_image_keys.size()==keys.size()&&base_color_images.size()==keys.size()&&base_color_heap;
        if(reuse)for(size_t i=0;i<keys.size();++i){const auto& a=keys[i];const auto& b=compiled_image_keys[i];if(!base_color_images[i]||a.hash!=b.hash||a.width!=b.width||a.height!=b.height||a.mips!=b.mips||a.format!=b.format){reuse=false;break;}}
        const auto step=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        // Compute exact descriptor equivalence once per newly admitted
        // projection. Full per-owner map buffer is retained for reflection/RT.
        // Reuse the exact GPU binding view on immutable verified token hits.
        const auto next_binding_maps=verified?std::vector<RwRasterMaterialInstanceV8>{}:rw_compiled_material::gpu_binding_maps(packet);
        const auto& binding_maps=verified?material_record_key.records():next_binding_maps;
        if(binding_maps.size()!=packet.instance_count)throw std::runtime_error("RW_TX_GPU_BINDING_MAP_COUNT");
        if(!verified)compiled_table_layout=rw_compiled_binding_layout::build(binding_maps.data(),packet.instance_count);
        const auto table_count=static_cast<uint32_t>(compiled_table_layout.representatives.size());
        const bool heap_changed=!reuse||compiled_instance_count!=packet.instance_count||
            base_color_heap->GetDesc().NumDescriptors!=rw_raster_material_records::heap_count(table_count);
        if(!verified||heap_changed)compiled_common_generation=0;
        if(reuse&&heap_changed){
            check(discard_abandoned_recording(),"RW_TX_MATERIAL_DISCARD");
            D3D12_DESCRIPTOR_HEAP_DESC hd{};hd.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;hd.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
            hd.NumDescriptors=rw_raster_material_records::heap_count(table_count);
            base_color_heap.Reset();check(device->CreateDescriptorHeap(&hd,IID_PPV_ARGS(base_color_heap.GetAddressOf())),"RW_TX_MATERIAL_HEAP");
        }
        uint32_t upload_count=0,reused_count=reuse?packet.image_count:0;
        if(!reuse){
            check(discard_abandoned_recording(),"RW_TX_MATERIAL_DISCARD");
            auto previous=std::move(base_color_images);auto old_keys=std::move(compiled_image_keys);
            if(previous.size()!=old_keys.size())old_keys.clear();
            const auto matches=rw_material_residency_plan::match(old_keys,keys,[](const auto& a,const auto& b){return a.hash==b.hash&&a.width==b.width&&a.height==b.height&&a.mips==b.mips&&a.format==b.format;});
            compiled_image_keys.clear();compiled_instance_count=0;base_color_ready=false;base_color_image_key.reset();
            base_color_images.resize(packet.image_count);base_color_uploads.clear();base_color_heap.Reset();
            for(uint32_t i=0;i<packet.image_count;++i)if(matches[i]!=UINT32_MAX&&previous[matches[i]]){base_color_images[i]=std::move(previous[matches[i]]);++reused_count;}
            previous.clear(); // retire unreferenced allocations only after the completed fence

            D3D12_DESCRIPTOR_HEAP_DESC hd{};hd.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;hd.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
            hd.NumDescriptors=rw_raster_material_records::heap_count(table_count);
            check(device->CreateDescriptorHeap(&hd,IID_PPV_ARGS(base_color_heap.GetAddressOf())),"RW_TX_MATERIAL_HEAP");
            for(uint32_t i=0;i<packet.image_count;++i){if(base_color_images[i])continue;const auto& a=packet.images[i].artifact;
                try{
                    begin();
                    check(rw_artifact_stage::d3d12::record_artifact_upload(device.Get(),list.Get(),rw_artifact_ffi::view(a),a.max_tight,a.max_copy,a.max_texture_allocation,a.max_upload_allocation,base_color_heap->GetCPUDescriptorHandleForHeapStart(),artifact_probe_pending),"RW_TX_MATERIAL_UPLOAD");
                    submit();base_color_images[i]=std::move(artifact_probe_pending.texture);++upload_count;artifact_probe_pending=rw_typed_texture::d3d12::UploadResult{};
                }catch(...){if(!recording_transaction.in_flight()&&SUCCEEDED(discard_abandoned_recording()))artifact_probe_pending=rw_typed_texture::d3d12::UploadResult{};throw;}
            }
        }
        // Rewrite binding records without re-uploading images when mapping alone changes.
        const auto bytes=uint64_t(packet.instance_count)*sizeof(RwRasterMaterialInstanceV8);
        const bool records_changed=!material_record_buffer||(!verified&&!material_record_key.matches_compiled(binding_maps.data(),packet.instance_count));
        if(records_changed){
            material_record_buffer=upload(device.Get(),binding_maps.data(),bytes);
            material_record_key.capture(binding_maps.data(),packet.instance_count);
        }
        bool dynamic_changed=false;
        if(!verified){
            if(packet.execution){
                auto words=rw_compiled_material::gpu_execution_words(packet);
                if(!dynamic_material_buffer||words!=dynamic_material_words){
                    dynamic_material_buffer=upload(device.Get(),words.data(),uint64_t(words.size())*sizeof(uint32_t));
                    dynamic_material_words=std::move(words);dynamic_changed=true;
                }
            }else if(dynamic_material_buffer){dynamic_material_buffer.Reset();dynamic_material_words.clear();dynamic_changed=true;}
        }
        // Exact content, not the residency token, determines indexed buffer reuse.
        const bool index_changed=packet.indexed_size?( !primary_property_index_buffer||primary_property_index_bytes.size()!=packet.indexed_size||std::memcmp(primary_property_index_bytes.data(),packet.indexed,size_t(packet.indexed_size))!=0):primary_property_index_buffer.Get()!=nullptr;
        if(index_changed){
            if(packet.indexed_size){primary_property_index_buffer=upload(device.Get(),packet.indexed,packet.indexed_size);primary_property_index_bytes.assign(packet.indexed,packet.indexed+size_t(packet.indexed_size));}
            else{primary_property_index_buffer.Reset();primary_property_index_bytes.clear();}
        }
        if(!verified||heap_changed||dynamic_changed||index_changed){
            auto cpu=base_color_heap->GetCPUDescriptorHandleForHeapStart();cpu.ptr+=rw_raster_material_records::descriptor_offset(table_count)*step;
            rw_material_execution::bind(device.Get(),cpu,dynamic_bank(dynamic_material_buffer.Get(),packet.execution),packet.execution,[&](uint32_t index){return base_color_images[index].Get();});
            bind_primary_property_index(cpu,primary_property_index_buffer.Get(),&packet);
        }
        const bool copy_common=compiled_common_generation!=beauty_common_generation||heap_changed;
        const bool write_table=!verified||heap_changed||records_changed;
        perf_compiled_record_upload=unsigned(records_changed);
        perf_compiled_table_writes=write_table?table_count:0;
        perf_common_copies=copy_common?table_count*2u:0;
        if(copy_common||write_table)for(uint32_t table=0;table<table_count;++table){
            const uint32_t i=compiled_table_layout.representatives[table];
            auto cpu=base_color_heap->GetCPUDescriptorHandleForHeapStart();cpu.ptr+=size_t(rw_raster_material_records::descriptor_offset(table))*step;
            if(copy_common)device->CopyDescriptorsSimple(2,cpu,beauty_common_cpu_heap->GetCPUDescriptorHandleForHeapStart(),D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
            cpu.ptr+=2u*step;
            if(!write_table)continue;
            for(const auto& map:binding_maps[i].slots){
                const auto index=map.v7.image_index;const bool bound=index!=UINT32_MAX;
                D3D12_SHADER_RESOURCE_VIEW_DESC view{};view.Format=bound?base_color_images[index]->GetDesc().Format:DXGI_FORMAT_R32G32B32A32_FLOAT;
                view.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;view.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;view.Texture2D.MipLevels=bound?packet.images[index].artifact.header->mip_count:1u;
                device->CreateShaderResourceView(bound?base_color_images[index].Get():nullptr,&view,cpu);cpu.ptr+=step;
            }
            D3D12_SHADER_RESOURCE_VIEW_DESC record{};record.Format=DXGI_FORMAT_UNKNOWN;record.ViewDimension=D3D12_SRV_DIMENSION_BUFFER;record.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;record.Buffer.FirstElement=i;record.Buffer.NumElements=1;record.Buffer.StructureByteStride=sizeof(RwRasterMaterialInstanceV8);
            device->CreateShaderResourceView(material_record_buffer.Get(),&record,cpu);
        }
        compiled_common_generation=beauty_common_generation;
        compiled_image_keys=std::move(keys);compiled_instance_count=packet.instance_count;
        compiled_resident_token=token;compiled_resident_final=final_scope;
        if(token){
            if(verified&&!heap_changed&&!records_changed&&!dynamic_changed&&!index_changed&&previous_rt_generation)compiled_rt_binding_generation=previous_rt_generation;
            else if(compiled_rt_binding_serial!=UINT64_MAX)compiled_rt_binding_generation=++compiled_rt_binding_serial;
        }
        if(!resident_preview_session&&token){
            // Sample normal use, always log cold/new projections. Common and
            // material table writes are measured independently below.
            if(!verified||rw_gpu_runtime_log::sample_frame(++perf_resident_frames))
                rw_gpu_runtime_log::write("raster","[INFO] RW_PERF_RESIDENT_SCENE; token=%llu verified_hit=%u images=%u upload=%u descriptors=%u records=%u\n",(unsigned long long)token,unsigned(verified),packet.image_count,upload_count,unsigned(write_table),unsigned(records_changed));
        }
        if(resident_preview_session&&token&&(!verified||heap_changed||records_changed||rw_gpu_runtime_log::preview_profile()))rw_gpu_runtime_log::write("preview","[INFO] RW_MP_RESIDENT; token=%llu verified_hit=%u images=%u upload=%u descriptors=%u records=%u\n",(unsigned long long)token,unsigned(verified),packet.image_count,unsigned(upload_count!=0),unsigned(heap_changed||records_changed),unsigned(records_changed));
        if(!reuse)rw_gpu_runtime_log::write("raster","[INFO] RW_TX_MATERIAL_RESIDENCY; reused=%u uploaded=%u images=%u\n",reused_count,upload_count,packet.image_count);
        if(!reuse||records_changed)rw_gpu_runtime_log::write("raster","[INFO] RW_TX_MATERIAL_TYPED_%s; images=%u instances=%u fence=%llu\n",reuse?"REUSE":"UPLOAD",packet.image_count,packet.instance_count,(unsigned long long)completed_fence);
    }
    void draw(const RwRasterDrawRequestV1& request,RwRasterDrawInfoV1& info,
              const RwRasterBeautyRequestV1* beauty=nullptr,bool finalReference=false,bool finalAdaptive=false,const RwRasterMaterialSetV7* textures=nullptr,
              const RwAuthoredUvSetV1* uv=nullptr,const uint64_t* uv_uids=nullptr,const RwAuthoredFrameSetV1* frames=nullptr,const RwRasterMaterialSetV8* axes=nullptr,const rw_typed_preview::Request* typed=nullptr,const rw_compiled_material::Request* compiled=nullptr,uint64_t resident_token=0,bool final_resident_scope=false,const RwRasterRegionalUniformV1* regional=nullptr,const GasDrawContext* gas=nullptr) {
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
        gas_qa_primary_fence=0;gas_qa_coat_guides=false;gas_reflection_aov_bytes=0;
#endif
        const auto* gas_rt_view=gas&&beauty?rw_raster_beauty_rt6_v11(beauty):nullptr;
        const auto* gas_rt_scale=gas&&beauty?rw_raster_beauty_rt6_v9(beauty):nullptr;
        const auto* gas_rt_depth=gas&&beauty?rw_raster_beauty_rt6_v8(beauty):nullptr;
        const bool gas_final=gas&&finalReference&&gas_rt_view&&gas_rt_depth&&gas_rt_view->diagnostic_view==0u&&
            rw_rt6_quality::gas_final_supported(gas_rt_depth->max_indirect_depth,finalAdaptive);
        const bool gas_dxr=gas&&rt3d_experimental&&rt_mode_explicit&&rt3d_selected&&gas_rt_view&&gas_rt_scale&&
            (gas_final||(!finalReference&&gas_rt_view->diagnostic_view==107u))&&gas_rt_scale->render_scale_percent==100u&&
            rt1b.requested_render_profile()!=rw_rt_interactive::Profile::Interactive&&beauty->lighting_mode==0u&&rt1b.gas_configured();
        const bool gas_reflection=gas&&!gas_dxr&&request.mode==RW_RASTER_MODE_BEAUTY&&effect_modes[RW_RASTER_MODE_BEAUTY].reflections&&gas_post_pso&&unified_ray.available()&&unified_rt.supported();
        RwRasterRegionalV2 gas_regional{};std::vector<RwRasterEmissionColorV1> gas_colors;
        if(gas){
            // Explicit private RAW107 and Raster Beauty 1x (including bounded RayQuery Reflection). No fallback
            // to ordinary RT or other targets when the context is present.
            if(!gas_raster_root||!gas_raster_pso[0]||!gas_raster_pso[1]||!gas_raster_pso[2]||!regional||
               regional->size!=sizeof(*regional)||regional->abi_version!=RW_RASTER_REGIONAL_UNIFORM_ABI_V1||
               request.mode!=RW_RASTER_MODE_BEAUTY||!beauty||compiled||textures||typed||axes||
               (uv&&!uv_uids)||(!uv&&(uv_uids||frames))||
               (finalReference&&(!gas_final||!gas_dxr))||(finalAdaptive&&!gas_final)||resident_token||final_resident_scope||(resident_preview_session&&(gas_dxr||gas_reflection||finalReference))||
               effect_modes[RW_RASTER_MODE_BEAUTY].flags||(effect_modes[RW_RASTER_MODE_BEAUTY].reflections&&!gas_reflection)||
               rt1b_experimental||rt2_experimental||rt2b_experimental||rt3b_experimental||rt3c2_experimental||rt3c2b_experimental||
               ((rt3d_experimental&&(!rt_mode_explicit||rt3d_selected))&&!gas_dxr)||aa1_history||aa1_reprojection||aa1_color_reconstruction||
               hdri_diag_variant||nvidia_dlaa_qa_telemetry||!gas->source||
               !gas->source->matches_scene(gas->rows,gas->spans,gas->geometry,gas->pin)||
               !gas->source->matches_native_draw(request,gas->instance_uids,gas->mesh_uids)||
               regional->instance_count!=gas->rows.size()||regional->span_count!=gas->spans.size()||
               !regional->instances||!regional->spans||!regional->owners||
               std::memcmp(regional->instances,gas->rows.data(),gas->rows.size()*sizeof(gas->rows[0]))||
               std::memcmp(regional->spans,gas->spans.data(),gas->spans.size()*sizeof(gas->spans[0]))||
               regional->owner_count!=rw_property_index::word(gas->source->indexed().data(),2u))
                throw std::runtime_error("RW_GAS_RASTER_SCOPE_UNSUPPORTED");
            const auto& bank=gas->source->indexed();
            for(uint32_t i=0;i<regional->owner_count;++i){std::array<float,4> emission{};
                if(!rw_property_index::uniform_value(bank.data(),bank.size(),i,rw_property_index::legacy_emission_color,emission)||emission!=std::array<float,4>{}||regional->owners[i].reserved!=0.f)
                    throw std::runtime_error("RW_GAS_EMISSION_SCOPE");
                // The private contextual shaders now resolve independent Coat N/T.
                // No change to ordinary target admission or the optical/EDF fences.
                if(!rw_property_index::target_opaque_context_admitted(bank.data(),bank.size(),i,true))
                    throw std::runtime_error("RW_GAS_COAT_FRAME_INVALID");

            }
            if(gas_dxr||gas_reflection){
                // Existing native regional t1 packing consumes V2. This is a
                // synchronous private projection of the SAME owners/spans/rows,
                // not a public V2 contextual admission or another authority.
                gas_colors.resize(regional->owner_count);gas_regional.base=*regional;
                gas_regional.base.size=sizeof(gas_regional);gas_regional.base.abi_version=RW_RASTER_REGIONAL_ABI_V2;
                gas_regional.emission_colors=gas_colors.data();regional=&gas_regional.base;
            }
        }
        const auto* regional_v2=rw_raster_regional_v2(regional);
        const bool regional_rt_selected=regional_v2&&rt3d_experimental&&rt_mode_explicit&&rt3d_selected;
        const bool optical_scene=rw_optical_scene::has_optics(regional_v2);
        const bool opticalFinal=optical_scene&&finalReference&&rw_optical_scene::final_optical_scope(regional_v2,compiled);
        if(optical_scene&&(!regional_rt_selected||!beauty||beauty->lighting_mode!=0u||(finalReference&&!opticalFinal)||(finalAdaptive&&!opticalFinal)||!rw_optical_scene::indexed_scope(regional_v2,compiled)))
            throw std::runtime_error("RW_PBR_SCENE_REQUIRES_RAW107_HDRI_UNIFORM");
        if(regional){
            // Ordinary regional ray path stays RAW107 only. The private GAS
            // RayQuery variant requires the same admitted regional owner table.
            if(request.mode!=RW_RASTER_MODE_BEAUTY||!rw_raster_beauty_header_compatible(beauty)||
               (!regional_v2&&((!gas&&beauty->abi_version!=RW_RASTER_BEAUTY_ABI_V1)||regional->size!=sizeof(*regional)||regional->abi_version!=RW_RASTER_REGIONAL_UNIFORM_ABI_V1))||regional->reserved||
               regional->instance_count!=request.instance_count||!regional->owner_count||!regional->owners||
               (finalReference&&!(gas_final&&gas_dxr)&&!opticalFinal)||(finalAdaptive&&!gas_final&&!opticalFinal)||textures||axes||typed||(!regional_v2&&resident_token)||(resident_preview_session&&!optical_scene&&!gas)||
               (!regional_v2&&!compiled&&!gas&&(uv||uv_uids||frames))||(uv&&!uv_uids)||(!uv&&(uv_uids||frames))||
               rt1b_experimental||rt2_experimental||rt2b_experimental||rt3b_experimental||rt3c2_experimental||rt3c2b_experimental||
               (rt3d_experimental&&(!rt_mode_explicit||rt3d_selected)&&!regional_rt_selected)||(effect_modes[RW_RASTER_MODE_BEAUTY].reflections&&!gas_reflection)||
               (effect_modes[RW_RASTER_MODE_BEAUTY].flags&(RW_RASTER_EFFECT_NVIDIA_DLAA|RW_RASTER_EFFECT_NVIDIA_DLSS_SR))||
               aa1_history||aa1_reprojection||aa1_color_reconstruction||nvidia_dlaa_qa_telemetry||hdri_diag_variant!=0u)
                throw std::runtime_error("MG_REGIONAL_RASTER_SCOPE_UNSUPPORTED");
        }
        if(final_resident_scope){
            if(!resident_token||!compiled||!finalReference||resident_preview_session)throw std::runtime_error("RW_MP_FINAL_RESIDENT_SCOPE");
        }else if(resident_token&&(!compiled||finalReference||finalAdaptive))throw std::runtime_error("RW_MP_RESIDENT_SCOPE");
        if(!resident_token){compiled_resident_token=0;compiled_rt_binding_generation=0;}
        if(!compiled){compiled_table_layout={};compiled_common_generation=0;}
        perf_compiled_record_upload=0;perf_compiled_table_writes=0;perf_common_copies=0;
        if(recording_transaction.in_flight())throw std::runtime_error("RW_GPU_SUBMISSION_UNCERTAIN_SESSION_REOPEN_REQUIRED");
        if(gas_frame||gas_recording_uncertain)throw std::runtime_error("RW_GAS_PREVIOUS_RECORDING_UNCERTAIN_SESSION_REOPEN_REQUIRED");
        if(gas_dxr)rt1b.ensure_gas_state();
        if(rt_pending_stage){check(discard_abandoned_recording(),"RW_RT_STAGE_DISCARD");rt_pending_stage.reset();}
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
        if(gas_reflection){
            if(gas_reflection_aov_enabled()){
                gas_reflection_aov_bytes=rw_gas_reflection_aov::byte_count(request.width,request.height);
                if(!gas_reflection_aov_bytes)throw std::runtime_error("RW_GAS_REFLECTION_AOV_BUDGET");
            }
            ensure_gas_reflection_aov(gas_reflection_aov_bytes);
        }else if(gas_reflection_aov){
            // No pending recording may retain the prior UAV descriptor/address.
            const uint64_t observed=fence->GetCompletedValue();
            if(command_list_recording||observed==UINT64_MAX||observed<completed_fence||FAILED(device->GetDeviceRemovedReason()))throw std::runtime_error("RW_GAS_REFLECTION_AOV_RETIRE_UNCERTAIN");
            gas_reflection_aov.Reset();gas_reflection_aov_capacity=0;
        }
#endif
        if(typed&&(textures||axes||uv||frames||finalReference||finalAdaptive||!beauty||request.mode!=RW_RASTER_MODE_BEAUTY||request.instance_count!=1||request.mesh_count!=1||
           rt1b_experimental||rt2_experimental||rt2b_experimental||rt3b_experimental||rt3c2_experimental||rt3c2b_experimental||(rt3d_experimental&&(!rt_mode_explicit||rt3d_selected))||
           effect_modes[RW_RASTER_MODE_BEAUTY].reflections||(effect_modes[RW_RASTER_MODE_BEAUTY].flags&(RW_RASTER_EFFECT_NVIDIA_DLAA|RW_RASTER_EFFECT_NVIDIA_DLSS_SR))||!rw_typed_preview::admit(*typed)||compiled))
            throw std::runtime_error("RW_TX_PREVIEW_ROUTE_UNSUPPORTED");
        if(compiled&&(textures||axes||typed||!beauty||request.mode!=RW_RASTER_MODE_BEAUTY||
           (uv&&!uv_uids)||(!uv&&(uv_uids||frames))||!rw_compiled_material::admit(*compiled)||compiled->instance_count!=(regional?regional->owner_count:request.instance_count)))
            throw std::runtime_error("RW_TX_MATERIAL_SCENE_ROUTE_INVALID");
        const auto beauty_cpu_start=std::chrono::steady_clock::now();
        const bool beauty_mode=request.mode==RW_RASTER_MODE_BEAUTY;
        last_beauty_gpu_ms=-1.;last_beauty_record_ms=-1.;last_beauty_fence_wait_ms=-1.;
        const bool working_material=request.mode==RW_RASTER_MODE_SOLID||
            request.mode==RW_RASTER_MODE_SOLID_TRIANGLE_WIRE||
            request.mode==RW_RASTER_MODE_SOLID_CREASE_EDGES;
        const bool material_mode=beauty!=nullptr;
        if((beauty_mode&&!material_mode)||(material_mode&&!beauty_mode&&!working_material))
            throw std::runtime_error("RW_RASTER_MATERIAL_ROUTE_INVALID");
        const auto* rasterEmissionExt=rw_raster_beauty_rt6_v12(beauty);
        const bool rasterEmission=beauty_mode&&!finalReference&&rasterEmissionExt&&(rasterEmissionExt->reserved_v12&rw_final_material::emission_v1)!=0u&&
            !(rt1b_experimental||rt2_experimental||rt2b_experimental||rt3b_experimental||rt3c2_experimental||rt3c2b_experimental||(rt3d_experimental&&(!rt_mode_explicit||rt3d_selected)));
        const auto emission_record=[&](uint32_t i){
            const auto* colors=rw_raster_beauty_rt6_v13(beauty);
            return rw_final_material::raster_emission(beauty->materials[i].reserved,colors?&colors->emission_colors[i]:nullptr);
        };
        if(beauty){
            if(!rw_raster_beauty_header_compatible(beauty)||
               beauty->material_count!=request.instance_count||
               (beauty->material_count&&!beauty->materials)||beauty->lighting_mode>2||
               !rw_raster_math::finite(beauty->camera_position_xyz,3))
                throw std::runtime_error("RW_RASTER_BEAUTY_HEADER_INVALID");
            const float vals[]={beauty->exposure,beauty->ambient,beauty->environment,
                beauty->key,beauty->fill,beauty->rim};
            const float lo[]={0.25f,0.f,0.f,0.f,0.f,0.f};
            const float hi[]={4.f,2.f,3.f,8.f,8.f,8.f};
            for(int i=0;i<6;++i)if(!std::isfinite(vals[i])||vals[i]<lo[i]||vals[i]>hi[i])
                throw std::runtime_error("RW_RASTER_BEAUTY_LIGHT_INVALID");
            const auto* emissionExt=rw_raster_beauty_rt6_v12(beauty);
            const auto* emissionQa=rw_raster_beauty_rt6_v11(beauty);
            const bool rawEmission=rw_final_material::raw_emission_view(
                beauty_mode&&rt3d_experimental&&rt3d_selected,
                emissionExt&&(emissionExt->reserved_v12&rw_final_material::emission_v1)!=0u,
                rt1b.requested_render_profile()==rw_rt_interactive::Profile::Interactive,
                emissionQa?emissionQa->diagnostic_view:0u);
            const auto emissionView=emissionQa?emissionQa->diagnostic_view:0u;
            const bool rrEmission=rw_final_material::rr_emission_view(
                beauty_mode&&rt3d_experimental&&rt3d_selected,
                emissionExt&&(emissionExt->reserved_v12&rw_final_material::emission_v1)!=0u,
                rt1b.requested_render_profile()==rw_rt_interactive::Profile::Interactive,
                emissionView,rw_rt_modes::rr(emissionView));
            const bool reconstructedEmission=rw_final_material::reconstructed_emission_view(
                beauty_mode&&rt3d_experimental&&rt3d_selected,
                emissionExt&&(emissionExt->reserved_v12&rw_final_material::emission_v1)!=0u,
                rt1b.requested_render_profile()==rw_rt_interactive::Profile::Interactive,
                emissionView,rw_rt_modes::rr(emissionView));
            if(const auto* colors=rw_raster_beauty_rt6_v13(beauty)){
                if(!(finalReference||rawEmission||rrEmission||reconstructedEmission||rasterEmission)||!rw_final_material::valid_colors(*colors,beauty->material_count))
                    throw std::runtime_error("RW_MAT173_EMISSION_COLOR_SCOPE_INVALID");
            }
            for(uint32_t i=0;i<beauty->material_count;++i){
                const auto& m=beauty->materials[i];
                if(!rw_raster_math::finite(m.base_color_linear,3)||
                   m.base_color_linear[0]<0||m.base_color_linear[0]>1||
                   m.base_color_linear[1]<0||m.base_color_linear[1]>1||
                   m.base_color_linear[2]<0||m.base_color_linear[2]>1||
                   !std::isfinite(m.metallic)||m.metallic<0||m.metallic>1||
                   !std::isfinite(m.roughness)||m.roughness<0.04f||m.roughness>1||
                   !std::isfinite(m.clearcoat)||m.clearcoat<0||m.clearcoat>1||
                   m.opacity!=1.0f||!rw_final_material::valid(m.reserved,finalReference||rawEmission||rrEmission||reconstructedEmission||rasterEmission))
                    throw std::runtime_error("RW_RASTER_BEAUTY_MATERIAL_INVALID");
            }
        }
        if(request.width==0||request.height==0||request.width>8192||request.height>8192||
           uint64_t(request.width)*request.height>kPixelBudget||
           request.mode<RW_RASTER_MODE_SOLID||request.mode>(beauty_mode?RW_RASTER_MODE_BEAUTY:RW_RASTER_MODE_CLAY)||
           request.mesh_count>10000||request.instance_count>20000||
           (request.mesh_count!=0&&!request.meshes)||
           (request.instance_count!=0&&!request.instances)||
           !rw_raster_math::finite(request.view_projection_column_major,16))
            throw std::runtime_error("RW_RASTER_REQUEST_INVALID");
        uint64_t triangles=0;
        uint64_t geometry_bytes=0;
        for(uint32_t m=0;m<request.mesh_count;++m){
            const auto& mesh=request.meshes[m];
            if(!mesh.positions_xyz||!mesh.indices||mesh.vertex_count==0||
               mesh.vertex_count>2'000'000||mesh.index_count==0||mesh.index_count%3||
               !rw_raster_math::finite(mesh.positions_xyz,uint64_t(mesh.vertex_count)*3))
                throw std::runtime_error("RW_RASTER_MESH_INVALID");
            triangles+=mesh.index_count/3;
            geometry_bytes+=uint64_t(mesh.vertex_count)*3*sizeof(float)+
                            uint64_t(mesh.index_count)*sizeof(uint32_t);
            if(geometry_bytes>256ULL*1024*1024)
                throw std::runtime_error("RW_RASTER_GEOMETRY_BUDGET");
            if(triangles>kTriangleBudget)throw std::runtime_error("RW_RASTER_TRIANGLE_BUDGET");
            for(uint32_t j=0;j<mesh.index_count;++j)
                if(mesh.indices[j]>=mesh.vertex_count)throw std::runtime_error("RW_RASTER_INDEX_OUT_OF_RANGE");
        }
        for(uint32_t j=0;j<request.instance_count;++j){
            const auto& inst=request.instances[j];
            if(inst.mesh_index>=request.mesh_count||
               !rw_raster_math::finite(inst.model_column_major,16)||
               !rw_raster_math::finite(inst.base_rgba,4))
                throw std::runtime_error("RW_RASTER_INSTANCE_INVALID");
            for(float v:inst.base_rgba)if(v<0||v>1)throw std::runtime_error("RW_RASTER_COLOR_INVALID");
        }
        if(regional_v2){
            rw_owned_regional_material::validate(*regional_v2,request,gas?gas->source->attribute_count():0u);
        }else if(regional){
            std::vector<uint32_t> mesh_triangles(request.mesh_count);
            for(uint32_t m=0;m<request.mesh_count;++m)mesh_triangles[m]=request.meshes[m].index_count/3u;
            size_t attributes=0;
            if(gas)for(const auto& row:gas->rows)attributes+=row.attribute_count;
            rw_regional_material_plan::validate(regional->instances,regional->instance_count,regional->spans,regional->span_count,
                mesh_triangles.data(),mesh_triangles.size(),regional->owner_count,attributes);
            for(uint32_t i=0;i<request.instance_count;++i)
                if(regional->instances[i].mesh_index!=request.instances[i].mesh_index)
                    throw std::runtime_error("MG_REGIONAL_RASTER_INSTANCE_MISMATCH");
            for(uint32_t i=0;i<regional->owner_count;++i){
                // V1 regional constants have no explicit emission envelope.
                // Reject rather than silently dropping the emissive slot.
                if(compiled&&rw_compiled_material::property_spatial(*compiled,i,rw_property_index::legacy_emission_color))
                    throw std::runtime_error("MG_REGIONAL_EMISSION_PROFILE_UNSUPPORTED");
                const auto& m=regional->owners[i];
                if(!rw_raster_math::finite(m.base_color_linear,3)||m.base_color_linear[0]<0.f||m.base_color_linear[0]>1.f||
                   m.base_color_linear[1]<0.f||m.base_color_linear[1]>1.f||m.base_color_linear[2]<0.f||m.base_color_linear[2]>1.f||
                   !std::isfinite(m.metallic)||m.metallic<0.f||m.metallic>1.f||!std::isfinite(m.roughness)||m.roughness<0.04f||m.roughness>1.f||
                   !std::isfinite(m.clearcoat)||m.clearcoat<0.f||m.clearcoat>1.f||m.opacity!=1.f||m.reserved!=0.f)
                    throw std::runtime_error("MG_REGIONAL_RASTER_OWNER_INVALID");
            }
        }
        // RC81: QUALITY only. SDK optimal settings are obtained before the
        // temporal metadata/velocity packets and all GPU resource allocation.
        const bool sr_requested=beauty_mode&&
            (effect_modes[RW_RASTER_MODE_BEAUTY].flags&RW_RASTER_EFFECT_NVIDIA_DLSS_SR)!=0u;
        uint32_t sr_w=request.width,sr_h=request.height;
        const bool sr_enabled=sr_requested&&nvidia_dlaa_execute&&
            (nvidia_present_manually_attested||nvidia_proxy_present_observed)&&
            nvidia_streamline.quality_render_extent(request.width,request.height,sr_w,sr_h);
        // RC72: consume only the camera staged for this draw, never reuse one
        // from an earlier frame / stale host request. No matrix synthesis.
        prepared_dlaa_camera.reset();
        if(staged_dlaa_camera){
            if(staged_dlaa_camera->scene_revision==request.scene_revision){
                prepared_dlaa_camera=std::move(staged_dlaa_camera);
            }
            staged_dlaa_camera.reset();
        }
        // AA1B/B consumes the packet after checking against the SAME draw input.
        // Legacy raster calls with no packet remain byte-for-byte unjittered.
        if(staged_temporal){
            auto expected=std::move(*staged_temporal);staged_temporal.reset();
            if(expected.scene_revision!=request.scene_revision||
               expected.instances.size()!=request.instance_count)
                throw std::runtime_error("RW08_AA1BB_STAGED_DRAW_MISMATCH");
            for(uint32_t i=0;i<request.instance_count;++i)
                if(std::memcmp(expected.instances[i].current_model_column_major,
                     request.instances[i].model_column_major,16*sizeof(float))!=0)
                    throw std::runtime_error("RW08_AA1BB_STAGED_MODEL_MISMATCH");
            prepared_temporal=std::move(expected);
            // Calculate camera/instance velocity inputs once per exact draw;
            // no R16G16 render target or jitter is bound in AA1B/C.
            prepared_velocity=rw_raster_temporal_velocity::make(*prepared_temporal,
               request.view_projection_column_major,sr_enabled?sr_w:request.width,
               sr_enabled?sr_h:request.height);
            if(aa1_trace)std::fprintf(stderr,
                "[INFO] RW08_RC58_AA1BB_GPU_METADATA; seq=%llu; instances=%zu; valid=%zu; reset=%u; jitterApplied=0; motionVectors=0\n",
                (unsigned long long)prepared_temporal->sequence,
                prepared_temporal->instances.size(),
                size_t(std::count_if(prepared_temporal->instances.begin(),prepared_temporal->instances.end(),
                    [](const auto& i){return i.history_valid!=0;})),
                prepared_temporal->flags);
        }else{prepared_temporal.reset();prepared_velocity.reset();prepared_dlaa_camera.reset();}
        // VS4-AA1/A diagnostic state only: use exactly the unjittered V1
        // camera; maintain private previous/current VP and deterministic Halton.
        // Full geometry bytes are hashed only when developer trace is enabled.
        // AA1A's passive camera tracker stays separate from the additive
        // versioned instance metadata already transported by AA1B/B.
        std::optional<rw_raster_temporal::FrameInput> temporal_input;
        std::optional<rw_raster_temporal::FramePlan> temporal_plan;
        if(aa1_trace){
            using rw_raster_temporal::Signature;
            Signature geometry;
            geometry.u32(request.mesh_count);geometry.u32(request.instance_count);
            for(uint32_t i=0;i<request.mesh_count;++i){
                const auto& mesh=request.meshes[i];
                geometry.u32(mesh.vertex_count);geometry.u32(mesh.index_count);
                geometry.floats(mesh.positions_xyz,size_t(mesh.vertex_count)*3u);
                geometry.bytes(mesh.indices,size_t(mesh.index_count)*sizeof(uint32_t));
            }
            for(uint32_t i=0;i<request.instance_count;++i){
                const auto& inst=request.instances[i];
                geometry.u32(inst.mesh_index);
                geometry.floats(inst.model_column_major,16u);
                geometry.floats(inst.base_rgba,4u);
            }
            Signature appearance;
            appearance.u64(environment_content_epoch);
            appearance.floats(&environment_rotation_deg,1u);
            const auto& fx=effect_modes[request.mode];
            appearance.u32(fx.flags);
            appearance.floats(&fx.ao_strength,1u);appearance.floats(&fx.ao_radius,1u);
            appearance.floats(&fx.contact_strength,1u);
            appearance.u32(fx.shadows?1u:0u);
            appearance.floats(&fx.shadow_strength,1u);
            appearance.u32(fx.reflections?1u:0u);
            appearance.floats(&fx.reflection_strength,1u);
            appearance.floats(&fx.reflection_distance,1u);
            appearance.floats(&fx.reflection_roughness,1u);
            appearance.u32(fx.reflection_steps);
            if(beauty){
                appearance.u32(beauty->lighting_mode);
                // Camera movement is motion, not a lighting reset. The
                // unjittered VP handles it; never hash camera XYZ as material.
                const float params[]={beauty->exposure,beauty->ambient,beauty->environment,
                    beauty->key,beauty->fill,beauty->rim};
                appearance.floats(params,6u);
                for(uint32_t i=0;i<beauty->material_count;++i){
                    const auto& mat=beauty->materials[i];
                    appearance.floats(mat.base_color_linear,3u);
                    const float p[]={mat.metallic,mat.roughness,mat.clearcoat,mat.opacity};
                    appearance.floats(p,4u);
                    if(rasterEmission){const auto e=emission_record(i);appearance.floats(e.rgb,3u);appearance.floats(&e.signed_strength,1u);}
                }
            }
            if(compiled&&compiled->execution){const auto& e=*compiled->execution;
                appearance.bytes(e.records,size_t(e.record_count)*sizeof(e.records[0]));appearance.bytes(e.spans,size_t(e.program_count)*sizeof(e.spans[0]));
                appearance.bytes(e.slots,size_t(e.owner_count)*sizeof(e.slots[0]));appearance.bytes(e.sources,size_t(e.source_count)*sizeof(uint32_t));}
            rw_raster_temporal::FrameInput frame{};
            frame.render={request.width,request.height};
            frame.output=frame.render; // DLAA native 1:1; future SR will split.
            frame.scene_revision=request.scene_revision;
            frame.geometry_signature=geometry.value;
            frame.appearance_signature=appearance.value;
            frame.view_mode=request.mode;
            std::copy(request.view_projection_column_major,
                request.view_projection_column_major+16,frame.view_projection.begin());
            temporal_input.emplace(frame);
            temporal_plan.emplace(temporal_camera.plan(frame));
        }
        // Raster Beauty in Studio-only mode does not sample the world IBL,
        // but its root t0 still requires a valid 16-byte dummy RAW SRV.
        // DXR separately requires full RWIB data for its existing RT2B resources.
        const bool needs_ibl=material_mode&&beauty->lighting_mode!=1&&beauty->environment>0.0f;
        if(needs_ibl|| ((rt1b_experimental||rt2_experimental||rt2b_experimental||rt3b_experimental||rt3c2_experimental||rt3c2b_experimental||(rt3d_experimental&&(!rt_mode_explicit||rt3d_selected)))&&beauty_mode&&request.instance_count>0u))
            ensure_studio_ibl();
        // RT6-1A HF2: the DXR environment requires the full RWIB even in
        // pure Studio, while the raster Beauty shader requires a separate
        // valid dummy t0 when needs_ibl=false. These requirements coexist:
        // they are NOT mutually exclusive (old 'else if' caused a CPU crash).
        if(material_mode&&!needs_ibl&&!empty_studio_ibl_gpu){
            const uint8_t zero[16]{};
            empty_studio_ibl_gpu=upload(device.Get(),zero,sizeof(zero));
        }
        // RC81-HF5: reuse the exact derived autosmooth mesh and GPU buffers when
        // ONLY camera, AA, lights, materials or presentation changes. Previously
        // every BENCH frame rebuilt normals and allocated two UPLOAD resources
        // per mesh, even for a static scene. Source arrays are still validated
        // above; byte-exact snapshots prevent stale meshes after geometry edits.
        // The same immutable cached uploads are safe for raster, shadow and RTAS.
        const bool use_dxr_reflections=beauty_mode&&effect_modes[request.mode].reflections&&
            post_dxr_pso&&unified_rt.supported()&&unified_ray.available()&&
            request.mesh_count>0&&request.instance_count>0;
        const bool use_rt1b=(rt1b_experimental||rt2_experimental||rt2b_experimental||rt3b_experimental||rt3c2_experimental||rt3c2b_experimental||(rt3d_experimental&&(!rt_mode_explicit||rt3d_selected)))&&beauty_mode&&
            request.mesh_count>0&&request.instance_count>0;
        if(finalReference && (!use_rt1b||!rt3d_experimental))throw std::runtime_error("FINAL_CANONICAL_DXR_REQUIRED");
        const uint32_t finalNrdBefore=finalReference?rt1b.nrd_dispatches():0u;
        if(use_rt1b&&((effect_modes[request.mode].flags&
            (RW_RASTER_EFFECT_NVIDIA_DLAA|RW_RASTER_EFFECT_NVIDIA_DLSS_SR))!=0u))
            throw std::runtime_error("RC83_RT1B_NVIDIA_TEMPORAL_COMPOSITION_DEFERRED");
        // INT-1: AA TEST has its OWN native HDR path. It is never the raster
        // Beauty DLAA effect flag and never applied to production RT/RELAX.
        const auto* rtDiagnostic=beauty?rw_raster_beauty_rt6_v11(beauty):nullptr;
        const uint32_t log_view_now=rtDiagnostic?rtDiagnostic->diagnostic_view:0u;
        const bool rawCoatRoute=use_rt1b&&!finalReference&&log_view_now==107u;
        const bool requestedInteractiveCoat=use_rt1b&&!finalReference&&
            rt1b.requested_render_profile()==rw_rt_interactive::Profile::Interactive;
        const bool nrdCoatRoute=use_rt1b&&!finalReference&&rw_rt_material_maps::nrd_coat_view(requestedInteractiveCoat,log_view_now);
        const bool spatialCoatRoute=use_rt1b&&!finalReference&&rw_rt_material_maps::spatial_coat_view(requestedInteractiveCoat,log_view_now);
        const uint32_t spatialCoatNrdBefore=spatialCoatRoute?rt1b.nrd_dispatches():0u;
        const uint32_t coatNrdBefore=nrdCoatRoute?rt1b.nrd_dispatches():0u;
        const uint32_t rawCoatNrdBefore=rawCoatRoute?rt1b.nrd_dispatches():0u;
        if(log_mode!=request.mode||log_view!=log_view_now||log_width!=request.width||log_height!=request.height){
            rw_gpu_runtime_log::write("raster","[INFO] RW_GPU_FRAME_MODE; frame=%llu mode=%u rt=%u backend=%u selector=%u output=%ux%u\n",
                (unsigned long long)(frame_sequence+1u),request.mode,unsigned(use_rt1b),
                static_cast<unsigned>(rw_rt_reconstruction::from_view(log_view_now)),log_view_now,request.width,request.height);
            log_mode=request.mode;log_view=log_view_now;log_width=request.width;log_height=request.height;
        }
        const bool rtDlaaTest=use_rt1b && rtDiagnostic &&
            rw_rt_modes::dlaa(rtDiagnostic->diagnostic_view);
        const bool rtDlaaStableTest=rtDlaaTest &&
            rw_rt_modes::dlaa_test(rtDiagnostic->diagnostic_view);
        // Private selector resolved by the engine from a neutral request.
        const bool rr1eSelected=rtDiagnostic&&rw_rt_modes::rr(rtDiagnostic->diagnostic_view)&&beauty_mode&&(!rt_mode_explicit||rt3d_selected);
        if(rr1eSelected && !rw_rt_reconstruction::rr_activation_available())
            throw std::runtime_error("RW_RT_RECONSTRUCTION_UNAVAILABLE:DLSS_RR:IMPLEMENTATION_PENDING");
        if(rr1eSelected && !use_rt1b)
            throw std::runtime_error("RW_RR1D_INTERACTIVE_RT_REQUIRED");
        if(rr1eSelected && !nvidia_streamline.status().rr_supported)
            throw std::runtime_error("RW_RT_RECONSTRUCTION_UNAVAILABLE:DLSS_RR:SDK_UNSUPPORTED");
        if(rr1eSelected){char reason[192]{};if(reconstruction_status(reason,sizeof(reason))!=0)throw std::runtime_error(reason);}
        const bool rr1dActive=rr1eSelected&&use_rt1b;
        const bool rrCoatRoute=!finalReference&&rw_rt_material_maps::rr_coat_view(requestedInteractiveCoat,log_view_now,rr1dActive);
        const bool fullCoatSnapshot=finalReference||rawCoatRoute||nrdCoatRoute||rrCoatRoute||spatialCoatRoute;
        // Switching away from RR ends its SDK history before a new accepted
        // reconstruction lane begins. Prior command list already fenced.
        if(rr1e_last_active && !rr1dActive){
            if(!nvidia_streamline.release_rr_resources())
                throw std::runtime_error("RW_RR1E_HISTORY_RELEASE_ON_EXIT_FAILED");
            rr1d_last_quality=~0u;rr1d_last_width=0u;rr1d_last_height=0u;
        }
        if(rr1e_last_active!=rr1dActive){
            rw_gpu_runtime_log::write("raster","[INFO] RW_GPU_RECONSTRUCTION_CHANGE; frame=%llu rrActive=%u\n",
                (unsigned long long)(frame_sequence+1u),unsigned(rr1dActive));
            rr_log_frames=0;
        }
        rr1e_last_active=rr1dActive;
        bool rr_log_frame=false;
        uint64_t rr_frame_material_key=0;
        rr_validity_pending=false; // never publish an abandoned copy
        rr_capture.poll(rr1dActive && rw_rt_modes::rr_debug_view(rtDiagnostic->diagnostic_view)==0u);
        if(!rr1eSelected||rw_rt_modes::rr_debug_view(rtDiagnostic->diagnostic_view)!=10u)rr_validity_view_active=false;
        if(rr1dActive && rtDlaaTest)
            throw std::runtime_error("RW_RR1D_DLAA_RECONSTRUCTION_CONFLICT");
        if(!rtDlaaTest){last_rt_dlaa_qa=0u;last_rt_dlaa_jitter_active=false;}
        if(rtDlaaTest && (!nvidia_dlaa_requested || !nvidia_dlaa_execute ||
           !nvidia_streamline.status().dlss_supported || !aa1_jitter || !aa1_velocity ||
           !nvidia_present_manually_attested && !nvidia_proxy_present_observed))
            throw std::runtime_error("RW_RT_INT1_DLAA_SDK_OR_PRESENT_UNAVAILABLE");
        // RR Quality is the existing artist-facing Performance/Balanced/Quality
        // tier, transported as V7 Balanced/High/Ultra in Interactive RT.
        uint32_t rr1d_w=0u,rr1d_h=0u,rr1d_preset=~0u;
        rw_raster_nvidia::Bridge::RrQuality rr1d_quality=
            rw_raster_nvidia::Bridge::RrQuality::Quality;
        if(rr1dActive){
            const auto* q=rw_raster_beauty_rt6_v7(beauty);
            if(!q||!prepared_temporal||!prepared_dlaa_camera||
               !prepared_dlaa_camera->sdk_supported_projection()||
               !nvidia_streamline.status().rr_supported||
               !(nvidia_present_manually_attested||nvidia_proxy_present_observed)){
                const char* reason=!q?"QUALITY_PACKET_MISSING":!prepared_temporal?"TEMPORAL_PACKET_MISSING":
                    !prepared_dlaa_camera?"CAMERA_PACKET_MISSING":!prepared_dlaa_camera->sdk_supported_projection()?"PROJECTION_UNSUPPORTED":
                    !nvidia_streamline.status().rr_supported?"SDK_UNSUPPORTED":"PRESENT_UNAVAILABLE";
                rw_gpu_runtime_log::write("raster","[ERROR] RW_RR_CAMERA_GATE; reason=%s frame=%llu\n",reason,
                    (unsigned long long)(frame_sequence+1u));
                if(prepared_dlaa_camera){
                    const auto& p=prepared_dlaa_camera->current_projection;
                    rw_gpu_runtime_log::write("raster","[ERROR] RW_RR_CAMERA_SIGNATURE; p00=%.9g p11=%.9g p22=%.9g p23=%.9g p32=%.9g p33=%.9g near=%.9g far=%.9g\n",
                        double(p[0]),double(p[5]),double(p[10]),double(p[11]),double(p[14]),double(p[15]),
                        double(prepared_dlaa_camera->near_mm),double(prepared_dlaa_camera->far_mm));
                }
                throw std::runtime_error(std::string("RW_RR1D_CAMERA_SDK_PRESENT_UNAVAILABLE:")+reason);
            }
            rr1d_preset=q->quality_preset;
            if(rr1d_preset<2u||rr1d_preset>4u)
                throw std::runtime_error("RW_RR1D_ARTIST_QUALITY_PRESET_REQUIRED");
            rr1d_quality=rr1d_preset==2u?
                rw_raster_nvidia::Bridge::RrQuality::Performance:
                rr1d_preset==3u?rw_raster_nvidia::Bridge::RrQuality::Balanced:
                rw_raster_nvidia::Bridge::RrQuality::Quality;
            if(!nvidia_streamline.rr_optimal_render_extent(rr1d_quality,
                request.width,request.height,rr1d_w,rr1d_h)||
               rr1d_w>=request.width||rr1d_h>=request.height)
                throw std::runtime_error("RW_RR1D_OPTIMAL_RENDER_EXTENT_UNAVAILABLE");
            // SDK owns the temporal RR resources; reset them on quality/size.
            if(rr1d_last_quality!=rr1d_preset||rr1d_last_width!=request.width||
               rr1d_last_height!=request.height){
                if(!nvidia_streamline.release_rr_resources())
                    throw std::runtime_error("RW_RR1D_SDK_HISTORY_RELEASE_FAILED");
                rw_gpu_runtime_log::write("raster","[INFO] RW_GPU_HISTORY_RESET; reason=RR_QUALITY_OR_EXTENT frame=%llu preset=%u input=%ux%u output=%ux%u\n",
                    (unsigned long long)(frame_sequence+1u),rr1d_preset,rr1d_w,rr1d_h,request.width,request.height);
                rr_log_frames=0;
                rr1d_last_quality=rr1d_preset;
                rr1d_last_width=request.width;rr1d_last_height=request.height;
            }
        }
        const bool use_rt_scene=use_dxr_reflections||use_rt1b;
        if(gas&&((use_rt_scene&&!gas_dxr&&!gas_reflection)||(gas_dxr&&(!use_rt1b||use_dxr_reflections))||(gas_reflection&&(!use_dxr_reflections||use_rt1b))))throw std::runtime_error("RW_GAS_RAY_SCOPE");
        if(optical_scene&&(!use_rt1b||use_dxr_reflections))throw std::runtime_error("RW_PBR_SCENE_RAY_ROUTE_REQUIRED");
        if(regional&&use_rt_scene&&!gas_reflection&&(!regional_rt_selected||!use_rt1b||use_dxr_reflections||
            (!(gas_final&&gas_dxr)&&!opticalFinal&&!rw_owned_regional_material::rt_supported(requestedInteractiveCoat?1u:0u,log_view_now,
                rw_raster_beauty_rt6_v9(beauty)?rw_raster_beauty_rt6_v9(beauty)->render_scale_percent:100u))))
            throw std::runtime_error("MG_REGIONAL_RAY_OWNER_UNSUPPORTED");
        if(frames&&(!uv||!rw_authored_raster_frames::admits(use_rt1b,finalReference)))
            throw std::runtime_error("RW_FRAME187_ROUTE_INVALID");
        const bool use_reflected_maps=use_dxr_reflections&&(textures||compiled||gas_reflection);
        RtDerivedStreams transient_streams;
        const bool cache_eligible=geometry_bytes<=rw_raster_mesh_snapshot::kMaxSourceBytes&&
            request.mesh_count<=rw_raster_mesh_snapshot::kMaxMeshes;
        const double smooth_degrees=rw_raster_beauty_rt6_v12(beauty)?
            double(rw_raster_beauty_rt6_v12(beauty)->smooth_angle_degrees):
            rw_raster_autosmooth::kWorkingSmoothDegrees;
        if(!std::isfinite(smooth_degrees)||smooth_degrees<1.0||smooth_degrees>89.0)
            throw std::runtime_error("RW_GEOM_SMOOTH_ANGLE_INVALID");
        const auto reserved=frames?rw_authored_frame_cache::reserve(*frames,*uv,request,geometry_bytes):geometry_bytes;
        const auto frame_uv=uv?rw_authored_uv_cache::prepare(*uv,request,uv_uids,smooth_degrees,reserved,mesh_cache_uv):rw_authored_uv_cache::Cache{};
        const auto frame_shading=frames?rw_authored_frame_cache::prepare(*frames,*uv,request,frame_uv,smooth_degrees,geometry_bytes,mesh_cache_frames):rw_authored_frame_cache::Cache{};
        bool mesh_cache_hit=cache_eligible&&mesh_cache_valid&&frame_uv==mesh_cache_uv&&frame_shading==mesh_cache_frames&&
            mesh_cache_smooth_degrees==smooth_degrees&&
            mesh_cache_sources.size()==request.mesh_count&&
            mesh_cache_derived.size()==request.mesh_count&&
            mesh_cache_gpu.size()==request.mesh_count;
        if(mesh_cache_hit){
            for(uint32_t m=0;m<request.mesh_count;++m){
                const auto& source=request.meshes[m];
                if(!mesh_cache_sources[m].matches(source.positions_xyz,source.vertex_count,
                                                   source.indices,source.index_count)){
                    mesh_cache_hit=false;break;
                }
            }
        }
        if(resident_preview_session&&compiled&&(!mesh_cache_hit||rw_gpu_runtime_log::preview_profile()))rw_gpu_runtime_log::write("preview","[INFO] RW_MP_MESH; hit=%u meshes=%u\n",unsigned(mesh_cache_hit),request.mesh_count);
        std::vector<UploadedMesh> uploaded(request.mesh_count);
        std::vector<rw_raster_autosmooth::Mesh> frame_derived;
        if(mesh_cache_hit){
            // ComPtr copies AddRef immutable UPLOAD buffers; no CPU smoothing,
            // GPU allocation or vertex/index memcpy on a stable viewport frame.
            uploaded=mesh_cache_gpu;
        }else{
            frame_derived.resize(request.mesh_count);
            uint64_t resident_bytes=geometry_bytes;
            for(uint32_t m=0;m<request.mesh_count;++m){
                const auto& mesh=request.meshes[m];
                auto& gpu=uploaded[m];
                auto& smooth=frame_derived[m];
                const auto* authored=frame_uv.empty()?nullptr:frame_uv[m].get();
                if(!authored)smooth=rw_raster_autosmooth::build(
                    mesh.positions_xyz,mesh.vertex_count,mesh.indices,mesh.index_count,smooth_degrees);
                const auto& derived=authored?authored->prepared.raster:smooth;
                if(!rw_material_hit_provenance::source_corner_order(mesh,derived))
                    throw std::runtime_error("RW_HIT221_SOURCE_CORNER_ORDER");
                if(authored){const auto& source=authored->source;
                    const double factor=source.units==rw_authored_material_mesh::Units::Normalized?double(source.reference_mm)*.001:1.0;
                    if(!rw_material_hit_provenance::authored_uv_order(derived,source.uv.data(),source.uv.size(),factor))
                        throw std::runtime_error("RW_HIT221_AUTHORED_UV_ORDER");
                }
                if(regional){
                    if(derived.indices.size()!=mesh.index_count)throw std::runtime_error("MG_REGIONAL_RASTER_CORNER_COUNT");
                    for(uint32_t corner=0;corner<mesh.index_count;++corner)
                        if(derived.indices[corner]!=corner)throw std::runtime_error("MG_REGIONAL_RASTER_CORNER_ORDER");
                }
                if(authored)resident_bytes+=rw_authored_uv_cache::cost(mesh.vertex_count,mesh.index_count);
                const auto* shading=frame_shading.empty()?nullptr:frame_shading[m].get();
                if(shading)resident_bytes+=rw_authored_frame_cache::cost(mesh.vertex_count,mesh.index_count);
                const auto raster_vertices=rw_authored_raster_frames::pack(derived,shading);
                const uint64_t vertex_bytes=uint64_t(raster_vertices.size())*sizeof(rw_authored_raster_frames::Vertex);
                const uint64_t index_bytes=uint64_t(derived.indices.size())*sizeof(uint32_t);
                if(vertex_bytes+index_bytes>256ULL*1024*1024 ||
                   vertex_bytes>UINT_MAX||index_bytes>UINT_MAX)
                    throw std::runtime_error("RW_RASTER_AUTOSMOOTH_GPU_BUDGET");
                gpu.vertices=upload(device.Get(),raster_vertices.data(),vertex_bytes);
                gpu.indices=upload(device.Get(),derived.indices.data(),index_bytes);
                gpu.vb.BufferLocation=gpu.vertices->GetGPUVirtualAddress();
                gpu.vb.SizeInBytes=static_cast<UINT>(vertex_bytes);
                gpu.vb.StrideInBytes=sizeof(rw_authored_raster_frames::Vertex);
                gpu.ib.BufferLocation=gpu.indices->GetGPUVirtualAddress();
                gpu.ib.SizeInBytes=static_cast<UINT>(index_bytes);
                gpu.ib.Format=DXGI_FORMAT_R32_UINT;
                gpu.index_count=mesh.index_count;
                gpu.closed_outward=derived.closed_outward;
                // Count the uploaded buffers and retained derived CPU meshes;
                // do not accidentally make a multi-gigabyte persistent cache.
                resident_bytes+=2u*(vertex_bytes+index_bytes);
            }
            if(cache_eligible&&resident_bytes<=rw_raster_mesh_snapshot::kMaxResidentBytes){
                std::vector<rw_raster_mesh_snapshot::Snapshot> snapshots(request.mesh_count);
                for(uint32_t m=0;m<request.mesh_count;++m){
                    const auto& src=request.meshes[m];
                    snapshots[m].capture(src.positions_xyz,src.vertex_count,src.indices,src.index_count);
                }
                mesh_cache_sources=std::move(snapshots);
                mesh_cache_uv=frame_uv;
                mesh_cache_frames=frame_shading;
                mesh_cache_derived=std::move(frame_derived);
                mesh_cache_gpu=uploaded;
                mesh_cache_valid=true;
                mesh_cache_generation=mesh_cache_serial==UINT64_MAX?0:++mesh_cache_serial;
                mesh_cache_smooth_degrees=smooth_degrees;
            }else{
                mesh_cache_valid=false;mesh_cache_generation=0;
                mesh_cache_sources.clear();mesh_cache_uv.clear();mesh_cache_frames.clear();mesh_cache_derived.clear();mesh_cache_gpu.clear();
            }
        }
        const auto& smooth_for_frame=mesh_cache_hit||mesh_cache_valid?
            mesh_cache_derived:frame_derived;
        // S154: do not retain reflection buffers across an unproven mesh
        // generation. Map records have a separate byte-exact key; Repeat or
        // material order changes need not rebuild the geometry corner stream.
        const uint64_t expected_reflection_corners=triangles*3u;
        const bool retain_reflected_maps=use_reflected_maps&&mesh_cache_valid&&
            rw_beauty_reflection_cache::within_budget(expected_reflection_corners,request.instance_count);
        const bool reflected_corner_hit=rw_beauty_reflection_cache::reuse_corners(
            retain_reflected_maps,mesh_cache_hit,reflection_cached_corner.Get()!=nullptr,
            reflection_cached_corner_count,expected_reflection_corners);
        if(!reflected_corner_hit){reflection_cached_corner.Reset();reflection_cached_corner_count=0;}
        const bool primary_map_hit=textures&&material_record_buffer.Get()!=nullptr&&
            material_record_key.matches(textures->maps,request.instance_count,axes);
        const bool reflected_map_hit=use_reflected_maps&&primary_map_hit;
        // Path Tracing still receives its complete CPU stream even if the
        // Beauty post pass can reuse the immutable GPU corner buffer.
        const bool collect_rt_corners=use_rt1b&&(textures||compiled||frames||gas);
        const bool collect_reflected_corners=use_reflected_maps&&!reflected_corner_hit;
        const bool collect_material_corners=collect_rt_corners||collect_reflected_corners;
        const uint64_t corner_stride=(collect_rt_corners?sizeof(rw_authored_ray_corner::CornerV3):0u)+
            (collect_reflected_corners?sizeof(rw_beauty_reflection_maps::CornerV3):0u);
        if(collect_material_corners&&(uv||collect_reflected_corners)&&triangles*3u>rw_authored_uv_cache::kBudget/corner_stride)
            throw std::runtime_error("RW_UV180_GPU_CORNER_BUDGET");
        // Cache only exact already verified derived meshes and authored frames.
        // Independently bound CPU memory; a large scene keeps the original transient path.
        const uint64_t stream_bytes=uint64_t(request.mesh_count)*sizeof(uint32_t)+
            triangles*(9u*sizeof(float)+sizeof(uint32_t)+3u*corner_stride);
        const bool retain_streams=use_rt_scene&&mesh_cache_valid&&stream_bytes<=kRtDerivedCacheBytes;
        const bool stream_hit=retain_streams&&mesh_cache_hit&&rt_stream_cache.valid&&
            mesh_cache_generation&&rt_stream_cache.mesh_generation==mesh_cache_generation&&
            rt_stream_cache.rt_corners==collect_rt_corners&&rt_stream_cache.reflected_corners==collect_reflected_corners;
        if(!stream_hit)rt_stream_cache=RtDerivedStreams{};
        auto& streams=retain_streams?rt_stream_cache:transient_streams;
        auto& reflection_corner_normals_xyz=streams.normals;
        auto& reflection_mesh_offsets=streams.offsets;
        auto& reflection_face_groups=streams.groups;
        auto& reflection_material_corners=streams.corners;
        auto& reflected_frame_corners=streams.reflected;
        if(!stream_hit){
            reflection_mesh_offsets.resize(request.mesh_count,0);
            if(use_rt_scene){reflection_corner_normals_xyz.reserve(static_cast<size_t>(triangles)*9u);reflection_face_groups.reserve(static_cast<size_t>(triangles));}
            if(collect_rt_corners)reflection_material_corners.reserve(static_cast<size_t>(triangles)*3u);
            if(collect_reflected_corners)reflected_frame_corners.reserve(static_cast<size_t>(triangles)*3u);
        }
        // Reuse the same exact corner normals for RayQuery secondary hits;
        // neither a new smoothing pass nor a mutable material cache is needed.
        if(use_rt_scene&&!stream_hit){
            for(uint32_t m=0;m<request.mesh_count;++m){
                const auto* authored=frame_uv.empty()?nullptr:frame_uv[m].get();
                const auto& smooth=authored?authored->prepared.raster:smooth_for_frame[m];
                const auto* shading=frame_shading.empty()?nullptr:frame_shading[m].get();
                const auto& mesh=request.meshes[m];
                if(shading&&shading->data.prepared.frames.size()!=mesh.index_count)
                    throw std::runtime_error("RW_FRAME186_REFLECTION_COUNT");
                if(smooth.face_groups.size()!=mesh.index_count/3u||smooth.material_chart_axes.size()!=mesh.index_count/3u)
                    throw std::runtime_error("RW_RT_AA0C5_GROUP_TOPOLOGY_MISMATCH");
                if(smooth.vertices.size()!=mesh.index_count||smooth.indices.size()!=mesh.index_count)
                    throw std::runtime_error("RW_RT_CORNER_NORMAL_COUNT_MISMATCH");
                if(reflection_corner_normals_xyz.size()/3u>UINT32_MAX)
                    throw std::runtime_error("RW_RT_CORNER_NORMAL_OFFSET_OVERFLOW");
                reflection_mesh_offsets[m]=static_cast<uint32_t>(reflection_corner_normals_xyz.size()/3u);
                reflection_face_groups.insert(reflection_face_groups.end(),
                    smooth.face_groups.begin(),smooth.face_groups.end());
                for(uint32_t corner=0;corner<mesh.index_count;++corner){
                    if(smooth.indices[corner]!=corner)
                        throw std::runtime_error("RW_RT_CORNER_NORMAL_ORDER_MISMATCH");
                    const auto& v=smooth.vertices[corner];
                    const auto* frame=shading?&shading->data.prepared.frames[corner]:nullptr;
                    const auto* normal=frame?frame->normal:v.normal;
                    reflection_corner_normals_xyz.insert(reflection_corner_normals_xyz.end(),
                        {normal[0],normal[1],normal[2]});
                    if(collect_material_corners){
                        const auto* gradient=authored?&authored->prepared.gradients[corner/3u]:nullptr;
                        const auto uv_corner=rw_material_chart::corner_v2(v.uv_metric,smooth.material_chart_axes[corner/3u],v.material_frame,
                            gradient?gradient->u_per_mm:nullptr,gradient?gradient->v_per_mm:nullptr);
                        if(collect_rt_corners)reflection_material_corners.push_back(rw_authored_ray_corner::corner(uv_corner,frame?frame->tangent:nullptr));
                        if(collect_reflected_corners)reflected_frame_corners.push_back(rw_beauty_reflection_maps::corner(uv_corner,frame?frame->tangent:nullptr));
                    }
                }
            }
        }
        if(use_rt_scene&&!rw_material_hit_provenance::stream_layout(request.meshes,request.mesh_count,request.instances,request.instance_count,
                reflection_mesh_offsets.data(),reflection_mesh_offsets.size(),reflection_corner_normals_xyz.size(),reflection_face_groups.size(),
                reflection_material_corners.size(),reflected_frame_corners.size(),collect_rt_corners,collect_reflected_corners))
            throw std::runtime_error("RW_HIT221_STREAM_LAYOUT");
        if(retain_streams&&!stream_hit&&mesh_cache_generation&&rt_stream_serial!=UINT64_MAX){
            streams.mesh_generation=mesh_cache_generation;streams.generation=++rt_stream_serial;streams.rt_corners=collect_rt_corners;
            streams.reflected_corners=collect_reflected_corners;streams.valid=true;
        }
        if(use_rt_scene&&((retain_streams&&!stream_hit)||rw_gpu_runtime_log::sample_frame(frame_sequence+1u)))
            rw_gpu_runtime_log::write("raster","[INFO] RW_PERF_RT_STREAMS; hit=%u retained=%u bytes=%llu generation=%llu\n",unsigned(stream_hit),unsigned(retain_streams),(unsigned long long)stream_bytes,(unsigned long long)streams.generation);
        // Shadow map covers all authored instances, including off-camera
        // casters. This is not a screen-space contact-shadow approximation.
        const auto& mode_fx=effect_modes[request.mode];
        bool cast_shadows=material_mode&&mode_fx.shadows&&mode_fx.shadow_strength>0.0f&&
            beauty->lighting_mode!=0&&beauty->key>0.0f&&request.instance_count>0;
        rw_raster_shadow::Camera shadow_camera{};
        if(cast_shadows){
            rw_raster_shadow::Vec3 lo{1.e300,1.e300,1.e300},hi{-1.e300,-1.e300,-1.e300};
            for(uint32_t i=0;i<request.instance_count;++i){
                const auto& inst=request.instances[i];const auto& mesh=request.meshes[inst.mesh_index];
                for(uint32_t v=0;v<mesh.vertex_count;++v){
                    float p[4]{};
                    rw_raster_math::clip(inst.model_column_major,mesh.positions_xyz+3*size_t(v),p);
                    if(!std::isfinite(p[0])||!std::isfinite(p[1])||!std::isfinite(p[2]))
                        throw std::runtime_error("RW_RASTER_SHADOW_BOUNDS_NONFINITE");
                    lo.x=std::min(lo.x,double(p[0]));lo.y=std::min(lo.y,double(p[1]));lo.z=std::min(lo.z,double(p[2]));
                    hi.x=std::max(hi.x,double(p[0]));hi.y=std::max(hi.y,double(p[1]));hi.z=std::max(hi.z,double(p[2]));
                }
            }
            if(!rw_raster_shadow::build(request.view_projection_column_major,lo,hi,shadow_camera))
                throw std::runtime_error("RW_RASTER_SHADOW_CAMERA_INVALID");
            ensure_shadow_map();
        }
        struct ShadowUniform {float vp[16];float settings[4];};
        ShadowUniform shadow_uniform{};
        if(cast_shadows){
            rw_raster_math::column_to_row(shadow_camera.vp.data(),shadow_uniform.vp);
            shadow_uniform.settings[0]=1.0f;
            shadow_uniform.settings[1]=mode_fx.shadow_strength;
            shadow_uniform.settings[2]=float(kShadowMapSize);
        }
        // b1 is a small, per-frame GPU CBV. Kept alive until the submit fence.
        auto shadow_cb=material_mode?upload(device.Get(),&shadow_uniform,sizeof(shadow_uniform)):
            ComPtr<ID3D12Resource>{};
        if(material_mode)configure_beauty_resources(needs_ibl,cast_shadows);
        if(gas){
            // Existing queue and texture residency, fresh table; no copy from
            // a shader-visible heap. All indexed owners use the same disabled
            // compatibility record: canonical bank is the only authority.
            auto frame=std::make_unique<GasFrame>();
            frame->binding=acquire_gas_binding(*gas);
            if(gas_dxr){
                const auto rt_table=rw_gas_execution::layout::dxr();
                D3D12_DESCRIPTOR_HEAP_DESC stage{};stage.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;stage.NumDescriptors=rt_table.count;
                check(device->CreateDescriptorHeap(&stage,IID_PPV_ARGS(frame->dxr_staging.GetAddressOf())),"RW_GAS_DXR_CPU_HEAP");
                frame->binding->write_tables(frame->dxr_staging.Get(),rt_table,gas->rows,gas->spans,gas->geometry,gas->pin,request,gas->instance_uids,gas->mesh_uids);
            }
            if(gas_reflection){
                const auto table=rw_gas_execution::layout::reflection();
                D3D12_DESCRIPTOR_HEAP_DESC stage{};stage.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;stage.NumDescriptors=table.count;
                check(device->CreateDescriptorHeap(&stage,IID_PPV_ARGS(frame->reflection_staging.GetAddressOf())),"RW_GAS_REFLECTION_CPU_HEAP");
                frame->binding->write_tables(frame->reflection_staging.Get(),table,gas->rows,gas->spans,gas->geometry,gas->pin,request,gas->instance_uids,gas->mesh_uids);
                std::vector<rw_rt_regional_surfaces::Surface> surfaces(request.instance_count);
                for(uint32_t i=0;i<request.instance_count;++i)surfaces[i].normalStart=reflection_mesh_offsets[request.instances[i].mesh_index];
                rw_rt_regional_surfaces::append(surfaces,gas_regional,request,nullptr,gas->source->attribute_count());
                frame->reflection_surfaces=upload(device.Get(),surfaces.data(),surfaces.size()*sizeof(surfaces[0]));
                D3D12_SHADER_RESOURCE_VIEW_DESC view{};view.Format=DXGI_FORMAT_UNKNOWN;view.ViewDimension=D3D12_SRV_DIMENSION_BUFFER;
                view.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;view.Buffer.NumElements=static_cast<UINT>(surfaces.size());view.Buffer.StructureByteStride=sizeof(surfaces[0]);
                auto slot=frame->reflection_staging->GetCPUDescriptorHandleForHeapStart();slot.ptr+=135u*device->GetDescriptorHandleIncrementSize(stage.Type);
                device->CreateShaderResourceView(frame->reflection_surfaces.Get(),&view,slot);
            }
            const auto table=rw_gas_execution::layout::checked_raster(1u);
            D3D12_DESCRIPTOR_HEAP_DESC hd{};hd.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;hd.NumDescriptors=table.count;
            ComPtr<ID3D12DescriptorHeap> cpu_heap;
            check(device->CreateDescriptorHeap(&hd,IID_PPV_ARGS(cpu_heap.GetAddressOf())),"RW_GAS_RASTER_CPU_HEAP");
            const auto step=device->GetDescriptorHandleIncrementSize(hd.Type);
            auto dst=cpu_heap->GetCPUDescriptorHandleForHeapStart();
            device->CopyDescriptorsSimple(2u,dst,beauty_common_cpu_heap->GetCPUDescriptorHandleForHeapStart(),hd.Type);dst.ptr+=2u*step;
            D3D12_SHADER_RESOURCE_VIEW_DESC null_view{};null_view.Format=DXGI_FORMAT_R32G32B32A32_FLOAT;
            null_view.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;null_view.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;null_view.Texture2D.MipLevels=1u;
            for(uint32_t slot=0;slot<rw_raster_material_records::texture_slots;++slot){device->CreateShaderResourceView(nullptr,&null_view,dst);dst.ptr+=step;}
            const auto disabled=rw_material_repeat_axes::gpu_disabled();
            frame->disabled_maps=upload(device.Get(),&disabled,sizeof(disabled));
            D3D12_SHADER_RESOURCE_VIEW_DESC record{};record.Format=DXGI_FORMAT_UNKNOWN;record.ViewDimension=D3D12_SRV_DIMENSION_BUFFER;
            record.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;record.Buffer.NumElements=1u;record.Buffer.StructureByteStride=sizeof(disabled);
            device->CreateShaderResourceView(frame->disabled_maps.Get(),&record,dst);
            frame->descriptors=frame->binding->publish(cpu_heap.Get(),table,gas->rows,gas->spans,gas->geometry,gas->pin,request,gas->instance_uids,gas->mesh_uids);
            // D3D12 CBV addresses require 256-byte alignment. One immutable
            // row per actual MAS draw, not per owner or per generated mesh.
            std::vector<std::array<uint32_t,64>> constants(gas->spans.size());
            for(uint32_t i=0;i<regional->instance_count;++i){const auto& row=gas->rows[i];
                for(uint32_t j=0;j<row.span_count;++j){const auto range=rw_regional_material_plan::indexed_draw(row,gas->spans.data(),gas->spans.size(),j);
                    auto& c=constants[row.first_span+j];c[0]=i;c[1]=row.mesh_index;c[2]=range.first_index/3u;c[3]=range.index_count/3u;}}
            frame->draw_cb=upload(device.Get(),constants.data(),constants.size()*sizeof(constants[0]));
            frame->shadow_cb=shadow_cb;frame->ibl=beauty_bound_ibl;frame->shadow=beauty_bound_shadow;frame->meshes=uploaded;
            gas_frame=std::move(frame);
        }else if(compiled&&resident_token){prepare_compiled_material(*compiled,resident_token,final_resident_scope);}
        else if(compiled){prepare_compiled_material(*compiled);}
        else if(typed){prepare_typed_preview(*typed);}
        else if(textures){if(!beauty_mode)throw std::runtime_error("RW_MAT142_BEAUTY_OR_PROGRESSIVE_ONLY");prepare_base_color(request,textures,fullCoatSnapshot,axes);}
        else if(!base_color_images.empty()||base_color_heap||material_record_buffer){
            check(discard_abandoned_recording(),"RW_MAT139_DiscardBeforeRelease");
            compiled_image_keys.clear();compiled_instance_count=0;
            base_color_ready=false;base_color_image_key.reset();base_color_images.clear();base_color_uploads.clear();base_color_heap.Reset();
            material_record_buffer.Reset();material_record_key.reset();dynamic_material_buffer.Reset();dynamic_material_words.clear();primary_property_index_buffer.Reset();primary_property_index_bytes.clear();
        }
        resize(request.width,request.height,sr_enabled?sr_w:request.width,
               sr_enabled?sr_h:request.height);
        // Full-resolution NVIDIA output and full-resolution SDR post target
        // survive temporary internal extent changes below.
        if(sr_enabled){
            ensure_nvidia_dlaa_output();
            bind_beauty_depth(sr_depth.Get());
            width=sr_w;height=sr_h;
        }
        const bool use_msaa=(effect_modes[request.mode].flags&1u)!=0u;
        if(use_msaa)ensure_msaa(request.width,request.height);
        if(beauty_mode)ensure_beauty_hdr(use_msaa);
        if(gas&&beauty_mode)ensure_gas_reflection_guides();
        aa1_jitter_applied=false;aa1_jitter_px={0.f,0.f};
        std::array<float,2> rt_dlaa_raster_displacement_px{};
        // Preserve V1 camera as authority for CAD/picking, RTAS and technical modes.
        // Experimental primary Beauty 1x or MSAA4 raster VP can jitter.
        std::array<float,16> beauty_vp{};
        std::copy(request.view_projection_column_major,
                  request.view_projection_column_major+16,beauty_vp.begin());
        if(!regional&&aa1_jitter && (
            (mode_fx.flags&(RW_RASTER_EFFECT_NVIDIA_DLAA|RW_RASTER_EFFECT_NVIDIA_DLSS_SR))!=0u ||
            nvidia_dlaa_qa_telemetry || rtDlaaTest || aa1_color_reconstruction || aa1_reprojection || aa1_history)){
            const auto decision=rw_raster_temporal_jitter::plan(
                beauty_vp,width,height,
                prepared_temporal.has_value(),
                prepared_temporal?prepared_temporal->sequence:0u,
                prepared_temporal && (prepared_temporal->flags&RW_RASTER_TEMPORAL_FLAG_RESET),
                beauty_mode,use_msaa,
                (rtDlaaTest || (mode_fx.flags&(RW_RASTER_EFFECT_NVIDIA_DLAA|RW_RASTER_EFFECT_NVIDIA_DLSS_SR))!=0u)?false:
                    (mode_fx.flags&~1u)!=0u,
                (rtDlaaTest || (mode_fx.flags&(RW_RASTER_EFFECT_NVIDIA_DLAA|RW_RASTER_EFFECT_NVIDIA_DLSS_SR))!=0u)?false:mode_fx.reflections,
                (rtDlaaTest || (mode_fx.flags&(RW_RASTER_EFFECT_NVIDIA_DLAA|RW_RASTER_EFFECT_NVIDIA_DLSS_SR))!=0u)?false:mode_fx.shadows,
                hdri_diag_variant!=0u,msaa4_supported&&aa1_velocity);
            if(decision.active){
                // TEST only: accepted RT temporal AA restricted jitter to stable
                // camera/geometry. Apply the same experiment to BOTH RT RGB
                // and depth/velocity by changing the one host jitter source.
                // A zero jitter is intentional while moving, not absent input.
                const bool testAllowsJitter=!rtDlaaStableTest ||
                    rw_raster_rt_dlaa_stability::allow_subpixel_jitter(
                        prepared_dlaa_camera?&*prepared_dlaa_camera:nullptr,
                        prepared_velocity?&*prepared_velocity:nullptr);
                aa1_jitter_applied=true;
                aa1_jitter_px=testAllowsJitter?decision.jitter_px:std::array<float,2>{0.f,0.f};
                if(rtDlaaTest){
                    // RT ray sampling is p+sample; raster depth must cover that
                    // SAME point. Normal Raster AA retains its old convention.
                    const auto aligned=rw_raster_rt_dlaa_input::aligned(
                        aa1_jitter_px[0],aa1_jitter_px[1],width,height);
                    if(!rw_raster_rt_dlaa_input::valid(aligned))
                        throw std::runtime_error("RW_DLAA_INPUT_JITTER_CONTRACT_INVALID");
                    rt_dlaa_raster_displacement_px=aligned.raster_projection_px;
                    beauty_vp=rw_raster_temporal::jitter_projection(
                        beauty_vp,aligned.raster_ndc);
                }else beauty_vp=testAllowsJitter?decision.jittered_vp:beauty_vp;
                if(aa1_trace)std::fprintf(stderr,
                    "[INFO] RW08_RC61_AA1CB_JITTER_ACTIVE; frame=%llu; hostSequence=%llu; jitterPx=(%.6f,%.6f); depthCoverage=%s; velocityUnjittered=1\n",
                    static_cast<unsigned long long>(frame_sequence+1u),
                    static_cast<unsigned long long>(prepared_temporal->sequence),
                    aa1_jitter_px[0],aa1_jitter_px[1],use_msaa?"MSAA4":"1x");
            }else if(aa1_trace){
                std::fprintf(stderr,"[INFO] RW08_RC61_AA1CB_JITTER_SKIPPED; reason=%s\n",
                    rw_raster_temporal_jitter::reason_name(decision.reason));
            }
        }
        frame_ready=false;
        overlay_base_valid=false; // a fresh Beauty or technical frame changes the base
        overlay_strokes.clear();overlay_revision=0;
        std::copy(request.view_projection_column_major,
                  request.view_projection_column_major+16,last_camera.begin());
        if(beauty_mode)ensure_beauty_gpu_profile();
        begin();
        const bool profile_beauty=beauty_mode&&beauty_timestamp_frequency!=0;
        if(profile_beauty)
            list->EndQuery(beauty_timestamp_query.Get(),D3D12_QUERY_TYPE_TIMESTAMP,0u);
        // RC51: record RTAS into the SAME command list as the raster beauty draw.
        // The staged BLAS/TLAS/uploads remain alive until the one common fence.
        auto& reflection_stage=rt_pending_stage;
        ComPtr<ID3D12Resource> reflection_material_buffer;
        ComPtr<ID3D12Resource> reflection_normal_buffer,reflection_offset_buffer;
        uint32_t normal_count=0;
        ComPtr<ID3D12Resource> reflected_map_buffer,reflected_corner_buffer;
        ReflectionMapBindings reflected_maps{};
        if(use_rt_scene){
            // Runtime preview transforms can change independently of the
            // authoritative scene revision (e.g. Direct manipulation). The
            // RTAS generation is a private GPU epoch, never Document authority.
            RwRasterDrawRequestV1 rt_request=request;
            const uint64_t rt_epoch=unified_rt.current().source_revision;
            if(rt_epoch==std::numeric_limits<uint64_t>::max())
                throw std::runtime_error("RW_RT_PREVIEW_EPOCH_EXHAUSTED");
            rt_request.scene_revision=(std::max)(request.scene_revision,rt_epoch+1);
            reflection_stage.emplace(unified_rt.record(list.Get(),rt_request,mesh_cache_valid?mesh_cache_generation:0));
            unified_rt.validate_hit_bindings(reflection_stage->scene,rt_request);
            // Three float4 records: PBR + map gate + signed emission.
            std::vector<float> colors(size_t(request.instance_count)*12);
            for(uint32_t i=0;i<request.instance_count;++i){
                const auto& mat=beauty->materials[i];
                for(uint32_t c=0;c<3;++c)colors[size_t(i)*12+c]=mat.base_color_linear[c];
                colors[size_t(i)*12+3]=mat.metallic;
                colors[size_t(i)*12+4]=mat.roughness;
                colors[size_t(i)*12+5]=mat.clearcoat;
                colors[size_t(i)*12+6]=!regional&&use_reflected_maps&&(compiled?(rw_property_index::has_owner(compiled->indexed,size_t(compiled->indexed_size),i)||rw_compiled_material::has_maps(*compiled,i)):rw_beauty_reflection_maps::has_maps(textures->maps[i]))?1.f:0.f;
                if(rasterEmission){const auto e=emission_record(i);std::memcpy(colors.data()+size_t(i)*12+8,&e,sizeof(e));}
            }
            reflection_material_buffer=upload(device.Get(),colors.data(),
                uint64_t(colors.size())*sizeof(float));
            // One float3 normal for EACH triangle corner: interpolate with the
            // RayQuery barycentrics at the hit point. Identical to the primary
            // Beauty autosmooth result (session-selectable 1..89-degree crease, 25 default).
            std::vector<uint32_t> instance_offsets(request.instance_count,0);
            for(uint32_t i=0;i<request.instance_count;++i)
                instance_offsets[i]=reflection_mesh_offsets[request.instances[i].mesh_index];
            normal_count=static_cast<uint32_t>(reflection_corner_normals_xyz.size()/3u);
            if(normal_count){
                reflection_normal_buffer=upload(device.Get(),reflection_corner_normals_xyz.data(),
                    uint64_t(reflection_corner_normals_xyz.size())*sizeof(float));
                reflection_offset_buffer=upload(device.Get(),instance_offsets.data(),
                    uint64_t(instance_offsets.size())*sizeof(uint32_t));
            }
            if(use_reflected_maps){
                if(!normal_count||uint64_t(normal_count)!=expected_reflection_corners||
                   (!reflected_corner_hit&&reflected_frame_corners.size()!=normal_count))
                    throw std::runtime_error("RW_MAT153_REFLECTION_CORNER_MISMATCH");
                // t11 spans the same allocation as the per-instance t7 views.
                if(!gas_reflection&&!material_record_buffer)throw std::runtime_error("RW_MAT158_MATERIAL_RECORD_MISSING");
                reflected_map_buffer=gas_reflection?gas_frame->disabled_maps:material_record_buffer;
                if(reflected_corner_hit)reflected_corner_buffer=reflection_cached_corner;
                else{
                    reflected_corner_buffer=upload(device.Get(),reflected_frame_corners.data(),uint64_t(normal_count)*sizeof(rw_beauty_reflection_maps::CornerV3));
                    if(retain_reflected_maps){
                        reflection_cached_corner=reflected_corner_buffer;
                        reflection_cached_corner_count=normal_count;
                    }
                }
                reflected_maps={reflected_map_buffer.Get(),reflected_corner_buffer.Get(),false,compiled?compiled->execution:nullptr,compiled&&compiled->indexed_size?primary_property_index_buffer.Get():nullptr,gas_reflection?gas_frame->reflection_staging.Get():nullptr};
                if(gas_reflection){gas_frame->reflection_normals=reflection_normal_buffer;gas_frame->reflection_offsets=reflection_offset_buffer;gas_frame->reflection_corners=reflected_corner_buffer;gas_frame->reflection_materials=reflection_material_buffer;}
            }
        }
        if(cast_shadows)render_shadow_depth(request,uploaded,shadow_camera);
        const D3D12_VIEWPORT viewport{0,0,float(width),float(height),0,1};
        const D3D12_RECT scissor{0,0,LONG(width),LONG(height)};
        list->RSSetViewports(1,&viewport);
        list->RSSetScissorRects(1,&scissor);
        auto rtv=rtv_heap->GetCPUDescriptorHandleForHeapStart();
        auto dsv=active_dsv();
        const float clear[]={0.085f,0.105f,0.13f,1.0f};
        list->ClearRenderTargetView(rtv,clear,0,nullptr);
        list->ClearDepthStencilView(dsv,D3D12_CLEAR_FLAG_DEPTH,1.0f,0,0,nullptr);
        if(use_msaa){
            rtv.ptr+=2*device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV);
            dsv.ptr+=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_DSV);
            list->ClearRenderTargetView(rtv,clear,0,nullptr);
            list->ClearDepthStencilView(dsv,D3D12_CLEAR_FLAG_DEPTH,1.0f,0,0,nullptr);
        }
        if(beauty_mode){
            const UINT stride=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV);
            auto color_hdr=rtv_heap->GetCPUDescriptorHandleForHeapStart();
            color_hdr.ptr+=(use_msaa?5u:3u)*stride;
            auto normal_hdr=rtv_heap->GetCPUDescriptorHandleForHeapStart();
            normal_hdr.ptr+=(use_msaa?6u:4u)*stride;
            // DLAA must see the viewport background IN HDR before SDK evaluation.
            // Otherwise the post depth test restores a binary 1x silhouette,
            // undoing NVIDIA's temporal reconstruction at object/background edges.
            // MSAA4 and other Beauty paths keep zero/mask clear and are unchanged.
            const bool dlaa_hdr_input = !use_msaa && nvidia_dlaa_execute &&
                ((mode_fx.flags & (RW_RASTER_EFFECT_NVIDIA_DLAA|RW_RASTER_EFFECT_NVIDIA_DLSS_SR))!=0u ||
                 nvidia_dlaa_qa_telemetry);
            list->ClearRenderTargetView(color_hdr,
                rw_raster_nvidia_background::clear_hdr(dlaa_hdr_input),0,nullptr);
            list->ClearRenderTargetView(normal_hdr,
                rw_raster_nvidia_background::kZeroHdr,0,nullptr);
            // The HDR and normal targets are contiguous in the RTV heap.
            if(gas){
                auto lobe_frames=rtv_heap->GetCPUDescriptorHandleForHeapStart();lobe_frames.ptr+=10u*stride;
                auto weights=rtv_heap->GetCPUDescriptorHandleForHeapStart();weights.ptr+=11u*stride;
                list->ClearRenderTargetView(lobe_frames,rw_raster_nvidia_background::kZeroHdr,0,nullptr);
                list->ClearRenderTargetView(weights,rw_raster_nvidia_background::kZeroHdr,0,nullptr);
                const D3D12_CPU_DESCRIPTOR_HANDLE targets[]={color_hdr,normal_hdr,lobe_frames,weights};
                list->OMSetRenderTargets(4,targets,FALSE,&dsv);
            }else list->OMSetRenderTargets(2,&color_hdr,TRUE,&dsv);
        }else list->OMSetRenderTargets(1,&rtv,FALSE,&dsv);
        list->IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        float vp_row[16]{};
        rw_raster_math::column_to_row(beauty_vp.data(),vp_row);
        const bool solid_wire=request.mode==RW_RASTER_MODE_SOLID_TRIANGLE_WIRE;
        const bool feature=request.mode==RW_RASTER_MODE_SOLID_CREASE_EDGES;
        const bool hidden=request.mode==RW_RASTER_MODE_HIDDEN_LINE;
        const bool xray=request.mode==RW_RASTER_MODE_XRAY;
        const bool ghost=request.mode==RW_RASTER_MODE_GHOST;
        const bool clay=request.mode==RW_RASTER_MODE_CLAY;
        uint32_t submitted_triangles=0;
        uint32_t regional_draw_calls=0;
        const auto draw_pass=[&](ID3D12PipelineState* pipeline,bool material_pass=false){
            const bool contextual=gas&&material_pass;
            list->SetGraphicsRootSignature(material_pass?(contextual?gas_raster_root.Get():beauty_root.Get()):root.Get());
            ID3D12PipelineState* active_pipeline=pipeline;
            list->SetPipelineState(active_pipeline);
            if(material_pass){
                ID3D12DescriptorHeap* heaps[]={contextual?gas_frame->descriptors.Get():((textures||typed||compiled)?base_color_heap.Get():beauty_resource_heap.Get())};
                list->SetDescriptorHeaps(1,heaps);
                list->SetGraphicsRootDescriptorTable(1,heaps[0]->GetGPUDescriptorHandleForHeapStart());
                list->SetGraphicsRootConstantBufferView(2,shadow_cb->GetGPUVirtualAddress());
                auto dynamic=heaps[0]->GetGPUDescriptorHandleForHeapStart();
                dynamic.ptr+=uint64_t(heaps[0]->GetDesc().NumDescriptors-rw_gas_execution::layout::raster_dynamic_count(contextual))*device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
                list->SetGraphicsRootDescriptorTable(3,dynamic);
            }
            // Transparent instances: far-to-near, stable ties by authored
            // order. A conservative approximation; intersecting surfaces
            // need order-independent transparency in a future quality stage.
            std::vector<uint32_t> instance_order(request.instance_count);
            for(uint32_t i=0;i<request.instance_count;++i)instance_order[i]=i;
            if(xray||ghost){
                const auto projected_depth=[&](uint32_t i){
                    const auto& m=request.instances[i].model_column_major;
                    const auto& p=request.view_projection_column_major;
                    const float x=m[12],y=m[13],z=m[14];
                    const float clip_z=p[2]*x+p[6]*y+p[10]*z+p[14];
                    const float clip_w=p[3]*x+p[7]*y+p[11]*z+p[15];
                    return std::abs(clip_w)>1.0e-6f?clip_z/clip_w:1.0f;
                };
                std::stable_sort(instance_order.begin(),instance_order.end(),
                    [&](uint32_t a,uint32_t b){return projected_depth(a)>projected_depth(b);});
            }
            for(const auto i:instance_order){
                const auto& instance=request.instances[i];
                const auto& mesh=uploaded[instance.mesh_index];
                ID3D12PipelineState* per_instance_pipeline=pipeline;
                if(material_pass && beauty_mode && hdri_diag_variant==0u){
                    // Geometry-derived decision is local to this draw. The
                    // original double-sided shader is kept for open/unknown
                    // meshes and for all explicit HDRI diagnostic modes.
                    switch(rw_raster_facing::select(mesh.closed_outward,instance.model_column_major)){
                    case rw_raster_facing::Cull::Front:
                        per_instance_pipeline=contextual?gas_raster_pso[1].Get():(use_msaa?msaa_closed_front_hdr_pso:closed_front_hdr_pso).Get();break;
                    case rw_raster_facing::Cull::Back:
                        per_instance_pipeline=contextual?gas_raster_pso[2].Get():(use_msaa?msaa_closed_back_hdr_pso:closed_back_hdr_pso).Get();break;
                    case rw_raster_facing::Cull::None:break;
                    }
                }
                if(per_instance_pipeline!=active_pipeline){
                    list->SetPipelineState(per_instance_pipeline);
                    active_pipeline=per_instance_pipeline;
                }
                const bool regional_pass=regional&&material_pass;
                const uint32_t span_count=regional_pass?regional->instances[i].span_count:1u;
                for(uint32_t span=0;span<span_count;++span){
                const auto draw_range=regional_pass?rw_regional_material_plan::indexed_draw(regional->instances[i],regional->spans,regional->span_count,span):
                    rw_regional_material_plan::IndexedDraw{0u,mesh.index_count,i};
                float constants[64]{};
                rw_raster_math::column_to_row(instance.model_column_major,constants);
                std::memcpy(constants+16,vp_row,sizeof(vp_row));
                std::memcpy(constants+32,instance.base_rgba,sizeof(instance.base_rgba));
                if(material_pass){
                    // PBR constants, descriptor table and dynamic programs must
                    // all select the exact SAME material owner, not instance i.
                    const uint32_t material_owner=draw_range.owner_index;
                    const auto& mat=regional_pass?regional->owners[material_owner]:beauty->materials[i];
                    constants[32]=mat.base_color_linear[0];
                    constants[33]=mat.base_color_linear[1];
                    constants[34]=mat.base_color_linear[2];
                    constants[35]=mat.opacity;
                    constants[36]=mat.metallic;constants[37]=mat.roughness;
                    constants[38]=mat.clearcoat;constants[39]=beauty->exposure;
                    constants[40]=beauty->ambient;constants[41]=beauty->environment;
                    constants[42]=beauty->key;constants[43]=beauty->fill;
                    constants[44]=beauty->rim;constants[45]=float(beauty->lighting_mode);
                    if(regional_v2){const auto e=rw_final_material::raster_emission(mat.reserved,&regional_v2->emission_colors[material_owner]);std::memcpy(constants+rw_raster_material_records::emission_dword,&e,sizeof(e));}
                    else if(rasterEmission){const auto e=emission_record(i);std::memcpy(constants+rw_raster_material_records::emission_dword,&e,sizeof(e));}
                    // No added DWORD: reuse the unused beautyRim.z slot.
                    constants[kEnvironmentRotationConstantIndex]=environment_rotation_deg*0.01745329251994329577f;
                    // Reserved b0 DWORD 47: transient per-material SSR mask threshold.
                    // Only Beauty uses it; no API or root signature growth.
                    constants[47]=(request.mode==RW_RASTER_MODE_BEAUTY&&
                        effect_modes[request.mode].reflections)?
                        effect_modes[request.mode].reflection_roughness:0.f;
                    std::copy(beauty->camera_position_xyz,beauty->camera_position_xyz+3,constants+48);
                    // Studio directions still derive from VP, not root constants.
                    // Only a boolean map-set gate remains in b0.
                    if(contextual){
                        constants[rw_raster_material_records::map_enable_dword]=1.f;
                        constants[rw_raster_material_records::dynamic_owner_dword]=float(material_owner+1u);
                        list->SetGraphicsRootConstantBufferView(4,gas_frame->draw_cb->GetGPUVirtualAddress()+256ull*(regional->instances[i].first_span+span));
                    }else if(textures||typed||compiled){
                        constants[rw_raster_material_records::map_enable_dword]=1.f;
                        if(compiled&&(compiled->indexed_size||rw_material_execution::has_owner(compiled->execution,material_owner)))constants[rw_raster_material_records::dynamic_owner_dword]=float(material_owner+1u);
                        auto table=base_color_heap->GetGPUDescriptorHandleForHeapStart();
                        table.ptr+=rw_raster_material_records::descriptor_offset(compiled?compiled_table_layout.owner_to_table[material_owner]:i)*device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
                        list->SetGraphicsRootDescriptorTable(1,table);
                    }
                }
                list->SetGraphicsRoot32BitConstants(0,material_pass?kBeautyRootConstantDwords:36,constants,0);
                list->IASetVertexBuffers(0,1,&mesh.vb);
                list->IASetIndexBuffer(&mesh.ib);
                list->DrawIndexedInstanced(draw_range.index_count,1,draw_range.first_index,0,0);
                submitted_triangles+=draw_range.index_count/3u;
                if(regional_pass)++regional_draw_calls;
                }
            }
        };
        // The solid pass populates depth for the entire scene before the wire pass.
        // Draw ordering by object is forbidden: it would show back edges of the
        // current object before the next object has written its occluder depth.
        if(hidden)draw_pass(technical_depth_pso.Get());
        else if(feature)draw_pass(material_mode?(use_msaa?msaa_beauty_pso.Get():beauty_pso.Get()):
            (use_msaa?msaa_pso[0].Get():pso[0].Get()),material_mode);
        else if(xray||ghost||clay)draw_pass((use_msaa?msaa_working_pso[xray?0:(ghost?1:2)]:
            working_pso[xray?0:(ghost?1:2)]).Get());
        else if(material_mode){
            ID3D12PipelineState* primary_hdr=gas?gas_raster_pso[0].Get():hdri_diag_variant!=0u?
                (use_msaa?hdri_diag_msaa_hdr_pso.Get():hdri_diag_hdr_pso.Get()):
                (use_msaa?msaa_beauty_hdr_pso.Get():beauty_hdr_pso.Get());
            draw_pass(beauty_mode?primary_hdr:
                (use_msaa?msaa_beauty_pso.Get():beauty_pso.Get()),true);
        }
        else draw_pass((use_msaa?msaa_pso[solid_wire?0:request.mode-1]:
            pso[solid_wire?0:request.mode-1]).Get());
        // RC62: exact 4x sample-frequency velocity against primary 4x depth,
        // then nearest-covered-sample resolve to 1x velocity + coverage evidence.
        aa1_velocity_rendered=false;aa1_velocity_msaa_rendered=false;
        if(!regional&&aa1_velocity&&beauty_mode&&prepared_velocity &&
           ((mode_fx.flags&(RW_RASTER_EFFECT_NVIDIA_DLAA|RW_RASTER_EFFECT_NVIDIA_DLSS_SR))!=0u||
             nvidia_dlaa_qa_telemetry||rtDlaaTest||aa1_history||aa1_reprojection||aa1_color_reconstruction))
            record_velocity(request,uploaded,beauty_vp,
                rtDlaaTest?rt_dlaa_raster_displacement_px:aa1_jitter_px,
                use_msaa,rtDlaaTest);
        // Resolve opaque shading BEFORE CAD strokes: semantic overlays and
        // triangle diagnostic strokes retain exact physical-pixel positioning.
        if(use_msaa)resolve_msaa(beauty_mode); // native depth stays 1x for Grid/CAD/picking
        // RC65: opt-in temporal reconstruction must happen in linear HDR,
        // BEFORE the single tone-mapping pass. The RC64 probe still runs
        // independently and writes its own acceptance-mask target.
        if(beauty_mode&&aa1_reprojection)record_reprojection_probe(request);
        nvidia_dlaa_frame_output=false;nvidia_sr_frame_output=false;
        rr1d_frame_output=false;
        nvidia_hdr_composed_this_frame=false;
        // If SR cannot obtain SDK optimal extents / present eligibility,
        // render at native Beauty without pretending that native DLAA is SR.
        if(!rr1dActive&&(!sr_requested||sr_enabled)&&nvidia_dlaa_requested&&beauty_mode&&request.instance_count>0u&&
           ((effect_modes[RW_RASTER_MODE_BEAUTY].flags&
                (RW_RASTER_EFFECT_NVIDIA_DLAA|RW_RASTER_EFFECT_NVIDIA_DLSS_SR))!=0u ||
             nvidia_dlaa_qa_telemetry)){
            const rw_raster_nvidia::DlaaInputs inputs{
                true,nvidia_streamline.status().dlss_supported,beauty_mode,!use_msaa,
                beauty_hdr.Get()!=nullptr,depth.Get()!=nullptr,aa1_velocity_rendered,aa1_jitter_applied,
                prepared_dlaa_camera.has_value() && prepared_temporal.has_value() &&
                    prepared_dlaa_camera->viewport_epoch==prepared_temporal->viewport_epoch &&
                    prepared_dlaa_camera->host_sequence==prepared_temporal->sequence &&
                    prepared_dlaa_camera->reset==
                        ((prepared_temporal->flags&RW_RASTER_TEMPORAL_FLAG_RESET)!=0), // RC72 camera factorization validated.
                nvidia_present_manually_attested||nvidia_proxy_present_observed, // actual DXGI proxy Present OR legacy QA attestation; no debug proof claim.
                aa1_color_reconstruction,
                width,height,sr_enabled?request.width:width,sr_enabled?request.height:height
            };
            // Same temporal/presentation eligibility. DLSS SR deliberately
            // has distinct internal/output extents, unlike native DLAA.
            nvidia_dlaa_gate=rw_raster_nvidia::check_dlaa(
                sr_enabled?rw_raster_nvidia::DlaaInputs{
                    inputs.requested,inputs.sdk_supported,inputs.beauty,inputs.msaa_off,
                    inputs.color,inputs.depth,inputs.velocity,inputs.jitter,
                    inputs.camera_matrices,inputs.present_lifecycle,inputs.temporal_fallback,
                    width,height,width,height}:inputs);
            const rw_raster_nvidia::FramePolicy frame_policy{
                nvidia_dlaa_execute,nvidia_present_manually_attested||nvidia_proxy_present_observed,
                nvidia_dlaa_gate==rw_raster_nvidia::DlaaGate::ReadyForSdkFrame,
                prepared_dlaa_camera && prepared_dlaa_camera->sdk_supported_projection(),
                aa1_velocity_rendered, true,width,height
            };
            const auto decision=rw_raster_nvidia::frame_decision(frame_policy);
            if(nvidia_dlaa_execute&&decision==rw_raster_nvidia::FrameDecision::ReadyForSdkCall){
                ensure_nvidia_dlaa_output();
                // RC80: add AO+SSR/DXR in linear radiance BEFORE the SDK.
                // If no effects are enabled the original HDR is already the
                // correct input, so do not allocate/run an extra fullscreen pass.
                ID3D12Resource* sdk_input_hdr=beauty_hdr.Get();
                if(mode_fx.reflections||(mode_fx.flags&2u)!=0u){
                    ensure_pre_dlaa_hdr();
                    postprocess(request.mode,
                        reflection_stage?reflection_stage->scene.tlas.Get():nullptr,
                        reflection_material_buffer.Get(),request.instance_count,
                        reflection_normal_buffer.Get(),reflection_offset_buffer.Get(),normal_count,
                        beauty,nullptr,true,false,beauty_vp.data(),nullptr,0u,D3D12_RESOURCE_STATE_UNORDERED_ACCESS,&reflected_maps);
                    sdk_input_hdr=beauty_reflected_hdr.Get();
                    nvidia_hdr_composed_this_frame=true;
                }
                // All SDK calls remain on this SAME raster device/list.
                // Input is RENDER_TARGET; no tone mapping or CAD before DLAA.
                if(!nvidia_streamline.evaluate_frame(list.Get(),sdk_input_hdr,depth.Get(),
                    velocity_target.Get(),nvidia_dlaa_output.Get(),*prepared_dlaa_camera,
                    width,height,aa1_jitter_px[0],aa1_jitter_px[1],
                    ++nvidia_render_sequence,sr_enabled,
                    request.width,request.height)){
                    throw std::runtime_error(nvidia_streamline.status().detail);
                }
                nvidia_dlaa_frame_output=true;
                nvidia_sr_frame_output=sr_enabled;
                // With CL state tracking disabled, NVIDIA requires host to
                // restore states before any subsequent draw. Reset RS state;
                // postprocess rebinds root signature, PSO and SRVs.
                const D3D12_VIEWPORT vp{0,0,float(width),float(height),0,1};
                const D3D12_RECT sc{0,0,LONG(width),LONG(height)};
                list->RSSetViewports(1,&vp);list->RSSetScissorRects(1,&sc);
            }else if(nvidia_dlaa_execute){
                // Only report a newly observed blocker. A first orthographic
                // startup frame must NOT consume the later SDK success receipt.
                if(nvidia_dlaa_qa_telemetry || !nvidia_last_frame_decision ||
                   *nvidia_last_frame_decision!=decision){
                    std::fprintf(stderr,"[WARN] RW08_RC75_NV_FRAME_BLOCKED; reason=%s; gpuEvaluated=0; frame=%llu\n",
                        rw_raster_nvidia::frame_decision_name(decision),
                        (unsigned long long)(frame_sequence+1u));
                    if(decision==rw_raster_nvidia::FrameDecision::MissingCamera){
                        if(prepared_dlaa_camera){
                            const auto& p=prepared_dlaa_camera->current_projection;
                            std::fprintf(stderr,"[WARN] RW08_RC75_NV_CAMERA_SIGNATURE; packet=1; "
                                "perspective=%u; ortho=%u; p00=%.9g; p11=%.9g; p22=%.9g; "
                                "p23=%.9g; p32=%.9g; p33=%.9g\n",
                                unsigned(prepared_dlaa_camera->sdk_perspective),
                                unsigned(prepared_dlaa_camera->sdk_orthographic),
                                double(p[0]),double(p[5]),double(p[10]),
                                double(p[11]),double(p[14]),double(p[15]));
                        }else std::fprintf(stderr,"[WARN] RW08_RC75_NV_CAMERA_SIGNATURE; packet=0\n");
                    }
                }
            }
            // A ready frame resets blocked-transition diagnostics; completion
            // is still logged only AFTER the shared GPU fence is satisfied.
            if(nvidia_dlaa_execute)nvidia_last_frame_decision=decision;
            if(!nvidia_dlaa_gate_logged&&inputs.velocity&&inputs.jitter){
                std::fprintf(stderr,"[INFO] RW08_RC71_DLAA_INPUT_GATE; result=%s; sdkEvaluated=0; dlssImagePublished=0\n",
                    rw_raster_nvidia::dlaa_gate_name(nvidia_dlaa_gate));
                nvidia_dlaa_gate_logged=true;
            }
        }
        if(sr_enabled){
            // Never silently present a low-resolution HDR texture as a native
            // image if the SDK was gated out: this would violate the wire ABI.
            if(!nvidia_sr_frame_output){
                width=request.width;height=request.height;
                bind_beauty_depth(native_depth.Get());
                throw std::runtime_error("RC81_SR_GPU_EVALUATION_NOT_CONFIRMED");
            }
            width=request.width;height=request.height;
            bind_beauty_depth(native_depth.Get());
            const D3D12_VIEWPORT native_vp{0,0,float(width),float(height),0,1};
            const D3D12_RECT native_sc{0,0,LONG(width),LONG(height)};
            list->RSSetViewports(1,&native_vp);
            list->RSSetScissorRects(1,&native_sc);
            const auto native_dsv=dsv_heap->GetCPUDescriptorHandleForHeapStart();
            list->ClearDepthStencilView(native_dsv,D3D12_CLEAR_FLAG_DEPTH,1.f,0,0,nullptr);
            const auto native_rtv=rtv_heap->GetCPUDescriptorHandleForHeapStart();
            list->OMSetRenderTargets(1,&native_rtv,FALSE,&native_dsv);
            // CAD Z must use the unjittered editor camera at full pixel extent.
            rw_raster_math::column_to_row(request.view_projection_column_major,vp_row);
            draw_pass(technical_depth_pso.Get());
            // A command recorded on the GPU is NOT yet completed. Receipt
            // and GPU_EVALUATED log are emitted only after submit() fences.
        }
        // RR owns final HDR; never record an earlier draw using the same mutable post SRV table.
        if(!rr1dActive)postprocess(request.mode,
            reflection_stage?reflection_stage->scene.tlas.Get():nullptr,
            reflection_material_buffer.Get(),request.instance_count,
            reflection_normal_buffer.Get(),reflection_offset_buffer.Get(),normal_count,
            beauty_mode?beauty:nullptr,
            nvidia_dlaa_frame_output?nvidia_dlaa_output.Get():
                ((aa1_color_reconstructed&&reconstruction_target)?reconstruction_target.Get():nullptr),
            false,nvidia_dlaa_frame_output,nullptr,nullptr,0u,D3D12_RESOURCE_STATE_UNORDERED_ACCESS,&reflected_maps);
        // RC83 RT1B opt-in GPU-only composition. This runs after the
        // accepted raster post pass, in the SAME list and before native grid,
        // CAD overlay, common fence, frame lease and DirectComposition Present.
        // No editor toggle, second DXR backend/session or readback is involved.
        if(use_rt1b){
            if(!reflection_stage||!reflection_stage->scene.tlas||!studio_ibl_gpu)
                throw std::runtime_error("RC83_RT1B_SHARED_ASSETS_MISSING");
            rr_recording_started=rr1dActive;
            rt1b.record(list.Get(),reflection_stage->scene.tlas.Get(),studio_ibl_gpu.Get(),
                request,*beauty,reflection_corner_normals_xyz,reflection_mesh_offsets,reflection_face_groups,reflection_material_corners,
                color.Get(),environment_content_epoch,environment_rotation_deg,
                (rt2b_experimental||rt3b_experimental||rt3c2_experimental||rt3c2b_experimental||rt3d_experimental)?&studio_ibl_payload:nullptr,
                prepared_temporal?&*prepared_temporal:nullptr,
                rtDlaaTest?beauty_hdr.Get():nullptr,
                rtDlaaTest?&aa1_jitter_px:nullptr,
                rr1dActive,rr1d_w,rr1d_h,
                rr1dActive?prepared_dlaa_camera->near_mm:0.0f,
                rr1dActive?prepared_dlaa_camera->far_mm:0.0f,finalReference,finalAdaptive,textures,&base_color_images,frames!=nullptr,axes,compiled,streams.generation,compiled_rt_binding_generation,compiled?dynamic_material_buffer.Get():nullptr,regional_v2,compiled?&material_record_key.records():nullptr,gas_dxr?gas_frame->binding.get():nullptr,gas_dxr?gas_frame->dxr_staging.Get():nullptr);
            if(rr1dActive){
                const auto rr=rt1b.rr1d_recorded_frame();
                if(!rr.valid||rr.width!=rr1d_w||rr.height!=rr1d_h)
                    throw std::runtime_error("RW_RR1D_GUIDES_NOT_RECORDED");
                ensure_nvidia_dlaa_output(); // native full-res FP16 UAV output
                const rw_raster_nvidia::RrFrameResources f{
                    rr.noisy_hdr,nvidia_dlaa_output.Get(),rr.guides[0],rr.guides[1],
                    rr.guides[2],rr.guides[3],rr.guides[4],rr.guides[5],
                    rr.width,rr.height,request.width,request.height};
                auto sdkCamera=*prepared_dlaa_camera;
                // Entry, quality and resize can invalidate SDK history independent of host camera reset.
                const bool camera_reset=sdkCamera.reset;
                const bool sdk_history_missing=!nvidia_streamline.status().rr_evaluated;
                rr_frame_material_key=rr.material_key;
                const bool material_reset=rr_frame_material_key!=rr_fenced_material_key;
                sdkCamera.reset=sdkCamera.reset||!nvidia_streamline.status().rr_evaluated||material_reset;
                if(material_reset)rw_gpu_runtime_log::write("raster","[INFO] RW_GPU_HISTORY_RESET; reason=RR_MATERIAL_MAPS frame=%llu\n",(unsigned long long)(frame_sequence+1u));
                ++rr_log_frames;
                ++nvidia_render_sequence;
                rr_log_frame=sdkCamera.reset||rw_gpu_runtime_log::sample_frame(rr_log_frames)||rw_gpu_runtime_log::sample_frame(frame_sequence+1u);
                // Normal runtime log, no diagnostic launch or alternate frame path.
                if(rr_log_frame){
                    const auto sdkJitter=rw_raster_nvidia::rr_sdk_jitter(rr.sample_jitter[0],rr.sample_jitter[1]);
                    rw_gpu_runtime_log::write("raster",
                        "[INFO] RW_RR_TEMPORAL_INPUT; frame=%llu reset=%u jitter=(%.6f,%.6f) input=%ux%u output=%ux%u motionInstances=%u/%u moving=%u cameraReset=%u sdkHistoryMissing=%u preset=%u sdkFrame=%u quality=%s sdkJitterOffset=(%.6f,%.6f)\n",
                        (unsigned long long)(frame_sequence+1u),unsigned(sdkCamera.reset),
                        rr.sample_jitter[0],rr.sample_jitter[1],rr.width,rr.height,
                        request.width,request.height,rt1b.s20f1_object_motion_valid_count(),
                        request.instance_count,rt1b.s20f1_object_motion_moving_count(),unsigned(camera_reset),unsigned(sdk_history_missing),rr1d_preset,nvidia_render_sequence,
                        rr1d_preset==2u?"PERFORMANCE":rr1d_preset==3u?"BALANCED":"QUALITY",sdkJitter.x,sdkJitter.y);
                }
                const bool validitySelected=rw_rt_modes::rr_debug_view(rtDiagnostic->diagnostic_view)==10u;
                if(validitySelected&&(!rr_validity_view_active||nvidia_render_sequence%120u==0u))
                    record_rr_validity_stats(rr.validity);
                rr_validity_view_active=validitySelected;
                if(rr_capture.active()){
                    const auto uav=D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
                    const auto srv=D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
                    const std::array<rw_rr_capture::Channel,12> channels{{
                        {"noisyHdr",rr.noisy_hdr,uav,false},
                        {"canonicalMotion",rr.canonical_motion,uav,false},
                        {"rrMotion",rr.guides[4],srv,false},
                        {"linearDepth",rr.guides[3],srv,false},
                        {"normalRoughness",rr.guides[2],srv,false},
                        {"diffuseAlbedo",rr.guides[0],srv,false},
                        {"specularAlbedo",rr.guides[1],srv,false},
                        {"primaryId",rr.primary_id,uav,false},
                        {"specularHitT",rr.guides[5],srv,false},
                        {"validity",rr.validity,srv,false},
                        {"rrHdr",nvidia_dlaa_output.Get(),uav,true},
                        {"displaySdr",color.Get(),D3D12_RESOURCE_STATE_RENDER_TARGET,true}}};
                    rr_capture.begin(device.Get(),list.Get(),channels,rr.width,rr.height,request.width,request.height,
                        nvidia_render_sequence,frame_sequence+1u,rr1d_preset,rr.sample_jitter,rr.previous_sample_jitter,sdkCamera,rr.previous_rt_world_to_clip,
                        prepared_temporal?&*prepared_temporal:nullptr,beauty?beauty->exposure:0.0f);
                }
                if(!nvidia_streamline.evaluate_rr_frame(list.Get(),f,sdkCamera,
                    rr1d_quality,rr.sample_jitter[0],rr.sample_jitter[1],
                    nvidia_render_sequence))
                    throw std::runtime_error(std::string(nvidia_streamline.status().detail)+":sdk="+std::to_string(nvidia_streamline.status().sdk_result));
                rr1d_frame_output=true;
                rr_capture.after_sdk(list.Get());
                // Manual SDK hooking does not restore viewport/scissor. Rebind native extent.
                const D3D12_VIEWPORT rrVp{0,0,float(width),float(height),0,1};
                const D3D12_RECT rrSc{0,0,LONG(width),LONG(height)};
                list->RSSetViewports(1,&rrVp);list->RSSetScissorRects(1,&rrSc);
                // NVIDIA HDR output receives exactly one tone map, not NRD,
                // RT TAA or DLAA. CAD/overlays remain on the usual path.
                const uint32_t rrDebug=rw_rt_modes::rr_debug_view(rtDiagnostic->diagnostic_view);
                if(!rrDebug){
                    postprocess(request.mode,
                        reflection_stage?reflection_stage->scene.tlas.Get():nullptr,
                        reflection_material_buffer.Get(),request.instance_count,
                        reflection_normal_buffer.Get(),reflection_offset_buffer.Get(),normal_count,
                        beauty,nvidia_dlaa_output.Get(),false,true);
                    rr_capture.after_display(list.Get());
                }else{
                    ID3D12Resource* debugResource=nullptr;
                    auto debugState=D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
                    switch(rrDebug){
                    case 1:debugResource=rr.noisy_hdr;debugState=D3D12_RESOURCE_STATE_UNORDERED_ACCESS;break;
                    case 2:debugResource=rr.guides[3];break;
                    case 3:case 4:debugResource=rr.guides[2];break;
                    case 5:debugResource=rr.guides[0];break;
                    case 6:debugResource=rr.guides[1];break;
                    case 7:debugResource=rr.guides[4];break;
                    case 8:debugResource=rr.guides[5];break;
                    case 9:debugResource=rr.primary_id;debugState=D3D12_RESOURCE_STATE_UNORDERED_ACCESS;break;
                    case 10:debugResource=rr.validity;break;
                    }
                    postprocess(request.mode,nullptr,nullptr,0,nullptr,nullptr,0,beauty,
                        nvidia_dlaa_output.Get(),false,true,nullptr,debugResource,rrDebug,debugState);
                }
                if(rr_log_frame)rw_gpu_runtime_log::write("raster",
                    "[INFO] RW_RR1D_SDK_EVALUATED_PENDING_FENCE; frame=%llu input=%ux%u output=%ux%u preset=%u\n",
                    (unsigned long long)(frame_sequence+1u),rr.width,rr.height,request.width,request.height,rr1d_preset);
            }
            if(rtDlaaTest){
                // Exact native 1x RT HDR was exported by SharedIntegrator on
                // this list, after NRD, before tonemapping. Depth, motion and
                // jitter are from the same raster scene/camera frame.
                const bool inputReady=!use_msaa && width==request.width &&
                    height==request.height && beauty_hdr && depth &&
                    velocity_target && aa1_velocity_rendered && aa1_jitter_applied &&
                    prepared_temporal && prepared_dlaa_camera &&
                    prepared_dlaa_camera->viewport_epoch==prepared_temporal->viewport_epoch &&
                    prepared_dlaa_camera->host_sequence==prepared_temporal->sequence &&
                    prepared_dlaa_camera->reset==
                        ((prepared_temporal->flags&RW_RASTER_TEMPORAL_FLAG_RESET)!=0);
                if(!inputReady)throw std::runtime_error("RW_RT_INT1_DLAA_FRAME_INPUTS_INCOMPLETE");
                const rw_raster_nvidia::DlaaInputs inputs{
                    true,nvidia_streamline.status().dlss_supported,beauty_mode,!use_msaa,
                    true,true,true,true,true,true,false,
                    width,height,width,height};
                const auto gate=rw_raster_nvidia::check_dlaa(inputs);
                const rw_raster_nvidia::FramePolicy policy{
                    nvidia_dlaa_execute,true,
                    gate==rw_raster_nvidia::DlaaGate::ReadyForSdkFrame,
                    prepared_dlaa_camera->sdk_supported_projection(),
                    aa1_velocity_rendered,true,width,height};
                if(rw_raster_nvidia::frame_decision(policy)!=
                    rw_raster_nvidia::FrameDecision::ReadyForSdkCall)
                    throw std::runtime_error("RW_RT_INT1_DLAA_SDK_INPUT_GATE_REJECTED");
                ensure_nvidia_dlaa_output();
                // Production DLAA follows its accepted, unmodified SDK path.
                // TEST gets its own history reset at entry and at transitions
                // between centered motion and subpixel-static sampling. This
                // avoids mixing incompatible sample phases in one SDK history.
                auto sdkCamera=*prepared_dlaa_camera;
                const bool jitterActive=aa1_jitter_px[0]!=0.f || aa1_jitter_px[1]!=0.f;
                const uint32_t selectedQa=rtDiagnostic->diagnostic_view;
                if(selectedQa!=last_rt_dlaa_qa ||
                   (rtDlaaStableTest && last_rt_dlaa_qa==selectedQa &&
                    jitterActive!=last_rt_dlaa_jitter_active))sdkCamera.reset=true;
                if(!nvidia_streamline.evaluate_frame(list.Get(),beauty_hdr.Get(),
                    depth.Get(),velocity_target.Get(),nvidia_dlaa_output.Get(),
                    sdkCamera,width,height,aa1_jitter_px[0],aa1_jitter_px[1],
                    ++nvidia_render_sequence))
                    throw std::runtime_error(nvidia_streamline.status().detail);
                nvidia_dlaa_frame_output=true;
                last_rt_dlaa_qa=selectedQa;
                last_rt_dlaa_jitter_active=jitterActive;
                // Existing HDR Beauty post shader tone-maps the real SDK output;
                // no second RT render and CAD overlay stays outside DLAA.
                postprocess(request.mode,
                    reflection_stage?reflection_stage->scene.tlas.Get():nullptr,
                    reflection_material_buffer.Get(),request.instance_count,
                    reflection_normal_buffer.Get(),reflection_offset_buffer.Get(),normal_count,
                    beauty,nvidia_dlaa_output.Get(),false,true);
                std::fprintf(stderr,"[INFO] RW_RT_INT1_DLAA_SDK_EVALUATED_PENDING_FENCE; qa=%u\n",
                    rtDiagnostic->diagnostic_view);
            }
        }
        if(beauty_mode&&aa1_history&&prepared_temporal)
            record_temporal_history(request);
        // Triangle-wire overlay always uses its cheap 36-DWORD non-PBR pipeline.
        if(solid_wire)draw_pass(solid_wire_pso.Get());
        if(cast_shadows){
            D3D12_RESOURCE_BARRIER barrier{};barrier.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
            barrier.Transition.pResource=shadow_depth.Get();
            barrier.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
            barrier.Transition.StateBefore=D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE;
            barrier.Transition.StateAfter=D3D12_RESOURCE_STATE_DEPTH_WRITE;
            list->ResourceBarrier(1,&barrier);
        }
        if(profile_beauty){
            list->EndQuery(beauty_timestamp_query.Get(),D3D12_QUERY_TYPE_TIMESTAMP,1u);
            list->ResolveQueryData(beauty_timestamp_query.Get(),D3D12_QUERY_TYPE_TIMESTAMP,
                0u,2u,beauty_timestamp_readback.Get(),0u);
        }
        if(beauty_mode)last_beauty_record_ms=std::chrono::duration<double,std::milli>(
            std::chrono::steady_clock::now()-beauty_cpu_start).count();
        if(gas_reflection&&!reflected_maps.recorded)throw std::runtime_error("RW_GAS_REFLECTION_NOT_RECORDED");
        submit();
        if(gas){
            gas_resident.commit(gas->source,gas_frame->binding,completed_fence);
            gas_residency_receipt(gas_frame_reused?"reuse":"publish",request.scene_revision,completed_fence);
            rw_gpu_runtime_log::write("raster","[INFO] RW_GAS_%s_GPU_FENCED; scene=%llu spans=%u fence=%llu\n",gas_final?"FINAL":gas_dxr?"DXR":gas_reflection?"REFLECTION":"RASTER",(unsigned long long)request.scene_revision,regional_draw_calls,(unsigned long long)completed_fence);gas_frame.reset();
        }else if(gas_resident.retire(completed_fence))gas_residency_receipt("retire-ordinary",request.scene_revision,completed_fence);
        rr_recording_started=false;
        if(rr1d_frame_output&&rr_log_frame)rw_gpu_runtime_log::write("raster","[INFO] RW_RR2B_GPU_FENCED; frame=%llu fence=%llu\n",(unsigned long long)(frame_sequence+1u),(unsigned long long)completed_fence);
        if(rr_validity_pending)finish_rr_validity_stats();
        if(rr1d_frame_output){
            if((textures||compiled)&&(rr_frame_material_key!=rr_fenced_material_key||rr_log_frame))rw_gpu_runtime_log::write("raster","[INFO] RW_MAT145_RR_MAPS_GPU_FENCED; scene=%llu images=%u selector=%u fence=%llu\n",(unsigned long long)request.scene_revision,(compiled?compiled->image_count:textures->image_count),log_view_now,(unsigned long long)completed_fence);
            if(rrCoatRoute&&(rr_frame_material_key!=rr_fenced_material_key||rr_log_frame)){
                uint32_t coatConstants=0u,coatMaps=0u;
                for(uint32_t i=0;i<request.instance_count;++i){
                    if(compiled?rw_compiled_material::property_fixed(*compiled,i,21u):textures&&textures->maps[i].slots[3].image_index!=RW_RASTER_BASE_COLOR_NONE)++coatMaps;
                    else if(beauty->materials[i].clearcoat>0.f)++coatConstants;
                }
                if(coatConstants||coatMaps)rw_gpu_runtime_log::write("raster","[INFO] RW_MAT170_RR_COAT_GPU_FENCED; scene=%llu selector=%u constants=%u maps=%u fence=%llu\n",(unsigned long long)request.scene_revision,log_view_now,coatConstants,coatMaps,(unsigned long long)completed_fence);
            }
            if(rrCoatRoute&&(rr_frame_material_key!=rr_fenced_material_key||rr_log_frame)){
                uint32_t emitters=0u;
                for(uint32_t i=0;i<request.instance_count;++i)if(beauty->materials[i].reserved>0.f)++emitters;
                if(emitters)rw_gpu_runtime_log::write("raster","[INFO] RW_MAT175_RR_EMISSION_GPU_FENCED; scene=%llu selector=%u emitters=%u fence=%llu\n",
                    (unsigned long long)request.scene_revision,log_view_now,emitters,(unsigned long long)completed_fence);
            }
            rr_fenced_material_key=rr_frame_material_key;
        }
        rr_capture.finish(completed_fence);
        if(reflected_maps.recorded&&!gas_reflection&&(!reflection_map_logged_active||reflection_map_logged_revision!=request.scene_revision)){
            rw_gpu_runtime_log::write("raster","[INFO] RW_MAT153_BEAUTY_REFLECTION_MAPS_GPU_FENCED; scene=%llu images=%u fence=%llu\n",(unsigned long long)request.scene_revision,(compiled?compiled->image_count:textures->image_count),(unsigned long long)completed_fence);
            reflection_map_logged_revision=request.scene_revision;
        }
        reflection_map_logged_active=reflected_maps.recorded&&!gas_reflection;
        if(reflected_maps.recorded){
            const uint32_t flags=(retain_reflected_maps?1u:0u)|(reflected_map_hit?2u:0u)|(reflected_corner_hit?4u:0u);
            if(reflection_cache_last_flags!=flags){
                rw_gpu_runtime_log::write("raster","[INFO] RW_MAT154_REFLECTION_CACHE_FENCED; scene=%llu retained=%u mapHit=%u cornerHit=%u corners=%u fence=%llu\n",
                    (unsigned long long)request.scene_revision,unsigned(retain_reflected_maps),unsigned(reflected_map_hit),
                    unsigned(reflected_corner_hit),normal_count,(unsigned long long)completed_fence);
                reflection_cache_last_flags=flags;
            }
        }else reflection_cache_last_flags=UINT32_MAX;
        if(rawCoatRoute&&rt1b.samples()==1u){
            uint32_t coatConstants=0u,coatMaps=0u;
            const uint32_t ownerCount=regional?regional->owner_count:request.instance_count;
            const auto* ownerMaterials=regional?regional->owners:beauty->materials;
            for(uint32_t i=0;i<ownerCount;++i){
                if(compiled?rw_compiled_material::property_fixed(*compiled,i,21u):textures&&textures->maps[i].slots[3].image_index!=RW_RASTER_BASE_COLOR_NONE)++coatMaps;
                else if(ownerMaterials[i].clearcoat>0.f)++coatConstants;
            }
            uint32_t emitters=0u;
            for(uint32_t i=0;i<ownerCount;++i)if(ownerMaterials[i].reserved>0.f)++emitters;
            if(emitters)rw_gpu_runtime_log::write("raster","[INFO] RW_MAT172_RAW_EMISSION_GPU_FENCED; scene=%llu emitters=%u fence=%llu\n",(unsigned long long)request.scene_revision,emitters,(unsigned long long)completed_fence);
            if(coatConstants||coatMaps)rw_gpu_runtime_log::write("raster","[INFO] RW_MAT165_RAW_COAT_GPU_FENCED; scene=%llu constants=%u maps=%u fence=%llu\n",(unsigned long long)request.scene_revision,coatConstants,coatMaps,(unsigned long long)completed_fence);
        }
        if(spatialCoatRoute){
            if(rt1b.nrd_dispatches()!=spatialCoatNrdBefore)throw std::runtime_error("SPATIAL_COAT_UNEXPECTED_NRD_DISPATCH");
            if(rt1b.samples()==1u){
                uint32_t coatConstants=0u,coatMaps=0u;
                for(uint32_t i=0;i<request.instance_count;++i){
                    if(compiled?rw_compiled_material::property_fixed(*compiled,i,21u):textures&&textures->maps[i].slots[3].image_index!=RW_RASTER_BASE_COLOR_NONE)++coatMaps;
                    else if(beauty->materials[i].clearcoat>0.f)++coatConstants;
                }
                if(coatConstants||coatMaps)rw_gpu_runtime_log::write("raster","[INFO] RW_MAT171_SPATIAL_COAT_GPU_FENCED; scene=%llu selector=%u constants=%u maps=%u fence=%llu\n",(unsigned long long)request.scene_revision,log_view_now,coatConstants,coatMaps,(unsigned long long)completed_fence);
            }
        }
        if(nrdCoatRoute&&rt1b.samples()==1u&&rt1b.nrd_dispatches()>coatNrdBefore&&
           (!requestedInteractiveCoat||rt1b.nrd_history_reset()!=0u)){
            uint32_t coatConstants=0u,coatMaps=0u;
            for(uint32_t i=0;i<request.instance_count;++i){
                if(compiled?rw_compiled_material::property_fixed(*compiled,i,21u):textures&&textures->maps[i].slots[3].image_index!=RW_RASTER_BASE_COLOR_NONE)++coatMaps;
                else if(beauty->materials[i].clearcoat>0.f)++coatConstants;
            }
            if(coatConstants||coatMaps){
                if(rw_rt_material_maps::reblur_coat_view(requestedInteractiveCoat,log_view_now))rw_gpu_runtime_log::write("raster","[INFO] RW_MAT169_REBLUR_COAT_GPU_FENCED; scene=%llu interactive=%u selector=%u constants=%u maps=%u fence=%llu\n",(unsigned long long)request.scene_revision,unsigned(requestedInteractiveCoat),log_view_now,coatConstants,coatMaps,(unsigned long long)completed_fence);
                else if(requestedInteractiveCoat)rw_gpu_runtime_log::write("raster","[INFO] RW_MAT168_INTERACTIVE_RELAX_COAT_GPU_FENCED; scene=%llu selector=%u constants=%u maps=%u fence=%llu\n",(unsigned long long)request.scene_revision,log_view_now,coatConstants,coatMaps,(unsigned long long)completed_fence);
                else rw_gpu_runtime_log::write("raster","[INFO] RW_MAT167_RELAX_COAT_GPU_FENCED; scene=%llu constants=%u maps=%u fence=%llu\n",(unsigned long long)request.scene_revision,coatConstants,coatMaps,(unsigned long long)completed_fence);
            }
        }
        if(finalReference&&rt1b.samples()==1u){
            uint32_t coatConstants=0u,coatMaps=0u;
            for(uint32_t i=0;i<request.instance_count;++i){
                if(compiled?rw_compiled_material::property_fixed(*compiled,i,21u):textures&&textures->maps[i].slots[3].image_index!=RW_RASTER_BASE_COLOR_NONE)++coatMaps;
                else if(beauty->materials[i].clearcoat>0.f)++coatConstants;
            }
            if(coatConstants||coatMaps)rw_gpu_runtime_log::write("raster","[INFO] RW_MAT164_FINAL_COAT_GPU_FENCED; scene=%llu constants=%u maps=%u fence=%llu\n",(unsigned long long)request.scene_revision,coatConstants,coatMaps,(unsigned long long)completed_fence);
        }
        if(finalReference&&(textures||compiled)&&rt1b.samples()==1u)
            rw_gpu_runtime_log::write("raster","[INFO] RW_MAT147_FINAL_MAPS_GPU_FENCED; scene=%llu images=%u fence=%llu\n",(unsigned long long)request.scene_revision,(compiled?compiled->image_count:textures->image_count),(unsigned long long)completed_fence);
        if(textures||compiled){
            const bool actual_record_hit=compiled?!perf_compiled_record_upload:primary_map_hit;
            const uint32_t record_flags=(actual_record_hit?1u:0u)|(reflected_maps.recorded?2u:0u);
            if(material_record_last_flags!=record_flags||base_color_logged_revision!=request.scene_revision){
                rw_gpu_runtime_log::write("raster","[INFO] RW_MAT158_MATERIAL_RECORD_FENCED; rasterSession=%llu scene=%llu instances=%u stride=%u mapHit=%u reflection=%u final=%u fence=%llu\n",(unsigned long long)diagnostic_session_id,(unsigned long long)request.scene_revision,request.instance_count,unsigned(sizeof(RwRasterMaterialInstanceV8)),unsigned(actual_record_hit),unsigned(reflected_maps.recorded),unsigned(finalReference),(unsigned long long)completed_fence);
                material_record_last_flags=record_flags;
            }
        }else material_record_last_flags=UINT32_MAX;
        if((textures||compiled)&&base_color_logged_revision!=request.scene_revision){
            rw_gpu_runtime_log::write("raster","[INFO] RW_MAT141_MATERIAL_MAPS_GPU_FENCED; scene=%llu images=%u fence=%llu\n",(unsigned long long)request.scene_revision,(compiled?compiled->image_count:textures->image_count),(unsigned long long)completed_fence);
            if(use_rt1b)rw_gpu_runtime_log::write("raster","[INFO] RW_MAT144_DXR_MAPS_GPU_FENCED; scene=%llu images=%u profile=%s selector=%u fence=%llu\n",(unsigned long long)request.scene_revision,(compiled?compiled->image_count:textures->image_count),rt1b.s20f1_interactive_profile()?"INTERACTIVE_RT":"PROGRESSIVE_RT",log_view_now,(unsigned long long)completed_fence);
            uint32_t emissionMaps=0u;for(uint32_t i=0;i<(compiled?compiled->instance_count:request.instance_count);++i)if(compiled?rw_compiled_material::property_fixed(*compiled,i,rw_property_index::legacy_emission_color):textures->maps[i].slots[5].image_index!=RW_RASTER_BASE_COLOR_NONE)++emissionMaps;
            if(emissionMaps)rw_gpu_runtime_log::write("raster","[INFO] RW_MAT177_EMISSION_MAPS_GPU_FENCED; scene=%llu maps=%u final=%u rt=%u fence=%llu\n",(unsigned long long)request.scene_revision,emissionMaps,unsigned(finalReference),unsigned(use_rt1b),(unsigned long long)completed_fence);
            base_color_logged_revision=request.scene_revision;
        }
        if(compiled&&(compiled_scene_logged_revision!=request.scene_revision||compiled_scene_logged_final!=finalReference||compiled_scene_logged_rt!=use_rt1b)){
            compiled_scene_logged_revision=request.scene_revision;compiled_scene_logged_final=finalReference;compiled_scene_logged_rt=use_rt1b;
            rw_gpu_runtime_log::write("raster","[INFO] RW_TX_MATERIAL_SCENE_FENCED; scene=%llu rt=%u final=%u images=%u instances=%u fence=%llu\n",(unsigned long long)request.scene_revision,unsigned(use_rt1b),unsigned(finalReference),compiled->image_count,compiled->instance_count,(unsigned long long)completed_fence);
        }else if(!compiled)compiled_scene_logged_revision=UINT64_MAX;
        if(!rr_validity_view_active){rr_validity_readback.Reset();rr_validity_bytes=0;}
        // RT3D: publish previous motion matrices and the NRD content epoch
        // ONLY after the raster session's shared GPU fence has completed.
        if(use_rt1b)rt1b.on_gpu_fence_completed();
        // RT_AA_0B: post-fence command execution receipt (no editor diagnostics).
        if(use_rt1b){
            const auto evidence=rt1b.aa0b_post_fence_receipt();
            const uint32_t state=evidence.interactive?
                (evidence.fenceCompleted?2u:evidence.eligible?1u:3u):0u;
            if(!aa0b_log_seen||state!=aa0b_previous_status){
                std::fprintf(stderr,
                    "[INFO] RW_RT_AA0B_POST_FENCE; status=%s; loaded=%u; pso=%u; "
                    "dispatch=%u; selected=%u; copied=%u; fence=%u; total=%llu\n",
                    rw_rt_aa0b::status(evidence),unsigned(evidence.shaderLoaded),
                    unsigned(evidence.psoCreated),unsigned(evidence.dispatchRecorded),
                    unsigned(evidence.outputSelected),unsigned(evidence.copyRecorded),
                    unsigned(evidence.fenceCompleted),
                    (unsigned long long)evidence.presentedFrames);
                aa0b_log_seen=true;aa0b_previous_status=state;
            }
        }
        // S20F_0B: optional DXGI memory observation, only AFTER shared fence.
        // Never changes GPU lifetime, ALIASING, residency, present or ABI.
        s20f0b_memory.sample(device.Get(),frame_sequence+1u,completed_fence,width,height,use_rt1b,
            use_rt1b?rt1b.s20f1_internal_width():width,
            use_rt1b?rt1b.s20f1_internal_height():height,
            use_rt1b?rt1b.s20f1_render_scale():100u,
            use_rt1b?rt1b.s20f1_diagnostic_view():0u,
            use_rt1b?rt1b.s20f1_backend():0u,
            use_rt1b?rt1b.s20f1_recorded_pass_mask():0u,
            use_rt1b?rt1b.s20f1_resource_generation():0u,
            use_rt1b&&rt1b.s20f1_interactive_profile()?1u:0u,
            use_rt1b?rt1b.s20f1_stochastic_sample_index():0u,
            use_rt1b?rt1b.nrd_frame_index():0u,
            use_rt1b?rt1b.nrd_history_reset():1u,
            use_rt1b&&rt1b.s20f1_object_motion_metadata()?1u:0u,
            use_rt1b?rt1b.s20f1_object_motion_valid_count():0u,
            use_rt1b?rt1b.s20f1_object_motion_moving_count():0u,
            use_rt1b?rt1b.s20f1_observed_moving_frames():0u,
            use_rt1b?rt1b.s20f1_moving_history_resets():0u,
            use_rt1b?rt1b.aa0b_post_fence_receipt():rw_rt_aa0b::Receipt{},
            [&](const auto& emit){
                emit("raster.color",color.Get());emit("raster.depth",depth.Get());
                emit("raster.native_depth",native_depth.Get());emit("raster.sr_depth",sr_depth.Get());
                emit("raster.overlay_base",overlay_base_color.Get());
                emit("raster.beauty_hdr",beauty_hdr.Get());
                emit("raster.beauty_normals",beauty_normals.Get());
                emit("raster.beauty_hdr_msaa",beauty_hdr_msaa.Get());
                emit("raster.beauty_normals_msaa",beauty_normals_msaa.Get());
                emit("raster.velocity",velocity_target.Get());
                emit("raster.velocity_msaa",velocity_msaa.Get());
                emit("raster.velocity_coverage",velocity_coverage.Get());
                emit("raster.shadow_depth",shadow_depth.Get());
                emit("raster.post_color",post_color.Get());
                emit("raster.beauty_reflected_hdr",beauty_reflected_hdr.Get());
                emit("raster.msaa_color",msaa_color.Get());
                emit("raster.msaa_depth",msaa_depth.Get());
                emit("raster.studio_ibl",studio_ibl_gpu.Get());
                emit("raster.empty_studio_ibl",empty_studio_ibl_gpu.Get());
                emit("raster.nvidia_dlaa_output",nvidia_dlaa_output.Get());
                emit("raster.reconstruction_target",reconstruction_target.Get());
                if(use_rt1b)rt1b.enumerate_memory_resources(emit);
            });

        if(beauty_mode){
            last_beauty_fence_wait_ms=last_fence_wait_ms;
            if(profile_beauty)finish_beauty_gpu_profile();
        }
        if(nvidia_sr_frame_output&&!nvidia_sr_frame_log){
            std::fprintf(stderr,"[INFO] RC81_SR_GPU_EVALUATED; render=%ux%u; output=%ux%u; quality=1; gpuFence=%llu\n",
                sr_w,sr_h,width,height,(unsigned long long)completed_fence);
            nvidia_sr_frame_log=true;
        }
        if(nvidia_dlaa_frame_output && !nvidia_sr_frame_output && (nvidia_dlaa_qa_telemetry || !nvidia_dlaa_frame_log)){
            std::fprintf(stderr,"[INFO] RW08_RC75_NV_DLAA_GPU_EVALUATED; frame=%llu; "
                "result=HDR16F_TO_BEAUTY; gpuFence=%llu; windowsVisualQA=OPEN; presentCommonDebug=OPEN\n",
                (unsigned long long)(frame_sequence+1u),(unsigned long long)completed_fence);
            nvidia_dlaa_frame_log=true;
        }
        if(nvidia_dlaa_frame_output&&nvidia_dlaa_qa_telemetry){
            ++nvidia_dlaa_qa_completed;
            capture_nvidia_dlaa_qa_if_requested(request);
        }
        if(aa1_quality&&aa1_quality_recorded)finish_quality_timing();
        if(aa1_history){
            if(beauty_mode)finish_temporal_history(request);
            else reset_temporal_history();
        }
        if(temporal_plan && temporal_input){
            // Record only after a successfully submitted/fenced GPU frame.
            // Unjittered CAD/RTAS camera authority is never changed. RC65 may
            // explicitly route reconstructed HDR into Beauty only when opted in.
            const auto& p=*temporal_plan;
            char message[320]{};
            std::snprintf(message,sizeof(message),
                "[INFO] RW08_RC56_VS4_AA1A_FRAME; frame=%llu; scene=%llu; mode=%u; "
                "reset=%s; prevVP=%u; jitterPx=(%.5f,%.5f); jitterApplied=0; "
                "motionVectors=0; render=%ux%u; output=%ux%u\n",
                static_cast<unsigned long long>(frame_sequence+1u),
                static_cast<unsigned long long>(request.scene_revision),
                request.mode,rw_raster_temporal::reset_name(p.reset),
                p.previous_camera_valid?1u:0u,p.jitter_px[0],p.jitter_px[1],
                p.render.width,p.render.height,p.output.width,p.output.height);
            std::fputs(message,stderr);
            OutputDebugStringA(message);
            temporal_camera.commit(*temporal_input,p);
        }
        if(aa1_quality&&aa1_color_reconstructed)capture_quality_if_requested(request);
        if(aa1_reprojection_rendered)capture_reprojection_if_requested(request);
        if(aa1_velocity_rendered)capture_velocity_if_requested(request);
        if(beauty_mode)capture_primary_hdri_if_requested(request,beauty,uploaded);
        // Only publish the new RTAS after its GPU fence; never early.
        if(reflection_stage){
            unified_rt.commit(std::move(reflection_stage->scene));
            const auto& committed_as=unified_rt.current();
            if(rw_gpu_runtime_log::sample_frame(frame_sequence+1u)||committed_as.built_blas||committed_as.tlas_action==1)
                rw_gpu_runtime_log::write("raster","[INFO] RW_PERF_RTAS_POOL; scene=%llu fence=%llu action=%u allocations=%u scratch_hit=%u target_hit=%u mesh_proof_hit=%u instance_upload_hit=%u retained_bytes=%llu\n",
                    (unsigned long long)request.scene_revision,(unsigned long long)completed_fence,committed_as.tlas_action,
                    committed_as.allocations,committed_as.scratch_reused,committed_as.target_reused,committed_as.mesh_proof_hit,committed_as.instance_upload_reused,(unsigned long long)unified_rt.retired_bytes());
            // S196: actual committed acceleration-structure counters, not a UI prediction.
            if(request.scene_revision!=scene_revision||rw_gpu_runtime_log::sample_frame(frame_sequence+1u)){
                const auto& rtas=unified_rt.current();
                rw_gpu_runtime_log::write("raster","[INFO] RW_MAT196_RTAS_FENCED; rasterSession=%llu scene=%llu rtEpoch=%llu blasBuilt=%u blasReused=%u tlasAction=%u final=%u fence=%llu\n",
                    (unsigned long long)diagnostic_session_id,(unsigned long long)request.scene_revision,(unsigned long long)rtas.source_revision,
                    rtas.built_blas,rtas.reused_blas,rtas.tlas_action,unsigned(finalReference),(unsigned long long)completed_fence);
            }
            if(rw_gpu_runtime_log::sample_frame(frame_sequence+1u)||committed_as.built_blas||committed_as.tlas_action==1)
                rw_gpu_runtime_log::write("raster","[INFO] RW_CLOS221_HIT_BINDINGS_FENCED; scene=%llu rtEpoch=%llu fence=%llu meshes=%u instances=%u corners=%llu streamGeneration=%llu meshGeneration=%llu regional=%u nativeAdmission=1 gpuAovProof=0\n",
                    (unsigned long long)request.scene_revision,(unsigned long long)committed_as.source_revision,(unsigned long long)completed_fence,request.mesh_count,request.instance_count,
                    (unsigned long long)(reflection_corner_normals_xyz.size()/3u),(unsigned long long)streams.generation,(unsigned long long)committed_as.mesh_generation,unsigned(regional!=nullptr));
            reflection_stage.reset();
        }
        if(beauty_mode&&rw_gpu_runtime_log::sample_frame(frame_sequence+1u)){
            rw_gpu_runtime_log::write("raster","[INFO] RW_PERF_RASTER_COST; scene=%llu fence=%llu rt=%u record_ms=%.3f fence_wait_ms=%.3f gpu_ms=%.3f\n",
                (unsigned long long)request.scene_revision,(unsigned long long)completed_fence,unsigned(use_rt1b),last_beauty_record_ms,last_beauty_fence_wait_ms,last_beauty_gpu_ms);
            if(compiled)rw_gpu_runtime_log::write("raster","[INFO] RW_PERF_MATERIAL_BINDINGS; scene=%llu fence=%llu owners=%u unique_tables=%u table_writes=%u common_copies=%u record_upload=%u\n",
                (unsigned long long)request.scene_revision,(unsigned long long)completed_fence,request.instance_count,static_cast<unsigned>(compiled_table_layout.representatives.size()),perf_compiled_table_writes,perf_common_copies,perf_compiled_record_upload);
            if(use_rt1b)rw_gpu_runtime_log::write("raster","[INFO] RW_PERF_RT_BINDINGS; scene=%llu fence=%llu table_hit=%d srv_writes=%u buffer_uploads=%u\n",
                (unsigned long long)request.scene_revision,(unsigned long long)completed_fence,rt1b.material_table_hit(),rt1b.material_srv_writes(),rt1b.material_buffer_uploads());
        }
        frame_ready=true;
        ++frame_sequence;scene_revision=request.scene_revision;
        info.width=width;info.height=height;info.mode=request.mode;
        // draw_calls reflects actual GPU submissions, not logical instances.
        info.draw_calls=regional?regional_draw_calls:request.instance_count*(solid_wire?2u:1u);
        info.triangles=submitted_triangles;
        info.completed_fence=completed_fence;
        if(finalReference&&rt1b.nrd_dispatches()!=finalNrdBefore)throw std::runtime_error("FINAL_UNEXPECTED_NRD_DISPATCH");
        if(rawCoatRoute&&rt1b.nrd_dispatches()!=rawCoatNrdBefore)throw std::runtime_error("RAW_COAT_UNEXPECTED_NRD_DISPATCH");
        if(beauty_mode){
            std::snprintf(info.diagnostic,sizeof(info.diagnostic),
                "RW_RASTER_PRESENT_READY;gpuBeautyMs=%.3f;recordMs=%.3f;fenceWaitMs=%.3f",
                last_beauty_gpu_ms,last_beauty_record_ms,last_beauty_fence_wait_ms);
            if(use_rt1b){
                const char* sampleKey=rt3d_experimental?"rt3dSamples":(rt3c2b_experimental?"rt3c2bSamples":(rt3c2_experimental?"rt3c2Samples":(rt3b_experimental?"rt3bSamples":(rt2b_experimental?"rt2bSamples":
                    (rt2_experimental?"rt2Samples":"rt1bSamples")))));
                std::snprintf(info.diagnostic,sizeof(info.diagnostic),
                    "RW_RASTER_PRESENT_READY;gpuBeautyMs=%.3f;%s=%u;nrdGpuDispatches=%u",
                    last_beauty_gpu_ms,sampleKey,rt1b.samples(),rt1b.nrd_dispatches());
                if(rt3d_experimental){
                    // V1 diagnostic is 128 bytes: timings from RT4A S11_1
                    // truncated nrdGpuDispatches and falsely failed RTX QA.
                    // Preserve the whole temporal receipt; gpuBeautyMs is
                    // optional only in the pathological overflow case.
                    if(!rw_raster_rt3d_diagnostic::format(info.diagnostic,last_beauty_gpu_ms,
                        rt1b.samples(),rt1b.nrd_frame_index(),rt1b.nrd_history_reset(),rt1b.nrd_dispatches()))
                        throw std::runtime_error("RC83_RT4A_RT3D_DIAGNOSTIC_OVERFLOW");
                }
                std::fprintf(stderr,"[PASS] RC83_%s_SHARED_GPU_DISPATCH; samples=%u; "
                    "sameDeviceQueue=1; cpuReadback=0; scene=%llu\n",
                    rt3d_experimental?"RT3D":(rt3c2b_experimental?"RT3C2B":(rt3c2_experimental?"RT3C2":(rt3b_experimental?"RT3B":(rt2b_experimental?"RT2B":(rt2_experimental?"RT2":"RT1B"))))),rt1b.samples(),
                    static_cast<unsigned long long>(request.scene_revision));
            }
        }else diag(info.diagnostic,"RW_RASTER_OFFSCREEN_D3D12_PRESENT_READY_ZERO_CPU_READBACK");
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
        wchar_t qaPrimary[2]{};
        if(gas&&beauty_mode&&!use_rt1b&&GetEnvironmentVariableW(L"RW_GPU_GAS_QA_DIAGNOSTICS",qaPrimary,2u)==1u&&qaPrimary[0]==L'1'){
            gas_qa_primary_fence=info.completed_fence;gas_qa_frame_sequence=frame_sequence;gas_qa_coat_guides=gas_reflection;
        }
#endif
    }
    void grid(const RwRasterGridRequestV1& req) {
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
        gas_qa_primary_fence=0;
#endif
        overlay_base_valid=false;
        if(!frame_ready||!color||!grid_pso||req.reserved!=0||
           !std::isfinite(req.plane_z)||!std::isfinite(req.minor_step)||
           req.minor_step<=0||req.major_every<1||req.major_every>1000||
           !std::isfinite(req.opacity)||req.opacity<0||req.opacity>1||
           !std::isfinite(req.line_width_px)||req.line_width_px<=0||req.line_width_px>8||
           !rw_raster_math::finite(req.view_projection_column_major,16))
            throw std::runtime_error("RW_RASTER_GRID_INVALID");
        float inverse[16]{};
        if(!rw_raster_math::inverse_column(req.view_projection_column_major,inverse))
            throw std::runtime_error("RW_RASTER_GRID_CAMERA_SINGULAR");
        float constants[40]{};
        rw_raster_math::column_to_row(inverse,constants);
        rw_raster_math::column_to_row(req.view_projection_column_major,constants+16);
        constants[32]=float(width);constants[33]=float(height);
        constants[34]=rw_raster_grid_policy::adaptive_step(
            req.view_projection_column_major,width,height,req.plane_z,req.minor_step);
        constants[35]=float(req.major_every);
        constants[36]=req.opacity;constants[37]=req.line_width_px;
        constants[38]=req.plane_z;
        begin();
        const D3D12_VIEWPORT vp{0,0,float(width),float(height),0,1};
        const D3D12_RECT sc{0,0,LONG(width),LONG(height)};
        list->RSSetViewports(1,&vp);list->RSSetScissorRects(1,&sc);
        const auto rtv=rtv_heap->GetCPUDescriptorHandleForHeapStart();
        const auto dsv=dsv_heap->GetCPUDescriptorHandleForHeapStart();
        list->OMSetRenderTargets(1,&rtv,FALSE,&dsv);
        list->SetGraphicsRootSignature(grid_root.Get());
        list->SetPipelineState(grid_pso.Get());
        list->IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        list->SetGraphicsRoot32BitConstants(0,40,constants,0);
        list->DrawInstanced(3,1,0,0);
        submit();++frame_sequence;
    }
    void overlay(const RwRasterOverlayRequestV1& req) {
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
        gas_qa_primary_fence=0;
#endif
        if(!frame_ready||!color||!overlay_root||!overlay_pso[0]||!overlay_pso[1]||
            req.reserved!=0||req.stroke_count>8192||
            (req.stroke_count&&!req.strokes)||req.scene_revision!=scene_revision||
            req.overlay_revision==0||req.overlay_revision<overlay_revision||
            !rw_raster_math::finite(req.view_projection_column_major,16))
            throw std::runtime_error("RW_RASTER_OVERLAY_REQUEST_INVALID_OR_STALE");
        // Camera epochs are checked against the SAME base draw; no dual projection.
        for(size_t i=0;i<16;++i)if(std::abs(req.view_projection_column_major[i]-last_camera[i])>1e-5f)
            throw std::runtime_error("RW_RASTER_OVERLAY_CAMERA_EPOCH_MISMATCH");
        for(uint32_t i=0;i<req.stroke_count;++i)
            if(!rw_raster_overlay::finite_stroke(req.strokes[i]))
                throw std::runtime_error("RW_RASTER_OVERLAY_STROKE_INVALID");
        // Commit CPU-owned presentation descriptors only after validating all strokes.
        // World-space semantic IDs belong to the producer; no inferred triangle IDs.
        std::vector<RwRasterOverlayStrokeV1> next;
        if(req.stroke_count)next.assign(req.strokes,req.strokes+req.stroke_count);
        begin();
        // Native hover is a compositing-only operation. The first overlay of
        // each full frame snapshots final Beauty + grid, before CAD strokes.
        // Later overlays restore that exact image, so old cage pixels cannot
        // accumulate and DLAA history/jitter are never recomputed by hover.
        if(!overlay_base_color){
            const auto hp=heap(D3D12_HEAP_TYPE_DEFAULT);
            const auto desc=texture_desc(width,height,DXGI_FORMAT_R8G8B8A8_UNORM,
                D3D12_RESOURCE_FLAG_NONE);
            check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&desc,
                D3D12_RESOURCE_STATE_COPY_DEST,nullptr,
                IID_PPV_ARGS(overlay_base_color.GetAddressOf())),"CreateOverlayBase");
            overlay_base_copy_source=false;
        }
        const auto transition_overlay=[&](ID3D12Resource* resource,
              D3D12_RESOURCE_STATES before,D3D12_RESOURCE_STATES after){
            D3D12_RESOURCE_BARRIER barrier{};
            barrier.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
            barrier.Transition.pResource=resource;
            barrier.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
            barrier.Transition.StateBefore=before;barrier.Transition.StateAfter=after;
            list->ResourceBarrier(1,&barrier);
        };
        if(overlay_base_valid){
            transition_overlay(color.Get(),D3D12_RESOURCE_STATE_RENDER_TARGET,
                D3D12_RESOURCE_STATE_COPY_DEST);
            list->CopyResource(color.Get(),overlay_base_color.Get());
            transition_overlay(color.Get(),D3D12_RESOURCE_STATE_COPY_DEST,
                D3D12_RESOURCE_STATE_RENDER_TARGET);
        }else{
            if(overlay_base_copy_source)
                transition_overlay(overlay_base_color.Get(),D3D12_RESOURCE_STATE_COPY_SOURCE,
                    D3D12_RESOURCE_STATE_COPY_DEST);
            transition_overlay(color.Get(),D3D12_RESOURCE_STATE_RENDER_TARGET,
                D3D12_RESOURCE_STATE_COPY_SOURCE);
            list->CopyResource(overlay_base_color.Get(),color.Get());
            transition_overlay(color.Get(),D3D12_RESOURCE_STATE_COPY_SOURCE,
                D3D12_RESOURCE_STATE_RENDER_TARGET);
            transition_overlay(overlay_base_color.Get(),D3D12_RESOURCE_STATE_COPY_DEST,
                D3D12_RESOURCE_STATE_COPY_SOURCE);
            overlay_base_valid=true;overlay_base_copy_source=true;
        }
        const D3D12_VIEWPORT vp{0,0,float(width),float(height),0,1};
        const D3D12_RECT sc{0,0,LONG(width),LONG(height)};
        list->RSSetViewports(1,&vp);list->RSSetScissorRects(1,&sc);
        const auto rtv=rtv_heap->GetCPUDescriptorHandleForHeapStart();
        const auto dsv=dsv_heap->GetCPUDescriptorHandleForHeapStart();
        list->OMSetRenderTargets(1,&rtv,FALSE,&dsv);
        list->SetGraphicsRootSignature(overlay_root.Get());
        list->IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        float matrix_row[16]{};rw_raster_math::column_to_row(last_camera.data(),matrix_row);
        // Stable order: depth-tested topology/bounds, then always-visible gizmo/guides.
        for(uint32_t pass=0;pass<2;++pass){
            list->SetPipelineState(overlay_pso[pass].Get());
            for(const auto& stroke:next){
                const uint32_t always=(stroke.flags & RW_OVERLAY_ALWAYS_VISIBLE)?1u:0u;
                if(always!=pass)continue;
                float constants[36]{};
                std::memcpy(constants,matrix_row,sizeof(matrix_row));
                std::memcpy(constants+16,stroke.start_xyz,sizeof(stroke.start_xyz));
                constants[19]=stroke.width_px;
                std::memcpy(constants+20,stroke.end_xyz,sizeof(stroke.end_xyz));
                constants[23]=float(stroke.flags);
                std::memcpy(constants+24,stroke.rgba,sizeof(stroke.rgba));
                std::memcpy(constants+28,stroke.start_px,sizeof(stroke.start_px));
                std::memcpy(constants+30,stroke.end_px,sizeof(stroke.end_px));
                constants[32]=float(width);constants[33]=float(height);
                constants[34]=12.0f;
                list->SetGraphicsRoot32BitConstants(0,36,constants,0);
                list->DrawInstanced(6,1,0,0);
            }
        }
        submit();
        overlay_strokes.swap(next);overlay_revision=req.overlay_revision;
        ++frame_sequence;
    }
    rw_raster_overlay::Hit hit_overlay(const RwRasterOverlayHitRequestV1& req) const {
        if(!frame_ready||req.reserved||!std::isfinite(req.x_px)||
           !std::isfinite(req.y_px)||!std::isfinite(req.tolerance_px)||
           req.tolerance_px<0||req.tolerance_px>24||
           req.overlay_revision!=overlay_revision||overlay_revision==0)
            throw std::runtime_error("RW_RASTER_OVERLAY_HIT_STALE_OR_INVALID");
        return rw_raster_overlay::hit(overlay_strokes.data(),
            static_cast<uint32_t>(overlay_strokes.size()),last_camera.data(),
            width,height,{req.x_px,req.y_px},req.tolerance_px);
    }
    void export_frame(RwRasterFrameLeaseV1& info) {
        if(!frame_ready||!color)throw std::runtime_error("RW_RASTER_EXPORT_NO_FRAME");
        if(leases.size()>=3)throw std::runtime_error("RW_RASTER_EXPORT_LEASE_BUDGET");
        auto lease=std::make_unique<FrameLease>();
        const auto hp=heap(D3D12_HEAP_TYPE_DEFAULT);
        const auto desc=texture_desc(width,height,DXGI_FORMAT_R8G8B8A8_UNORM,
                                      D3D12_RESOURCE_FLAG_NONE);
        check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_SHARED,&desc,
              D3D12_RESOURCE_STATE_COPY_DEST,nullptr,IID_PPV_ARGS(lease->texture.GetAddressOf())),
              "CreateSharedFrameTexture");
        begin();
        D3D12_RESOURCE_BARRIER barrier{};barrier.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
        barrier.Transition.pResource=color.Get();
        barrier.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
        barrier.Transition.StateBefore=D3D12_RESOURCE_STATE_RENDER_TARGET;
        barrier.Transition.StateAfter=D3D12_RESOURCE_STATE_COPY_SOURCE;
        list->ResourceBarrier(1,&barrier);
        list->CopyResource(lease->texture.Get(),color.Get());
        std::swap(barrier.Transition.StateBefore,barrier.Transition.StateAfter);
        list->ResourceBarrier(1,&barrier);
        barrier.Transition.pResource=lease->texture.Get();
        barrier.Transition.StateBefore=D3D12_RESOURCE_STATE_COPY_DEST;
        // D3D12 cross-device handoff requires COMMON on the producer side.
        barrier.Transition.StateAfter=D3D12_RESOURCE_STATE_COMMON;
        list->ResourceBarrier(1,&barrier);
        submit(); // completed fence covers the snapshot and is shared with consumer.
        check(device->CreateSharedHandle(lease->texture.Get(),nullptr,GENERIC_ALL,
               nullptr,&lease->texture_handle),"CreateSharedTextureHandle");
        check(device->CreateSharedHandle(fence.Get(),nullptr,GENERIC_ALL,
               nullptr,&lease->fence_handle),"CreateSharedFenceHandle");
        const LUID luid=device->GetAdapterLuid();
        info.width=width;info.height=height;info.dxgi_format=DXGI_FORMAT_R8G8B8A8_UNORM;
        info.completed_fence=completed_fence;info.frame_sequence=frame_sequence;
        info.scene_revision=scene_revision;
        info.adapter_luid=static_cast<int64_t>((uint64_t(uint32_t(luid.HighPart))<<32)|uint64_t(luid.LowPart));
        info.lease_id=next_lease++;
        info.texture_handle=reinterpret_cast<uint64_t>(lease->texture_handle);
        info.fence_handle=reinterpret_cast<uint64_t>(lease->fence_handle);
        leases.emplace(info.lease_id,std::move(lease));
        diag(info.diagnostic,"RW_RASTER_SHARED_GPU_FRAME_LEASE_READY_ZERO_READBACK");
    }
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
    void read_gas_reflection_qa(uint64_t revision,uint64_t draw_fence,uint32_t* target,uint64_t words){
        const auto total=gas_reflection_aov_bytes;
        if(!gas_reflection_aov_enabled()||!frame_ready||!draw_fence||draw_fence!=gas_qa_primary_fence||revision!=scene_revision||
           gas_qa_frame_sequence!=frame_sequence||!gas_qa_coat_guides||gas_recording_uncertain||recording_transaction.in_flight()||command_list_recording||
           gas_qa_readback_pending||!gas_reflection_aov||!total||total!=rw_gas_reflection_aov::byte_count(width,height)||
           gas_reflection_aov_capacity!=total||!target||words!=total/sizeof(uint32_t)||
           fence->GetCompletedValue()==UINT64_MAX||fence->GetCompletedValue()<draw_fence||FAILED(device->GetDeviceRemovedReason()))throw std::runtime_error("RW_GAS_REFLECTION_AOV_SCOPE");
        const auto hp=heap(D3D12_HEAP_TYPE_READBACK);const auto desc=buffer_desc(total);
        check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&desc,D3D12_RESOURCE_STATE_COPY_DEST,nullptr,IID_PPV_ARGS(gas_qa_readback_pending.GetAddressOf())),"RW_GAS_REFLECTION_AOV_READBACK_ALLOC");
        try{
            begin();D3D12_RESOURCE_BARRIER barrier{};barrier.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
            barrier.Transition.pResource=gas_reflection_aov.Get();barrier.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
            barrier.Transition.StateBefore=D3D12_RESOURCE_STATE_UNORDERED_ACCESS;barrier.Transition.StateAfter=D3D12_RESOURCE_STATE_COPY_SOURCE;
            list->ResourceBarrier(1,&barrier);list->CopyBufferRegion(gas_qa_readback_pending.Get(),0,gas_reflection_aov.Get(),0,total);
            std::swap(barrier.Transition.StateBefore,barrier.Transition.StateAfter);list->ResourceBarrier(1,&barrier);submit();
            void* mapped=nullptr;D3D12_RANGE range{0,static_cast<SIZE_T>(total)};
            check(gas_qa_readback_pending->Map(0,&range,&mapped),"RW_GAS_REFLECTION_AOV_MAP");if(!mapped)throw std::runtime_error("RW_GAS_REFLECTION_AOV_NULL_MAP");
            std::memcpy(target,mapped,size_t(total));D3D12_RANGE empty{0,0};gas_qa_readback_pending->Unmap(0,&empty);gas_qa_readback_pending.Reset();
        }catch(...){
            if(!recording_transaction.in_flight()&&SUCCEEDED(discard_abandoned_recording()))gas_qa_readback_pending.Reset();else gas_recording_uncertain=true;
            gas_qa_primary_fence=0;gas_reflection_aov_bytes=0;throw;
        }
    }
    void read_gas_primary_qa(uint64_t revision,uint64_t draw_fence,uint32_t channel,uint16_t* target,uint64_t elements){
        wchar_t qa[2]{};
        if(GetEnvironmentVariableW(L"RW_GPU_GAS_QA_DIAGNOSTICS",qa,2u)!=1u||qa[0]!=L'1'||
           !frame_ready||!draw_fence||draw_fence!=gas_qa_primary_fence||revision!=scene_revision||
           gas_qa_frame_sequence!=frame_sequence||gas_recording_uncertain||
           recording_transaction.in_flight()||command_list_recording||gas_qa_readback_pending||
           channel>2u||(channel!=0u&&!gas_qa_coat_guides)||!target||uint64_t(width)*height>4ull*1024u*1024u)
            throw std::runtime_error("RW_GAS_PRIMARY_QA_SCOPE");
        ID3D12Resource* resource=channel==0u?beauty_normals.Get():channel==1u?gas_reflection_frames.Get():gas_reflection_weights.Get();
        const uint32_t components=channel==1u?4u:2u;
        if(!resource||elements!=uint64_t(width)*height*components)throw std::runtime_error("RW_GAS_PRIMARY_QA_EXTENT");
        const auto desc=resource->GetDesc();
        const auto format=channel==1u?DXGI_FORMAT_R16G16B16A16_FLOAT:DXGI_FORMAT_R16G16_FLOAT;
        if(desc.Format!=format||desc.Width!=width||desc.Height!=height||desc.SampleDesc.Count!=1u)throw std::runtime_error("RW_GAS_PRIMARY_QA_FORMAT");
        D3D12_PLACED_SUBRESOURCE_FOOTPRINT footprint{};UINT rows=0;UINT64 row_bytes=0,total=0;
        device->GetCopyableFootprints(&desc,0,1,0,&footprint,&rows,&row_bytes,&total);
        if(rows!=height||row_bytes!=uint64_t(width)*components*sizeof(uint16_t)||!total||total>64ull*1024u*1024u)throw std::runtime_error("RW_GAS_PRIMARY_QA_FOOTPRINT");
        const auto hp=heap(D3D12_HEAP_TYPE_READBACK);const auto staging_desc=buffer_desc(total);
        check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&staging_desc,D3D12_RESOURCE_STATE_COPY_DEST,nullptr,
            IID_PPV_ARGS(gas_qa_readback_pending.GetAddressOf())),"RW_GAS_PRIMARY_QA_CREATE");
        try{
            begin();D3D12_RESOURCE_BARRIER barrier{};barrier.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
            barrier.Transition.pResource=resource;barrier.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
            barrier.Transition.StateBefore=D3D12_RESOURCE_STATE_RENDER_TARGET;barrier.Transition.StateAfter=D3D12_RESOURCE_STATE_COPY_SOURCE;
            list->ResourceBarrier(1,&barrier);
            D3D12_TEXTURE_COPY_LOCATION source{};source.pResource=resource;source.Type=D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX;
            D3D12_TEXTURE_COPY_LOCATION dest{};dest.pResource=gas_qa_readback_pending.Get();dest.Type=D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT;dest.PlacedFootprint=footprint;
            list->CopyTextureRegion(&dest,0,0,0,&source,nullptr);std::swap(barrier.Transition.StateBefore,barrier.Transition.StateAfter);list->ResourceBarrier(1,&barrier);
            submit();void* mapped=nullptr;D3D12_RANGE range{0,static_cast<SIZE_T>(total)};
            check(gas_qa_readback_pending->Map(0,&range,&mapped),"RW_GAS_PRIMARY_QA_MAP");
            if(!mapped)throw std::runtime_error("RW_GAS_PRIMARY_QA_NULL_MAP");
            for(uint32_t y=0;y<height;++y)std::memcpy(target+size_t(y)*width*components,static_cast<const uint8_t*>(mapped)+uint64_t(y)*footprint.Footprint.RowPitch,size_t(row_bytes));
            D3D12_RANGE empty{0,0};gas_qa_readback_pending->Unmap(0,&empty);gas_qa_readback_pending.Reset();
        }catch(...){
            // Same fail-closed recording boundary as GAS resource staging.
            if(!recording_transaction.in_flight()&&SUCCEEDED(discard_abandoned_recording()))gas_qa_readback_pending.Reset();
            else gas_recording_uncertain=true;
            gas_qa_primary_fence=0;throw;
        }
    }
#endif
    void readback(uint8_t* target,uint64_t capacity){
        if(!frame_ready||!color||!target||capacity<uint64_t(width)*height*4)
            throw std::runtime_error("RW_RASTER_DEBUG_READBACK_INVALID");
        D3D12_PLACED_SUBRESOURCE_FOOTPRINT footprint{};
        UINT rows=0;UINT64 row_bytes=0,total=0;
        const auto desc=color->GetDesc();
        device->GetCopyableFootprints(&desc,0,1,0,&footprint,&rows,&row_bytes,&total);
        if(rows!=height||row_bytes!=uint64_t(width)*4)
            throw std::runtime_error("RW_RASTER_READBACK_FOOTPRINT_INVALID");
        const auto hp=heap(D3D12_HEAP_TYPE_READBACK);
        const auto staging_desc=buffer_desc(total);
        ComPtr<ID3D12Resource> staging;
        if(resident_preview_session){
            if(recording_transaction.in_flight())throw std::runtime_error("RW_MP_READBACK_FENCE_UNCERTAIN");
            if(!preview_readback||preview_readback_capacity<total){
                ComPtr<ID3D12Resource> next;check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&staging_desc,
                    D3D12_RESOURCE_STATE_COPY_DEST,nullptr,IID_PPV_ARGS(next.GetAddressOf())),"CreatePreviewReadback");
                preview_readback=std::move(next);preview_readback_capacity=total;
                rw_gpu_runtime_log::write("preview","[INFO] RW_MP_READBACK_ALLOC; bytes=%llu\n",(unsigned long long)total);
            }staging=preview_readback;
        }else check(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&staging_desc,
           D3D12_RESOURCE_STATE_COPY_DEST,nullptr,IID_PPV_ARGS(staging.GetAddressOf())),"CreateReadback");
        begin();
        D3D12_RESOURCE_BARRIER barrier{};
        barrier.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
        barrier.Transition.pResource=color.Get();
        barrier.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
        barrier.Transition.StateBefore=D3D12_RESOURCE_STATE_RENDER_TARGET;
        barrier.Transition.StateAfter=D3D12_RESOURCE_STATE_COPY_SOURCE;
        list->ResourceBarrier(1,&barrier);
        D3D12_TEXTURE_COPY_LOCATION source{};source.pResource=color.Get();
        source.Type=D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX;source.SubresourceIndex=0;
        D3D12_TEXTURE_COPY_LOCATION dest{};dest.pResource=staging.Get();
        dest.Type=D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT;dest.PlacedFootprint=footprint;
        list->CopyTextureRegion(&dest,0,0,0,&source,nullptr);
        std::swap(barrier.Transition.StateBefore,barrier.Transition.StateAfter);
        list->ResourceBarrier(1,&barrier);
        submit();
        void* mapped=nullptr;
        D3D12_RANGE range{0,static_cast<SIZE_T>(total)};
        check(staging->Map(0,&range,&mapped),"MapReadback");
        const auto* pixels=static_cast<const uint8_t*>(mapped);
        for(uint32_t y=0;y<height;++y)
            std::memcpy(target+uint64_t(y)*width*4,
                        pixels+uint64_t(y)*footprint.Footprint.RowPitch,
                        uint64_t(width)*4);
        D3D12_RANGE empty{0,0};staging->Unmap(0,&empty);
    }
};
std::mutex registry_mutex;
std::unordered_map<uint64_t,std::shared_ptr<Session>> sessions;
std::atomic<uint64_t> next_session{1};
std::shared_ptr<Session> get_session(uint64_t id){
    std::lock_guard<std::mutex> lock(registry_mutex);
    auto it=sessions.find(id);return it==sessions.end()?nullptr:it->second;
}
}
RW_RASTER_API uint32_t rw_gpu_raster_abi_version() noexcept {return RW_RASTER_ABI_V1;}
RW_RASTER_API int32_t rw_gpu_raster_probe_v1(RwRasterProbeV1* out) noexcept {
    if(!out||out->size!=sizeof(*out))return -1;
    std::memset(out,0,sizeof(*out));out->size=sizeof(*out);out->abi_version=RW_RASTER_ABI_V1;
    try{
        auto dev=create_hardware_device();
        out->capabilities=kCapabilities;out->hardware_available=1;
        diag(out->diagnostic,"RW_RASTER_D3D12_HARDWARE_AVAILABLE");return 0;
    }catch(const std::exception& e){diag(out->diagnostic,e.what());return -2;}
}
static int32_t open_raster_session(const wchar_t* shader_directory,
                                  RwRasterSessionInfoV1* out, bool inherit_rt_opt_ins) noexcept {
    if(!out||out->size!=sizeof(*out)||!shader_directory||!shader_directory[0])return -1;
    std::memset(out,0,sizeof(*out));out->size=sizeof(*out);out->abi_version=RW_RASTER_ABI_V1;
    try{
        auto session=std::make_shared<Session>();session->resident_preview_session=!inherit_rt_opt_ins;session->init(fs::path(shader_directory),inherit_rt_opt_ins);
        const uint64_t id=next_session.fetch_add(1);
        session->diagnostic_session_id=id;
        {
            std::lock_guard<std::mutex> lock(registry_mutex);
            if(sessions.size()>=2)throw std::runtime_error("RW_RASTER_SESSION_BUDGET");
            sessions.emplace(id,std::move(session));
        }
        out->session=id;out->capabilities=kCapabilities;
        diag(out->diagnostic,"RW_RASTER_D3D12_SESSION_OPEN");return 0;
    }catch(const std::exception& e){out->status=-2;diag(out->diagnostic,e.what());return -2;}
}
RW_RASTER_API int32_t rw_gpu_raster_open_v1(const wchar_t* shader_directory,
                                            RwRasterSessionInfoV1* out) noexcept {
    return open_raster_session(shader_directory,out,true);
}
// Material preview is an explicit Raster consumer, not a viewport RT session.
// Same renderer, registry, limits and packet; never mutate process environment.
RW_RASTER_API int32_t rw_gpu_raster_open_material_preview_v1(const wchar_t* shader_directory,
                                            RwRasterSessionInfoV1* out) noexcept {
    return open_raster_session(shader_directory,out,false);
}
// TX.5B.1: private explicit pre-first-frame upload proof.
RW_RASTER_API int32_t rw_gpu_raster_artifact_upload_v1(uint64_t id,
    const rw_artifact_ffi::Request* request,rw_artifact_ffi::Receipt* out) noexcept {
    if(!out||out->size!=sizeof(*out))return -1;
    std::memset(out,0,sizeof(*out));out->size=sizeof(*out);out->abi=rw_artifact_ffi::version;
    if(!request||!rw_artifact_ffi::admit(*request)){out->status=-1;diag(out->diagnostic,"RW_TX_FFI_INVALID_REQUEST");return -1;}
    try {
        auto session=get_session(id);
        if(!session){out->status=-3;diag(out->diagnostic,"RW_RASTER_SESSION_MISSING");return -3;}
        std::lock_guard<std::mutex> lock(session->mutex);
        session->artifact_upload_proof(*request,*out);
        diag(out->diagnostic,"RW_TX_FFI_FENCED");return 0;
    } catch(const std::exception& e){out->status=-2;diag(out->diagnostic,e.what());return -2;}
    catch(...){out->status=-2;diag(out->diagnostic,"RW_TX_FFI_UNKNOWN_ERROR");return -2;}
}
// C2B0: native GPU ownership stays entirely inside the existing raster
// session. The RTAS prepare path records into the same command list and uses
// the same queue/fence. A failed opt-in prepare never publishes a new RT scene.
RW_RASTER_API int32_t rw_gpu_raster_unified_rt_probe_v1(uint64_t id,
    RwRasterUnifiedRtInfoV1* out) noexcept {
    if(!out||out->size!=sizeof(*out))return -1;
    std::memset(out,0,sizeof(*out));out->size=sizeof(*out);
    out->abi_version=RW_RASTER_UNIFIED_RT_ABI_V1;
    auto session=get_session(id);
    if(!session){out->status=-3;diag(out->diagnostic,"RW_RT_SESSION_MISSING");return -3;}
    std::lock_guard<std::mutex> lock(session->mutex);
    out->dxr_tier=session->unified_rt.tier();
    out->adapter_luid=session->unified_rt.luid();
    out->same_device_queue=1; // initialization rejects distinct COM identities
    if(!session->unified_rt.supported()){
        out->status=1;diag(out->diagnostic,"RW_RT_NOT_AVAILABLE_ON_CURRENT_RASTER_ADAPTER");return 1;
    }
    diag(out->diagnostic,"RW_RT_SAME_DEVICE_AND_QUEUE_READY");return 0;
}
RW_RASTER_API int32_t rw_gpu_raster_unified_rt_prepare_v1(uint64_t id,
    const RwRasterDrawRequestV1* scene,RwRasterUnifiedRtInfoV1* out) noexcept {
    if(!out||out->size!=sizeof(*out)||!scene||scene->size!=sizeof(*scene)||
       scene->abi_version!=RW_RASTER_ABI_V1)return -1;
    std::memset(out,0,sizeof(*out));out->size=sizeof(*out);
    out->abi_version=RW_RASTER_UNIFIED_RT_ABI_V1;
    auto session=get_session(id);
    if(!session){out->status=-3;diag(out->diagnostic,"RW_RT_SESSION_MISSING");return -3;}
    try{
        std::lock_guard<std::mutex> lock(session->mutex);
        out->dxr_tier=session->unified_rt.tier();
        out->adapter_luid=session->unified_rt.luid();
        out->same_device_queue=1;
        if(!session->unified_rt.supported()){
            out->status=1;diag(out->diagnostic,"RW_RT_NOT_AVAILABLE_ON_CURRENT_RASTER_ADAPTER");return 1;
        }
        // All RT work is opt-in; never adds AS builds to MSAA/AO/shadow/SSR frames.
        session->begin();
        try {
            auto& staging=session->rt_pending_stage;
            staging.reset();
            staging.emplace(session->unified_rt.record(session->list.Get(),*scene));
            if(staging->gpu_work){
                session->submit(); // same raster queue/fence; waits for all AS work
            }else{
                // Identical geometry+instances: no build, no GPU submission.
                session->close_recording("RW_RT_NOOP_CLOSE_LIST");
            }
            session->unified_rt.commit(std::move(staging->scene));staging.reset();
        } catch (...) {
            // Abandoned recording must not poison the next raster draw.
            // Close is harmless if submit() already closed the list.
            (void)session->discard_abandoned_recording();
            throw;
        }
        const auto& prepared=session->unified_rt.current();
        out->prepared_blas_count=prepared.mesh_count;
        out->prepared_instance_count=prepared.instance_count;
        out->scene_revision=prepared.source_revision;
        out->allocated_bytes=prepared.committed_bytes;
        out->completed_fence=session->completed_fence;
        diag(out->diagnostic,"RW_RT_CACHED_BLAS_TLAS_ON_RASTER_QUEUE");
        return 0;
    }catch(const std::exception& e){out->status=-2;diag(out->diagnostic,e.what());return -2;}
    catch(...){out->status=-2;diag(out->diagnostic,"RW_RT_UNEXPECTED_FAILURE");return -2;}
}
// C2B1B: read-only cache telemetry, no GPU work or framebuffer readback.
RW_RASTER_API int32_t rw_gpu_raster_unified_rt_cache_stats_v1(uint64_t id,
    RwRasterUnifiedRtCacheStatsV1* out) noexcept {
    if(!out||out->size!=sizeof(*out))return -1;
    std::memset(out,0,sizeof(*out));out->size=sizeof(*out);
    out->abi_version=RW_RASTER_UNIFIED_RT_CACHE_ABI_V1;
    auto session=get_session(id);
    if(!session){out->status=-3;diag(out->diagnostic,"RW_RT_CACHE_SESSION_MISSING");return -3;}
    std::lock_guard<std::mutex> lock(session->mutex);
    if(!session->unified_rt.supported()){
        out->status=1;diag(out->diagnostic,"RW_RT_CACHE_DXR_UNSUPPORTED");return 1;
    }
    const auto& committed=session->unified_rt.current();
    out->scene_revision=committed.source_revision;
    out->completed_fence=session->completed_fence;
    out->resident_gpu_bytes=committed.committed_bytes+session->unified_rt.retired_bytes();
    out->blas_built=committed.built_blas;
    out->blas_reused=committed.reused_blas;
    out->tlas_action=committed.tlas_action;
    diag(out->diagnostic,"RW_RT_CACHE_COMMITTED_AFTER_FENCE");
    return 0;
}
// C2B1: true offscreen-capable RayQuery using previously committed TLAS.
// Uses ONLY the raster Session command queue/fence and one tiny QA readback.
RW_RASTER_API int32_t rw_gpu_raster_unified_rt_trace_v1(uint64_t id,
    const RwRasterUnifiedRayRequestV1* ray,RwRasterUnifiedRayResultV1* out) noexcept {
    if(!ray||!out||out->size!=sizeof(*out)||ray->size!=sizeof(*ray)||
       ray->abi_version!=RW_RASTER_UNIFIED_RAY_ABI_V1||ray->reserved!=0)return -1;
    std::memset(out,0,sizeof(*out));out->size=sizeof(*out);
    out->abi_version=RW_RASTER_UNIFIED_RAY_ABI_V1;
    auto session=get_session(id);
    if(!session){out->status=-3;diag(out->diagnostic,"RW_RAY_SESSION_MISSING");return -3;}
    try{
        std::lock_guard<std::mutex> lock(session->mutex);
        if(!session->unified_ray.available()){
            out->status=1;diag(out->diagnostic,"RW_RAY_INLINE_DXR_TIER_1_1_REQUIRED");return 1;
        }
        const auto& prepared=session->unified_rt.current();
        if(!prepared.tlas||!ray->scene_revision||ray->scene_revision!=prepared.source_revision)
            throw std::runtime_error("RW_RAY_SCENE_REVISION_UNPREPARED");
        float len2=0.f;
        for(int axis=0;axis<3;++axis){
            if(!std::isfinite(ray->origin_xyz[axis])||!std::isfinite(ray->direction_xyz[axis]))
                throw std::runtime_error("RW_RAY_NONFINITE");
            len2+=ray->direction_xyz[axis]*ray->direction_xyz[axis];
        }
        if(!std::isfinite(len2)||len2<0.999f||len2>1.001f||
           !std::isfinite(ray->t_min)||!std::isfinite(ray->t_max)||
           ray->t_min<0.f||ray->t_max<=ray->t_min||ray->t_max>100000.f)
            throw std::runtime_error("RW_RAY_RANGE_OR_DIRECTION_INVALID");
        session->begin();
        rw_raster_unified_ray::PendingResult pending;
        try {
            pending=session->unified_ray.record(session->device.Get(),session->list.Get(),
                prepared.tlas.Get(),*ray);
            session->submit(); // existing same queue and fence, never a second GPU renderer
        }catch(...){(void)session->discard_abandoned_recording();throw;}
        rw_raster_unified_ray::RayQuery::read(pending,*out);
        out->scene_revision=prepared.source_revision;
        out->completed_fence=session->completed_fence;
        diag(out->diagnostic,out->hit?"RW_RAY_HARDWARE_TRIANGLE_HIT":"RW_RAY_HARDWARE_MISS");
        return 0;
    }catch(const std::exception& e){out->status=-2;diag(out->diagnostic,e.what());return -2;}
    catch(...){out->status=-2;diag(out->diagnostic,"RW_RAY_UNEXPECTED_FAILURE");return -2;}
}
// R8-RC70: read-only Streamline SDK/device handshake diagnostics.
// This is NOT a capability claim for a functional DLAA output image.
RW_RASTER_API int32_t rw_gpu_raster_nvidia_status_v1(uint64_t id,
    RwRasterNvidiaStatusV1* out) noexcept {
    if(!out||out->size!=sizeof(*out))return -1;
    auto session=get_session(id);if(!session)return -3;
    std::lock_guard<std::mutex> lock(session->mutex);
    const auto& src=session->nvidia_streamline.status();
    std::memset(out,0,sizeof(*out));out->size=sizeof(*out);
    out->abi_version=RW_RASTER_NVIDIA_STATUS_ABI_V1;
    out->sdk_compiled=src.compiled;out->requested=src.requested;
    out->dll_loaded=src.loaded;out->initialized=src.initialized;
    out->device_bound=src.device_bound;out->dlss_supported=src.dlss_supported;
    out->dlss_evaluated=src.dlss_evaluated;out->sdk_result=src.sdk_result;
    diag(out->diagnostic,src.detail);
    return 0;
}
RW_RASTER_API int32_t rw_gpu_raster_temporal_stage_v1(uint64_t id,
    const RwRasterDrawRequestV1* draw,const RwRasterTemporalFrameV1* frame) noexcept {
    if(!draw||!frame||draw->size!=sizeof(*draw)||draw->abi_version!=RW_RASTER_ABI_V1)
        return -1;
    auto session=get_session(id);if(!session)return -3;
    try{
        std::lock_guard<std::mutex> lock(session->mutex);
        auto owned=rw_raster_temporal_metadata::validate_and_copy(*draw,*frame);
        if(session->staged_temporal)return -2; // no silent overwritten packet
        session->staged_temporal=std::move(owned);
        return 0;
    }catch(...){return -2;}
}
RW_RASTER_API int32_t rw_gpu_raster_dlaa_camera_stage_v1(uint64_t id,
    const RwRasterDrawRequestV1* draw,const RwRasterDlaaCameraV1* camera) noexcept {
    if(!draw||!camera||draw->size!=sizeof(*draw)||
       draw->abi_version!=RW_RASTER_ABI_V1)return -1;
    auto session=get_session(id);if(!session)return -3;
    std::lock_guard<std::mutex> lock(session->mutex);
    // No cost or new failure route for a default non-NVIDIA viewport.
    if(!session->nvidia_dlaa_requested)return 0;
    if(session->staged_dlaa_camera)return -2;
    try{
        session->staged_dlaa_camera=rw_raster_nvidia::validated_camera(*draw,*camera);
        return 0;
    }catch(const std::exception& e){
        if(!session->dlaa_camera_failure_logged){
            std::fprintf(stderr,"[WARN] RW08_RC72_DLAA_CAMERA; result=%s; sdkEvaluated=0\n",e.what());
            session->dlaa_camera_failure_logged=true;
        }
        session->staged_dlaa_camera.reset();return -2;
    }
}
RW_RASTER_API int32_t rw_gpu_raster_temporal_discard_v1(uint64_t id) noexcept {
    auto session=get_session(id);if(!session)return -3;
    std::lock_guard<std::mutex> lock(session->mutex);
    session->staged_temporal.reset();session->prepared_temporal.reset();session->prepared_velocity.reset();
    session->staged_dlaa_camera.reset();session->prepared_dlaa_camera.reset();
    return 0;
}
RW_RASTER_API int32_t rw_gpu_raster_temporal_history_settle_v1(uint64_t id,
    uint32_t accepted,uint64_t host_sequence,uint64_t viewport_epoch,
    uint64_t scene_revision,uint64_t frame_sequence,uint64_t completed_fence,
    uint32_t w,uint32_t h,uint32_t mode) noexcept {
    if(accepted>1u)return -1;
    auto session=get_session(id);if(!session)return -3;
    std::lock_guard<std::mutex> lock(session->mutex);
    rw_raster_temporal_history::Identity r{};
    r.host_sequence=host_sequence;r.viewport_epoch=viewport_epoch;
    r.scene_revision=scene_revision;r.frame_sequence=frame_sequence;
    r.completed_fence=completed_fence;r.width=w;r.height=h;r.mode=mode;
    return session->settle_temporal_history(accepted!=0u,r);
}
RW_RASTER_API int32_t rw_gpu_raster_temporal_history_reset_v1(uint64_t id,
    uint64_t host_sequence) noexcept {
    auto session=get_session(id);if(!session)return -3;
    std::lock_guard<std::mutex> lock(session->mutex);
    if(!session->aa1_history)return 0;
    // Nothing to discard after a technical/legacy frame; otherwise enforce
    // exact accepted sequence so a late reset cannot delete a newer history.
    if(!session->history_ledger.accepted() && !session->history_ledger.pending()){
        session->accepted_history.populated=false;return 0;
    }
    if(!session->history_ledger.invalidate_accepted(host_sequence))return -2;
    session->accepted_history.populated=false;return 0;
}
RW_RASTER_API int32_t rw_gpu_raster_draw_v1(uint64_t id,
                                           const RwRasterDrawRequestV1* request,
                                           RwRasterDrawInfoV1* out) noexcept {
    if(!request||request->size!=sizeof(*request)||request->abi_version!=RW_RASTER_ABI_V1||
       !out||out->size!=sizeof(*out))return -1;
    std::memset(out,0,sizeof(*out));out->size=sizeof(*out);out->abi_version=RW_RASTER_ABI_V1;
    auto session=get_session(id);
    if(!session){out->status=-3;diag(out->diagnostic,"RW_RASTER_SESSION_MISSING");return -3;}
    try{
        std::lock_guard<std::mutex> lock(session->mutex);
        session->draw(*request,*out);
        return 0;
    }catch(const std::exception& e){
        {std::lock_guard<std::mutex> lock(session->mutex);session->temporal_camera.reset();
         session->staged_temporal.reset();session->prepared_temporal.reset();session->prepared_velocity.reset();
    session->staged_dlaa_camera.reset();session->prepared_dlaa_camera.reset();session->reset_temporal_history();}
        out->status=-2;diag(out->diagnostic,e.what());return -2;}
}
static int32_t draw_beauty_sample(uint64_t id,
    const RwRasterDrawRequestV1* request,
    const RwRasterBeautyRequestV1* beauty,
    RwRasterDrawInfoV1* out,bool finalReference,bool finalAdaptive=false,const RwRasterMaterialSetV7* textures=nullptr,const RwAuthoredUvSetV1* uv=nullptr,const uint64_t* uv_uids=nullptr,const RwAuthoredFrameSetV1* frames=nullptr,const RwRasterMaterialSetV8* axes=nullptr,const rw_typed_preview::Request* typed=nullptr,const rw_compiled_material::Request* compiled=nullptr,uint64_t resident_token=0,bool final_resident_scope=false,const RwRasterRegionalUniformV1* regional=nullptr,const GasDrawContext* gas=nullptr) noexcept {
    if(!request||request->size!=sizeof(*request)||request->abi_version!=RW_RASTER_ABI_V1||
       (uv?!rw_authored_uv_route::admits(request->mode,beauty!=nullptr,textures!=nullptr||compiled!=nullptr,finalReference):
           (request->mode!=RW_RASTER_MODE_BEAUTY||!beauty))||
       (beauty&&!rw_raster_beauty_header_compatible(beauty))||
       !out||out->size!=sizeof(*out))return -1;
    std::memset(out,0,sizeof(*out));out->size=sizeof(*out);out->abi_version=RW_RASTER_ABI_V1;
    auto session=get_session(id);
    if(!session){out->status=-3;diag(out->diagnostic,"RW_RASTER_SESSION_MISSING");return -3;}
    try{
        std::lock_guard<std::mutex> lock(session->mutex);
        session->draw(*request,*out,beauty,finalReference,finalAdaptive,textures,uv,uv_uids,frames,axes,typed,compiled,resident_token,final_resident_scope,regional,gas);return 0;
    }catch(const std::exception& e){
        rw_gpu_runtime_log::write("raster","[ERROR] RW_GPU_BEAUTY_DRAW_FAILED; %s\n",e.what());
        {std::lock_guard<std::mutex> lock(session->mutex);
         session->compiled_resident_token=0;
         if(gas){if(!session->gas_recording_uncertain){const HRESULT discarded=session->discard_abandoned_recording();
             session->gas_recording_uncertain=FAILED(discarded)||session->recording_transaction.in_flight();
             if(!session->gas_recording_uncertain)session->gas_frame.reset();}}
         else if(session->rr_recording_started||textures||frames)(void)session->discard_abandoned_recording();
         else if(typed||compiled||regional)(void)session->discard_abandoned_recording();
         // Also terminate a request if Beauty failed before its RR recording began.
         session->rr_capture.abort("FAILED_BEAUTY_DRAW");
         session->temporal_camera.reset();
         session->staged_temporal.reset();session->prepared_temporal.reset();session->prepared_velocity.reset();
    session->staged_dlaa_camera.reset();session->prepared_dlaa_camera.reset();session->reset_temporal_history();}
        out->status=-2;diag(out->diagnostic,e.what());return -2;}
}
RW_RASTER_API int32_t rw_gpu_raster_draw_beauty_v1(uint64_t id,const RwRasterDrawRequestV1* r,const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out) noexcept {return draw_beauty_sample(id,r,b,out,false);}
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
// Matched private candidate only. Native capture owns the exact sealed bank
// once per scene transaction; workers borrow it through the opaque handle.
RW_RASTER_API int32_t rw_gpu_raster_capture_gas_workbench_v1(const RwRasterDrawRequestV1* draw,
 const RwRasterRegionalUniformV1* regional,const rw_compiled_material::Request* packet,
 const uint32_t* words,size_t word_count,const uint8_t* digest,const char* const* instance_uids,const char* const* mesh_uids,void** out) noexcept {
 if(!out)return -1;*out=nullptr;
 try{
    rw_gas_execution::require(draw&&draw->size==sizeof(*draw)&&draw->abi_version==RW_RASTER_ABI_V1&&draw->meshes&&draw->instances&&
        draw->mesh_count&&draw->mesh_count<=4096u&&draw->instance_count&&draw->instance_count<=20000u&&
        regional&&regional->size==sizeof(*regional)&&regional->abi_version==RW_RASTER_REGIONAL_UNIFORM_ABI_V1&&
        regional->instance_count==draw->instance_count&&regional->instances&&regional->spans&&regional->span_count&&regional->span_count<=65536u&&
        regional->owners&&packet&&packet->instance_count==regional->owner_count&&words&&word_count>=8u&&word_count<=4u*1024u*1024u&&digest&&instance_uids&&mesh_uids);
    auto owned=std::make_unique<GasDrawContext>();auto& gas=*owned;gas.pin.revision=draw->scene_revision;std::memcpy(gas.pin.context.data(),digest,32u);
    gas.rows.assign(regional->instances,regional->instances+regional->instance_count);
    gas.spans.assign(regional->spans,regional->spans+regional->span_count);
    rw_immutable_scene_payload::Counters counters{};uint64_t total=0;
    for(uint32_t i=0;i<draw->mesh_count;++i){const auto& m=draw->meshes[i];const uint64_t bytes=12ull*m.vertex_count+4ull*m.index_count;
        rw_gas_execution::require(m.positions_xyz&&m.indices&&m.vertex_count&&m.index_count&&bytes<=128ull*1024u*1024u-total&&mesh_uids[i]);total+=bytes;
        gas.geometry.push_back(rw_immutable_scene_payload::Mesh::capture(m.positions_xyz,size_t(m.vertex_count)*3u,m.indices,m.index_count,nullptr,counters));gas.mesh_uids.emplace_back(mesh_uids[i]);}
    for(uint32_t i=0;i<draw->instance_count;++i){rw_gas_execution::require(instance_uids[i]!=nullptr);gas.instance_uids.emplace_back(instance_uids[i]);}
    gas.source=rw_gas_execution::Snapshot::capture_native_indexed(std::vector<uint32_t>(words,words+word_count),*packet,gas.rows,gas.spans,gas.geometry,gas.pin,*draw,gas.instance_uids,gas.mesh_uids);
    const auto& bank=gas.source->indexed();
    for(uint32_t i=0;i<regional->owner_count;++i){std::array<float,4> emission{};
        rw_gas_execution::require(rw_property_index::uniform_value(bank.data(),bank.size(),i,rw_property_index::legacy_emission_color,emission)&&emission==std::array<float,4>{}&&regional->owners[i].reserved==0.f&&rw_property_index::target_opaque_context_admitted(bank.data(),bank.size(),i,true));
    }
    *out=owned.release();return 0;
 }catch(const std::exception& e){rw_gpu_runtime_log::write("raster","[ERROR] RW_GAS_SCENE_CAPTURE: %.120s\n",e.what());return -2;}catch(...){return -2;}
}
// Engineering diagnostic only; not declared in the public/native SDK ABI.
RW_RASTER_API int32_t rw_gpu_raster_read_gas_primary_workbench_v1(uint64_t id,uint64_t revision,uint64_t draw_fence,uint32_t channel,uint16_t* target,uint64_t elements) noexcept {
 auto session=get_session(id);if(!session)return -3;
 try{std::lock_guard<std::mutex> lock(session->mutex);session->read_gas_primary_qa(revision,draw_fence,channel,target,elements);return 0;}
 catch(const std::exception& e){std::fprintf(stderr,"[GAS PRIMARY QA] %s\n",e.what());return -2;}catch(...){return -2;}
}
// Private actual Reflection hit witness; no SDK or UI surface.
RW_RASTER_API int32_t rw_gpu_raster_read_gas_reflection_workbench_v1(uint64_t id,uint64_t revision,uint64_t draw_fence,uint32_t* target,uint64_t words) noexcept {
 auto session=get_session(id);if(!session)return -3;
 try{std::lock_guard<std::mutex> lock(session->mutex);session->read_gas_reflection_qa(revision,draw_fence,target,words);return 0;}
 catch(const std::exception& e){std::fprintf(stderr,"[GAS REFLECTION AOV] %s\n",e.what());return -2;}catch(...){return -2;}
}
RW_RASTER_API void rw_gpu_raster_release_gas_workbench_v1(void* handle) noexcept {delete static_cast<GasDrawContext*>(handle);}
RW_RASTER_API int32_t rw_gpu_raster_draw_captured_gas_workbench_v1(uint64_t id,const RwRasterDrawRequestV1* draw,
 const RwRasterBeautyRequestV1* beauty,RwRasterDrawInfoV1* out,const RwRasterRegionalUniformV1* regional,
 const void* handle,const RwAuthoredUvSetV1* uv,const uint64_t* uv_uids,const RwAuthoredFrameSetV1* frames) noexcept {
 if(!out||out->size!=sizeof(*out)||!handle)return -1;
 const auto& gas=*static_cast<const GasDrawContext*>(handle);
 return draw_beauty_sample(id,draw,beauty,out,false,false,nullptr,uv,uv_uids,frames,nullptr,nullptr,nullptr,0,false,regional,&gas);
}
// Exclusive FINAL worker uses the same captured context, never a new graph resolution.
RW_RASTER_API int32_t rw_gpu_raster_final_captured_gas_workbench_v1(uint64_t id,const RwRasterDrawRequestV1* draw,
 const RwRasterBeautyRequestV1* beauty,RwRasterDrawInfoV1* out,const RwRasterRegionalUniformV1* regional,
 const void* handle,const RwAuthoredUvSetV1* uv,const uint64_t* uv_uids,const RwAuthoredFrameSetV1* frames) noexcept {
 if(!out||out->size!=sizeof(*out)||!handle)return -1;
 const auto& gas=*static_cast<const GasDrawContext*>(handle);
 return draw_beauty_sample(id,draw,beauty,out,true,false,nullptr,uv,uv_uids,frames,nullptr,nullptr,nullptr,0,false,regional,&gas);
}
RW_RASTER_API int32_t rw_gpu_raster_final_captured_gas_workbench_v2(uint64_t id,const RwRasterDrawRequestV1* draw,
 const RwRasterBeautyRequestV1* beauty,RwRasterDrawInfoV1* out,const RwRasterRegionalUniformV1* regional,
 const void* handle,const RwAuthoredUvSetV1* uv,const uint64_t* uv_uids,const RwAuthoredFrameSetV1* frames,uint32_t adaptive) noexcept {
 if(!out||out->size!=sizeof(*out)||!handle||adaptive>1u)return -1;
 const auto& gas=*static_cast<const GasDrawContext*>(handle);
 return draw_beauty_sample(id,draw,beauty,out,true,adaptive!=0u,nullptr,uv,uv_uids,frames,nullptr,nullptr,nullptr,0,false,regional,&gas);
}
RW_RASTER_API int32_t rw_gpu_raster_draw_gas_workbench_v2(uint64_t id,const RwRasterDrawRequestV1* draw,
 const RwRasterBeautyRequestV1* beauty,RwRasterDrawInfoV1* out,const RwRasterRegionalUniformV1* regional,
 const rw_compiled_material::Request* packet,const uint32_t* words,size_t word_count,const uint8_t* digest,
 const char* const* instance_uids,const char* const* mesh_uids,
 const RwAuthoredUvSetV1* uv,const uint64_t* uv_uids,const RwAuthoredFrameSetV1* frames) noexcept {
 if(!out||out->size!=sizeof(*out))return -1;
 void* handle=nullptr;const auto rc=rw_gpu_raster_capture_gas_workbench_v1(draw,regional,packet,words,word_count,digest,instance_uids,mesh_uids,&handle);
 if(rc!=0){std::memset(out,0,sizeof(*out));out->size=sizeof(*out);out->abi_version=RW_RASTER_ABI_V1;out->status=rc;diag(out->diagnostic,"RW_GAS_SCENE_CAPTURE");return rc;}
 const std::unique_ptr<GasDrawContext> owned(static_cast<GasDrawContext*>(handle));
 return rw_gpu_raster_draw_captured_gas_workbench_v1(id,draw,beauty,out,regional,owned.get(),uv,uv_uids,frames);
}
#endif
RW_RASTER_API int32_t rw_gpu_raster_draw_regional_uniform_v1(uint64_t id,const RwRasterDrawRequestV1* r,
 const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const RwRasterRegionalUniformV1* regional) noexcept {
 if(!regional||regional->size!=sizeof(*regional)||regional->abi_version!=RW_RASTER_REGIONAL_UNIFORM_ABI_V1)return -1;
 return draw_beauty_sample(id,r,b,out,false,false,nullptr,nullptr,nullptr,nullptr,nullptr,nullptr,nullptr,0,false,regional);
}
RW_RASTER_API int32_t rw_gpu_raster_draw_beauty_textured_v7(uint64_t id,const RwRasterDrawRequestV1* r,const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const RwRasterMaterialSetV7* textures) noexcept {
    if(!r||!textures||!rw_base_color::valid(*textures,r->instance_count))return -1;
    return draw_beauty_sample(id,r,b,out,false,false,textures);
}
RW_RASTER_API int32_t rw_gpu_raster_draw_beauty_textured_v6(uint64_t id,const RwRasterDrawRequestV1* r,const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const RwRasterMaterialSetV6* textures) noexcept {
    if(!r||!textures||!rw_base_color::valid(*textures,r->instance_count))return -1;
    try{std::vector<RwRasterMaterialInstanceV7> storage;const auto upgraded=rw_base_color::upgrade(*textures,storage);return rw_gpu_raster_draw_beauty_textured_v7(id,r,b,out,&upgraded);}catch(...){return -2;}
}
RW_RASTER_API int32_t rw_gpu_raster_draw_beauty_textured_v2(uint64_t id,const RwRasterDrawRequestV1* r,const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const RwRasterMaterialSetV2* textures) noexcept {
    if(!r||!textures||!rw_base_color::valid(*textures,r->instance_count))return -1;
    try{std::vector<RwRasterMaterialInstanceV3> storage;const auto upgraded=rw_base_color::upgrade(*textures,storage);
        return rw_gpu_raster_draw_beauty_textured_v3(id,r,b,out,&upgraded);
    }catch(...){return -2;}
}
RW_RASTER_API int32_t rw_gpu_raster_draw_beauty_textured_v1(uint64_t id,const RwRasterDrawRequestV1* r,const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const RwRasterBaseColorSetV1* textures) noexcept {
    if(!r||!textures||!rw_base_color::valid(*textures,r->instance_count))return -1;
    try{std::vector<RwRasterMaterialInstanceV2> storage;const auto upgraded=rw_base_color::upgrade(*textures,storage);
        return rw_gpu_raster_draw_beauty_textured_v2(id,r,b,out,&upgraded);
    }catch(...){return -2;}
}
RW_RASTER_API int32_t rw_gpu_raster_draw_final_sample_v1(uint64_t id,const RwRasterDrawRequestV1* r,const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out) noexcept {return draw_beauty_sample(id,r,b,out,true);}
RW_RASTER_API int32_t rw_gpu_raster_draw_final_sample_v2(uint64_t id,const RwRasterDrawRequestV1* r,const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,uint32_t adaptive) noexcept {if(adaptive>1u)return -1;return draw_beauty_sample(id,r,b,out,true,adaptive!=0u);}
RW_RASTER_API int32_t rw_gpu_raster_draw_final_textured_v7(uint64_t id,const RwRasterDrawRequestV1* r,const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,uint32_t adaptive,const RwRasterMaterialSetV7* textures) noexcept {
    if(adaptive>1u||!r||!textures||!rw_rt_material_maps::supported(*textures,r->instance_count,true))return -1;
    return draw_beauty_sample(id,r,b,out,true,adaptive!=0u,textures);
}
RW_RASTER_API int32_t rw_gpu_raster_draw_final_textured_v6(uint64_t id,const RwRasterDrawRequestV1* r,const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,uint32_t adaptive,const RwRasterMaterialSetV6* textures) noexcept {
    if(adaptive>1u||!r||!textures||!rw_rt_material_maps::supported(*textures,r->instance_count,true))return -1;
    try{std::vector<RwRasterMaterialInstanceV7> storage;const auto upgraded=rw_base_color::upgrade(*textures,storage);return rw_gpu_raster_draw_final_textured_v7(id,r,b,out,adaptive,&upgraded);}catch(...){return -2;}
}
// Additive working PBR entrypoint; Beauty-only ABI remains Beauty-only.
RW_RASTER_API int32_t rw_gpu_raster_draw_material_v1(uint64_t id,
    const RwRasterDrawRequestV1* request,
    const RwRasterBeautyRequestV1* appearance,
    RwRasterDrawInfoV1* out) noexcept {
    if(!request||request->size!=sizeof(*request)||request->abi_version!=RW_RASTER_ABI_V1||
       (request->mode!=RW_RASTER_MODE_SOLID&&
        request->mode!=RW_RASTER_MODE_SOLID_TRIANGLE_WIRE&&
        request->mode!=RW_RASTER_MODE_SOLID_CREASE_EDGES)||
       !appearance||appearance->size!=sizeof(*appearance)||
       appearance->abi_version!=RW_RASTER_BEAUTY_ABI_V1||
       !out||out->size!=sizeof(*out))return -1;
    std::memset(out,0,sizeof(*out));out->size=sizeof(*out);out->abi_version=RW_RASTER_ABI_V1;
    auto session=get_session(id);
    if(!session){out->status=-3;diag(out->diagnostic,"RW_RASTER_SESSION_MISSING");return -3;}
    try{
        std::lock_guard<std::mutex> lock(session->mutex);
        session->draw(*request,*out,appearance);return 0;
    }catch(const std::exception& e){
        {std::lock_guard<std::mutex> lock(session->mutex);session->temporal_camera.reset();
         session->staged_temporal.reset();session->prepared_temporal.reset();session->prepared_velocity.reset();
    session->staged_dlaa_camera.reset();session->prepared_dlaa_camera.reset();session->reset_temporal_history();}
        out->status=-2;diag(out->diagnostic,e.what());return -2;}
}
RW_RASTER_API int32_t rw_gpu_raster_set_environment_rotation_v1(
    uint64_t id,float degrees) noexcept {
    if(!std::isfinite(degrees)||degrees<0.0f||degrees>360.0f)return -1;
    auto session=get_session(id);if(!session)return -3;
    std::lock_guard<std::mutex> lock(session->mutex);
    session->environment_rotation_deg=degrees;
    return 0;
}
RW_RASTER_API int32_t rw_gpu_raster_set_environment_asset_v1(
    uint64_t id,const wchar_t* path) noexcept {
    auto session=get_session(id);if(!session)return -3;
    try{
        std::lock_guard<std::mutex> lock(session->mutex);
        session->set_environment_asset(path);return 0;
    }catch(const std::exception&){return -2;}
}
RW_RASTER_API int32_t rw_gpu_raster_nvidia_proxy_present_observed_v1(uint64_t id,uint32_t observed) noexcept {
    auto session=get_session(id);if(!session||observed>1u)return -1;
    std::lock_guard<std::mutex> lock(session->mutex);
    session->nvidia_proxy_present_observed=observed==1u;
    return 0;
}
RW_RASTER_API int32_t rw_gpu_raster_nvidia_dlaa_frame_status_v1(uint64_t id) noexcept {
    auto session=get_session(id);if(!session)return -1;
    std::lock_guard<std::mutex> lock(session->mutex);
    return session->nvidia_dlaa_frame_output&&!session->nvidia_sr_frame_output?1:0;
}
RW_RASTER_API int32_t rw_gpu_raster_nvidia_sr_frame_status_v1(uint64_t id) noexcept {
    auto session=get_session(id);if(!session)return -1;
    std::lock_guard<std::mutex> lock(session->mutex);
    return session->nvidia_sr_frame_output?1:0;
}
// Additive private runtime query. Return 0=READY, 1=CAN_INITIALIZE,
// 2=UNSUPPORTED, 3=INITIALIZATION_FAILED; negative=invalid call/session.
RW_RASTER_API int32_t rw_gpu_raster_reconstruction_status_v1(uint64_t id,char* message,uint32_t capacity) noexcept {
    if(!message||capacity<2u)return -1;
    auto session=get_session(id);if(!session)return -3;
    try{std::lock_guard<std::mutex> lock(session->mutex);return session->reconstruction_status(message,capacity);}
    catch(...){std::snprintf(message,capacity,"RW_RECONSTRUCTION_STATUS_FAILED");return 3;}
}
RW_RASTER_API int32_t rw_gpu_raster_rr_frame_status_v1(uint64_t id) noexcept {
    auto session=get_session(id);if(!session)return -3;
    std::lock_guard<std::mutex> lock(session->mutex);
    return session->rr1d_frame_output && !session->rr_recording_started && !session->recording_transaction.in_flight()?1:0;
}
RW_RASTER_API int32_t rw_gpu_raster_rt_progressive_status_v1(
    uint64_t id,char* message,uint32_t capacity) noexcept {
    if(!message||capacity<2u)return -1;
    auto session=get_session(id);if(!session)return -3;
    try {
        std::lock_guard<std::mutex> lock(session->mutex);
        return session->rt5b_progressive_status(message,capacity);
    }catch(const std::exception& e){
        std::snprintf(message,capacity,"RW_RT5_B_CAPABILITY_QUERY_FAILED:%.160s",e.what());
        return 3;
    }
}
RW_RASTER_API int32_t rw_gpu_raster_set_rt_render_profile_v1(uint64_t id,uint32_t profile) noexcept {
    auto session=get_session(id);if(!session||profile>1u)return -1;
    try{std::lock_guard<std::mutex> lock(session->mutex);
        session->set_rt_render_profile(profile);return 0;
    }catch(const std::exception&){return -2;}
}
RW_RASTER_API int32_t rw_gpu_raster_set_rt_progressive_v1(uint64_t id,uint32_t enabled) noexcept {
    auto session=get_session(id);if(!session)return -3;
    try{std::lock_guard<std::mutex> lock(session->mutex);
        session->set_rt_progressive(enabled);return 0;
    }catch(const std::exception&){return -2;}
}
RW_RASTER_API int32_t rw_gpu_raster_set_effects_v1(uint64_t id,uint32_t mode,
    uint32_t flags,float ao_strength,float ao_radius_px,float contact_strength) noexcept {
    auto session=get_session(id);if(!session)return -3;
    try{
        std::lock_guard<std::mutex> lock(session->mutex);
        session->set_effects(mode,flags,ao_strength,ao_radius_px,contact_strength);
        return 0;
    }catch(const std::exception&){return -2;}
}
RW_RASTER_API int32_t rw_gpu_raster_set_shadows_v1(uint64_t id,uint32_t mode,
    uint32_t enabled,float strength) noexcept {
    auto session=get_session(id);if(!session)return -3;
    try{std::lock_guard<std::mutex> lock(session->mutex);
        session->set_shadows(mode,enabled,strength);return 0;
    }catch(const std::exception&){return -2;}
}
RW_RASTER_API int32_t rw_gpu_raster_set_reflections_v1(uint64_t id,uint32_t mode,
    uint32_t enabled,float strength,float max_distance,float max_roughness,uint32_t steps) noexcept {
    auto session=get_session(id);if(!session)return -3;
    try{std::lock_guard<std::mutex> lock(session->mutex);
        session->set_reflections(mode,enabled,strength,max_distance,max_roughness,steps);return 0;
    }catch(const std::exception&){return -2;}
}
// Additive diagnostics only for the explicitly bounded preview/debug readback.
// Never called by the zero-readback DirectComposition main viewport.
RW_RASTER_API int32_t rw_gpu_raster_debug_readback_diagnostic_v1(
    uint64_t id,uint8_t* rgba8,uint64_t capacity,char diagnostic[128]) noexcept {
    if(!diagnostic)return -1;
    auto session=get_session(id);
    if(!session){diag(diagnostic,"RW_RASTER_SESSION_MISSING");return -3;}
    try{
        std::lock_guard<std::mutex> lock(session->mutex);
        session->readback(rgba8,capacity);
        diag(diagnostic,"RW_RASTER_DEBUG_READBACK_OK");
        return 0;
    }catch(const std::exception& e){diag(diagnostic,e.what());return -2;}
    catch(...){diag(diagnostic,"RW_RASTER_READBACK_UNKNOWN_ERROR");return -2;}
}
RW_RASTER_API int32_t rw_gpu_raster_debug_readback_v1(uint64_t id,uint8_t* rgba8,
                                                       uint64_t capacity) noexcept {
    char diagnostic[128]{};
    return rw_gpu_raster_debug_readback_diagnostic_v1(id,rgba8,capacity,diagnostic);
}
RW_RASTER_API int32_t rw_gpu_raster_close_v1(uint64_t id) noexcept {
    std::lock_guard<std::mutex> lock(registry_mutex);
    return sessions.erase(id)==1?0:-3;
}

RW_RASTER_API int32_t rw_gpu_raster_grid_v1(uint64_t id,
    const RwRasterGridRequestV1* req) noexcept {
    if(!req||req->size!=sizeof(*req)||req->abi_version!=RW_RASTER_GRID_ABI_V1)return -1;
    auto session=get_session(id);if(!session)return -3;
    try {std::lock_guard<std::mutex> lock(session->mutex);session->grid(*req);return 0;}
    catch(...){return -2;}
}
RW_RASTER_API int32_t rw_gpu_raster_export_frame_v1(uint64_t id,
    RwRasterFrameLeaseV1* out) noexcept {
    if(!out||out->size!=sizeof(*out))return -1;
    std::memset(out,0,sizeof(*out));out->size=sizeof(*out);out->abi_version=RW_RASTER_ABI_V1;
    auto session=get_session(id);if(!session){out->status=-3;return -3;}
    try {std::lock_guard<std::mutex> lock(session->mutex);session->export_frame(*out);return 0;}
    catch(const std::exception& e){out->status=-2;diag(out->diagnostic,e.what());return -2;}
}
RW_RASTER_API int32_t rw_gpu_raster_release_frame_v1(uint64_t id,uint64_t lease) noexcept {
    auto session=get_session(id);if(!session)return -3;
    std::lock_guard<std::mutex> lock(session->mutex);
    return session->leases.erase(lease)==1?0:-3;
}

RW_RASTER_API int32_t rw_gpu_raster_overlay_v1(uint64_t id,
    const RwRasterOverlayRequestV1* req) noexcept {
    if(!req||req->size!=sizeof(*req)||req->abi_version!=RW_RASTER_OVERLAY_ABI_V1)return -1;
    auto session=get_session(id);if(!session)return -3;
    try{std::lock_guard<std::mutex> lock(session->mutex);session->overlay(*req);return 0;}
    catch(const std::exception& e){rw_gpu_runtime_log::write("raster","[ERROR] RW_GPU_OVERLAY_RECOMPOSE_FAILED; detail=%s\n",e.what());std::fprintf(stderr,"[RW08-I4] overlay: %s\n",e.what());return -2;}
}
RW_RASTER_API int32_t rw_gpu_raster_overlay_hit_v1(uint64_t id,
    const RwRasterOverlayHitRequestV1* req,RwRasterOverlayHitResultV1* out) noexcept {
    if(!req||!out||req->size!=sizeof(*req)||
       req->abi_version!=RW_RASTER_OVERLAY_ABI_V1||out->size!=sizeof(*out))return -1;
    std::memset(out,0,sizeof(*out));out->size=sizeof(*out);
    out->abi_version=RW_RASTER_OVERLAY_ABI_V1;
    auto session=get_session(id);if(!session){out->status=-3;return -3;}
    try{std::lock_guard<std::mutex> lock(session->mutex);
        const auto hit=session->hit_overlay(*req);
        out->semantic_id=hit.id;out->kind=hit.kind;
        out->distance_px=hit.distance_px;
        out->overlay_revision=req->overlay_revision;
        out->status=hit.id?0:1;return 0;
    }catch(...){out->status=-4;return -4;}
}

RW_RASTER_API int32_t rw_gpu_raster_draw_beauty_textured_v3(uint64_t id,const RwRasterDrawRequestV1* r,const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const RwRasterMaterialSetV3* textures) noexcept {
 if(!r||!textures||!rw_base_color::valid(*textures,r->instance_count))return -1;
 try{std::vector<RwRasterMaterialInstanceV4> storage;const auto v4=rw_base_color::upgrade(*textures,storage);return rw_gpu_raster_draw_beauty_textured_v4(id,r,b,out,&v4);}catch(...){return -2;}
}
RW_RASTER_API int32_t rw_gpu_raster_draw_final_textured_v3(uint64_t id,const RwRasterDrawRequestV1* r,const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,uint32_t adaptive,const RwRasterMaterialSetV3* textures) noexcept {
 if(!r||!textures||!rw_base_color::valid(*textures,r->instance_count))return -1;
 try{std::vector<RwRasterMaterialInstanceV4> storage;const auto v4=rw_base_color::upgrade(*textures,storage);return rw_gpu_raster_draw_final_textured_v4(id,r,b,out,adaptive,&v4);}catch(...){return -2;}
}

RW_RASTER_API int32_t rw_gpu_raster_draw_beauty_textured_v4(uint64_t id,const RwRasterDrawRequestV1* r,const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const RwRasterMaterialSetV4* textures) noexcept {
 if(!r||!textures||!rw_base_color::valid(*textures,r->instance_count))return -1;
 try{std::vector<RwRasterMaterialInstanceV5> storage;const auto v5=rw_base_color::upgrade(*textures,storage);return rw_gpu_raster_draw_beauty_textured_v5(id,r,b,out,&v5);}catch(...){return -2;}
}
RW_RASTER_API int32_t rw_gpu_raster_draw_final_textured_v4(uint64_t id,const RwRasterDrawRequestV1* r,const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,uint32_t adaptive,const RwRasterMaterialSetV4* textures) noexcept {
 if(!r||!textures||!rw_base_color::valid(*textures,r->instance_count))return -1;
 try{std::vector<RwRasterMaterialInstanceV5> storage;const auto v5=rw_base_color::upgrade(*textures,storage);return rw_gpu_raster_draw_final_textured_v5(id,r,b,out,adaptive,&v5);}catch(...){return -2;}
}

RW_RASTER_API int32_t rw_gpu_raster_draw_beauty_textured_v5(uint64_t id,const RwRasterDrawRequestV1* r,const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const RwRasterMaterialSetV5* textures) noexcept {
 if(!r||!textures||!rw_base_color::valid(*textures,r->instance_count))return -1;
 try{std::vector<RwRasterMaterialInstanceV6> storage;const auto v6=rw_base_color::upgrade(*textures,storage);return rw_gpu_raster_draw_beauty_textured_v6(id,r,b,out,&v6);}catch(...){return -2;}
}

RW_RASTER_API int32_t rw_gpu_raster_draw_final_textured_v5(uint64_t id,const RwRasterDrawRequestV1* r,const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,uint32_t adaptive,const RwRasterMaterialSetV5* textures) noexcept {
 if(!r||!textures||!rw_base_color::valid(*textures,r->instance_count))return -1;
 try{std::vector<RwRasterMaterialInstanceV6> storage;const auto v6=rw_base_color::upgrade(*textures,storage);return rw_gpu_raster_draw_final_textured_v6(id,r,b,out,adaptive,&v6);}catch(...){return -2;}
}

RW_RASTER_API int32_t rw_gpu_raster_draw_authored_uv_v1(uint64_t id,
 const RwRasterDrawRequestV1* r,const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,
 const RwRasterMaterialSetV7* textures,const RwAuthoredUvSetV1* uv,const uint64_t* uids,
 uint32_t finalReference,uint32_t adaptive) noexcept {
    if(!r||!uv||!uids||finalReference>1u||adaptive>1u||(!finalReference&&adaptive)||
       (textures&&!rw_base_color::valid(*textures,r->instance_count)))return -1;
    return draw_beauty_sample(id,r,b,out,finalReference!=0u,adaptive!=0u,textures,uv,uids);
}

RW_RASTER_API int32_t rw_gpu_raster_draw_authored_frames_v1(uint64_t id,
 const RwRasterDrawRequestV1* r,const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,
 const RwRasterMaterialSetV7* textures,const RwAuthoredUvSetV1* uv,const uint64_t* uids,
 const RwAuthoredFrameSetV1* frames) noexcept {
 if(!r||!uv||!uids||!frames||(textures&&!rw_base_color::valid(*textures,r->instance_count)))return -1;
 return draw_beauty_sample(id,r,b,out,false,false,textures,uv,uids,frames);
}

RW_RASTER_API int32_t rw_gpu_raster_draw_final_authored_frames_v1(uint64_t id,
 const RwRasterDrawRequestV1* r,const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,
 uint32_t adaptive,const RwRasterMaterialSetV7* textures,const RwAuthoredUvSetV1* uv,const uint64_t* uids,
 const RwAuthoredFrameSetV1* frames) noexcept {
 if(!r||!b||!uv||!uids||!frames||adaptive>1u||(textures&&!rw_base_color::valid(*textures,r->instance_count)))return -1;
 return draw_beauty_sample(id,r,b,out,true,adaptive!=0u,textures,uv,uids,frames);
}

RW_RASTER_API int32_t rw_gpu_raster_draw_textured_v8(uint64_t id,const RwRasterDrawRequestV1* r,
 const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const RwRasterMaterialSetV8* textures,
 const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames,uint32_t finalReference,uint32_t adaptive) noexcept {
 if(!r||!b||!textures||r->mode!=RW_RASTER_MODE_BEAUTY||finalReference>1u||adaptive>1u||(!finalReference&&adaptive)||
    (uv&&!uids)||(!uv&&(uids||frames)))return -1;
 try{const rw_material_repeat_axes::PrefixView prefix(*textures,r->instance_count);
  if(finalReference&&!rw_rt_material_maps::supported(*prefix.get(),r->instance_count,true))return -1;
  return draw_beauty_sample(id,r,b,out,finalReference!=0u,adaptive!=0u,prefix.get(),uv,uids,frames,textures);
 }catch(...){return -1;}
}

// Explicit native preview ingress. Existing V8 exports remain unchanged.
RW_RASTER_API int32_t rw_gpu_raster_draw_typed_preview_v1(uint64_t id,const RwRasterDrawRequestV1* r,
 const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const rw_typed_preview::Request* typed) noexcept {
    if(!r||!b||!typed||!rw_typed_preview::admit(*typed)||r->instance_count!=1||r->mesh_count!=1)return -1;
    return draw_beauty_sample(id,r,b,out,false,false,nullptr,nullptr,nullptr,nullptr,nullptr,typed);
}

RW_RASTER_API int32_t rw_gpu_raster_draw_compiled_material_v1(uint64_t id,const RwRasterDrawRequestV1* r,
 const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const rw_compiled_material::Request* compiled) noexcept {
    if(!r||!b||!compiled||!rw_compiled_material::admit(*compiled)||r->instance_count!=1||r->mesh_count!=1||compiled->instance_count!=1)return -1;
    return draw_beauty_sample(id,r,b,out,false,false,nullptr,nullptr,nullptr,nullptr,nullptr,nullptr,compiled);
}

// Explicit synchronous regional compiled route. Existing instance-indexed
// scene, RT, FINAL and resident APIs do not acquire this capability implicitly.
RW_RASTER_API int32_t rw_gpu_raster_draw_regional_compiled_v1(uint64_t id,const RwRasterDrawRequestV1* r,
 const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const RwRasterRegionalUniformV1* regional,
 const rw_compiled_material::Request* compiled,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames) noexcept {
 if(!r||!b||!regional||regional->size!=sizeof(*regional)||regional->abi_version!=RW_RASTER_REGIONAL_UNIFORM_ABI_V1||!compiled||compiled->instance_count!=regional->owner_count||(uv&&!uids)||(!uv&&(uids||frames)))return -1;
 return draw_beauty_sample(id,r,b,out,false,false,nullptr,uv,uids,frames,nullptr,nullptr,compiled,0,false,regional);
}

RW_RASTER_API int32_t rw_gpu_raster_draw_regional_scene_v2(uint64_t id,const RwRasterDrawRequestV1* r,
 const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const RwRasterRegionalV2* regional,
 const rw_compiled_material::Request* compiled,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames,uint64_t token) noexcept {
 if(!r||!b||!regional||!rw_raster_regional_v2(&regional->base)||bool(compiled)!=bool(token)||
    (compiled&&compiled->instance_count!=regional->base.owner_count)||(uv&&!uids)||(!uv&&(uids||frames)))return -1;
 return draw_beauty_sample(id,r,b,out,false,false,nullptr,uv,uids,frames,nullptr,nullptr,compiled,token,false,&regional->base);
}

RW_RASTER_API int32_t rw_gpu_raster_final_sss_scene_v1(uint64_t id,const RwRasterDrawRequestV1* r,
 const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const RwRasterRegionalV2* regional,
 const rw_compiled_material::Request* compiled,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames,uint64_t token) noexcept {
 return rw_gpu_raster_final_sss_scene_v2(id,r,b,out,regional,compiled,uv,uids,frames,token,0u);
}
RW_RASTER_API int32_t rw_gpu_raster_final_sss_scene_v2(uint64_t id,const RwRasterDrawRequestV1* r,
 const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const RwRasterRegionalV2* regional,
 const rw_compiled_material::Request* compiled,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames,uint64_t token,uint32_t adaptive) noexcept {
 const auto session=get_session(id);
 if(adaptive>1u||!session||session->resident_preview_session||!r||!b||!regional||!rw_raster_regional_v2(&regional->base)||bool(compiled)!=bool(token)||
    (compiled&&compiled->instance_count!=regional->base.owner_count)||(uv&&!uids)||(!uv&&(uids||frames)))return -1;
 return draw_beauty_sample(id,r,b,out,true,adaptive!=0u,nullptr,uv,uids,frames,nullptr,nullptr,compiled,token,bool(compiled),&regional->base);
}

RW_RASTER_API int32_t rw_gpu_raster_draw_compiled_scene_v1(uint64_t id,const RwRasterDrawRequestV1* r,
 const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const rw_compiled_material::Request* compiled,
 const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames,uint32_t finalReference,uint32_t adaptive) noexcept {
 if(!r||!b||!compiled||!rw_compiled_material::admit(*compiled)||compiled->instance_count!=r->instance_count||
    finalReference>1u||adaptive>1u||(!finalReference&&adaptive)||(uv&&!uids)||(!uv&&(uids||frames)))return -1;
 return draw_beauty_sample(id,r,b,out,finalReference!=0u,adaptive!=0u,nullptr,uv,uids,frames,nullptr,nullptr,compiled);
}

RW_RASTER_API int32_t rw_gpu_raster_draw_resident_scene_v1(uint64_t id,const RwRasterDrawRequestV1* r,
 const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const rw_compiled_material::Request* compiled,
 const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames,uint64_t token) noexcept {
 const auto session=get_session(id);
 if(!session||session->resident_preview_session||!token||!r||!b||!compiled||!rw_compiled_material::admit(*compiled)||compiled->instance_count!=r->instance_count||(uv&&!uids)||(!uv&&(uids||frames)))return -1;
 return draw_beauty_sample(id,r,b,out,false,false,nullptr,uv,uids,frames,nullptr,nullptr,compiled,token);
}
// Worker-owned FINAL job token is unique, never sourced from UI or a live projection.
RW_RASTER_API int32_t rw_gpu_raster_draw_resident_final_v1(uint64_t id,const RwRasterDrawRequestV1* r,
 const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const rw_compiled_material::Request* compiled,
 const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames,uint64_t token,uint32_t adaptive) noexcept {
 const auto session=get_session(id);
 if(!session||session->resident_preview_session||!token||!r||!b||!compiled||adaptive>1u||!rw_compiled_material::admit(*compiled)||compiled->instance_count!=r->instance_count||(uv&&!uids)||(!uv&&(uids||frames)))return -1;
 return draw_beauty_sample(id,r,b,out,true,adaptive!=0u,nullptr,uv,uids,frames,nullptr,nullptr,compiled,token,true);
}
RW_RASTER_API int32_t rw_gpu_raster_draw_resident_preview_v1(uint64_t id,const RwRasterDrawRequestV1* r,
 const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const rw_compiled_material::Request* compiled,
 const RwAuthoredUvSetV1* uv,const uint64_t* uids,uint64_t token) noexcept {
    const auto session=get_session(id);
    if(!session||!session->resident_preview_session||!r||!b||!compiled||!rw_compiled_material::admit(*compiled)||compiled->instance_count!=r->instance_count||(uv&&!uids)||(!uv&&uids))return -1;
    return draw_beauty_sample(id,r,b,out,false,false,nullptr,uv,uids,nullptr,nullptr,nullptr,compiled,token);
}

// Only the serialized typed preview host uses this close gate. Retain the
// session on an uncertain submit, until the submitted fence or device removal
// is observed. Caller must retain the DLL on failure (no retry/fallback session).
RW_RASTER_API int32_t rw_gpu_raster_try_close_typed_preview_v1(uint64_t id) noexcept {
    auto session=get_session(id);if(!session)return -3;
    try{
        std::lock_guard<std::mutex> lock(session->mutex);
        if(session->recording_transaction.in_flight()&&SUCCEEDED(session->device->GetDeviceRemovedReason())){
            const uint64_t observed=session->fence->GetCompletedValue();
            if(observed==UINT64_MAX||session->next_fence<=1u||observed<session->next_fence-1u)return -2;
        }
        if(session->command_list_recording&&FAILED(session->discard_abandoned_recording()))return -2;
        return rw_gpu_raster_close_v1(id);
    }catch(...){return -2;}
}
