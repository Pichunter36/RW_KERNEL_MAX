#pragma once
// RR-1B: opt-in, separate D3D12 compute pass converting coherent PRIMARY DXR
// AOVs into NVIDIA RR guide resources. No NRD/SL calls; no separate GPU queue.
// The regular RT pipeline does not load this DXIL or create this PSO.
class Rr1bGuideProducer final {
public:
    enum Slot : uint32_t {DiffuseAlbedo, SpecularAlbedo, NormalRoughness,
        LinearDepth, Motion, SpecularHitT, Validity, Count};
private:
    ComPtr<ID3D12Device> device_;
    ComPtr<ID3D12RootSignature> root_;
    ComPtr<ID3D12PipelineState> pso_;
    ComPtr<ID3D12DescriptorHeap> heap_;
    std::array<ComPtr<ID3D12Resource>,Count> out_{};
    uint32_t width_=0,height_=0;
    bool readable_=false;
    bool pending_recording_=false;
    std::vector<uint8_t> shader_;
    static constexpr std::array<DXGI_FORMAT,Count> formats_{{
        DXGI_FORMAT_R16G16B16A16_FLOAT,DXGI_FORMAT_R16G16B16A16_FLOAT,
        DXGI_FORMAT_R16G16B16A16_FLOAT,DXGI_FORMAT_R32_FLOAT,
        DXGI_FORMAT_R16G16_FLOAT,DXGI_FORMAT_R32_FLOAT,DXGI_FORMAT_R32_UINT}};
    void initialize(ID3D12Device* device){
        if(pso_)return;
        if(!device||shader_.empty())throw std::runtime_error("RW_RR1B_SHADER_UNAVAILABLE");
        device_=device;
        D3D12_DESCRIPTOR_RANGE ranges[2]{};
        ranges[0].RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_SRV;
        ranges[0].NumDescriptors=rw_rr_guide_binding::kSrvCount; ranges[0].BaseShaderRegister=0;
        ranges[1].RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_UAV;
        ranges[1].NumDescriptors=Count; ranges[1].BaseShaderRegister=0;
        D3D12_ROOT_PARAMETER params[3]{};
        for(UINT i=0;i<2;++i){
            params[i].ParameterType=D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE;
            params[i].DescriptorTable.NumDescriptorRanges=1;
            params[i].DescriptorTable.pDescriptorRanges=&ranges[i];
            params[i].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
        }
        params[2].ParameterType=D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;
        params[2].Constants.ShaderRegister=0;
        params[2].Constants.Num32BitValues=rw_rr_guide_binding::kConstantWords;
        params[2].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
        D3D12_ROOT_SIGNATURE_DESC sigDesc{};
        sigDesc.NumParameters=3;sigDesc.pParameters=params;
        ComPtr<ID3DBlob> sig,error;
        checked(D3D12SerializeRootSignature(&sigDesc,D3D_ROOT_SIGNATURE_VERSION_1,
            sig.GetAddressOf(),error.GetAddressOf()),"RW_RR1B_ROOT_SIGNATURE_SERIALIZATION_FAILED");
        checked(device_->CreateRootSignature(0,sig->GetBufferPointer(),sig->GetBufferSize(),
            IID_PPV_ARGS(root_.GetAddressOf())),"RW_RR1B_ROOT_SIGNATURE_FAILED");
        D3D12_COMPUTE_PIPELINE_STATE_DESC desc{};
        desc.pRootSignature=root_.Get();desc.CS={shader_.data(),shader_.size()};
        const auto start=std::chrono::steady_clock::now();
        checked(device_->CreateComputePipelineState(&desc,IID_PPV_ARGS(pso_.GetAddressOf())),
            "RW_RR1B_GUIDE_PSO_FAILED");
        std::fprintf(stderr,"[INFO] RW_RR1B_LAZY_GUIDE_PSO_MS=%.2f\n",
            std::chrono::duration<double,std::milli>(std::chrono::steady_clock::now()-start).count());
    }
    void allocate(uint32_t w,uint32_t h){
        if(heap_&&w==width_&&h==height_)return;
        if(w==0||h==0||uint64_t(w)*h>8'847'360ull)
            throw std::runtime_error("RW_RR1B_EXTENT_INVALID");
        reset_resources();width_=w;height_=h;
        D3D12_DESCRIPTOR_HEAP_DESC hd{};
        hd.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        hd.NumDescriptors=rw_rr_guide_binding::kSrvCount+Count;
        hd.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
        checked(device_->CreateDescriptorHeap(&hd,IID_PPV_ARGS(heap_.GetAddressOf())),
            "RW_RR1B_HEAP_FAILED");
        const UINT stride=device_->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        for(UINT i=0;i<Count;++i){
            out_[i]=nullptr;
            const auto heapProps=properties(D3D12_HEAP_TYPE_DEFAULT);
            const auto desc=image_desc(w,h,formats_[i]);
            checked(device_->CreateCommittedResource(&heapProps,D3D12_HEAP_FLAG_NONE,
                &desc,D3D12_RESOURCE_STATE_UNORDERED_ACCESS,nullptr,
                IID_PPV_ARGS(out_[i].GetAddressOf())),"RW_RR1B_OUTPUT_ALLOCATION_FAILED");
            D3D12_UNORDERED_ACCESS_VIEW_DESC u{};
            u.ViewDimension=D3D12_UAV_DIMENSION_TEXTURE2D;u.Format=formats_[i];
            auto dest=heap_->GetCPUDescriptorHandleForHeapStart();dest.ptr+=(rw_rr_guide_binding::kSrvCount+i)*stride;
            device_->CreateUnorderedAccessView(out_[i].Get(),nullptr,&u,dest);
        }
    }
public:
    void configure(const uint8_t* dxil,size_t len){
        if(!dxil||len<128u)throw std::runtime_error("RW_RR1B_DXIL_INVALID");
        shader_.assign(dxil,dxil+len);
    }
    bool configured()const noexcept{return !shader_.empty();}
    bool ready()const noexcept{return readable_;}
    ID3D12Resource* output(Slot s)const noexcept{return ready()&&s<Count?out_[s].Get():nullptr;}
    void discard_recording()noexcept{if(pending_recording_)reset_resources();}
    void on_fence_completed()noexcept{pending_recording_=false;}
    void reset_resources()noexcept{
        for(auto& o:out_)o.Reset();heap_.Reset();width_=height_=0;readable_=false;pending_recording_=false;
    }
    // Inputs in strict order: canonical shading, canonical geometry,
    // primary instance, canonical hitT, DXR motion, current noisy HDR.
    void record(ID3D12Device* device,ID3D12GraphicsCommandList* list,
        const std::array<ID3D12Resource*,rw_rr_guide_binding::kInputTextures>& input,ID3D12Resource* surfaces,
        uint32_t materialCount,uint32_t width,uint32_t height,const float* camera16,
        const float* prevWorldToClip16,const float* prevCameraOrigin3,
        float jitterX,float jitterY,bool historyValid,float nearMm,float farMm){
        if(!configured()||!device||!list||!surfaces||!camera16||
           !prevWorldToClip16||!prevCameraOrigin3||!std::isfinite(nearMm)||!std::isfinite(farMm)||nearMm<=0.f||farMm<=nearMm)
            throw std::runtime_error("RW_RR1B_INPUT_MISSING");
        for(auto* r:input)if(!r||r->GetDesc().Dimension!=D3D12_RESOURCE_DIMENSION_TEXTURE2D||
            r->GetDesc().Width!=width||r->GetDesc().Height!=height)
            throw std::runtime_error("RW_RR1B_SOURCE_EXTENT_MISMATCH");
        const auto materialDesc=surfaces->GetDesc();
        if(materialDesc.Dimension!=D3D12_RESOURCE_DIMENSION_BUFFER ||
           !rw_rr_guide_binding::valid_material_extent(materialCount,materialDesc.Width))
            throw std::runtime_error("RW_RR_GUIDE_MATERIAL_EXTENT_INVALID");
        initialize(device);allocate(width,height);
        const DXGI_FORMAT inputFormats[rw_rr_guide_binding::kInputTextures]={
            DXGI_FORMAT_R32G32B32A32_FLOAT,DXGI_FORMAT_R32G32B32A32_FLOAT,
            DXGI_FORMAT_R32_UINT,DXGI_FORMAT_R32G32_FLOAT,
            DXGI_FORMAT_R16G16B16A16_FLOAT,DXGI_FORMAT_R32G32B32A32_FLOAT,DXGI_FORMAT_R32G32B32A32_FLOAT,DXGI_FORMAT_R32G32B32A32_FLOAT};
        const UINT stride=device_->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        for(UINT i=0;i<rw_rr_guide_binding::kInputTextures;++i){
            if(input[i]->GetDesc().Format!=inputFormats[i])
                throw std::runtime_error("RW_RR_GUIDE_SOURCE_FORMAT_MISMATCH");
            D3D12_SHADER_RESOURCE_VIEW_DESC s{};
            s.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
            s.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;
            s.Texture2D.MipLevels=1u;s.Format=inputFormats[i];
            auto dest=heap_->GetCPUDescriptorHandleForHeapStart();
            const UINT slot=i<rw_rr_guide_binding::kTextureSrvs?i:rw_rr_guide_binding::kPrimaryMaterialSrv+(i-rw_rr_guide_binding::kTextureSrvs);
            dest.ptr+=slot*stride;
            device_->CreateShaderResourceView(input[i],&s,dest);
        }
        // Root SRVs do not carry NumElements. Bind t6 in the same bounded
        // SRV table as the textures, and pass the validated count explicitly.
        D3D12_SHADER_RESOURCE_VIEW_DESC materialSrv{};
        materialSrv.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
        materialSrv.ViewDimension=D3D12_SRV_DIMENSION_BUFFER;
        materialSrv.Format=DXGI_FORMAT_UNKNOWN;
        materialSrv.Buffer.NumElements=materialCount;
        materialSrv.Buffer.StructureByteStride=rw_rr_guide_binding::kSurfaceStride;
        auto materialHandle=heap_->GetCPUDescriptorHandleForHeapStart();
        materialHandle.ptr+=rw_rr_guide_binding::kMaterialSrv*stride;
        device_->CreateShaderResourceView(surfaces,&materialSrv,materialHandle);
        pending_recording_=true;
        if(readable_)for(auto& r:out_)transition(list,r.Get(),
            D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        for(auto* r:input)transition(list,r,D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
            D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE);
        // Cbuffer floats match HLSL's 11x float4 = 44 root constants.
        std::array<float,rw_rr_guide_binding::kConstantWords> constants{};
        constants[0]=float(width);constants[1]=float(height);
        constants[2]=historyValid?1.f:0.f;constants[3]=camera16[7]; // CameraForward.w = ortho
        constants[4]=jitterX;constants[5]=jitterY;
        constants[6]=nearMm;constants[7]=farMm;
        // b0 camera slots: origin at 8, forward 12, right 16, up 20.
        for(UINT k=0;k<4u;++k){
            constants[8u+k]=camera16[k];
            constants[12u+k]=camera16[4u+k];
            constants[16u+k]=camera16[8u+k];
            constants[20u+k]=camera16[12u+k];
        }
        for(UINT k=0;k<3u;++k)constants[24u+k]=prevCameraOrigin3[k];
        // Copy integer bits, not a floating-point conversion: HLSL uint at c6.w.
        std::memcpy(constants.data()+rw_rr_guide_binding::kMaterialCountWord,
            &materialCount,sizeof(materialCount));
        for(UINT k=0;k<16u;++k)constants[28u+k]=prevWorldToClip16[k];
        ID3D12DescriptorHeap* heaps[]={heap_.Get()};list->SetDescriptorHeaps(1u,heaps);
        list->SetComputeRootSignature(root_.Get());list->SetPipelineState(pso_.Get());
        list->SetComputeRootDescriptorTable(0,heap_->GetGPUDescriptorHandleForHeapStart());
        auto outputHandle=heap_->GetGPUDescriptorHandleForHeapStart();outputHandle.ptr+=rw_rr_guide_binding::kSrvCount*stride;
        list->SetComputeRootDescriptorTable(1,outputHandle);
        list->SetComputeRoot32BitConstants(2,rw_rr_guide_binding::kConstantWords,constants.data(),0u);
        list->Dispatch((width+7u)/8u,(height+7u)/8u,1u);
        for(auto& r:out_){
            D3D12_RESOURCE_BARRIER u{};u.Type=D3D12_RESOURCE_BARRIER_TYPE_UAV;
            u.UAV.pResource=r.Get();list->ResourceBarrier(1u,&u);
            transition(list,r.Get(),D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE);
        }
        for(auto* r:input)transition(list,r,D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
            D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        readable_=true;
        std::fputs("[INFO] RW_RR1B_GUIDE_PACK_RECORDED; sdkEvaluate=0; speculativeMotion=0\n",stderr);
    }
};
