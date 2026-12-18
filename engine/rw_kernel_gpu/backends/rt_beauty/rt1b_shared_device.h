#pragma once
// RC83 RT1B: GPU-only experimental integrator. It BORROWS the raster session's
// D3D12 device, command list and TLAS. It NEVER creates a device/queue/fence,
// launches a worker, presents a frame, or introduces a public/Host ABI.
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include "rw_final_preview_policy.h"
#include "rt1b_policy.h"
#include "rt_rr_guide_binding.h"
#include "rt2b_environment_alias.h"
#include "rt3c2b_private_bridge.h"
#include "rw_rt_reconstruction_contract.h"
#include "rt6_nrd_atrous_probe.h"
#include "rt3d_temporal_policy.h"
#include "rw_rt_subpixel_contract.h"
#include "rt6_mean_temporal_policy.h"
#include "rw_s20f2_validation_policy.h"
#include "rw_rt_interactive_policy.h"
#include "rw_rt_aa0b_execution_receipt.h"
#include "rt_int2_adaptive_primary_policy.h"
#include "rt_aa0e3_lane_policy.h"
#include "rt_specular_firefly0a3_policy.h"
#include "rt_progressive_quality0p2_policy.h"
#include "rt_progressive_quality0p3_policy.h"
#include "rt_progressive_quality0p3_hybrid_policy.h"
#include "rt_pfc2b_metrics.h"
#include "rt_motion0e_guide_contract.h"
#include "rt_studio0a_temporal_policy.h"
#include "rt_nrd_projection_repair.h"
#include "../d3d12_raster/rw_raster_temporal_metadata.h"
#include "../d3d12_raster/rw_s20f1_lifetime_graph.h"
#include "rt6_studio_gpu_compat.h"
#include "rt6_quality_policy.h"
#include "rt6_scale_sampling_probe.h"
#include "rt6_normal_guide_format_probe.h"
#include "rt6_analytic_cylinder_probe.h"
#include "../d3d12_raster/rw_authored_ray_corner.h"
#include "../d3d12_raster/rw_raster_backend_abi.h"
#include "rw_rt_material_maps.h"
#include "../shared/rw_gas_execution_d3d12.h"
#include "rw_rt_regional_surfaces.h"
#include "../d3d12_raster/rw_material_hit_provenance.h"
#include "../d3d12_raster/rw_material_repeat_axes_v8.h"
#include "../../contracts/texture/rw_compiled_material_packet_v1.h"
#include "../d3d12_raster/material_execution/rw_material_execution_d3d12.h"
#include "../../runtime/dcomp/rw_final_material_policy.h"
#include "../../runtime/rw_gpu_runtime_log.h"
#include <d3d12.h>
#include <d3d12sdklayers.h>
#include <d3dcompiler.h>
#include <wrl/client.h>
#include <array>
#include <chrono>
#include <algorithm>
#include <cmath>
#include <filesystem>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <cwchar>
#include <stdexcept>
#include <string>
#include <vector>
#include <fstream>
#include <iomanip>
#include <sstream>
namespace rw_rt1b {
using Microsoft::WRL::ComPtr;
inline void checked(HRESULT hr,const char* what){
    if(FAILED(hr))throw std::runtime_error(what);
}
inline D3D12_HEAP_PROPERTIES properties(D3D12_HEAP_TYPE t){
    D3D12_HEAP_PROPERTIES p{};p.Type=t;p.CreationNodeMask=1;p.VisibleNodeMask=1;return p;
}
inline D3D12_RESOURCE_DESC buffer_desc(uint64_t bytes){
    D3D12_RESOURCE_DESC d{};d.Dimension=D3D12_RESOURCE_DIMENSION_BUFFER;
    d.Width=bytes;d.Height=1;d.DepthOrArraySize=1;d.MipLevels=1;
    d.Format=DXGI_FORMAT_UNKNOWN;d.SampleDesc.Count=1;d.Layout=D3D12_TEXTURE_LAYOUT_ROW_MAJOR;
    return d;
}
inline D3D12_RESOURCE_DESC image_desc(uint32_t w,uint32_t h,DXGI_FORMAT format){
    D3D12_RESOURCE_DESC d{};d.Dimension=D3D12_RESOURCE_DIMENSION_TEXTURE2D;
    d.Width=w;d.Height=h;d.DepthOrArraySize=1;d.MipLevels=1;
    d.Format=format;d.SampleDesc.Count=1;
    d.Layout=D3D12_TEXTURE_LAYOUT_UNKNOWN;
    d.Flags=D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS;return d;
}
inline void transition(ID3D12GraphicsCommandList* l,ID3D12Resource* r,
                       D3D12_RESOURCE_STATES before,D3D12_RESOURCE_STATES after){
    if(before==after)return;
    D3D12_RESOURCE_BARRIER b{};b.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
    b.Transition.pResource=r;b.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
    b.Transition.StateBefore=before;b.Transition.StateAfter=after;
    l->ResourceBarrier(1,&b);
}
#include "rt_rr1b_guide_producer.h"
using Surface=rw_rt_regional_surfaces::Surface;
static_assert(sizeof(Surface)==48 && sizeof(Surface)==rw_rr_guide_binding::kSurfaceStride,"RT1B HLSL structured surface stride");
struct alignas(16) Normal {float xyz[4]{};};
static_assert(sizeof(Normal)==16,"RT1B HLSL normal stride");
// RR-1D: borrowed same-command-list GPU resources. A recorded pack is NOT a
// validated/presented RR image; the raster owner must call Streamline and fence.
struct Rr1dRecordedFrame {
    ID3D12Resource* noisy_hdr=nullptr;
    std::array<ID3D12Resource*,6> guides{};
    ID3D12Resource* primary_id=nullptr;
    ID3D12Resource* canonical_motion=nullptr;
    ID3D12Resource* validity=nullptr;
    uint32_t width=0,height=0;
    std::array<float,2> sample_jitter{},previous_sample_jitter{};
    std::array<float,16> previous_rt_world_to_clip{};
    uint64_t material_key=0;
    bool valid=false;
};
class SharedIntegrator final {
    ComPtr<ID3D12Device5> device_; // AddRef to the SAME borrowed device, never CreateDevice
    ComPtr<ID3D12RootSignature> root_;
    ComPtr<ID3D12StateObject> state_;
    ComPtr<ID3D12RootSignature> gas_root_;
    ComPtr<ID3D12StateObject> gas_state_;
    ComPtr<ID3D12Resource> gas_sbt_;
    ComPtr<ID3D12StateObject> gas_long_state_;
    ComPtr<ID3D12Resource> gas_long_sbt_;
    std::vector<uint8_t> gas_trace_dxil_; // engineering-only, supplied before initialize
    uint32_t gas_recursion_depth_=0;
    uint32_t gas_probe_=0; // smoke-only export selection, immutable for this state/SBT
    ComPtr<ID3D12StateObject> final_short_state_;
    ComPtr<ID3D12Resource> final_short_sbt_;
    std::vector<uint8_t> final_short_dxil_;
    ComPtr<ID3D12StateObject> final_long_state_;
    ComPtr<ID3D12Resource> final_long_sbt_;
    std::vector<uint8_t> final_trace_dxil_;
    ComPtr<ID3D12Resource> sbt_,output_,hdr_,surfaces_,normals_,env_alias_;
    ComPtr<ID3D12Resource> material_map_buffer_,property_index_buffer_,empty_dynamic_buffer_;
    std::vector<uint8_t> property_index_bytes_;
    uint64_t material_map_hash_=0;
    ComPtr<ID3D12Resource> material_corner_buffer_;
    rw_material_hit_provenance::StreamBinding material_corner_binding_{};
    bool material_corner_dummy_=false;
    uint64_t bound_material_generation_=0,derived_stream_generation_=0;
    bool bound_material_coat_=false,bound_material_indexed_=false;
    int last_material_table_hit_=-1;
    uint32_t last_material_srv_writes_=0,last_material_buffer_uploads_=0;
    uint64_t cached_chart_hash_=0,cached_normals_hash_=0;
    std::vector<rw_rt6::Bounds> cached_local_bounds_;
    uint64_t cached_bounds_generation_=0;
    // RR-1B: optional coherent AOV pack. Never initialized for default RT startup.
    Rr1bGuideProducer rr1b_guides_;
    bool rr1d_frame_recorded_=false;
    ComPtr<ID3D12Resource> rt6_lights_,rt6_light_metadata_; // private dynamic SRV t5 + b3 count
    // RT3C2B borrows the same device/queue/list and calls a separately linked
    // NRD/NRI plugin. Main raster DLL never links against vendor libraries.
    ComPtr<ID3D12Resource> relax_diffuse_,relax_specular_,relax_composed_;
    // RT_AA_0E-1: isolated TEST-only SDR temporal post-RELAX proof. Three
    // exact own ping-pong histories (color, geometry/depth, ID), not NRD atlases.
    std::vector<uint8_t> rt_taa_dxil_,rt_taa_hdr_dxil_,viewer_beauty_dxil_;
    ComPtr<ID3D12PipelineState> viewer_beauty_pso_;
    ComPtr<ID3D12Resource> viewer_beauty_texture_;
    ComPtr<ID3D12DescriptorHeap> viewer_beauty_heap_;
    ComPtr<ID3D12PipelineState> rt_taa_hdr_pso_;
    // INT-1: compute HDR export for native Streamline DLAA. This texture is
    // NOT a second renderer and has no independent frame/queue/history.
    ComPtr<ID3D12PipelineState> rt_dlaa_hdr_pso_;
    ComPtr<ID3D12Resource> rt_dlaa_hdr_input_;
    ComPtr<ID3D12DescriptorHeap> rt_dlaa_hdr_heap_;
    ComPtr<ID3D12Resource> rt_taa_hdr_input_;
    ComPtr<ID3D12DescriptorHeap> rt_taa_hdr_heap_;
    std::array<uint32_t,40> rt_taa_compose_params_{};
    ComPtr<ID3D12RootSignature> rt_taa_root_;
    ComPtr<ID3D12PipelineState> rt_taa_pso_;
    ComPtr<ID3D12Resource> rt_taa_output_;
    std::array<ComPtr<ID3D12Resource>,2> rt_taa_color_{},rt_taa_geometry_{},rt_taa_id_{};
    std::array<ComPtr<ID3D12DescriptorHeap>,2> rt_taa_heap_{};
    bool rt_taa_history_valid_=false,rt_taa_pending_=false,rt_taa_selected_=false;
    uint32_t rt_taa_read_=0u;
    // RT_AA_0A: post-RELAX, current-frame-only silhouette AA. No temporal history.
    ComPtr<ID3D12Resource> rt_edge_aa_output_;
    ComPtr<ID3D12Resource> crease_surface_groups_; // uint32 per triangle
    rw_material_hit_provenance::StreamBinding crease_surface_groups_binding_{};
    float crease_smooth_cosine_=0.906307787f; // cos(25deg), updated per scene
    ComPtr<ID3D12RootSignature> rt_edge_aa_root_;
    ComPtr<ID3D12PipelineState> rt_edge_aa_pso_;
    // RT_AA_0C: independent SM6.5 RayQuery geometry-coverage pipeline.
    ComPtr<ID3D12RootSignature> rt_coverage_root_;
    ComPtr<ID3D12PipelineState> rt_coverage_pso_;
    ComPtr<ID3D12DescriptorHeap> rt_edge_aa_heap_;
    // No additional queue, fence, readback or UI. Recorded in borrowed command list.
    bool rt_edge_aa_dxil_loaded_=false;
    rw_rt_aa0b::Receipt aa_current_frame_{},aa_last_fenced_frame_{};
    uint64_t aa_fenced_presented_frames_=0;
    ComPtr<ID3D12Resource> relax_validation_; // S19H: native NRD validation, full-resolution RGBA8
    ComPtr<ID3D12RootSignature> compose_root_;
    ComPtr<ID3D12PipelineState> compose_pso_;
    // AA-3.4 isolated TEST: loaded at startup, PSO created only on QA173/174.
    // The accepted compositor PSO and DXIL are never modified for this mode.
    std::vector<uint8_t> aa33_compose_dxil_;
    ComPtr<ID3D12PipelineState> aa33_compose_pso_;
    ComPtr<ID3D12DescriptorHeap> compose_heap_,compose_cpu_heap_;
    // Adapter is optional: RW Native initializes/records without vendor DLL
    // or the NRD packing DXIL. Vendor modes fail closed when it is missing.
    ComPtr<ID3D12RootSignature> vendor_pack_root_;
    ComPtr<ID3D12PipelineState> vendor_pack_pso_;
    ComPtr<ID3D12DescriptorHeap> vendor_pack_heap_;
    // 0F-4B2 TEST: explicit previous-UV spatial bilateral confidence pass.
    // Shader is loaded at startup but its PSO is created ONLY on selecting TEST.
    std::vector<uint8_t> rt6_confidence_shader_;
    ComPtr<ID3D12RootSignature> rt6_confidence_root_;
    ComPtr<ID3D12PipelineState> rt6_confidence_pso_;
    ComPtr<ID3D12DescriptorHeap> rt6_confidence_filter_heap_;
    ComPtr<ID3D12DescriptorHeap> rt6_gradient_clear_cpu_heap_;
    ComPtr<ID3D12CommandQueue> borrowed_queue_;
    HMODULE bridge_module_=nullptr;
    void* bridge_context_=nullptr;
    rw_rt3c2b::Create bridge_create_=nullptr;
    rw_rt3c2b::Record bridge_record_=nullptr;
    rw_rt3c2b::Destroy bridge_destroy_=nullptr;
    std::wstring bridge_path_;
    bool rt3c2b_enabled_=false;
    bool optical_scene_=false;
    bool rt3d_temporal_=false;
    rw_rt3d::TemporalHistory nrd_temporal_{};
    uint32_t last_nrd_frame_index_=0,last_nrd_reset_=1;
    bool pending_fenced_history_=false;
    bool pending_native_only_=false;
    bool quality_reused_last_frame_=false;
    // RT_INTERACTIVE_0A: opt-in native-only frame clock; never count this as
    // progressive spp. Advance only after accepted GPU fence.
    bool interactive_active_=false,pending_interactive_=false;
    rw_rt_interactive::Profile managed_profile_=rw_rt_interactive::Profile::Invalid; // Invalid => legacy CLI env

    uint32_t interactive_frame_index_=0,last_recorded_stochastic_index_=0;
    // RT_MOTION_0F-4A: previous *GPU-fenced* sampling epoch. Not frameIndex,
    // wall clock, or the presently recorded stochastic sample index.
    uint32_t previous_stochastic_index_=0,pending_stochastic_index_=0;
    bool previous_stochastic_valid_=false;
    uint64_t pending_nrd_content_hash_=0,pending_geometry_hash_=0;
    // Object correspondence comes from the existing GPU runtime temporal packet.
    // This is NOT guessed from render index or screen-space pixel identity.
    struct alignas(16) PreviousInstanceGpu {
        float previousModel[16]{}; uint32_t historyValid=0, reserved[3]{};
    };
    static_assert(sizeof(PreviousInstanceGpu)==80,"PreviousInstanceGpu structured buffer stride");
    ComPtr<ID3D12Resource> previous_instance_upload_;
    uint32_t previous_instance_element_count_=0;
    uint32_t last_object_motion_valid_count_=0,last_object_motion_moving_count_=0;
    uint32_t observed_moving_frames_=0,moving_history_resets_=0;
    bool last_object_motion_metadata_=false;
    rw_rt3d::FramePlan pending_nrd_plan_{};
    std::array<float,16> pending_world_to_view_{},pending_view_to_clip_{},pending_world_to_clip_{};
    uint32_t bridge_width_=0,bridge_height_=0;
    uint32_t nrd_dispatch_count_=0;
    // S20F_1: CPU recording receipts, consumed only after the EXISTING GPU fence.
    uint32_t s20f1_pass_mask_=0,s20f1_view_=0,s20f1_backend_=0,s20f1_scale_percent_=100;
    uint64_t s20f1_generation_=0;
    std::array<float,16> prev_world_to_view_{},prev_view_to_clip_{};
    // RT3B opt-in AOVs live on the same borrowed device and command list.
    // No public C ABI, readback or NRI dependency; only the probe uses QA views.
    std::array<ComPtr<ID3D12Resource>,8> rt3b_aov_{}; // slot 7: FP32 normal reference for C1 RT diagnostics
    DXGI_FORMAT normal_guide_format_=DXGI_FORMAT_UNKNOWN; // S19D: exact NRD AOV storage format
    // S11: two persistent independent FP32 demodulated radiance means, never NRD guides.
    std::array<ComPtr<ID3D12Resource>,2> rt6_radiance_mean_{};
    // QA161: allocated only on entering the diagnostic lane.
    std::array<ComPtr<ID3D12Resource>,2> rt6_studio_signal_mean_{};
    // PFC-2B: one strictly opt-in ROI snapshot, using the EXISTING raster fence.
    // No dedicated queue, fence, public ABI or production readback.
    struct Pfc2Channel {
        const char* name=nullptr;
        ID3D12Resource* source=nullptr;
        DXGI_FORMAT format=DXGI_FORMAT_UNKNOWN;
        uint32_t components=0;
        D3D12_PLACED_SUBRESOURCE_FOOTPRINT layout{};
    };
    ComPtr<ID3D12Resource> pfc2_readback_;
    std::vector<Pfc2Channel> pfc2_channels_;
    std::filesystem::path pfc2_dir_;
    uint64_t pfc2_bytes_=0,pfc2_generation_=0,pfc2_hash_=0;
    uint32_t pfc2_x_=0,pfc2_y_=0,pfc2_w_=0,pfc2_h_=0,pfc2_spp_=0,pfc2_qa_=0;
    bool pfc2_pending_=false,pfc2_done_=false,pfc2_full_hdr_=false,pfc2_beauty_hdr_=false;
    bool pfc2_live_preview_=false,pfc2_final_reference_=false,pfc2_final_adaptive_=false;
    std::wstring pfc2_capture_token_; // PFC2C: re-arm once for each explicit Diagnostics UI request

