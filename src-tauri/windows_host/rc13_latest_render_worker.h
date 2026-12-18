// RW_KERNEL_MAX R7-RC13: bounded latest-request DXR presentation scheduler.
// Portable C++17: no HWND, WebView2, COM or renderer-specific ownership here.
// The host creates and attaches the GPU session, the worker serially runs
// resize/render/present on a private thread; no GPU fence waits in WM_TIMER.
#pragma once
#include <chrono>
#include <condition_variable>
#include <cstdint>
#include <functional>
#include <mutex>
#include <thread>
#include <utility>

namespace rw_rc13 {
struct RenderRequest final {
    uint64_t generation=0;
    double time_seconds=0;
    uint32_t width=0,height=0;
};
struct WorkerStats final {
    uint64_t submitted=0,completed=0,coalesced=0,discarded_on_stop=0,failures=0;
    uint64_t latest_completed_generation=0;
    unsigned max_pending=0; // hard bound <= 1 (separate from one in-flight)
    double last_render_ms=0,max_render_ms=0,last_request_to_present_ms=0;
};

class LatestRenderWorker final {
public:
    using Handler=std::function<bool(const RenderRequest&)>;
    LatestRenderWorker()=default;
    LatestRenderWorker(const LatestRenderWorker&)=delete;
    LatestRenderWorker& operator=(const LatestRenderWorker&)=delete;
    ~LatestRenderWorker(){stop();}

    bool start(Handler handler){
        if(!handler)return false;
        {
            std::lock_guard<std::mutex> lock(mutex_);
            if(running_ || thread_.joinable())return false;
            handler_=std::move(handler);
            stats_={};
            running_=true;stopping_=false;pending_=false;
        }
        try {thread_=std::thread([this]{run();});}
        catch(...) {
            std::lock_guard<std::mutex> lock(mutex_);
            running_=false;stopping_=true;handler_={};return false;
        }
        return true;
    }

    // Nonblocking: at most ONE pending request, overwritten by newest.
    // The already executing frame cannot be cancelled with ABI v4.
    bool submit(RenderRequest request){
        if(request.generation==0 || request.width==0 || request.height==0)return false;
        const auto now=Clock::now();
        {
            std::lock_guard<std::mutex> lock(mutex_);
            if(!running_ || stopping_)return false;
            if(pending_){++stats_.coalesced;}
            else {stats_.max_pending=1;}
            pending_request_=request;
            pending_at_=now;
            pending_=true;
            ++stats_.submitted;
        }
        ready_.notify_one();
        return true;
    }

    WorkerStats snapshot()const{
        std::lock_guard<std::mutex> lock(mutex_);
        return stats_;
    }

    // Shutdown/teardown barrier: call only on host close (NOT each UI frame).
    // Unblocks after the sole in-flight DXR call returns; queued work is dropped.
    void stop(){
        {
            std::lock_guard<std::mutex> lock(mutex_);
            if(pending_){++stats_.discarded_on_stop;pending_=false;}
            stopping_=true;
        }
        ready_.notify_one();
        if(thread_.joinable())thread_.join();
        {
            std::lock_guard<std::mutex> lock(mutex_);
            running_=false;handler_={};
        }
    }
private:
    using Clock=std::chrono::steady_clock;
    void run(){
        for(;;){
            RenderRequest request{};
            Clock::time_point queued;
            {
                std::unique_lock<std::mutex> lock(mutex_);
                ready_.wait(lock,[this]{return stopping_||pending_;});
                if(stopping_)break;
                request=pending_request_;queued=pending_at_;pending_=false;
            }
            const auto started=Clock::now();
            bool succeeded=false;
            try{succeeded=handler_(request);}catch(...){succeeded=false;}
            const auto finished=Clock::now();
            const auto duration=std::chrono::duration<double,std::milli>(finished-started).count();
            const auto latency=std::chrono::duration<double,std::milli>(finished-queued).count();
            {
                std::lock_guard<std::mutex> lock(mutex_);
                if(succeeded){
                    ++stats_.completed;
                    stats_.latest_completed_generation=request.generation;
                    stats_.last_render_ms=duration;
                    stats_.max_render_ms=duration>stats_.max_render_ms?duration:stats_.max_render_ms;
                    stats_.last_request_to_present_ms=latency;
                }else{
                    ++stats_.failures;
                    if(pending_){++stats_.discarded_on_stop;pending_=false;}
                    stopping_=true;
                }
            }
            if(!succeeded)break;
        }
    }
    mutable std::mutex mutex_;
    std::condition_variable ready_;
    std::thread thread_;
    Handler handler_;
    WorkerStats stats_{};
    RenderRequest pending_request_{};
    Clock::time_point pending_at_{};
    bool running_=false,stopping_=false,pending_=false;
};
} // namespace rw_rc13
