#include "../rt6_mean_temporal_policy.h"
#include "../rt3d_temporal_policy.h"
#include <cassert>
int main() {
    using namespace rw_rt6_mean_temporal;
    assert(!mean_aov_view(0));
    assert(!mean_aov_view(24));
    assert(mean_aov_view(25));
    assert(mean_aov_view(26));
    assert(mean_aov_view(27));
    assert(!mean_aov_view(28));
    assert(!must_restart_nrd(0,0)); // production FINAL unaffected
    assert(!must_restart_nrd(24,0));
    assert(must_restart_nrd(25,0));
    assert(must_restart_nrd(26,0));
    assert(must_restart_nrd(27,0));
    // S20E QA108 is a progressive-mean vendor input. New accumulation epoch
    // must invalidate old NRD temporal history; 105/109 remain one-sample.
    assert(must_restart_nrd(108,0));
    assert(!must_restart_nrd(108,1));
    assert(!must_restart_nrd(105,0));
    assert(!must_restart_nrd(109,0));
    assert(!must_restart_nrd(25,1));
    assert(!must_restart_nrd(26,128));
    rw_rt3d::TemporalHistory history;
    auto first=history.plan(123u,false);
    assert(first.resetNrd && first.nrdFrameIndex==0u);
    history.commit(123u,first);
    auto reused=history.plan(123u,true);
    assert(!reused.resetNrd && reused.nrdFrameIndex==1u);
    // New camera pose begins a fresh mean, even if static content hash matches.
    if(must_restart_nrd(26,0))history.invalidate();
    auto reset=history.plan(123u,true);
    assert(reset.resetNrd && reset.nrdFrameIndex==0u);
    history.commit(123u,reset);
    auto continuing=history.plan(123u,true);
    assert(!continuing.resetNrd && continuing.nrdFrameIndex==1u);
    return 0;
}
