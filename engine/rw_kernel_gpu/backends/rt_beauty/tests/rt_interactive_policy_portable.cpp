// Portable C++17 tests: dedicated GPU-only profile; no OS/SDK requirements.
#include "../rw_rt_interactive_policy.h"
#include "../rt6_quality_policy.h"
#include <cassert>
int main(){
 using namespace rw_rt_interactive;
 assert(parse(L"")==Profile::Progressive);
 assert(parse(L"PROGRESSIVE_RT")==Profile::Progressive);
 assert(parse(L"INTERACTIVE_RT")==Profile::Interactive);
 assert(parse(L"INVALID")==Profile::Invalid);
 assert(eligible(Profile::Interactive,0u,true,true));
 assert(!eligible(Profile::Interactive,105u,true,true));
 assert(!eligible(Profile::Interactive,0u,false,true));
 assert(!eligible(Profile::Interactive,0u,true,false));
 assert(sample_index(Profile::Progressive,124u,580u)==124u);
 assert(sample_index(Profile::Interactive,124u,580u)==580u);
 assert(vendor_qa(Profile::Progressive,0u)==0u);
 assert(vendor_qa(Profile::Interactive,0u)==153u);
 assert(raygen_qa(Profile::Progressive,84u)==84u);
 assert(raygen_qa(Profile::Interactive,84u)==86u);
 assert(raygen_qa_selector(Profile::Progressive,84.25f)==84.25f);
 assert(raygen_qa_selector(Profile::Progressive,84.375f)==84.375f);
 assert(raygen_qa_selector(Profile::Progressive,84.0f)==84.0f);
 assert(raygen_qa_selector(Profile::Interactive,84.25f)==86.0f);
 assert(raygen_qa_selector(Profile::Interactive,84.375f)==86.0f);

 assert(accumulates_hdr(Profile::Progressive));
 assert(!accumulates_hdr(Profile::Interactive));
 assert(bypasses_target_spp(Profile::Interactive));
 // A quality target is a validated, authored control even for Interactive RT.
 assert(rw_rt6_quality::valid(rw_rt6_quality::Balanced,128u));
 assert(rw_rt6_quality::valid_v10(rw_rt6_quality::Custom,96u));
 assert(!rw_rt6_quality::valid(rw_rt6_quality::Balanced,0u));
 assert(!rw_rt6_quality::valid_v10(rw_rt6_quality::Custom,0u));
}
