#include "../../engine/rw_kernel_gpu/backends/shared/rw_ggx_multiple_scatter_reference.h"
#include "../../engine/rw_kernel_gpu/backends/shared/rw_ggx_ms_albedo_fit.hlsli"
#include "../../engine/rw_kernel_gpu/backends/shared/rw_ggx_ms_surface_moments.hlsli"
#include "../../engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_final_width_qa.h"
#include "../../engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_final_ggx_ms_qa.h"
#include "../../engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_relay_material_qa.h"
#include "../../engine/rw_kernel_gpu/backends/rt_beauty/rt6_quality_policy.h"
#include "../../engine/rw_kernel_gpu/backends/shared/rw_fuzz_core.hlsli"
#include "../../engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_optical_scene_qa.h"
#include "../../engine/rw_kernel_gpu/runtime/dcomp/rw_optical_scene_policy.h"
#include "../../engine/rw_kernel_gpu/backends/shared/rw_optical_event_wire.hlsli"
#include <cassert>
#include <cstdio>
using namespace rw_ggx_ms_reference;
// Independent double precision angular quadrature (not the table's VNDF
// estimator). Check the existing single-scatter NDF and Smith formula as well
// as the additive compensation. Endpoints and reciprocity are separate gates.
static double single_reference(double nv,double nl,double phi,double alpha,double f0){
    const double vx=std::sqrt(1.-nv*nv),lx=std::sqrt(1.-nl*nl)*std::cos(phi),ly=std::sqrt(1.-nl*nl)*std::sin(phi);
    const double norm=std::sqrt((vx+lx)*(vx+lx)+ly*ly+(nv+nl)*(nv+nl));
    const double hz=(nv+nl)/norm,vh=(vx*(vx+lx)+nv*(nv+nl))/norm;
    const double a2=alpha*alpha,den=1.+(a2-1.)*hz*hz;
    const double d=a2/(pi*den*den);
    const auto g=[&](double mu){return .5*(std::sqrt(1.+a2*(1.-mu*mu)/(mu*mu))-1.);};
    return (f0+(1.-f0)*std::pow(1.-vh,5))*d/(4.*nv*nl*(1.+g(nv)+g(nl)));
}
static void verify_layer_and_sss(){
 double energy=0.,white=0.,series=0.;unsigned cases=0;
 for(float a:{.0016f,.09f,.2f,.64f,1.f})for(float f0:{.04f,.1111111f,.25f}){
  const auto moments=rwMsSurfaceMoments(a,0.f,.5f,.5f,0.f,0.f);
  const float ravg=rwMsDielectricR(f0,moments.avg.e,moments.avg.q,moments.avg.e);
  std::array<double,512> r{};double integ=0.;
  for(unsigned j=0;j<r.size();++j){const float mu=(j+.5f)/float(r.size());const auto m=rwMsSurfaceMoments(a,0.f,mu,mu,0.f,0.f);r[j]=rwMsDielectricR(f0,m.v.e,m.v.q,m.avg.e);integ+=r[j]*2.*mu/r.size();}
  for(float rho:{.2f,.6f,1.f})for(float tint:{0.f,.3f,.7f,1.f})for(float cov:{.65f,1.f})for(float nv:{.08f,.48f,.9f}){
   const auto m=rwMsSurfaceMoments(a,0.f,nv,nv,0.f,0.f);const double rv=rwMsDielectricR(f0,m.v.e,m.v.q,m.avg.e);
   const double ior=(1.+std::sqrt(f0))/(1.-std::sqrt(f0));const auto ct=[&](double mu){return std::sqrt(1.-(1.-mu*mu)/(ior*ior));};
   const float rt=float(std::pow(tint,1./ct(0.)));const double gain=rwMsLayerReturnFactor(rho,ravg,rt);
   double sum=1.,term=1.;for(unsigned k=0;k<64u;++k){term*=double(rho)*ravg*rt;sum+=term;}
   series=std::max(series,std::abs(gain-sum));double ret=0.;
   for(unsigned j=0;j<r.size();++j){const double nl=(j+.5)/r.size();ret+=(1.-r[j])*std::pow(tint,.5*(1./ct(nv)+1./ct(nl)))*2.*nl/r.size();}
   const double reflected=(1.-cov)*rho+cov*(rv+rho*(1.-rv)*ret*gain);energy=std::max(energy,reflected-1.);
   if(rho==1.f&&tint==1.f)white=std::max(white,std::abs(reflected-1.));
   ++cases;
  }
  assert(std::abs(integ-ravg)<.003);
 }
 assert(cases==1080u&&energy<.006&&white<.006&&series<2.e-6);
 namespace oq=rw_optical_qa;namespace os=rw_optical_scene;
 auto row=oq::surface(1.f,0.f,0.f,0.f,.5f);row.header[1]|=8u;row.values[3][0]=.8f;
 RwRasterBeautyMaterialV1 legacy{};legacy.opacity=1.f;legacy.roughness=.5f;oq::IndexedFixture wire(&row,&legacy,1u);
 const auto got=os::decode(os::indexed_row(row,&wire.packet,0u));assert(got.mixed&&got.subsurface==.5f&&got.diffuseRoughness==.8f&&got.ior==1.f);
 for(unsigned c=0;c<3u;++c)assert(got.sssS[c]>0.f&&std::abs(got.sssS[c]+got.sssA[c]-1.f/(row.values[18][0]*row.values[19][c]))<1.e-6f);
 for(unsigned id:{8u,6u,9u,36u,35u}){auto bad=row;bad.values[id][0]=id==8u?1.5f:id==36u?1.f:id==6u?.02f:.2f;bool rejected=false;try{(void)os::decode(bad);}catch(const std::exception&){rejected=true;}assert(rejected);}
 const RwRasterMeshV1 cube{oq::xyz,8,oq::indices,36};RwRasterInstanceV1 instances[2]{};
 for(auto& inst:instances)for(unsigned j=0;j<4u;++j)inst.model_column_major[5u*j]=1.f;
 instances[1].model_column_major[12]=10.f;
 RwRasterDrawRequestV1 draw{};draw.meshes=&cube;draw.instances=instances;draw.instance_count=2u;
 RwRasterBeautyMaterialV1 owners[2]{legacy,legacy};RwRasterEmissionColorV1 emissions[2]{};
 rw_regional_material_plan::InstanceRow rows[]={{0,12,0,1,0,0},{0,12,1,1,0,0}};
 rw_regional_material_plan::Span spans[]={{0,12,0},{0,12,1}};
 RwPbrUniformRowV1 optical[]={row,oq::glass(1.f,0.f,false)};
 RwRasterRegionalV3 source={{{sizeof(source),RW_RASTER_REGIONAL_ABI_V3,2,2,2,0,rows,spans,owners},emissions},optical};
 os::validate(source.v2,draw);optical[1]=oq::glass(1.5f,0.f,false);
 bool badSurrounding=false;try{os::validate(source.v2,draw);}catch(const std::exception& ex){badSurrounding=std::string(ex.what())=="RW_PBR_SCENE_MATCHED_SSS_SURROUNDING_IOR";}assert(badSurrounding);
 assert(!os::final_sss_scope(&source.v2,nullptr));
 optical[1]=oq::coverage(0.f);os::validate(source.v2,draw);
 oq::IndexedFixture pinned(optical,owners,2u);assert(os::final_sss_scope(&source.v2,&pinned.packet));assert(os::final_sss_scope(&source.v2,nullptr));
 pinned.set(0u,3u,.1f);assert(!os::final_sss_scope(&source.v2,&pinned.packet));pinned.set(0u,3u,.8f);assert(os::final_sss_scope(&source.v2,&pinned.packet));
 optical[0]=oq::subsurface(1.f,0.f,2.f,.5f,.5f,.5f);assert(os::final_sss_scope(&source.v2,nullptr));
 optical[0]=oq::subsurface(1.5f,0.f,2.f,.5f,.5f,.5f);assert(!os::final_sss_scope(&source.v2,nullptr));
 optical[0]=oq::subsurface(1.f,.4f,2.f,.5f,.5f,.5f);assert(!os::final_sss_scope(&source.v2,nullptr));
 optical[0]=row;optical[1]=oq::coverage(.5f);assert(!os::final_sss_scope(&source.v2,nullptr));
 optical[1]={};optical[1].header[0]=0x10001u;assert(!os::final_sss_scope(&source.v2,nullptr));
 optical[1]=oq::coverage(0.f);spans[0].owner_index=1u;assert(!os::final_sss_scope(&source.v2,nullptr));
 spans[0].owner_index=0u;spans[1].owner_index=2u;assert(!os::final_sss_scope(&source.v2,nullptr));spans[1].owner_index=1u;
 assert(os::final_sss_scope(&source.v2,nullptr));
 optical[1]=oq::glass(1.f,0.f,false,.5f,.75f,1.f);os::validate(source.v2,draw);
 oq::IndexedFixture mixedGlass(optical,owners,2u);assert(!os::final_sss_scope(&source.v2,&mixedGlass.packet)&&os::final_optical_scope(&source.v2,&mixedGlass.packet));
 optical[1]=oq::surface(1.f,0.f,0.f,0.f,0.f);optical[1].values[4][0]=0.f;os::validate(source.v2,draw);
 oq::IndexedFixture mixedReflector(optical,owners,2u);assert(os::final_optical_scope(&source.v2,&mixedReflector.packet));
 mixedReflector.set(1u,4u,1.f);assert(!os::final_optical_scope(&source.v2,&mixedReflector.packet));
 optical[1]=oq::glass(1.5f,0.f,false);assert(!os::final_optical_scope(&source.v2,nullptr));
 optical[1]=oq::coverage(.5f);assert(!os::final_optical_scope(&source.v2,nullptr));
 optical[1]={};optical[1].header[0]=0x10001u;assert(os::final_optical_scope(&source.v2,nullptr)&&os::final_has_ordinary(&source.v2));
 oq::IndexedFixture mixedOrdinary(optical,owners,2u);assert(os::final_optical_scope(&source.v2,&mixedOrdinary.packet));
 mixedOrdinary.set(1u,16u,.5f);assert(!os::final_optical_scope(&source.v2,&mixedOrdinary.packet));
 spans[0].owner_index=1u;assert(!os::final_optical_scope(&source.v2,nullptr));spans[0].owner_index=0u;
 unsigned mixedCases=0;for(float ior:{1.f,1.5f,2.f,3.f})for(float rough:{.04f,.4f,1.f})for(float w:{.01f,.25f,.5f,.75f,.99f,1.f}){
  auto finite=oq::surface(ior,rough,0.f,0.f,w);finite.header[1]|=8u;finite.values[3][0]=.6f;optical[0]=finite;
  oq::IndexedFixture f(optical,owners,2u);assert(os::decode(finite).subsurface==w&&os::final_optical_scope(&source.v2,&f.packet));++mixedCases;
  auto bad=finite;bad.values[6][0]=.02f;bool denied=false;try{(void)os::decode(bad);}catch(const std::exception&){denied=true;}assert(denied);
 }
 // Cross-check the canonical public API's new .2 roughness column against
 // native decode and the exact indexed owner selector. Retain all 72 WB46
 // cases above and their original receipt; this is additional evidence.
 unsigned recoveryCases=0;
 for(float ior:{1.f,1.5f,2.f,3.f})for(float rough:{.04f,.2f,.4f,1.f})for(float w:{.01f,.25f,.5f,.75f,.99f,1.f}){
  auto finite=oq::surface(ior,rough,0.f,0.f,w);finite.header[1]|=8u;finite.values[3][0]=.8f;
  optical[0]=finite;oq::IndexedFixture f(optical,owners,2u);
  const auto decoded=os::decode(os::indexed_row(finite,&f.packet,0u));
  assert(decoded.ior==ior&&decoded.roughness==rough&&decoded.subsurface==w&&decoded.diffuseRoughness==.8f);
  assert(os::final_optical_scope(&source.v2,&f.packet)&&!os::final_sss_scope(&source.v2,&f.packet));
  ++recoveryCases;
  auto below=finite;below.values[6][0]=.02f;bool denied=false;try{(void)os::decode(below);}catch(const std::exception&){denied=true;}assert(denied);
 }
 assert(recoveryCases==96u);
 auto finite=oq::surface(1.5f,.2f,0.f,0.f,.5f);finite.header[1]|=8u;finite.values[3][0]=.8f;
 for(unsigned id:{6u,4u,5u,2u,9u,35u,36u}){
  auto bad=finite;bad.values[id][0]=id==6u?0.f:id==36u?1.f:id==5u?.8f:id==4u||id==35u?.5f:.2f;
  bool denied=false;try{(void)os::decode(bad);}catch(const std::exception&){denied=true;}assert(denied);
 }
 std::printf("[PASS] WB46_SSS_ADMISSION_RECOVERY; finite=%u; narrow selector retained; negative profiles rejected\n",recoveryCases);
 optical[0]=row;
 unsigned wireCases=0;for(uint32_t i:{0u,1u,19999u})for(uint32_t r:{1u,65535u,105535u,262143u})for(uint32_t shade=0;shade<1048576u;shade+=1021u){
  const uint32_t meta=rwOptEventMeta(r,shade),depth=rwOptEventDepth(i,shade);const float packed=float(meta);
  assert(uint32_t(packed)==meta&&rwOptEventRow(uint32_t(packed))==r&&(depth&65535u)==i&&(depth&0x01000000u)&&rwOptEventHasShade(depth)&&rwOptEventShade(uint32_t(packed),depth)==shade);++wireCases;
 }
 std::printf("[PASS] CLOS_I4_PRODUCTION_SSS_SCOPE; mixed=%u normal_wire=%u; ordinary indexed owners and active optics negatives\n",mixedCases,wireCases);
 optical[1]=oq::coverage(0.f);assert(os::final_optical_scope(&source.v2,nullptr));
 std::puts("[PASS] CLOS_I4_FINAL_MIXED_OPTICAL_SCOPE; matched transmission and explicit event reflector; exact indexed and negative profiles");
 std::puts("[PASS] CLOS_I4_FINAL_SSS_NATIVE_SCOPE; pinned indexed rows, referenced owner subset, coverage and interface negatives");
 wire.set(0u,3u,.1f);bool rejected=false;try{(void)os::indexed_row(row,&wire.packet,0u);}catch(const std::exception&){rejected=true;}assert(rejected);
 std::printf("[PASS] CLOS_I4_LAYER_SSS_REFERENCE; cases=%u energy_excess=%g white_error=%g series_error=%g; indexed SSS matched admission and negatives\n",cases,energy,white,series);
}
static void verify_fuzz(){
 namespace fq=rw_final_fuzz_qa;double error=0.,under=0.,energy=0.,reciprocity=0.,sample=0.;unsigned cases=0;
 for(float r:{.005f,.008f,.019f,.05f,.09f,.18f,.31f,.5f,.77f,1.f})for(float nv:{.0001f,.005f,.02f,.08f,.21f,.48f,.78f,1.f}){
  const double truth=fq::moment(r,rwFuzzScale(r),nv,256u);error=std::max(error,std::abs(truth-rwFuzzDirectional(r,nv)));under=std::max(under,truth-rwFuzzUpper(r,nv));
  double integ=0.,cosine=0.;constexpr unsigned n=160u;
  for(unsigned i=0;i<n;++i)for(unsigned j=0;j<n;++j){const double u=(i+.5)/n,phi=2.*fq::pi*(j+.5)/n;
    const auto eval=[&](double l){const double h=(nv+l)/std::sqrt(std::max(1.e-20,2.*(1.+nv*l+std::sqrt((1.-nv*nv)*(1.-l*l))*std::cos(phi))));const float f=rwFuzzBrdf(r,nv,float(l),float(h));const float back=rwFuzzBrdf(r,float(l),nv,float(h));reciprocity=std::max(reciprocity,std::abs(double(f)-back)/(1.+f));return double(rwFuzzTransmission(r,.7f,nv,float(l)))/fq::pi+.7*f;};
    integ+=eval(u*u)*u*u*2.*u*2.*fq::pi/(n*n);
    // Reparameterized quadrature of the existing cosine proposal: xi=u^6.
    // Resolve the narrow grazing lobe without claiming low Monte Carlo variance.
    cosine+=eval(u*u*u)*6.*u*u*u*u*u*fq::pi/(n*n);
  }
  energy=std::max(energy,integ-1.);sample=std::max(sample,std::abs(cosine-integ));++cases;
 }
 std::printf("[FUZZ REFERENCE] cases=%u directional=%g upper_shortfall=%g energy_excess=%g reciprocity=%g cosine_consistency=%g\n",cases,error,under,energy,reciprocity,sample);std::fflush(stdout);
 assert(error<.009&&under<.0002&&energy<.006&&reciprocity<2.e-5&&sample<.025);
 RwRasterBeautyMaterialV1 m{};m.opacity=1.f;m.roughness=.85f;for(auto& x:m.base_color_linear)x=.4f;
 for(uint32_t rate=0;rate<3;++rate){rw_relay_qa::IndexedReflectionFixture f(m,true);f.bind_fuzz(.6f,{.8f,.25f,.1f},.5f,rate);assert(rw_compiled_material::admit(f.packet));rw_compiled_material::OwnerProjection p;assert(rw_compiled_material::project_indexed_owner(f.bytes.data(),f.bytes.size(),0u,rate==2u,p,true)==rw_compiled_material::OwnerProjectionState::unsupported);}
 std::printf("[PASS] CLOS_I4_FUZZ_REFERENCE; cases=%u directional=%g upper_shortfall=%g energy_excess=%g reciprocity=%g cosine_consistency=%g; U/F/D exact packet admission, GAS rejected\n",cases,error,under,energy,reciprocity,sample);
 // Independent off-grid directional holdout, including the grazing transition.
 // Exact previous scale formula is retained within a separate tight tolerance.
 double maxScale=0.,maxFit=0.,upperShortfall=0.;unsigned held=0u;
 for(unsigned i=0u;i<19u;++i){const float rough=float(.005*std::pow(200.,(i+.37)/19.));
  maxScale=std::max(maxScale,std::abs(double(rwFuzzScale(rough))-fq::scale(rough)));
  for(unsigned j=0u;j<17u;++j){const double u=(j+.29)/17.;const float nv=float(u*u);
   const double truth=fq::moment(rough,rwFuzzScale(rough),nv,192u);maxFit=std::max(maxFit,std::abs(truth-rwFuzzDirectional(rough,nv)));upperShortfall=std::max(upperShortfall,truth-rwFuzzUpper(rough,nv));++held;
  }
 }
 std::printf("[FUZZ COMPACT FIT] held=%u scale=%g directional=%g upper_shortfall=%g\n",held,maxScale,maxFit,upperShortfall);std::fflush(stdout);
 assert(held==323u&&maxScale<.0002&&maxFit<.009&&upperShortfall<.0002);
 std::printf("[PASS] CLOS_I4_FUZZ_COMPACT_FIT; held=%u scale=%g directional=%g upper_shortfall=%g\n",held,maxScale,maxFit,upperShortfall);

}
static void verify_width_extension(){namespace wq=rw_final_width_qa;double e=0,q=0,avg=0,energy=0,qavg=0;unsigned cases=0;
for(float a:{.0016f,.003f,.009f,.02f,.045f,.09f,.16f,.199f,.2f,.37f,.64f,1.f})for(float s:{0.f,.17f,.43f,.6f})if(rwMsWidthEligible(a,s)){
 const unsigned p=s>0.f?16:1;double ia=0,iq=0;const unsigned n=256;
 for(unsigned i=0;i<n;++i)for(unsigned j=0;j<p;++j){float t=(i+.5f)/n,mu=t*t,az=std::cos(2.f*float(wq::pi)*(j+.5f)/p);const auto m=rwMsSurfaceMoments(a,s,mu,mu,az,az);ia+=4.*t*t*t*(1.-m.v.e)/(n*p);iq+=4.*t*t*t*m.v.q/(n*p);}
 for(float mu:{.001f,.01f,.025f,.05f,.12f,.25f,.48507125f,.75f,1.f})for(float phi:{0.f,.37f,1.3f}){
 const float az=std::cos(2.f*phi);const auto m=rwMsSurfaceMoments(a,s,mu,mu,az,az);auto ref=wq::reference_moments(a,s,wq::direction(mu,phi),256u);e=std::max(e,std::abs(m.v.e-ref.e));q=std::max(q,std::abs(m.v.q-ref.q));avg=std::max(avg,std::abs(ia/(1.-m.avg.e)-1.));energy=std::max(energy,std::abs(ref.e+(1.-m.v.e)*ia/(1.-m.avg.e)-1.));qavg=std::max(qavg,std::abs(iq-m.avg.q));++cases;
 }
}

    assert(cases==648u&&e<.004&&q<.003&&avg<.003&&qavg<.002&&energy<.006);
    // Finite-width endpoint and unsupported strength/width are explicit.
    assert(rwMsWidthEligible(.0016f,0.f)&&rwMsWidthEligible(1.f,.6f));
    assert(!rwMsWidthEligible(.0015f,0.f)&&!rwMsWidthEligible(.09f,.1f)&&!rwMsWidthEligible(.5f,.6001f));
    // Smooth seam to the already hardware-qualified broad fit, including
    // grazing direction and both average moments.
    double seam=0.;for(unsigned i=1;i<=128u;++i){const float mu=float(i)/128.f;const auto a=rwMsmSmoothMoments(.2f,mu,mu),b=rwMsSurfaceMoments(.2f,0.f,mu,mu,0.f,0.f);
        seam=std::max({seam,std::abs(double(a.v.e)-b.v.e),std::abs(double(a.v.q)-b.v.q),std::abs(double(a.avg.e)-b.avg.e),std::abs(double(a.avg.q)-b.avg.q)});}
    assert(seam<.002);
    // Actual existing FP32 VNDF proposal and marginal PDF against an
    // independent FP64 single-scatter integral. Broad residual sampled by
    // the existing cosine branch, including explicit null outcomes.
    double mix=0.,reciprocity=0.;unsigned mixes=0;
    for(float a:{.0016f,.02f,.09f,.19f,.35f,.7f,1.f})for(float strength:{0.f,.6f})if(rwMsWidthEligible(a,strength)){
        const auto axes=wq::axes(a,strength);const float ax=float(axes.ax),ay=float(axes.ay);
        for(float mu:{.08f,.48507125f,.9f}){
            const auto v=rw_ggx_ms_reference::direction(mu,.37f);const float azv=std::cos(.74f);
            const auto eval=[&](RW_OpaqueVec3 vi,RW_OpaqueVec3 li){
                const auto az=[](RW_OpaqueVec3 w){const float x=w.x*w.x,y=w.y*w.y;return x+y>1.e-12f?(x-y)/(x+y):0.f;};
                const auto m=rwMsSurfaceMoments(a,strength,vi.z,li.z,az(vi),az(li));
                const auto h=rwOpaqueNormalize(rwOpaqueVec(vi.x+li.x,vi.y+li.y,vi.z+li.z));
                const auto lmb=[&](RW_OpaqueVec3 w){return rwOpaqueDirectionalLambda(w.x,w.y,w.z,ax,ay);};
                const auto mf=rwOpaqueMicrofacetResponse(vi.z,li.z,rwOpaqueDirectionalD(h.x,h.y,h.z,ax,ay),lmb(vi),lmb(li));
                return std::array<float,2>{mf.factor+rwMsBrdf(m.v.e,m.l.e,m.avg.e,1.f),rwOpaqueMixturePdf(li.z/float(wq::pi),mf.pdf,0.f,.86f,0.f)};
            };
            double estimate=0.;constexpr unsigned n=96u;
            for(unsigned i=0;i<n;++i)for(unsigned j=0;j<n;++j){const float u=(i+.5f)/n,w=(j+.5f)/n;
                for(unsigned k=0;k<2;++k){const auto l=k?rw_ggx_ms_reference::reflect(v,rwOpaqueVisibleNormal(v.x,v.y,v.z,ax,ay,u,w)):rw_ggx_ms_reference::direction(std::sqrt(1.f-u),float(2.*wq::pi)*w);
                    if(l.z<=1.e-5f)continue;
                    const auto f=eval(v,l),rev=eval(l,v);
                    assert(f[0]>=0.f&&f[1]>0.f&&std::isfinite(f[0])&&std::isfinite(f[1]));
                    reciprocity=std::max(reciprocity,std::abs(double(f[0])-rev[0])/(1.+f[0]));
                    estimate+=double(f[0])*l.z/f[1]*(k?.86:.14)/(n*n);
                }
            }
            const auto m=rwMsSurfaceMoments(a,strength,mu,mu,azv,azv);const auto ref=wq::reference_moments(a,strength,wq::direction(mu,.37),256u);
            const double expected=ref.e+(1.-m.v.e);mix=std::max(mix,std::abs(estimate-expected));++mixes;
        }
    }
    assert(mixes==30u&&mix<.012&&reciprocity<.001);
    RwRasterBeautyMaterialV1 mat{};mat.opacity=1.f;mat.roughness=77.f/255.f;mat.metallic=.5f;mat.base_color_linear[0]=.2f;mat.base_color_linear[1]=.6f;mat.base_color_linear[2]=.9f;
    for(bool dynamic:{false,true}){rw_relay_qa::IndexedReflectionFixture packet(mat,true);packet.bind_roughness_rate(dynamic,77u);assert(rw_compiled_material::admit(packet.packet));}
    mat.roughness=.85f;mat.clearcoat=.65f;rw_relay_qa::IndexedReflectionFixture packet(mat,true);packet.bind_anisotropy(.6f,.4f,true,false);
    std::array<float,4> got{};assert(rw_property_index::uniform_value(packet.bytes.data(),packet.bytes.size(),0u,7u,got)&&got[0]==.6f);
    assert(rw_property_index::uniform_value(packet.bytes.data(),packet.bytes.size(),0u,38u,got)&&(got==std::array<float,4>{0.f,1.f,0.f,0.f}));
    assert(rw_property_index::uniform_value(packet.bytes.data(),packet.bytes.size(),0u,24u,got)&&got[0]==.4f);
    assert(rw_property_index::uniform_value(packet.bytes.data(),packet.bytes.size(),0u,40u,got)&&(got==std::array<float,4>{1.f,0.f,0.f,0.f}));
    std::printf("[PASS] CLOS_I4_SURFACE_WIDTH_REFERENCE; cases=%u E=%g Q=%g average_loss_relative=%g average_Q=%g furnace=%g seam=%g sample_cases=%u mixture=%g reciprocity=%g\n",cases,e,q,avg,qavg,energy,seam,mixes,mix,reciprocity);

}
int main(){
    double maxFurnace=0.,maxSingle=0.,maxSample=0.,maxReciprocity=0.;unsigned cases=0;
    for(float a:{.2f,.4f,.7f,1.f}){
        const auto row=AlbedoRow::build(a);Closure white(row,{1.f,1.f,1.f}),colored(row,{.1f,.5f,.9f});
        for(float nv:{.1f,.25f,.5f,.75f,1.f}){
            const auto v=direction(nv,0.f);double integrated=0.,single=0.,color[3]{};constexpr unsigned n=256u;
            for(unsigned i=0;i<n;++i)for(unsigned j=0;j<n;++j){
                const double nl=(i+.5)/n,phi=2.*pi*(j+.5)/n;const auto l=direction(float(nl),float(phi));
                const auto e=white.eval(v,l),rev=white.eval(l,v),c=colored.eval(v,l);
                const double w=nl*2.*pi/(n*n),ref=single_reference(nv,nl,phi,a,1.);
                integrated+=e.f[0]*w;single+=ref*w;
                maxReciprocity=(std::max)(maxReciprocity,std::abs(double(e.f[0])-rev.f[0])/(1.+std::abs(double(e.f[0]))));
                for(unsigned k=0;k<3u;++k){assert(c.f[k]>=0.f&&std::isfinite(c.f[k]));color[k]+=c.f[k]*w;}
            }
            maxFurnace=(std::max)(maxFurnace,std::abs(integrated-1.));maxSingle=(std::max)(maxSingle,std::abs(single-row.at(nv)));
            for(double c:color)assert(c>=0.&&c<=1.015);
            // Independent mixture sample estimator, including null outcomes.
            double estimate=0.;unsigned nulls=0;
            for(unsigned i=0;i<n;++i)for(unsigned j=0;j<n;++j)for(float choice:{.25f,.75f}){
                auto s=white.sample(v,choice,(float(i)+.5f)/float(n),(float(j)+.5f)/float(n));
                if(!s.valid){++nulls;continue;}
                const auto check=white.eval(v,s.l);assert(check.pdf==s.response.pdf&&check.f==s.response.f);
                estimate+=s.throughput[0]/(2.*n*n);
            }
            assert(nulls>0u);maxSample=(std::max)(maxSample,std::abs(estimate-integrated));++cases;
        }
    }
    std::printf("[GGX MS REFERENCE] cases=%u furnace=%g directional_albedo=%g sample=%g reciprocity=%g\n",cases,maxFurnace,maxSingle,maxSample,maxReciprocity);
    assert(maxFurnace<.015&&maxSingle<.015&&maxSample<.015&&maxReciprocity<2.e-5);
    assert(rwMsBrdf(1.f,.5f,.8f,1.f)==0.f&&rwMsBrdf(.5f,.5f,1.f,1.f)==0.f&&rwMsColorFactor(0.f,.5f)==0.f);
    assert(rwMsColorFactor(1.f,.5f)==1.f);
    bool rejected=false;try{(void)AlbedoRow::build(.1f);}catch(const std::invalid_argument&){rejected=true;}assert(rejected);
    std::puts("[PASS] CLOS_I4_GGX_MULTISCATTER_REFERENCE; native candidate only, no GPU admission");
    // WB35: actual HLSLI fit, withheld/intermediate alpha and grazing nodes.
    double fitMax=0.,avgMax=0.,fitFurnace=0.,fitReciprocity=0.,mixMax=0.;unsigned fitCases=0;
    for(float a:{.2f,.225f,.325f,.425f,.525f,.625f,.725f,.825f,.925f,1.f}){
        const auto row=AlbedoRow::build(a);const auto fitted=rwMsFitRow(a);
        for(unsigned j=0;j<=64u;++j){const float mu=float(j)/64.f;
            fitMax=std::max(fitMax,std::abs(double(rwMsFitAt(fitted,mu))-row.at(mu)));}
        avgMax=std::max(avgMax,std::abs(double(rwMsFitAverage(fitted))-row.average));
        for(float nv:{.05f,.1f,.25f,.5f,.75f,1.f}){
            const double single=rw_final_ggx_ms_qa::single_integral(nv,a,1.);
            const auto v=direction(nv,0.f);double integral=single,mc=0.;constexpr unsigned n=128u;
            const float ev=rwMsFitAt(fitted,nv),ea=rwMsFitAverage(fitted);
            for(unsigned i=0;i<n;++i){const float mu=(float(i)+.5f)/float(n),el=rwMsFitAt(fitted,mu);
                integral+=double(rwMsBrdf(ev,el,ea,1.f))*mu*2.*pi/n;
                const double rev=rwMsBrdf(el,ev,ea,1.f),forward=rwMsBrdf(ev,el,ea,1.f);
                fitReciprocity=std::max(fitReciprocity,std::abs(forward-rev)/(1.+std::abs(forward)));
                for(unsigned j=0;j<n;++j){
                    const float u=(float(i)+.5f)/float(n),w=(float(j)+.5f)/float(n);
                    // Existing pure-white specular mass .86; cosine branch .14.
                    // Integrate each branch independently with its actual mass.
                    for(unsigned branch=0;branch<2u;++branch){
                        const auto l=branch?reflect(v,rwOpaqueVisibleNormal(v.x,v.y,v.z,a,a,u,w)):direction(std::sqrt(1.f-u),float(2.*pi)*w);
                        if(l.z<=1.e-5f)continue;
                        const auto h=rwOpaqueNormalize(rwOpaqueVec(v.x+l.x,v.y+l.y,v.z+l.z));
                        const auto m=rwOpaqueMicrofacetResponse(v.z,l.z,rwOpaqueStableD(h.z,h.x*h.x+h.y*h.y,a),lambda(v,a),lambda(l,a));
                        const float p=rwOpaqueMixturePdf(l.z/float(pi),m.pdf,0.f,.86f,0.f);
                        assert(std::abs(p-rwMsPdf(m.pdf,l.z,.14f))<1.e-5f*(1.f+p));
                        const float f=m.factor+rwMsBrdf(ev,rwMsFitAt(fitted,l.z),ea,1.f);
                        mc+=double(f)*l.z/p*(branch?.86:.14)/double(n*n);
                    }
                }
            }
            fitFurnace=std::max(fitFurnace,std::abs(integral-1.));mixMax=std::max(mixMax,std::abs(mc-integral));++fitCases;
        }
    }
    std::printf("[GGX MS FIT] cases=%u directional=%g average=%g furnace=%g mixture=%g reciprocity=%g\n",fitCases,fitMax,avgMax,fitFurnace,mixMax,fitReciprocity);
    assert(fitMax<.002&&avgMax<.001&&fitFurnace<.006&&mixMax<.01&&fitReciprocity<2.e-5);
    assert(rwMsFitEligible(.2f,1.f,0.f,0.f,true)&&rwMsFitEligible(1.f,1.f,0.f,0.f,true));
    assert(!rwMsFitEligible(.199f,1.f,0.f,0.f,true)&&!rwMsFitEligible(.5f,.99f,0.f,0.f,true)&&!rwMsFitEligible(.5f,1.f,.001f,0.f,true)&&!rwMsFitEligible(.5f,1.f,0.f,.001f,true)&&!rwMsFitEligible(.5f,1.f,0.f,0.f,false));
    // Independent image-mean oracle and wrong-energy mutation, without GPU claims.
    const auto white=rw_final_ggx_ms_qa::reference(.48507125,.85f*.85f,{1.f,1.f,1.f},true);
    for(double value:white)assert(std::abs(value-1.)<.002);
    std::vector<float> synthetic(64u*64u*4u,1.f);
    const std::array<rw_final_equivalence_qa::Point,4> quad{{{16.,16.},{48.,16.},{48.,48.},{16.,48.}}};
    const auto good=rw_final_ggx_ms_qa::measure(synthetic,quad,64u,64u,white);assert(good.maxMean<.002&&good.maxSky==0.);
    for(unsigned y=16;y<48;++y)for(unsigned x=16;x<48;++x)synthetic[(y*64u+x)*4u]=.5f;
    assert(rw_final_ggx_ms_qa::measure(synthetic,quad,64u,64u,white).maxMean>rw_final_ggx_ms_qa::meanTolerance);
    std::puts("[PASS] CLOS_I4_GGX_MS_FIT; actual shared scalar fit, physical mixture and image oracle; GPU separate");
    // WB36: actual shared grazing fit, residual diffuse, metal/dielectric
    // separation and rough/colored coat. Integrate with independent FP64
    // single scatter; verify energy, reciprocity and the unchanged proposal.
    double grazingError=0.,generalFurnace=0.,generalReciprocity=0.,generalSample=0.,coatExcess=0.;unsigned generalCases=0;
    for(float a:{.225f,.425f,.725f,1.f}){
        const auto er=rwMsFitRow(a),qr=rwMsGrazingRow(a);const float ea=rwMsFitAverage(er),qa=rwMsFitAverage(qr);
        const float ca=a<.6f?.8f:.4f;const auto cer=rwMsFitRow(ca),cqr=rwMsGrazingRow(ca);const float cea=rwMsFitAverage(cer);
        const rw_final_ggx_ms_qa::GeneralMoments truth(a);
        grazingError=std::max(grazingError,std::abs(double(qa)-truth.qa));
        for(float nv:{.05f,.25f,.5f,.75f,1.f}){
            grazingError=std::max(grazingError,std::abs(double(rwMsFitAt(qr,nv))-rw_final_ggx_ms_qa::single_integral(nv,a,0.)));
            const auto v=direction(nv,0.f);const unsigned n=(a<.3f&&nv<.3f)?384u:192u;
            for(float f0:{0.f,.04f,.25f})for(float metal:{0.f,.5f,1.f}){
                const float f0Mix=(1.f-metal)*f0+metal;const float ps=.24f+.62f*f0Mix;
                const auto evaluate=[&](Vec vi,Vec li,float coat,float tint){
                    const auto h=rwOpaqueNormalize(rwOpaqueVec(vi.x+li.x,vi.y+li.y,vi.z+li.z));
                    const auto mf=rwOpaqueMicrofacetResponse(vi.z,li.z,rwOpaqueStableD(h.z,h.x*h.x+h.y*h.y,a),lambda(vi,a),lambda(li,a));
                    const float ev=rwMsFitAt(er,vi.z),el=rwMsFitAt(er,li.z),qv=rwMsFitAt(qr,vi.z),ql=rwMsFitAt(qr,li.z);
                    const float rv=rwMsDielectricR(f0,ev,qv,ea),rl=rwMsDielectricR(f0,el,ql,ea),ra=rwMsDielectricR(f0,ea,qa,ea);
                    const float u=1.f-std::min(1.f,std::max(0.f,dot(vi,h))),g=u*u*u*u*u;
                    const float ds=f0==0.f?0.f:(f0+(1.f-f0)*g)*mf.factor+rwMsBrdf(ev,el,ea,rwMsFresnelAverage(f0));
                    const float base=(1.f-metal)*(ds+rwMsResidualDiffuse(rv,rl,ra))+metal*(mf.factor+rwMsBrdf(ev,el,ea,1.f));
                    const auto cm=rwOpaqueMicrofacetResponse(vi.z,li.z,rwOpaqueStableD(h.z,h.x*h.x+h.y*h.y,ca),lambda(vi,ca),lambda(li,ca));
                    const float cev=rwMsFitAt(cer,vi.z),cel=rwMsFitAt(cer,li.z);
                    const float cv=rwMsDielectricR(.04f,cev,rwMsFitAt(cqr,vi.z),cea),cl=rwMsDielectricR(.04f,cel,rwMsFitAt(cqr,li.z),cea);
                    const float top=(.04f+.96f*g)*cm.factor+rwMsBrdf(cev,cel,cea,rwMsFresnelAverage(.04f));
                    const float tr=std::pow(tint,.5f*(1.f/std::sqrt(1.f-(1.f-vi.z*vi.z)/2.25f)+1.f/std::sqrt(1.f-(1.f-li.z*li.z)/2.25f)));
                    return std::array<float,2>{base*(1.f-coat+coat*tr*(1.f-cv)*(1.f-cl))+coat*top,rwOpaqueMixturePdf(li.z/float(pi),mf.pdf,cm.pdf,ps,coat*.25f)};
                };
                double integral=0.,coated=0.,coloredCoat=0.,mc=0.;unsigned nulls=0;
                for(unsigned i=0;i<n;++i)for(unsigned j=0;j<n;++j){
                    const float u=(float(i)+.5f)/float(n),w=(float(j)+.5f)/float(n);const auto l=direction(u,float(2.*pi)*w);
                    const auto x=evaluate(v,l,0.f,1.f),rev=evaluate(l,v,0.f,1.f),c=evaluate(v,l,.7f,1.f),cc=evaluate(v,l,.7f,.4f),cr=evaluate(l,v,.7f,.4f);
                    integral+=x[0]*u*2.*pi/(n*n);coated+=c[0]*u*2.*pi/(n*n);coloredCoat+=cc[0]*u*2.*pi/(n*n);
                    generalReciprocity=std::max(generalReciprocity,std::max(std::abs(double(x[0])-rev[0])/(1.+x[0]),std::abs(double(cc[0])-cr[0])/(1.+cc[0])));
                    assert(x[0]>=0.f&&cc[0]>=0.f&&std::isfinite(cc[0])&&cc[0]<=c[0]+1.e-6f);
                    // Distinct base/coat widths and independent unconditional
                    // coat, base and cosine masses.
                    for(unsigned branch=0;branch<3u;++branch){const float pc=.7f*.25f;const float prob=branch==2u?pc:(1.f-pc)*(branch==1u?ps:1.f-ps);
                        const float width=branch==2u?ca:a;const auto sl=branch?reflect(v,rwOpaqueVisibleNormal(v.x,v.y,v.z,width,width,u,w)):direction(std::sqrt(1.f-u),float(2.*pi)*w);
                        if(sl.z<=1.e-5f){++nulls;continue;}const auto z=evaluate(v,sl,.7f,.4f);assert(z[1]>0.f);mc+=double(z[0])*sl.z/z[1]*prob/(n*n);}
                }
                assert(nulls>0u);generalFurnace=std::max(generalFurnace,std::abs(integral-1.));coatExcess=std::max(coatExcess,std::max(0.,coated-1.));generalSample=std::max(generalSample,std::abs(mc-coloredCoat));++generalCases;
            }
        }
    }
    assert(rwMsGeneralBaseEligible(.5f,.5f,0.f,1.f,.04f,0.f,true));assert(!rwMsGeneralBaseEligible(.5f,.5f,.1f,1.f,.04f,0.f,true));assert(!rwMsGeneralBaseEligible(.5f,.5f,0.f,.9f,.04f,0.f,true));assert(!rwMsGeneralCoatEligible(.5f,.5f,0.f,.04f,.1f));
    assert(rwMsDielectricR(0.f,.5f,.1f,.5f)==0.f&&rwMsResidualDiffuse(0.f,0.f,0.f)==1.f/float(pi));
    std::printf("[GENERAL SURFACE REFERENCE] cases=%u grazing=%g furnace=%g reciprocity=%g sample=%g coat_excess=%g\n",generalCases,grazingError,generalFurnace,generalReciprocity,generalSample,coatExcess);
    assert(grazingError<.002&&generalFurnace<.006&&generalReciprocity<2.e-5&&generalSample<.01&&coatExcess<.006);
    // Actual indexed packet with independent base/top width, tint and IOR.
    RwRasterBeautyMaterialV1 material{};material.opacity=1.f;material.metallic=.5f;material.roughness=.85f;material.clearcoat=.65f;
    material.base_color_linear[0]=.2f;material.base_color_linear[1]=.6f;material.base_color_linear[2]=.9f;
    const std::array<float,3> coatTint{.25f,.6f,.9f};
    const rw_relay_qa::IndexedReflectionFixture packet(material,true,1.5f,.8f,1.5f,coatTint);
    const auto check=[&](uint32_t id,std::array<float,4> expected){std::array<float,4> actual{};assert(rw_property_index::uniform_value(packet.bytes.data(),packet.bytes.size(),0u,id,actual)&&actual==expected);};
    check(2u,{.5f,0.f,0.f,0.f});check(6u,{.85f,0.f,0.f,0.f});check(8u,{1.5f,0.f,0.f,0.f});check(21u,{.65f,0.f,0.f,0.f});check(22u,{.25f,.6f,.9f,0.f});check(23u,{.8f,0.f,0.f,0.f});check(25u,{1.5f,0.f,0.f,0.f});check(26u,{0.f,0.f,0.f,0.f});
    assert(rw_property_index::target_context_admitted(packet.bytes.data(),packet.bytes.size(),0u));
    rw_final_ggx_ms_qa::GeneralSurface oracle;oracle.metal=.5;oracle.base={.2f,.6f,.9f};oracle.coat=.65;oracle.coatColor=coatTint;
    const auto on=rw_final_ggx_ms_qa::general_reference(.48507125,oracle,true),off=rw_final_ggx_ms_qa::general_reference(.48507125,oracle,false);
    double abDelta=0.;for(unsigned c=0;c<3u;++c){assert(on[c]>=0.&&on[c]<=1.002);abDelta=std::max(abDelta,std::abs(on[c]-off[c]));}assert(abDelta>.02);
    oracle.coatColor={1.f,1.f,1.f};const auto clear=rw_final_ggx_ms_qa::general_reference(.48507125,oracle,true);for(unsigned c=0;c<3u;++c)assert(clear[c]>=on[c]&&clear[c]<=1.002);
    oracle.metal=0.;oracle.f0=0.;oracle.coat=1.;oracle.coatIor=1.;const auto matched=rw_final_ggx_ms_qa::general_reference(.48507125,oracle,true);for(unsigned c=0;c<3u;++c)assert(std::abs(matched[c]-oracle.base[c])<1.e-6);
    std::printf("[GENERAL SURFACE ORACLE] coated_on=%g,%g,%g coated_off=%g,%g,%g ab=%g\n",on[0],on[1],on[2],off[0],off[1],off[2],abDelta);
    std::puts("[PASS] CLOS_I4_GENERAL_SURFACE_REFERENCE; shared energy residual and compensated rough/colored coat, GPU separate");
    // Native policy and actual resource admission: no environment needed for
    // the qualified ordinary FINAL scope. An untrusted QA override is inert.
    using namespace rw_rt6_quality;
    unsigned policyCases=0;
    for(bool scope:{false,true})for(bool adaptive:{false,true})for(bool auth:{false,true})for(wchar_t control:{L'\0',L'0',L'1',L'x'}){
        const auto mode=surface_mode(scope,adaptive,auth,control);
        if(auth&&control==L'1')assert(mode==(scope&&!adaptive?SurfaceMode::QaEnabled:SurfaceMode::Invalid));
        else if(!scope)assert(mode==SurfaceMode::Existing);
        else if(auth&&control==L'0')assert(mode==SurfaceMode::QaDisabled);
        else assert(mode==SurfaceMode::Generalized);
        assert(surface_compensated(mode)==(mode==SurfaceMode::QaEnabled||mode==SurfaceMode::Generalized));++policyCases;
    }
    unsigned rateCases=0;
    for(uint8_t pixel:{uint8_t(255),uint8_t(153)})for(bool dynamic:{false,true}){
        material.roughness=float(pixel)/255.f;
        rw_relay_qa::IndexedReflectionFixture spatial(material,true,1.5f,.8f,1.5f,coatTint);
        spatial.bind_roughness_rate(dynamic,pixel);
        assert(rw_compiled_material::admit(spatial.packet));
        assert(rw_compiled_material::property_source(spatial.packet,0u,6u)==(dynamic?rw_compiled_material::PropertySource::dynamic:rw_compiled_material::PropertySource::fixed));
        std::array<float,4> old{};assert(!rw_property_index::uniform_value(spatial.bytes.data(),spatial.bytes.size(),0u,6u,old));
        assert(rw_property_index::uniform_value(spatial.bytes.data(),spatial.bytes.size(),0u,2u,old)&&old[0]==.5f);
        assert(spatial.roughPixel[0]==pixel);auto invalid=spatial.packet;invalid.image_count=0;assert(!rw_compiled_material::admit(invalid));
        ++rateCases;
    }
    std::printf("[PASS] CLOS_I4_PRODUCTION_SURFACE_POLICY; %u selector cases, %u actual Fixed/Dynamic packet admissions and missing-resource negatives\n",policyCases,rateCases);


    // WB38: actual shared F82 scalar quadrature vs independent FP64 integral.
    double f82error=0.;unsigned f82cases=0;
    for(float col:{0.f,.1f,.3f,.6f,.9f,1.f})for(float tint:{0.f,.1f,.3f,.6f,.9f,1.f})for(float wt:{0.f,.35f,1.f}){
        const auto got=rwMsF82Average(col,tint,wt);const auto ref=rw_final_ggx_ms_qa::f82_average(col,tint,wt);
        assert(got>=0.f&&got<=wt*rwMsFresnelAverage(col)+1.e-7f);
        f82error=std::max(f82error,std::abs(double(got)-ref));++f82cases;
    }
    assert(f82error<.002);
    // WB39: the compact loss quadrature must agree with the old expanded
    // quadrature for a dense RGB-lane domain, including clipped F82.
    const auto expanded=[](float base,float tint,float weight){
        if(weight==0.f)return 0.f;
        if(tint==1.f)return weight*rwMsFresnelAverage(base);
        constexpr float x[]={.0950125098f,.2816035508f,.4580167777f,.6178762444f,.7554044084f,.8656312024f,.9445750231f,.9894009350f};
        constexpr float w[]={.1894506105f,.1826034150f,.1691565194f,.1495959888f,.1246289713f,.0951585117f,.0622535239f,.0271524594f};
        float a=0.f;
        for(int i=0;i<8;++i){const float lo=.5f*(1.f-x[i]),hi=.5f*(1.f+x[i]);a+=w[i]*(lo*rwMsF82Scalar(lo,base,tint)+hi*rwMsF82Scalar(hi,base,tint));}
        return weight*std::min(a,rwMsFresnelAverage(base));
    };
    double compactError=0.;unsigned compactCases=0;
    for(int b=0;b<=32;++b)for(float wt:{0.f,.35f,1.f}){
        float last=-1.f;
        for(int t=0;t<=32;++t){
            const float base=float(b)/32.f,tint=float(t)/32.f,got=rwMsF82Average(base,tint,wt);
            assert(std::isfinite(got)&&got>=0.f&&got<=wt*rwMsFresnelAverage(base)+1.e-7f&&got>=last-1.e-7f);
            compactError=std::max(compactError,std::abs(double(got)-expanded(base,tint,wt)));last=got;++compactCases;
        }
    }
    assert(compactCases==3267u&&compactError<2.e-6);
    std::printf("[PASS] CLOS_I4_F82_COMPACT_EQUIVALENCE; cases=%u max_delta=%g\n",compactCases,compactError);
    assert(rwMsExtendedBaseEligible(.5f,.5f,0.f,.35f,.04f,1.f,true));
    assert(!rwMsExtendedBaseEligible(.5f,.5f,.1f,.35f,.04f,1.f,true));
    assert(!rwMsExtendedBaseEligible(.5f,.5f,0.f,1.1f,.04f,1.f,true));
    assert(!rwMsExtendedBaseEligible(.5f,.5f,0.f,.35f,.04f,1.f,false));
    double energyExcess=0.,reciprocity=0.,sampleError=0.;unsigned extendedCases=0;
    for(float width:{.25f,.6f,1.f}){
        const auto er=rwMsFitRow(width),qr=rwMsGrazingRow(width);const float ea=rwMsFitAverage(er),qa=rwMsFitAverage(qr);
        for(float wt:{0.f,.35f,1.f})for(float tint:{.2f,1.f})for(float metal:{0.f,.5f,1.f})for(float sigma:{0.f,.6f,1.f})for(float col:{.8f,1.f}){
            const float df=(col==1.f?.25f:.04f)*wt,fa=rwMsF82Average(col,tint,wt);
            const float da=rwMsDielectricR(df,ea,qa,ea),norm=rwMsRoughDiffuseNorm(sigma,da),s2=sigma*sigma;
            const float aa=1.f-.5f*s2/(s2+.33f),bb=.45f*s2/(s2+.09f),ps=.24f+.62f*((1.f-metal)*df*tint+metal*wt*col);
            const auto eval=[&](Vec v,Vec l){
                const auto h=rwOpaqueNormalize(rwOpaqueVec(v.x+l.x,v.y+l.y,v.z+l.z));
                const auto m=rwOpaqueMicrofacetResponse(v.z,l.z,rwOpaqueStableD(h.z,h.x*h.x+h.y*h.y,width),lambda(v,width),lambda(l,width));
                const float vh=std::clamp(dot(v,h),0.f,1.f),ev=rwMsFitAt(er,v.z),el=rwMsFitAt(er,l.z);
                const float dv=rwMsDielectricR(df,ev,rwMsFitAt(qr,v.z),ea),dl=rwMsDielectricR(df,el,rwMsFitAt(qr,l.z),ea);
                const float rough=(aa+bb*std::max(0.f,v.x*l.x+v.y*l.y)/std::max(v.z,l.z))/norm;
                const float ds=df>0.f?((df+(1.f-df)*rwMsPow5(1.f-vh))*m.factor+rwMsBrdf(ev,el,ea,rwMsFresnelAverage(df)))*tint:0.f;
                const float ms=wt*rwMsF82Scalar(vh,col,tint)*m.factor+rwMsBrdf(ev,el,ea,fa);
                const float val=(1.f-metal)*(ds+col*rwMsResidualDiffuse(dv,dl,da)*rough)+metal*ms;
                return std::array<float,2>{val,rwOpaqueMixturePdf(l.z/float(pi),m.pdf,0.f,ps,0.f)};
            };
            for(float nv:{.1f,.5f,1.f}){
                const auto v=direction(nv,0.f);double integral=0.,mc=0.;constexpr unsigned n=128u;
                for(unsigned i=0;i<n;++i)for(unsigned j=0;j<n;++j){const float u=(i+.5f)/n,w=(j+.5f)/n;const auto l=direction(u,float(2.*pi)*w);
                    const auto e=eval(v,l),rev=eval(l,v);assert(e[0]>=0.f&&std::isfinite(e[0])&&e[1]>0.f);
                    integral+=double(e[0])*u*2.*pi/(n*n);reciprocity=std::max(reciprocity,std::abs(double(e[0])-rev[0])/(1.+e[0]));
                    for(unsigned branch=0;branch<2u;++branch){const auto sl=branch?reflect(v,rwOpaqueVisibleNormal(v.x,v.y,v.z,width,width,u,w)):direction(std::sqrt(1.f-u),float(2.*pi)*w);
                        if(sl.z<=1.e-5f)continue;
                        const auto se=eval(v,sl);assert(se[1]>0.f);mc+=double(se[0])*sl.z/se[1]*(branch?ps:1.f-ps)/(n*n);}
                }
                energyExcess=std::max(energyExcess,std::max(0.,integral-1.));sampleError=std::max(sampleError,std::abs(mc-integral));++extendedCases;
            }
        }
    }
    assert(energyExcess<.006&&reciprocity<2.e-5&&sampleError<.01);
    material.roughness=.85f;rw_relay_qa::IndexedReflectionFixture ext(material,true,1.5f,.8f,1.5f,coatTint);
    ext.bind_extended_specular(.35f,{.3f,.6f,.9f},.6f);
    for(const auto& item:std::array<std::pair<uint32_t,std::array<float,4>>,5>{{{0u,{1.f,0.f,0.f,0.f}},{3u,{.6f,0.f,0.f,0.f}},{4u,{.35f,0.f,0.f,0.f}},{5u,{.3f,.6f,.9f,0.f}},{35u,{1.f,0.f,0.f,0.f}}}}){std::array<float,4> got{};assert(rw_property_index::uniform_value(ext.bytes.data(),ext.bytes.size(),0u,item.first,got)&&got==item.second);}
    std::printf("[PASS] CLOS_I4_EXTENDED_SURFACE_REFERENCE; f82_cases=%u f82_error=%g energy_cases=%u energy_excess=%g reciprocity=%g sample=%g\n",f82cases,f82error,extendedCases,energyExcess,reciprocity,sampleError);

    verify_layer_and_sss();
    verify_width_extension();
    verify_fuzz();
}
