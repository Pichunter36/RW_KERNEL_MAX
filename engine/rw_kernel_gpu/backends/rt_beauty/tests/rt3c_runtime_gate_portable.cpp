// RC83-RT3C1 fail-closed gate acceptance. No vendor or Win32 dependencies.
#include "../rt3c_runtime_gate.h"
#include <cassert>
#include <cstdio>
using rw_rt3c::Readiness;
using rw_rt3c::NativeAcceptance;
int main(){
    NativeAcceptance a=rw_rt3c::currentRt3c1State();
    assert(rw_rt3c::classify(a)==Readiness::MissingSources);
    assert(!rw_rt3c::fullNrdReady(a));
    a.nrd418=true;assert(rw_rt3c::classify(a)==Readiness::MissingSources);
    a.nri191=true;assert(rw_rt3c::classify(a)==Readiness::SourcesValid);
    a.actualBinariesLinked=true;
    assert(rw_rt3c::classify(a)==Readiness::VendorBinariesLinked);
    a.relaxInstanceCreated=true;
    assert(rw_rt3c::classify(a)==Readiness::RelaxInstanceCreated);
    a.materialDemodulationValidated=true;
    a.secondaryHitDistancesValidated=true;
    assert(rw_rt3c::classify(a)==Readiness::RelaxInstanceCreated);
    a.motionAndHistoryValidated=true;
    assert(rw_rt3c::classify(a)==Readiness::InputSignalsCalibrated);
    a.sameDeviceCommandList=true;
    assert(!rw_rt3c::fullNrdReady(a));
    a.gpuRelaxDispatchConfirmed=true;
    assert(rw_rt3c::classify(a)==Readiness::GpuDispatchConfirmed);
    assert(rw_rt3c::fullNrdReady(a));
    a.motionAndHistoryValidated=false;
    assert(!rw_rt3c::fullNrdReady(a));
    std::puts("[PASS] RC83_RT3C1_FAIL_CLOSED_GATE");
    return 0;
}
