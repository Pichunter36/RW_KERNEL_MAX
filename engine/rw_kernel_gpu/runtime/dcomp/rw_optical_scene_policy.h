#pragma once
// S117 strict native scene admission. No implicit defaults or legacy reinterpretation.
#include "../../backends/d3d12_raster/rw_raster_backend_abi.h"
#include "../../contracts/texture/rw_compiled_material_packet_v1.h"
#include <cmath>
#include <limits>
#include <map>
#include <vector>
#include <stdexcept>
#include <algorithm>
namespace rw_optical_scene {
enum Kind:uint32_t { Ordinary=0, Coverage=1, Dielectric=2 };
struct Profile {Kind kind=Ordinary; float opacity=1,ior=1,roughness=0,depth=0;float color[3]{1,1,1};bool thin=false;
 float spectralIor[3]{1,1,1},filmWeight=0,filmThickness=0,filmIor=1,sigmaA[3]{},sigmaS[3]{},anisotropy=0;uint32_t advanced=0;
 bool mixed=false,reflectiveOnly=false;float transmission=0,subsurface=0,metalness=0,diffuseRoughness=0,specularWeight=1,specularColor[3]{1,1,1},coatWeight=0,coatIor=1,baseWeight=1,diffuseColor[3]{},sssA[3]{},sssS[3]{},sssG=0;
};
// OpenPBR 1.1.2 Cauchy fit at the three Fraunhofer lines C,d,F (nm).
// Three-channel transport approximation, not spectral-to-XYZ reconstruction.
inline float cauchy(float ior,float scale,float abbe,double wavelength){
 const auto inv=[](double w){return 1.0/(w*w);};
 const double b=(double(ior)-1.0)*scale/(double(abbe)*(inv(486.1)-inv(656.3)));
 return float(double(ior)+b*(inv(wavelength)-inv(587.6)));
}
// OpenPBR's documented approximate van de Hulst inverse. It assumes an
// index-matched boundary; general dielectric interface albedo needs calibration.
inline double subsurface_albedo(double color,double g){
 if(color<=0)return 0;
 if(color>=1)return 1;
 const double s=std::clamp(4.09712+4.20863*color-std::sqrt(9.59217+41.6808*color+17.7126*color*color),0.0,1.0);
 return std::clamp((1-s*s)/(1-g*s*s),0.0,1.0);
}
inline bool unit(float v){return std::isfinite(v)&&v>=0&&v<=1;}
inline Profile decode(const RwPbrUniformRowV1& r){
 const auto fail=[](){throw std::runtime_error("RW_PBR_SCENE_PROFILE_UNSUPPORTED");};
 if(r.header[0]!=0x00010001u||r.header[3]||(r.header[2]>>9u))fail();
 const bool empty=r.header[1]==0&&r.header[2]==0;
 const bool coverage=r.header[1]==0&&r.header[2]==8u;
 const uint32_t lo=r.header[1],hi=r.header[2];
 const bool scattering=(lo&0x3000u)==0x3000u,dispersion=(lo&0xc000u)==0xc000u,film=(hi&7u)==7u;
 const bool glass=(lo&~0xf000u)==0xf75u&&(hi&~7u)==0x18u&&(!(lo&0x3000u)||scattering)&&(!(lo&0xc000u)||dispersion)&&(!(hi&7u)||film);
 const bool subsurface=lo==0x1f0375u&&hi==0x18u;
 const bool coat=(lo&0x07e00000u)==0x07e00000u;
 const bool mixed=(lo&~(0xf000u|8u|0x07e00000u))==0x1f0f77u&&(!(lo&0x07e00000u)||coat)&&(hi&~7u)==0x18u&&(!(lo&0x3000u)||scattering)&&(!(lo&0xc000u)||dispersion)&&(!(hi&7u)||film);
 if(!empty&&!coverage&&!glass&&!subsurface&&!mixed)fail();
 for(uint32_t i=0;i<41;++i){const bool present=(r.header[1+i/32u]&(1u<<(i%32u)))!=0;
  for(uint32_t j=0;j<4;++j){float v=r.values[i][j];if(!std::isfinite(v)||(v==0&&std::signbit(v))||((!present||j==3||(j>0&&i!=1&&i!=5&&i!=10&&i!=12&&i!=17&&i!=19&&i!=22))&&v!=0))fail();}
 }
 Profile p;if(empty)return p;
 p.opacity=r.values[35][0];if(!unit(p.opacity))fail();
 if(coverage){p.kind=Coverage;return p;}
 if(mixed){
  // Reuse both independently admitted substrate profiles. Each transmitted
  // path owns exactly one medium until it exits the boundary.
  const bool thin=r.values[36][0]==1.f;const bool volume=r.values[2][0]<1&&(r.values[9][0]>0||r.values[16][0]>0);
  const bool pureDiffuse=r.values[2][0]==0&&r.values[9][0]==0&&r.values[16][0]==0,metal=r.values[2][0]==1;
  const bool diffuse=r.values[2][0]<1&&r.values[9][0]<1&&r.values[16][0]<1;
  // WB43: the EON diffuse branch and the existing spatial SSS walk can
  // share an index-matched smooth boundary. No Fresnel/rough refraction
  // approximation is introduced and the medium is selected once on entry.
  const bool matchedSssDiffuse=!thin&&r.values[2][0]==0&&r.values[9][0]==0&&r.values[16][0]>0&&r.values[16][0]<1&&r.values[8][0]==1&&r.values[6][0]==0&&r.values[4][0]==1&&(!coat||r.values[21][0]==0);
  const bool finiteSssDiffuse=!thin&&r.values[2][0]==0&&r.values[9][0]==0&&r.values[16][0]>0&&r.values[16][0]<1&&r.values[6][0]>=0.04f&&r.values[4][0]==1&&(!coat||r.values[21][0]==0);
  if(!unit(r.values[3][0])||!unit(r.values[4][0])||(!metal&&!(r.values[4][0]==1||(pureDiffuse&&r.values[4][0]==0)))||(diffuse&&r.values[3][0]>0&&!(pureDiffuse&&r.values[4][0]==0)&&!matchedSssDiffuse&&!finiteSssDiffuse)||(pureDiffuse&&r.values[4][0]==0&&r.values[6][0]!=0))fail();
  for(int c=0;c<3;++c)if(!unit(r.values[5][c])||(!metal&&r.values[5][c]!=1))fail();
  if(coat){if(thin||!unit(r.values[21][0])||r.values[23][0]!=0||r.values[24][0]!=0||r.values[25][0]<1||r.values[25][0]>3||r.values[26][0]!=1||(r.values[21][0]>0&&(!(pureDiffuse&&r.values[4][0]==0)||r.values[3][0]!=0)))fail();for(int c=0;c<3;++c)if(r.values[22][c]!=1)fail();}
  if(thin&&(r.values[2][0]!=0||r.values[9][0]!=1||r.values[16][0]!=0))fail();
  if(!thin&&volume&&p.opacity!=1)fail();
  auto glassRow=r;glassRow.header[1]=0xf75u|(lo&0xf000u);glassRow.values[9][0]=1.f;glassRow.values[0][0]=1.f;glassRow.values[2][0]=0.f;if(!thin)glassRow.values[35][0]=1.f;
  auto sssRow=r;sssRow.header[1]=0x1f0375u;sssRow.header[2]=0x18u;sssRow.values[9][0]=0.f;sssRow.values[16][0]=1.f;sssRow.values[0][0]=1.f;sssRow.values[2][0]=0.f;sssRow.values[35][0]=1.f;sssRow.values[36][0]=0.f;
  for(int j=0;j<4;++j){glassRow.values[1][j]=sssRow.values[1][j]=0;sssRow.values[10][j]=sssRow.values[11][j]=0;for(int i=16;i<=26;++i)glassRow.values[i][j]=0;for(int i=21;i<=26;++i)sssRow.values[i][j]=0;glassRow.values[3][j]=sssRow.values[3][j]=0;glassRow.values[5][j]=sssRow.values[5][j]=j<3?1.f:0.f;for(int i=12;i<=15;++i)sssRow.values[i][j]=0;for(int i=32;i<=34;++i)sssRow.values[i][j]=0;}
  if((r.values[36][0]!=0&&r.values[36][0]!=1)||!unit(r.values[0][0])||!unit(r.values[2][0])||!unit(r.values[9][0])||!unit(r.values[16][0])||(r.values[6][0]>0&&diffuse&&!finiteSssDiffuse))fail();
  if(r.values[2][0]<1&&r.values[9][0]<1&&r.values[16][0]<1&&((dispersion&&r.values[14][0]>0)||(film&&r.values[32][0]>0&&r.values[33][0]>0)))fail();
  glassRow.values[4][0]=sssRow.values[4][0]=1.f;
  const float opacity=p.opacity;p=decode(glassRow);const auto s=decode(sssRow);p.opacity=opacity;p.mixed=!thin;p.reflectiveOnly=!thin&&!volume;p.transmission=r.values[9][0];p.subsurface=r.values[16][0];p.metalness=r.values[2][0];p.sssG=s.anisotropy;p.baseWeight=r.values[0][0];p.diffuseRoughness=r.values[3][0];p.specularWeight=r.values[4][0];p.coatWeight=coat?r.values[21][0]:0.f;p.coatIor=coat?r.values[25][0]:1.f;
  for(int c=0;c<3;++c){if(!unit(r.values[1][c]))fail();p.diffuseColor[c]=r.values[0][0]*r.values[1][c];p.specularColor[c]=r.values[5][c];p.sssA[c]=s.sigmaA[c];p.sssS[c]=s.sigmaS[c];}return p;
 }
 if(subsurface){
  p.kind=Dielectric;p.ior=r.values[8][0];p.roughness=r.values[6][0];p.depth=1.f;p.anisotropy=r.values[20][0];
  const float radius=r.values[18][0];
  if(r.values[0][0]!=1||r.values[2][0]!=0||r.values[4][0]!=1||r.values[9][0]!=0||r.values[16][0]!=1||p.opacity!=1||r.values[36][0]!=0||p.ior<1||p.ior>3||!unit(p.roughness)||(p.roughness>0&&p.roughness<0.04f)||radius<0.01f||radius>1000.f||std::abs(p.anisotropy)>0.95f)fail();
  for(int c=0;c<3;++c){const float color=r.values[17][c],scale=r.values[19][c];if(r.values[5][c]!=1||!unit(color)||!unit(scale)||radius*scale<0.01f)fail();
   const double extinction=1.0/(double(radius)*scale),albedo=subsurface_albedo(color,p.anisotropy);
   p.sigmaA[c]=float(extinction*(1-albedo));p.sigmaS[c]=float(extinction*albedo);p.spectralIor[c]=p.ior;
  }
  p.advanced=4u;return p;
 }
 p.kind=Dielectric;p.ior=r.values[8][0];p.roughness=r.values[6][0];p.depth=r.values[11][0];
 p.thin=r.values[36][0]==1;for(int c=0;c<3;++c)p.color[c]=r.values[10][c];
 if(r.values[0][0]!=1||r.values[2][0]!=0||r.values[4][0]!=1||r.values[9][0]!=1||
    p.ior<1||p.ior>3||!unit(p.roughness)||p.depth<0||
    (r.values[36][0]!=0&&r.values[36][0]!=1)||(!p.thin&&p.opacity!=1)||
    (p.thin&&p.roughness!=0)||(!p.thin&&p.roughness>0&&p.roughness<0.04f))fail();
 for(int c=0;c<3;++c)if(r.values[5][c]!=1||!unit(p.color[c])||p.color[c]<=0||((p.thin||p.depth==0)&&p.color[c]!=1))fail();
 if(p.thin&&(scattering||dispersion||film))fail();
 for(float& n:p.spectralIor)n=p.ior;
 if(dispersion){const float scale=r.values[14][0],abbe=r.values[15][0];if(!unit(scale)||abbe<9||abbe>91)fail();
  const double wavelengths[3]{656.3,587.6,486.1};for(int c=0;c<3;++c){p.spectralIor[c]=cauchy(p.ior,scale,abbe,wavelengths[c]);if(p.spectralIor[c]<1||p.spectralIor[c]>3)fail();}
  if(p.spectralIor[0]!=p.ior||p.spectralIor[2]!=p.ior)p.advanced|=1u;
 }
 if(film){p.filmWeight=r.values[32][0];p.filmThickness=r.values[33][0];p.filmIor=r.values[34][0];
  if(p.roughness!=0||!unit(p.filmWeight)||p.filmThickness<0||p.filmThickness>5||p.filmIor<1||p.filmIor>3)fail();
  if(p.filmWeight>0&&p.filmThickness>0)p.advanced|=2u;
 }
 if(scattering){p.anisotropy=r.values[13][0];if(std::abs(p.anisotropy)>0.95f||p.depth<0.001f)fail();
   double a[3]{},shift=0;
  for(int c=0;c<3;++c){const float scatter=r.values[12][c];if(!unit(scatter)||p.color[c]<(std::numeric_limits<float>::min)())fail();if(scatter>0)p.advanced|=4u;
   const double s=double(scatter)/p.depth;a[c]=-std::log(double(p.color[c]))/p.depth-s;p.sigmaS[c]=float(s);shift=std::max(shift,-a[c]);}
  for(int c=0;c<3;++c)p.sigmaA[c]=float(a[c]+shift);
 }
 return p;
}
// Conservative solid boundary: single connected oriented indexed shell,
// positive signed volume, finite nondegenerate faces and positive transform.
// This is not a self-intersection proof; mismatched path crossings fail visibly.
inline void validate_shell(const RwRasterMeshV1& m,const RwRasterInstanceV1& inst){
 const auto fail=[](){throw std::runtime_error("RW_PBR_SCENE_SOLID_SHELL_REQUIRED");};
 if(!m.positions_xyz||!m.indices||m.vertex_count<4||m.index_count<12||m.index_count%3||m.index_count>600000u)fail();
 const auto* t=inst.model_column_major;
 for(int i=0;i<16;++i)if(!std::isfinite(t[i]))fail();
 double det=double(t[0])*(double(t[5])*t[10]-double(t[6])*t[9])-double(t[4])*(double(t[1])*t[10]-double(t[2])*t[9])+double(t[8])*(double(t[1])*t[6]-double(t[2])*t[5]);
 if(!(det>0)||t[3]!=0||t[7]!=0||t[11]!=0||t[15]!=1)fail();
 struct Edge {uint32_t face=0,count=0;int orientation=0;};
 std::map<std::pair<uint32_t,uint32_t>,Edge> edges;
 const uint32_t n=m.index_count/3;std::vector<uint32_t> parent(n);for(uint32_t i=0;i<n;++i)parent[i]=i;
 auto root=[&](uint32_t i){while(parent[i]!=i){parent[i]=parent[parent[i]];i=parent[i];}return i;};
 double volume=0;const float* origin=m.positions_xyz;
 for(uint32_t f=0;f<n;++f){uint32_t idx[3];double a[3][3];
  for(int j=0;j<3;++j){idx[j]=m.indices[3*f+j];if(idx[j]>=m.vertex_count)fail();for(int k=0;k<3;++k){a[j][k]=double(m.positions_xyz[3*idx[j]+k])-origin[k];if(!std::isfinite(a[j][k]))fail();}}
  double u[3],v[3];for(int k=0;k<3;++k){u[k]=a[1][k]-a[0][k];v[k]=a[2][k]-a[0][k];}
  double c[3]{u[1]*v[2]-u[2]*v[1],u[2]*v[0]-u[0]*v[2],u[0]*v[1]-u[1]*v[0]};
  if(!(c[0]*c[0]+c[1]*c[1]+c[2]*c[2]>0))fail();
  volume+=a[0][0]*c[0]+a[0][1]*c[1]+a[0][2]*c[2];
  for(int j=0;j<3;++j){uint32_t x=idx[j],y=idx[(j+1)%3];if(x==y)fail();auto& e=edges[std::minmax(x,y)];if(e.count==0)e.face=f;else if(e.count==1)parent[root(f)]=root(e.face);else fail();++e.count;e.orientation+=x<y?1:-1;}
 }
 if(!(volume>0)||!std::isfinite(volume))fail();
 for(const auto& item:edges)if(item.second.count!=2||item.second.orientation!=0)fail();
 for(uint32_t f=1;f<n;++f)if(root(f)!=root(0))fail();
}
inline bool has_optics(const RwRasterRegionalV2* source){return source&&source->base.abi_version==RW_RASTER_REGIONAL_ABI_V3;}
// An optical target still owns its sparse active-lobe mask. Its actual
// Uniform values come from the same complete indexed row when present.
// Inactive medium parameters intentionally retain the target's neutral
// defaults, not arbitrary authored values. No F/D optics are admitted.
inline RwPbrUniformRowV1 indexed_row(const RwPbrUniformRowV1& row,const rw_compiled_material::Request* packet,uint32_t owner){
 if(!packet||!rw_property_index::has_owner(packet->indexed,size_t(packet->indexed_size),owner))return row;
 auto out=row;const auto fail=[](){throw std::runtime_error("RW_PBR_OPTICAL_INDEXED_PARITY");};
 const auto read=[&](uint32_t id){std::array<float,4> v{};if(!rw_property_index::uniform_value(packet->indexed,size_t(packet->indexed_size),owner,id,v))fail();return v;};
 if(!row.header[1]&&!row.header[2])return row; // ordinary owner uses primary indexed reader
 if(!rw_property_index::target_fuzz_inactive_or_absent(packet->indexed,size_t(packet->indexed_size),owner))fail();
 const bool full=(row.header[1]&~(0xf000u|8u|0x07e00000u))==0x1f0f77u;
 const bool transActive=row.values[2][0]<1.f&&row.values[9][0]>0.f;
 const bool sssActive=row.values[2][0]<1.f&&row.values[9][0]<1.f&&row.values[16][0]>0.f;
 for(uint32_t id=0;id<41u;++id){
  if(!(row.header[1+id/32u]&(1u<<(id%32u))))continue;
  if(full&&((!transActive&&(id==10u||id==11u))||(!sssActive&&id>=17u&&id<=20u)))continue;
  const auto v=read(id);if(std::memcmp(v.data(),row.values[id],sizeof(row.values[id])))fail();
  std::copy(v.begin(),v.end(),out.values[id]);
 }
 // An optical indexed row may not introduce an ignored active lobe or
 // legacy normal/emission carrier. Ordinary/coverage owners are unchanged.
 if(full){
  for(uint32_t id:{7u,27u,30u})if(read(id)[0]!=0.f)fail();
  if(!rw_property_index::target_context_admitted(packet->indexed,size_t(packet->indexed_size),owner))fail();
  if(read(rw_property_index::normal_ts)!=std::array<float,4>{0.f,0.f,1.f,0.f}||read(rw_property_index::legacy_emission_color)!=std::array<float,4>{})fail();
  // Atomic optional groups must remain consistent with the admitted mask.
  const auto present=[&](uint32_t id){return (row.header[1+id/32u]&(1u<<(id%32u)))!=0u;};
  const auto scatter=read(12u);
  if(transActive&&row.values[11][0]>0.f&&(scatter[0]!=0.f||scatter[1]!=0.f||scatter[2]!=0.f)&&!present(12u))fail();
  if(transActive&&read(14u)[0]>0.f&&!present(14u))fail();
  if(read(32u)[0]>0.f&&read(33u)[0]>0.f&&!present(32u))fail();
  if(read(21u)[0]>0.f&&!present(21u))fail();
 }
 return out;
}
// Call on validated RegionalV3 and an immutable packet. Ingress also invokes
// the existing complete packet validator; never trust just the image count.
inline bool indexed_scope(const RwRasterRegionalV2* source,const rw_compiled_material::Request* packet){
 if(!packet)return true;
 if(!source||!has_optics(source)||!rw_raster_regional_optics(source)||packet->image_count||packet->execution||!packet->indexed_size||packet->instance_count!=source->base.owner_count||!rw_compiled_material::admit(*packet))return false;
 try{const auto* rows=rw_raster_regional_optics(source);for(uint32_t i=0;i<source->base.owner_count;++i){const auto row=indexed_row(rows[i],packet,i);decode(row);}}catch(const std::exception&){return false;}
 return true;
}
// WB44/45 FINAL reuses the admitted optical event loop, not an opaque
// approximation. Expanded profiles are explicit matched transmission and
// reflective-only events; no recursive ordinary CHS in the RAW state object.
// A referenced owner may never silently lose another physical lobe.
inline bool final_optical_scope(const RwRasterRegionalV2* source,const rw_compiled_material::Request* packet,bool expanded=true){
 if(!has_optics(source))return false;
 const auto* rows=rw_raster_regional_optics(source);const auto& r=source->base;
 if(!rows||!r.spans||!r.span_count||r.span_count>65536u||!r.owner_count||r.owner_count>20000u||!indexed_scope(source,packet))return false;
 try{
  std::vector<uint8_t> supported(r.owner_count,0u);
  for(uint32_t i=0;i<r.owner_count;++i){
   const auto row=indexed_row(rows[i],packet,i);const auto p=decode(row);
   if(p.kind==Coverage&&p.opacity==0.f){supported[i]=1u;continue;}
   if(expanded&&p.kind==Ordinary){
    if(packet&&rw_property_index::has_owner(packet->indexed,size_t(packet->indexed_size),i)){
     bool opaque=true;for(uint32_t id:{9u,16u,32u,35u,36u}){std::array<float,4> v{};
      if(!rw_property_index::uniform_value(packet->indexed,size_t(packet->indexed_size),i,id,v)||v[0]!=(id==35u?1.f:0.f))opaque=false;}
     if(!opaque)continue;
    }
    supported[i]=1u;continue;
   }
   const bool pure=row.header[1]==0x1f0375u&&row.header[2]==0x18u;
   const bool mixed=(row.header[1]&~8u)==0x1f0f77u&&row.header[2]==0x18u;
   if((pure||mixed)&&(expanded||(p.ior==1.f&&p.roughness==0.f))&&p.opacity==1.f&&!p.thin&&
      row.values[2][0]==0.f&&row.values[9][0]==0.f&&row.values[16][0]>0.f&&
      p.coatWeight==0.f)supported[i]=2u;
   // WB45: only explicit event-loop profiles, never the recursive opaque CHS.
   // Matched bulk transmission may coexist with matched SSS. Reflective-only
   // substrate profiles remain in the incident medium (no boundary push).
   if(expanded&&p.kind==Dielectric&&p.opacity==1.f){
    const bool matchedGlass=(row.header[1]==0xf75u||(mixed&&p.transmission==1.f&&p.subsurface==0.f&&p.metalness==0.f))&&row.header[2]==0x18u&&p.ior==1.f&&p.roughness==0.f;
    const bool reflector=(row.header[1]&~(8u|0x07e00000u))==0x1f0f77u&&row.header[2]==0x18u&&p.reflectiveOnly&&
       p.transmission==0.f&&p.subsurface==0.f&&!p.thin;
    if(matchedGlass||reflector)supported[i]=2u;
   }
  }
  bool active=false;
  for(uint32_t j=0;j<r.span_count;++j){const uint32_t i=r.spans[j].owner_index;
   if(i>=r.owner_count||!supported[i])return false;
   active|=supported[i]==2u;
  }
  return active;
 }catch(const std::exception&){return false;}
}
// Referenced ordinary owners require the existing lean FINAL recursion budget.
inline bool final_has_ordinary(const RwRasterRegionalV2* source){
 if(!has_optics(source)||!source->base.spans||!rw_raster_regional_optics(source))return false;
 const auto* rows=rw_raster_regional_optics(source);
 for(uint32_t j=0;j<source->base.span_count;++j){const auto i=source->base.spans[j].owner_index;
  if(i<source->base.owner_count&&rows[i].header[1]==0u&&rows[i].header[2]==0u)return true;}
 return false;
}
inline bool final_sss_scope(const RwRasterRegionalV2* source,const rw_compiled_material::Request* packet){return final_optical_scope(source,packet,false);}
inline void validate(const RwRasterRegionalV2& source,const RwRasterDrawRequestV1& draw){
 if(!has_optics(&source))return;
 const auto* rows=rw_raster_regional_optics(&source);if(!rows)throw std::runtime_error("RW_PBR_SCENE_ROWS_MISSING");
 const auto& r=source.base;std::vector<Profile> profiles;profiles.reserve(r.owner_count);bool any=false;
 for(uint32_t i=0;i<r.owner_count;++i){auto p=decode(rows[i]);any|=p.kind!=Ordinary;profiles.push_back(p);
  if(p.kind==Dielectric&&(r.owners[i].metallic!=0||r.owners[i].clearcoat!=0||r.owners[i].reserved!=0||source.emission_colors[i].enabled))throw std::runtime_error("RW_PBR_SCENE_DIELECTRIC_LEGACY_LOBES");}
 if(!any)throw std::runtime_error("RW_PBR_SCENE_EMPTY_OPTICAL_EXTENSION");
 // The new matched rough-diffuse/SSS route is valid only in an
 // index-matched surrounding medium. Conservatively reject any unmatched
 // bulk optical owner in this scene rather than assume non-overlap.
 bool matchedRoughSss=false,unmatchedBulk=false;
 for(const auto& p:profiles){
  matchedRoughSss|=p.mixed&&p.metalness==0.f&&p.transmission==0.f&&p.ior==1.f&&p.roughness==0.f&&p.diffuseRoughness>0.f&&p.subsurface>0.f&&p.subsurface<1.f;
  if(p.kind==Dielectric&&!p.thin&&!p.reflectiveOnly)unmatchedBulk|=p.spectralIor[0]!=1.f||p.spectralIor[1]!=1.f||p.spectralIor[2]!=1.f;
 }
 if(matchedRoughSss&&unmatchedBulk)throw std::runtime_error("RW_PBR_SCENE_MATCHED_SSS_SURROUNDING_IOR");
 for(uint32_t i=0;i<r.instance_count;++i){const auto& ir=r.instances[i];const auto* first=r.spans+ir.first_span;uint32_t solid=UINT32_MAX;
  for(uint32_t j=0;j<ir.span_count;++j){auto owner=first[j].owner_index;auto p=profiles[owner];if(p.kind==Dielectric&&!p.thin&&!p.reflectiveOnly)solid=owner;}
  if(solid!=UINT32_MAX){for(uint32_t j=0;j<ir.span_count;++j)if(first[j].owner_index!=solid)throw std::runtime_error("RW_PBR_SCENE_SOLID_OWNER_MIXED");validate_shell(draw.meshes[ir.mesh_index],draw.instances[i]);}
 }
}
}
