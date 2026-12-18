#include "../rw_rt_interactive_policy.h"
#include "../rw_rt_subpixel_contract.h"
#include <cassert>
int main(){
 using namespace rw_rt_interactive;
 static_assert(!subpixel_jitter_enabled(Profile::Interactive));
 static_assert(subpixel_jitter_enabled(Profile::Progressive));
 static_assert(sample_index(Profile::Interactive,0,0)==0);
 static_assert(sample_index(Profile::Interactive,1,9)==9);
 assert(rw_rt_subpixel::sample(32,subpixel_jitter_enabled(Profile::Interactive))[0]==0.0f);
 assert(rw_rt_subpixel::sample(32,subpixel_jitter_enabled(Profile::Interactive))[1]==0.0f);
 assert(rw_rt_subpixel::sample(32,subpixel_jitter_enabled(Profile::Progressive))[0]!=0.0f);
}
