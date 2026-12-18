#include "../rt_int2_adaptive_primary_policy.h"
#include "../rw_rt_reconstruction_contract.h"
#include "../rw_rt_interactive_policy.h"
#include "../rt_aa0e3_lane_policy.h"
#include "../rt_studio0a_temporal_policy.h"
#include <cassert>
int main(){
 using namespace rw_rt_int2;
 assert(candidate(164u) && candidate(168u) && !candidate(153u) && !candidate(156u));
 static_assert(rw_rt_modes::primary(164u) && rw_rt_modes::primary(168u));
 static_assert(!rw_rt_modes::dlaa(164u) && !rw_rt_modes::dlaa(168u));
 static_assert(rw_rt_reconstruction::from_view(164u)==rw_rt_reconstruction::Backend::Relax);
 static_assert(rw_rt_reconstruction::external(rw_rt_reconstruction::from_view(164u)));
 static_assert(rw_rt_reconstruction::from_view(168u)==rw_rt_reconstruction::Backend::Reblur);
 static_assert(rw_rt_reconstruction::external(rw_rt_reconstruction::from_view(168u)));
 assert(raygen_fraction(164u)==0.875f && raygen_fraction(168u)==0.875f);
 assert(raygen_fraction(0u)==0.0f);
 assert(compose_qa(164u)==0u && vendor_pack_qa(164u)==153u);
 assert(compose_qa(168u)==168u && vendor_pack_qa(168u)==168u);
 assert(rw_rt_interactive::eligible(rw_rt_interactive::Profile::Interactive,164u,true,true));
 assert(rw_rt_interactive::eligible(rw_rt_interactive::Profile::Progressive,164u,false,false));
 assert(!rw_rt_aa0e3::temporal_lane(164u)); // physical and temporal MUST NOT stack
 assert(!rw_rt_aa0e3::temporal_lane(168u));
 assert(rw_rt_studio0a::test_lane(164u));
}