    // S20B: physical canonical guides/surface identity/hit distance (u12..u15).
    std::array<ComPtr<ID3D12Resource>,4> rt6_canonical_{};
    ComPtr<ID3D12Resource> rr_primary_material_;
    ComPtr<ID3D12Resource> rr_primary_coat_;
    ComPtr<ID3D12Resource> primary_emission_mean_; // S176 independent linear Le
    uint64_t rr_primary_material_key_=0;
    // S20D: vendor-neutral per-dispatch diffuse/spec with hitT in alpha,
    // raw vendor-guide normal, cumulative coverage and stable identity anchor.
    std::array<ComPtr<ID3D12Resource>,3> rt6_samples_{};
    ComPtr<ID3D12Resource> rt6_coverage_,rt6_identity_anchor_;
    ComPtr<ID3D12Resource> rt6_previous_viewz_; // 0F-2 MAIN+TEST R32_FLOAT, metres
    bool test_depth_ready_=false,pending_test_depth_=false; // accepted/fenced depth atlas
    std::array<ComPtr<ID3D12Resource>,2> rt6_neutral_confidence_{}; // MAIN + TEST, R8_UNORM
    ComPtr<ID3D12DescriptorHeap> rt6_confidence_clear_cpu_heap_;
    // 0F-4B1: TEST-only previous NEE samples (diffuse/specular) and exact
    // R32_UINT seed. Physical NRD inputs and MAIN's descriptor consumers remain.
    std::array<ComPtr<ID3D12Resource>,2> rt6_previous_direct_{};
    ComPtr<ID3D12Resource> rt6_current_nee_seed_,rt6_previous_nee_seed_;
    bool rt6_previous_nee_ready_=false,rt6_pending_nee_snapshot_=false;
    // Previous-space atomic gradients, previous surface normal snapshot.
    std::array<ComPtr<ID3D12Resource>,2> rt6_previous_space_gradient_{};
    ComPtr<ID3D12Resource> rt6_previous_geometry_;
    std::array<float,2> current_jitter_{},previous_jitter_{},pending_jitter_{};
    ComPtr<ID3D12DescriptorHeap> heap_;
    uint32_t w_=0,h_=0,present_w_=0,present_h_=0,samples_=0;
    uint64_t last_hash_=0;
    // Cache source payloads across progressive SPP frames. Scene identity is
    // content-derived (not a borrowed pointer or temporary triangle ordinal).
    std::vector<Surface> material_payload_exact_;
    rw_material_hit_provenance::StreamBinding normal_payload_binding_{};
    uint64_t texture_content_hash_=0,texture_content_revision_=0;
    bool texture_content_valid_=false,texture_content_final_reference_=false;
    float last_compose_exposure_=0.0f;
    bool compose_exposure_valid_=false;
    uint64_t alias_epoch_=~uint64_t{0};
    bool rt2b_guided_=false;
    bool rt3b_aov_enabled_=false;
    bool rt3c2_frontend_=false;
    bool history_valid_=false;
    bool motion_history_valid_=false;
    uint64_t geometry_hash_=0;
    std::array<float,16> previous_world_to_clip_{};
    static constexpr UINT kStride=D3D12_RAYTRACING_SHADER_TABLE_BYTE_ALIGNMENT;
    static ComPtr<ID3D12Resource> create(ID3D12Device* device,D3D12_HEAP_TYPE type,
            const D3D12_RESOURCE_DESC& desc,D3D12_RESOURCE_STATES initial){
        ComPtr<ID3D12Resource> r;
        auto h=properties(type);
        checked(device->CreateCommittedResource(&h,D3D12_HEAP_FLAG_NONE,&desc,initial,
            nullptr,IID_PPV_ARGS(r.GetAddressOf())),"RC83_RT1B_RESOURCE_ALLOC_FAILED");
        return r;
    }
    static ComPtr<ID3D12Resource> upload(ID3D12Device* d,const void* bytes,uint64_t n){
        if(!bytes||!n||n>256ull*1024ull*1024ull)
            throw std::runtime_error("RC83_RT1B_UPLOAD_BUDGET");
        auto resource=create(d,D3D12_HEAP_TYPE_UPLOAD,buffer_desc(n),D3D12_RESOURCE_STATE_GENERIC_READ);
        void* mapped=nullptr;const D3D12_RANGE empty{0,0};
        checked(resource->Map(0,&empty,&mapped),"RC83_RT1B_UPLOAD_MAP_FAILED");
        std::memcpy(mapped,bytes,size_t(n));resource->Unmap(0,nullptr);
        return resource;
    }
    void ensure_environment_alias(const std::vector<uint8_t>& bytes,uint64_t epoch){
        if(!rt2b_guided_)return;
        if(env_alias_&&alias_epoch_==epoch)return;
        auto table=rw_rt2b::build(bytes);
        auto staged=upload(device_.Get(),table.data(),uint64_t(table.size())*sizeof(rw_rt2b::AliasEntry));
        env_alias_=std::move(staged);alias_epoch_=epoch;
    }
    void destroy_bridge_context() noexcept {
        if(bridge_context_&&bridge_destroy_)bridge_destroy_(bridge_context_);
        bridge_context_=nullptr;bridge_width_=bridge_height_=0;
    }
    void ensure_bridge_context(){
        if(!rt3c2b_enabled_)return;
        if(bridge_path_.empty())throw std::runtime_error("RW_S20D_VENDOR_DLL_NOT_DEPLOYED");
        // Lazy-load NVIDIA only when an NRD backend is actually selected.
        // RW spatial reconstruction does not create or call an NRD context.
        if(!bridge_module_){
            bridge_module_=LoadLibraryExW(bridge_path_.c_str(),nullptr,
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR|LOAD_LIBRARY_SEARCH_DEFAULT_DIRS);
            if(!bridge_module_)throw std::runtime_error("RW_RT_RECON_NRD_PLUGIN_LOAD_FAILED");
            bridge_create_=reinterpret_cast<rw_rt3c2b::Create>(GetProcAddress(bridge_module_,"rw_rt3c2b_nrd_create"));
            bridge_record_=reinterpret_cast<rw_rt3c2b::Record>(GetProcAddress(bridge_module_,"rw_rt3c2b_nrd_record"));
            bridge_destroy_=reinterpret_cast<rw_rt3c2b::Destroy>(GetProcAddress(bridge_module_,"rw_rt3c2b_nrd_destroy"));
            if(!bridge_create_||!bridge_record_||!bridge_destroy_)
                throw std::runtime_error("RW_RT_RECON_NRD_PLUGIN_EXPORT_MISSING");
        }
        if(bridge_context_&&bridge_width_==w_&&bridge_height_==h_)return;
        destroy_bridge_context(); // raster has fenced preceding frame
        rw_rt3c2b::ContextDesc desc{};
        desc.width=w_;desc.height=h_;desc.device=device_.Get();desc.queue=borrowed_queue_.Get();
        char diagnostic[384]{};
        if(!bridge_create_||bridge_create_(&desc,&bridge_context_,diagnostic,sizeof(diagnostic))!=0||
           !bridge_context_)throw std::runtime_error(std::string("RC83_RT3C2B_CREATE_NRD_BRIDGE_FAILED:")+diagnostic);
        bridge_width_=w_;bridge_height_=h_;
    }
    void init_compose(ID3D12Device* dev,const uint8_t* dxil,size_t length){
        if(!dxil||!length)throw std::runtime_error("RC83_RT3C2B_COMPOSE_DXIL_MISSING");
        D3D12_DESCRIPTOR_RANGE ranges[2]{};
        ranges[0].RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_UAV;
        ranges[0].NumDescriptors=1;ranges[0].BaseShaderRegister=0;
        ranges[1].RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_SRV;
        ranges[1].NumDescriptors=25;ranges[1].BaseShaderRegister=0;
        D3D12_ROOT_PARAMETER params[3]{};
        for(UINT i=0;i<2u;++i){
            params[i].ParameterType=D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE;
            params[i].DescriptorTable.NumDescriptorRanges=1;
            params[i].DescriptorTable.pDescriptorRanges=&ranges[i];
            params[i].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
        }
        params[2].ParameterType=D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;
        params[2].Constants.ShaderRegister=0;
        params[2].Constants.Num32BitValues=40; // b0: 8 scalars + clipToView + worldToView
        params[2].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
        D3D12_ROOT_SIGNATURE_DESC rd{};rd.NumParameters=3;rd.pParameters=params;
        ComPtr<ID3DBlob> blob,error;
        checked(D3D12SerializeRootSignature(&rd,D3D_ROOT_SIGNATURE_VERSION_1,
            blob.GetAddressOf(),error.GetAddressOf()),"RC83_RT3C2B_COMPOSE_ROOT_SERIALIZE");
        checked(dev->CreateRootSignature(0,blob->GetBufferPointer(),blob->GetBufferSize(),
            IID_PPV_ARGS(compose_root_.GetAddressOf())),"RC83_RT3C2B_COMPOSE_ROOT_CREATE");
        D3D12_COMPUTE_PIPELINE_STATE_DESC pipeline{};pipeline.pRootSignature=compose_root_.Get();
        pipeline.CS={dxil,length};
        checked(dev->CreateComputePipelineState(&pipeline,IID_PPV_ARGS(compose_pso_.GetAddressOf())),
            "RC83_RT3C2B_COMPOSE_PSO_CREATE");
    }
    // RT_AA_0E-1: lazy test-only PSO, one borrowed device and command list.
    // Main and Progressive allocate NONE of the additional AA resources.
    void ensure_rt_taa(){
        if(rt_taa_pso_)return;
        if(rt_taa_dxil_.empty())throw std::runtime_error("RW_RT_AA0E1_TEST_DXIL_MISSING");
        D3D12_DESCRIPTOR_RANGE ranges[2]{};
        ranges[0].RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_UAV;
        ranges[0].NumDescriptors=4u;ranges[0].BaseShaderRegister=0u;
        ranges[1].RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_SRV;
        ranges[1].NumDescriptors=8u;ranges[1].BaseShaderRegister=0u;
        D3D12_ROOT_PARAMETER params[3]{};
        for(UINT i=0;i<2u;++i){
            params[i].ParameterType=D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE;
            params[i].DescriptorTable.NumDescriptorRanges=1u;
            params[i].DescriptorTable.pDescriptorRanges=&ranges[i];
            params[i].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
        }
        params[2].ParameterType=D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;
        params[2].Constants.ShaderRegister=0u;
        params[2].Constants.Num32BitValues=10u;
        D3D12_ROOT_SIGNATURE_DESC root{};
        root.NumParameters=3u;root.pParameters=params;
        ComPtr<ID3DBlob> blob,error;
        checked(D3D12SerializeRootSignature(&root,D3D_ROOT_SIGNATURE_VERSION_1,
            blob.GetAddressOf(),error.GetAddressOf()),"RW_RT_AA0E1_ROOT_SERIALIZE");
        checked(device_->CreateRootSignature(0,blob->GetBufferPointer(),blob->GetBufferSize(),
            IID_PPV_ARGS(rt_taa_root_.GetAddressOf())),"RW_RT_AA0E1_ROOT_CREATE");
        D3D12_COMPUTE_PIPELINE_STATE_DESC desc{};
        desc.pRootSignature=rt_taa_root_.Get();
        desc.CS={rt_taa_dxil_.data(),rt_taa_dxil_.size()};
        checked(device_->CreateComputePipelineState(&desc,IID_PPV_ARGS(rt_taa_pso_.GetAddressOf())),
            "RW_RT_AA0E1_PSO_CREATE");
        if(rt_taa_hdr_dxil_.empty())
            throw std::runtime_error("RW_RT_AA0E2_HDR_EXPORT_DXIL_MISSING");
        D3D12_COMPUTE_PIPELINE_STATE_DESC hdr{};
        hdr.pRootSignature=compose_root_.Get();
        hdr.CS={rt_taa_hdr_dxil_.data(),rt_taa_hdr_dxil_.size()};
        checked(device_->CreateComputePipelineState(&hdr,
            IID_PPV_ARGS(rt_taa_hdr_pso_.GetAddressOf())),"RW_RT_AA0E2_HDR_PSO_CREATE");
    }
    void ensure_rt_taa_images(){
        if(rt_taa_output_)return;
        // 2*(RGBA16 color+RGBA32 meta+R32 ID) + R8 present: TEST-only
        // bounded memory. No full-res resources in MAIN, no extra queue.
        if(!w_||!h_||w_!=present_w_||h_!=present_h_||
           uint64_t(w_)*h_>3'000'000ull)
            throw std::runtime_error("RW_RT_AA0E1_NATIVE_100_AND_MEMORY_REQUIRED");
        rt_taa_output_=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
            image_desc(w_,h_,DXGI_FORMAT_R8G8B8A8_UNORM),D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        rt_taa_hdr_input_=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
            image_desc(w_,h_,DXGI_FORMAT_R16G16B16A16_FLOAT),D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        // Duplicate the 25 SRV descriptors of the accepted compositor.
        // TEST gets its own u0 HDR UAV; no MAIN descriptor/PSO mutation.
        D3D12_DESCRIPTOR_HEAP_DESC hdrHeap{};
        hdrHeap.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        hdrHeap.NumDescriptors=26u;hdrHeap.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
        checked(device_->CreateDescriptorHeap(&hdrHeap,
            IID_PPV_ARGS(rt_taa_hdr_heap_.GetAddressOf())),"RW_RT_AA0E2_HDR_HEAP");
        const UINT hdrStride=device_->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        auto hdrCpu=rt_taa_hdr_heap_->GetCPUDescriptorHandleForHeapStart();
        D3D12_UNORDERED_ACCESS_VIEW_DESC hdrUav{};
        hdrUav.ViewDimension=D3D12_UAV_DIMENSION_TEXTURE2D;
        hdrUav.Format=DXGI_FORMAT_R16G16B16A16_FLOAT;
        device_->CreateUnorderedAccessView(rt_taa_hdr_input_.Get(),nullptr,&hdrUav,hdrCpu);
        hdrCpu.ptr+=hdrStride;
        auto composeCpu=compose_cpu_heap_->GetCPUDescriptorHandleForHeapStart();
        composeCpu.ptr+=hdrStride;
        device_->CopyDescriptorsSimple(25u,hdrCpu,composeCpu,
            D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        for(UINT i=0;i<2u;++i){
            rt_taa_color_[i]=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
                image_desc(w_,h_,DXGI_FORMAT_R16G16B16A16_FLOAT),D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
            rt_taa_geometry_[i]=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
                image_desc(w_,h_,DXGI_FORMAT_R32G32B32A32_FLOAT),D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
            rt_taa_id_[i]=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
                image_desc(w_,h_,DXGI_FORMAT_R32_UINT),D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        }
        const UINT stride=device_->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        for(UINT i=0;i<2u;++i){
            D3D12_DESCRIPTOR_HEAP_DESC hd{};
            hd.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
            hd.NumDescriptors=12u;hd.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
            checked(device_->CreateDescriptorHeap(&hd,IID_PPV_ARGS(rt_taa_heap_[i].GetAddressOf())),
                "RW_RT_AA0E1_DESCRIPTOR_HEAP");
            auto dst=rt_taa_heap_[i]->GetCPUDescriptorHandleForHeapStart();
            ID3D12Resource* outputs[]={rt_taa_output_.Get(),rt_taa_color_[i].Get(),
                rt_taa_geometry_[i].Get(),rt_taa_id_[i].Get()};
            const DXGI_FORMAT outputFormats[]={DXGI_FORMAT_R8G8B8A8_UNORM,
                DXGI_FORMAT_R16G16B16A16_FLOAT,DXGI_FORMAT_R32G32B32A32_FLOAT,DXGI_FORMAT_R32_UINT};
            for(UINT j=0;j<4u;++j){
                D3D12_UNORDERED_ACCESS_VIEW_DESC view{};
                view.ViewDimension=D3D12_UAV_DIMENSION_TEXTURE2D;
                view.Format=outputFormats[j];
                device_->CreateUnorderedAccessView(outputs[j],nullptr,&view,dst);
                dst.ptr+=stride;
            }
            ID3D12Resource* inputs[]={rt_taa_hdr_input_.Get(),rt_taa_color_[1u-i].Get(),
                rt3b_aov_[6].Get(),rt6_canonical_[2].Get(),rt3b_aov_[3].Get(),
                rt6_canonical_[1].Get(),rt_taa_geometry_[1u-i].Get(),rt_taa_id_[1u-i].Get()};
            const DXGI_FORMAT inputFormats[]={DXGI_FORMAT_R16G16B16A16_FLOAT,
                DXGI_FORMAT_R16G16B16A16_FLOAT,DXGI_FORMAT_R16G16B16A16_FLOAT,
                DXGI_FORMAT_R32_UINT,DXGI_FORMAT_R32_FLOAT,DXGI_FORMAT_R32G32B32A32_FLOAT,
                DXGI_FORMAT_R32G32B32A32_FLOAT,DXGI_FORMAT_R32_UINT};
            for(UINT j=0;j<8u;++j){
                D3D12_SHADER_RESOURCE_VIEW_DESC srv{};
                srv.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
                srv.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;
                srv.Texture2D.MipLevels=1u;srv.Format=inputFormats[j];
                device_->CreateShaderResourceView(inputs[j],&srv,dst);
                dst.ptr+=stride;
            }
        }
        rt_taa_history_valid_=false;rt_taa_read_=0u;
    }
    void record_rt_linear_hdr(ID3D12GraphicsCommandList4* list,
                              ID3D12Resource* target,ID3D12DescriptorHeap* hdrHeap,
                              ID3D12PipelineState* hdrPso){
        // Re-run accepted linear compositor math with its SECOND entrypoint,
        // before display encoding; shader sources use the same 25 SRV table as MAIN.
        ID3D12Resource* inputs[23]={relax_diffuse_.Get(),relax_specular_.Get(),
            rt3b_aov_[5].Get(),rt3b_aov_[6].Get(),output_.Get(),rt3b_aov_[3].Get(),
            rt3b_aov_[2].Get(),rt3b_aov_[7].Get(),rt3b_aov_[4].Get(),rt3b_aov_[1].Get(),
            rt6_radiance_mean_[1].Get(),relax_validation_.Get(),rt6_radiance_mean_[0].Get(),
            rt6_canonical_[0].Get(),rt6_canonical_[1].Get(),rt6_canonical_[2].Get(),
            rt6_canonical_[3].Get(),rt6_coverage_.Get(),rt6_identity_anchor_.Get(),
            hdr_.Get(),rt6_samples_[0].Get(),rt6_samples_[1].Get(),primary_emission_mean_.Get()};
        for(auto* r:inputs)if(r)transition(list,r,D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
            D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE);
        ID3D12DescriptorHeap* heaps[]={hdrHeap};
        list->SetDescriptorHeaps(1u,heaps);
        list->SetComputeRootSignature(compose_root_.Get());
        const auto uav=hdrHeap->GetGPUDescriptorHandleForHeapStart();
        auto srvs=uav;
        srvs.ptr+=device_->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        list->SetComputeRootDescriptorTable(0u,uav);
        list->SetComputeRootDescriptorTable(1u,srvs);
        list->SetComputeRoot32BitConstants(2u,40u,rt_taa_compose_params_.data(),0u);
        list->SetPipelineState(hdrPso);
        list->Dispatch((w_+7u)/8u,(h_+7u)/8u,1u);
        D3D12_RESOURCE_BARRIER b{};b.Type=D3D12_RESOURCE_BARRIER_TYPE_UAV;
        b.UAV.pResource=target;list->ResourceBarrier(1u,&b);
        for(auto* r:inputs)if(r)transition(list,r,D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
            D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
    }
    void record_rt_taa_hdr(ID3D12GraphicsCommandList4* list){
        record_rt_linear_hdr(list,rt_taa_hdr_input_.Get(),rt_taa_hdr_heap_.Get(),rt_taa_hdr_pso_.Get());
    }
    void ensure_rt_dlaa_hdr(){
        if(rt_dlaa_hdr_input_)return;
        if(rt_taa_hdr_dxil_.empty()||!compose_root_||!compose_heap_)
            throw std::runtime_error("RW_RT_INT1_DLAA_HDR_SHADER_MISSING");
        if(!w_||!h_||w_!=present_w_||h_!=present_h_||uint64_t(w_)*h_>8'400'000u)
            throw std::runtime_error("RW_RT_INT1_DLAA_NATIVE_EXTENT_REQUIRED");
        D3D12_COMPUTE_PIPELINE_STATE_DESC desc{};
        desc.pRootSignature=compose_root_.Get();
        desc.CS={rt_taa_hdr_dxil_.data(),rt_taa_hdr_dxil_.size()};
        checked(device_->CreateComputePipelineState(&desc,
            IID_PPV_ARGS(rt_dlaa_hdr_pso_.GetAddressOf())),"RW_RT_INT1_DLAA_HDR_PSO_CREATE");
        rt_dlaa_hdr_input_=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
            image_desc(w_,h_,DXGI_FORMAT_R16G16B16A16_FLOAT),D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        D3D12_DESCRIPTOR_HEAP_DESC hd{};
        hd.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        hd.NumDescriptors=26u;hd.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
        checked(device_->CreateDescriptorHeap(&hd,
            IID_PPV_ARGS(rt_dlaa_hdr_heap_.GetAddressOf())),"RW_RT_INT1_DLAA_HDR_HEAP_CREATE");
        const UINT stride=device_->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        auto dst=rt_dlaa_hdr_heap_->GetCPUDescriptorHandleForHeapStart();
        D3D12_UNORDERED_ACCESS_VIEW_DESC u{};u.Format=DXGI_FORMAT_R16G16B16A16_FLOAT;
        u.ViewDimension=D3D12_UAV_DIMENSION_TEXTURE2D;
        device_->CreateUnorderedAccessView(rt_dlaa_hdr_input_.Get(),nullptr,&u,dst);
        dst.ptr+=stride;
        auto src=compose_cpu_heap_->GetCPUDescriptorHandleForHeapStart();src.ptr+=stride;
        device_->CopyDescriptorsSimple(25u,dst,src,D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
    }
    void record_rt_dlaa_hdr(ID3D12GraphicsCommandList4* list,ID3D12Resource* rasterHdr){
        ensure_rt_dlaa_hdr();
        record_rt_linear_hdr(list,rt_dlaa_hdr_input_.Get(),rt_dlaa_hdr_heap_.Get(),rt_dlaa_hdr_pso_.Get());
        transition(list,rt_dlaa_hdr_input_.Get(),D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                   D3D12_RESOURCE_STATE_COPY_SOURCE);
        transition(list,rasterHdr,D3D12_RESOURCE_STATE_RENDER_TARGET,D3D12_RESOURCE_STATE_COPY_DEST);
        list->CopyResource(rasterHdr,rt_dlaa_hdr_input_.Get());
        transition(list,rasterHdr,D3D12_RESOURCE_STATE_COPY_DEST,D3D12_RESOURCE_STATE_RENDER_TARGET);
        transition(list,rt_dlaa_hdr_input_.Get(),D3D12_RESOURCE_STATE_COPY_SOURCE,
                   D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
    }
    void record_rt_taa(ID3D12GraphicsCommandList4* list,bool allowHistory,
                       bool staticCoverageStable,bool movingEdgeTest){
        ensure_rt_taa();ensure_rt_taa_images();
        record_rt_taa_hdr(list); // linear HDR export before temporal history
        const uint32_t write=1u-rt_taa_read_;
        ID3D12Resource* inputs[]={rt_taa_hdr_input_.Get(),rt_taa_color_[rt_taa_read_].Get(),
            rt3b_aov_[6].Get(),rt6_canonical_[2].Get(),rt3b_aov_[3].Get(),
            rt6_canonical_[1].Get(),rt_taa_geometry_[rt_taa_read_].Get(),
            rt_taa_id_[rt_taa_read_].Get()};
        // Never sample an RTV/UAV without a transition. Explicitly restore
        // states for the original NRD/DXR and next frame.
        for(auto* input:inputs)transition(list,input,D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
            D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE);
        ID3D12DescriptorHeap* heaps[]={rt_taa_heap_[write].Get()};
        list->SetDescriptorHeaps(1u,heaps);
        list->SetComputeRootSignature(rt_taa_root_.Get());
        auto uav=rt_taa_heap_[write]->GetGPUDescriptorHandleForHeapStart();
        auto srv=uav;
        srv.ptr+=uint64_t(device_->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV))*4u;
        list->SetComputeRootDescriptorTable(0u,uav);
        list->SetComputeRootDescriptorTable(1u,srv);
        std::array<uint32_t,10> params{};
        params[0]=w_;params[1]=h_;params[2]=allowHistory?1u:0u;
        params[8]=(allowHistory && staticCoverageStable)?1u:0u;
        params[9]=movingEdgeTest?1u:0u; // QA156 only; QA153 accepted HDR reconstruction unchanged
        params[3]=rt_taa_compose_params_[2]; // exposure float bits from accepted compositor
        std::memcpy(params.data()+4,current_jitter_.data(),2u*sizeof(float));
        std::memcpy(params.data()+6,previous_jitter_.data(),2u*sizeof(float));
        list->SetComputeRoot32BitConstants(2u,10u,params.data(),0u);
        list->SetPipelineState(rt_taa_pso_.Get());
        list->Dispatch((w_+7u)/8u,(h_+7u)/8u,1u);
        ID3D12Resource* outputs[]={rt_taa_output_.Get(),rt_taa_color_[write].Get(),
            rt_taa_geometry_[write].Get(),rt_taa_id_[write].Get()};
        for(auto* output:outputs){
            D3D12_RESOURCE_BARRIER barrier{};barrier.Type=D3D12_RESOURCE_BARRIER_TYPE_UAV;
            barrier.UAV.pResource=output;list->ResourceBarrier(1u,&barrier);
        }
        for(auto* input:inputs)transition(list,input,D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
            D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        rt_taa_pending_=true;
    }
    // RT_AA_0A: one independent compute pass, reusing the borrowed command list.
    // The shader is a GPU-only postprocess; no raster MSAA / UI / NRD state.
    void init_rt_edge_aa(ID3D12Device* dev,const uint8_t* dxil,size_t length){
        if(!dxil||!length){
            // Optional post-process must never reject RT5-B / RELAX initialization.
            // Native-resolution Interactive falls back to unsmoothed present.
            std::fputs("[WARN] RW_RT_AA0_DISABLED_MISSING_DXIL; RT3D continues\n",stderr);
            return;
        }
        rt_edge_aa_dxil_loaded_=true; // Real DXIL bytes reached this init path.
        D3D12_DESCRIPTOR_RANGE ranges[2]{};
        ranges[0].RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_UAV;
        ranges[0].NumDescriptors=1;ranges[0].BaseShaderRegister=0;
        ranges[1].RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_SRV;
        ranges[1].NumDescriptors=3;ranges[1].BaseShaderRegister=0;
        D3D12_ROOT_PARAMETER params[3]{};
        for(UINT i=0;i<2u;++i){
            params[i].ParameterType=D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE;
            params[i].DescriptorTable.NumDescriptorRanges=1;
            params[i].DescriptorTable.pDescriptorRanges=&ranges[i];
            params[i].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
        }
        params[2].ParameterType=D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;
        params[2].Constants.ShaderRegister=0;
        params[2].Constants.Num32BitValues=2;
        params[2].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
        D3D12_ROOT_SIGNATURE_DESC rd{};rd.NumParameters=3;rd.pParameters=params;
        ComPtr<ID3DBlob> blob,error;
        checked(D3D12SerializeRootSignature(&rd,D3D_ROOT_SIGNATURE_VERSION_1,
            blob.GetAddressOf(),error.GetAddressOf()),"RW_RT_AA0_ROOT_SERIALIZE");
        checked(dev->CreateRootSignature(0,blob->GetBufferPointer(),blob->GetBufferSize(),
            IID_PPV_ARGS(rt_edge_aa_root_.GetAddressOf())),"RW_RT_AA0_ROOT_CREATE");
        D3D12_COMPUTE_PIPELINE_STATE_DESC ps{};
        ps.pRootSignature=rt_edge_aa_root_.Get();ps.CS={dxil,length};
        checked(dev->CreateComputePipelineState(&ps,IID_PPV_ARGS(rt_edge_aa_pso_.GetAddressOf())),
            "RW_RT_AA0_PSO_CREATE");
    }
    // RT_AA_0C: 2x2 TLAS visibility coverage, optional and GPU-only.
    // Root SRV t3 is borrowed TLAS; no additional device or AS copies.
    void init_rt_coverage_aa(ID3D12Device* dev,const uint8_t* dxil,size_t length){
        if(!dxil||!length){
            std::fputs("[WARN] RW_RT_AA0C_COVERAGE_DXIL_MISSING; legacy edge resolve retained\n",stderr);
            return;
        }
        D3D12_DESCRIPTOR_RANGE ranges[2]{};
        ranges[0].RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_UAV;
        ranges[0].NumDescriptors=1;ranges[0].BaseShaderRegister=0;
        ranges[1].RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_SRV;
        ranges[1].NumDescriptors=3;ranges[1].BaseShaderRegister=0;
        D3D12_ROOT_PARAMETER params[7]{};
        for(UINT i=0;i<2u;++i){
            params[i].ParameterType=D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE;
            params[i].DescriptorTable.NumDescriptorRanges=1;
            params[i].DescriptorTable.pDescriptorRanges=&ranges[i];
            params[i].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
        }
        params[2].ParameterType=D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;
        params[2].Constants.ShaderRegister=0;
        params[2].Constants.Num32BitValues=19u; // 16 camera, 2 typed uint extent, cosine
        params[2].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
        params[3].ParameterType=D3D12_ROOT_PARAMETER_TYPE_SRV;
        params[3].Descriptor.ShaderRegister=3u; // HLSL RaytracingAccelerationStructure t3
        params[3].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
        // RT_AA_0C.5: borrowed surface/normals and one cached face-group SRV.
        // The layout is the same as DXR CHS; no new resource or copy required.
        for(UINT i=4u;i<6u;++i){
            params[i].ParameterType=D3D12_ROOT_PARAMETER_TYPE_SRV;
            params[i].Descriptor.ShaderRegister=i; // HLSL t4/t5
            params[i].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
        }
        params[6].ParameterType=D3D12_ROOT_PARAMETER_TYPE_SRV;
        params[6].Descriptor.ShaderRegister=6u; // HLSL t6 = triangle group IDs
        params[6].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
        D3D12_ROOT_SIGNATURE_DESC rd{};rd.NumParameters=7;rd.pParameters=params;
        ComPtr<ID3DBlob> blob,error;
        checked(D3D12SerializeRootSignature(&rd,D3D_ROOT_SIGNATURE_VERSION_1,
            blob.GetAddressOf(),error.GetAddressOf()),"RW_RT_AA0C_ROOT_SERIALIZE");
        checked(dev->CreateRootSignature(0,blob->GetBufferPointer(),blob->GetBufferSize(),
            IID_PPV_ARGS(rt_coverage_root_.GetAddressOf())),"RW_RT_AA0C_ROOT_CREATE");
        D3D12_COMPUTE_PIPELINE_STATE_DESC ps{};
        ps.pRootSignature=rt_coverage_root_.Get();ps.CS={dxil,length};
        checked(dev->CreateComputePipelineState(&ps,IID_PPV_ARGS(rt_coverage_pso_.GetAddressOf())),
            "RW_RT_AA0C_PSO_CREATE");
    }
    // RTX 2x2 visibility pass is after RT RayGen/NRD and before presentation.
    void record_rt_coverage_aa(ID3D12GraphicsCommandList4* list,
                               ID3D12Resource* tlas,const Camera& view){
        if(!rt_coverage_pso_||!rt_coverage_root_||!tlas||!surfaces_||!normals_||!crease_surface_groups_||
           !rt_edge_aa_heap_||!rt_edge_aa_output_)
            throw std::runtime_error("RW_RT_AA0C_COVERAGE_PIPELINE_INCOMPLETE");
        ID3D12Resource* inputs[]={relax_composed_.Get(),rt6_canonical_[2].Get(),rt6_canonical_[0].Get()};
        for(auto* input:inputs)transition(list,input,D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
            D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE);
        ID3D12DescriptorHeap* heaps[]={rt_edge_aa_heap_.Get()};
        list->SetDescriptorHeaps(1,heaps);
        list->SetComputeRootSignature(rt_coverage_root_.Get());
        auto uav=rt_edge_aa_heap_->GetGPUDescriptorHandleForHeapStart();
        auto srv=uav;srv.ptr+=device_->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        list->SetComputeRootDescriptorTable(0,uav);
        list->SetComputeRootDescriptorTable(1,srv);
        // RT_AA_0C.5: b0 = 16 camera floats + two UINT extents + float smooth cosine.
        // Root constants are raw DWORDs: float(882) has a different bit pattern
        // from uint(882). Keep camera floats bit-identical, but encode extent
        // as integer DWORDs, or subpixel NDC will use an invalid denominator.
        static_assert(sizeof(float)==sizeof(uint32_t),"FLOAT_DWORD_SIZE");
        static_assert(sizeof(uint32_t)==sizeof(UINT),"UINT_DWORD_SIZE");
        std::array<uint32_t,19> cameraAndExtent{};
        static_assert(sizeof(view.constants)==16u*sizeof(float),"RT_AA_CAMERA_LAYOUT");
        std::memcpy(cameraAndExtent.data(),view.constants.data(),16u*sizeof(float));
        cameraAndExtent[16]=static_cast<uint32_t>(present_w_);
        cameraAndExtent[17]=static_cast<uint32_t>(present_h_);
        std::memcpy(&cameraAndExtent[18],&crease_smooth_cosine_,sizeof(float));
        list->SetComputeRoot32BitConstants(2,19,cameraAndExtent.data(),0);
        list->SetComputeRootShaderResourceView(3,tlas->GetGPUVirtualAddress());
        list->SetComputeRootShaderResourceView(4,surfaces_->GetGPUVirtualAddress());
        list->SetComputeRootShaderResourceView(5,normals_->GetGPUVirtualAddress());
        list->SetComputeRootShaderResourceView(6,crease_surface_groups_->GetGPUVirtualAddress());
        list->SetPipelineState(rt_coverage_pso_.Get());
        list->Dispatch((present_w_+7u)/8u,(present_h_+7u)/8u,1u);
        aa_current_frame_.dispatchRecorded=true;
        aa_current_frame_.coverageDispatched=true; // command receipt, not pixel validation
        D3D12_RESOURCE_BARRIER barrier{};barrier.Type=D3D12_RESOURCE_BARRIER_TYPE_UAV;
        barrier.UAV.pResource=rt_edge_aa_output_.Get();list->ResourceBarrier(1,&barrier);
        for(auto* input:inputs)transition(list,input,D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
            D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
    }
    void setup_rt_edge_aa_descriptors(){
        if(!rt_edge_aa_pso_&&!rt_coverage_pso_)return;
        D3D12_DESCRIPTOR_HEAP_DESC d{};d.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        d.NumDescriptors=4;d.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
        checked(device_->CreateDescriptorHeap(&d,IID_PPV_ARGS(rt_edge_aa_heap_.GetAddressOf())),
            "RW_RT_AA0_HEAP_CREATE");
        const UINT stride=device_->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        auto cpu=rt_edge_aa_heap_->GetCPUDescriptorHandleForHeapStart();
        D3D12_UNORDERED_ACCESS_VIEW_DESC u{};
        u.ViewDimension=D3D12_UAV_DIMENSION_TEXTURE2D;u.Format=DXGI_FORMAT_R8G8B8A8_UNORM;
        device_->CreateUnorderedAccessView(rt_edge_aa_output_.Get(),nullptr,&u,cpu);
        ID3D12Resource* sources[]={relax_composed_.Get(),rt6_canonical_[2].Get(),rt6_canonical_[0].Get()};
        const DXGI_FORMAT formats[]={DXGI_FORMAT_R8G8B8A8_UNORM,DXGI_FORMAT_R32_UINT,
            DXGI_FORMAT_R32G32B32A32_FLOAT};
        for(UINT i=0;i<3u;++i){
            cpu.ptr+=stride;
            D3D12_SHADER_RESOURCE_VIEW_DESC v{};v.Format=formats[i];
            v.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;
            v.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
            v.Texture2D.MipLevels=1;
            device_->CreateShaderResourceView(sources[i],&v,cpu);
        }
    }
    void record_rt_edge_aa(ID3D12GraphicsCommandList4* list){
        if(!rt_edge_aa_pso_||!rt_edge_aa_output_||!rt_edge_aa_heap_)
            throw std::runtime_error("RW_RT_AA0_MISSING_PIPELINE");
        // RELAX and compositor are already finished in the same command list.
        // No read+write alias: dedicated R8G8B8A8 output and no in-place reads.
        ID3D12Resource* inputs[]={relax_composed_.Get(),rt6_canonical_[2].Get(),rt6_canonical_[0].Get()};
        for(auto* input:inputs)transition(list,input,D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
            D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE);
        ID3D12DescriptorHeap* heaps[]={rt_edge_aa_heap_.Get()};
        list->SetDescriptorHeaps(1,heaps);
        list->SetComputeRootSignature(rt_edge_aa_root_.Get());
        auto uav=rt_edge_aa_heap_->GetGPUDescriptorHandleForHeapStart();
        auto srv=uav;srv.ptr+=device_->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        list->SetComputeRootDescriptorTable(0,uav);
        list->SetComputeRootDescriptorTable(1,srv);
        const uint32_t extent[]={present_w_,present_h_};
        list->SetComputeRoot32BitConstants(2,2,extent,0);
        list->SetPipelineState(rt_edge_aa_pso_.Get());
        list->Dispatch((present_w_+7u)/8u,(present_h_+7u)/8u,1u);
        aa_current_frame_.dispatchRecorded=true;
        D3D12_RESOURCE_BARRIER barrier{};
        barrier.Type=D3D12_RESOURCE_BARRIER_TYPE_UAV;
        barrier.UAV.pResource=rt_edge_aa_output_.Get();
        list->ResourceBarrier(1,&barrier);
        for(auto* input:inputs)transition(list,input,D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
            D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
    }
    void init_vendor_pack(ID3D12Device* d,const uint8_t* dxil,size_t size){
        if(!dxil||!size)return; // explicitly optional NRD adapter
        D3D12_DESCRIPTOR_RANGE ranges[2]{};
        ranges[0].RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_UAV;
        ranges[0].NumDescriptors=3;ranges[0].BaseShaderRegister=0;
        ranges[1].RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_SRV;
        ranges[1].NumDescriptors=8;ranges[1].BaseShaderRegister=0;
        D3D12_ROOT_PARAMETER rp[3]{};
        for(UINT i=0;i<2u;++i){
            rp[i].ParameterType=D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE;
            rp[i].DescriptorTable.NumDescriptorRanges=1;
            rp[i].DescriptorTable.pDescriptorRanges=&ranges[i];
            rp[i].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
        }
        rp[2].ParameterType=D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;
        rp[2].Constants.ShaderRegister=0;rp[2].Constants.Num32BitValues=4;
        rp[2].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
        D3D12_ROOT_SIGNATURE_DESC rs{};rs.NumParameters=3;rs.pParameters=rp;
        ComPtr<ID3DBlob> blob,error;
        checked(D3D12SerializeRootSignature(&rs,D3D_ROOT_SIGNATURE_VERSION_1,
            blob.GetAddressOf(),error.GetAddressOf()),"RW_S20D_VENDOR_PACK_ROOT_SERIALIZE");
        checked(d->CreateRootSignature(0,blob->GetBufferPointer(),blob->GetBufferSize(),
            IID_PPV_ARGS(vendor_pack_root_.GetAddressOf())),"RW_S20D_VENDOR_PACK_ROOT");
        D3D12_COMPUTE_PIPELINE_STATE_DESC desc{};
        desc.pRootSignature=vendor_pack_root_.Get();desc.CS={dxil,size};
        checked(d->CreateComputePipelineState(&desc,IID_PPV_ARGS(vendor_pack_pso_.GetAddressOf())),
            "RW_S20D_VENDOR_PACK_PSO");
    }
    void ensure_rt6_confidence_pso(){
        if(rt6_confidence_pso_)return;
        if(rt6_confidence_shader_.empty())
            throw std::runtime_error("RW_RT_MOTION0F4B2_TEST_CONFIDENCE_DXIL_MISSING");
        D3D12_DESCRIPTOR_RANGE ranges[2]{};
        ranges[0].RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_UAV;
        ranges[0].NumDescriptors=2u;ranges[0].BaseShaderRegister=0u;
        ranges[1].RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_SRV;
        ranges[1].NumDescriptors=5u;ranges[1].BaseShaderRegister=0u;
        D3D12_ROOT_PARAMETER p[3]{};
        for(UINT i=0;i<2u;++i){
            p[i].ParameterType=D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE;
            p[i].DescriptorTable.NumDescriptorRanges=1u;
            p[i].DescriptorTable.pDescriptorRanges=&ranges[i];
            p[i].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
        }
        p[2].ParameterType=D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;
        p[2].Constants.ShaderRegister=0u;p[2].Constants.Num32BitValues=4u;
        p[2].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
        D3D12_ROOT_SIGNATURE_DESC rd{};rd.NumParameters=3u;rd.pParameters=p;
        ComPtr<ID3DBlob> blob,error;
        checked(D3D12SerializeRootSignature(&rd,D3D_ROOT_SIGNATURE_VERSION_1,
            blob.GetAddressOf(),error.GetAddressOf()),
            "RW_RT_MOTION0F4B2_ROOT_SERIALIZE_FAILED");
        checked(device_->CreateRootSignature(0,blob->GetBufferPointer(),blob->GetBufferSize(),
            IID_PPV_ARGS(rt6_confidence_root_.GetAddressOf())),
            "RW_RT_MOTION0F4B2_ROOT_CREATE_FAILED");
        D3D12_COMPUTE_PIPELINE_STATE_DESC ps{};
        ps.pRootSignature=rt6_confidence_root_.Get();
        ps.CS={rt6_confidence_shader_.data(),rt6_confidence_shader_.size()};
        checked(device_->CreateComputePipelineState(&ps,IID_PPV_ARGS(rt6_confidence_pso_.GetAddressOf())),
            "RW_RT_MOTION0F4B2_PSO_CREATE_FAILED");
    }
    void record_rt6_previous_space_confidence(ID3D12GraphicsCommandList4* list){
        ensure_rt6_confidence_pso();
        if(!rt6_confidence_filter_heap_||!rt6_previous_viewz_||!rt6_previous_geometry_)
            throw std::runtime_error("RW_RT_MOTION0F4B2_PREVIOUS_SPACE_INPUT_MISSING");
        for(const auto& gradient:rt6_previous_space_gradient_)
            transition(list,gradient.Get(),D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE);
        transition(list,rt6_identity_anchor_.Get(),D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
            D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE);
        ID3D12DescriptorHeap* heaps[]={rt6_confidence_filter_heap_.Get()};
        list->SetDescriptorHeaps(1,heaps);
        list->SetComputeRootSignature(rt6_confidence_root_.Get());
        auto uav=rt6_confidence_filter_heap_->GetGPUDescriptorHandleForHeapStart();
        auto srv=uav;srv.ptr+=2u*device_->GetDescriptorHandleIncrementSize(
            D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        list->SetComputeRootDescriptorTable(0,uav);
        list->SetComputeRootDescriptorTable(1,srv);
        // Conservative test tuning, separated for diffuse and specular.
        const float params[]={float(w_),float(h_),0.85f,0.60f};
        uint32_t bits[4]{};
        bits[0]=w_;bits[1]=h_;
        std::memcpy(bits+2,params+2,2u*sizeof(float));
        list->SetComputeRoot32BitConstants(2,4,bits,0);
        list->SetPipelineState(rt6_confidence_pso_.Get());
        list->Dispatch((w_+7u)/8u,(h_+7u)/8u,1u);
        D3D12_RESOURCE_BARRIER b{};b.Type=D3D12_RESOURCE_BARRIER_TYPE_UAV;
        for(const auto& confidence:rt6_neutral_confidence_){
            b.UAV.pResource=confidence.Get();list->ResourceBarrier(1,&b);
        }
        transition(list,rt6_identity_anchor_.Get(),D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
            D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        for(const auto& gradient:rt6_previous_space_gradient_)
            transition(list,gradient.Get(),D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
                D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
    }
    void setup_vendor_pack_descriptors(){
        if(!vendor_pack_pso_)return;
        D3D12_DESCRIPTOR_HEAP_DESC hd{};hd.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        hd.NumDescriptors=11;hd.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
        checked(device_->CreateDescriptorHeap(&hd,IID_PPV_ARGS(vendor_pack_heap_.GetAddressOf())),
            "RW_S20D_VENDOR_PACK_HEAP");
        auto handle=vendor_pack_heap_->GetCPUDescriptorHandleForHeapStart();
        const UINT stride=device_->GetDescriptorHandleIncrementSize(hd.Type);
        for(UINT i=0;i<3u;++i){
            D3D12_UNORDERED_ACCESS_VIEW_DESC u{};
            u.ViewDimension=D3D12_UAV_DIMENSION_TEXTURE2D;
            u.Format=(i==2u)?normal_guide_format_:DXGI_FORMAT_R16G16B16A16_FLOAT;
            device_->CreateUnorderedAccessView(rt3b_aov_[i].Get(),nullptr,&u,handle);
            handle.ptr+=stride;
        }
        ID3D12Resource* sources[]={rt6_samples_[0].Get(),rt6_samples_[1].Get(),
            rt6_samples_[2].Get(),rt6_canonical_[1].Get(),rt6_canonical_[0].Get(),
            rt6_canonical_[2].Get(),rt6_radiance_mean_[0].Get(),rt6_radiance_mean_[1].Get()};
        const DXGI_FORMAT formats[]={DXGI_FORMAT_R32G32B32A32_FLOAT,
            DXGI_FORMAT_R32G32B32A32_FLOAT,DXGI_FORMAT_R32G32B32A32_FLOAT,
            DXGI_FORMAT_R32G32B32A32_FLOAT,DXGI_FORMAT_R32G32B32A32_FLOAT,DXGI_FORMAT_R32_UINT,
            DXGI_FORMAT_R32G32B32A32_FLOAT,DXGI_FORMAT_R32G32B32A32_FLOAT};
        for(UINT i=0;i<8u;++i){
            D3D12_SHADER_RESOURCE_VIEW_DESC srv{};
            srv.Format=formats[i];srv.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;
            srv.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
            srv.Texture2D.MipLevels=1;
            device_->CreateShaderResourceView(sources[i],&srv,handle);
            handle.ptr+=stride;
        }
    }
    void record_vendor_pack(ID3D12GraphicsCommandList4* list,uint32_t qa){
        if(!vendor_pack_pso_||!vendor_pack_heap_)
            throw std::runtime_error("RW_RT_S20D_VENDOR_ADAPTER_REQUIRED_FOR_NRD");
        // The QA108 adapter reads both cumulative means, whose last writer
        // was raygen. Explicit UAV -> SRV transitions are required for D3D12.
        // Other vendor modes bind these descriptors but do not consume them.
        ID3D12Resource* sources[]={rt6_samples_[0].Get(),rt6_samples_[1].Get(),
            rt6_samples_[2].Get(),rt6_canonical_[1].Get(),rt6_canonical_[0].Get(),
            rt6_canonical_[2].Get(),rt6_radiance_mean_[0].Get(),rt6_radiance_mean_[1].Get()};
        for(auto* r:sources)transition(list,r,D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
            D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE);
        ID3D12DescriptorHeap* heaps[]={vendor_pack_heap_.Get()};
        list->SetDescriptorHeaps(1,heaps);
        list->SetComputeRootSignature(vendor_pack_root_.Get());
        auto uav=vendor_pack_heap_->GetGPUDescriptorHandleForHeapStart();
        auto srv=uav;srv.ptr+=3u*device_->GetDescriptorHandleIncrementSize(
            D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        list->SetComputeRootDescriptorTable(0,uav);
        list->SetComputeRootDescriptorTable(1,srv);
        const uint32_t control[]={w_,h_,rw_rt_reconstruction::is_reblur(qa)?1u:0u,qa};
        list->SetComputeRoot32BitConstants(2,4,control,0);
        list->SetPipelineState(vendor_pack_pso_.Get());
        list->Dispatch((w_+7u)/8u,(h_+7u)/8u,1u);
        for(auto* r:sources)transition(list,r,D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
            D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        D3D12_RESOURCE_BARRIER barrier{};barrier.Type=D3D12_RESOURCE_BARRIER_TYPE_UAV;
        for(UINT i=0;i<3u;++i){barrier.UAV.pResource=rt3b_aov_[i].Get();
            list->ResourceBarrier(1,&barrier);}
    }
    static DXGI_FORMAT nrd_normal_guide_dxgi(uint32_t /*view*/) noexcept {
        // NRD build uses NRD_NORMAL_ENCODING=4. Every RT view (including FINAL)
        // must supply the matching RGBA32F typed resource, no silent R10 fallback.
        return DXGI_FORMAT_R32G32B32A32_FLOAT;
    }
    void write_compose_srv(UINT slot,ID3D12Resource* resource,const D3D12_SHADER_RESOURCE_VIEW_DESC& view){
        const UINT step=device_->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        auto source=compose_cpu_heap_->GetCPUDescriptorHandleForHeapStart();source.ptr+=SIZE_T(slot)*step;
        auto dest=compose_heap_->GetCPUDescriptorHandleForHeapStart();dest.ptr+=SIZE_T(slot)*step;
        device_->CreateShaderResourceView(resource,&view,source);
        device_->CopyDescriptorsSimple(1u,dest,source,D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
    }
    void ensure_qa161_studio_signals(){
        if(rt6_studio_signal_mean_[0]&&rt6_studio_signal_mean_[1])return;
        const UINT stride=device_->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        for(UINT i=0;i<2u;++i){
            rt6_studio_signal_mean_[i]=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
                image_desc(w_,h_,DXGI_FORMAT_R32G32B32A32_FLOAT),
                D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
            D3D12_UNORDERED_ACCESS_VIEW_DESC v{};
            v.ViewDimension=D3D12_UAV_DIMENSION_TEXTURE2D;
            v.Format=DXGI_FORMAT_R32G32B32A32_FLOAT;
            auto h=heap_->GetCPUDescriptorHandleForHeapStart();h.ptr+=stride*(30u+i);
            device_->CreateUnorderedAccessView(rt6_studio_signal_mean_[i].Get(),nullptr,&v,h);
            D3D12_SHADER_RESOURCE_VIEW_DESC s{};
            s.Format=DXGI_FORMAT_R32G32B32A32_FLOAT;
            s.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;
            s.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
            s.Texture2D.MipLevels=1u;
            write_compose_srv(23u+i,rt6_studio_signal_mean_[i].Get(),s);
        }
    }
    void ensure_primary_emission_mean(){
        if(primary_emission_mean_)return;
        // Called after ensure_image and before DXR or any derived HDR heap is created.
        primary_emission_mean_=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
            image_desc(w_,h_,DXGI_FORMAT_R32G32B32A32_FLOAT),D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        const UINT step=device_->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        D3D12_UNORDERED_ACCESS_VIEW_DESC leUav{};leUav.ViewDimension=D3D12_UAV_DIMENSION_TEXTURE2D;
        leUav.Format=DXGI_FORMAT_R32G32B32A32_FLOAT;
        auto leHandle=heap_->GetCPUDescriptorHandleForHeapStart();leHandle.ptr+=step*rw_rt_material_maps::primary_emission_uav;
        device_->CreateUnorderedAccessView(primary_emission_mean_.Get(),nullptr,&leUav,leHandle);
        D3D12_SHADER_RESOURCE_VIEW_DESC leSrv{};leSrv.Format=DXGI_FORMAT_R32G32B32A32_FLOAT;
        leSrv.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;leSrv.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
        leSrv.Texture2D.MipLevels=1u;
        write_compose_srv(25u,primary_emission_mean_.Get(),leSrv); // t24 after u0
        ++s20f1_generation_;
    }
    void setup_compose_descriptors(){
        if(!rt3c2b_enabled_)return;
        D3D12_DESCRIPTOR_HEAP_DESC d{};d.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        d.NumDescriptors=26;d.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
        checked(device_->CreateDescriptorHeap(&d,IID_PPV_ARGS(compose_heap_.ReleaseAndGetAddressOf())),
            "RC83_RT3C2B_COMPOSE_HEAP_CREATE");
        d.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_NONE;
        checked(device_->CreateDescriptorHeap(&d,IID_PPV_ARGS(compose_cpu_heap_.ReleaseAndGetAddressOf())),
            "RW_RT_COMPOSE_CPU_HEAP_CREATE");
        auto handle=compose_heap_->GetCPUDescriptorHandleForHeapStart();
        D3D12_UNORDERED_ACCESS_VIEW_DESC u{};u.ViewDimension=D3D12_UAV_DIMENSION_TEXTURE2D;
        u.Format=DXGI_FORMAT_R8G8B8A8_UNORM;
        device_->CreateUnorderedAccessView(relax_composed_.Get(),nullptr,&u,handle);
        ID3D12Resource* textures[25]={relax_diffuse_.Get(),relax_specular_.Get(),
            rt3b_aov_[5].Get(),rt3b_aov_[6].Get(),output_.Get(),rt3b_aov_[3].Get(),
            rt3b_aov_[2].Get(),rt3b_aov_[7].Get(),rt3b_aov_[4].Get(),rt3b_aov_[1].Get(),
            rt6_radiance_mean_[1].Get(),relax_validation_.Get(),rt6_radiance_mean_[0].Get(),
            rt6_canonical_[0].Get(),rt6_canonical_[1].Get(),
            rt6_canonical_[2].Get(),rt6_canonical_[3].Get(),
            rt6_coverage_.Get(),rt6_identity_anchor_.Get(),hdr_.Get(),
            rt6_samples_[0].Get(),rt6_samples_[1].Get(),
            rt6_studio_signal_mean_[0].Get(),rt6_studio_signal_mean_[1].Get(),primary_emission_mean_.Get()};
        const DXGI_FORMAT formats[25]={DXGI_FORMAT_R16G16B16A16_FLOAT,DXGI_FORMAT_R16G16B16A16_FLOAT,
            DXGI_FORMAT_R16G16B16A16_FLOAT,DXGI_FORMAT_R16G16B16A16_FLOAT,
            DXGI_FORMAT_R8G8B8A8_UNORM,DXGI_FORMAT_R32_FLOAT,
            normal_guide_format_,DXGI_FORMAT_R32G32B32A32_FLOAT,
            DXGI_FORMAT_R16G16B16A16_FLOAT,DXGI_FORMAT_R16G16B16A16_FLOAT,
            DXGI_FORMAT_R32G32B32A32_FLOAT,DXGI_FORMAT_R8G8B8A8_UNORM,
            DXGI_FORMAT_R32G32B32A32_FLOAT,DXGI_FORMAT_R32G32B32A32_FLOAT,
            DXGI_FORMAT_R32G32B32A32_FLOAT,DXGI_FORMAT_R32_UINT,
            DXGI_FORMAT_R32G32_FLOAT,DXGI_FORMAT_R32G32_FLOAT,DXGI_FORMAT_R32_UINT,
            DXGI_FORMAT_R32G32B32A32_FLOAT,DXGI_FORMAT_R32G32B32A32_FLOAT,
            DXGI_FORMAT_R32G32B32A32_FLOAT,
            DXGI_FORMAT_R32G32B32A32_FLOAT,DXGI_FORMAT_R32G32B32A32_FLOAT,DXGI_FORMAT_R32G32B32A32_FLOAT};
        for(UINT i=0;i<25u;++i){
            D3D12_SHADER_RESOURCE_VIEW_DESC s{};s.Format=formats[i];
            s.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;s.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
            s.Texture2D.MipLevels=1;
            write_compose_srv(i+1u,textures[i],s);
        }
    }
    static void matrices(const Camera& c,const float* worldToClip,float* wv,float* vc){
        // Construct a positive-forward (+Z) view frame, matching the ViewZ AOV.
        // Rotated frame is orthonormalized to remove perspective scaling.
        float right[3]={c.constants[8],c.constants[9],c.constants[10]};
        float up[3]={c.constants[12],c.constants[13],c.constants[14]};
        float forward[3]={c.constants[4],c.constants[5],c.constants[6]};
        auto norm=[](float* v){float len=std::sqrt(v[0]*v[0]+v[1]*v[1]+v[2]*v[2]);
            if(!std::isfinite(len)||len<1e-7f)throw std::runtime_error("RC83_RT3C2B_INVALID_VIEW_BASIS");
            for(int i=0;i<3;++i)v[i]/=len;};
        norm(forward);norm(right);
        float dot=right[0]*forward[0]+right[1]*forward[1]+right[2]*forward[2];
        for(int i=0;i<3;++i)right[i]-=forward[i]*dot;
        norm(right);
        // Align the reconstructed up vector with author's camera up.
        float projectedUp[3]={up[0],up[1],up[2]};norm(projectedUp);
        float rawUp[3]={forward[1]*right[2]-forward[2]*right[1],
                        forward[2]*right[0]-forward[0]*right[2],
                        forward[0]*right[1]-forward[1]*right[0]};
        const float orientation=rawUp[0]*projectedUp[0]+rawUp[1]*projectedUp[1]+rawUp[2]*projectedUp[2];
        const float sign=orientation<0.0f?-1.0f:1.0f;
        float* rows[3]={right,rawUp,forward};
        std::memset(wv,0,sizeof(float)*16u);
        for(int row=0;row<3;++row){
            for(int col=0;col<3;++col)wv[col*4+row]=rows[row][col]*((row==1)?sign:1.0f);
            wv[12+row]=-(wv[row]*c.constants[0]+wv[4+row]*c.constants[1]+wv[8+row]*c.constants[2]);
        }
        wv[15]=1.0f;
        float viewToWorld[16]{};
        if(!rw_raster_math::inverse_column(wv,viewToWorld))
            throw std::runtime_error("RC83_RT3C2B_VIEW_INVERSE_FAILED");
        rw_raster_math::mul_column(worldToClip,viewToWorld,vc);
        if(!c.ortho){
            // Perspective projection supplied by the editor is canonical.
            // Float32 P=VP*inverse(WV) may leave clip.w's constant at ~6e-5
            // after cancellation of a large camera translation. Revalidate
            // against the ORIGINAL VP W row and repair only that round-off.
            // Truly nonstandard projections still fail in the NRD bridge.
            (void)rw_rt_nrd_projection_repair::try_repair_perspective(
                vc,worldToClip,wv,c.constants.data());
        }
    }
    // S20F_2A: only NVIDIA diagnostic views request this QA-only surface.
    // The compositor's t11 slot stays ABI-stable: a typed NULL SRV is valid in
    // all non-validation views. The raster session has fenced the prior frame.
    static bool needs_nrd_validation_surface(uint32_t view) noexcept {
        return rw_s20f2::needs_validation(view);
    }
    void update_validation_surface(uint32_t view){
        if(!rt3c2b_enabled_)return;
        const bool needed=needs_nrd_validation_surface(view);
        if(needed==(relax_validation_.Get()!=nullptr))return;
        if(needed){
            relax_validation_=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
                image_desc(w_,h_,DXGI_FORMAT_R8G8B8A8_UNORM),D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        }else{
            relax_validation_.Reset();
        }
        // Keep t11 at descriptor index 12 (one UAV then 11 SRVs). Microsoft
        // specifies a typed NULL SRV when pResource is null and pDesc is valid.
        // Never submit a ResourceBarrier for a NULL pointer.
        D3D12_SHADER_RESOURCE_VIEW_DESC s{};
        s.Format=DXGI_FORMAT_R8G8B8A8_UNORM;
        s.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;
        s.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
        s.Texture2D.MipLevels=1;
        write_compose_srv(12u,relax_validation_.Get(),s);
        ++s20f1_generation_; // New descriptor/resource generation, existing fence protects it.
    }
    void ensure_image(uint32_t width,uint32_t height,uint32_t presentW,uint32_t presentH,
                      DXGI_FORMAT desiredNormalGuideFormat){
        // RT3C2B uses real typed textures, not a view reinterpretation. A format
        // switch must rebuild UAV and SRV descriptors and invalidate both histories.
        // The raster session has fenced the previous GPU frame before record().
        if(output_&&w_==width&&h_==height&&present_w_==presentW&&present_h_==presentH&&
           (!rt3c2_frontend_||normal_guide_format_==desiredNormalGuideFormat))return;
        rr1b_guides_.reset_resources(); // old frame fenced by raster session
        normal_guide_format_=rt3c2_frontend_?desiredNormalGuideFormat:DXGI_FORMAT_R16G16B16A16_FLOAT;
        if(!width||!height||!presentW||!presentH||
           uint64_t(width)*height>8'847'360u||uint64_t(presentW)*presentH>8'847'360u)
            throw std::runtime_error("RC83_RT1B_EXTENT_LIMIT");
        output_=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
            image_desc(width,height,DXGI_FORMAT_R8G8B8A8_UNORM),D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        hdr_=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
            image_desc(width,height,DXGI_FORMAT_R32G32B32A32_FLOAT),D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        D3D12_DESCRIPTOR_HEAP_DESC hd{};hd.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        hd.NumDescriptors=rt3c2b_enabled_?rw_rt_material_maps::heap_count+(gas_root_?1u:0u):(rt3b_aov_enabled_?7u:2u);
        hd.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
        bound_material_generation_=0; // a new heap has no material table
        checked(device_->CreateDescriptorHeap(&hd,IID_PPV_ARGS(heap_.GetAddressOf())),
            "RC83_RT1B_UAV_HEAP_FAILED");
        D3D12_UNORDERED_ACCESS_VIEW_DESC u{};u.ViewDimension=D3D12_UAV_DIMENSION_TEXTURE2D;
        u.Format=DXGI_FORMAT_R8G8B8A8_UNORM;
        device_->CreateUnorderedAccessView(output_.Get(),nullptr,&u,heap_->GetCPUDescriptorHandleForHeapStart());
        u.Format=DXGI_FORMAT_R32G32B32A32_FLOAT;
        auto second=heap_->GetCPUDescriptorHandleForHeapStart();
        second.ptr+=device_->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        device_->CreateUnorderedAccessView(hdr_.Get(),nullptr,&u,second);
        if(rt3b_aov_enabled_){
            if(rt3c2_frontend_){
                D3D12_FEATURE_DATA_FORMAT_SUPPORT support{};
                support.Format=normal_guide_format_;
                checked(device_->CheckFeatureSupport(D3D12_FEATURE_FORMAT_SUPPORT,
                    &support,sizeof(support)),"RW_RT6_S19D_GUIDE_FORMAT_QUERY_FAILED");
                if((support.Support1&D3D12_FORMAT_SUPPORT1_TEXTURE2D)==0||
                   (support.Support2&D3D12_FORMAT_SUPPORT2_UAV_TYPED_STORE)==0)
                    throw std::runtime_error("RW_RT6_S19D_GUIDE_TYPED_UAV_UNSUPPORTED");
            }
            const DXGI_FORMAT formats[8]={DXGI_FORMAT_R16G16B16A16_FLOAT,
                DXGI_FORMAT_R16G16B16A16_FLOAT,normal_guide_format_,
                DXGI_FORMAT_R32_FLOAT,DXGI_FORMAT_R16G16B16A16_FLOAT,
                DXGI_FORMAT_R16G16B16A16_FLOAT,DXGI_FORMAT_R16G16B16A16_FLOAT,DXGI_FORMAT_R32G32B32A32_FLOAT};
            const UINT stride=device_->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
            for(UINT i=0;i<(rt3c2b_enabled_?8u:5u);++i){
                rt3b_aov_[i]=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
                    image_desc(width,height,formats[i]),D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
                D3D12_UNORDERED_ACCESS_VIEW_DESC av{};
                av.ViewDimension=D3D12_UAV_DIMENSION_TEXTURE2D;
                av.Format=formats[i];
                auto handle=heap_->GetCPUDescriptorHandleForHeapStart();
                handle.ptr+=stride*(i+2u);
                device_->CreateUnorderedAccessView(rt3b_aov_[i].Get(),nullptr,&av,handle);
            }
        }
        if(rt3c2b_enabled_){
            // S11: u10/u11 share the existing DXR UAV table. Allocate once per
            // internal-resolution change; both survive consecutive sample frames.
            const UINT stride=device_->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
            for(UINT i=0;i<2u;++i){
                rt6_radiance_mean_[i]=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
                    image_desc(width,height,DXGI_FORMAT_R32G32B32A32_FLOAT),
                    D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
                D3D12_UNORDERED_ACCESS_VIEW_DESC av{};
                av.ViewDimension=D3D12_UAV_DIMENSION_TEXTURE2D;
                av.Format=DXGI_FORMAT_R32G32B32A32_FLOAT;
                auto h=heap_->GetCPUDescriptorHandleForHeapStart();
                h.ptr+=stride*(10u+i);
                device_->CreateUnorderedAccessView(rt6_radiance_mean_[i].Get(),nullptr,&av,h);
            }
            // S20B: independent physical typed AOVs for RW-owned reconstruction.
            const DXGI_FORMAT canonicalFormats[4]={DXGI_FORMAT_R32G32B32A32_FLOAT,
                DXGI_FORMAT_R32G32B32A32_FLOAT,DXGI_FORMAT_R32_UINT,DXGI_FORMAT_R32G32_FLOAT};
            for(UINT i=0;i<4u;++i){
                D3D12_FEATURE_DATA_FORMAT_SUPPORT support{};
                support.Format=canonicalFormats[i];
                checked(device_->CheckFeatureSupport(D3D12_FEATURE_FORMAT_SUPPORT,&support,sizeof(support)),
                    "RW_RT_S20B_CANONICAL_FORMAT_QUERY_FAILED");
                if((support.Support1&D3D12_FORMAT_SUPPORT1_TEXTURE2D)==0||
                   (support.Support2&D3D12_FORMAT_SUPPORT2_UAV_TYPED_STORE)==0)
                    throw std::runtime_error("RW_RT_S20B_CANONICAL_TYPED_UAV_UNSUPPORTED");
                rt6_canonical_[i]=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
                    image_desc(width,height,canonicalFormats[i]),D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
                D3D12_UNORDERED_ACCESS_VIEW_DESC av{};
                av.ViewDimension=D3D12_UAV_DIMENSION_TEXTURE2D;
                av.Format=canonicalFormats[i];
                auto h=heap_->GetCPUDescriptorHandleForHeapStart();
                h.ptr+=stride*(12u+i);
                device_->CreateUnorderedAccessView(rt6_canonical_[i].Get(),nullptr,&av,h);
            }
            // S20D: per-dispatch canonical radiance, raw guide, coverage and
            // first-sample identity. All UAV resources stay on the same device.
            const DXGI_FORMAT sampleFormat=DXGI_FORMAT_R32G32B32A32_FLOAT;
            const UINT sampleStride=device_->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
            for(UINT i=0;i<3u;++i){
                rt6_samples_[i]=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
                    image_desc(width,height,sampleFormat),D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
                D3D12_UNORDERED_ACCESS_VIEW_DESC sampleUav{};
                sampleUav.ViewDimension=D3D12_UAV_DIMENSION_TEXTURE2D;
                sampleUav.Format=sampleFormat;
                auto h=heap_->GetCPUDescriptorHandleForHeapStart();h.ptr+=sampleStride*(16u+i);
                device_->CreateUnorderedAccessView(rt6_samples_[i].Get(),nullptr,&sampleUav,h);
            }
            // S176: on image rebuild, install a typed null until a non-RR viewport needs Le.
            primary_emission_mean_.Reset();
            { D3D12_UNORDERED_ACCESS_VIEW_DESC leUav{};leUav.ViewDimension=D3D12_UAV_DIMENSION_TEXTURE2D;leUav.Format=sampleFormat;
              auto leHandle=heap_->GetCPUDescriptorHandleForHeapStart();leHandle.ptr+=sampleStride*rw_rt_material_maps::primary_emission_uav;
              device_->CreateUnorderedAccessView(nullptr,nullptr,&leUav,leHandle); }
            rt6_coverage_=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
                image_desc(width,height,DXGI_FORMAT_R32G32_FLOAT),D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
            rt6_identity_anchor_=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
                image_desc(width,height,DXGI_FORMAT_R32_UINT),D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
            for(UINT i=0;i<2u;++i){
                D3D12_UNORDERED_ACCESS_VIEW_DESC coverageUav{};
                coverageUav.ViewDimension=D3D12_UAV_DIMENSION_TEXTURE2D;
                coverageUav.Format=i==0u?DXGI_FORMAT_R32G32_FLOAT:DXGI_FORMAT_R32_UINT;
                auto h=heap_->GetCPUDescriptorHandleForHeapStart();h.ptr+=sampleStride*(19u+i);
                device_->CreateUnorderedAccessView(i==0u?rt6_coverage_.Get():rt6_identity_anchor_.Get(),nullptr,&coverageUav,h);
            }
            // t8: typed null SRV until the TEST lane lazily allocates an
            // extra previous-ViewZ image; ordinary RELAX allocates no depth atlas.
            { D3D12_SHADER_RESOURCE_VIEW_DESC depthSrv{};
              depthSrv.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
              depthSrv.Format=DXGI_FORMAT_R32_FLOAT;
              depthSrv.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;
              depthSrv.Texture2D.MipLevels=1u;
              auto h=heap_->GetCPUDescriptorHandleForHeapStart();h.ptr+=sampleStride*26u;
              device_->CreateShaderResourceView(nullptr,&depthSrv,h);
            }
            // 0F-4B1: fully typed null views in MAIN; allocation only in TEST.
            {
                D3D12_UNORDERED_ACCESS_VIEW_DESC seedUav{};
                seedUav.ViewDimension=D3D12_UAV_DIMENSION_TEXTURE2D;
                seedUav.Format=DXGI_FORMAT_R32_UINT;
                auto seedHandle=heap_->GetCPUDescriptorHandleForHeapStart();seedHandle.ptr+=stride*21u;
                device_->CreateUnorderedAccessView(nullptr,nullptr,&seedUav,seedHandle);
                // Unused in MAIN. Keep every u0..u23 descriptor initialized,
                // even when only TEST creates previous-space gradient resources.
                for(UINT i=0;i<2u;++i){
                    auto gradientUav=heap_->GetCPUDescriptorHandleForHeapStart();
                    gradientUav.ptr+=stride*(22u+i);
                    device_->CreateUnorderedAccessView(nullptr,nullptr,&seedUav,gradientUav);
                }
                for(UINT i=0;i<3u;++i){
                    D3D12_SHADER_RESOURCE_VIEW_DESC srv{};
                    srv.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
                    srv.Format=i==2u?DXGI_FORMAT_R32_UINT:DXGI_FORMAT_R32G32B32A32_FLOAT;
                    srv.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;
                    srv.Texture2D.MipLevels=1u;
                    auto h=heap_->GetCPUDescriptorHandleForHeapStart();h.ptr+=stride*(27u+i);
                    device_->CreateShaderResourceView(nullptr,&srv,h);
                }
            }
            rr_primary_material_.Reset();
            { D3D12_UNORDERED_ACCESS_VIEW_DESC v{};v.ViewDimension=D3D12_UAV_DIMENSION_TEXTURE2D;
              v.Format=DXGI_FORMAT_R32G32B32A32_FLOAT;
              auto h=heap_->GetCPUDescriptorHandleForHeapStart();h.ptr+=stride*rw_rt_material_maps::rr_primary_uav;
              device_->CreateUnorderedAccessView(nullptr,nullptr,&v,h); }
            rr_primary_coat_.Reset();
            { D3D12_UNORDERED_ACCESS_VIEW_DESC v{};v.ViewDimension=D3D12_UAV_DIMENSION_TEXTURE2D;
              v.Format=DXGI_FORMAT_R32G32B32A32_FLOAT;
              auto h=heap_->GetCPUDescriptorHandleForHeapStart();h.ptr+=stride*rw_rt_material_maps::rr_coat_uav;
              device_->CreateUnorderedAccessView(nullptr,nullptr,&v,h); }
            for(auto& diagnosticMean:rt6_studio_signal_mean_)diagnosticMean.Reset();
            for(UINT i=0;i<2u;++i){
                D3D12_UNORDERED_ACCESS_VIEW_DESC v{};
                v.ViewDimension=D3D12_UAV_DIMENSION_TEXTURE2D;
                v.Format=DXGI_FORMAT_R32G32B32A32_FLOAT;
                auto h=heap_->GetCPUDescriptorHandleForHeapStart();h.ptr+=stride*(30u+i);
                device_->CreateUnorderedAccessView(nullptr,nullptr,&v,h);
            }
            rt6_previous_viewz_.Reset();test_depth_ready_=false;pending_test_depth_=false;
            for(auto& r:rt6_previous_direct_)r.Reset();
            rt6_current_nee_seed_.Reset();rt6_previous_nee_seed_.Reset();
            rt6_previous_nee_ready_=false;rt6_pending_nee_snapshot_=false;
            for(auto& gradient:rt6_previous_space_gradient_)gradient.Reset();
            rt6_previous_geometry_.Reset();rt6_confidence_filter_heap_.Reset();
            rt6_gradient_clear_cpu_heap_.Reset();
            for(auto& texture:rt6_neutral_confidence_)texture.Reset();
            rt6_confidence_clear_cpu_heap_.Reset();
            setup_vendor_pack_descriptors();
            relax_diffuse_=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
                image_desc(width,height,DXGI_FORMAT_R16G16B16A16_FLOAT),D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
            relax_specular_=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
                image_desc(width,height,DXGI_FORMAT_R16G16B16A16_FLOAT),D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
            // S20F_2A: do not allocate a full-size QA-only surface in production.
            // It is created lazily for validation views after ensure_image().
            relax_validation_.Reset();
            rt_taa_output_.Reset();
            rt_taa_hdr_input_.Reset();rt_taa_hdr_heap_.Reset();
            rt_dlaa_hdr_input_.Reset();rt_dlaa_hdr_heap_.Reset();
            viewer_beauty_texture_.Reset();viewer_beauty_heap_.Reset();
            for(auto& v:rt_taa_color_)v.Reset();
            for(auto& v:rt_taa_geometry_)v.Reset();
            for(auto& v:rt_taa_id_)v.Reset();
            for(auto& v:rt_taa_heap_)v.Reset();
            rt_taa_history_valid_=false;rt_taa_pending_=false;
            rt_taa_selected_=false;rt_taa_read_=0u;
            relax_composed_=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
                image_desc(presentW,presentH,DXGI_FORMAT_R8G8B8A8_UNORM),D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
            setup_compose_descriptors();
            if(rt_edge_aa_pso_||rt_coverage_pso_){
                rt_edge_aa_output_=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
                    image_desc(presentW,presentH,DXGI_FORMAT_R8G8B8A8_UNORM),
                    D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
                setup_rt_edge_aa_descriptors();
            }
        }
        w_=width;h_=height;present_w_=presentW;present_h_=presentH;
        ++s20f1_generation_; // committed image/descriptor generation; no new GPU allocation
        samples_=0;history_valid_=false;motion_history_valid_=false;
        compose_exposure_valid_=false;
        nrd_temporal_.invalidate();pending_fenced_history_=false;pending_native_only_=false;
    }
public:
    void set_managed_render_profile(uint32_t profile){
        if(profile>1u)throw std::runtime_error("RW_RT_PROFILE_REQUEST_INVALID");
        managed_profile_=profile?rw_rt_interactive::Profile::Interactive:rw_rt_interactive::Profile::Progressive;
        // Changing profile invalidates history within the next record() call,
        // not during a previous in-flight GPU frame.
    }
    // S168: same effective profile for texture upload/cache and record admission.
    rw_rt_interactive::Profile requested_render_profile() const {
        wchar_t profileText[32]{};
        const DWORD profileLen=GetEnvironmentVariableW(L"RW_GPU_RT_RENDER_PROFILE",profileText,32);
        if(profileLen>=32u)throw std::runtime_error("RW_RT_PROFILE_ENV_TOO_LONG");
        return managed_profile_!=rw_rt_interactive::Profile::Invalid?
            managed_profile_:rw_rt_interactive::parse(std::wstring_view(profileText,profileLen));
    }
    ~SharedIntegrator(){
        destroy_bridge_context();
        if(bridge_module_)FreeLibrary(bridge_module_);
    }
    // S20F_0B: enumerate existing GPU resources only. No ownership changes,
    // AddRef, SRV/UAV transitions, heap allocations, or temporary GPU work.
    template<class Emit> void enumerate_memory_resources(Emit&& emit)const {
        emit("rt.output",output_.Get());emit("rt.hdr_mean",hdr_.Get());
        emit("rt.sbt",sbt_.Get());emit("rt.final_short_sbt",final_short_sbt_.Get());emit("rt.final_long_sbt",final_long_sbt_.Get());emit("rt.gas_long_sbt",gas_long_sbt_.Get());emit("rt.surfaces",surfaces_.Get());
        emit("rt.material_corners",material_corner_buffer_.Get());
        emit("rt.normals",normals_.Get());emit("rt.environment_alias",env_alias_.Get());
        emit("rt.dynamic_lights",rt6_lights_.Get());
        emit("rt.dynamic_light_metadata",rt6_light_metadata_.Get());
        for(unsigned i=0;i<8u;++i){
            const char* names[]={"rt.aov0","rt.aov1","rt.aov2","rt.aov3",
                "rt.aov4","rt.aov5","rt.aov6","rt.aov7"};
            emit(names[i],rt3b_aov_[i].Get());
        }
        emit("rt.mean.diffuse",rt6_radiance_mean_[0].Get());
        emit("rt.mean.primary_emission",primary_emission_mean_.Get());
        emit("rt.mean.specular",rt6_radiance_mean_[1].Get());
        for(unsigned i=0;i<4u;++i){
            const char* names[]={"rt.canonical0","rt.canonical1","rt.canonical2","rt.canonical3"};
            emit(names[i],rt6_canonical_[i].Get());
        }
        for(unsigned i=0;i<3u;++i){
            const char* names[]={"rt.sample0","rt.sample1","rt.sample2"};
            emit(names[i],rt6_samples_[i].Get());
        }
        emit("rt.coverage",rt6_coverage_.Get());emit("rt.identity_anchor",rt6_identity_anchor_.Get());
        emit("rt.motion_test_previous_viewz",rt6_previous_viewz_.Get());
        emit("rt.motion_test_previous_geometry",rt6_previous_geometry_.Get());
        emit("rt.motion_test_gradient_diff",rt6_previous_space_gradient_[0].Get());
        emit("rt.motion_test_gradient_spec",rt6_previous_space_gradient_[1].Get());
        emit("rt.reconstructed_diffuse",relax_diffuse_.Get());
        emit("rt.reconstructed_specular",relax_specular_.Get());
        emit("rt.validation",relax_validation_.Get());
        emit("rt.composed",relax_composed_.Get());
        emit("rt.edge_aa_output",rt_edge_aa_output_.Get());
        emit("rt.previous_instances",previous_instance_upload_.Get()); // tiny GPU-only upload SRV
    }
    uint32_t s20f1_recorded_pass_mask()const noexcept{return s20f1_pass_mask_;}
    uint32_t s20f1_diagnostic_view()const noexcept{return s20f1_view_;}
    uint32_t s20f1_render_scale()const noexcept{return s20f1_scale_percent_;}
    uint32_t s20f1_backend()const noexcept{return s20f1_backend_;}
    uint32_t s20f1_internal_width()const noexcept{return w_;}
    uint32_t s20f1_internal_height()const noexcept{return h_;}
    uint64_t s20f1_resource_generation()const noexcept{return s20f1_generation_;}
    bool s20f1_interactive_profile()const noexcept{return interactive_active_;}
    rw_rt_aa0b::Receipt aa0b_post_fence_receipt()const noexcept{return aa_last_fenced_frame_;}
    uint32_t s20f1_object_motion_valid_count()const noexcept{return last_object_motion_valid_count_;}
    uint32_t s20f1_object_motion_moving_count()const noexcept{return last_object_motion_moving_count_;}
    uint32_t s20f1_observed_moving_frames()const noexcept{return observed_moving_frames_;}
    uint32_t s20f1_moving_history_resets()const noexcept{return moving_history_resets_;}
    bool s20f1_object_motion_metadata()const noexcept{return last_object_motion_metadata_;}
    uint32_t interactive_frame_index()const noexcept{return interactive_frame_index_;}
    uint32_t s20f1_stochastic_sample_index()const noexcept{return last_recorded_stochastic_index_;}
    uint32_t nrd_dispatches()const noexcept{return nrd_dispatch_count_;}
    int material_table_hit()const noexcept{return last_material_table_hit_;}
    uint32_t material_srv_writes()const noexcept{return last_material_srv_writes_;}
    uint32_t material_buffer_uploads()const noexcept{return last_material_buffer_uploads_;}
    uint32_t nrd_frame_index()const noexcept{return last_nrd_frame_index_;}
    uint32_t nrd_history_reset()const noexcept{return last_nrd_reset_;}
    bool available()const noexcept{return state_ && root_ && sbt_;}

    // VIEW-0D3 capture-only. Dispatches the exact accepted reconstruction
    // function into a temporary FP32 UAV at INTERNAL DXR extent, after RELAX.
    // The production SDR compositor is never changed or overwritten.
    void record_viewer_beauty(ID3D12GraphicsCommandList4* list){
        if(viewer_beauty_dxil_.empty())
            throw std::runtime_error("VIEW0D3_BEAUTY_DXIL_MISSING");
        if(!compose_heap_ || !compose_root_ || !relax_diffuse_ || !relax_specular_)
            throw std::runtime_error("VIEW0D3_RELAX_COMPOSITOR_NOT_READY");
        if(!viewer_beauty_pso_){
            D3D12_COMPUTE_PIPELINE_STATE_DESC ps{};
            ps.pRootSignature=compose_root_.Get();
            ps.CS={viewer_beauty_dxil_.data(),viewer_beauty_dxil_.size()};
            checked(device_->CreateComputePipelineState(&ps,
                IID_PPV_ARGS(viewer_beauty_pso_.GetAddressOf())),
                "VIEW0D3_BEAUTY_PSO_CREATE_FAILED");
        }
        viewer_beauty_texture_=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
            image_desc(w_,h_,DXGI_FORMAT_R32G32B32A32_FLOAT),
            D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        D3D12_DESCRIPTOR_HEAP_DESC desc{};
        desc.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        desc.NumDescriptors=26u;desc.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
        ComPtr<ID3D12DescriptorHeap> heap;
        checked(device_->CreateDescriptorHeap(&desc,IID_PPV_ARGS(heap.GetAddressOf())),
            "VIEW0D3_BEAUTY_HEAP_CREATE_FAILED");
        const UINT step=device_->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        auto cpu=heap->GetCPUDescriptorHandleForHeapStart();
        D3D12_UNORDERED_ACCESS_VIEW_DESC u{};
        u.ViewDimension=D3D12_UAV_DIMENSION_TEXTURE2D;
        u.Format=DXGI_FORMAT_R32G32B32A32_FLOAT;
        device_->CreateUnorderedAccessView(viewer_beauty_texture_.Get(),nullptr,&u,cpu);
        cpu.ptr+=step;
        auto composeCpu=compose_cpu_heap_->GetCPUDescriptorHandleForHeapStart();
        composeCpu.ptr+=step;
        device_->CopyDescriptorsSimple(25u,cpu,composeCpu,D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        ID3D12Resource* inputs[]={relax_diffuse_.Get(),relax_specular_.Get(),
            rt3b_aov_[5].Get(),rt3b_aov_[6].Get(),output_.Get(),rt3b_aov_[3].Get(),
            rt3b_aov_[2].Get(),rt3b_aov_[7].Get(),rt3b_aov_[4].Get(),rt3b_aov_[1].Get(),
            rt6_radiance_mean_[1].Get(),relax_validation_.Get(),rt6_radiance_mean_[0].Get(),
            rt6_canonical_[0].Get(),rt6_canonical_[1].Get(),rt6_canonical_[2].Get(),
            rt6_canonical_[3].Get(),rt6_coverage_.Get(),rt6_identity_anchor_.Get(),
            hdr_.Get(),rt6_samples_[0].Get(),rt6_samples_[1].Get(),
            rt6_studio_signal_mean_[0].Get(),rt6_studio_signal_mean_[1].Get(),primary_emission_mean_.Get()};
        for(auto* r:inputs)if(r)transition(list,r,D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
            D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE);
        ID3D12DescriptorHeap* heaps[]={heap.Get()};list->SetDescriptorHeaps(1u,heaps);
        list->SetComputeRootSignature(compose_root_.Get());
        auto uav=heap->GetGPUDescriptorHandleForHeapStart();auto srv=uav;srv.ptr+=step;
        list->SetComputeRootDescriptorTable(0u,uav);
        list->SetComputeRootDescriptorTable(1u,srv);
        auto params=rt_taa_compose_params_;
        // Existing compose parameters include exactly the accepted QA view,
        // factors and frame matrices; override DISPLAY extent to internal.
        params[0]=w_;params[1]=h_;params[4]=w_;params[5]=h_;
        list->SetComputeRoot32BitConstants(2u,40u,params.data(),0u);
        list->SetPipelineState(viewer_beauty_pso_.Get());
        list->Dispatch((w_+7u)/8u,(h_+7u)/8u,1u);
        D3D12_RESOURCE_BARRIER barrier{};barrier.Type=D3D12_RESOURCE_BARRIER_TYPE_UAV;
        barrier.UAV.pResource=viewer_beauty_texture_.Get();list->ResourceBarrier(1u,&barrier);
        for(auto* r:inputs)if(r)transition(list,r,D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
            D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        // Local descriptor heap is retained in capture state until the
        // borrowed list has completed; D3D12 only references descriptors
        // while GPU executes the recorded command list.
        viewer_beauty_heap_=heap;
    }
    // A single explicit capture at requested SPP. Environment variables are
    // sampled only on the borrowed render thread. ROI is internal-pixel space.
    void pfc2_record_capture(ID3D12GraphicsCommandList4* list,uint32_t qa,bool interactive,bool converged=false,bool finalReference=false,bool finalAdaptive=false){
        if(interactive||!rt3c2b_enabled_||pfc2_pending_)return;
        // PFC2C: an explicit per-frame request token permits repeated captures
        // in one Pilot-managed project, without restarting the GPU session.
        wchar_t token[96]{};
        const DWORD tokenSize=GetEnvironmentVariableW(L"RW_GPU_PFC2B_CAPTURE_TOKEN",token,96);
        if(tokenSize>=96u)throw std::runtime_error("RW_PFC2C_CAPTURE_TOKEN_INVALID");
        if(tokenSize && pfc2_capture_token_!=token){
            pfc2_capture_token_=token;
            pfc2_done_=false;
        }
        if(pfc2_done_)return;
        // Do not export stale RELAX outputs when RAW/Spatial/REBLUR is selected.
        const bool gasNumeric=gas_probe_>=6u&&qa==107u&&!finalReference;
        wchar_t opticalFlag[2]{};
        const bool opticalNumeric=optical_scene_&&qa==107u&&!finalReference&&!gasNumeric&&GetEnvironmentVariableW(L"RW_GPU_OPTICAL_QA_HDR",opticalFlag,2u)==1u&&opticalFlag[0]==L'1';
        if(rw_rt_reconstruction::from_view(qa)!=rw_rt_reconstruction::Backend::Relax&&!gasNumeric&&!opticalNumeric)return;
        wchar_t directory[1024]{};
        const DWORD n=GetEnvironmentVariableW(L"RW_GPU_PFC2B_CAPTURE_DIR",directory,1024);
        if(n==0u)return;
        if(n>=1024u)throw std::runtime_error("RW_PFC2B_CAPTURE_PATH_TOO_LONG");
        wchar_t sampleText[32]{};
        const DWORD count=GetEnvironmentVariableW(L"RW_GPU_PFC2B_CAPTURE_SPP",sampleText,32);
        if(count>=32u)throw std::runtime_error("RW_PFC2B_SPP_ENV_INVALID");
        // NEXT also works at converged target SPP: copy the existing GPU
        // accumulators with no new ray or change to physical FP32 history.
        const uint32_t captureSpp=converged?samples_:samples_+1u;
        uint32_t requested=512u;
        if(count && std::wcscmp(sampleText,L"NEXT")==0){requested=captureSpp;}
        else if(count){
            wchar_t* end=nullptr;
            const unsigned long v=std::wcstoul(sampleText,&end,10);
            if(!end||*end!=L'\0'||v<1ul||v>65535ul)
                throw std::runtime_error("RW_PFC2B_SPP_ENV_INVALID");
            requested=uint32_t(v);
        }
        if(captureSpp<requested)return;
        if(captureSpp>requested){pfc2_done_=true;return;}
        wchar_t fullFlag[8]{};
        const DWORD fullSize=GetEnvironmentVariableW(L"RW_GPU_PFC2B_CAPTURE_FULL_HDR",fullFlag,8);
        if(fullSize>=8u)throw std::runtime_error("VIEW0D2_FULL_HDR_ENV_INVALID");
        const bool full=fullSize==1u&&fullFlag[0]==L'1';
        wchar_t beautyFlag[8]{};
        const DWORD beautySize=GetEnvironmentVariableW(L"RW_GPU_PFC2B_CAPTURE_BEAUTY",beautyFlag,8);
        if(beautySize>=8u)throw std::runtime_error("VIEW0D3_BEAUTY_ENV_INVALID");
        const bool beauty=beautySize==1u&&beautyFlag[0]==L'1';
        if(gasNumeric&&(!full||beauty))throw std::runtime_error("RW_GAS_NUMERIC_FULL_ONLY");
        if(opticalNumeric&&(!full||beauty))throw std::runtime_error("RW_OPTICAL_NUMERIC_FULL_ONLY");
        if(beauty && !full)throw std::runtime_error("VIEW0D3_BEAUTY_FULL_ONLY");
        if(full && (w_==0u||h_==0u||w_>4096u||h_>4096u||
                    uint64_t(w_)*h_>8400000ull))
            throw std::runtime_error("VIEW0D2_HDR_FULL_EXTENT_EXCEEDS_LIMIT");
        uint32_t x=(w_>128u)?(w_-128u)/2u:0u;
        uint32_t y=(h_>128u)?(h_-128u)/2u:0u;
        uint32_t width=std::min(128u,w_),height=std::min(128u,h_);
        wchar_t roi[96]{};
        const DWORD roiSize=GetEnvironmentVariableW(L"RW_GPU_PFC2B_CAPTURE_ROI",roi,96);
        if(roiSize>=96u)throw std::runtime_error("RW_PFC2B_ROI_ENV_INVALID");
        // PFC2D: the managed RW08 viewport uses normalized click coordinates.
        // Convert against the ACTUAL internal DXR target (which may be 50/75/100%
        // of the Wry display), not against DOM pixels or the swapchain extent.
        wchar_t center[96]{};
        const DWORD centerSize=GetEnvironmentVariableW(L"RW_GPU_PFC2B_CAPTURE_CENTER",center,96);
        if(centerSize>=96u)throw std::runtime_error("RW_PFC2D_CENTER_ENV_INVALID");
        if(!full && centerSize){
            float u=0.f,v=0.f;unsigned size=0;wchar_t extra=0;
            if(swscanf_s(center,L"%f,%f,%u%c",&u,&v,&size,&extra,1)!=3 ||
               !std::isfinite(u)||!std::isfinite(v)||u<0.f||u>1.f||v<0.f||v>1.f||
               (size!=64u&&size!=128u&&size!=256u))
                throw std::runtime_error("RW_PFC2D_CENTER_ENV_INVALID");
            width=std::min(size,w_);height=std::min(size,h_);
            const int ix=static_cast<int>(u*float(w_));
            const int iy=static_cast<int>(v*float(h_));
            x=static_cast<uint32_t>(std::clamp(ix-int(width/2u),0,int(w_-width)));
            y=static_cast<uint32_t>(std::clamp(iy-int(height/2u),0,int(h_-height)));
        }else if(!full && roiSize){
            unsigned rx=0,ry=0,rw=0,rh=0;wchar_t extra=0;
            if(swscanf_s(roi,L"%u,%u,%u,%u%c",&rx,&ry,&rw,&rh,&extra,1)!=4 ||
                !rw||!rh||rw>256u||rh>256u||rx>=w_||ry>=h_||
                rw>w_-rx||rh>h_-ry)
                throw std::runtime_error("RW_PFC2B_ROI_ENV_INVALID");
            x=rx;y=ry;width=rw;height=rh;
        }
        if(full){x=0u;y=0u;width=w_;height=h_;}
        std::vector<Pfc2Channel> channels;
        auto add=[&](const char* name,ID3D12Resource* texture,DXGI_FORMAT format,uint32_t components){
            if(!texture)throw std::runtime_error("RW_PFC2B_CAPTURE_AOV_MISSING");
            channels.push_back({name,texture,format,components,{}});
        };
        if(beauty){
            record_viewer_beauty(list);
            add("beauty_hdr",viewer_beauty_texture_.Get(),DXGI_FORMAT_R32G32B32A32_FLOAT,4);
        }else add("physical_hdr",hdr_.Get(),DXGI_FORMAT_R32G32B32A32_FLOAT,4);
        if(finalReference&&full&&!beauty)add("final_sample_state",rt6_coverage_.Get(),DXGI_FORMAT_R32G32_FLOAT,2);
        wchar_t liveFlag[8]{};
        const bool finalLive=finalReference&&full&&!beauty&&GetEnvironmentVariableW(L"RW_GPU_FINAL_LIVE_PREVIEW",liveFlag,8)==1u&&liveFlag[0]==L'1';
        wchar_t guideFlag[8]{};
        const bool finalGuides=finalReference&&full&&!beauty&&!finalLive&&GetEnvironmentVariableW(L"RW_GPU_FINAL_GUIDES",guideFlag,8)==1u&&guideFlag[0]==L'1';
        if(finalGuides&&optical_scene_)throw std::runtime_error("FINAL_SSS_GUIDES_UNSUPPORTED");
        if(finalGuides){
            add("final_albedo",rt6_radiance_mean_[0].Get(),DXGI_FORMAT_R32G32B32A32_FLOAT,4);
            add("final_normal",rt6_radiance_mean_[1].Get(),DXGI_FORMAT_R32G32B32A32_FLOAT,4);
        }
        if(!full){
        add("current_diffuse",rt6_samples_[0].Get(),DXGI_FORMAT_R32G32B32A32_FLOAT,4);
        add("current_specular",rt6_samples_[1].Get(),DXGI_FORMAT_R32G32B32A32_FLOAT,4);
        add("mean_diffuse",rt6_radiance_mean_[0].Get(),DXGI_FORMAT_R32G32B32A32_FLOAT,4);
        add("mean_specular",rt6_radiance_mean_[1].Get(),DXGI_FORMAT_R32G32B32A32_FLOAT,4);
        add("hit_t_mm",rt6_canonical_[3].Get(),DXGI_FORMAT_R32G32_FLOAT,2);
        add("diffuse_factor",rt3b_aov_[5].Get(),DXGI_FORMAT_R16G16B16A16_FLOAT,4);
        add("specular_factor",rt3b_aov_[6].Get(),DXGI_FORMAT_R16G16B16A16_FLOAT,4);
        add("relax_diffuse",relax_diffuse_.Get(),DXGI_FORMAT_R16G16B16A16_FLOAT,4);
        add("relax_specular",relax_specular_.Get(),DXGI_FORMAT_R16G16B16A16_FLOAT,4);
        if(qa==161u || qa==163u){
            add("studio_direct_mean",rt6_studio_signal_mean_[0].Get(),DXGI_FORMAT_R32G32B32A32_FLOAT,4);
            add("other_specular_mean",rt6_studio_signal_mean_[1].Get(),DXGI_FORMAT_R32G32B32A32_FLOAT,4);
        }
        }
        uint64_t cursor=0;
        for(auto& c:channels){
            D3D12_RESOURCE_DESC desc=image_desc(width,height,c.format);
            UINT64 needed=0;
            cursor=(cursor+511ull)&~511ull;
            device_->GetCopyableFootprints(&desc,0,1,cursor,&c.layout,nullptr,nullptr,&needed);
            const uint64_t end=c.layout.Offset+uint64_t(c.layout.Footprint.RowPitch)*height;
            if(end<=cursor||needed==0u)throw std::runtime_error("RW_PFC2B_FOOTPRINT_INVALID");
            cursor=end;
        }
        if(cursor>(finalGuides?480ull:(finalReference&&full?224ull:(full?144ull:16ull)))*1024ull*1024ull)
            throw std::runtime_error("RW_PFC2B_CAPTURE_BUDGET_EXCEEDED");
        auto readback=create(device_.Get(),D3D12_HEAP_TYPE_READBACK,
            buffer_desc(cursor),D3D12_RESOURCE_STATE_COPY_DEST);
        const D3D12_BOX roiBox={x,y,0u,x+width,y+height,1u};
        for(auto& c:channels){
            transition(list,c.source,D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                D3D12_RESOURCE_STATE_COPY_SOURCE);
            D3D12_TEXTURE_COPY_LOCATION src{};
            src.pResource=c.source;src.Type=D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX;
            D3D12_TEXTURE_COPY_LOCATION dst{};
            dst.pResource=readback.Get();dst.Type=D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT;
            dst.PlacedFootprint=c.layout;
            list->CopyTextureRegion(&dst,0u,0u,0u,&src,&roiBox);
            transition(list,c.source,D3D12_RESOURCE_STATE_COPY_SOURCE,
                D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        }
        pfc2_channels_=std::move(channels);pfc2_readback_=std::move(readback);
        pfc2_dir_=std::filesystem::path(directory);pfc2_bytes_=cursor;
        pfc2_x_=x;pfc2_y_=y;pfc2_w_=width;pfc2_h_=height;
        pfc2_spp_=captureSpp;pfc2_qa_=qa;pfc2_full_hdr_=full;pfc2_beauty_hdr_=beauty;
        pfc2_final_reference_=finalReference;pfc2_final_adaptive_=finalReference&&finalAdaptive;
        pfc2_live_preview_=finalLive;
        pfc2_generation_=s20f1_generation_;pfc2_hash_=last_hash_;
        pfc2_pending_=true;
    }
    // Must run only after raster submit() and its existing completion fence.
    // Writes are opt-in, bounded and never affect accepted GPU frame output.
    void pfc2_finish_capture(){
        if(!pfc2_pending_||!pfc2_readback_)return;
        struct Guard{bool& pending;bool& done;~Guard(){pending=false;done=true;}}guard{pfc2_pending_,pfc2_done_};
        const D3D12_RANGE read={0u,SIZE_T(pfc2_bytes_)};
        void* mapped=nullptr;
        checked(pfc2_readback_->Map(0,&read,&mapped),"RW_PFC2B_READBACK_MAP_FAILED");
        const auto* raw=static_cast<const uint8_t*>(mapped);
        try{
            std::filesystem::create_directories(pfc2_dir_);
            if(pfc2_live_preview_){
                // CPU box reduction of the FENCED physical HDR, no new GPU submission.
                // The single slot is published atomically only after a complete file.
                if(pfc2_channels_.size()!=2u||std::strcmp(pfc2_channels_.front().name,"physical_hdr")!=0||std::strcmp(pfc2_channels_[1].name,"final_sample_state")!=0)
                    throw std::runtime_error("FINAL_PREVIEW_PHYSICAL_HDR_REQUIRED");
                const auto& c=pfc2_channels_.front();
                const auto pending=pfc2_dir_/"final_live.rgba32f.part";
                const auto ready=pfc2_dir_/"final_live.rgba32f";
                std::ofstream file(pending,std::ios::binary|std::ios::trunc);
                if(!file||!rw_final_preview::write(file,raw+c.layout.Offset,c.layout.Footprint.RowPitch,pfc2_w_,pfc2_h_,pfc2_spp_,raw+pfc2_channels_[1].layout.Offset,pfc2_channels_[1].layout.Footprint.RowPitch))
                    throw std::runtime_error("FINAL_PREVIEW_WRITE_FAILED");
                file.close();if(!file)throw std::runtime_error("FINAL_PREVIEW_CLOSE_FAILED");
                std::filesystem::rename(pending,ready);
            }else if(pfc2_full_hdr_){
                // Opt-in only. Stream physical FP32 rows directly; no extra AOVs,
                // no per-pixel heap duplication, no changes to RELAX/AA outputs.
                const std::string stem="viewer_full_spp"+std::to_string(pfc2_spp_)+
                    "_qa"+std::to_string(pfc2_qa_);
                const bool gasNumeric=gas_probe_>=6u&&pfc2_qa_==107u&&!pfc2_final_reference_;
                const std::string filename=stem+(gasNumeric?"_gas_numeric.f32le":pfc2_beauty_hdr_?"_beauty_hdr.f32le":"_physical_hdr.f32le");
                const auto& c=pfc2_channels_.front();
                const bool finalGuides=pfc2_final_reference_&&pfc2_channels_.size()==4u;
                if(pfc2_channels_.size()!=(finalGuides?4u:(pfc2_final_reference_?2u:1u))||
                   std::strcmp(c.name,pfc2_beauty_hdr_?"beauty_hdr":"physical_hdr")!=0)
                    throw std::runtime_error("VIEW0D2_PHYSICAL_HDR_ONLY_REQUIRED");
                rw_final_preview::SampleStats finalStats{};
                if(pfc2_final_reference_){
                    const auto& sc=pfc2_channels_[1];
                    if(std::strcmp(sc.name,"final_sample_state")!=0||!rw_final_preview::sample_stats(raw+sc.layout.Offset,sc.layout.Footprint.RowPitch,pfc2_w_,pfc2_h_,pfc2_spp_,finalStats)||
                       (!pfc2_final_adaptive_&&(finalStats.min!=pfc2_spp_||finalStats.converged!=0u)))
                        throw std::runtime_error("FINAL_SAMPLE_STATE_INVALID");
                }
                std::ofstream file(pfc2_dir_/filename,std::ios::binary|std::ios::trunc);
                if(!file)throw std::runtime_error("VIEW0D2_FLOAT_OPEN_FAILED");
                std::vector<float> finalRow(pfc2_final_reference_?size_t(pfc2_w_)*4u:0u);
                for(uint32_t yy=0;yy<pfc2_h_;++yy){
                    const auto* scan=raw+c.layout.Offset+uint64_t(yy)*c.layout.Footprint.RowPitch;
                    if(pfc2_final_reference_){
                        // Internal alpha holds Welford M2 ONLY for FINAL; exported alpha remains opaque.
                        std::memcpy(finalRow.data(),scan,size_t(pfc2_w_)*16u);
                        for(uint32_t xx=0;xx<pfc2_w_;++xx)finalRow[size_t(xx)*4u+3u]=1.f;
                        file.write(reinterpret_cast<const char*>(finalRow.data()),std::streamsize(uint64_t(pfc2_w_)*16ull));
                    }else file.write(reinterpret_cast<const char*>(scan),
                        std::streamsize(uint64_t(pfc2_w_)*16ull));
                    if(!file)throw std::runtime_error("VIEW0D2_FLOAT_WRITE_FAILED");
                }
                file.close();
                if(!file)throw std::runtime_error("VIEW0D2_FLOAT_CLOSE_FAILED");
                // FINAL AOVs use the same primary samples, row order and extent as HDR.
                // Keep the averaged XYZ values; do not normalize averaged silhouette normals.
                if(finalGuides){
                    for(size_t i=2;i<4;++i){
                        const auto& guide=pfc2_channels_[i];
                        if(std::strcmp(guide.name,i==2?"final_albedo":"final_normal")!=0)
                            throw std::runtime_error("FINAL_GUIDE_NAME_INVALID");
                        std::ofstream out(pfc2_dir_/(stem+"_"+guide.name+".f32le"),std::ios::binary|std::ios::trunc);
                        if(!out)throw std::runtime_error("FINAL_GUIDE_OPEN_FAILED");
                        if(!rw_final_preview::write_guide_rows(out,raw+guide.layout.Offset,guide.layout.Footprint.RowPitch,pfc2_w_,pfc2_h_))
                            throw std::runtime_error("FINAL_GUIDE_WRITE_FAILED");
                        out.close();if(!out)throw std::runtime_error("FINAL_GUIDE_WRITE_FAILED");
                    }
                }
                // Publish JSON last, after GPU fence and all fully closed pixel files.
                std::ofstream report(pfc2_dir_/(stem+".json"),std::ios::binary|std::ios::trunc);
                if(!report)throw std::runtime_error("VIEW0D2_REPORT_OPEN_FAILED");
                report<<"{\n  \"schema\":\"RW_VIEWER_HDR_FULL_0.1\",\n"
                      <<"  \"status\":\"FENCED_CAPTURE\",\n"
                      <<"  \"colorSpace\":\""<<(gasNumeric?"diagnostic-FP32":"scene-linear-FP32")<<"\",\n"
                      <<"  \"spp\":"<<pfc2_spp_<<",\n  \"qa\":"<<pfc2_qa_
                      <<",\n  \"sourceWidth\":"<<w_<<",\n  \"sourceHeight\":"<<h_
                      <<",\n  \"roi\":[0,0,"<<pfc2_w_<<","<<pfc2_h_<<"],\n"
                      <<"  \"resourceGeneration\":"<<pfc2_generation_
                      <<",\n  \"sourceHash\":"<<pfc2_hash_;
                if(gasNumeric)report<<",\n  \"gasNumericProbe\":"<<gas_probe_;
                if(pfc2_final_reference_)report<<",\n  \"adaptive\":"<<(pfc2_final_adaptive_?"true":"false")
                    <<",\n  \"sampleMin\":"<<finalStats.min<<",\n  \"sampleMax\":"<<finalStats.max
                    <<",\n  \"sampleTotal\":"<<finalStats.total<<",\n  \"convergedPixels\":"<<finalStats.converged;
                if(finalGuides)report<<",\n  \"finalGuides\":{\"schema\":\"RW_FINAL_PRIMARY_GUIDES_0.1\",\"layout\":\"float32_le_rgba\",\"albedo\":\""<<stem<<"_final_albedo.f32le\",\"normal\":\""<<stem<<"_final_normal.f32le\"}";
                report<<",\n  \"channels\":[{\"name\":\""<<(gasNumeric?"gas_numeric":pfc2_beauty_hdr_?"beauty_hdr":"physical_hdr")<<"\",\"file\":\""
                      <<filename<<"\",\"layout\":\"float32_le_interleaved\",\"components\":4}]\n}\n";
                report.close();if(!report)throw std::runtime_error("VIEW0D2_REPORT_WRITE_FAILED");
                std::fprintf(stderr,"[INFO] VIEW0D2_FENCED_HDR_FULL; width=%u; height=%u; spp=%u; qa=%u\n",
                    pfc2_w_,pfc2_h_,pfc2_spp_,pfc2_qa_);
            }else{
            const std::string stem="pfc2b_spp"+std::to_string(pfc2_spp_)+"_qa"+std::to_string(pfc2_qa_);
            std::ofstream report(pfc2_dir_/(stem+".json"),std::ios::binary|std::ios::trunc);
            if(!report)throw std::runtime_error("RW_PFC2B_REPORT_OPEN_FAILED");
            report<<std::setprecision(10)<<"{\n  \"schema\":\"RW_PFC2B_CAPTURE_0.1\",\n"
                  <<"  \"status\":\"FENCED_CAPTURE\",\n  \"spp\":"<<pfc2_spp_
                  <<",\n  \"qa\":"<<pfc2_qa_<<",\n  \"sourceWidth\":"<<w_
                  <<",\n  \"sourceHeight\":"<<h_<<",\n  \"roi\":["
                  <<pfc2_x_<<","<<pfc2_y_<<","<<pfc2_w_<<","<<pfc2_h_<<"],\n"
                  <<"  \"resourceGeneration\":"<<pfc2_generation_
                  <<",\n  \"sourceHash\":"<<pfc2_hash_<<",\n  \"channels\":[\n";
            for(size_t i=0;i<pfc2_channels_.size();++i){
                const auto& c=pfc2_channels_[i];
                const bool half=c.format==DXGI_FORMAT_R16G16B16A16_FLOAT;
                const bool hit=std::strcmp(c.name,"hit_t_mm")==0;
                std::vector<float> values;
                values.reserve(size_t(pfc2_w_)*pfc2_h_*c.components);
                std::vector<float> summary;summary.reserve(size_t(pfc2_w_)*pfc2_h_);
                for(uint32_t yy=0;yy<pfc2_h_;++yy){
                    const auto* scan=raw+c.layout.Offset+uint64_t(yy)*c.layout.Footprint.RowPitch;
                    for(uint32_t xx=0;xx<pfc2_w_;++xx){
                        float px[4]{};
                        for(uint32_t k=0;k<c.components;++k){
                            if(half){uint16_t v=0;std::memcpy(&v,scan+(xx*4u+k)*2u,2u);
                                px[k]=rw_pfc2b::fp16_to_fp32(v);
                            }else std::memcpy(&px[k],scan+(xx*c.components+k)*4u,4u);
                            values.push_back(px[k]);
                        }
                        summary.push_back(hit?std::max(px[0],px[1])*0.001f:
                            rw_pfc2b::luminance(px[0],px[1],px[2]));
                    }
                }
                const std::string filename=stem+"_"+c.name+".f32le";
                std::ofstream file(pfc2_dir_/filename,std::ios::binary|std::ios::trunc);
                if(!file)throw std::runtime_error("RW_PFC2B_CHANNEL_OPEN_FAILED");
                file.write(reinterpret_cast<const char*>(values.data()),
                    std::streamsize(values.size()*sizeof(float)));
                if(!file)throw std::runtime_error("RW_PFC2B_CHANNEL_WRITE_FAILED");
                const auto stats=rw_pfc2b::summarize(summary);
                report<<"    {\"name\":\""<<c.name<<"\",\"file\":\""<<filename
                      <<"\",\"layout\":\"float32_le_interleaved\",\"components\":"<<c.components
                      <<",\"metric\":\""<<(hit?"maxHitT_m":"linearLuminance")
                      <<"\",\"finite\":"<<stats.finite<<",\"nonfinite\":"<<stats.nonfinite
                      <<",\"negative\":"<<stats.negative<<",\"above1\":"<<stats.above1
                      <<",\"above10\":"<<stats.above10<<",\"above100\":"<<stats.above100
                      <<",\"min\":"<<stats.min<<",\"mean\":"<<stats.mean
                      <<",\"p50\":"<<stats.p50<<",\"p95\":"<<stats.p95
                      <<",\"p99\":"<<stats.p99<<",\"max\":"<<stats.max<<"}"
                      <<(i+1u<pfc2_channels_.size() ? ",":"")<<"\n";
            }
            report<<"  ]\n}\n";
            if(!report)throw std::runtime_error("RW_PFC2B_REPORT_WRITE_FAILED");
            std::fprintf(stderr,"[INFO] RW_PFC2B_CAPTURE_FENCED; spp=%u; qa=%u; roi=%u,%u,%u,%u\n",
                pfc2_spp_,pfc2_qa_,pfc2_x_,pfc2_y_,pfc2_w_,pfc2_h_);
            }
        }catch(...){const D3D12_RANGE empty={0,0};pfc2_readback_->Unmap(0,&empty);
            pfc2_readback_.Reset();pfc2_channels_.clear();throw;}
        const D3D12_RANGE empty={0,0};pfc2_readback_->Unmap(0,&empty);
        pfc2_readback_.Reset();pfc2_channels_.clear();
        viewer_beauty_texture_.Reset();viewer_beauty_heap_.Reset();
    }
    bool rr_guides_configured() const noexcept {return rr1b_guides_.configured() && rt3c2b_enabled_;}
    void discard_rr_recording()noexcept{
        rr1b_guides_.discard_recording();
        rr1d_frame_recorded_=false;
    }
    void on_gpu_fence_completed(){
        rr1b_guides_.on_fence_completed();
        if(pfc2_pending_){
            try{pfc2_finish_capture();}
            catch(const std::exception& e){
                std::fprintf(stderr,"[WARN] RW_PFC2B_CAPTURE_FAILED; reason=%s\n",e.what());
            }
        }
        // The borrowed raster queue's submit() completed before this call.
        // No per-pixel proof: only record/selection/copy of commands is known.
        aa_last_fenced_frame_=aa_current_frame_;
        if(aa_last_fenced_frame_.copyRecorded){
            ++aa_fenced_presented_frames_;
            aa_last_fenced_frame_.fenceCompleted=true;
        }
        aa_last_fenced_frame_.presentedFrames=aa_fenced_presented_frames_;
        if(rt_taa_pending_){
            rt_taa_read_=1u-rt_taa_read_;
            rt_taa_history_valid_=true;
            rt_taa_pending_=false;
        }
        if(!rt3d_temporal_||quality_reused_last_frame_)return;
        if(!pending_fenced_history_)throw std::runtime_error("RC83_RT3D_MISSING_PENDING_FRAME");
        if(!pending_native_only_)nrd_temporal_.commit(pending_nrd_content_hash_,pending_nrd_plan_);
        if(pending_test_depth_)test_depth_ready_=true;
        if(rt6_pending_nee_snapshot_)rt6_previous_nee_ready_=true;
        rt6_pending_nee_snapshot_=false;
        previous_stochastic_index_=pending_stochastic_index_;
        previous_stochastic_valid_=true;
        pending_test_depth_=false;
        pending_native_only_=false;
        previous_jitter_=pending_jitter_; // published only after accepted GPU fence
        prev_world_to_view_=pending_world_to_view_;
        prev_view_to_clip_=pending_view_to_clip_;
        previous_world_to_clip_=pending_world_to_clip_;
        geometry_hash_=pending_geometry_hash_;
        motion_history_valid_=true;
        pending_fenced_history_=false;
        if(pending_interactive_){
            ++interactive_frame_index_;pending_interactive_=false;
        }
    }
    // Explicit mode switch invalidates both path-tracer and RELAX histories.
    // Never reuse Interactive frames as RT accumulation inputs.
    void reset_progressive_history() noexcept {
        samples_=0;history_valid_=false;motion_history_valid_=false;
        compose_exposure_valid_=false;
        nrd_temporal_.invalidate();pending_fenced_history_=false;pending_native_only_=false;
        quality_reused_last_frame_=false;
        pending_interactive_=false;interactive_frame_index_=0;
        previous_instance_upload_.Reset();previous_instance_element_count_=0;
        test_depth_ready_=false;pending_test_depth_=false;
        rt6_previous_nee_ready_=false;rt6_pending_nee_snapshot_=false;
        rt_taa_history_valid_=false;rt_taa_pending_=false;rt_taa_selected_=false;
        previous_stochastic_valid_=false;previous_stochastic_index_=0;pending_stochastic_index_=0;
        last_nrd_frame_index_=0;last_nrd_reset_=1;
    }
    uint32_t samples()const noexcept{return samples_;}
    bool rt3b_aov_enabled()const noexcept{return rt3b_aov_enabled_;}
    void configure_final_short_dxil(const std::vector<uint8_t>& dxil){
        if(state_||dxil.size()<128u)throw std::runtime_error("FINAL_SHORT_PATH_DXIL_INIT_ORDER");
        final_short_dxil_=dxil;
    }
    void configure_final_long_dxil(const std::vector<uint8_t>& dxil){
        if(state_||dxil.size()<128u)throw std::runtime_error("FINAL_LONG_PATH_DXIL_INIT_ORDER");
        final_trace_dxil_=dxil;
    }
    void configure_gas_dxil(const std::vector<uint8_t>& dxil){
        if(state_||dxil.empty())throw std::runtime_error("RW_GAS_DXR_INIT_ORDER");
        gas_trace_dxil_=dxil;
    }
    bool gas_configured()const noexcept{return gas_root_&&!gas_trace_dxil_.empty()&&gas_recursion_depth_!=0u;}
    bool gas_available()const noexcept{return gas_root_&&gas_state_&&gas_sbt_;}
    void initialize(ID3D12Device* rasterDevice,const uint8_t* dxil,size_t length,
                    uint32_t recursionDepth=4u,bool guidedEnvironment=false,
                    bool rt3bAov=false,bool rt3c2Frontend=false,
                    bool rt3c2bDenoiser=false,ID3D12CommandQueue* borrowedQueue=nullptr,
                    const uint8_t* composeDxil=nullptr,size_t composeDxilLen=0,
                    const wchar_t* bridgePath=nullptr,bool rt3dTemporal=false,
                    const uint8_t* vendorPackDxil=nullptr,size_t vendorPackLen=0,
                    const uint8_t* rtEdgeAaDxil=nullptr,size_t rtEdgeAaLen=0,
                    const uint8_t* rtCoverageDxil=nullptr,size_t rtCoverageLen=0,
        const uint8_t* historyConfidenceDxil=nullptr,size_t historyConfidenceDxilLen=0,
                    const uint8_t* temporalAaDxil=nullptr,size_t temporalAaDxilLen=0,
                    const uint8_t* hdrAaDxil=nullptr,size_t hdrAaDxilLen=0,
                    const uint8_t* viewerBeautyDxil=nullptr,size_t viewerBeautyDxilLen=0,
                    const uint8_t* aa33Dxil=nullptr,size_t aa33DxilLen=0,
                    const uint8_t* rr1bDxil=nullptr,size_t rr1bDxilLen=0){
        if(!rasterDevice||!dxil||!length)throw std::runtime_error("RC83_RT1B_INIT_INVALID");
        rt2b_guided_=guidedEnvironment;
        rt3b_aov_enabled_=rt3bAov;
        rt3c2_frontend_=rt3c2Frontend;
        rt3c2b_enabled_=rt3c2bDenoiser;
        rt3d_temporal_=rt3dTemporal;
        // FINAL long-path bytecode is configured separately, never aliased to the universal library.
        if(historyConfidenceDxil && historyConfidenceDxilLen)
            rt6_confidence_shader_.assign(historyConfidenceDxil,
                historyConfidenceDxil+historyConfidenceDxilLen);
        if(temporalAaDxil && temporalAaDxilLen)
            rt_taa_dxil_.assign(temporalAaDxil,temporalAaDxil+temporalAaDxilLen);
        if(hdrAaDxil && hdrAaDxilLen)
            rt_taa_hdr_dxil_.assign(hdrAaDxil,hdrAaDxil+hdrAaDxilLen);
        if(viewerBeautyDxil && viewerBeautyDxilLen)
            viewer_beauty_dxil_.assign(viewerBeautyDxil,viewerBeautyDxil+viewerBeautyDxilLen);
        if(aa33Dxil && aa33DxilLen)
            aa33_compose_dxil_.assign(aa33Dxil,aa33Dxil+aa33DxilLen);
        if(rr1bDxil || rr1bDxilLen){
            if(!rt3c2Frontend||!rt3c2bDenoiser||!rr1bDxil||rr1bDxilLen<128u)
                throw std::runtime_error("RW_RR1B_GUIDE_PROBE_INPUT_INVALID");
            rr1b_guides_.configure(rr1bDxil,rr1bDxilLen);
        }
        if(rt3d_temporal_&&!rt3c2b_enabled_)
            throw std::runtime_error("RC83_RT3D_REQUIRES_REAL_RELAX");
        if(rt3c2b_enabled_){
            if(!rt3c2Frontend||!borrowedQueue)
                throw std::runtime_error("RW_S20D_BORROWED_QUEUE_REQUIRED");
            borrowed_queue_=borrowedQueue;
            if(bridgePath)bridge_path_=bridgePath; // can be absent in NRD-free deployment
            const auto rtPsoStart=std::chrono::steady_clock::now();
            init_compose(rasterDevice,composeDxil,composeDxilLen);
            const auto rtComposeReady=std::chrono::steady_clock::now();
            std::fprintf(stderr,"[INFO] RW_RT_STARTUP_COMPOSE_PSO_MS=%.2f\n",
                std::chrono::duration<double,std::milli>(rtComposeReady-rtPsoStart).count());
            if(rt3d_temporal_)init_rt_edge_aa(rasterDevice,rtEdgeAaDxil,rtEdgeAaLen);
            if(rt3d_temporal_)init_rt_coverage_aa(rasterDevice,rtCoverageDxil,rtCoverageLen);
            const auto rtEdgeReady=std::chrono::steady_clock::now();
            std::fprintf(stderr,"[INFO] RW_RT_STARTUP_EDGE_COVERAGE_PSO_MS=%.2f\n",
                std::chrono::duration<double,std::milli>(rtEdgeReady-rtComposeReady).count());
            init_vendor_pack(rasterDevice,vendorPackDxil,vendorPackLen);
            std::fprintf(stderr,"[INFO] RW_RT_STARTUP_VENDOR_PSO_MS=%.2f\n",
                std::chrono::duration<double,std::milli>(std::chrono::steady_clock::now()-rtEdgeReady).count());
        }
        if(rt3c2_frontend_&&!rt3bAov)
            throw std::runtime_error("RC83_RT3C2_REQUIRES_AOV_ROOT_SIGNATURE");
        if(rt3bAov&&!guidedEnvironment)
            throw std::runtime_error("RC83_RT3B_REQUIRES_GUIDED_RT2B_ENVIRONMENT");
        checked(rasterDevice->QueryInterface(IID_PPV_ARGS(device_.GetAddressOf())),
            "RC83_RT1B_SHARED_DXR_DEVICE_UNAVAILABLE");
        D3D12_DESCRIPTOR_RANGE r{};r.RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_UAV;
        r.NumDescriptors=rt3c2b_enabled_?24u:(rt3b_aov_enabled_?7u:2u);r.BaseShaderRegister=0;
        // D3D12 root signature is already at its 64-DWORD limit.
        // Add t6 as the second descriptor RANGE of existing root table p[1],
        // not as an extra root SRV (which would exceed 64 DWORDs).
        D3D12_DESCRIPTOR_RANGE ranges[6]{};
        ranges[0]=r;
        if(rt3c2b_enabled_){
            ranges[1].RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_SRV;
            ranges[1].NumDescriptors=6u; // t6..t11 including TEST previous NEE snapshots + exact seed
            ranges[1].BaseShaderRegister=6u;
            ranges[1].OffsetInDescriptorsFromTableStart=24u;
            ranges[2].RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_UAV;
            ranges[2].NumDescriptors=2u;
            ranges[2].BaseShaderRegister=24u;
            ranges[2].OffsetInDescriptorsFromTableStart=30u;
            ranges[3].RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_SRV;
            ranges[3].NumDescriptors=rw_rt_material_maps::descriptor_count;
            ranges[3].BaseShaderRegister=rw_rt_material_maps::first_register;
            ranges[3].OffsetInDescriptorsFromTableStart=rw_rt_material_maps::descriptor_start;
            ranges[4].RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_UAV;
            ranges[4].NumDescriptors=3u;ranges[4].BaseShaderRegister=26u;
            ranges[4].OffsetInDescriptorsFromTableStart=rw_rt_material_maps::rr_primary_uav;
            ranges[5].RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_SRV;ranges[5].NumDescriptors=rw_material_execution::descriptor_count+1u;
            ranges[5].BaseShaderRegister=126u;ranges[5].OffsetInDescriptorsFromTableStart=rw_rt_material_maps::dynamic_srv;
        }
        D3D12_ROOT_PARAMETER p[11]{};
        p[0].ParameterType=D3D12_ROOT_PARAMETER_TYPE_SRV;
        p[0].Descriptor.ShaderRegister=0;p[0].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
        p[1].ParameterType=D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE;
        p[1].DescriptorTable.NumDescriptorRanges=rt3c2b_enabled_?6u:1u;
        p[1].DescriptorTable.pDescriptorRanges=ranges;
        p[1].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
        p[2].ParameterType=D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;
        p[2].Constants.ShaderRegister=0;p[2].Constants.Num32BitValues=16;
        p[2].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
        for(UINT i=3;i<=5;++i){p[i].ParameterType=D3D12_ROOT_PARAMETER_TYPE_SRV;
            p[i].Descriptor.ShaderRegister=i-2;p[i].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;}
        p[6].ParameterType=D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;
        p[6].Constants.ShaderRegister=1;p[6].Constants.Num32BitValues=8;
        p[6].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
        if(rt2b_guided_){
            p[7].ParameterType=D3D12_ROOT_PARAMETER_TYPE_SRV;
            p[7].Descriptor.ShaderRegister=4;
            p[7].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
        }
        if(rt3b_aov_enabled_){
            p[8].ParameterType=D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;
            p[8].Constants.ShaderRegister=2;p[8].Constants.Num32BitValues=rt3c2b_enabled_?24u:20u;
            p[8].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
        }
        // LIGHT-1A private transport: b3 metadata CBV and t5 dynamic SRV.
        // Historical non-RT3C2 variants retain their exact root layout.
        if(rt3c2_frontend_){
            p[9].ParameterType=D3D12_ROOT_PARAMETER_TYPE_CBV;
            p[9].Descriptor.ShaderRegister=3;
            p[9].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
            p[10].ParameterType=D3D12_ROOT_PARAMETER_TYPE_SRV;
            p[10].Descriptor.ShaderRegister=5;
            p[10].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
        }
        D3D12_ROOT_SIGNATURE_DESC rd{};
        rd.NumParameters=rt3c2_frontend_?11u:(rt3b_aov_enabled_?9u:(rt2b_guided_?8u:7u));
        rd.pParameters=p;
        D3D12_STATIC_SAMPLER_DESC materialSampler{},materialSamplers[3]{};
        if(rt3c2b_enabled_){
            materialSampler.Filter=D3D12_FILTER_MIN_MAG_MIP_LINEAR;
            materialSampler.AddressU=materialSampler.AddressV=materialSampler.AddressW=D3D12_TEXTURE_ADDRESS_MODE_WRAP;
            materialSampler.MaxAnisotropy=1u;materialSampler.ComparisonFunc=D3D12_COMPARISON_FUNC_ALWAYS;
            materialSampler.MaxLOD=D3D12_FLOAT32_MAX;materialSampler.ShaderRegister=0u;
            materialSampler.ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
            materialSamplers[0]=materialSamplers[1]=materialSamplers[2]=materialSampler;
            materialSamplers[1].ShaderRegister=1u;materialSamplers[1].AddressU=materialSamplers[1].AddressV=materialSamplers[1].AddressW=D3D12_TEXTURE_ADDRESS_MODE_CLAMP;
            materialSamplers[2].ShaderRegister=2u;materialSamplers[2].AddressU=materialSamplers[2].AddressV=materialSamplers[2].AddressW=D3D12_TEXTURE_ADDRESS_MODE_MIRROR;
            rd.NumStaticSamplers=3u;rd.pStaticSamplers=materialSamplers;
        }
        ComPtr<ID3DBlob> sig,error;
        checked(D3D12SerializeRootSignature(&rd,D3D_ROOT_SIGNATURE_VERSION_1,
            sig.GetAddressOf(),error.GetAddressOf()),"RC83_RT1B_ROOT_SERIALIZE_FAILED");
        checked(device_->CreateRootSignature(0,sig->GetBufferPointer(),sig->GetBufferSize(),
            IID_PPV_ARGS(root_.GetAddressOf())),"RC83_RT1B_ROOT_CREATE_FAILED");
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
        if(!gas_trace_dxil_.empty()){
            if(!rt3c2b_enabled_||!rt3c2_frontend_||!rt3d_temporal_)throw std::runtime_error("RW_GAS_DXR_CANONICAL_INIT_REQUIRED");
            gas_root_=rw_gas_execution::d3d12::dxr_root(device_.Get(),rd);
            gas_recursion_depth_=recursionDepth;
        }
#endif
        const wchar_t* symbols[]={L"RW_RT_RayGen",L"RW_RT_Miss",L"RW_RT_ClosestHit",L"RW_RT_AnyHit"};
        D3D12_EXPORT_DESC exports[4]{};
        const UINT exportCount=rt3c2b_enabled_?4u:3u;
        for(UINT i=0;i<exportCount;++i)exports[i].Name=symbols[i];
        D3D12_DXIL_LIBRARY_DESC lib{};lib.DXILLibrary={dxil,length};
        lib.NumExports=exportCount;lib.pExports=exports;
        D3D12_HIT_GROUP_DESC hit{};hit.HitGroupExport=L"RW_RT1B_HitGroup";
        hit.Type=D3D12_HIT_GROUP_TYPE_TRIANGLES;hit.ClosestHitShaderImport=symbols[2];
        if(rt3c2b_enabled_)hit.AnyHitShaderImport=symbols[3];
        D3D12_RAYTRACING_SHADER_CONFIG config{};config.MaxPayloadSizeInBytes=16;
        config.MaxAttributeSizeInBytes=8;
        D3D12_GLOBAL_ROOT_SIGNATURE global{root_.Get()};
        D3D12_RAYTRACING_PIPELINE_CONFIG pipeline{};pipeline.MaxTraceRecursionDepth=recursionDepth;
        D3D12_STATE_SUBOBJECT sub[5]{};
        sub[0]={D3D12_STATE_SUBOBJECT_TYPE_DXIL_LIBRARY,&lib};
        sub[1]={D3D12_STATE_SUBOBJECT_TYPE_HIT_GROUP,&hit};
        sub[2]={D3D12_STATE_SUBOBJECT_TYPE_RAYTRACING_SHADER_CONFIG,&config};
        sub[3]={D3D12_STATE_SUBOBJECT_TYPE_GLOBAL_ROOT_SIGNATURE,&global};
        sub[4]={D3D12_STATE_SUBOBJECT_TYPE_RAYTRACING_PIPELINE_CONFIG,&pipeline};
        D3D12_STATE_OBJECT_DESC sd{};sd.Type=D3D12_STATE_OBJECT_TYPE_RAYTRACING_PIPELINE;
        sd.NumSubobjects=5;sd.pSubobjects=sub;
        // RT3C2 HF1: obtain the actual DXR failure. The previously returned
        // generic label hid HRESULT and debug-layer linkage diagnostics.
        ComPtr<ID3D12InfoQueue> stateMessages;
        if(rt3c2_frontend_ && SUCCEEDED(device_.As(&stateMessages)))
            stateMessages->ClearStoredMessages();
        const auto rtStateBegin=std::chrono::steady_clock::now();
        const HRESULT stateResult=device_->CreateStateObject(
            &sd,IID_PPV_ARGS(state_.GetAddressOf()));
        std::fprintf(stderr,"[INFO] RW_RT_STARTUP_CREATE_STATE_OBJECT_MS=%.2f; hr=0x%08X\n",
            std::chrono::duration<double,std::milli>(std::chrono::steady_clock::now()-rtStateBegin).count(),
            static_cast<unsigned>(stateResult));
        if(FAILED(stateResult)){
            if(rt3c2_frontend_){
                std::fprintf(stderr,
                    "[ERROR] RC83_RT3C2_CREATE_STATE_OBJECT hr=0x%08X "
                    "dxilBytes=%llu recursion=%u payload=%u\n",
                    static_cast<unsigned>(stateResult),
                    static_cast<unsigned long long>(length),
                    recursionDepth,config.MaxPayloadSizeInBytes);
                const HRESULT removal=device_->GetDeviceRemovedReason();
                if(FAILED(removal))std::fprintf(stderr,
                    "[ERROR] RC83_RT3C2_DEVICE_REMOVED hr=0x%08X\n",
                    static_cast<unsigned>(removal));
                if(stateMessages){
                    const UINT64 count=stateMessages->GetNumStoredMessages();
                    const UINT64 start=count>24u?count-24u:0u;
                    for(UINT64 index=start;index<count;++index){
                        SIZE_T bytes=0;
                        if(FAILED(stateMessages->GetMessage(index,nullptr,&bytes))||
                           bytes<sizeof(D3D12_MESSAGE)||bytes>256u*1024u)continue;
                        std::vector<uint8_t> storage(bytes);
                        auto* message=reinterpret_cast<D3D12_MESSAGE*>(storage.data());
                        if(SUCCEEDED(stateMessages->GetMessage(index,message,&bytes)) &&
                           message->pDescription){
                            std::fprintf(stderr,
                                "[DXR] severity=%u id=%u %s\n",
                                static_cast<unsigned>(message->Severity),
                                static_cast<unsigned>(message->ID),message->pDescription);
                        }
                    }
                    if(!count)std::fputs(
                        "[INFO] RC83_RT3C2_D3D12_INFO_QUEUE_EMPTY\n",stderr);
                }else std::fputs(
                    "[INFO] RC83_RT3C2_D3D12_INFO_QUEUE_UNAVAILABLE\n",stderr);
            }
            char detail[120]{};
            std::snprintf(detail,sizeof(detail),
                "RC83_RT1B_STATE_OBJECT_FAILED:hr=0x%08X",
                static_cast<unsigned>(stateResult));
            throw std::runtime_error(detail);
        }
        sbt_=make_trace_sbt(state_);
        // GAS State Object creation is intentionally not part of ordinary startup.
        // The configured root reserves its descriptor extent even before first GAS draw.
    }
    ComPtr<ID3D12Resource> make_trace_sbt(const ComPtr<ID3D12StateObject>& state,const wchar_t* raygen=L"RW_RT_RayGen",const wchar_t* miss=L"RW_RT_Miss"){
        ComPtr<ID3D12StateObjectProperties> ids;
        checked(state.As(&ids),"RC83_RT1B_SHADER_IDS_FAILED");
        const void* locations[]={ids->GetShaderIdentifier(raygen),
            ids->GetShaderIdentifier(miss),ids->GetShaderIdentifier(L"RW_RT1B_HitGroup")};
        for(auto location:locations)if(!location)throw std::runtime_error("RC83_RT1B_SHADER_ID_MISSING");
        auto table=create(device_.Get(),D3D12_HEAP_TYPE_UPLOAD,buffer_desc(kStride*3),D3D12_RESOURCE_STATE_GENERIC_READ);
        uint8_t* ptr=nullptr;const D3D12_RANGE noRead{0,0};
        checked(table->Map(0,&noRead,reinterpret_cast<void**>(&ptr)),"RC83_RT1B_SBT_MAP_FAILED");
        std::memset(ptr,0,kStride*3);
        for(int i=0;i<3;++i)std::memcpy(ptr+i*kStride,locations[i],D3D12_SHADER_IDENTIFIER_SIZE_IN_BYTES);
        table->Unmap(0,nullptr);return table;
    }
    void ensure_gas_state(){
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
        if(gas_available())return;
        if(!gas_configured()||!device_||!state_)throw std::runtime_error("RW_GAS_DXR_NOT_CONFIGURED");
        const wchar_t* symbols[]={L"RW_RT_RayGen",L"RW_RT_Miss",L"RW_RT_ClosestHit",L"RW_RT_AnyHit"};
        // Explicit smoke-only opt-in. No production state, shader identifier or
        // resource is replaced. Malformed requests fail closed.
        wchar_t qa[2]{},probe[3]{};
        const auto n=GetEnvironmentVariableW(L"RW_GPU_GAS_DXR_QA_PROBE",probe,3u);
        if(n){
            const bool single=n==1u&&((probe[0]>=L'1'&&probe[0]<=L'4')||(probe[0]>=L'6'&&probe[0]<=L'9'));
            const bool two=n==2u&&probe[0]==L'1'&&probe[1]>=L'0'&&probe[1]<=L'9';
            if((!single&&!two)||GetEnvironmentVariableW(L"RW_GPU_GAS_QA_DIAGNOSTICS",qa,2u)!=1u||qa[0]!=L'1')throw std::runtime_error("RW_GAS_DXR_QA_PROBE_INVALID");
            gas_probe_=two?10u+static_cast<uint32_t>(probe[1]-L'0'):static_cast<uint32_t>(probe[0]-L'0');
            const wchar_t* hits[]={L"RW_GAS_ProbeTraversal",L"RW_GAS_ProbeBank",L"RW_GAS_ProbeVm",L"RW_GAS_ProbeBatch"};
            const wchar_t* numericHits[]={L"RW_GAS_NumericOwnerUv",L"RW_GAS_NumericAttribute",L"RW_GAS_NumericNormal",L"RW_GAS_NumericTangent",L"RW_GAS_NumericBitangent"};
            const wchar_t* secondaryHits[]={L"RW_GAS_SecondaryOwnerUv",L"RW_GAS_SecondaryAttribute",L"RW_GAS_SecondaryNormal",L"RW_GAS_SecondaryTangent",L"RW_GAS_SecondaryBitangent",L"RW_GAS_SecondaryBaseNormal",L"RW_GAS_SecondaryCoatNormal",L"RW_GAS_SecondaryBaseTangent",L"RW_GAS_SecondaryCoatTangent"};
            symbols[0]=gas_probe_>=11u?L"RW_GAS_SecondaryRayGen":gas_probe_>=6u?L"RW_GAS_NumericRayGen":L"RW_GAS_ProbeRayGen";symbols[1]=L"RW_GAS_ProbeMiss";symbols[2]=gas_probe_>=11u?secondaryHits[gas_probe_-11u]:gas_probe_>=6u?numericHits[gas_probe_-6u]:hits[gas_probe_-1u];
        }
        const UINT exportCount=gas_probe_?3u:4u;
        D3D12_EXPORT_DESC exports[4]{};
        for(UINT i=0;i<exportCount;++i)exports[i].Name=symbols[i];
        D3D12_DXIL_LIBRARY_DESC lib{};lib.DXILLibrary={gas_trace_dxil_.data(),gas_trace_dxil_.size()};
        lib.NumExports=exportCount;lib.pExports=exports;
        D3D12_HIT_GROUP_DESC hit{};hit.HitGroupExport=L"RW_RT1B_HitGroup";
        hit.Type=D3D12_HIT_GROUP_TYPE_TRIANGLES;hit.ClosestHitShaderImport=symbols[2];
        if(!gas_probe_)hit.AnyHitShaderImport=symbols[3];
        D3D12_RAYTRACING_SHADER_CONFIG config{};config.MaxPayloadSizeInBytes=16;config.MaxAttributeSizeInBytes=8;
        D3D12_GLOBAL_ROOT_SIGNATURE global{gas_root_.Get()};
        D3D12_RAYTRACING_PIPELINE_CONFIG pipeline{};pipeline.MaxTraceRecursionDepth=gas_recursion_depth_;
        D3D12_STATE_SUBOBJECT sub[5]{};
        sub[0]={D3D12_STATE_SUBOBJECT_TYPE_DXIL_LIBRARY,&lib};
        sub[1]={D3D12_STATE_SUBOBJECT_TYPE_HIT_GROUP,&hit};
        sub[2]={D3D12_STATE_SUBOBJECT_TYPE_RAYTRACING_SHADER_CONFIG,&config};
        sub[3]={D3D12_STATE_SUBOBJECT_TYPE_GLOBAL_ROOT_SIGNATURE,&global};
        sub[4]={D3D12_STATE_SUBOBJECT_TYPE_RAYTRACING_PIPELINE_CONFIG,&pipeline};
        D3D12_STATE_OBJECT_DESC sd{};sd.Type=D3D12_STATE_OBJECT_TYPE_RAYTRACING_PIPELINE;
        sd.NumSubobjects=5;sd.pSubobjects=sub;
        // Flush stage receipts BEFORE calling driver code. No shader stack queries.
        std::fprintf(stderr,"[GAS DXR STATE BEGIN] dxil_bytes=%zu recursion=%u\n",gas_trace_dxil_.size(),gas_recursion_depth_);
        std::fflush(stderr);
        ComPtr<ID3D12StateObject> state;
        const HRESULT hr=device_->CreateStateObject(&sd,IID_PPV_ARGS(state.GetAddressOf()));
        std::fprintf(stderr,"[GAS DXR STATE CREATED] hr=0x%08X\n",static_cast<unsigned>(hr));std::fflush(stderr);
        checked(hr,"RW_GAS_DXR_STATE_OBJECT_FAILED");
        auto table=gas_probe_?make_trace_sbt(state,symbols[0],symbols[1]):make_trace_sbt(state);
        std::fprintf(stderr,"[GAS DXR PROBE SELECTION] mode=%u\n",gas_probe_);std::fflush(stderr);
        // Publish only a complete matched pair. Do not replace ordinary state/SBT.
        gas_state_=std::move(state);gas_sbt_=std::move(table);
        std::fputs("[GAS DXR STATE READY]\n",stderr);std::fflush(stderr);
#else
        throw std::runtime_error("RW_GAS_DXR_NOT_CONFIGURED");
#endif
    }
    void ensure_ordinary_final_path_pso(bool longPath){
        auto& selectedState=longPath?final_long_state_:final_short_state_;
        auto& selectedSbt=longPath?final_long_sbt_:final_short_sbt_;
        const auto& dxil=longPath?final_trace_dxil_:final_short_dxil_;
        if(selectedState && selectedSbt)return;
        if(dxil.empty()||!root_||!device_)
            throw std::runtime_error("FINAL_PATH_DXIL_UNAVAILABLE");
        const wchar_t* symbols[]={L"RW_RT_RayGen",L"RW_RT_Miss",L"RW_RT_ClosestHit",L"RW_RT_AnyHit"};
        D3D12_EXPORT_DESC exports[4]{};
        const UINT exportCount=rt3c2b_enabled_?4u:3u;
        for(UINT i=0;i<exportCount;++i)exports[i].Name=symbols[i];
        D3D12_DXIL_LIBRARY_DESC lib{};lib.DXILLibrary={dxil.data(),dxil.size()};
        lib.NumExports=exportCount;lib.pExports=exports;
        D3D12_HIT_GROUP_DESC hit{};hit.HitGroupExport=L"RW_RT1B_HitGroup";
        hit.Type=D3D12_HIT_GROUP_TYPE_TRIANGLES;hit.ClosestHitShaderImport=symbols[2];
        if(rt3c2b_enabled_)hit.AnyHitShaderImport=symbols[3];
        D3D12_RAYTRACING_SHADER_CONFIG config{};config.MaxPayloadSizeInBytes=16;config.MaxAttributeSizeInBytes=8;
        D3D12_GLOBAL_ROOT_SIGNATURE global{root_.Get()};
        D3D12_RAYTRACING_PIPELINE_CONFIG pipeline{};
        pipeline.MaxTraceRecursionDepth=rw_rt6_quality::final_recursion_depth(longPath?rw_rt6_quality::kFinalMaxDepth:5u);
        D3D12_STATE_SUBOBJECT sub[5]{};
        sub[0]={D3D12_STATE_SUBOBJECT_TYPE_DXIL_LIBRARY,&lib};
        sub[1]={D3D12_STATE_SUBOBJECT_TYPE_HIT_GROUP,&hit};
        sub[2]={D3D12_STATE_SUBOBJECT_TYPE_RAYTRACING_SHADER_CONFIG,&config};
        sub[3]={D3D12_STATE_SUBOBJECT_TYPE_GLOBAL_ROOT_SIGNATURE,&global};
        sub[4]={D3D12_STATE_SUBOBJECT_TYPE_RAYTRACING_PIPELINE_CONFIG,&pipeline};
        D3D12_STATE_OBJECT_DESC sd{};sd.Type=D3D12_STATE_OBJECT_TYPE_RAYTRACING_PIPELINE;
        sd.NumSubobjects=5;sd.pSubobjects=sub;
        ComPtr<ID3D12StateObject> state;
        const HRESULT hr=device_->CreateStateObject(&sd,IID_PPV_ARGS(state.GetAddressOf()));
        if(FAILED(hr)){
            char detail[128]{};std::snprintf(detail,sizeof(detail),"FINAL_%s_PATH_STATE_OBJECT_FAILED:hr=0x%08X",longPath?"LONG":"SHORT",static_cast<unsigned>(hr));
            throw std::runtime_error(detail);
        }
        auto table=make_trace_sbt(state);
        // Source-matched state receipt only. Preserve the earlier no-stack-query
        // driver guard (WB20); do not introduce a stack-size override.
        std::fprintf(stderr,"[FINAL LEAN STATE] route=%s recursion=%u dxil_bytes=%zu\n",longPath?"long":"short",pipeline.MaxTraceRecursionDepth,dxil.size());
        // Publish only a complete matching PSO/SBT pair; no viewport state replacement.
        selectedState=std::move(state);selectedSbt=std::move(table);
        std::fprintf(stderr,"[FINAL %s STATE READY] stable_seed=1 recursion=%u dxil_bytes=%zu\n",longPath?"LONG":"SHORT",pipeline.MaxTraceRecursionDepth,dxil.size());std::fflush(stderr);
        rw_gpu_runtime_log::write("raster","[INFO] RW_FINAL_%s_STATE_READY; stable_seed=1 recursion=%u dxil_bytes=%zu\n",longPath?"LONG":"SHORT",pipeline.MaxTraceRecursionDepth,dxil.size());
    }
    void ensure_final_long_path_pso(){ensure_ordinary_final_path_pso(true);}
    void ensure_final_short_path_pso(){ensure_ordinary_final_path_pso(false);}
    void ensure_gas_final_long_state(){
        if(gas_long_state_ && gas_long_sbt_)return;
        if(!gas_available()||gas_probe_||gas_trace_dxil_.empty()||!gas_root_||!device_)
            throw std::runtime_error("FINAL_GAS_LONG_PATH_DXIL_UNAVAILABLE");
        const wchar_t* symbols[]={L"RW_RT_RayGen",L"RW_RT_Miss",L"RW_RT_ClosestHit",L"RW_RT_AnyHit"};
        D3D12_EXPORT_DESC exports[4]{};
        const UINT exportCount=rt3c2b_enabled_?4u:3u;
        for(UINT i=0;i<exportCount;++i)exports[i].Name=symbols[i];
        D3D12_DXIL_LIBRARY_DESC lib{};lib.DXILLibrary={gas_trace_dxil_.data(),gas_trace_dxil_.size()};
        lib.NumExports=exportCount;lib.pExports=exports;
        D3D12_HIT_GROUP_DESC hit{};hit.HitGroupExport=L"RW_RT1B_HitGroup";
        hit.Type=D3D12_HIT_GROUP_TYPE_TRIANGLES;hit.ClosestHitShaderImport=symbols[2];
        if(rt3c2b_enabled_)hit.AnyHitShaderImport=symbols[3];
        D3D12_RAYTRACING_SHADER_CONFIG config{};config.MaxPayloadSizeInBytes=16;config.MaxAttributeSizeInBytes=8;
        D3D12_GLOBAL_ROOT_SIGNATURE global{gas_root_.Get()};
        D3D12_RAYTRACING_PIPELINE_CONFIG pipeline{};
        pipeline.MaxTraceRecursionDepth=rw_rt6_quality::final_recursion_depth(rw_rt6_quality::kFinalMaxDepth);
        D3D12_STATE_SUBOBJECT sub[5]{};
        sub[0]={D3D12_STATE_SUBOBJECT_TYPE_DXIL_LIBRARY,&lib};
        sub[1]={D3D12_STATE_SUBOBJECT_TYPE_HIT_GROUP,&hit};
        sub[2]={D3D12_STATE_SUBOBJECT_TYPE_RAYTRACING_SHADER_CONFIG,&config};
        sub[3]={D3D12_STATE_SUBOBJECT_TYPE_GLOBAL_ROOT_SIGNATURE,&global};
        sub[4]={D3D12_STATE_SUBOBJECT_TYPE_RAYTRACING_PIPELINE_CONFIG,&pipeline};
        D3D12_STATE_OBJECT_DESC sd{};sd.Type=D3D12_STATE_OBJECT_TYPE_RAYTRACING_PIPELINE;
        sd.NumSubobjects=5;sd.pSubobjects=sub;
        std::fprintf(stderr,"[GAS FINAL LONG STATE BEGIN] recursion=%u\n",pipeline.MaxTraceRecursionDepth);std::fflush(stderr);
        ComPtr<ID3D12StateObject> state;
        const HRESULT hr=device_->CreateStateObject(&sd,IID_PPV_ARGS(state.GetAddressOf()));
        if(FAILED(hr)){
            char detail[128]{};std::snprintf(detail,sizeof(detail),"FINAL_GAS_LONG_PATH_STATE_OBJECT_FAILED:hr=0x%08X",static_cast<unsigned>(hr));
            throw std::runtime_error(detail);
        }
        auto table=make_trace_sbt(state);
        // Publish only a complete matching PSO/SBT pair; no viewport state replacement.
        gas_long_state_=std::move(state);gas_long_sbt_=std::move(table);
        std::fputs("[GAS FINAL LONG STATE READY]\n",stderr);std::fflush(stderr);
    }
    void ensure_aa33_compose_pso(){
        if(aa33_compose_pso_)return;
        if(aa33_compose_dxil_.empty()||!compose_root_||!device_)
            throw std::runtime_error("RW_AA33_TEST_COMPOSE_DXIL_UNAVAILABLE");
        const auto start=std::chrono::steady_clock::now();
        D3D12_COMPUTE_PIPELINE_STATE_DESC desc{};
        desc.pRootSignature=compose_root_.Get();
        desc.CS={aa33_compose_dxil_.data(),aa33_compose_dxil_.size()};
        checked(device_->CreateComputePipelineState(&desc,
            IID_PPV_ARGS(aa33_compose_pso_.GetAddressOf())),
            "RW_AA33_TEST_COMPOSE_PSO_CREATE_FAILED");
        std::fprintf(stderr,"[INFO] RW_AA33_TEST_LAZY_PSO_MS=%.2f\n",
            std::chrono::duration<double,std::milli>(
                std::chrono::steady_clock::now()-start).count());
    }
    // Single GPU compositor, also callable for display-only exposure edits
    // without tracing another path sample. No device, queue or presenter added.
    void record_compose(ID3D12GraphicsCommandList4* list,
                        const RwRasterDrawRequestV1& draw,
                        const RwRasterBeautyRequestV1& beauty,
                        const Camera& view,uint32_t diagnosticView){
            // Every compositor backend reads from the SAME GPU signal AOVs.
            ID3D12Resource* inputs[25]={relax_diffuse_.Get(),relax_specular_.Get(),
                rt3b_aov_[5].Get(),rt3b_aov_[6].Get(),output_.Get(),rt3b_aov_[3].Get(),
                rt3b_aov_[2].Get(),rt3b_aov_[7].Get(),rt3b_aov_[4].Get(),rt3b_aov_[1].Get(),
                rt6_radiance_mean_[1].Get(),relax_validation_.Get(),rt6_radiance_mean_[0].Get(),
                rt6_canonical_[0].Get(),rt6_canonical_[1].Get(),
                rt6_canonical_[2].Get(),rt6_canonical_[3].Get(),
                rt6_coverage_.Get(),rt6_identity_anchor_.Get(),hdr_.Get(),
                rt6_samples_[0].Get(),rt6_samples_[1].Get(),
                rt6_studio_signal_mean_[0].Get(),rt6_studio_signal_mean_[1].Get(),primary_emission_mean_.Get()};
            for(auto* input:inputs)if(input)transition(list,input,D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE);
            ID3D12DescriptorHeap* composeHeaps[]={compose_heap_.Get()};
            list->SetDescriptorHeaps(1,composeHeaps);
            list->SetComputeRootSignature(compose_root_.Get());
            auto uav=compose_heap_->GetGPUDescriptorHandleForHeapStart();
            auto srvs=uav;srvs.ptr+=device_->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
            list->SetComputeRootDescriptorTable(0,uav);
            list->SetComputeRootDescriptorTable(1,srvs);
            // b0 fields: Width, Height, Exposure (float bits), DebugView, SourceWidth, SourceHeight.
            // 1 RAW FINAL, 2 RAW SPEC, 4 NORMAL, 5 HIT DIST: show path tracer Frame,
            // not denoised data. 3 NRD SPEC: show only remodulated RELAX specular.
            const uint32_t composeDebug=(rw_rt6_scale_sample::valid(diagnosticView) ||
                (interactive_active_ && ((diagnosticView>=153u && diagnosticView<=156u) ||
                    diagnosticView==rw_rt_modes::kRelaxDlaa ||
                    diagnosticView==rw_rt_modes::kRelaxDlaaTest ||
                    (rw_rt_int2::candidate(diagnosticView) &&
                     !rw_rt_modes::reblur(diagnosticView)))))?0u:
                diagnosticView>=10u?diagnosticView:
                ((diagnosticView==3u||diagnosticView==6u||
                diagnosticView==7u||diagnosticView==8u||diagnosticView==9u)?2u:
                (diagnosticView==0u?0u:3u));
            // S19H: reconstruct view-space positions for geometry-weight reference
            // using the same non-jittered matrices supplied to NRD.
            float currentWV[16]{},currentVC[16]{},inverseVC[16]{};
            matrices(view,draw.view_projection_column_major,currentWV,currentVC);
            if(!rw_raster_math::inverse_column(currentVC,inverseVC))
                throw std::runtime_error("RW_S19H_INVALID_INVERSE_PROJECTION");
            std::array<uint32_t,40> composeParams{};
            composeParams[0]=present_w_;composeParams[1]=present_h_;
            std::memcpy(&composeParams[2],&beauty.exposure,sizeof(float));
            composeParams[3]=composeDebug;composeParams[4]=w_;composeParams[5]=h_;
            // bit0: orthographic; bit1: private temporal-path mask; bit2: Studio lighting active (QA159 only).
            // Never change the editor diagnostic ABI or add UI controls.
            composeParams[7]=std::abs(currentVC[15])>0.5f?1u:0u;
            // Only curated modes read the independent primary emission channel.
            const auto* leExt=rw_raster_beauty_rt6_v12(&beauty);
            const bool leMarked=leExt&&(leExt->reserved_v12&rw_final_material::emission_v1)!=0u;
            if(rw_final_material::raw_emission_view(true,leMarked,interactive_active_,diagnosticView)||
               rw_final_material::reconstructed_emission_view(true,leMarked,interactive_active_,diagnosticView))composeParams[7]|=16u;
            if((diagnosticView==159u || diagnosticView==160u) && beauty.lighting_mode!=0u)composeParams[7]|=4u;
            // S166: opt-in presentation-only RAW107 atlas. Same dispatch, AOVs and sample history.
            if(optical_scene_)composeParams[7]|=32u; // physical HDR mean; no opaque demodulation
            if(!interactive_active_ && diagnosticView==107u&&!optical_scene_){
                wchar_t coatCompare[2]{};
                wchar_t atlasQa[2]{};
                if(GetEnvironmentVariableW(L"RW_GPU_RAW107_QA_DIAGNOSTICS",atlasQa,2)==1u&&atlasQa[0]==L'1'&&
                   GetEnvironmentVariableW(L"RW_GPU_RT_COAT_COMPARE",coatCompare,2)==1u &&
                   coatCompare[0]==L'1')composeParams[7]|=8u;
            }
            if(interactive_active_ && diagnosticView==0u){
                wchar_t temporalMask[2]{};
                if(GetEnvironmentVariableW(L"RW_GPU_RT_HISTORY_MASK",temporalMask,2)==1u &&
                   temporalMask[0]==L'1')composeParams[7]|=2u;
            }
            const float planeThreshold=0.003f; // NVIDIA RelaxSettings default (S19G)
            std::memcpy(&composeParams[6],&planeThreshold,sizeof(float));
            std::memcpy(composeParams.data()+8,inverseVC,16u*sizeof(float));
            std::memcpy(composeParams.data()+24,currentWV,16u*sizeof(float));
            list->SetComputeRoot32BitConstants(2,40,composeParams.data(),0);
            rt_taa_compose_params_=composeParams; // TEST-only second entry, same accepted inputs
            // AA-3.4: only TEST runs its own bounded compositor. Creating
            // this PSO never blocks ordinary RT first-frame initialization.
            if(rw_rt_modes::edge_test(diagnosticView))ensure_aa33_compose_pso();
            list->SetPipelineState(rw_rt_modes::edge_test(diagnosticView)?
                aa33_compose_pso_.Get():compose_pso_.Get());
            list->Dispatch((present_w_+7u)/8u,(present_h_+7u)/8u,1u);
            for(auto* input:inputs)if(input)transition(list,input,D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
                D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
            D3D12_RESOURCE_BARRIER composeBarrier{};
            composeBarrier.Type=D3D12_RESOURCE_BARRIER_TYPE_UAV;
            composeBarrier.UAV.pResource=relax_composed_.Get();
            list->ResourceBarrier(1,&composeBarrier);
        s20f1_pass_mask_|=rw_s20f1::kCompose;
        last_compose_exposure_=beauty.exposure;
        compose_exposure_valid_=true;
    }
    Rr1dRecordedFrame rr1d_recorded_frame() const noexcept {
        Rr1dRecordedFrame f{};
        if(!rr1d_frame_recorded_||!rr1b_guides_.ready())return f;
        f.noisy_hdr=hdr_.Get();
        f.guides={{rr1b_guides_.output(Rr1bGuideProducer::DiffuseAlbedo),
            rr1b_guides_.output(Rr1bGuideProducer::SpecularAlbedo),
            rr1b_guides_.output(Rr1bGuideProducer::NormalRoughness),
            rr1b_guides_.output(Rr1bGuideProducer::LinearDepth),
            rr1b_guides_.output(Rr1bGuideProducer::Motion),
            rr1b_guides_.output(Rr1bGuideProducer::SpecularHitT)}};
        f.primary_id=rt6_canonical_[2].Get();
        f.canonical_motion=rt3b_aov_[4].Get();
        f.previous_sample_jitter=previous_jitter_;
        f.previous_rt_world_to_clip=previous_world_to_clip_;
        f.validity=rr1b_guides_.output(Rr1bGuideProducer::Validity);
        f.width=w_;f.height=h_;f.sample_jitter=current_jitter_;f.material_key=rr_primary_material_key_;
        f.valid=f.noisy_hdr!=nullptr;
        for(auto* guide:f.guides)f.valid=f.valid&&guide!=nullptr;
        return f;
    }
    void record(ID3D12GraphicsCommandList* borrowedList,ID3D12Resource* borrowedTlas,
          ID3D12Resource* studioRwib,const RwRasterDrawRequestV1& draw,
          const RwRasterBeautyRequestV1& beauty,
          const std::vector<float>& xyzNormals,const std::vector<uint32_t>& meshOffsets,
          const std::vector<uint32_t>& faceGroups,
          const std::vector<rw_authored_ray_corner::CornerV3>& materialCorners,
          ID3D12Resource* rasterColor,uint64_t environmentEpoch,float environmentRotation,
          const std::vector<uint8_t>* environmentBytes=nullptr,
          const rw_raster_temporal_metadata::Packet* temporalPacket=nullptr,
          ID3D12Resource* rtDlaaHdr=nullptr,
          const std::array<float,2>* rtDlaaJitter=nullptr,
          bool rr1dActive=false,uint32_t rr1dWidth=0u,uint32_t rr1dHeight=0u,
          float rrNearMm=0.0f,float rrFarMm=0.0f,bool finalReference=false,bool finalAdaptive=false,
          const RwRasterMaterialSetV7* materialMaps=nullptr,const std::vector<ComPtr<ID3D12Resource>>* materialImages=nullptr,bool authoredFrames=false,const RwRasterMaterialSetV8* axes=nullptr,const rw_compiled_material::Request* compiled=nullptr,
          uint64_t derivedStreamGeneration=0,uint64_t materialBindingGeneration=0,ID3D12Resource* dynamicBuffer=nullptr,const RwRasterRegionalV2* regional=nullptr,const std::vector<RwRasterMaterialInstanceV8>* compiledGpuMaps=nullptr,
          const rw_gas_execution::d3d12::Binding* gas=nullptr,ID3D12DescriptorHeap* gasStaging=nullptr){
        rr1d_frame_recorded_=false;
        last_material_table_hit_=-1;last_material_srv_writes_=0;last_material_buffer_uploads_=0;
        if(!available()||!borrowedList||!borrowedTlas||!studioRwib||!rasterColor||
           !draw.mesh_count||!draw.instance_count||!beauty.materials||
           beauty.material_count!=draw.instance_count||meshOffsets.size()!=draw.mesh_count||
           xyzNormals.empty()||xyzNormals.size()%9u||
           faceGroups.size()!=xyzNormals.size()/9u||
           ((materialMaps||compiled||authoredFrames||gas)&&(materialCorners.size()!=xyzNormals.size()/3u||materialCorners.size()>UINT32_MAX)))
            throw std::runtime_error("RC83_RT1B_SHARED_INPUT_INVALID");
        // S210: t2 is a root SRV (no shader-visible extent). The same BLAS
        // mesh order must own a complete, nonoverlapping normal/corner stream.
        const uint64_t hitCornerCount=xyzNormals.size()/3u;
        if(!draw.instances||!rw_authored_ray_corner::exact_mesh_ranges(draw.meshes,draw.mesh_count,meshOffsets.data(),meshOffsets.size(),hitCornerCount))
            throw std::runtime_error("RW_HIT210_MESH_CORNER_RANGE");
        for(uint32_t i=0;i<draw.instance_count;++i)if(draw.instances[i].mesh_index>=draw.mesh_count)
            throw std::runtime_error("RW_HIT210_INSTANCE_MESH");
        if(rasterColor->GetDesc().Width!=draw.width||rasterColor->GetDesc().Height!=draw.height)
            throw std::runtime_error("RC83_RT1B_COLOR_EXTENT_MISMATCH");
        Camera view{};
        if(!camera(draw.view_projection_column_major,beauty.camera_position_xyz,view))
            throw std::runtime_error("RC83_RT1B_CAMERA_INVALID");
        if(rt3c2_frontend_){
            // RT6-1A: finite Studio rectangles and explicit HDRI separation.
            // Reconstructed clearcoat remains fail-closed until its own NRD/RR proof.
            // FINAL and Progressive RAW avoid vendor dispatch; their routes are validated below.
            if(beauty.lighting_mode>2)
                throw std::runtime_error("RW_RT6_STUDIO_LIGHTING_MODE_INVALID");
            // Coat admission follows typed profile/selector validation below.
        }
        const auto* smoothV12=rw_raster_beauty_rt6_v12(&beauty);
        const double smoothDegrees=smoothV12?double(smoothV12->smooth_angle_degrees):25.0;
        if(!std::isfinite(smoothDegrees)||smoothDegrees<1.0||smoothDegrees>89.0)
            throw std::runtime_error("RW_RT_AA0C5_SMOOTH_ANGLE_INVALID");
        crease_smooth_cosine_=float(std::cos(smoothDegrees*3.14159265358979323846/180.0));
        const auto* scaleV9=rw_raster_beauty_rt6_v9(&beauty);
        const uint32_t scale=scaleV9?scaleV9->render_scale_percent:100u;
        if(!rw_rt6_quality::valid_scale(scale)||
           (scaleV9&&scaleV9->reserved_v9!=0u)||
           (scale!=100u&&!rt3c2b_enabled_))
            throw std::runtime_error("RW_RT6_QUALITY_RENDER_SCALE_INVALID");
        // Lower DXR/NRD resolution; DComp surface remains at its native dimensions.
        // RR-1D is the only exact-size override: the dimensions were returned
        // by slDLSSDGetOptimalSettings for THIS native presentation extent.
        // Do not write them to authored RT6 V9 (50/75/100% UI semantics).
        if(rr1dActive && (scale!=100u||!rr1dWidth||!rr1dHeight||
           rr1dWidth>=draw.width||rr1dHeight>=draw.height||
           uint64_t(rr1dWidth)*rr1dHeight>8'847'360ull))
            throw std::runtime_error("RW_RR1D_SDK_EXTENT_OR_SCALE_INVALID");
        const uint32_t internalW=rr1dActive?rr1dWidth:
            rw_rt6_quality::internal_extent(draw.width,scale);
        const uint32_t internalH=rr1dActive?rr1dHeight:
            rw_rt6_quality::internal_extent(draw.height,scale);
        // Query V11 BEFORE allocating image resources: S19C changes the actual
        // normal-guide texture format for QA 62..68, without modifying shaders.
        const auto* diagnosticRequest=rw_raster_beauty_rt6_v11(&beauty);
        const uint32_t transportView=diagnosticRequest?diagnosticRequest->diagnostic_view:0u;
        const uint32_t diagnosticView=rw_rt_modes::canonical_view(transportView);
        if(transportView>rw_rt_modes::kRrLastDebug||(diagnosticRequest&&diagnosticRequest->reserved_v11!=0u))
            throw std::runtime_error("RW_RT6_DENOISE_DIAGNOSTIC_INVALID");
        // GPU-only opt-in: no RW_KERNEL_MAX UI and no native/public ABI change.
        const auto requestedProfile=requested_render_profile();
        if(requestedProfile==rw_rt_interactive::Profile::Invalid)
            throw std::runtime_error("RW_RT_PROFILE_INVALID");
        if(!rw_rt_interactive::eligible(requestedProfile,diagnosticView,
            rt3c2b_enabled_,rt3d_temporal_))
            throw std::runtime_error("RW_RT_INTERACTIVE_REQUIRES_RELAX_QA000_TEMPORAL");
        const bool interactive=requestedProfile==rw_rt_interactive::Profile::Interactive;
        const bool rawCoat=!finalReference&&rt3c2b_enabled_&&rt3d_temporal_&&
            rw_rt_material_maps::raw_coat_view(interactive,diagnosticView,rr1dActive);
        const bool relaxCoat=!finalReference&&rt3c2b_enabled_&&rt3d_temporal_&&
            rw_rt_material_maps::relax_coat_view(interactive,diagnosticView,rr1dActive);
        const bool reblurCoat=!finalReference&&rt3c2b_enabled_&&rt3d_temporal_&&
            rw_rt_material_maps::reblur_coat_view(interactive,diagnosticView,rr1dActive);
        const bool rrCoat=!finalReference&&rt3c2b_enabled_&&rt3d_temporal_&&
            rw_rt_material_maps::rr_coat_view(interactive,diagnosticView,rr1dActive);
        const bool spatialCoat=!finalReference&&rt3c2b_enabled_&&rt3d_temporal_&&
            rw_rt_material_maps::spatial_coat_view(interactive,diagnosticView,rr1dActive);
        const bool allowCoat=finalReference||rawCoat||relaxCoat||reblurCoat||rrCoat||spatialCoat;
        // S112 ordinary regional admission remains RAW107. Only the captured
        // GAS context can enter the canonical fixed-SPP FINAL short path.
        const bool gasFinal=gas&&finalReference&&diagnosticView==0u&&!interactive&&!rr1dActive&&rt3c2b_enabled_&&rt3d_temporal_&&beauty.lighting_mode==0u;
        const bool opticalFinal=finalReference&&!gas&&diagnosticView==0u&&!interactive&&!rr1dActive&&rt3c2b_enabled_&&rt3d_temporal_&&beauty.lighting_mode==0u&&rw_optical_scene::final_optical_scope(regional,compiled);
        wchar_t sssGuideFlag[2]{};
        if(opticalFinal&&GetEnvironmentVariableW(L"RW_GPU_FINAL_GUIDES",sssGuideFlag,2u)==1u&&sssGuideFlag[0]==L'1')throw std::runtime_error("FINAL_SSS_GUIDES_UNSUPPORTED");
        if(regional&&((!rawCoat&&!gasFinal&&!opticalFinal)||(finalAdaptive&&!gasFinal&&!opticalFinal)||scale!=100u||materialMaps||axes))
            throw std::runtime_error("MG_REGIONAL_RT_RAW107_REQUIRED");
        if(bool(gas)!=bool(gasStaging))throw std::runtime_error("RW_GAS_DXR_BINDING_INCOMPLETE");
        if(gas&&gas_probe_&&(!rawCoat||finalReference))throw std::runtime_error("RW_GAS_DXR_QA_PROBE_RAW107_ONLY");
        if(gas){
            // RAW107 or captured canonical FINAL; reconstruction stays fenced.
            // The Session holds the binding through submit.
            if(!gas_available()||!regional||(!rawCoat&&!gasFinal)||scale!=100u||interactive||rr1dActive||(finalAdaptive&&!gasFinal)||
               materialMaps||compiled||axes||rw_raster_regional_optics(regional)||
               !gas->source().matches_regional(regional->base.instances,regional->base.instance_count,regional->base.spans,regional->base.span_count,regional->base.owner_count))
                throw std::runtime_error("RW_GAS_DXR_SCOPE_UNSUPPORTED");
            const auto desc=gasStaging->GetDesc();
            if(desc.Type!=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV||desc.Flags!=D3D12_DESCRIPTOR_HEAP_FLAG_NONE||desc.NumDescriptors!=rw_gas_execution::layout::dxr().count)
                throw std::runtime_error("RW_GAS_DXR_STAGING_LAYOUT");
        }
        if(regional)rw_owned_regional_material::validate(*regional,draw,gas?gas->source().attribute_count():0u);
        optical_scene_=rw_optical_scene::has_optics(regional);
        if(optical_scene_&&((!rawCoat&&!opticalFinal)||beauty.lighting_mode!=0u||materialMaps||axes||!rw_optical_scene::indexed_scope(regional,compiled)))
            throw std::runtime_error("RW_PBR_SCENE_REQUIRES_RAW107_HDRI_UNIFORM");
        const uint32_t materialOwnerCount=regional?regional->base.owner_count:draw.instance_count;
        const bool indexedRaw=compiled&&compiled->indexed_size!=0u;
        const auto* emissionExt=rw_raster_beauty_rt6_v12(&beauty);
        const bool rawEmission=rw_final_material::raw_emission_view(rawCoat,
            emissionExt&&(emissionExt->reserved_v12&rw_final_material::emission_v1)!=0u,
            interactive,diagnosticView,rr1dActive);
        const bool rrEmission=rw_final_material::rr_emission_view(rrCoat,
            emissionExt&&(emissionExt->reserved_v12&rw_final_material::emission_v1)!=0u,
            interactive,diagnosticView,rr1dActive);
        const bool reconstructedEmission=rw_final_material::reconstructed_emission_view(relaxCoat||reblurCoat||spatialCoat,
            emissionExt&&(emissionExt->reserved_v12&rw_final_material::emission_v1)!=0u,
            interactive,diagnosticView,rr1dActive);
        const auto* emissionColors=rw_raster_beauty_rt6_v13(&beauty);
        if(emissionColors&&(!(finalReference||rawEmission||rrEmission||reconstructedEmission)||!rw_final_material::valid_colors(*emissionColors,beauty.material_count)))
            throw std::runtime_error("RW_MAT173_EMISSION_COLOR_SCOPE_INVALID");
        for(uint32_t i=0;i<beauty.material_count;++i)
            if(!rw_final_material::valid(beauty.materials[i].reserved,finalReference||rawEmission||rrEmission||reconstructedEmission))
                throw std::runtime_error("RW_MAT172_EMISSION_SCOPE_INVALID");
        if(rt3c2_frontend_)for(uint32_t i=0;i<beauty.material_count;++i){
            if(!allowCoat&&beauty.materials[i].clearcoat>0.0f)
                throw std::runtime_error("RC83_RT3C2_CLEARCOAT_DEMODULATION_PENDING");
        }
        if(materialMaps&&(!rt3c2b_enabled_||!rw_rt_material_maps::rt_view(interactive,diagnosticView,rr1dActive)||
            !materialImages||materialImages->size()!=materialMaps->image_count||
            !rw_rt_material_maps::supported(*materialMaps,draw.instance_count,allowCoat)))
            throw std::runtime_error("RW_MAT144_RT_TEXTURE_SCOPE_INVALID");
        if(compiled){
            if(materialMaps||axes||!rt3c2b_enabled_||!rw_rt_material_maps::rt_view(interactive,diagnosticView,rr1dActive)||
               !materialImages||materialImages->size()!=compiled->image_count||compiled->instance_count!=materialOwnerCount||!rw_compiled_material::admit(*compiled))
                throw std::runtime_error("RW_TX_MATERIAL_RT_SCOPE_INVALID");
            if(!compiledGpuMaps||compiledGpuMaps->size()!=materialOwnerCount)throw std::runtime_error("RW_TX_GPU_BINDING_MAP_COUNT");
            if(bool(compiled->execution)!=bool(dynamicBuffer))throw std::runtime_error("RW_TX_DYNAMIC_RESIDENCY");
            if(!allowCoat)for(uint32_t i=0;i<compiled->instance_count;++i)for(uint32_t semantic:{21u,rw_property_index::legacy_emission_color})if(rw_compiled_material::property_spatial(*compiled,i,semantic))
                throw std::runtime_error("RW_TX_MATERIAL_RT_SLOT_POLICY");
            // S211: canonical Coat Weight is evaluated at every admitted hit.
            // Preserve the existing no-Coat target fence for indexed-only sources.
            if(!allowCoat&&indexedRaw)for(uint32_t i=0;i<compiled->instance_count;++i)
                if(!rw_property_index::target_coat_inactive_or_absent(compiled->indexed,size_t(compiled->indexed_size),i)||!rw_property_index::target_fuzz_inactive_or_absent(compiled->indexed,size_t(compiled->indexed_size),i))
                    throw std::runtime_error("RW_TX_MATERIAL_RT_SLOT_POLICY");
        }
        if(authoredFrames&&(!rt3c2b_enabled_||!rw_rt_material_maps::rt_view(interactive,diagnosticView,rr1dActive)))
            throw std::runtime_error("RW_FRAME187_RT_SCOPE_INVALID");
        if(finalReference && (interactive||rr1dActive||diagnosticView!=0u||scale!=100u||!rt3d_temporal_||!rt3c2b_enabled_))
            throw std::runtime_error("FINAL_RAW_ROUTE_INVALID");
        if(rr1dActive && (!interactive||!rr1b_guides_.configured()||!rt3c2b_enabled_))
            throw std::runtime_error("RW_RR1D_INTERACTIVE_GUIDE_PATH_UNAVAILABLE");
        const bool rtDlaaTest=interactive && rw_rt_modes::dlaa(diagnosticView);
        // Selecting DLAA requires a real SDK-ready RT target and raster-owned
        // jitter from the SAME host frame. No fabricated DLAA or silent TAA.
        if(rtDlaaTest && (!rtDlaaHdr || !rtDlaaJitter ||
           rtDlaaHdr->GetDesc().Width!=draw.width ||
           rtDlaaHdr->GetDesc().Height!=draw.height ||
           rtDlaaHdr->GetDesc().Format!=DXGI_FORMAT_R16G16B16A16_FLOAT))
            throw std::runtime_error("RW_RT_INT1_DLAA_HDR_JITTER_INCOMPLETE");
        if(!rtDlaaTest && (rtDlaaHdr || rtDlaaJitter))
            throw std::runtime_error("RW_RT_INT1_DLAA_NOT_SELECTED");
        // AA-2 physical Primary-Ray AA must run native 1x: internal pixel is
        // equivalent to the presentation pixel for correct 2x2 coverage. Other
        // production presets remain free to choose scaled resolution.
        if((rw_rt_int2::candidate(diagnosticView) || rw_rt_modes::dlaa(diagnosticView)) && scale!=100u)
            throw std::runtime_error("RW_INT2_ADAPTIVE_PRIMARY_NATIVE_1X_REQUIRED");
        if(interactive!=interactive_active_){
            reset_progressive_history(); // distinct NRD/FP32 temporal epochs
            interactive_active_=interactive;
        }
        // A record epoch is bounded by the raster submit/fence. The following
        // flags are CPU command-recording receipts, NOT per-resource GPU accesses.
        s20f1_pass_mask_=0;
        aa_current_frame_={};
        aa_current_frame_.shaderLoaded=rt_edge_aa_dxil_loaded_||bool(rt_coverage_pso_);
        aa_current_frame_.psoCreated=bool(rt_edge_aa_pso_||rt_coverage_pso_);
        aa_current_frame_.coveragePipelineReady=bool(rt_coverage_pso_);
        aa_current_frame_.interactive=interactive;
        // QA153 and QA156 have identical resources but independent histories.
        // Never sample a QA153 history after switching to experimental QA156.
        if(!rw_rt_aa0e3::temporal_lane(diagnosticView) || s20f1_view_!=diagnosticView){
            rt_taa_history_valid_=false;rt_taa_selected_=false;
        }
        rt_taa_pending_=false; // only an accepted fence may publish a new history
        // Reconstruction/AA selection defines a distinct temporal epoch.
        // Reusing RELAX NRD history in REBLUR (or vice versa) is invalid.
        if(interactive && s20f1_view_!=diagnosticView)
            reset_progressive_history();
        s20f1_view_=diagnosticView;
        s20f1_scale_percent_=scale;
        s20f1_backend_=static_cast<uint32_t>(finalReference?rw_rt_reconstruction::Backend::RawFp32:rw_rt_reconstruction::from_view(diagnosticView));
        ensure_image(internalW,internalH,draw.width,draw.height,
            nrd_normal_guide_dxgi(diagnosticView));
        if(rt3c2b_enabled_&&!finalReference&&!rr1dActive)ensure_primary_emission_mean();
        if(rr1dActive&&!rr_primary_material_){
            rr_primary_material_=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
                image_desc(w_,h_,DXGI_FORMAT_R32G32B32A32_FLOAT),D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
            D3D12_UNORDERED_ACCESS_VIEW_DESC v{};v.ViewDimension=D3D12_UAV_DIMENSION_TEXTURE2D;
            v.Format=DXGI_FORMAT_R32G32B32A32_FLOAT;
            auto h=heap_->GetCPUDescriptorHandleForHeapStart();
            h.ptr+=device_->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV)*rw_rt_material_maps::rr_primary_uav;
            device_->CreateUnorderedAccessView(rr_primary_material_.Get(),nullptr,&v,h);
        }
        if(rr1dActive&&!rr_primary_coat_){
            rr_primary_coat_=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
                image_desc(w_,h_,DXGI_FORMAT_R32G32B32A32_FLOAT),D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
            D3D12_UNORDERED_ACCESS_VIEW_DESC v{};v.ViewDimension=D3D12_UAV_DIMENSION_TEXTURE2D;
            v.Format=DXGI_FORMAT_R32G32B32A32_FLOAT;
            auto h=heap_->GetCPUDescriptorHandleForHeapStart();
            h.ptr+=device_->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV)*rw_rt_material_maps::rr_coat_uav;
            device_->CreateUnorderedAccessView(rr_primary_coat_.Get(),nullptr,&v,h);
        }
        if(diagnosticView==161u || diagnosticView==163u)ensure_qa161_studio_signals();
        const bool depthHistoryLane=interactive &&
            (diagnosticView==0u || (diagnosticView>=153u && diagnosticView<=156u) || rw_rt_modes::reblur(diagnosticView) || rw_rt_modes::dlaa(diagnosticView) ||
             rw_rt_int2::candidate(diagnosticView));
        // REBLUR does not accept the custom RELAX history-confidence inputs.
        const bool neutralConfidenceLane=interactive &&
            (diagnosticView==0u || (diagnosticView>=153u && diagnosticView<=156u) ||
             (rw_rt_int2::candidate(diagnosticView) && !rw_rt_modes::reblur(diagnosticView)) || (diagnosticView==169u || diagnosticView==171u));
        if(depthHistoryLane && !rt6_previous_viewz_){
            // 0F-2 MAIN: persistent fenced previous ViewZ for depth/ID correspondence.
            rt6_previous_viewz_=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
                image_desc(w_,h_,DXGI_FORMAT_R32_FLOAT),
                D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE);
            D3D12_SHADER_RESOURCE_VIEW_DESC depthSrv{};
            depthSrv.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
            depthSrv.Format=DXGI_FORMAT_R32_FLOAT;
            depthSrv.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;
            depthSrv.Texture2D.MipLevels=1u;
            auto h=heap_->GetCPUDescriptorHandleForHeapStart();
            h.ptr+=26u*device_->GetDescriptorHandleIncrementSize(
                D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
            device_->CreateShaderResourceView(rt6_previous_viewz_.Get(),&depthSrv,h);
            test_depth_ready_=false;
        }
        // The previous depth atlas is retained while switching MAIN/TEST.
        // The editor owns the explicit temporal epoch reset on mode change.
        if(!depthHistoryLane){test_depth_ready_=false;pending_test_depth_=false;}
        if(neutralConfidenceLane && !rt6_neutral_confidence_[0]){
            D3D12_FEATURE_DATA_FORMAT_SUPPORT support{};
            support.Format=DXGI_FORMAT_R8_UNORM;
            checked(device_->CheckFeatureSupport(D3D12_FEATURE_FORMAT_SUPPORT,&support,sizeof(support)),
                "RW_RT_MOTION0F3_R8_FORMAT_QUERY_FAILED");
            if(!(support.Support1&D3D12_FORMAT_SUPPORT1_TEXTURE2D) ||
               !(support.Support2&D3D12_FORMAT_SUPPORT2_UAV_TYPED_STORE))
                throw std::runtime_error("RW_RT_MOTION0F3_R8_UAV_UNSUPPORTED");
            // ClearUnorderedAccessViewFloat needs a separate NON-shader-visible
            // CPU descriptor alongside the shader-visible GPU descriptor.
            D3D12_DESCRIPTOR_HEAP_DESC cpuDesc{};
            cpuDesc.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
            cpuDesc.NumDescriptors=2u;
            cpuDesc.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_NONE;
            checked(device_->CreateDescriptorHeap(&cpuDesc,
                IID_PPV_ARGS(rt6_confidence_clear_cpu_heap_.GetAddressOf())),
                "RW_RT_MOTION0F3_CPU_DESCRIPTOR_HEAP_FAILED");
            const UINT stride=device_->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
            for(UINT i=0;i<2u;++i){
                rt6_neutral_confidence_[i]=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
                    image_desc(w_,h_,DXGI_FORMAT_R8_UNORM),D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
                D3D12_UNORDERED_ACCESS_VIEW_DESC u{};
                u.ViewDimension=D3D12_UAV_DIMENSION_TEXTURE2D;
                u.Format=DXGI_FORMAT_R8_UNORM;
                auto h=heap_->GetCPUDescriptorHandleForHeapStart();h.ptr+=stride*(30u+i);
                device_->CreateUnorderedAccessView(rt6_neutral_confidence_[i].Get(),nullptr,&u,h);
                auto cpu=rt6_confidence_clear_cpu_heap_->GetCPUDescriptorHandleForHeapStart();
                cpu.ptr+=stride*i;
                device_->CreateUnorderedAccessView(rt6_neutral_confidence_[i].Get(),nullptr,&u,cpu);
            }
        }
        if(neutralConfidenceLane && !rt6_current_nee_seed_){
            const UINT stride=device_->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
            const DXGI_FORMAT directFormat=DXGI_FORMAT_R32G32B32A32_FLOAT;
            for(UINT i=0;i<2u;++i){
                rt6_previous_direct_[i]=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
                    image_desc(w_,h_,directFormat),D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE);
                D3D12_SHADER_RESOURCE_VIEW_DESC srv{};
                srv.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
                srv.Format=directFormat;srv.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;
                srv.Texture2D.MipLevels=1u;
                auto h=heap_->GetCPUDescriptorHandleForHeapStart();h.ptr+=stride*(27u+i);
                device_->CreateShaderResourceView(rt6_previous_direct_[i].Get(),&srv,h);
            }
            rt6_current_nee_seed_=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
                image_desc(w_,h_,DXGI_FORMAT_R32_UINT),D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
            rt6_previous_nee_seed_=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
                image_desc(w_,h_,DXGI_FORMAT_R32_UINT),D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE);
            D3D12_UNORDERED_ACCESS_VIEW_DESC u{};
            u.ViewDimension=D3D12_UAV_DIMENSION_TEXTURE2D;u.Format=DXGI_FORMAT_R32_UINT;
            auto seedUav=heap_->GetCPUDescriptorHandleForHeapStart();seedUav.ptr+=stride*21u;
            device_->CreateUnorderedAccessView(rt6_current_nee_seed_.Get(),nullptr,&u,seedUav);
            D3D12_SHADER_RESOURCE_VIEW_DESC seedSrv{};
            seedSrv.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
            seedSrv.Format=DXGI_FORMAT_R32_UINT;
            seedSrv.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;seedSrv.Texture2D.MipLevels=1u;
            auto oldSeed=heap_->GetCPUDescriptorHandleForHeapStart();oldSeed.ptr+=stride*29u;
            device_->CreateShaderResourceView(rt6_previous_nee_seed_.Get(),&seedSrv,oldSeed);
            // 4B2: three CPU-only descriptors for UAV clears (seed, gradients).
            // Shader-visible versions use the regular DXR table at u21..u23.
            D3D12_DESCRIPTOR_HEAP_DESC cpu{};
            cpu.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
            cpu.NumDescriptors=3u;cpu.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_NONE;
            checked(device_->CreateDescriptorHeap(&cpu,
                IID_PPV_ARGS(rt6_gradient_clear_cpu_heap_.GetAddressOf())),
                "RW_RT_MOTION0F4B2_GRADIENT_CPU_HEAP_FAILED");
            auto cpuSeed=rt6_gradient_clear_cpu_heap_->GetCPUDescriptorHandleForHeapStart();
            device_->CreateUnorderedAccessView(rt6_current_nee_seed_.Get(),nullptr,&u,cpuSeed);
            for(UINT i=0;i<2u;++i){
                rt6_previous_space_gradient_[i]=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
                    image_desc(w_,h_,DXGI_FORMAT_R32_UINT),D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
                auto gpuUav=heap_->GetCPUDescriptorHandleForHeapStart();
                gpuUav.ptr+=stride*(22u+i);
                device_->CreateUnorderedAccessView(rt6_previous_space_gradient_[i].Get(),nullptr,&u,gpuUav);
                auto cpuUav=cpuSeed;cpuUav.ptr+=stride*(1u+i);
                device_->CreateUnorderedAccessView(rt6_previous_space_gradient_[i].Get(),nullptr,&u,cpuUav);
            }
            rt6_previous_geometry_=create(device_.Get(),D3D12_HEAP_TYPE_DEFAULT,
                image_desc(w_,h_,DXGI_FORMAT_R32G32B32A32_FLOAT),
                D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE);
            // Dedicated compute heap avoids aliasing DXR t6..t11 table slots.
            D3D12_DESCRIPTOR_HEAP_DESC filter{};
            filter.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
            filter.NumDescriptors=7u;filter.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
            checked(device_->CreateDescriptorHeap(&filter,
                IID_PPV_ARGS(rt6_confidence_filter_heap_.GetAddressOf())),
                "RW_RT_MOTION0F4B2_FILTER_HEAP_FAILED");
            auto desc=rt6_confidence_filter_heap_->GetCPUDescriptorHandleForHeapStart();
            D3D12_UNORDERED_ACCESS_VIEW_DESC confidUav{};
            confidUav.Format=DXGI_FORMAT_R8_UNORM;
            confidUav.ViewDimension=D3D12_UAV_DIMENSION_TEXTURE2D;
            for(UINT i=0;i<2u;++i){
                device_->CreateUnorderedAccessView(rt6_neutral_confidence_[i].Get(),nullptr,
                    &confidUav,desc);desc.ptr+=stride;
            }
            ID3D12Resource* srvResources[]={rt6_previous_space_gradient_[0].Get(),
                rt6_previous_space_gradient_[1].Get(),rt6_identity_anchor_.Get(),
                rt6_previous_viewz_.Get(),rt6_previous_geometry_.Get()};
            const DXGI_FORMAT srvFormats[]={DXGI_FORMAT_R32_UINT,DXGI_FORMAT_R32_UINT,
                DXGI_FORMAT_R32_UINT,DXGI_FORMAT_R32_FLOAT,DXGI_FORMAT_R32G32B32A32_FLOAT};
            for(UINT i=0;i<5u;++i){
                D3D12_SHADER_RESOURCE_VIEW_DESC sd{};
                sd.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
                sd.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;
                sd.Texture2D.MipLevels=1u;sd.Format=srvFormats[i];
                device_->CreateShaderResourceView(srvResources[i],&sd,desc);desc.ptr+=stride;
            }
            rt6_previous_nee_ready_=false;rt6_pending_nee_snapshot_=false;
        }
        update_validation_surface(diagnosticView); // GPU-only conditional allocation
        aa_current_frame_.eligible=interactive && (diagnosticView==0u || rw_rt_aa0e3::temporal_lane(diagnosticView) ||
            rw_rt_int2::candidate(diagnosticView)) &&
            w_==present_w_ && h_==present_h_;
        if(rt2b_guided_){
            if(!environmentBytes)throw std::runtime_error("RC83_RT2B_ENV_BYTES_MISSING");
            ensure_environment_alias(*environmentBytes,environmentEpoch);
        }
        // Explicit identity: any geometry, transform, camera, lighting, palette,
        // or viewport edit restarts the GPU-resident HDR history.
        uint64_t hash=kHashOffset;
        uint64_t staticContentHash=kHashOffset; // EXCLUDES camera; includes ALL material/lighting
        uint64_t geometryHash=kHashOffset;
        uint64_t normalsContentHash=kHashOffset;
        const auto add=[&](const void* v,size_t n){
            hash=mix(hash,v,n);staticContentHash=mix(staticContentHash,v,n);
        };
        const auto addCamera=[&](const void* v,size_t n){hash=mix(hash,v,n);};
        const auto addGeometry=[&](const void* v,size_t n){geometryHash=mix(geometryHash,v,n);};
        addGeometry(&draw.scene_revision,sizeof(draw.scene_revision));
        addGeometry(&draw.width,sizeof(draw.width));
        addGeometry(&draw.height,sizeof(draw.height));
        // The scene_revision changes on object moves. That must not clear
        // RELAX history for the entire viewport in Interactive mode.
        if(interactive)hash=mix(hash,&draw.scene_revision,sizeof(draw.scene_revision));
        else add(&draw.scene_revision,sizeof(draw.scene_revision));
        rr_primary_material_key_=0;
        // UV data is derived from immutable mesh geometry but participates in
        // the material history key explicitly, including exact f32 UV bits.
        const auto emptyCorner=rw_authored_ray_corner::corner(rw_material_chart::CornerV2{0.f,0.f,2u,{},{},{}});
        const auto* chartData=(materialMaps||compiled||authoredFrames||gas)?materialCorners.data():&emptyCorner;
        const size_t chartCount=(materialMaps||compiled||authoredFrames||gas)?materialCorners.size():1u;
        const size_t chartBytes=chartCount*sizeof(rw_authored_ray_corner::CornerV3);
        const bool derivedHashHit=derivedStreamGeneration&&derived_stream_generation_==derivedStreamGeneration;
        const uint64_t chartHash=derivedHashHit?cached_chart_hash_:mix(kHashOffset,chartData,chartBytes);
        if(materialMaps||compiled||authoredFrames||gas)add(&chartHash,sizeof(chartHash));
        if(materialMaps){const uint32_t materialTag=0x142u;add(&materialTag,sizeof(materialTag));
            add(materialMaps->maps,size_t(materialMaps->instance_count)*sizeof(RwRasterMaterialInstanceV7));
            if(axes)add(axes->maps,size_t(axes->instance_count)*sizeof(RwRasterMaterialInstanceV8));
            if(!texture_content_valid_||texture_content_revision_!=draw.scene_revision||texture_content_final_reference_!=allowCoat){
                uint64_t imageHash=kHashOffset;
                imageHash=mix(imageHash,&materialMaps->image_count,sizeof(materialMaps->image_count));
                for(uint32_t i=0;i<materialMaps->image_count;++i){
                    const auto& image=materialMaps->images[i];
                    imageHash=mix(imageHash,&image.width,sizeof(image.width));
                    imageHash=mix(imageHash,&image.height,sizeof(image.height));
                    imageHash=mix(imageHash,&image.mip_count,sizeof(image.mip_count));
                    imageHash=mix(imageHash,&image.byte_count,sizeof(image.byte_count));
                    imageHash=mix(imageHash,image.bytes,size_t(image.byte_count));
                }
                texture_content_hash_=imageHash;texture_content_revision_=draw.scene_revision;texture_content_final_reference_=allowCoat;texture_content_valid_=true;
            }
            add(&texture_content_hash_,sizeof(texture_content_hash_));
            rr_primary_material_key_=mix(texture_content_hash_,materialMaps->maps,size_t(materialMaps->instance_count)*sizeof(RwRasterMaterialInstanceV7));
            if(axes)rr_primary_material_key_=mix(rr_primary_material_key_,axes->maps,size_t(axes->instance_count)*sizeof(RwRasterMaterialInstanceV8));
            rr_primary_material_key_=mix(rr_primary_material_key_,&chartHash,sizeof(chartHash));
        }else if(compiled){
            const uint32_t materialTag=0x249u;add(&materialTag,sizeof(materialTag));
            uint64_t imageHash=kHashOffset;imageHash=mix(imageHash,&compiled->image_count,sizeof(compiled->image_count));
            for(uint32_t i=0;i<compiled->image_count;++i){const auto& a=compiled->images[i].artifact;
                imageHash=mix(imageHash,a.compile_key,32);imageHash=mix(imageHash,a.payload_sha256,32);
            }
            add(&imageHash,sizeof(imageHash));add(compiledGpuMaps->data(),size_t(compiled->instance_count)*sizeof(RwRasterMaterialInstanceV8));
            rr_primary_material_key_=mix(imageHash,compiledGpuMaps->data(),size_t(compiled->instance_count)*sizeof(RwRasterMaterialInstanceV8));
            if(compiled->execution){const auto& e=*compiled->execution;
                const auto add_dynamic=[&](const void* data,size_t bytes){add(data,bytes);rr_primary_material_key_=mix(rr_primary_material_key_,data,bytes);};
                add_dynamic(e.records,size_t(e.record_count)*sizeof(e.records[0]));add_dynamic(e.spans,size_t(e.program_count)*sizeof(e.spans[0]));
                add_dynamic(e.slots,size_t(e.owner_count)*sizeof(e.slots[0]));add_dynamic(e.sources,size_t(e.source_count)*sizeof(uint32_t));}
            if(indexedRaw){const uint32_t indexTag=rw_property_index::abi;add(&indexTag,sizeof(indexTag));add(compiled->indexed,size_t(compiled->indexed_size));rr_primary_material_key_=mix(rr_primary_material_key_,compiled->indexed,size_t(compiled->indexed_size));}
            rr_primary_material_key_=mix(rr_primary_material_key_,&chartHash,sizeof(chartHash));
            texture_content_valid_=false; // cannot reuse legacy byte-hash cache
        }else if(gas){
            // Accumulation must reset on contextual data, VM or image revision
            // changes, including when a caller reuses the draw scene revision.
            const auto& src=gas->source();const uint32_t tag=0x47415301u;add(&tag,sizeof(tag));
            add(src.pin().context.data(),src.pin().context.size());
            add(src.indexed().data(),src.indexed().size());add(src.vm().data(),src.vm().size()*4u);
            add(src.gas().data(),src.gas().size()*4u);
            if(!src.sources().empty())add(src.sources().data(),src.sources().size()*4u);
            for(const auto& image:src.images()){const auto a=image->view();add(a.artifact.compile_key,32u);add(a.artifact.payload_sha256,32u);}
            rr_primary_material_key_=staticContentHash;texture_content_valid_=false;
        }else texture_content_valid_=false;
        // Accepted MAIN 4B2 and the new isolated TEST have independent temporal histories.
        // Any experimental or AA-OFF view gets a distinct vendor temporal epoch.
        if(interactive && diagnosticView!=0u)add(&diagnosticView,sizeof(diagnosticView));
        add(&environmentEpoch,sizeof(environmentEpoch));
        add(&environmentRotation,sizeof(environmentRotation));
        add(&draw.width,sizeof(draw.width));add(&draw.height,sizeof(draw.height));
        add(&draw.mesh_count,sizeof(draw.mesh_count));
        add(&draw.instance_count,sizeof(draw.instance_count));
        addCamera(draw.view_projection_column_major,sizeof(draw.view_projection_column_major));
        // S20F43 / accepted STUDIO_0A-1: both Interactive lanes use 4B2
        // lighting confidence to track a camera-follow rig without a full
        // NRD history reset. The old policy remains available in rollback.
        // Missing fenced history retains the conservative reset fallback.
        const auto* rt6V3=rw_raster_beauty_rt6_v3(&beauty);
        const bool studioWorldLocked=beauty.lighting_mode!=0u && rt6V3 &&
            rt6V3->studio_rig_mode==1u;
        const bool studioCameraResetsHistory=rw_rt_studio0a::camera_rig_changes_static_epoch(
            beauty.lighting_mode!=0u,studioWorldLocked,interactive,diagnosticView,
            neutralConfidenceLane && rt6_previous_nee_ready_);
        if(studioCameraResetsHistory)
            add(draw.view_projection_column_major,sizeof(draw.view_projection_column_major));
        add(&beauty.lighting_mode,sizeof(beauty.lighting_mode));
        addCamera(&beauty.camera_position_xyz,sizeof(beauty.camera_position_xyz));
        // S20E_19B: QA000 and QA152 store linear mean radiance; display
        // exposure is compositor-only, matching the other linear backends.
        const bool displayOnlyExposure=diagnosticView==0u ||
            (diagnosticView>=105u && diagnosticView<=152u) ||
            (diagnosticView>=153u && diagnosticView<=156u) || rw_rt_modes::reblur(diagnosticView) || rw_rt_modes::dlaa(diagnosticView) || diagnosticView==157u || diagnosticView==158u || diagnosticView==159u || diagnosticView==160u || diagnosticView==161u || diagnosticView==162u || diagnosticView==163u || rw_rt_int2::candidate(diagnosticView);
        if(displayOnlyExposure)add(&beauty.environment,sizeof(float)*5u);
        else add(&beauty.exposure,sizeof(float)*6u);
        // RT6-1B: geometric source sizes are part of the immutable frame inputs.
        // A size edit must reset path samples AND NRD history, not silently reuse them.
        std::array<float,3> rt6SoftboxSizes{1.f,1.f,1.f};
        if(const auto* rt6=rw_raster_beauty_rt6(&beauty)){
            rt6SoftboxSizes={rt6->key_size,rt6->fill_size,rt6->rim_size};
            for(float value:rt6SoftboxSizes)if(!std::isfinite(value)||value<.25f||value>3.f)
                throw std::runtime_error("RW_RT6_STUDIO_SOFTBOX_SCALE_INVALID");
        }
        const auto* rt6V4=rw_raster_beauty_rt6_v4(&beauty);
        const auto* rt6V5=rw_raster_beauty_rt6_v5(&beauty);
        const auto* rt6V6=rw_raster_beauty_rt6_v6(&beauty);
        const auto* quality=rw_raster_beauty_rt6_v7(&beauty);
        const auto* qualityV8=rw_raster_beauty_rt6_v8(&beauty);
        // RT_INTERACTIVE_0A-HF1: RT6 preset validation must see the authored
        // SPP target (FAST=16, BALANCED=128, etc.). Interactive bypasses only
        // the progressive convergence/reuse gate, NOT the quality contract.
        const uint32_t qualityTarget=quality?quality->target_spp:0u;
        const uint32_t maxIndirectDepth=qualityV8?qualityV8->max_indirect_depth:3u;
        if(!(finalReference?rw_rt6_quality::valid_final_depth(maxIndirectDepth):rw_rt6_quality::valid_depth(maxIndirectDepth))||
           (qualityV8&&qualityV8->reserved_v8!=0u))
            throw std::runtime_error("RW_RT6_QUALITY_DEPTH_INVALID");
        if(gas&&finalReference&&!rw_rt6_quality::gas_final_supported(maxIndirectDepth,finalAdaptive))
            throw std::runtime_error("FINAL_GAS_DEPTH_REQUIRED");
        if(finalReference && (!quality||quality->quality_preset!=rw_rt6_quality::Custom||!rw_rt6_quality::valid_final_spp(qualityTarget)))
            throw std::runtime_error("FINAL_RAW_SPP_INVALID");
        if(!finalReference && quality && !(rw_raster_beauty_rt6_v10(&beauty)?
           rw_rt6_quality::valid_v10(quality->quality_preset,qualityTarget):
           rw_rt6_quality::valid(quality->quality_preset,qualityTarget)))
            throw std::runtime_error("RW_RT6_QUALITY_PRESET_INVALID");
        if(quality){add(&quality->quality_preset,sizeof(quality->quality_preset));
                    add(&qualityTarget,sizeof(qualityTarget));}
        // WB31: private selectors are read once before the accumulation identity.
        // Legacy short is QA-only, never an automatic fallback.
        wchar_t finalQa[2]{},finalCompare[2]{},finalLegacy[2]{};
        const bool qaFinal=finalReference&&!gas&&!opticalFinal&&maxIndirectDepth==5u&&!finalAdaptive&&
            GetEnvironmentVariableW(L"RW_GPU_FINAL_QA_DIAGNOSTICS",finalQa,2u)==1u&&finalQa[0]==L'1';
        const bool compareLong=qaFinal&&GetEnvironmentVariableW(L"RW_GPU_FINAL_QA_COMPARE_LONG",finalCompare,2u)==1u&&finalCompare[0]==L'1';
        const bool legacyFinal=qaFinal&&GetEnvironmentVariableW(L"RW_GPU_FINAL_QA_LEGACY_SHORT",finalLegacy,2u)==1u&&finalLegacy[0]==L'1';
        if(compareLong&&legacyFinal)throw std::runtime_error("FINAL_QA_SELECTOR_CONFLICT");
        wchar_t msQa[2]{},msRequest[2]{};
        const wchar_t msOverride=GetEnvironmentVariableW(L"RW_GPU_FINAL_QA_GGX_MS",msRequest,2u)==1u?msRequest[0]:L'\0';
        const bool msAuthorized=GetEnvironmentVariableW(L"RW_GPU_FINAL_QA_DIAGNOSTICS",msQa,2u)==1u&&msQa[0]==L'1';
        const bool mixedOrdinaryFinal=opticalFinal&&rw_optical_scene::final_has_ordinary(regional);
        const bool msScope=finalReference&&!gas&&!legacyFinal&&beauty.lighting_mode==0u&&!interactive&&!rr1dActive&&diagnosticView==0u&&scale==100u&&(!optical_scene_||mixedOrdinaryFinal)&&rt3d_temporal_&&rt3c2b_enabled_;
        const auto msMode=rw_rt6_quality::surface_mode(msScope,finalAdaptive,msAuthorized,msOverride);
        if(msMode==rw_rt6_quality::SurfaceMode::Invalid)throw std::runtime_error("FINAL_GGX_MS_QA_SCOPE");
        const bool msCandidate=rw_rt6_quality::surface_compensated(msMode);
        const bool finalLongPath=(finalReference&&(!opticalFinal||mixedOrdinaryFinal)&&rw_rt6_quality::final_long_path(maxIndirectDepth))||compareLong;
        const bool finalShortPath=finalReference&&!gas&&(!opticalFinal||mixedOrdinaryFinal)&&!finalLongPath&&!legacyFinal;
        if(finalShortPath&&maxIndirectDepth>5u)throw std::runtime_error("FINAL_SHORT_DEPTH_SCOPE_INVALID");
        if(finalReference&&!gas&&((optical_scene_&&!opticalFinal)||interactive||rr1dActive||diagnosticView!=0u||scale!=100u||!rt3d_temporal_||!rt3c2b_enabled_))
            throw std::runtime_error("FINAL_ORDINARY_PATH_SCOPE_INVALID");
        if(finalReference&&!gas){add(&compareLong,sizeof(compareLong));add(&legacyFinal,sizeof(legacyFinal));}
        if(finalReference&&!gas)add(&msCandidate,sizeof(msCandidate));
        add(&maxIndirectDepth,sizeof(maxIndirectDepth));
        if(finalReference){add(&finalReference,sizeof(finalReference));add(&finalAdaptive,sizeof(finalAdaptive));}
        add(&diagnosticView,sizeof(diagnosticView));
        add(&scale,sizeof(scale));
        if(beauty.lighting_mode!=0u){
            add(rt6SoftboxSizes.data(),sizeof(rt6SoftboxSizes));
            if(rt6V4){
                for(const auto& detail:rt6V4->lights){
                    for(float c:detail.color_linear)
                        if(!std::isfinite(c)||c<0.f||c>1.f)throw std::runtime_error("RW_LIGHT2_COLOR_INVALID");
                    if(!std::isfinite(detail.width_scale)||detail.width_scale<.25f||detail.width_scale>3.f||
                       !std::isfinite(detail.height_scale)||detail.height_scale<.25f||detail.height_scale>3.f)
                        throw std::runtime_error("RW_LIGHT2_SIZE_INVALID");
                }
                add(rt6V4->lights,sizeof(rt6V4->lights));
            }
            if(rt6V5){
                for(const auto& p:rt6V5->poses){
                    for(float x:p.offset_r)if(!std::isfinite(x)||x< -3.f||x>3.f)
                        throw std::runtime_error("RW_LIGHT2B_OFFSET_INVALID");
                    for(float x:p.rotation_deg_xyz)if(!std::isfinite(x)||x< -180.f||x>180.f)
                        throw std::runtime_error("RW_LIGHT2B_ROTATION_INVALID");
                }
                add(rt6V5->poses,sizeof(rt6V5->poses));
            }
            if(rt6V6){
                if(rt6V6->user_light_count>253u||
                   (rt6V6->user_light_count&&!rt6V6->user_lights))
                   throw std::runtime_error("RW_LIGHT3_USER_GPU_LIST_INVALID");
                add(&rt6V6->user_light_count,sizeof(rt6V6->user_light_count));
                if(rt6V6->user_light_count)
                    add(rt6V6->user_lights,size_t(rt6V6->user_light_count)*sizeof(RwRasterStudioUserLightV1));
            }
            const uint32_t rigMode=rt6V3?rt6V3->studio_rig_mode:0u;
            const float rigAzimuth=rt6V3?rt6V3->studio_rig_azimuth_deg:0.f;
            if(rigMode>1u||!std::isfinite(rigAzimuth)||rigAzimuth<0.f||rigAzimuth>360.f)
                throw std::runtime_error("RW_RT6_STUDIO_RIG_INVALID");
            add(&rigMode,sizeof(rigMode));add(&rigAzimuth,sizeof(rigAzimuth));
        }
        for(uint32_t i=0;i<draw.mesh_count;++i){
            const auto& m=draw.meshes[i];
            add(&m.vertex_count,sizeof(m.vertex_count));add(&m.index_count,sizeof(m.index_count));
            add(m.positions_xyz,size_t(m.vertex_count)*3*sizeof(float));
            add(m.indices,size_t(m.index_count)*sizeof(uint32_t));
            addGeometry(m.positions_xyz,size_t(m.vertex_count)*3*sizeof(float));
            addGeometry(m.indices,size_t(m.index_count)*sizeof(uint32_t));
            // Mesh source is hashed anyway for RT epoch invalidation; reuse
            // that walk to identify the immutable face-normal GPU payload.
            if(!derivedHashHit){normalsContentHash=mix(normalsContentHash,m.positions_xyz,
                                   size_t(m.vertex_count)*3*sizeof(float));
            normalsContentHash=mix(normalsContentHash,m.indices,
                                   size_t(m.index_count)*sizeof(uint32_t));}
        }
        if(derivedHashHit)normalsContentHash=cached_normals_hash_;
        else{
            normalsContentHash=mix(normalsContentHash,xyzNormals.data(),xyzNormals.size()*sizeof(float));
            normalsContentHash=mix(normalsContentHash,meshOffsets.data(),meshOffsets.size()*sizeof(uint32_t));
            cached_chart_hash_=chartHash;cached_normals_hash_=normalsContentHash;derived_stream_generation_=derivedStreamGeneration;
        }
        if(authoredFrames){
            const uint32_t frameTag=187u;add(&frameTag,sizeof(frameTag));
            add(&normalsContentHash,sizeof(normalsContentHash));
            rr_primary_material_key_=mix(rr_primary_material_key_,&normalsContentHash,sizeof(normalsContentHash));
            rr_primary_material_key_=mix(rr_primary_material_key_,&chartHash,sizeof(chartHash));
        }
        // S19E: identify only standalone, closed Z cylinders (with cap centers).
        // Never infer an analytic guide for a composite / cone / arbitrary mesh.
        std::vector<rw_rt6_analytic_cylinder::Candidate> cylinderCandidates(draw.mesh_count);
        if(diagnosticView>=69u && diagnosticView<=74u){
            for(uint32_t mi=0;mi<draw.mesh_count;++mi){
                const auto& mesh=draw.meshes[mi];
                cylinderCandidates[mi]=rw_rt6_analytic_cylinder::detect(
                    mesh.positions_xyz,mesh.vertex_count,mesh.indices,mesh.index_count);
            }
        }
        std::vector<Surface> typed(draw.instance_count);
        for(uint32_t i=0;i<draw.instance_count;++i){
            const auto& m=beauty.materials[i];const auto& inst=draw.instances[i];
            auto& dst=typed[i];
            for(int k=0;k<3;++k)dst.baseMetallic[k]=m.base_color_linear[k];
            dst.baseMetallic[3]=m.metallic;
            dst.roughCoat[0]=m.roughness;dst.roughCoat[1]=m.clearcoat;
            if(finalReference)dst.roughCoat[2]=m.reserved; // S131 emission scale, same structured stride
            else if(rawEmission||rrEmission||reconstructedEmission)dst.roughCoat[2]=m.reserved; // S172/S175/S176 live emission
            dst.normalStart=meshOffsets[inst.mesh_index];
            // S19F private padding: positive local radius bits + local center XY bits.
            // Zero radius means untagged; no changes to the 48-byte Surface ABI.
            if(diagnosticView>=69u && diagnosticView<=74u){
                const auto& cylinder=cylinderCandidates[inst.mesh_index];
                if(cylinder.valid){
                    dst.padding[0]=rw_rt6_analytic_cylinder::bits(cylinder.radius);
                    dst.padding[1]=rw_rt6_analytic_cylinder::bits(cylinder.cx);
                    dst.padding[2]=rw_rt6_analytic_cylinder::bits(cylinder.cy);
                }
            }
            // S173/S175: only admitted production paths use these otherwise diagnostic-only lanes.
            if(emissionColors){
                const auto& ec=emissionColors->emission_colors[i];
                rw_final_material::pack_color(dst,ec);
                add(&ec,sizeof(ec));
            }
            add(&inst.mesh_index,sizeof(inst.mesh_index));
            // Moving an object changes the progressive epoch, not the
            // interactive scene content epoch. Its motion is carried by t6.
            if(interactive)hash=mix(hash,inst.model_column_major,sizeof(inst.model_column_major));
            else add(inst.model_column_major,sizeof(inst.model_column_major));
            addGeometry(&inst.mesh_index,sizeof(inst.mesh_index));
            addGeometry(inst.model_column_major,sizeof(inst.model_column_major));
            if(interactive&&temporalPacket&&
               temporalPacket->instances.size()==draw.instance_count){
                const auto& meta=temporalPacket->instances[i];
                add(&meta.instance_uid_hash,sizeof(meta.instance_uid_hash));
                add(&meta.mesh_uid_hash,sizeof(meta.mesh_uid_hash));
            }
            add(m.base_color_linear,sizeof(m.base_color_linear));
            add(&m.metallic,sizeof(float)*4u); // metallic, roughness, clearcoat, opacity
            if(finalReference)add(&m.reserved,sizeof(float)); // emission changes invalidate FINAL accumulation
            else if(rawEmission||rrEmission||reconstructedEmission)add(&m.reserved,sizeof(float)); // authored emission history key
        }
        if(regional){
            rw_rt_regional_surfaces::append(typed,*regional,draw,compiled,gas?gas->source().attribute_count():0u);
            // Spans and owner values affect radiance, not the geometry/BLAS epoch.
            const uint32_t regionalTag=0x112u;add(&regionalTag,sizeof(regionalTag));
            add(typed.data(),typed.size()*sizeof(Surface));
        }
        if(!rw_material_hit_provenance::packed_routes(draw,meshOffsets,typed,regional?&regional->base:nullptr))
            throw std::runtime_error("RW_HIT221_PACKED_OWNER_ROUTE");
        // S170: include constant material values, including Coat, in the RR SDK epoch.
        // No camera or model matrices in this key: rigid motion keeps valid history.
        if(rr1dActive){
            if(!rr_primary_material_key_)rr_primary_material_key_=kHashOffset;
            for(const auto& m:typed){
                rr_primary_material_key_=mix(rr_primary_material_key_,m.baseMetallic,sizeof(m.baseMetallic));
                rr_primary_material_key_=mix(rr_primary_material_key_,m.roughCoat,2u*sizeof(float));
                rr_primary_material_key_=rw_final_material::rr_emission_key(rr_primary_material_key_,m,mix);
            }
        }
        // GPU-only previous-model transport: the same stable-UID packet already
        // produced by RW_KERNEL_GPU runtime / validated by raster staging.
        // Never fabricate object motion when the packet is missing, reset,
        // incomplete or mismatched to the current draw.
        const bool temporalMatches=temporalPacket &&
            temporalPacket->instances.size()==draw.instance_count &&
            !(temporalPacket->flags&RW_RASTER_TEMPORAL_FLAG_RESET);
        std::vector<PreviousInstanceGpu> previousObjects(draw.instance_count);
        last_object_motion_valid_count_=0;
        last_object_motion_moving_count_=0;
        last_object_motion_metadata_=temporalMatches;
        for(uint32_t i=0;i<draw.instance_count;++i){
            const auto& current=draw.instances[i];
            auto& out=previousObjects[i];
            std::memcpy(out.previousModel,current.model_column_major,sizeof(out.previousModel));
            if(temporalMatches){
                const auto& meta=temporalPacket->instances[i];
                if(meta.history_valid &&
                   std::memcmp(meta.current_model_column_major,current.model_column_major,64)==0){
                    std::memcpy(out.previousModel,meta.previous_model_column_major,64);
                    out.historyValid=1u;
                    ++last_object_motion_valid_count_;
                    if(std::memcmp(meta.previous_model_column_major,
                        current.model_column_major,64)!=0)
                        ++last_object_motion_moving_count_;
                }
            }
        }
        // Reuse unchanged group storage across camera/motion/material frames.
        // GPU array is indexed as surface.normalStart/3 + PrimitiveIndex.
        if(rt3c2b_enabled_){
            for(uint32_t id:faceGroups)if(id==0u)
                throw std::runtime_error("RW_RT_AA0C5_GROUP_ID_ZERO");
            const uint64_t groupBytes=uint64_t(faceGroups.size())*sizeof(uint32_t);
            if(!crease_surface_groups_||crease_surface_groups_->GetDesc().Width!=groupBytes||
               !crease_surface_groups_binding_.matches(derivedStreamGeneration,groupBytes)){
                crease_surface_groups_=upload(device_.Get(),faceGroups.data(),groupBytes);
                crease_surface_groups_binding_={derivedStreamGeneration,groupBytes};
            }
        }
        // RT_MOTION_0E: append a previous-camera view matrix to the existing
        // private t6 StructuredBuffer, AFTER the actual N object records.
        // This costs one 80-byte record, not another root parameter; b2 remains
        // 24 DWORD and the DXR root signature remains <=64 DWORD.
        // Previous view belongs to the last ACCEPTED/FENCED frame, exactly
        // the same committed history that supplies previous_world_to_clip_.
        const bool interactiveMotionReady=interactive && temporalMatches &&
            motion_history_valid_;
        if(rt3c2b_enabled_){
            PreviousInstanceGpu previousCamera{};
            rw_rt_motion0e::publish_previous_camera(previousCamera,
                prev_world_to_view_.data(),interactiveMotionReady);
            previousObjects.push_back(previousCamera);
        }
        // The root SRV t6 is part of the private RT3C2 DXR signature only.
        // Progressive samples never consume its contents.
        if(rt3c2b_enabled_ && (interactive || !previous_instance_upload_ ||
           previous_instance_element_count_!=draw.instance_count)){
            previous_instance_upload_=upload(device_.Get(),previousObjects.data(),
                uint64_t(previousObjects.size())*sizeof(PreviousInstanceGpu));
            previous_instance_element_count_=draw.instance_count;
        }
        if(rt3c2b_enabled_){
            D3D12_SHADER_RESOURCE_VIEW_DESC previousDesc{};
            previousDesc.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
            previousDesc.ViewDimension=D3D12_SRV_DIMENSION_BUFFER;
            previousDesc.Format=DXGI_FORMAT_UNKNOWN;
            previousDesc.Buffer.NumElements=draw.instance_count+1u; // appended prev camera
            previousDesc.Buffer.StructureByteStride=sizeof(PreviousInstanceGpu);
            auto previousSrv=heap_->GetCPUDescriptorHandleForHeapStart();
            previousSrv.ptr+=24u*device_->GetDescriptorHandleIncrementSize(
                D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
            device_->CreateShaderResourceView(previous_instance_upload_.Get(),
                &previousDesc,previousSrv);
            // RT_AA_0D: t7 shares the existing t6 descriptor table, NOT a
            // new 64-DWORD root parameter. Scene-identity groups are uploaded
            // before this binding and remain alive for the borrowed DXR dispatch.
            if(crease_surface_groups_){
                D3D12_SHADER_RESOURCE_VIEW_DESC groupsDesc{};
                groupsDesc.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
                groupsDesc.ViewDimension=D3D12_SRV_DIMENSION_BUFFER;
                groupsDesc.Format=DXGI_FORMAT_UNKNOWN;
                groupsDesc.Buffer.NumElements=static_cast<UINT>(faceGroups.size());
                groupsDesc.Buffer.StructureByteStride=sizeof(uint32_t);
                auto groupsSrv=heap_->GetCPUDescriptorHandleForHeapStart();
                groupsSrv.ptr+=25u*device_->GetDescriptorHandleIncrementSize(
                    D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
                device_->CreateShaderResourceView(crease_surface_groups_.Get(),
                    &groupsDesc,groupsSrv);
            }
        }
        // Studio is loaded from the same session resource, not replicated;
        // changes to external environment must reset the history in the host.
        if(!history_valid_||hash!=last_hash_){
            if(!interactive)samples_=0; // interactive RNG clock must survive camera motion
            last_hash_=hash;history_valid_=true;
        }
        // One stochastic path contribution per pixel per recorded DispatchRays.
        // At convergence exposure edits in QA105..107 are COMPOSE ONLY; no new
        // rays, no NRD temporal mutation and no loss of FP32 sample history.
        quality_reused_last_frame_=false;
        if(finalReference&&samples_>=qualityTarget)throw std::runtime_error("FINAL_SAMPLE_BUDGET_EXCEEDED");
        if(!finalReference && rt3c2b_enabled_ && !rw_rt_interactive::bypasses_target_spp(requestedProfile) &&
           rw_rt6_quality::converged(samples_,qualityTarget)){
            if(!relax_composed_)throw std::runtime_error("RW_RT6_QUALITY_COMPOSE_MISSING");
            ComPtr<ID3D12GraphicsCommandList4> stable;
            checked(borrowedList->QueryInterface(IID_PPV_ARGS(stable.GetAddressOf())),
                "RW_RT6_QUALITY_COMMAND_LIST_MISSING");
            if(displayOnlyExposure && (!compose_exposure_valid_ ||
               last_compose_exposure_!=beauty.exposure))
                record_compose(stable.Get(),draw,beauty,view,diagnosticView);
            // PFC2C: capture an already-converged frame on explicit user click.
            // Existing DXR accumulators are copied after the same submit fence;
            // no progressive reset, scene mutation or fresh stochastic sample.
            pfc2_record_capture(stable.Get(),diagnosticView,interactive,true);
            transition(stable.Get(),relax_composed_.Get(),D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                D3D12_RESOURCE_STATE_COPY_SOURCE);
            transition(stable.Get(),rasterColor,D3D12_RESOURCE_STATE_RENDER_TARGET,
                D3D12_RESOURCE_STATE_COPY_DEST);
            stable->CopyResource(rasterColor,relax_composed_.Get());
            s20f1_pass_mask_|=rw_s20f1::kPresentCopy;
            transition(stable.Get(),rasterColor,D3D12_RESOURCE_STATE_COPY_DEST,
                D3D12_RESOURCE_STATE_RENDER_TARGET);
            transition(stable.Get(),relax_composed_.Get(),D3D12_RESOURCE_STATE_COPY_SOURCE,
                D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
            quality_reused_last_frame_=true;
            return;
        }
        const uint32_t stochasticFrame=rw_rt_interactive::sample_index(
            requestedProfile,samples_,interactive_frame_index_);
        if(interactive)view.constants[3]=float(stochasticFrame);
        else view.constants[3]=float(samples_);
        last_recorded_stochastic_index_=stochasticFrame;
        pending_stochastic_index_=stochasticFrame;
        // Exact packed rows, not a digest, authorize t1 reuse. Root t2 and the
        // corner/group SRVs reuse only a session-owned immutable stream proof.
        const uint64_t surfaceBytes=uint64_t(typed.size())*sizeof(Surface);
        if(!surfaces_||surfaces_->GetDesc().Width!=surfaceBytes||!rw_material_hit_provenance::same_records(material_payload_exact_,typed)){
            auto exactRows=typed; // allocate before replacing the current immutable binding
            auto nextSurface=upload(device_.Get(),typed.data(),surfaceBytes);
            surfaces_=std::move(nextSurface);material_payload_exact_=std::move(exactRows);
        }
        const uint64_t normalBytes=hitCornerCount*sizeof(Normal);
        if(!normals_||normals_->GetDesc().Width!=normalBytes||!normal_payload_binding_.matches(derivedStreamGeneration,normalBytes)){
        std::vector<Normal> normals(xyzNormals.size()/3u);
        for(size_t i=0;i<normals.size();++i){
            normals[i].xyz[0]=xyzNormals[i*3];
            normals[i].xyz[1]=xyzNormals[i*3+1];
            normals[i].xyz[2]=xyzNormals[i*3+2];
        }
        // C1 controlled experiment: local geometric FACE normal stored in the
        // previously unused w components of three consecutive corner normals.
        // Zero new SRVs/resources/ABI fields. A triangle contributes one XYZ
        // to w of corner0/1/2 respectively. Shading xyz is unchanged.
        for(uint32_t mi=0;mi<draw.mesh_count;++mi){
            const auto& mesh=draw.meshes[mi];
            const size_t start=meshOffsets[mi];
            if(mesh.index_count%3u || start+mesh.index_count>normals.size() ||
               !mesh.positions_xyz || !mesh.indices)
                throw std::runtime_error("RW_RT_C1_GEOMETRIC_NORMAL_INPUT_INVALID");
            for(uint32_t j=0;j<mesh.index_count;j+=3u){
                const uint32_t ia=mesh.indices[j],ib=mesh.indices[j+1],ic=mesh.indices[j+2];
                if(ia>=mesh.vertex_count||ib>=mesh.vertex_count||ic>=mesh.vertex_count)
                    throw std::runtime_error("RW_RT_C1_GEOMETRIC_NORMAL_INDEX_INVALID");
                const float* a=&mesh.positions_xyz[size_t(ia)*3u];
                const float* b=&mesh.positions_xyz[size_t(ib)*3u];
                const float* c=&mesh.positions_xyz[size_t(ic)*3u];
                const float ax=b[0]-a[0],ay=b[1]-a[1],az=b[2]-a[2];
                const float bx=c[0]-a[0],by=c[1]-a[1],bz=c[2]-a[2];
                float nx=ay*bz-az*by,ny=az*bx-ax*bz,nz=ax*by-ay*bx;
                const float norm=std::sqrt(nx*nx+ny*ny+nz*nz);
                if(!std::isfinite(norm)||norm<=1.e-12f){
                    // Degenerate triangles cannot be hit by a primary ray. Preserve
                    // the existing renderer's tolerance instead of failing FINAL.
                    const auto& fallback=normals[start+j].xyz;
                    nx=fallback[0];ny=fallback[1];nz=fallback[2];
                }else{nx/=norm;ny/=norm;nz/=norm;}
                normals[start+j].xyz[3]=nx;
                normals[start+j+1u].xyz[3]=ny;
                normals[start+j+2u].xyz[3]=nz;
            }
        }
        normals_=upload(device_.Get(),normals.data(),uint64_t(normals.size())*sizeof(Normal));
        normal_payload_binding_={derivedStreamGeneration,normalBytes};
        }
        if(rt3c2b_enabled_){
            const bool indexedContentHit=!indexedRaw||(property_index_bytes_.size()==compiled->indexed_size&&
                std::memcmp(property_index_bytes_.data(),compiled->indexed,size_t(compiled->indexed_size))==0);
            const bool tableHit=compiled&&materialBindingGeneration&&bound_material_generation_==materialBindingGeneration&&
                bound_material_coat_==allowCoat&&bound_material_indexed_==indexedRaw&&indexedContentHit&&material_map_buffer_&&property_index_buffer_;
            last_material_table_hit_=int(tableHit);
            last_material_srv_writes_=tableHit?0u:rw_rt_material_maps::image_limit+1u;
            bound_material_generation_=0; // publish only after all writes succeed
            if(!tableHit){
            std::vector<RwRasterMaterialInstanceV8> slots(materialOwnerCount,rw_material_repeat_axes::gpu_disabled());
            if(materialMaps)for(uint32_t i=0;i<draw.instance_count;++i)slots[i]=rw_material_repeat_axes::gpu_rt_record(axes?rw_material_repeat_axes::gpu_record(axes->maps[i]):rw_material_repeat_axes::gpu_record(materialMaps->maps[i]),allowCoat);
            if(compiled)for(uint32_t i=0;i<materialOwnerCount;++i)slots[i]=rw_material_repeat_axes::gpu_rt_record((*compiledGpuMaps)[i],allowCoat);
            const uint64_t slotBytes=uint64_t(slots.size())*sizeof(slots[0]);
            const uint64_t slotHash=mix(kHashOffset,slots.data(),size_t(slotBytes));
            if(!material_map_buffer_||material_map_hash_!=slotHash){
                material_map_buffer_=upload(device_.Get(),slots.data(),slotBytes);material_map_hash_=slotHash;++last_material_buffer_uploads_;
            }
            }
            const auto step=device_->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
            auto handle=heap_->GetCPUDescriptorHandleForHeapStart();handle.ptr+=size_t(rw_rt_material_maps::descriptor_start)*step;
            D3D12_SHADER_RESOURCE_VIEW_DESC materialView{};materialView.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
            materialView.ViewDimension=D3D12_SRV_DIMENSION_BUFFER;materialView.Format=DXGI_FORMAT_UNKNOWN;
            materialView.Buffer.NumElements=materialOwnerCount;materialView.Buffer.StructureByteStride=sizeof(RwRasterMaterialInstanceV8);
            if(!tableHit)device_->CreateShaderResourceView(material_map_buffer_.Get(),&materialView,handle);
            for(uint32_t i=0;!tableHit&&i<rw_rt_material_maps::image_limit;++i){
                handle.ptr+=step;D3D12_SHADER_RESOURCE_VIEW_DESC tex{};tex.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
                tex.Format=DXGI_FORMAT_R32G32B32A32_FLOAT;tex.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;
                const bool live=compiled?i<compiled->image_count:materialMaps&&i<materialMaps->image_count;
                if(live)tex.Format=(*materialImages)[i]->GetDesc().Format;
                tex.Texture2D.MipLevels=live?(*materialImages)[i]->GetDesc().MipLevels:1u;
                device_->CreateShaderResourceView(live?(*materialImages)[i].Get():nullptr,&tex,handle);
            }
            // t125 follows the bounded image SRVs. Legacy untextured scenes bind
            // one dummy record; authored constant materials bind full V3.
            const bool dummyChart=!(materialMaps||compiled||authoredFrames||gas);
            const bool cornerChanged=!material_corner_buffer_||material_corner_buffer_->GetDesc().Width!=chartBytes||
               material_corner_dummy_!=dummyChart||(!dummyChart&&!material_corner_binding_.matches(derivedStreamGeneration,chartBytes));
            if(cornerChanged){
                material_corner_buffer_=upload(device_.Get(),chartData,chartBytes);
                material_corner_binding_={derivedStreamGeneration,chartBytes};material_corner_dummy_=dummyChart;
                ++last_material_buffer_uploads_;
            }
            handle.ptr=heap_->GetCPUDescriptorHandleForHeapStart().ptr+size_t(rw_rt_material_maps::descriptor_start+rw_rt_material_maps::image_limit+1u)*step;
            materialView.Buffer.NumElements=static_cast<UINT>(chartCount);
            materialView.Buffer.StructureByteStride=sizeof(rw_authored_ray_corner::CornerV3);
            if(!tableHit||cornerChanged)device_->CreateShaderResourceView(material_corner_buffer_.Get(),&materialView,handle);
            if(!tableHit||cornerChanged)++last_material_srv_writes_;
            if(!tableHit){handle.ptr=heap_->GetCPUDescriptorHandleForHeapStart().ptr+size_t(rw_rt_material_maps::dynamic_srv)*step;
                const auto* execution=compiled?compiled->execution:nullptr;
                if(execution&&!dynamicBuffer)throw std::runtime_error("RW_DYNAMIC_EXPECTED_BANK_MISSING");
                if(!execution&&!empty_dynamic_buffer_){const uint32_t zero[4]={};empty_dynamic_buffer_=upload(device_.Get(),zero,sizeof(zero));}
                rw_material_execution::bind(device_.Get(),handle,execution?dynamicBuffer:empty_dynamic_buffer_.Get(),execution,[&](uint32_t index){return (*materialImages)[index].Get();});
                last_material_srv_writes_+=rw_material_execution::descriptor_count;
                // Raw SRV t135: exact immutable indexed bytes or explicit absent header.
                // All reads are bounded by native packet admission. No authoring JSON.
                const uint8_t emptyIndex[32]={};
                const auto* indexData=indexedRaw?compiled->indexed:emptyIndex;
                const size_t indexSize=indexedRaw?size_t(compiled->indexed_size):sizeof(emptyIndex);
                if(!property_index_buffer_||property_index_bytes_.size()!=indexSize||std::memcmp(property_index_bytes_.data(),indexData,indexSize)){
                    property_index_buffer_=upload(device_.Get(),indexData,uint64_t(indexSize));property_index_bytes_.assign(indexData,indexData+indexSize);++last_material_buffer_uploads_;
                }
                D3D12_SHADER_RESOURCE_VIEW_DESC iv{};iv.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;iv.ViewDimension=D3D12_SRV_DIMENSION_BUFFER;iv.Format=DXGI_FORMAT_R32_TYPELESS;iv.Buffer.NumElements=static_cast<UINT>(indexSize/4u);iv.Buffer.Flags=D3D12_BUFFER_SRV_FLAG_RAW;
                handle.ptr=heap_->GetCPUDescriptorHandleForHeapStart().ptr+size_t(rw_rt_material_maps::property_index_srv)*step;
                device_->CreateShaderResourceView(property_index_buffer_.Get(),&iv,handle);++last_material_srv_writes_;}

            bound_material_generation_=compiled?materialBindingGeneration:0;
            bound_material_coat_=allowCoat;bound_material_indexed_=indexedRaw;
            if(gas){
                // The ordinary UAV/corner/map-record descriptors were written
                // above. Replace only the three admitted context ranges from
                // CPU-only staging; never copy FROM shader-visible memory.
                const auto t=rw_gas_execution::layout::dxr();
                if(heap_->GetDesc().NumDescriptors!=t.count)throw std::runtime_error("RW_GAS_DXR_HEAP_LAYOUT");
                for(const auto range:{t.vm_index,t.fixed,t.gas}){
                    auto dst=heap_->GetCPUDescriptorHandleForHeapStart();dst.ptr+=size_t(range.first)*step;
                    auto src=gasStaging->GetCPUDescriptorHandleForHeapStart();src.ptr+=size_t(range.first)*step;
                    device_->CopyDescriptorsSimple(range.count,dst,src,D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
                }
                bound_material_generation_=0; // ordinary restore must rewrite its table
            }
        }
        ComPtr<ID3D12GraphicsCommandList4> list;
        checked(borrowedList->QueryInterface(IID_PPV_ARGS(list.GetAddressOf())),
            "RC83_RT1B_SHARED_COMMAND_LIST4_REQUIRED");
        const float lighting[8]={float(beauty.lighting_mode),beauty.exposure,beauty.environment,
            beauty.ambient,beauty.key,beauty.fill,beauty.rim,
            rt2b_guided_?environmentRotation:0.0f};
        ID3D12DescriptorHeap* heaps[]={heap_.Get()};list->SetDescriptorHeaps(1,heaps);
        list->SetComputeRootSignature(gas?gas_root_.Get():root_.Get());
        list->SetComputeRootShaderResourceView(0,borrowedTlas->GetGPUVirtualAddress());
        list->SetComputeRootDescriptorTable(1,heap_->GetGPUDescriptorHandleForHeapStart());
        list->SetComputeRoot32BitConstants(2,16,view.constants.data(),0);
        if(!surfaces_||!normals_||surfaces_->GetDesc().Width!=surfaceBytes||normals_->GetDesc().Width!=normalBytes||
           (rt3c2b_enabled_&&(!material_corner_buffer_||material_corner_buffer_->GetDesc().Width!=chartBytes||
             !crease_surface_groups_||crease_surface_groups_->GetDesc().Width!=uint64_t(faceGroups.size())*sizeof(uint32_t))))
            throw std::runtime_error("RW_HIT221_BOUND_RESOURCE_EXTENT");
        list->SetComputeRootShaderResourceView(3,surfaces_->GetGPUVirtualAddress());
        list->SetComputeRootShaderResourceView(4,normals_->GetGPUVirtualAddress());
        list->SetComputeRootShaderResourceView(5,studioRwib->GetGPUVirtualAddress());

        list->SetComputeRoot32BitConstants(6,8,lighting,0);
        if(rt3c2_frontend_){
            rw_lighting_gpu::List lightList=rw_lighting_gpu::make_list({});
            // Scene geometry bounds are also needed for an opt-in, camera-independent
            // secondary-ray bias A/B. Baseline HDRI does NOT walk these meshes.
            rw_rt6::Bounds world;
            if(beauty.lighting_mode!=0u || rw_rt6_scale_sample::scene_bias(diagnosticView) || diagnosticView==132u ||
               diagnosticView==0u || (diagnosticView>=153u && diagnosticView<=156u) || rw_rt_modes::reblur(diagnosticView) || rw_rt_modes::dlaa(diagnosticView) || rw_rt_int2::candidate(diagnosticView) ||
               (diagnosticView>=105u && diagnosticView<=108u) ||
               diagnosticView==125u){
                // Derive world extents from real mesh geometry, not camera hit distance.
                // not GPU triangle ordinals, authored Resource IDs or UI state.
                // One local vertex AABB per Mesh, then eight transformed corners
                // per Instance; preserves translated/scaled model size.
                const bool boundsHit=derivedStreamGeneration&&cached_bounds_generation_==derivedStreamGeneration&&cached_local_bounds_.size()==draw.mesh_count;
                std::vector<rw_rt6::Bounds> transientBounds;
                if(!boundsHit){
                cached_bounds_generation_=0;
                transientBounds.resize(draw.mesh_count);
                for(uint32_t meshIndex=0;meshIndex<draw.mesh_count;++meshIndex){
                    const auto& mesh=draw.meshes[meshIndex];
                    if(!mesh.positions_xyz||!mesh.vertex_count)
                        throw std::runtime_error("RW_RT6_STUDIO_MESH_EMPTY");
                    for(uint32_t j=0;j<mesh.vertex_count;++j){
                        const float* xyz=&mesh.positions_xyz[3u*j];
                        transientBounds[meshIndex].include({xyz[0],xyz[1],xyz[2]});
                    }
                }
                if(derivedStreamGeneration){cached_local_bounds_=std::move(transientBounds);cached_bounds_generation_=derivedStreamGeneration;}
                else cached_local_bounds_.clear();
                }
                const auto& local=(boundsHit||derivedStreamGeneration)?cached_local_bounds_:transientBounds;
                for(uint32_t i=0;i<draw.instance_count;++i){
                    const auto& instance=draw.instances[i];
                    if(instance.mesh_index>=local.size())
                        throw std::runtime_error("RW_RT6_STUDIO_INSTANCE_MESH_INVALID");
                    const auto& b=local[instance.mesh_index];
                    for(unsigned corner=0;corner<8u;++corner){
                        rw_rt6::V3 pos{
                            (corner&1u)?b.hi.x:b.lo.x,
                            (corner&2u)?b.hi.y:b.lo.y,
                            (corner&4u)?b.hi.z:b.lo.z};
                        world.include(rw_rt6::transform_point(instance.model_column_major,pos));
                    }
                }
                if(!world.valid)throw std::runtime_error("RW_RT6_STUDIO_BOUNDS_EMPTY");
            }
            if(beauty.lighting_mode!=0u){
                const rw_rt6::Frame frame{
                    world.center(),
                    {view.constants[0],view.constants[1],view.constants[2]},
                    {view.constants[8],view.constants[9],view.constants[10]},
                    {view.constants[12],view.constants[13],view.constants[14]},
                    {view.constants[4],view.constants[5],view.constants[6]},world.radius()};
                const auto effectiveFrame=studioWorldLocked?
                    rw_rt6::world_locked_frame(frame,rt6V3->studio_rig_azimuth_deg):frame;
                auto rig=rw_rt6::make_rig(effectiveFrame,rt6SoftboxSizes);
                if(rt6V4){
                    for(unsigned i=0;i<3;++i){
                        // The two rectangle axes are independent, preserving the V3 base size.
                        rig.cbv[i*4u+3u]*=rt6V4->lights[i].width_scale;
                        rig.cbv[(3u+i)*4u+3u]*=rt6V4->lights[i].height_scale;
                    }
                }
                if(rt6V5){
                    std::array<rw_rt6::LightPose,3> poses{};
                    for(unsigned i=0;i<3;++i){
                        std::copy_n(rt6V5->poses[i].offset_r,3,poses[i].offsetR.begin());
                        std::copy_n(rt6V5->poses[i].rotation_deg_xyz,3,poses[i].rotationDegXYZ.begin());
                    }
                    rw_rt6::apply_light_poses(rig,effectiveFrame,poses);
                }
                lightList=rw_rt6::studio_to_gpu_list(rig,{beauty.key,beauty.fill,beauty.rim},
                    rt6V4?rt6V4->lights:nullptr);
                if(rt6V6&&rt6V6->user_light_count){
                    rw_rt6::append_user_studio_lights(lightList.lights,effectiveFrame,
                        rt6V6->user_lights,rt6V6->user_light_count);
                    lightList=rw_lighting_gpu::make_list(std::move(lightList.lights));
                }
            }
            // A zero-light frame still binds one sentinel SRV element.
            // Metadata b3 is already a 256-byte CBV. Slot 1 was reserved in
            // LIGHT-1A and now carries the real indirect depth cap to HLSL.
            lightList.metadata[1]=maxIndirectDepth;
            if(finalReference)lightList.metadata[1]|=0x80000000u; // private FINAL transport policy
            if(finalReference&&finalAdaptive)lightList.metadata[1]|=0x40000000u; // private adaptive policy
            // 0F-4A: packed previous accepted RNG frame, not the CURRENT sample.
            // The high bit marks TEST while bit 30 marks a usable previous epoch;
            // this is internal b3 padding, NOT a public material/light ABI.
            // Avoid a false previous seed on first frame / history invalidation.
            lightList.metadata[3]=neutralConfidenceLane ?
                (0x80000000u | ((previous_stochastic_valid_ && motion_history_valid_ && rt6_previous_nee_ready_)
                    ? (0x40000000u | (previous_stochastic_index_ & 0x3fffffffu)) : 0u)) : 0u;
            if(msCandidate)lightList.metadata[3]=0x20000000u; // WB35, disjoint from previous RNG TEST
            if(rw_rt6_scale_sample::scene_bias(diagnosticView) || diagnosticView==132u ||
               diagnosticView==0u || (diagnosticView>=153u && diagnosticView<=156u) || rw_rt_modes::reblur(diagnosticView) || rw_rt_modes::dlaa(diagnosticView) || rw_rt_int2::candidate(diagnosticView) ||
               (diagnosticView>=105u && diagnosticView<=108u) ||
               diagnosticView==125u){
                // b3 uint3 reserved metadata: z carries raw IEEE754 scene radius bits.
                // Validated world bounds above; robust origin requires scene scale for
                // all active reconstruction modes, including NVIDIA RELAX/000.
                const float radius=world.radius();
                static_assert(sizeof(radius)==sizeof(lightList.metadata[2]),
                    "RW_RT6_SCALE_PROBE_FLOAT_U32");
                std::memcpy(&lightList.metadata[2],&radius,sizeof(radius));
            }
            const auto packed=lightList.gpu_bytes();
            rt6_lights_=upload(device_.Get(),packed.data(),
                uint64_t(packed.size())*sizeof(rw_lighting_gpu::RectLight));
            rt6_light_metadata_=upload(device_.Get(),lightList.metadata.data(),
                sizeof(lightList.metadata));
            list->SetComputeRootConstantBufferView(9,rt6_light_metadata_->GetGPUVirtualAddress());
            list->SetComputeRootShaderResourceView(10,rt6_lights_->GetGPUVirtualAddress());
        }
        if(rt2b_guided_)list->SetComputeRootShaderResourceView(7,env_alias_->GetGPUVirtualAddress());
        // S20F48: keep this gate in record() scope: the RT3B jitter branch
        // and post-RELAX temporal AA (after NRD) must use the SAME decision.
        // Previously declared inside if(rt3b_aov_enabled_), it was invisible
        // at record_rt_taa(), causing MSVC C2065 in S20F47.
        // Compare only GPU-fenced, unjittered camera/geometry state.
        const bool rtAaStaticCoverageEligible=interactive && rw_rt_aa0e3::temporal_lane(diagnosticView) &&
            rt3b_aov_enabled_ && motion_history_valid_ && geometryHash==geometry_hash_ &&
            last_object_motion_moving_count_==0u &&
            std::memcmp(previous_world_to_clip_.data(),
                draw.view_projection_column_major,sizeof(float)*16u)==0;
        if(rt3b_aov_enabled_){
            // S20D: deterministic source-pixel jitter, only in QA 105..107;
            // QA153 receives jitter only for fenced static coverage.
            // MAIN remains centered and moving TEST frames use spatial AA.
            if(rr1dActive)current_jitter_=rw_rt_subpixel::sample(stochasticFrame,true);
            else if(rtDlaaTest)current_jitter_=*rtDlaaJitter;
            else if(interactive)current_jitter_=rw_rt_subpixel::sample(stochasticFrame,
                rw_rt_interactive::subpixel_jitter_enabled(requestedProfile) ||
                rw_rt_aa0e3::static_coverage_jitter(diagnosticView,rtAaStaticCoverageEligible)); // MAIN accepted QA153
            else current_jitter_=rw_rt_subpixel::sample(samples_,rw_rt_subpixel::enabled(diagnosticView));
            // DO NOT manufacture motion vectors after geometry changes. Camera
            // motion is reprojected only when prior object transforms match.
            const bool valid=interactive?interactiveMotionReady:
                (motion_history_valid_ && geometryHash==geometry_hash_);
            std::array<float,24> control{};
            const float* previous=valid?previous_world_to_clip_.data():draw.view_projection_column_major;
            std::memcpy(control.data(),previous,sizeof(float)*16u);
            control[16]=float(w_);control[17]=float(h_);
            control[18]=(valid && (!depthHistoryLane || test_depth_ready_))?1.0f:0.0f;
            control[20]=current_jitter_[0];control[21]=current_jitter_[1];
            control[22]=previous_jitter_[0];control[23]=previous_jitter_[1];
            wchar_t qa[8]{};
            const DWORD n=GetEnvironmentVariableW(rt3c2_frontend_?
                L"RW_GPU_RT3C2_QA_VIEW":L"RW_GPU_RT3B_QA_VIEW",qa,8);
            if(n){
                if(n!=1u||qa[0]<L'0'||qa[0]>(rt3c2_frontend_?L'9':L'5'))
                    throw std::runtime_error("RC83_RT3B_QA_VIEW_INVALID");
                control[19]=float(qa[0]-L'0');
            }else if(rt3c2_frontend_){
                // QA=8 is comparable RAW (material-modulated) specular.
                // QA 9 suppresses specular hitT while preserving radiance, depth and NRD.
                // QA=13 is S11 progressive demodulated AOV accumulation.
                control[19]=(rw_rt6_scale_sample::valid(diagnosticView))?float(rw_rt6_scale_sample::qa(diagnosticView)):
                    ((diagnosticView>=25u && diagnosticView<=27u)?13.f:
                    (diagnosticView>=32u && diagnosticView<=35u)?float(diagnosticView-14u):
                    (diagnosticView>=36u && diagnosticView<=40u)?float(diagnosticView-14u):
                    (diagnosticView>=41u && diagnosticView<=45u)?float(diagnosticView-14u):
                    (diagnosticView>=46u && diagnosticView<=51u)?float(diagnosticView-14u):
                    (diagnosticView==52u)?38.f:(diagnosticView==53u)?39.f:
                    (diagnosticView==57u)?40.f:(diagnosticView==58u)?41.f:
                    (diagnosticView==69u)?42.f:(diagnosticView==70u)?43.f:(diagnosticView==71u)?44.f:
                    (diagnosticView==72u)?45.f:(diagnosticView==73u)?46.f:(diagnosticView==74u)?47.f:
                    (diagnosticView>=75u && diagnosticView<=79u)?float(diagnosticView-27u):
                    (diagnosticView>=97u && diagnosticView<=104u)?53.f:
                    (diagnosticView==133u)?54.f:
                    (diagnosticView>=134u && diagnosticView<=138u)?57.f:(diagnosticView==139u)?82.f:
                    (diagnosticView>=140u && diagnosticView<=143u)?57.f:
                    (diagnosticView==144u)?83.f:
                    // S20E_19B: QA000 uses the already RTX-accepted QA152 metric raygen.
                    (rw_rt_modes::interactive(diagnosticView))?84.f:
                    (diagnosticView==161u)?84.375f:
                    (diagnosticView==163u)?84.5f: // PFC-3: Studio/Other current-sample split
                    (diagnosticView==162u)?84.f: // PFC-2 exact QA0 DXR raygen, diagnostic output only
                    (diagnosticView==105u || diagnosticView==106u || diagnosticView==157u || diagnosticView==158u || diagnosticView==159u || diagnosticView==160u)?84.25f: // 0P2/0P3: identical VNDF+Studio rays
                    (diagnosticView==0u || diagnosticView==148u || diagnosticView==152u)?84.f:(diagnosticView==151u)?85.f:
                    (diagnosticView==145u || diagnosticView==146u || diagnosticView==147u || diagnosticView==149u || diagnosticView==150u)?57.f:(diagnosticView==106u)?55.f:(diagnosticView==107u)?56.f:
                    (diagnosticView>=108u && diagnosticView<=124u)?float(diagnosticView-51u):
                    (diagnosticView==125u)?56.f:
                    (diagnosticView>=126u && diagnosticView<=132u)?float(diagnosticView-51u):
                    (diagnosticView==24u?12.f:(diagnosticView==6u?9.f:(diagnosticView==22u?10.f:
                    (diagnosticView==23u?11.f:(diagnosticView==2u?8.f:
                    (diagnosticView==4u?3.f:(diagnosticView==5u?7.f:0.f))))))));
            }
            // S20F60: preserve QA84.25 (VNDF) and QA84.375 (Studio AOV)
            // in Progressive. Previous uint32_t cast silently stripped the lane.
            control[19]=rw_rt_interactive::raygen_qa_selector(requestedProfile,control[19]);
            if(finalReference&&control[19]!=84.f)throw std::runtime_error("FINAL_QA_OVERRIDE_UNSUPPORTED");
            if(rawCoat&&control[19]!=56.f)throw std::runtime_error("RAW_COAT_QA_OVERRIDE_UNSUPPORTED");
            if(optical_scene_)control[19]=56.125f; // same optical event loop for RAW107 and admitted FINAL
            if(relaxCoat&&control[19]!=(interactive?86.f:84.25f))throw std::runtime_error("RELAX_COAT_QA_OVERRIDE_UNSUPPORTED");
            if(reblurCoat&&control[19]!=(interactive?86.f:84.25f))throw std::runtime_error("REBLUR_COAT_QA_OVERRIDE_UNSUPPORTED");
            if(rrCoat&&control[19]!=86.f)throw std::runtime_error("RR_COAT_QA_OVERRIDE_UNSUPPORTED");
            if(spatialCoat&&control[19]!=84.25f)throw std::runtime_error("SPATIAL_COAT_QA_OVERRIDE_UNSUPPORTED");
            // QA86.5 turns on physically shaded 2x2 primary samples at hard
            // coverage boundaries only; integer QA stays 86 everywhere.
            wchar_t aaOffFlag[2]{};
            const bool aaOff=GetEnvironmentVariableW(L"RW_GPU_RT_AA_COMPARE_OFF",aaOffFlag,2)==1u &&
                aaOffFlag[0]==L'1';
            if(interactive){
                // S20F_33 private QA fractional lane: 0.0 = main/AA OFF,
                // 0.5 = accepted main/ADAPTIVE (control[19]+=0.5f), 0.125 = motion test/OFF,
                // 0.75 = motion test/ADAPTIVE. All cast to integer QA=86.
                const bool testMotion=true; // S20F41: accepted 4B2 ID+depth+confidence in MAIN and TEST
                const bool requestedAa=rw_rt_modes::legacy(diagnosticView);
                const bool physicalTest=rw_rt_int2::candidate(diagnosticView);
                // AA-2: this existing RT_AA_0D DXR path shades
                // real 2x2 HDR subpixel rays. It does NOT use the optional
                // post-RELAX coverage compute PSO (source of legacy halos).
                // Fail closed on unavailable scene/group resources or the old
                // compare-off environment so PRIMARY cannot silently mean OFF.
                if(physicalTest && (aaOff || !rt3c2b_enabled_ || !crease_surface_groups_))
                    throw std::runtime_error("RW_INT2_ADAPTIVE_PRIMARY_UNAVAILABLE");
                const bool aaActive=physicalTest ||
                    (requestedAa && rt_coverage_pso_ && !aaOff);
                // S20F42: both lanes use accepted 4B2 and paired 0A-1 specular.
                // TEST alone changes CAMERA_FOLLOW Studio temporal epoch policy;
                // fractional lanes remain distinct to prevent history sharing.
                // MAIN OFF/ON = .125/.75; TEST OFF/ON = .1875/.875.
                // RR owns its temporal disocclusion. Private 86.15625 retains
                // the same 1-SPP paired specular estimator, without the NRD
                // previous-depth/identity motion rejection or confidence UAVs.
                if(rr1dActive)control[19]+=0.15625f;
                else control[19]+=physicalTest?rw_rt_int2::raygen_fraction(diagnosticView):
                    (testMotion?
                        ((diagnosticView==153u || diagnosticView==155u || diagnosticView==156u ||
                         diagnosticView==165u || diagnosticView==166u)?
                            (aaActive?0.875f:0.1875f):
                            (aaActive?0.75f:0.125f)):
                        (aaActive?0.5f:0.0f));
            }
            list->SetComputeRoot32BitConstants(8,rt3c2b_enabled_?24u:20u,control.data(),0);
        }
        if(neutralConfidenceLane){
            // Clean all three R32_UINT UAVs before DXR. Misses do not execute
            // closest-hit; leaving stale seeds would forge a matching sample.
            ID3D12DescriptorHeap* dxrHeaps[]={heap_.Get()};
            list->SetDescriptorHeaps(1,dxrHeaps);
            const UINT stride=device_->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
            const uint32_t zero[4]={0u,0u,0u,0u};
            const uint32_t missing[4]={0xffffffffu,0xffffffffu,0xffffffffu,0xffffffffu};
            ID3D12Resource* resources[]={rt6_current_nee_seed_.Get(),
                rt6_previous_space_gradient_[0].Get(),rt6_previous_space_gradient_[1].Get()};
            for(UINT i=0;i<3u;++i){
                auto gpu=heap_->GetGPUDescriptorHandleForHeapStart();gpu.ptr+=stride*(21u+i);
                auto cpu=rt6_gradient_clear_cpu_heap_->GetCPUDescriptorHandleForHeapStart();
                cpu.ptr+=stride*i;
                list->ClearUnorderedAccessViewUint(gpu,cpu,resources[i],i==0u?missing:zero,0u,nullptr);
                D3D12_RESOURCE_BARRIER b{};b.Type=D3D12_RESOURCE_BARRIER_TYPE_UAV;
                b.UAV.pResource=resources[i];list->ResourceBarrier(1,&b);
            }
            // D3D12 clear can overwrite the active root/descriptor bindings.
            list->SetComputeRootDescriptorTable(1,heap_->GetGPUDescriptorHandleForHeapStart());
        }
        // WB31: short/long share sample identity, but keep independent compilation.
        if(finalLongPath){if(gas)ensure_gas_final_long_state();else ensure_final_long_path_pso();}
        if(finalShortPath)ensure_final_short_path_pso();
        if(mixedOrdinaryFinal&&samples_==0u){std::fprintf(stderr,"[FINAL MIXED ORDINARY] depth=%u route=%s\n",maxIndirectDepth,finalLongPath?"long":"short");std::fflush(stderr);}
        if(opticalFinal&&samples_==0u){std::fprintf(stderr,"[FINAL SSS DISPATCH] depth=%u pipeline=existing-optical-event-loop\n",maxIndirectDepth);std::fflush(stderr);}
        if(finalReference&&!gas&&samples_==0u){
            std::fprintf(stderr,"[FINAL SAMPLE IDENTITY] mode=%s depth=%u\n",opticalFinal?"optical-world-bits":legacyFinal?"legacy-world-bits":"pixel-sample-depth-v1",maxIndirectDepth);std::fflush(stderr);
        }
        if(compareLong&&samples_==0u){std::fputs("[FINAL LONG COMPARE DISPATCH] depth=5\n",stderr);std::fflush(stderr);}
        if(finalReference&&!gas&&samples_==0u){
            const char* surfaceMode=rw_rt6_quality::surface_mode_name(msMode);
            std::fprintf(stderr,"[FINAL SURFACE POLICY] mode=%s adaptive=%u depth=%u scene=%llu\n",surfaceMode,unsigned(finalAdaptive),maxIndirectDepth,static_cast<unsigned long long>(draw.scene_revision));std::fflush(stderr);
            rw_gpu_runtime_log::write("raster","[INFO] RW_FINAL_SURFACE_POLICY; mode=%s adaptive=%u depth=%u scene=%llu\n",surfaceMode,unsigned(finalAdaptive),maxIndirectDepth,static_cast<unsigned long long>(draw.scene_revision));
        }
        if(msCandidate&&samples_==0u){std::fprintf(stderr,"[FINAL GGX MS DISPATCH] depth=%u pipeline=%s\n",maxIndirectDepth,finalLongPath?"long":"short");std::fflush(stderr);}
        list->SetPipelineState1(gas?(finalLongPath?gas_long_state_.Get():gas_state_.Get()):(finalLongPath?final_long_state_.Get():finalShortPath?final_short_state_.Get():state_.Get()));
        const auto a=(gas?(finalLongPath?gas_long_sbt_.Get():gas_sbt_.Get()):(finalLongPath?final_long_sbt_.Get():finalShortPath?final_short_sbt_.Get():sbt_.Get()))->GetGPUVirtualAddress();
        D3D12_DISPATCH_RAYS_DESC rays{};
        rays.RayGenerationShaderRecord={a,kStride};
        rays.MissShaderTable={a+kStride,kStride,kStride};
        rays.HitGroupTable={a+2*kStride,kStride,kStride};
        rays.Width=w_;rays.Height=h_;rays.Depth=1;
        if(gas){
            wchar_t qa[2]{};
            if(GetEnvironmentVariableW(L"RW_GPU_GAS_QA_DIAGNOSTICS",qa,2u)==1u&&qa[0]==L'1'){
                std::fprintf(stderr,"[GAS DXR RECORD] extent=%ux%u depth=%u final=%u sbt=%llu descriptors=%u\n",w_,h_,maxIndirectDepth,unsigned(finalReference),static_cast<unsigned long long>(a),heap_->GetDesc().NumDescriptors);
                std::fflush(stderr);
            }
        }
        list->DispatchRays(&rays);
        s20f1_pass_mask_|=rw_s20f1::kRayGen;
        D3D12_RESOURCE_BARRIER barrier{};barrier.Type=D3D12_RESOURCE_BARRIER_TYPE_UAV;
        barrier.UAV.pResource=output_.Get();list->ResourceBarrier(1,&barrier);
        barrier.UAV.pResource=hdr_.Get();list->ResourceBarrier(1,&barrier);
        if(rt3b_aov_enabled_){
            for(UINT i=0;i<(rt3c2b_enabled_?8u:5u);++i){
                barrier.UAV.pResource=rt3b_aov_[i].Get();list->ResourceBarrier(1,&barrier);
            }
            if(rt3c2b_enabled_){
                for(const auto& mean:rt6_radiance_mean_){
                    barrier.UAV.pResource=mean.Get();list->ResourceBarrier(1,&barrier);
                }
                for(const auto& canonical:rt6_canonical_){
                    barrier.UAV.pResource=canonical.Get();list->ResourceBarrier(1,&barrier);
                }
                for(const auto& sample:rt6_samples_){
                    barrier.UAV.pResource=sample.Get();list->ResourceBarrier(1,&barrier);
                }
                if(primary_emission_mean_){barrier.UAV.pResource=primary_emission_mean_.Get();list->ResourceBarrier(1,&barrier);}
                barrier.UAV.pResource=rt6_coverage_.Get();list->ResourceBarrier(1,&barrier);
                barrier.UAV.pResource=rt6_identity_anchor_.Get();list->ResourceBarrier(1,&barrier);
                if(diagnosticView==161u || diagnosticView==163u)for(const auto& mean:rt6_studio_signal_mean_){
                    barrier.UAV.pResource=mean.Get();list->ResourceBarrier(1,&barrier);
                }
                if(neutralConfidenceLane){
                    barrier.UAV.pResource=rt6_current_nee_seed_.Get();list->ResourceBarrier(1,&barrier);
                }
            }
        }
        // RR-1B opt-in diagnostic GPU guide pack: execute on the SAME list,
        // directly after primary RT AOVs and BEFORE NRD can change any signals.
        // Production RELAX/REBLUR/DLAA do not load or dispatch this pass.
        if(rr1dActive && interactive && rr1b_guides_.configured()){
            D3D12_RESOURCE_BARRIER materialBarrier{};materialBarrier.Type=D3D12_RESOURCE_BARRIER_TYPE_UAV;
            materialBarrier.UAV.pResource=rr_primary_material_.Get();list->ResourceBarrier(1,&materialBarrier);
            materialBarrier.UAV.pResource=rr_primary_coat_.Get();list->ResourceBarrier(1,&materialBarrier);
            std::array<ID3D12Resource*,rw_rr_guide_binding::kInputTextures> rrInputs{{
                rt6_canonical_[0].Get(),rt6_canonical_[1].Get(),
                rt6_canonical_[2].Get(),rt6_canonical_[3].Get(),
                rt3b_aov_[4].Get(),hdr_.Get(),rr_primary_material_.Get(),rr_primary_coat_.Get()}};
            float prevEye[3]{};
            float prevViewInverse[16]{};
            bool rrMotionHistory=interactiveMotionReady;
            if(rrMotionHistory &&
                rw_raster_math::inverse_column(prev_world_to_view_.data(),prevViewInverse)){
                prevEye[0]=prevViewInverse[12];
                prevEye[1]=prevViewInverse[13];
                prevEye[2]=prevViewInverse[14];
            }else rrMotionHistory=false;
            rr1b_guides_.record(device_.Get(),list.Get(),rrInputs,surfaces_.Get(),
                static_cast<uint32_t>(typed.size()),w_,h_,view.constants.data(),
                rrMotionHistory?previous_world_to_clip_.data():draw.view_projection_column_major,
                prevEye,current_jitter_[0],current_jitter_[1],rrMotionHistory,rrNearMm,rrFarMm);
            rr1d_frame_recorded_=rr1dActive;
            // The RR compute pass installed its private heap. Restore the
            // production DXR heap before NRD/identity-history consumers.
            ID3D12DescriptorHeap* primaryHeap[]={heap_.Get()};
            list->SetDescriptorHeaps(1,primaryHeap);
            list->SetComputeRootSignature(root_.Get());
            list->SetComputeRootDescriptorTable(1,heap_->GetGPUDescriptorHandleForHeapStart());
        }
        if(neutralConfidenceLane){
            // This pass must run while identity/depth/geometry still refer to
            // PREVIOUS fenced frame, before their CopyResource publication.
            if(rt6_previous_nee_ready_)record_rt6_previous_space_confidence(list.Get());
            // TEST 0F-4B1: previous-space sample atlas is immutable for each
            // ray dispatch. Copy current captures only after all rays completed.
            for(UINT i=0;i<2u;++i){
                transition(list.Get(),rt6_radiance_mean_[i].Get(),
                    D3D12_RESOURCE_STATE_UNORDERED_ACCESS,D3D12_RESOURCE_STATE_COPY_SOURCE);
                transition(list.Get(),rt6_previous_direct_[i].Get(),
                    D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,D3D12_RESOURCE_STATE_COPY_DEST);
                list->CopyResource(rt6_previous_direct_[i].Get(),rt6_radiance_mean_[i].Get());
                transition(list.Get(),rt6_previous_direct_[i].Get(),
                    D3D12_RESOURCE_STATE_COPY_DEST,D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE);
                transition(list.Get(),rt6_radiance_mean_[i].Get(),
                    D3D12_RESOURCE_STATE_COPY_SOURCE,D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
            }
            transition(list.Get(),rt6_current_nee_seed_.Get(),
                D3D12_RESOURCE_STATE_UNORDERED_ACCESS,D3D12_RESOURCE_STATE_COPY_SOURCE);
            transition(list.Get(),rt6_previous_nee_seed_.Get(),
                D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,D3D12_RESOURCE_STATE_COPY_DEST);
            list->CopyResource(rt6_previous_nee_seed_.Get(),rt6_current_nee_seed_.Get());
            transition(list.Get(),rt6_previous_nee_seed_.Get(),
                D3D12_RESOURCE_STATE_COPY_DEST,D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE);
            transition(list.Get(),rt6_current_nee_seed_.Get(),
                D3D12_RESOURCE_STATE_COPY_SOURCE,D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
            // Next frame's normal guide must use the SAME fenced epoch as
            // previous depth and instance ID, never the current geometry.
            transition(list.Get(),rt6_canonical_[1].Get(),
                D3D12_RESOURCE_STATE_UNORDERED_ACCESS,D3D12_RESOURCE_STATE_COPY_SOURCE);
            transition(list.Get(),rt6_previous_geometry_.Get(),
                D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,D3D12_RESOURCE_STATE_COPY_DEST);
            list->CopyResource(rt6_previous_geometry_.Get(),rt6_canonical_[1].Get());
            transition(list.Get(),rt6_previous_geometry_.Get(),
                D3D12_RESOURCE_STATE_COPY_DEST,D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE);
            transition(list.Get(),rt6_canonical_[1].Get(),
                D3D12_RESOURCE_STATE_COPY_SOURCE,D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
            rt6_pending_nee_snapshot_=true;
        }
        if(depthHistoryLane){
            // 0F-2 MAIN: publish current R32 ViewZ as next frame's history,
            // after raygen sampled the previous depth via t8. Same fenced queue.
            transition(list.Get(),rt3b_aov_[3].Get(),D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                D3D12_RESOURCE_STATE_COPY_SOURCE);
            transition(list.Get(),rt6_previous_viewz_.Get(),D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
                D3D12_RESOURCE_STATE_COPY_DEST);
            list->CopyResource(rt6_previous_viewz_.Get(),rt3b_aov_[3].Get());
            transition(list.Get(),rt6_previous_viewz_.Get(),D3D12_RESOURCE_STATE_COPY_DEST,
                D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE);
            transition(list.Get(),rt3b_aov_[3].Get(),D3D12_RESOURCE_STATE_COPY_SOURCE,
                D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
            pending_test_depth_=true;
        }
        if(interactive){
            // Read-only previous-ID atlas during the entire DXR dispatch.
            // Publish current IDs only AFTER all rays have completed; never
            // read/write a reprojected UAV concurrently in a ray shader.
            transition(list.Get(),rt6_canonical_[2].Get(),D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                D3D12_RESOURCE_STATE_COPY_SOURCE);
            transition(list.Get(),rt6_identity_anchor_.Get(),D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                D3D12_RESOURCE_STATE_COPY_DEST);
            list->CopyResource(rt6_identity_anchor_.Get(),rt6_canonical_[2].Get());
            transition(list.Get(),rt6_identity_anchor_.Get(),D3D12_RESOURCE_STATE_COPY_DEST,
                D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
            transition(list.Get(),rt6_canonical_[2].Get(),D3D12_RESOURCE_STATE_COPY_SOURCE,
                D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        }
        ID3D12Resource* finalColor=output_.Get();
        if(rt3c2b_enabled_){
            const auto rtBackend=rw_rt_reconstruction::from_view(diagnosticView);
            // RW spatial path records no NVIDIA dispatch and does not require
            // a created NRD bridge context. This GPU compositor owns its output.
            if(!finalReference && !rr1dActive && rw_rt_reconstruction::external(rtBackend)){
            // GPU adapter is separate from raygen, and runs only for NRD paths.
            if(interactive)record_vendor_pack(list.Get(),rw_rt_int2::vendor_pack_qa(diagnosticView));
            else record_vendor_pack(list.Get(),diagnosticView);
            s20f1_pass_mask_|=rw_s20f1::kVendorPack;
            ensure_bridge_context();
            rw_rt3c2b::FrameDesc frame{};
            frame.width=w_;frame.height=h_;
            frame.reconstructionBackend=static_cast<uint32_t>(rtBackend);
            // A moving camera MUST restart noisy per-pixel path samples, but
            // must NOT throw away NRD temporal reprojection when the static
            // scene, materials, lights and object correspondence are unchanged.
            // S12: the progressive radiance mean restarts on ANY camera or
            // viewport edit, but RT3D normally keeps vendor history across
            // camera motion. Those are incompatible temporal epochs: a fresh
            // one-sample mean must not be blended with the prior mean history.
            // Only the experimental MEAN AOV views need this extra reset.
            // S20E_19B: production RELAX/000 now has the same progressive-mean
            // epoch as QA152; invalidate NRD on a new camera/material epoch.
            if(rw_rt6_mean_temporal::must_restart_nrd(diagnosticView,samples_))
                nrd_temporal_.invalidate();
            const auto temporalPlan=nrd_temporal_.plan(staticContentHash,
                interactive?interactiveMotionReady:
                    (motion_history_valid_ && geometryHash==geometry_hash_));
            if(interactive)frame.frameIndex=rt3d_temporal_?temporalPlan.nrdFrameIndex:stochasticFrame;
            else frame.frameIndex=rt3d_temporal_?temporalPlan.nrdFrameIndex:samples_;
            frame.cameraJitter[0]=current_jitter_[0];
            frame.cameraJitter[1]=current_jitter_[1];
            frame.cameraJitterPrev[0]=temporalPlan.resetNrd?current_jitter_[0]:previous_jitter_[0];
            frame.cameraJitterPrev[1]=temporalPlan.resetNrd?current_jitter_[1]:previous_jitter_[1];
            // RT6-2C2C: private NRD spatial probes; FINAL and legacy views use defaults.
            // Private probe 3 is S18 RELAX history-length cap; no public ABI change.
            frame.relaxSpatialProbe=(diagnosticView==0u || diagnosticView==148u || diagnosticView==152u || diagnosticView==157u || diagnosticView==158u || diagnosticView==159u || diagnosticView==160u || diagnosticView==161u || diagnosticView==163u)?9u:(diagnosticView==150u?10u:(diagnosticView==151u?11u:(diagnosticView==149u?12u:(diagnosticView==137u?1u:
                (diagnosticView==140u?4u:(diagnosticView==141u||diagnosticView==146u?5u:
                (diagnosticView==142u?6u:(diagnosticView==143u?7u:(diagnosticView==147u?8u:
                (diagnosticView==49u?3u:
                (diagnosticView==8u?1u:((diagnosticView==9u||diagnosticView==44u)?2u:0u))))))))))));
            if(diagnosticView==162u)frame.relaxSpatialProbe=9u; // PFC2 QA0 parity
            // S169: QA105 shares the metric QA84.25 raygen; align its NRD matrices/range.
            if(!interactive && diagnosticView==105u)frame.relaxSpatialProbe=9u;
            // RT_INTERACTIVE_0D: runtime-only 2.5D metric motion; Progressive
            // retains its identical QA000/QA152 and forensic probe routing.
            // S20F52: accept RTX-tested Anti-Firefly for Interactive MAIN and
            // TEST. Both use private probe 14, normalized by NRD to metric 13.
            // No change to AA lanes, confidence, HDR or 2.5D motion.
            if(interactive)frame.relaxSpatialProbe=
                rw_rt_specular_firefly0a3::select_probe(true,diagnosticView,frame.relaxSpatialProbe);
            // S20F51: only Progressive QA000 selects RELAX Anti-Firefly.
            // QA152 remains the byte-policy metric FP32 mean baseline (probe 9);
            // REBLUR, RAW and spatial profiles never use probe 15.
            if(!interactive && frame.reconstructionBackend==0u)
                frame.relaxSpatialProbe=rw_rt_specular_firefly0a3::progressive_probe(
                    diagnosticView,frame.relaxSpatialProbe);
            const bool periodicReset=diagnosticView==50u && samples_>0u && samples_%16u==0u;
            const bool everyDispatchReset=diagnosticView==138u;
            frame.resetHistory=(everyDispatchReset||diagnosticView==7u||diagnosticView==43u||diagnosticView==47u||periodicReset)?1u:(rt3d_temporal_?
                (temporalPlan.resetNrd?1u:0u):(samples_==0u?1u:0u));
            // Diagnostic 7 forces a fresh RELAX history every accepted frame.
            // The normal temporal scheduler remains unchanged for all other views.
            if(everyDispatchReset||diagnosticView==7u||diagnosticView==43u||diagnosticView==47u||periodicReset)frame.frameIndex=0u;
            // QA138 is an actual per-dispatch RELAX history reset: both camera
            // matrices and subpixel jitter history must describe the same frame.
            if(everyDispatchReset){
                frame.cameraJitterPrev[0]=frame.cameraJitter[0];
                frame.cameraJitterPrev[1]=frame.cameraJitter[1];
            }
            frame.list=list.Get();
            for(UINT i=0;i<5u;++i)frame.inputs[i]=rt3b_aov_[i].Get();
            if(neutralConfidenceLane){
                // 0F-4B2: confidence has already been built in PREVIOUS UV
                // space, before previous atlas publication. First TEST frame
                // has no fenced history: neutral 1.0 via typed UAV clear.
                if(!rt6_previous_nee_ready_){
                    ID3D12DescriptorHeap* currentHeap[]={heap_.Get()};
                    list->SetDescriptorHeaps(1,currentHeap);
                    const UINT stride=device_->GetDescriptorHandleIncrementSize(
                        D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
                    const float fullConfidence[4]={1.f,1.f,1.f,1.f};
                    for(UINT i=0;i<2u;++i){
                        auto cpu=rt6_confidence_clear_cpu_heap_->GetCPUDescriptorHandleForHeapStart();
                        cpu.ptr+=stride*i;
                        auto gpu=heap_->GetGPUDescriptorHandleForHeapStart();
                        gpu.ptr+=uint64_t(stride)*(30u+i);
                        list->ClearUnorderedAccessViewFloat(gpu,cpu,
                            rt6_neutral_confidence_[i].Get(),fullConfidence,0u,nullptr);
                        D3D12_RESOURCE_BARRIER b{};b.Type=D3D12_RESOURCE_BARRIER_TYPE_UAV;
                        b.UAV.pResource=rt6_neutral_confidence_[i].Get();
                        list->ResourceBarrier(1,&b);
                    }
                }
                for(UINT i=0;i<2u;++i)frame.confidenceInputs[i]=rt6_neutral_confidence_[i].Get();
                frame.enableHistoryConfidence=1u;
            }
            frame.outputs[0]=relax_diffuse_.Get();frame.outputs[1]=relax_specular_.Get();
            frame.vendorAtrousProbe=rw_rt6_atrous_probe::from_view(diagnosticView);
            frame.enableNrdValidation=((diagnosticView>=80u && diagnosticView<=82u) || diagnosticView==145u || (diagnosticView>=148u && diagnosticView<=151u))?1u:0u;
            frame.validationOutput=frame.enableNrdValidation?relax_validation_.Get():nullptr;
            matrices(view,draw.view_projection_column_major,frame.worldToView,frame.viewToClip);
            if(frame.resetHistory==0u){
                std::memcpy(frame.worldToViewPrev,prev_world_to_view_.data(),sizeof(frame.worldToViewPrev));
                std::memcpy(frame.viewToClipPrev,prev_view_to_clip_.data(),sizeof(frame.viewToClipPrev));
            }else{
                std::memcpy(frame.worldToViewPrev,frame.worldToView,sizeof(frame.worldToView));
                std::memcpy(frame.viewToClipPrev,frame.viewToClip,sizeof(frame.viewToClip));
            }
            char diagnostic[384]{};
            if(!bridge_record_||bridge_record_(bridge_context_,&frame,diagnostic,sizeof(diagnostic))!=0)
                throw std::runtime_error(std::string("RC83_RT3C2B_NRD_GPU_RECORD_FAILED:")+diagnostic);
            s20f1_pass_mask_|=rw_s20f1::kNrdBridge;
            ++nrd_dispatch_count_;
            last_nrd_frame_index_=frame.frameIndex;
            last_nrd_reset_=frame.resetHistory;
            // GPU-only motion receipts: moving object frames and whether NRD
            // reset in those frames. Not proof of pixel parity or low ghosting.
            if(interactive && last_object_motion_moving_count_){
                if(observed_moving_frames_<UINT32_MAX)++observed_moving_frames_;
                if(frame.resetHistory && moving_history_resets_<UINT32_MAX)
                    ++moving_history_resets_;
            }
            if(rt3d_temporal_){
                pending_nrd_content_hash_=staticContentHash;
                pending_nrd_plan_=temporalPlan;
                std::memcpy(pending_world_to_view_.data(),frame.worldToView,sizeof(frame.worldToView));
                std::memcpy(pending_view_to_clip_.data(),frame.viewToClip,sizeof(frame.viewToClip));
                pending_fenced_history_=true;
            }else{
                std::memcpy(prev_world_to_view_.data(),frame.worldToView,sizeof(frame.worldToView));
                std::memcpy(prev_view_to_clip_.data(),frame.viewToClip,sizeof(frame.viewToClip));
            }
            }else{
                // This state is deliberately reset so a later return to NRD
                // cannot reuse history recorded before the independent path.
                nrd_temporal_.invalidate();
                pending_fenced_history_=false;
                last_nrd_reset_=1;
                if(rt3d_temporal_){
                    // Keep the host camera history for motion guides independently
                    // of NRD's private temporal history. Commit after GPU fence.
                    matrices(view,draw.view_projection_column_major,
                        pending_world_to_view_.data(),pending_view_to_clip_.data());
                    std::memcpy(pending_world_to_clip_.data(),draw.view_projection_column_major,
                        sizeof(float)*16u);
                    pending_geometry_hash_=geometryHash;
                    pending_fenced_history_=true;
                    pending_native_only_=true;
                }
            }
            pending_jitter_=current_jitter_;
            if(!finalReference && !rr1dActive){
            record_compose(list.Get(),draw,beauty,view,diagnosticView);
            finalColor=relax_composed_.Get();
            // Genuine RT linear HDR, not the earlier raster pass or SDR R8 output.
            // The raster owner subsequently passes the native target, matching
            // depth/velocity/jitter/camera, to the EXISTING Streamline SDK.
            if(rtDlaaTest)record_rt_dlaa_hdr(list.Get(),rtDlaaHdr);
            // RT_AA_0E-1 TEST: no new AA rays; independent history and presentation.
            // The NRD reset invalidates *our* temporal history too, without
            // touching the accepted RELAX MAIN lane or Progressive.
            if(interactive && rw_rt_aa0e3::temporal_lane(diagnosticView)){
                const bool keep=rt_taa_history_valid_ && rt_taa_selected_ && last_nrd_reset_==0u;
                // Only a fenced, identical scene/camera permits mixing sky and
                // surface history for subpixel coverage. During motion use the
                // existing ID/depth/normal reprojection and spatial AA.
                record_rt_taa(list.Get(),keep,rtAaStaticCoverageEligible,
                    rw_rt_aa0e3::candidate(diagnosticView));
                rt_taa_selected_=true;
                finalColor=rt_taa_output_.Get();
            }
            // RT_AA_0A: after RELAX/compositor and before raster overlay.
            // Native resolution only; Progressive remains byte-for-byte untouched.
            if(interactive && (rw_rt_modes::legacy(diagnosticView) || rw_rt_int2::candidate(diagnosticView)) &&
               w_==present_w_ && h_==present_h_){
                // GPU-only A/B isolation: 2.5D NRD remains ACTIVE even when
                // optional post-RELAX AA is disabled by the QA runner.
                wchar_t aaCompareFlag[2]{};
                const DWORD aaCompareSize=GetEnvironmentVariableW(
                    L"RW_GPU_RT_AA_COMPARE_OFF",aaCompareFlag,2);
                const bool aaCompareOff=aaCompareSize==1u && aaCompareFlag[0]==L'1';
                aa_current_frame_.bypassedForMotionCompare=aaCompareOff;
                // Missing optional AA DXIL is not a failure of RT3D/RELAX.
                if(aaCompareOff){
                    // No AA dispatch: compose is copied directly; motion
                    // vectors, NRD history and all prior RT passes are intact.
                }else if(rw_rt_int2::candidate(diagnosticView) ||
                         (rt_coverage_pso_ && rw_rt_modes::legacy(diagnosticView))){
                    // AA-2: DXR already produced real HDR primary coverage.
                    // Compose selected that HDR at mixed edges; another
                    // approximate post-RELAX color resolve would overwrite it.
                    aa_current_frame_.adaptivePrimaryAaRequested=true;
                }else if(rt_coverage_pso_){
                    record_rt_coverage_aa(list.Get(),borrowedTlas,view);
                    finalColor=rt_edge_aa_output_.Get();
                    aa_current_frame_.outputSelected=true;
                }else if(rt_edge_aa_pso_){
                    record_rt_edge_aa(list.Get());
                    finalColor=rt_edge_aa_output_.Get();
                    aa_current_frame_.outputSelected=true;
                }
            }
            } // RR-1D: no NRD/SDR compose or post AA before Streamline RR
        }
        // PFC-2B records its optional ROI copy after NRD and before presentation.
        pfc2_record_capture(list.Get(),diagnosticView,interactive,false,finalReference,finalAdaptive);
        // Publish the GPU-only result directly to the raster session's existing
        // presentation texture. No readback and no new presenter/queue.
        if(finalReference){
            // No display copy: only fenced physical HDR is consumed by the job.
        }else if(!rtDlaaTest && !rr1dActive){
        transition(list.Get(),finalColor,D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                   D3D12_RESOURCE_STATE_COPY_SOURCE);
        transition(list.Get(),rasterColor,D3D12_RESOURCE_STATE_RENDER_TARGET,
                   D3D12_RESOURCE_STATE_COPY_DEST);
        list->CopyResource(rasterColor,finalColor);
        if(aa_current_frame_.outputSelected)aa_current_frame_.copyRecorded=true;
        s20f1_pass_mask_|=rw_s20f1::kPresentCopy;
        transition(list.Get(),rasterColor,D3D12_RESOURCE_STATE_COPY_DEST,
                   D3D12_RESOURCE_STATE_RENDER_TARGET);
        transition(list.Get(),finalColor,D3D12_RESOURCE_STATE_COPY_SOURCE,
                   D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        } else {
            // The host performs SDK eval + HDR-to-SDR compose on this same list.
            // A successful GPU command alone is not the fenced present receipt.
            s20f1_pass_mask_|=rw_s20f1::kPresentCopy;
        }
        if(rt3b_aov_enabled_){
            // This updates CPU-side identity after successfully recording GPU
            // commands. Vendor NRD temporal history has a separate identity.
            if(rt3d_temporal_){
                std::memcpy(pending_world_to_clip_.data(),draw.view_projection_column_major,
                            sizeof(float)*16u);
                pending_geometry_hash_=geometryHash;
            }else{
                std::memcpy(previous_world_to_clip_.data(),draw.view_projection_column_major,
                            sizeof(float)*16u);
                geometry_hash_=geometryHash;
                motion_history_valid_=true;
                previous_jitter_=current_jitter_;
            }
        }
        if(interactive){
            // One noisy frame, not a growing progressive accumulation.
            // GPU fence will publish the independent stochastic frame clock.
            samples_=1u;pending_interactive_=true;
        }else if(samples_<65535u)++samples_;
    }
};
}
