#pragma once
#include <array>
#include <cmath>
#include <cstddef>
#include <limits>
#include <cstdint>
#include <vector>
namespace rw_optical_reference_qa {
using Vec=std::array<float,4>;
struct Query{Vec interface_values,color_depth,path_thin;};
struct Result{Vec powers,attenuation,transmitted,absorbed;};
static_assert(sizeof(Query)==48&&sizeof(Result)==64,"MG02R structured/byte carrier");
struct Case{const char* name;Query query;Result expected;bool exiting=false;};
inline constexpr Result invalid{{0,0,0,0},{0,0,0,0},{0,0,0,-1},{0,0,0,0}};
inline const std::array<Case,13> cases{{
 {"clear",{{1,1,1.5f,1},{1,1,1,10},{0,0,0,0}},{{0,.04f,.96f,.04f},{1,1,1,1},{.96f,.96f,.96f,1},{0,0,0,0}}},
 {"cutout",{{1,1,1.5f,0},{1,1,1,10},{0,0,0,0}},{{1,0,0,.04f},{1,1,1,1},{0,0,0,1},{0,0,0,0}}},
 {"coverage",{{1,1,1.5f,.25f},{1,1,1,10},{0,0,0,0}},{{.75f,.01f,.24f,.04f},{1,1,1,1},{.24f,.24f,.24f,1},{0,0,0,0}}},
 {"absorption",{{1,1,1.5f,1},{.5f,.8f,1,10},{20,0,0,0}},{{0,.04f,.96f,.04f},{.25f,.64f,1,1},{.24f,.6144f,.96f,1},{.72f,.3456f,0,0}}},
 {"tir",{{.5f,1.5f,1,1},{1,1,1,10},{0,0,0,0}},{{0,1,0,1},{1,1,1,-1},{0,0,0,1},{0,0,0,1}},true},
 {"thin",{{1,1,1.5f,1},{1,1,1,10},{0,1,0,0}},{{0,2.f/26.f,24.f/26.f,.04f},{1,1,1,1},{24.f/26.f,24.f/26.f,24.f/26.f,1},{0,0,0,0}}},
 {"matched-grazing",{{0,1,1,1},{1,1,1,10},{0,0,0,0}},{{0,0,1,0},{1,1,1,0},{1,1,1,1},{0,0,0,0}}},
 // Independent analytic 60-degree incidence (air -> n=1.5).
 {"oblique",{{.5f,1,1.5f,1},{1,1,1,10},{0,0,0,0}},{{0,.089186713f,.910813287f,.089186713f},{1,1,1,.816496581f},{.910813287f,.910813287f,.910813287f,1},{0,0,0,0}}},
 {"bad-coverage",{{1,1,1.5f,1.1f},{1,1,1,10},{0,0,0,0}},invalid},
 {"bad-depth",{{1,1,1.5f,1},{1,1,1,0},{0,0,0,0}},invalid},
 {"bad-tint",{{1,1,1.5f,1},{0,1,1,10},{0,0,0,0}},invalid},
 {"bad-thin",{{1,1,1.5f,1},{1,1,1,10},{1,1,0,0}},invalid},
 {"bad-ior",{{1,0,1.5f,1},{1,1,1,10},{0,0,0,0}},invalid}
}};
// Exact wire layout shared with Rust UniformRow and HLSL. Query context is
// deliberately not part of the material row. Analytic Case stays independent.
struct UniformRow{std::array<uint32_t,4> header;std::array<Vec,41> values;};
struct WireQuery{UniformRow material;Vec context;};
static_assert(sizeof(UniformRow)==672&&offsetof(UniformRow,values)==16&&sizeof(WireQuery)==688&&offsetof(WireQuery,context)==672,"RW_PBR Uniform v1 carrier");
struct WireCase{const char* name;WireQuery query;Result expected;};
inline WireQuery pack(const Case& c){
 WireQuery w{};w.material.header={0x00010001u,0xf75u,0x18u,0u};auto& p=w.material.values;const auto& q=c.query;
 p[0][0]=1;p[4][0]=1;p[5]={1,1,1,0};p[8][0]=q.interface_values[c.exiting?1:2];p[9][0]=1;
 p[10]={q.color_depth[0],q.color_depth[1],q.color_depth[2],0};p[11][0]=q.color_depth[3];
 p[35][0]=q.interface_values[3];p[36][0]=q.path_thin[1];
 w.context={q.interface_values[0],q.interface_values[c.exiting?2:1],c.exiting?1.f:0.f,q.path_thin[0]};return w;
}
inline std::vector<WireCase> wire_cases(){
 std::vector<WireCase> rows;for(const auto& c:cases)rows.push_back({c.name,pack(c),c.expected});
 auto add=[&](const char* name,WireQuery q){rows.push_back({name,q,invalid});};
 auto q=pack(cases[0]);q.material.header[0]=0;add("bad-abi",q);
 q=pack(cases[0]);q.material.header[2]&=~8u;add("missing-opacity",q);
 q=pack(cases[0]);q.material.header[1]|=2u;add("unexpected-property",q);
 q=pack(cases[0]);q.material.values[1][0]=.5f;add("absent-nonzero",q);
 q=pack(cases[0]);q.material.values[8][1]=1;add("reserved-lane",q);
 q=pack(cases[0]);q.material.values[6][0]=.2f;add("unqualified-roughness",q);
 q=pack(cases[0]);q.material.header[3]=1;add("reserved-header",q);
 q=pack(cases[0]);q.material.values[35][0]=std::numeric_limits<float>::quiet_NaN();add("nonfinite-coverage",q);
 q=pack(cases[5]);q.context[2]=1;add("thin-exit",q);
 return rows;
}
inline bool matches(const Result& a,const Result& b,float& max_error){
 const std::array<Vec,4> actual{a.powers,a.attenuation,a.transmitted,a.absorbed},expected{b.powers,b.attenuation,b.transmitted,b.absorbed};
 for(std::size_t row=0;row<4;++row)for(std::size_t c=0;c<4;++c){const float e=std::abs(actual[row][c]-expected[row][c]);if(!std::isfinite(e)||e>((row>=2&&c==3)?0.f:2e-5f))return false;if(e>max_error)max_error=e;}
 if(a.transmitted[3]==1){for(std::size_t i=0;i<3;++i)if(std::abs(a.powers[0]+a.powers[1]+a.transmitted[i]+a.absorbed[i]-1)>2e-5f)return false;}
 return true;
}
}
