#include "../rt_interactive_modes_policy.h"
#include "../rw_rt_reconstruction_contract.h"
#include "../rw_rt_interactive_policy.h"
#include "../rt_aa0e3_lane_policy.h"
#include "../rt_int2_adaptive_primary_policy.h"
static_assert(rw_rt_modes::interactive(153u)&&rw_rt_modes::interactive(168u));
static_assert(rw_rt_reconstruction::from_view(168u)==rw_rt_reconstruction::Backend::Reblur);
static_assert(rw_rt_interactive::eligible(rw_rt_interactive::Profile::Interactive,165u,true,true));
static_assert(rw_rt_aa0e3::temporal_lane(165u)&&!rw_rt_aa0e3::temporal_lane(166u));
static_assert(rw_rt_int2::candidate(164u)&&rw_rt_int2::candidate(168u));
static_assert(rw_rt_int2::vendor_pack_qa(0u)==153u);
static_assert(rw_rt_int2::vendor_pack_qa(154u)==153u);
static_assert(rw_rt_int2::vendor_pack_qa(155u)==153u);
static_assert(rw_rt_int2::vendor_pack_qa(156u)==153u);
static_assert(rw_rt_int2::vendor_pack_qa(164u)==153u);
static_assert(rw_rt_int2::vendor_pack_qa(165u)==165u);
static_assert(rw_rt_int2::vendor_pack_qa(168u)==168u);
static_assert(rw_rt_modes::dlaa(169u) && rw_rt_modes::dlaa(170u));
static_assert(rw_rt_modes::reblur(170u) && !rw_rt_modes::reblur(169u));
static_assert(rw_rt_int2::vendor_pack_qa(169u)==153u && rw_rt_int2::vendor_pack_qa(170u)==170u);
int main(){return 0;}
