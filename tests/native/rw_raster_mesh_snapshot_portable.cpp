// RC81-HF5: byte-exact source snapshot and bounded cache policy (portable C++17).
#include "../../engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_mesh_snapshot.h"
#include <cassert>
#include <cstdint>
#include <cstdio>

int main(){
    using namespace rw_raster_mesh_snapshot;
    float positions[]={0,0,0,1,0,0,0,1,0};
    std::uint32_t indices[]={0,1,2};
    Snapshot original;
    original.capture(positions,3,indices,3);
    assert(original.bytes()==sizeof(positions)+sizeof(indices));
    assert(original.matches(positions,3,indices,3));
    // Camera/material/AA changes do not alter source arrays; cache is reusable.
    positions[3]=1.125f;
    assert(!original.matches(positions,3,indices,3));
    positions[3]=1.0f;
    assert(original.matches(positions,3,indices,3));
    // Same scene revision and same counts must NOT hide topology changes.
    indices[1]=2;
    assert(!original.matches(positions,3,indices,3));
    indices[1]=1;
    assert(original.matches(positions,3,indices,3));
    assert(!original.matches(positions,2,indices,3));
    assert(!original.matches(positions,3,indices,2));
    Snapshot edited;edited.capture(positions,3,indices,3);
    assert(edited.matches(positions,3,indices,3));
    assert(kMaxSourceBytes<kMaxResidentBytes && kMaxMeshes<=1024);
    std::puts("[PASS] RC81_HF5_BYTE_EXACT_GPU_MESH_REUSE");
    return 0;
}
