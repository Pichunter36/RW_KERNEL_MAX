#pragma once
// Bounded GPU telemetry. Render producers never touch stderr, filesystem or
// the shared cross-DLL file mutex. Threadpool callback owns a DLL reference
// until return; no detached worker in unloaded code, no wait in DllMain.
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <cstdarg>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <system_error>
#include <mutex>
#include <atomic>
#include <new>
#include "rw_gpu_telemetry_queue.h"
namespace rw_gpu_runtime_log {
constexpr std::uintmax_t max_bytes=2u*1024u*1024u;
inline bool sample_frame(unsigned long long sequence) noexcept {
    return sequence<=32u || sequence%120u==0u;
}
inline bool preview_profile() noexcept {
    static const bool enabled=[](){wchar_t value[2]{};return GetEnvironmentVariableW(L"RW_MP_PROFILE",value,2)==1&&value[0]==L'1';}();
    return enabled;
}
struct MutexHandle {
    HANDLE handle=CreateMutexW(nullptr,FALSE,L"Local\\RW_KERNEL_GPU_RuntimeLog_v1");
    ~MutexHandle(){if(handle)CloseHandle(handle);}
};
struct MutexGuard {
    HANDLE handle=nullptr;
    explicit MutexGuard(HANDLE h) noexcept {
        if(!h)return;
        const DWORD result=WaitForSingleObject(h,10);
        if(result==WAIT_OBJECT_0||result==WAIT_ABANDONED)handle=h;
    }
    ~MutexGuard(){if(handle)ReleaseMutex(handle);}
};
struct Event { char prefix[128]{};char body[1536]{}; };
struct State {
    std::mutex mutex;
    rw_gpu_telemetry::Queue<Event,512,64> queue;
    bool active=false; // serialized with enqueue and empty->idle transition
    std::atomic<uint64_t> dropped{0},priority_dropped{0},sink_failed{0},schedule_failed{0};
};
inline State& state(){static State s;return s;}
inline const std::filesystem::path& directory(){
    static const auto dir=[](){wchar_t local[32768]{};
        const DWORD n=GetEnvironmentVariableW(L"LOCALAPPDATA",local,32768);
        return n&&n<32768?std::filesystem::path(local)/L"RW_KERNEL_GPU"/L"logs":std::filesystem::path{};
    }();return dir;
}
inline void prefix(Event& e,const char* source) noexcept {
    SYSTEMTIME now{};GetSystemTime(&now);
    std::snprintf(e.prefix,sizeof(e.prefix),"%04u-%02u-%02uT%02u:%02u:%02u.%03uZ pid=%lu source=%s ",
        unsigned(now.wYear),unsigned(now.wMonth),unsigned(now.wDay),unsigned(now.wHour),
        unsigned(now.wMinute),unsigned(now.wSecond),unsigned(now.wMilliseconds),
        static_cast<unsigned long>(GetCurrentProcessId()),source);
}
// All sinks are exclusively on the worker. A batch uses one cross-DLL mutex
// and opens the file once except at the actual rotation boundary.
inline bool sink(Event* events,size_t count) noexcept {
    for(size_t i=0;i<count;++i){auto* body=events[i].body;std::fputs(body,stderr);}
    try {
        namespace fs=std::filesystem;
        const auto& dir=directory();if(dir.empty())return false;
        static MutexHandle mutex;
        MutexGuard lock(mutex.handle);if(!lock.handle)return false;
        std::error_code ec;fs::create_directories(dir,ec);if(ec)return false;
        const auto path=dir/L"runtime.log",previous=dir/L"runtime.previous.log";
        auto size=fs::file_size(path,ec);
        if(ec){ec.clear();if(fs::exists(path,ec)||ec)return false;size=0;}
        std::ofstream out;
        for(size_t i=0;i<count;++i){auto& e=events[i];
            for(char* p=e.body;*p;++p)if(*p=='\r'||*p=='\n'||*p=='\t')*p=' ';
            const auto bytes=std::strlen(e.prefix)+std::strlen(e.body)+1u;
            if(size+bytes>max_bytes){
                if(out.is_open()){out.close();if(!out)return false;}
                fs::remove(previous,ec);if(ec)return false;
                fs::rename(path,previous,ec);if(ec)return false;size=0;
            }
            if(!out.is_open()){out.open(path,std::ios::binary|std::ios::app);if(!out)return false;}
            out<<e.prefix<<e.body<<'\n';if(!out)return false;size+=bytes;
        }
        if(out.is_open()){out.close();if(!out)return false;}return true;
    }catch(...){return false;}
}
struct Work { State* owner; HMODULE module; };
inline void CALLBACK drain(PTP_CALLBACK_INSTANCE instance,void* context) noexcept {
    const Work work=*static_cast<Work*>(context);delete static_cast<Work*>(context);
    // Defer FreeLibrary until no callback instruction can execute in the DLL.
    FreeLibraryWhenCallbackReturns(instance,work.module);
    auto& s=*work.owner;
    // Brief coalescing on the worker only; producers do not sleep.
    Sleep(4);
    for(;;){
        Event batch[65]{};size_t count=0;
        {
            std::lock_guard<std::mutex> lock(s.mutex);
            while(count<64&&s.queue.pop(batch[count]))++count;
            if(!count){s.active=false;return;}
        }
        const auto dropped=s.dropped.exchange(0),priority=s.priority_dropped.exchange(0),failed=s.sink_failed.exchange(0),schedule=s.schedule_failed.exchange(0);
        if(dropped||priority||failed||schedule){auto& e=batch[count++];prefix(e,"telemetry");
            std::snprintf(e.body,sizeof(e.body),"[WARN] RW_PERF_TELEMETRY_LOSS; dropped=%llu priority_dropped=%llu sink_failed=%llu schedule_failed=%llu\n",
                static_cast<unsigned long long>(dropped),static_cast<unsigned long long>(priority),static_cast<unsigned long long>(failed),static_cast<unsigned long long>(schedule));}
        if(!sink(batch,count)){
            // File batch may be partially written. Count unconfirmed events, not
            // a guaranteed exact number of missing disk lines. No busy retry.
            s.sink_failed.fetch_add(count+failed);s.dropped.fetch_add(dropped);s.priority_dropped.fetch_add(priority);s.schedule_failed.fetch_add(schedule);
        }
    }
}
inline void write(const char* source,const char* format,...) noexcept {
    Event e{};va_list args;va_start(args,format);
    std::vsnprintf(e.body,sizeof(e.body),format,args);va_end(args);prefix(e,source);
    const bool priority=std::strstr(e.body,"[ERROR]")||std::strstr(e.body,"[FATAL]")||std::strstr(e.body,"[WARN]");
    try {
        auto& s=state();std::unique_lock<std::mutex> lock(s.mutex,std::try_to_lock);
        if(!lock.owns_lock()){(priority?s.priority_dropped:s.dropped).fetch_add(1);return;}
        if(!s.queue.push(e,priority))(priority?s.priority_dropped:s.dropped).fetch_add(1);
        if(s.active)return;
        // Only idle->active scheduling. This is not a hard real-time API; no
        // file/stderr/mutex wait on the producer, but OS scheduling may cost.
        HMODULE module=nullptr;
        if(!GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,reinterpret_cast<LPCWSTR>(&s),&module)){
            // State is in DLL static storage (not an externally supplied pointer).
            s.schedule_failed.fetch_add(1);return;
        }
        auto* work=new(std::nothrow) Work{&s,module};
        if(!work){FreeLibrary(module);s.schedule_failed.fetch_add(1);return;}
        s.active=true;
        if(!TrySubmitThreadpoolCallback(drain,work,nullptr)){
            s.active=false;delete work;FreeLibrary(module);s.schedule_failed.fetch_add(1);
        }
    }catch(...){ /* Telemetry must never fail a GPU frame. */ }
}
} // namespace rw_gpu_runtime_log
