// Portable RT3C2B fail-closed GPU dispatch acceptance policy.
#include "../rt3c_runtime_gate.h"
#include <cstdio>
#include <cstdint>
namespace {
struct Claim {
    bool dxrAovComplete=false, vendorBridgeLinked=false, vendorNrd418=false;
    bool nri191=false, borrowedDeviceQueueList=false, gpuDispatchRecorded=false;
    bool fencedOutput=false, materialRemodulation=false, outputUsed=false;
};
constexpr bool accept(const Claim& c){
    return c.dxrAovComplete && c.vendorBridgeLinked && c.vendorNrd418 && c.nri191 &&
        c.borrowedDeviceQueueList && c.gpuDispatchRecorded && c.fencedOutput &&
        c.materialRemodulation && c.outputUsed;
}
}
int main(){
    Claim accepted{};
    accepted.dxrAovComplete=true;accepted.vendorBridgeLinked=true;
    accepted.vendorNrd418=true;accepted.nri191=true;
    accepted.borrowedDeviceQueueList=true;accepted.gpuDispatchRecorded=true;
    accepted.fencedOutput=true;accepted.materialRemodulation=true;
    accepted.outputUsed=true;
    if(!accept(accepted))return 1;
    const bool* test=nullptr;
    (void)test;
    for(int i=0;i<9;++i){
        Claim a=accepted;
        switch(i){
        case 0:a.dxrAovComplete=false;break;
        case 1:a.vendorBridgeLinked=false;break;
        case 2:a.vendorNrd418=false;break;
        case 3:a.nri191=false;break;
        case 4:a.borrowedDeviceQueueList=false;break;
        case 5:a.gpuDispatchRecorded=false;break;
        case 6:a.fencedOutput=false;break;
        case 7:a.materialRemodulation=false;break;
        default:a.outputUsed=false;break;
        }
        if(accept(a))return 2;
    }
    // Existing RT3C1 CPU instance must NEVER count as GPU readiness.
    if(rw_rt3c::fullNrdReady(rw_rt3c::currentRt3c1State()))return 3;
    std::puts("[PASS] RC83_RT3C2B_PORTABLE_VENDOR_GPU_FAIL_CLOSED_CONTRACT");
    return 0;
}
