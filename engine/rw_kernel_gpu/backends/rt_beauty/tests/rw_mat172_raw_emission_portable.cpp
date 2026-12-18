#include "../../../runtime/dcomp/rw_final_material_policy.h"
#include <algorithm>
#include <cassert>
#include <cmath>
#include <cstdint>
#include <iostream>
#include <limits>
#include <vector>

struct Material { float reserved; };

int main(){
    using namespace rw_final_material;
    // Exhaustive selector admission, including archived, interactive and RR views.
    for(unsigned view=0;view<=200;++view)
      for(bool canonical:{false,true})for(bool marked:{false,true})
        for(bool interactive:{false,true})for(bool rr:{false,true}){
          const bool allow=raw_emission_view(canonical,marked,interactive,view,rr);
          assert(allow==(canonical&&marked&&!interactive&&!rr&&view==107));
          assert(valid(0.f,allow));
          assert(valid(4.f,allow)==allow);
          assert(!valid(-1.f,allow)&&!valid(17.f,allow));
          assert(!valid(std::numeric_limits<float>::quiet_NaN(),allow));
        }
    // Managed immutable snapshot retains the author value, not a mutable render copy.
    std::vector<Material> neutral{{0.f},{4.f},{16.f}};
    std::vector<float> snapshot;
    for(auto& m:neutral){float e=-1;assert(extract(m,true,e));snapshot.push_back(e);assert(m.reserved==0);}
    auto raw=neutral;
    for(std::size_t i=0;i<raw.size();++i)raw[i].reserved=snapshot[i];
    assert(raw[1].reserved==4&&raw[2].reserved==16);
    assert(neutral[1].reserved==0&&neutral[2].reserved==0);
    raw[1].reserved=0;assert(snapshot[1]==4);
    // Scalar component numerical model of the HLSL direct and split signal.
    // The shader keeps physical Le in the path, and primary Le in the diffuse
    // lane only for RAW107. Constant-factor FP32 remod is invertible up to rounding.
    for(float base:{0.f,.025f,.25f,.9f,1.f})for(float strength:{0.f,.5f,4.f,16.f}){
      const float le=base*strength;
      for(float f:{.02f,.05f,.5f,1.f}){
        const float diffuse=.137f,spec=.429f;
        const float physical=diffuse+spec+le;
        const float remod=((diffuse+le)/f)*f+spec;
        assert(std::abs(physical-remod)<=2.e-6f*std::max(1.f,physical));
        assert(std::abs((.25f*le)-(.25f*base*strength))<1.e-6f);
      }
    }
    // A single latest factor cannot exactly remodulate a mixed-factor mean.
    // Keep that limitation explicit rather than enabling a vendor denoiser.
    const float physical=(.1f+.9f)/2.f;
    const float remod=(.1f/.1f+.9f/.9f)/2.f*.9f;
    assert(std::abs(physical-remod)>.3f);
    std::cout<<"[PASS] S172 RAW emission gate / immutable strength / constant-factor remod / mixed-factor limitation\n";
}
