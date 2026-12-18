#pragma once
#include <cstdint>
#include <stdexcept>
namespace rw_gpu_recording {
enum class Stage {Idle,Recording,Closed,Submitted,Fenced,Discarded};
struct Transaction {
    Stage stage=Stage::Idle;
    uint64_t last_fence=0;
    bool in_flight()const noexcept{return stage==Stage::Submitted;}
    void begin(){if(in_flight())throw std::logic_error("RW_GPU_SUBMISSION_UNCERTAIN");stage=Stage::Recording;}
    void close(){if(stage!=Stage::Recording)throw std::logic_error("RW_GPU_NOT_RECORDING");stage=Stage::Closed;}
    void submitted(){if(stage!=Stage::Closed)throw std::logic_error("RW_GPU_NOT_CLOSED");stage=Stage::Submitted;}
    void fenced(uint64_t value){if(!in_flight()||value<=last_fence)throw std::logic_error("RW_GPU_FENCE_INVALID");last_fence=value;stage=Stage::Fenced;}
    void discard()noexcept{if(!in_flight())stage=Stage::Discarded;}
};
}
