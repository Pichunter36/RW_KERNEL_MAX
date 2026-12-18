#pragma once
// QA-only fixture. Reuses the exact S223 RELAY scene, owner rows and image.
// A second R8 source supplies exact endpoint 1.0 for scalar and physical IOR.
// Uniform reference and Dynamic variants have identical authored values.
namespace rw_s224_qa {
struct TypedBank {
 rw_relay_qa::Fixture& f;
 const rw_compiled_material::Request savedPacket;
 const rw_material_execution::Request savedExecution;
 const rw_material_execution::Slots savedSlot;
 const std::vector<uint8_t> savedIndexed;
 rw_typed_texture::Layout layout{};
 rw_typed_texture::TextureHeader header{};
 const std::array<uint8_t,1> pixel{{255}};
 const std::array<uint8_t,32> key{{3}};
 const std::array<uint8_t,32> hash{{0xa8,0x10,0x0a,0xe6,0xaa,0x19,0x40,0xd0,0xb6,0x63,0xbb,0x31,0xcd,0x46,0x61,0x42,0xeb,0xbd,0xbd,0x51,0x87,0x13,0x1b,0x92,0xd9,0x38,0x18,0x98,0x78,0x32,0xeb,0x89}};
 std::array<rw_compiled_material::Image,2> images{};
 std::array<rw_material_execution::Instruction,6> instructions{};
 std::array<rw_material_execution::Span,3> spans{{{0u,3u},{3u,1u},{4u,2u}}};
 std::array<uint32_t,2> sources{{0u,1u}};
 explicit TypedBank(rw_relay_qa::Fixture& fixture):f(fixture),savedPacket(f.packet),savedExecution(f.execution),savedSlot(f.slots[2]),savedIndexed(f.indexed){
  if(!rw_compiled_material::admit(f.packet)||f.packet.image_count!=1u||f.execution.program_count!=1u||!f.packet.indexed_size)throw std::runtime_error("CLOS224_VM_TYPED_FIXTURE");
  if(!rw_typed_texture::plan_layout(1,1,1,1ull<<20,1ull<<20,layout))throw std::runtime_error("CLOS224_VM_TYPED_LAYOUT");
  header={rw_typed_texture::carrier_version,sizeof(header),1,3,1,1,layout.count,0,layout.tight_bytes,{3}};
  images[0]=f.image;images[1]={{sizeof(rw_artifact_ffi::Request),rw_artifact_ffi::version,&header,layout.mips,layout.count,0,pixel.data(),pixel.size(),key.data(),hash.data(),1ull<<20,1ull<<20,1ull<<20,1ull<<20},4u,0u};
  std::copy(f.instructions.begin(),f.instructions.end(),instructions.begin());
  namespace ex=rw_material_execution;
  instructions[3]={{ex::sample,ex::scalar,ex::none,ex::none,ex::none,1u,0u,0u},{72.f,50.f,1.f,0.f,0.f,0.f,0.f,0.f}};
  instructions[4]=instructions[3];
  instructions[5]={{ex::physical_ior,ex::specular_ior,0u,ex::none,ex::none,ex::none,0u,0u},{1.0f,2.8f,0.f,0.f,0.f,0.f,0.f,0.f}};
 }
 // Dynamic IOR uses the scalar sample and typed terminal; no six-slot IOR.
 // D roughness stays in the admitted legacy projection until AD01/04 cutover.
 void bind(bool dynamicRough,bool highIor,bool dynamicIor){
  if(dynamicIor&&(!dynamicRough||!highIor))throw std::runtime_error("CLOS224_VM_TYPED_MODE");
  namespace pi=rw_property_index;
  f.indexed=savedIndexed;
  const auto set=[&](size_t w,uint32_t v){for(uint32_t b=0;b<4u;++b)f.indexed[4u*w+b]=uint8_t(v>>(8u*b));};
  const size_t records=8u+3u;
  const size_t uniformStart=records+4u*3u*pi::count;
  const uint32_t oldUniforms=pi::word(f.indexed.data(),4u);
  uint32_t nextUniform=oldUniforms;
  std::vector<uint8_t> extra;
  const auto uniform=[&](float v){uint32_t bits=0;std::memcpy(&bits,&v,4u);for(uint32_t x:{bits,0u,0u,0u})for(uint32_t b=0;b<4u;++b)extra.push_back(uint8_t(x>>(8u*b)));return nextUniform++;};
  const auto descriptor=[&](uint32_t semantic,uint32_t tag,uint32_t index){const size_t at=records+4u*(2u*pi::count+semantic);set(at+2u,tag);set(at+3u,index);};
  if(dynamicRough)descriptor(6u,3u,1u);else descriptor(6u,1u,uniform(1.0f));
  if(dynamicIor)descriptor(8u,3u,2u);else if(highIor)descriptor(8u,1u,uniform(2.8f));
  f.indexed.insert(f.indexed.begin()+ptrdiff_t(4u*(uniformStart+4u*oldUniforms)),extra.begin(),extra.end());
  set(4u,nextUniform);set(6u,dynamicIor?3u:dynamicRough?2u:1u);set(7u,dynamicRough?2u:1u);
  f.slots[2]=savedSlot;if(dynamicRough)f.slots[2].programs[2]=1u;
  f.execution={dynamicIor?6u:dynamicRough?4u:3u,dynamicIor?3u:dynamicRough?2u:1u,dynamicRough?2u:1u,3u,instructions.data(),spans.data(),f.slots.data(),sources.data()};
  f.packet=savedPacket;f.packet.execution=&f.execution;f.packet.images=images.data();f.packet.image_count=dynamicRough?2u:1u;f.packet.indexed=f.indexed.data();f.packet.indexed_size=f.indexed.size();
  if(!rw_compiled_material::admit(f.packet))throw std::runtime_error("CLOS224_VM_TYPED_ADMISSION");
 }
 ~TypedBank(){f.indexed=savedIndexed;f.execution=savedExecution;f.slots[2]=savedSlot;f.packet=savedPacket;f.packet.indexed=f.indexed.data();f.packet.indexed_size=f.indexed.size();}
 TypedBank(const TypedBank&)=delete;TypedBank& operator=(const TypedBank&)=delete;
};
}
