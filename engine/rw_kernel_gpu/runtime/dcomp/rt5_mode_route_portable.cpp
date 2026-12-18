// Standalone portable compile/run fixture; not linked into Windows provider.
#include "rw_rt5_progressive_route.h"
#include <cassert>
static_assert(rw_rt5::valid_mode(1u));
static_assert(rw_rt5::valid_mode(10u));
static_assert(rw_rt5::valid_mode(11u));
static_assert(!rw_rt5::valid_mode(12u));
static_assert(rw_rt5::raster_mode(10u)==10u);
static_assert(rw_rt5::raster_mode(11u)==10u);
static_assert(!rw_rt5::progressive(10u));
static_assert(rw_rt5::progressive(11u));
int main(){
 assert(rw_rt5::raster_mode(11u)==rw_rt5::raster_mode(10u));
 assert(rw_rt5::progressive(11u)!=rw_rt5::progressive(10u));
}
