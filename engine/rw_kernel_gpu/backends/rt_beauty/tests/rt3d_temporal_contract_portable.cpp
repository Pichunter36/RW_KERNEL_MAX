#include "../rt3d_temporal_policy.h"
#include <cassert>
#include <cstdint>
#include <cstdio>
int main(){
    rw_rt3d::TemporalHistory history;
    const uint64_t original=0x83123456ull,edited=0x83123457ull;
    // New scene (no previous correspondence): reset and start index 0.
    auto p=history.plan(original,false);
    assert(p.resetNrd&&p.nrdFrameIndex==0&&!p.allowMotion);
    history.commit(original,p);
    // Static frame: persistent NRD history and monotone frame index.
    p=history.plan(original,true);
    assert(!p.resetNrd&&p.nrdFrameIndex==1&&p.allowMotion);
    history.commit(original,p);
    // Camera movement ONLY changes path-tracing sample history, NOT this key.
    for(uint32_t i=2;i<10;++i){
        p=history.plan(original,true);
        assert(!p.resetNrd&&p.nrdFrameIndex==i&&p.allowMotion);
        history.commit(original,p);
    }
    // Material, environment or light changed -> incompatible radiance.
    p=history.plan(edited,true);
    assert(p.resetNrd&&p.nrdFrameIndex==0&&!p.allowMotion);
    history.commit(edited,p);
    // Geometry correspondence fails even if its content hash was recycled.
    p=history.plan(edited,false);
    assert(p.resetNrd&&p.nrdFrameIndex==0);
    history.invalidate();
    p=history.plan(edited,true);
    assert(p.resetNrd&&p.nrdFrameIndex==0);
    std::puts("[PASS] RC83_RT3D_TEMPORAL_POLICY_PORTABLE");
}
