// OPEN until compiled with the original upstream mikktspace.c/.h.
// No test double can satisfy this reference gate.
#include "../engine/rw_material_system/native/mikk/rw_mikk_corner_adapter.h"
#include <cassert>
#include <iostream>
using namespace rw_mikk_corner;
int main(){
    Input in{{0,0,0, 100,0,0, 0,100,0, 100,100,0},
        {0,1,2,1,3,2},
        {0,0,1,0,0,1, 1,0,1,-1,0,-1},
        {0,0,1,0,0,1,0,0,1,0,0,1,0,0,1,0,0,1}};
    const auto t=generate(in);assert(t.size()==24);
    // First chart: tangent +X, sign +1. Second chart maps V toward -Y.
    for(size_t i=0;i<6;++i){
        assert(std::abs(t[4*i]-1.f)<1e-5f);
        assert(std::abs(t[4*i+1])<1e-5f&&std::abs(t[4*i+2])<1e-5f);
        assert(t[4*i+3]==(i<3?1.f:-1.f));
    }
    assert(t==generate(in));
    std::cout<<"[PASS] S189 reference generator flat / mirrored UV seam / repeatability\n";
}
