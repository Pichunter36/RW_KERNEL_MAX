#pragma once
// Explicit, process-local capture request, no renderer/SDK behavior changes.
#include "rw_rr_capture_math.h"
#include "rw_raster_rr_camera_packet.h"
#include "rw_raster_nvidia_frame_policy.h"
#include "rw_raster_temporal_metadata.h"
#include "../../runtime/rw_gpu_runtime_log.h"
#include <wrl/client.h>
#include <d3d12.h>
#include <sstream>
#include <iomanip>
#include <locale>
#include <vector>
#include <array>
#include <chrono>
#include <cstring>
namespace rw_rr_capture {
namespace fs=std::filesystem;
struct Channel {const char* name;ID3D12Resource* resource;D3D12_RESOURCE_STATES state;bool output;};
struct Slice {Channel channel;Rect rect;D3D12_PLACED_SUBRESOURCE_FOOTPRINT fp{};UINT64 row_bytes=0,total=0;};
class Capture {
    fs::path dir_;
    bool active_=false,pending_=false,full_=false;
    bool sdk_copied_=false,display_copied_=false;
    uint32_t xp_=50,yp_=50,index_=0,iw_=0,ih_=0,ow_=0,oh_=0,last_sdk_=0,quality_=0;
    std::chrono::steady_clock::time_point poll_{};
    Microsoft::WRL::ComPtr<ID3D12Resource> readback_;
    std::vector<Slice> slices_;
    UINT64 bytes_=0;
    std::string meta_;
    void status(const char* s) noexcept {try{std::ofstream f(dir_/L"status.txt",std::ios::trunc);f<<s<<'\n';}catch(...) {}}
    void end(const char* s) noexcept {active_=false;pending_=false;status(s);try{std::error_code ec;fs::remove(dir_/L"active.txt",ec);}catch(...){}rw_gpu_runtime_log::write("raster","[INFO] RW_GPU_TEMPORAL_CAPTURE; state=%s frames=%u\n",s,index_);}
    static void matrix(std::ostream& out,const char* name,const std::array<float,16>& a){out<<",\""<<name<<"\":[";for(size_t i=0;i<a.size();++i){if(i)out<<',';out<<a[i];}out<<']';}
public:
    ~Capture(){if(active_)end("FAILED_SESSION_CLOSED");}
    bool active() const noexcept{return active_;}
    // The request is a bounded numeric message from the GPU-owned Rust diagnostics API.
    void poll(bool beauty_rr) noexcept {
        if(active_){if(!beauty_rr)end("FAILED_MODE_CHANGED");return;}
        if(std::chrono::steady_clock::now()<poll_)return;
        poll_=std::chrono::steady_clock::now()+std::chrono::milliseconds(200);
        try{
            if(dir_.empty()){wchar_t p[32768]{};const auto n=GetEnvironmentVariableW(L"LOCALAPPDATA",p,32768);if(!n||n>=32768)return;dir_=fs::path(p)/L"RW_KERNEL_GPU"/L"captures"/std::to_wstring(GetCurrentProcessId());}
            if(!beauty_rr)return; // other viewport/session must not consume an RR capture request
            // Atomically claim the one-shot request before touching capture files.
            std::error_code ec;if(fs::exists(dir_/L"active.txt",ec)||ec)return;
            const auto request_time=fs::last_write_time(dir_/L"request.txt",ec);
            if(ec)return;
            if(fs::file_time_type::clock::now()-request_time>std::chrono::seconds(15))return;
            fs::rename(dir_/L"request.txt",dir_/L"active.txt",ec);if(ec)return;
            active_=true;index_=0;
            std::ifstream req(dir_/L"active.txt");if(!req){end("FAILED_REQUEST_IO");return;}
            unsigned f=0,x=0,y=0; const bool valid=bool(req>>f>>x>>y)&&f<=1&&x<=100&&y<=100;req.close();
            if(!valid){end("FAILED_REQUEST");return;}
            
            full_=f!=0;xp_=x;yp_=y;index_=0;last_sdk_=0;active_=true;pending_=false;
            std::ofstream raw(dir_/L"capture.rwcap",std::ios::binary|std::ios::trunc);raw.write("RWCAP01\n",8);
            std::ofstream report(dir_/L"report.jsonl",std::ios::trunc);
            if(!raw||!report){end("FAILED_OPEN");return;}status("RECORDING");
        }catch(...){if(active_)end("FAILED_REQUEST_IO");}
    }
    void abort(const char* reason) noexcept {if(active_)end(reason);}
    bool begin(ID3D12Device* dev,ID3D12GraphicsCommandList* list,const std::array<Channel,12>& channels,
               uint32_t iw,uint32_t ih,uint32_t ow,uint32_t oh,uint32_t sdk,uint64_t frame,uint32_t quality,
               const std::array<float,2>& jitter,const std::array<float,2>& prev_jitter,
               const rw_raster_nvidia::CameraState& camera,const std::array<float,16>& rt_prev_clip,
               const rw_raster_temporal_metadata::Packet* temporal,float exposure) noexcept {
        if(!active_)return false;
        try{
            if(index_&&(iw!=iw_||ih!=ih_||ow!=ow_||oh!=oh_||quality!=quality_||sdk!=last_sdk_+1u||camera.reset)){end("FAILED_SEQUENCE_DISCONTINUITY");return false;}
            iw_=iw;ih_=ih;ow_=ow;oh_=oh;quality_=quality;last_sdk_=sdk;
            if(!iw||!ih||!ow||!oh){end("FAILED_EXTENT");return false;}
            const auto in=region(iw,ih,full_,xp_,yp_),out=mapped(in,iw,ih,ow,oh);
            slices_.clear();UINT64 offset=0;
            for(const auto& ch:channels){
                if(!ch.resource){end("FAILED_RESOURCE");return false;}
                auto d=ch.resource->GetDesc();auto r=ch.output?out:in;
                if(d.Dimension!=D3D12_RESOURCE_DIMENSION_TEXTURE2D||d.SampleDesc.Count!=1||d.MipLevels!=1||d.DepthOrArraySize!=1||d.Width!=(ch.output?ow:iw)||d.Height!=(ch.output?oh:ih)||!r.w||!r.h){end("FAILED_EXTENT");return false;}
                d.Width=r.w;d.Height=r.h;offset=(offset+511u)&~511ull;
                Slice s{ch,r};UINT rows=0;dev->GetCopyableFootprints(&d,0,1,offset,&s.fp,&rows,&s.row_bytes,&s.total);
                if(rows!=r.h||!s.row_bytes||s.fp.Footprint.RowPitch<s.row_bytes||s.fp.Offset!=offset){end("FAILED_LAYOUT");return false;}
                offset=s.fp.Offset+uint64_t(rows-1)*s.fp.Footprint.RowPitch+s.row_bytes;
                if(offset>max_frame_bytes){end("FAILED_BUDGET_USE_ROI");return false;}slices_.push_back(s);
            }
            if(!readback_||bytes_<offset){D3D12_HEAP_PROPERTIES hp{};hp.Type=D3D12_HEAP_TYPE_READBACK;hp.CreationNodeMask=hp.VisibleNodeMask=1;
                D3D12_RESOURCE_DESC b{};b.Dimension=D3D12_RESOURCE_DIMENSION_BUFFER;b.Width=offset;b.Height=1;b.DepthOrArraySize=1;b.MipLevels=1;b.SampleDesc.Count=1;b.Layout=D3D12_TEXTURE_LAYOUT_ROW_MAJOR;
                Microsoft::WRL::ComPtr<ID3D12Resource> next;if(FAILED(dev->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&b,D3D12_RESOURCE_STATE_COPY_DEST,nullptr,IID_PPV_ARGS(next.GetAddressOf())))){end("FAILED_ALLOC");return false;}readback_=std::move(next);bytes_=offset;}
            if(slices_[1].fp.Footprint.Format!=DXGI_FORMAT_R16G16B16A16_FLOAT||slices_[2].fp.Footprint.Format!=DXGI_FORMAT_R16G16_FLOAT||slices_[7].fp.Footprint.Format!=DXGI_FORMAT_R32_UINT){end("FAILED_MOTION_FORMAT");return false;}
            rw_raster_nvidia::RrCameraPacket packet{};if(!rw_raster_nvidia::rr_camera_packet(camera,packet)){end("FAILED_CAMERA");return false;}
            const auto scale=rw_raster_nvidia::sdk_motion_scale(iw,ih);
            const auto sdkJitter=rw_raster_nvidia::rr_sdk_jitter(jitter[0],jitter[1]);
            std::ostringstream m;m.imbue(std::locale::classic());m<<std::setprecision(9)<<"{\"frame\":"<<frame<<",\"sdkFrame\":"<<sdk<<",\"index\":"<<index_<<",\"quality\":"<<quality<<",\"reset\":"<<(camera.reset?1:0)<<",\"input\":["<<iw<<','<<ih<<"],\"output\":["<<ow<<','<<oh<<"],\"jitter\":["<<jitter[0]<<','<<jitter[1]<<"],\"raySampleJitter\":["<<jitter[0]<<','<<jitter[1]<<"],\"sdkJitterOffset\":["<<sdkJitter.x<<','<<sdkJitter.y<<"],\"previousJitter\":["<<prev_jitter[0]<<','<<prev_jitter[1]<<"],\"mvecScale\":["<<scale.x<<','<<scale.y<<"],\"motionVectorsJittered\":false,\"motionVectorsDilated\":false,\"cameraMotionIncluded\":true,\"motionVectors3D\":false,\"depthInverted\":false,\"near\":"<<camera.near_mm<<",\"far\":"<<camera.far_mm<<",\"aspect\":"<<camera.aspect<<",\"fov\":"<<camera.fov_rad<<",\"ortho\":"<<(camera.sdk_orthographic?1:0);
            matrix(m,"viewToClip",packet.view_to_clip);matrix(m,"clipToView",packet.clip_to_view);matrix(m,"clipToPrevClip",packet.clip_to_prev_clip);matrix(m,"prevClipToClip",packet.prev_clip_to_clip);matrix(m,"worldToView",packet.world_to_view);matrix(m,"viewToWorld",packet.view_to_world);matrix(m,"previousView",camera.previous_view);matrix(m,"previousProjection",camera.previous_projection);matrix(m,"rtPreviousWorldToClip",rt_prev_clip);
            m<<",\"exposure\":"<<exposure<<",\"instances\":[";
            const bool capture_instances=temporal&&temporal->instances.size()<=64;
            if(capture_instances)for(size_t i=0;i<temporal->instances.size();++i){const auto& instance=temporal->instances[i];if(i)m<<',';m<<"{\"id\":"<<i<<",\"historyValid\":"<<instance.history_valid;std::array<float,16> a{},b{};std::copy_n(instance.current_model_column_major,16,a.begin());std::copy_n(instance.previous_model_column_major,16,b.begin());matrix(m,"currentModel",a);matrix(m,"previousModel",b);m<<'}';}
            m<<"],\"instanceMetadataComplete\":"<<(capture_instances?"true":"false");
            m<<",\"channels\":[";for(size_t i=0;i<slices_.size();++i){const auto& s=slices_[i];if(i)m<<',';m<<"{\"name\":\""<<s.channel.name<<"\",\"dxgi\":"<<unsigned(s.fp.Footprint.Format)<<",\"rect\":["<<s.rect.x<<','<<s.rect.y<<','<<s.rect.w<<','<<s.rect.h<<"],\"rowBytes\":"<<s.row_bytes<<'}';}m<<"]";meta_=m.str();
            sdk_copied_=false;display_copied_=false;
            for(size_t i=0;i<10;++i)copy(list,i);pending_=true;return true;
        }catch(...){end("FAILED_RECORD");return false;}
    }
    void copy(ID3D12GraphicsCommandList* list,size_t i) noexcept {
        const auto& s=slices_[i];D3D12_RESOURCE_BARRIER b{};b.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;b.Transition.pResource=s.channel.resource;b.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;b.Transition.StateBefore=s.channel.state;b.Transition.StateAfter=D3D12_RESOURCE_STATE_COPY_SOURCE;list->ResourceBarrier(1,&b);
        D3D12_TEXTURE_COPY_LOCATION src{},dst{};src.pResource=s.channel.resource;src.Type=D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX;dst.pResource=readback_.Get();dst.Type=D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT;dst.PlacedFootprint=s.fp;
        const D3D12_BOX box{s.rect.x,s.rect.y,0,s.rect.x+s.rect.w,s.rect.y+s.rect.h,1};list->CopyTextureRegion(&dst,0,0,0,&src,&box);std::swap(b.Transition.StateBefore,b.Transition.StateAfter);list->ResourceBarrier(1,&b);
    }
    void after_sdk(ID3D12GraphicsCommandList* l) noexcept {if(pending_){copy(l,10);sdk_copied_=true;}}
    void after_display(ID3D12GraphicsCommandList* l) noexcept {if(pending_){copy(l,11);display_copied_=true;}}
    void finish(uint64_t fence) noexcept {
        if(!pending_)return;pending_=false;
        if(!sdk_copied_||!display_copied_){end("FAILED_INCOMPLETE_COPY");return;}
        void* p=nullptr;const D3D12_RANGE range{0,static_cast<SIZE_T>(bytes_)};
        if(FAILED(readback_->Map(0,&range,&p))||!p){end("FAILED_MAP");return;}
        bool ok=false;
        try{
            auto* data=static_cast<const unsigned char*>(p);MotionStats canonical,guide,residual;uint64_t geom=0;
            const auto& a=slices_[1];const auto& g=slices_[2];const auto& id=slices_[7];
            for(uint32_t y=0;y<a.rect.h;++y)for(uint32_t x=0;x<a.rect.w;++x){uint32_t ident;std::memcpy(&ident,data+id.fp.Offset+y*id.fp.Footprint.RowPitch+x*4,4);if(ident==0xffffffffu)continue;++geom;
                uint16_t ah[2],gh[2];std::memcpy(ah,data+a.fp.Offset+y*a.fp.Footprint.RowPitch+x*8,4);const float xy[]={half(ah[0]),half(ah[1])};std::memcpy(gh,data+g.fp.Offset+y*g.fp.Footprint.RowPitch+x*4,4);const float gx=half(gh[0]),gy=half(gh[1]);canonical.add(xy[0],xy[1]);guide.add(gx,gy);residual.add(gx+xy[0],gy+xy[1]);}
            std::ostringstream m;m.imbue(std::locale::classic());m<<meta_<<",\"fence\":"<<fence<<",\"geometryPixels\":"<<geom<<",\"canonicalRmsPx\":"<<canonical.rms()<<",\"canonicalMaxPx\":"<<canonical.max<<",\"guideRmsPx\":"<<guide.rms()<<",\"guideMaxPx\":"<<guide.max<<",\"signResidualRmsPx\":"<<residual.rms()<<",\"canonicalNonfinite\":"<<canonical.nonfinite<<",\"guideNonfinite\":"<<guide.nonfinite<<'}';
            const auto text=m.str();std::ofstream raw(dir_/L"capture.rwcap",std::ios::binary|std::ios::app);std::ofstream report(dir_/L"report.jsonl",std::ios::app);
            const uint32_t len=static_cast<uint32_t>(text.size());raw.write(reinterpret_cast<const char*>(&len),4);raw.write(text.data(),text.size());
            for(const auto& s:slices_)for(uint32_t y=0;y<s.rect.h;++y)raw.write(reinterpret_cast<const char*>(data+s.fp.Offset+uint64_t(y)*s.fp.Footprint.RowPitch),s.row_bytes);
            raw.flush();if(raw){report<<"{\"index\":"<<index_<<",\"sdkFrame\":"<<last_sdk_<<",\"quality\":"<<quality_<<",\"fence\":"<<fence<<",\"geometryPixels\":"<<geom<<",\"canonicalRmsPx\":"<<canonical.rms()<<",\"canonicalMaxPx\":"<<canonical.max<<",\"guideRmsPx\":"<<guide.rms()<<",\"guideMaxPx\":"<<guide.max<<",\"signResidualRmsPx\":"<<residual.rms()<<",\"canonicalNonfinite\":"<<canonical.nonfinite<<",\"guideNonfinite\":"<<guide.nonfinite<<"}\n";report.flush();ok=bool(report);}
        }catch(...){}
        const D3D12_RANGE empty{0,0};readback_->Unmap(0,&empty);
        if(!ok){end("FAILED_WRITE");readback_.Reset();bytes_=0;return;}++index_;if(index_==frames){end("COMPLETE");readback_.Reset();bytes_=0;}
    }
};
}
