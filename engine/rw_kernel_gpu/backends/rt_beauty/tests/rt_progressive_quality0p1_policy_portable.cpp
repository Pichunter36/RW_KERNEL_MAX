// S20F51: Windows-independent C++17 policy, source-only (not NRD execution).
#include "../rt_specular_firefly0a3_policy.h"
#include <cassert>
int main(){
 using namespace rw_rt_specular_firefly0a3;
 assert(progressive_probe(0,9)==15);
 assert(progressive_probe(152,9)==9);
 assert(progressive_probe(105,9)==9);
 assert(progressive_probe(106,9)==9);
 assert(progressive_probe(0,0)==0);
 assert(baseline_probe(15)==9);
 assert(baseline_probe(14)==13);
 assert(baseline_probe(9)==9);
 assert(enable_antifirefly(15) && enable_antifirefly(14));
 assert(!enable_antifirefly(9) && !enable_antifirefly(13));
 assert(select_probe(true,156,9)==14 && select_probe(true,153,9)==14);
 return 0;
}
