#include "../../../runtime/dcomp/rw_immutable_scene_payload.h"
#include "../../../runtime/dcomp/rw_final_texture_packet.h"
#include <array>
#include <cmath>
#include <utility>
#include <cassert>
#include <cstdio>
#include <type_traits>
using namespace rw_immutable_scene_payload;

int main(){
    static_assert(std::is_same<decltype(std::declval<const Buffer<float>&>().data()),const float*>::value,"read-only storage");
    std::array<float,9> vertices{0,0,0,1,0,0,0,1,0};
    std::array<uint32_t,3> indices{0,1,2};
    // 1x1 linear RGBA32F, aligned upload packet (see existing texture ABI).
    std::vector<uint8_t> pixels(256,0);
    Counters first;
    auto mesh=Mesh::capture(vertices.data(),vertices.size(),indices.data(),indices.size(),nullptr,first);
    auto image=Image::capture(1,1,1,pixels.data(),pixels.size(),nullptr,first);
    const auto size=vertices.size()*sizeof(float)+indices.size()*sizeof(uint32_t)+pixels.size();
    assert(first.copied==size&&first.reused==0);
    assert(mesh.xyz.data()!=vertices.data()&&image.bytes.data()!=pixels.data());
    const auto pinnedMesh=mesh;const auto pinnedImage=image; // models pinned FINAL
    // A material edit, identical geometry and images in distinct caller arrays.
    auto v2=vertices;auto i2=indices;auto p2=pixels;
    Counters edit;
    auto mesh2=Mesh::capture(v2.data(),v2.size(),i2.data(),i2.size(),&mesh,edit);
    auto image2=Image::capture(1,1,1,p2.data(),p2.size(),&image,edit);
    assert(edit.copied==0&&edit.reused==size);
    assert(mesh2.xyz.data()==mesh.xyz.data()&&mesh2.triangles.data()==mesh.triangles.data());
    assert(image2.bytes.data()==image.bytes.data());
    // One bit of a position (signed zero), index order, and same-size image change.
    v2[0]=-0.0f;std::swap(i2[0],i2[1]);p2[0]=1;
    Counters change;
    auto mesh3=Mesh::capture(v2.data(),v2.size(),i2.data(),i2.size(),&mesh2,change);
    auto image3=Image::capture(1,1,1,p2.data(),p2.size(),&image2,change);
    assert(change.copied==size&&change.reused==0);
    assert(mesh3.xyz.data()!=mesh.xyz.data()&&mesh3.triangles.data()!=mesh.triangles.data());
    assert(image3.bytes.data()!=image.bytes.data());
    assert(!std::signbit(pinnedMesh.xyz.data()[0])&&pinnedMesh.triangles.data()[0]==0&&pinnedImage.bytes.data()[0]==0);
    // Reuse one buffer independently when only the other changes.
    Counters partial;
    auto mesh4=Mesh::capture(vertices.data(),vertices.size(),i2.data(),i2.size(),&mesh,partial);
    assert(partial.reused==vertices.size()*sizeof(float)&&partial.copied==indices.size()*sizeof(uint32_t));
    assert(mesh4.xyz.data()==mesh.xyz.data()&&mesh4.triangles.data()!=mesh.triangles.data());
    // Metadata change forces fresh image storage, even with the same bytes.
    Counters metadata;
    auto image4=Image::capture(2,1,1,pixels.data(),pixels.size(),&image,metadata);
    assert(metadata.reused==0&&metadata.copied==pixels.size()&&image4.bytes.data()!=image.bytes.data());
    // Invalid input cannot mutate previously published ownership.
    Counters invalid;
    try{(void)Buffer<uint8_t>::capture(nullptr,1,&image.bytes,invalid);assert(false);}catch(const std::invalid_argument&){}
    assert(invalid.copied==0&&invalid.reused==0);
    auto empty=Buffer<float>::capture(nullptr,0,&mesh.xyz,invalid);assert(empty.empty()&&empty.data()==nullptr);
    // Release all transient owners and caller buffers; the pinned job retains its bytes.
    mesh=Mesh{};mesh2=Mesh{};image=Image{};image2=Image{};vertices.fill(5);pixels.clear();
    assert(pinnedMesh.xyz.size()==9&&pinnedMesh.xyz.data()[3]==1&&pinnedImage.bytes.data()[0]==0);
    // Existing FINAL view must accept the new immutable image representation.
    const std::vector<Image> noImages;const std::vector<RwRasterMaterialInstanceV7> noMaps;
    const rw_final_texture_packet::View none(noImages,noMaps,0);assert(!none.get());
    const std::vector<Image> jobImages{pinnedImage};
    std::vector<RwRasterMaterialInstanceV7> jobMaps(1);
    for(auto& slot:jobMaps[0].slots)slot={UINT32_MAX,0,0};
    jobMaps[0].slots[0]={0,100,0};
    const rw_final_texture_packet::View job(jobImages,jobMaps,1);
    assert(job.get()&&job.get()->images[0].bytes==pinnedImage.bytes.data());
    assert(job.get()->maps[0].slots[0].repeat_mm==100.f);
    std::puts("S196 immutable scene payload: exact bytes, per-buffer sharing, descriptors, replacement, pinned lifetime PASS");
}
