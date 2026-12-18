#include "../../engine/rw_kernel_gpu/contracts/texture/rw_compiled_material_packet_v1.h"
#include "../../engine/rw_kernel_gpu/runtime/dcomp/rw_owned_compiled_material.h"
#include <cassert>
#include <cstdio>
#include <limits>
using namespace rw_compiled_material;
using namespace rw_typed_texture;
// Independent double-precision directional GGX oracle. Compare the sampled
// VNDF reflection distribution with quadrature of the solid-angle PDF.
namespace aniso_oracle {
constexpr double pi=3.14159265358979323846;
struct V { double x,y,z; V operator+(V b)const{return{x+b.x,y+b.y,z+b.z};} V operator*(double k)const{return{x*k,y*k,z*k};} };
double dot(V a,V b){return a.x*b.x+a.y*b.y+a.z*b.z;}
V cross(V a,V b){return{a.y*b.z-a.z*b.y,a.z*b.x-a.x*b.z,a.x*b.y-a.y*b.x};}
V unit(V a){return a*(1/std::sqrt(dot(a,a)));}
struct A {double x,y;};
A axes(double r,double a){double q=1-a,x=r*r*std::sqrt(2/(1+q*q));return{std::max(.0016,x),std::max(.0016,q*x)};}
double d(V h,A a){double x=h.x/a.x,y=h.y/a.y,k=x*x+y*y+h.z*h.z;return h.z>0?1/(pi*a.x*a.y*k*k):0;}
double lambda(V w,A a){double x=w.x*a.x,y=w.y*a.y;return .5*(std::sqrt(1+(x*x+y*y)/(w.z*w.z))-1);}
double pdf(V v,V l,A a){V h=unit(v+l);return d(h,a)/(4*v.z*(1+lambda(v,a)));}
V sample(V v,A a,double u,double w){V vh=unit({a.x*v.x,a.y*v.y,v.z});double xy=vh.x*vh.x+vh.y*vh.y;
 V t=xy>1e-12?V{-vh.y/std::sqrt(xy),vh.x/std::sqrt(xy),0}:V{1,0,0};V b=cross(vh,t);
 double p=std::sqrt(u)*std::cos(2*pi*w),q=std::sqrt(u)*std::sin(2*pi*w),s=.5*(1+vh.z);q=(1-s)*std::sqrt(std::max(0.,1-p*p))+s*q;
 V nh=t*p+b*q+vh*std::sqrt(std::max(0.,1-p*p-q*q));V h=unit({a.x*nh.x,a.y*nh.y,std::max(0.,nh.z)});return h*(2*dot(v,h))+v*(-1);}
void run(){
 for(double r:{.04,.3,.65,1.})for(double a:{0.,.5,.9,1.}){A ab=axes(r,a);assert(ab.x>=ab.y&&ab.y>=.0016);assert(std::isfinite(d({0,0,1},ab)));if(a==0)assert(std::abs(ab.x-r*r)<1e-12&&ab.x==ab.y);}
 const V v=unit({.5,.23,.8}),h=unit({.4,.15,.9}),l=unit({.1,.7,.5});
 for(double strength:{0.,.5,.85}){const A a=axes(.72,strength);assert(std::abs(d(h,a)-d({-h.x,-h.y,h.z},a))<1e-12);assert(std::abs(d(h,a)-d({h.y,h.x,h.z},{a.y,a.x}))<1e-12);
  const auto brdf=[&](V x,V y){return d(unit(x+y),a)/(4*x.z*y.z*(1+lambda(x,a)+lambda(y,a)));};assert(std::abs(brdf(v,l)-brdf(l,v))<1e-12);
  double mass=0,mx=0,my=0,ndf=0;constexpr int nz=240,np=360;const double dw=2*pi/(nz*np);
  for(int iz=0;iz<nz;++iz){double z=(iz+.5)/nz,rr=std::sqrt(1-z*z);for(int ip=0;ip<np;++ip){double f=(ip+.5)*2*pi/np;V w{rr*std::cos(f),rr*std::sin(f),z};double q=pdf(v,w,a)*dw;mass+=q;mx+=q*w.x*w.x;my+=q*w.y*w.y;ndf+=d(w,a)*z*dw;}}
  assert(std::abs(ndf-1)<.012);double accepted=0,sx=0,sy=0;constexpr int count=160000;
  for(int i=0;i<count;++i){double u=(i+.5)/count,w=std::fmod((i+.5)*.6180339887498948482,1.);V dir=sample(v,a,u,w);assert(std::abs(dot(dir,dir)-1)<1e-10);if(dir.z<=0)continue;accepted+=1.;sx+=dir.x*dir.x;sy+=dir.y*dir.y;}
  assert(std::abs(accepted/count-mass)<.009);assert(std::abs(sx/count-mx)<.008);assert(std::abs(sy/count-my)<.008);
 }
 std::puts("[PASS] Directional GGX CPU oracle: endpoint widths, axis symmetry, reciprocity, NDF normalization and VNDF/PDF mass/moments (not HLSL execution)");
}
}
namespace layer_oracle {
double transmission(double v,double l,double c,double ior,double w){
 const auto ct=[&](double mu){return std::sqrt(std::max(1e-8,1-(1-mu*mu)/(ior*ior)));};
 return 1-w+w*std::pow(c,.5*(1/ct(v)+1/ct(l)));
}
double darkening(double e,double k,double w,double d){return 1-w*d+w*d*(1-k)/(1-e*k);}
void run(){
 for(double ior:{1.,1.5,3.})for(double c:{0.,.2,.7,1.})for(double w:{0.,.5,1.})for(double v:{.01,.5,1.})for(double l:{.01,.5,1.}){
  const double a=transmission(v,l,c,ior,w);assert(a>=0&&a<=1);assert(std::abs(a-transmission(l,v,c,ior,w))<1e-12);
  assert(a<=transmission(1,1,c,ior,w)+1e-12);if(w==0||c==1)assert(a==1);
  if(v==1&&l==1)assert(std::abs(a-(1-w+w*c))<1e-12);
 }
 for(double e:{0.,.5,1.})for(double k:{0.,.25,.95})for(double w:{0.,.5,1.})for(double d:{0.,.5,1.}){
  const double a=darkening(e,k,w,d);assert(a>=0&&a<=1+1e-12);if(e==1||w==0||d==0)assert(std::abs(a-1)<1e-12);
 }
 std::puts("[PASS] Coat transmission/darkening CPU oracle: reciprocity, bounded attenuation, normal incidence and neutral endpoints (not full White Furnace)");
}
}
int main(){
    aniso_oracle::run();layer_oracle::run();
    constexpr uint32_t test_formats[]={4,1,1,1,3,14},encodings[]={2,3,3,3,6,2},semantics[]={1,5,4,15,9,3};
    TextureHeader h[6]{};Layout l[6]{};uint8_t keys[6][32]{},hash[32]={9};
    std::vector<uint8_t> bytes[6];Image images[6]{};
    RwRasterMaterialInstanceV8 maps[2]{};uint64_t tight=0,copy=0;
    for(uint32_t i=0;i<6;++i){
        assert(plan_layout(test_formats[i],12,8,1ull<<20,1ull<<20,l[i]));
        h[i]={carrier_version,sizeof(TextureHeader),test_formats[i],encodings[i],12,8,l[i].count,0,l[i].tight_bytes,{1}};
        bytes[i].resize(static_cast<size_t>(l[i].tight_bytes));keys[i][0]=static_cast<uint8_t>(i+1);
        images[i]={{sizeof(rw_artifact_ffi::Request),rw_artifact_ffi::version,&h[i],l[i].mips,l[i].count,0,bytes[i].data(),l[i].tight_bytes,keys[i],hash,1ull<<20,1ull<<20,1ull<<20,1ull<<20},semantics[i],0};
        maps[0].slots[i]={{i,100.f,0u,0.5f,0.f,1.f,0.f,0.f,0.f,0u},50.f};
        maps[1].slots[i]=maps[0].slots[i];maps[1].slots[i].repeat_v_mm=200.f;
        tight+=l[i].tight_bytes;copy+=l[i].copy_bytes;
    }
    Request r{sizeof(Request),version,6,2,images,maps,tight,copy};assert(admit(r));
    unsigned rejected=0;
    for(uint32_t i=0;i<6;++i){
        auto& m=maps[0].slots[i];auto& n=maps[1].slots[i];const auto saved=m;const auto saved_n=n;
        for(uint32_t j=0;j<6;++j)if(j!=i){m.v7.image_index=j;assert(!admit(r));++rejected;m=saved;}
        m.v7.channel=1;assert(!admit(r));++rejected;m=saved;
        m.repeat_v_mm=0;assert(!admit(r));++rejected;m=saved;
        m.v7.factor=std::numeric_limits<float>::quiet_NaN();assert(!admit(r));++rejected;m=saved;
        m.v7.address_mode=3;assert(!admit(r));++rejected;m=saved;
        m.v7.sin_rotation=0.5f;assert(!admit(r));++rejected;m=saved;
        m.v7.offset_u=2.f;assert(!admit(r));++rejected;m=saved;
        m=rw_material_repeat_axes::gpu_disabled().slots[i];n=m;assert(!admit(r));++rejected;m=saved;n=saved_n;
        const auto semantic=images[i].semantic;images[i].semantic=99;assert(!admit(r));++rejected;images[i].semantic=semantic;
        h[i].encoding=99;assert(!admit(r));++rejected;h[i].encoding=encodings[i];
        images[i].reserved=1;assert(!admit(r));++rejected;images[i].reserved=0;
        const auto len=images[i].artifact.payload_len;images[i].artifact.payload_len=len-1;assert(!admit(r));++rejected;images[i].artifact.payload_len=len;
        assert(admit(r));
    }
    r.max_total_tight=tight-1;assert(!admit(r));++rejected;r.max_total_tight=tight;
    r.max_total_copy=copy-1;assert(!admit(r));++rejected;r.max_total_copy=copy;
    keys[1][0]=keys[0][0];assert(!admit(r));++rejected;keys[1][0]=2;
    r.abi=0x00020008u;assert(!admit(r));++rejected;r.abi=version;
    assert(admit(r));
    // Balanced normal uses the same slot record but requires the explicit XY tag.
    tight-=l[4].tight_bytes;copy-=l[4].copy_bytes;
    assert(plan_layout(12,12,8,1ull<<20,1ull<<20,l[4]));
    h[4]={carrier_version,sizeof(TextureHeader),12,7,12,8,l[4].count,0,l[4].tight_bytes,{1}};
    bytes[4].resize(size_t(l[4].tight_bytes));images[4].artifact.payload=bytes[4].data();images[4].artifact.payload_len=l[4].tight_bytes;images[4].artifact.mips=l[4].mips;images[4].artifact.count=l[4].count;
    r.max_total_tight=tight+l[4].tight_bytes;r.max_total_copy=copy+l[4].copy_bytes;
    assert(!admit(r));maps[0].slots[4].v7.channel=1;assert(!admit(r));maps[1].slots[4].v7.channel=1;assert(admit(r));
    // Exact dynamic source admission, shared program rows, and live projection.
    namespace ex=rw_material_execution;
    const auto empty=RwRasterMaterialMapV8{{UINT32_MAX,0.f,0u,1.f,0.f,1.f,0.f,0.f,0.f,0u},0.f};
    for(auto& row:maps){row.slots[0]=empty;row.slots[1]=empty;row.slots[5]=empty;}
    images[1].semantic=7u;
    ex::Instruction instructions[]={
        {{ex::sample,ex::color,ex::none,ex::none,ex::none,0u,0u,0u},{100.f,50.f,1.f,0.f,0.f,0.f,0.f,0.f}},
        {{ex::literal,ex::color,ex::none,ex::none,ex::none,ex::none,0u,0u},{0.f,1.f,0.f,0.f,0.f,0.f,0.f,0.f}},
        {{ex::sample,ex::mask,ex::none,ex::none,ex::none,1u,1u,0u},{200.f,300.f,1.f,0.f,0.f,0.f,0.f,0.f}},
        {{ex::blend,ex::color,0u,1u,2u,ex::none,0u,0u},{}},
        {{ex::sample,ex::color,ex::none,ex::none,ex::none,2u,2u,0u},{100.f,100.f,1.f,0.f,0.f,0.f,0.f,0.f}}
    };
    ex::Span spans[]={{0u,4u},{4u,1u}};ex::Slots rows[]={ex::disabled(),ex::disabled()};
    for(auto& row:rows){row.programs[0]=0u;row.programs[5]=1u;}
    uint32_t indices[]={0u,1u,5u};ex::Request dynamic{5u,2u,3u,2u,instructions,spans,rows,indices};r.execution=&dynamic;
    assert(admit(r));assert(has_maps(r,0));
    const auto words=ex::gpu_words(&dynamic);assert(words.size()==4u+12u+4u+80u&&words[0]==2u&&words[4]==0u&&words[9]==1u);
    auto snapshot=rw_owned_compiled_material::Snapshot::capture(r);
    rw_owned_compiled_material::View full(snapshot.get()),live(snapshot.get(),false);
    assert(full.get()->image_count==6u&&full.get()->execution->program_count==2u);
    assert(live.get()->image_count==4u&&live.get()->execution->program_count==1u&&live.get()->execution->source_count==2u&&live.get()->execution->slots[0].programs[5]==ex::none);
    indices[1]=0u;assert(!admit(r));indices[1]=1u;
    images[1].semantic=5u;assert(!admit(r));images[1].semantic=7u;
    rows[0].programs[4]=0u;assert(!admit(r));rows[0].programs[4]=ex::none;
    rows[0].programs[2]=0u;assert(!admit(r));rows[0].programs[2]=ex::none;
    maps[0].slots[0]={{0u,100.f,0u,1.f,0.f,1.f,0.f,0.f,0.f,0u},100.f};assert(!admit(r));maps[0].slots[0]=empty;
    instructions[3].meta[4]=0u;assert(!admit(r));instructions[3].meta[4]=2u;assert(admit(r));
    std::printf("[PASS] Dynamic compiled packet and immutable full/live projection\n");
    // Target-neutral bank with additional physical semantic roots; no V8 arrays.
    Image generic_images[]={images[2],images[0],images[3]};
    generic_images[0].semantic=13u;generic_images[1].semantic=2u;
    namespace pi=rw_property_index;
    std::vector<uint8_t> wire;
    const auto put=[&](uint32_t v){for(uint32_t k=0;k<4u;++k)wire.push_back(uint8_t(v>>(8u*k)));};
    const auto bits=[](float v){uint32_t n;std::memcpy(&n,&v,4);return n;};
    for(uint32_t v:{pi::abi,pi::count,2u,1u,3u,2u,1u,3u,0u,0u})put(v);
    for(uint32_t id=0;id<pi::count;++id){uint32_t tag=1u,index=(id==8u||id==15u||id==25u||id==34u)?1u:0u;
        if(id==pi::normal_ts)index=2u;
        if(pi::context(id)!=pi::none){tag=4u;index=pi::context(id);}
        if(id==0u||id==28u){tag=2u;index=id==0u?0u:1u;}
        if(id==23u||id==35u){tag=3u;index=0u;}
        for(uint32_t v:{id,pi::kinds[id],tag,index})put(v);}
    for(float v:{0.f,0.f,0.f,0.f,1.f,0.f,0.f,0.f,0.f,0.f,1.f,0.f})put(bits(v));
    for(uint32_t i=0;i<2;++i)for(uint32_t v:{i,bits(100.f),0u,bits(1.f),0u,bits(1.f),0u,0u,0u,0u,bits(50.f)})put(v);
    ex::Instruction op{{ex::sample,ex::scalar,ex::none,ex::none,ex::none,0u,0u,0u},{100.f,50.f,1.f,0.f,0.f,0.f,0.f,0.f}};
    ex::Span span{0u,1u};uint32_t source=2u;ex::Request bank{1u,1u,1u,2u,&op,&span,nullptr,&source};
    Request generic{sizeof(Request),version,3u,2u,generic_images,nullptr,1ull<<20,1ull<<20};
    generic.execution=&bank;generic.indexed=wire.data();generic.indexed_size=wire.size();
    assert(admit_indexed_bank(generic));assert(!admit(generic));
    generic_images[0].semantic=4u;assert(!admit_indexed_bank(generic));generic_images[0].semantic=13u;
    generic_images[1].semantic=1u;assert(!admit_indexed_bank(generic));generic_images[1].semantic=2u;
    op.meta[1]=ex::color;assert(!admit_indexed_bank(generic));op.meta[1]=ex::scalar;
    source=1u;assert(!admit_indexed_bank(generic));source=2u;
    span.count=2u;assert(!admit_indexed_bank(generic));span.count=1u;
    bank.record_count=UINT32_MAX;assert(!admit_indexed_bank(generic));bank.record_count=1u;
    assert(admit_indexed_bank(generic));
    std::printf("[PASS] Canonical resource bank, exact roles/types and six rejection cases\n");
    // Base Weight only: canonical resource never appears in a V8 owner row.
    Image weight_image=generic_images[0];
    const auto weight_wire=[&](bool dynamic_weight,bool mixed,uint32_t semantic){
        wire.clear();
        for(uint32_t v:{pi::abi,pi::count,2u,1u,3u,dynamic_weight?0u:1u,dynamic_weight?1u:0u,1u,0u,mixed?pi::none:0u})put(v);
        for(uint32_t id=0;id<pi::count;++id){uint32_t tag=1u,index=(id==8u||id==15u||id==25u||id==34u)?1u:0u;
            if(id==pi::normal_ts)index=2u;
            if(pi::context(id)!=pi::none){tag=4u;index=pi::context(id);}
            if((semantic==22u||semantic==23u||semantic==24u||semantic==26u)&&id==21u)index=1u;
            if(id==semantic){tag=dynamic_weight?3u:2u;index=0u;}
            for(uint32_t v:{id,pi::kinds[id],tag,index})put(v);}
        for(float v:{0.f,0.f,0.f,0.f,1.f,0.f,0.f,0.f,0.f,0.f,1.f,0.f})put(bits(v));
        if(!dynamic_weight)for(uint32_t v:{0u,bits(100.f),0u,bits(1.f),0u,bits(1.f),0u,0u,0u,0u,bits(50.f)})put(v);
    };
    RwRasterMaterialInstanceV8 empty_maps[]={rw_material_repeat_axes::gpu_disabled(),rw_material_repeat_axes::gpu_disabled()};
    ex::Slots empty_slots[]={ex::disabled(),ex::disabled()};
    source=0u;bank.slots=nullptr;
    for(uint32_t semantic:{0u,3u,4u,5u,7u,22u,23u,24u,26u})for(bool dyn:{false,true})for(bool mixed:{false,true}){
        weight_image=(semantic==5u||semantic==22u)?generic_images[1]:generic_images[0];
        weight_image.semantic=(semantic==5u||semantic==22u)?2u:(!dyn&&(semantic==7u||semantic==24u)?18u:(semantic==23u&&!dyn?16u:13u));
        op.meta[1]=(semantic==5u||semantic==22u)?ex::color:ex::scalar;
        weight_wire(dyn,mixed,semantic);bank.slots=mixed?empty_slots:nullptr;
        Request weight{sizeof(Request),version,1u,2u,&weight_image,mixed?empty_maps:nullptr,1ull<<20,1ull<<20};
        weight.execution=dyn?&bank:nullptr;weight.indexed=wire.data();weight.indexed_size=wire.size();
        HostIngress ingress(&weight);assert(admit(*ingress.get()));
        auto weight_snapshot=rw_owned_compiled_material::Snapshot::capture(*ingress.get());
        rw_owned_compiled_material::View weight_full(weight_snapshot.get()),weight_live(weight_snapshot.get(),false);
        assert(weight_full.get()->image_count==1u&&weight_live.get()->image_count==((semantic==22u||semantic==23u||semantic==24u||semantic==26u)?0u:1u));
        assert(bool(weight_live.get()->execution)==(dyn&&semantic!=22u&&semantic!=23u&&semantic!=24u&&semantic!=26u));
        weight_image.semantic=4u;
        if(!dyn){bool failed=false;try{HostIngress invalid(&weight);}catch(const std::runtime_error&){failed=true;}assert(failed);}
        weight_image.semantic=13u;
    }
    std::printf("[PASS] Base Weight / Diffuse Roughness / Specular Weight and Color / Coat Roughness / Specular and Coat Anisotropy / Coat Color and Darkening independent Fixed/Dynamic resources, canonical/mixed ingress and full/reduced projection\n");
    // Real 4K layout budget, not an actual 4K payload or GPU upload.
    Layout rgba{},scalar{};assert(plan_layout(4,4096,4096,96ull<<20,100ull<<20,rgba));assert(plan_layout(1,4096,4096,96ull<<20,100ull<<20,scalar));
    assert(rgba.tight_bytes==89478484ull&&scalar.tight_bytes==22369621ull);
    assert(3*rgba.tight_bytes+3*scalar.tight_bytes<512ull*1024*1024);
    std::printf("[PASS] TA.2c six-slot / two-instance typed packet, %u rejection cases, 4K layout budget\n",rejected);
}
