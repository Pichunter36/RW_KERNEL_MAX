#include "rw_final_material_policy.h"
#include <cassert>
#include <limits>
#include <iostream>
struct Mat {float reserved;};
int main(){
 using namespace rw_final_material;
 float out=-1.f;Mat old{0.f},emissive{4.5f},bad{17.f};
 assert(extract(old,false,out)&&out==0.f&&old.reserved==0.f);
 assert(!extract(emissive,false,out)&&emissive.reserved==4.5f);
 assert(extract(emissive,true,out)&&out==4.5f&&emissive.reserved==0.f);
 assert(!extract(bad,true,out));
 assert(valid(16.f,true)&&!valid(-0.1f,true)&&!valid(std::numeric_limits<float>::infinity(),true)&&!valid(std::numeric_limits<float>::quiet_NaN(),true));
 float c=.7f,final=-1.f;
 assert(!extract_coat(c,true,false,final)&&c==.7f);
 assert(extract_coat(c,true,true,final)&&c==0.f&&final==.7f);
 c=.3f;assert(extract_coat(c,false,false,final)&&c==.3f&&final==.3f);
 assert(!extract_coat(c,false,true,final));
 c=1.1f;assert(!extract_coat(c,true,true,final));
 c=std::numeric_limits<float>::quiet_NaN();assert(!extract_coat(c,true,true,final));
 c=0.f;assert(extract_coat(c,true,false,final)&&final==0.f);
 static_assert(known_flags==3u);
 std::cout<<"[PASS] FINAL emission + Coat extraction / legacy isolation / bounded validation\n";
}
