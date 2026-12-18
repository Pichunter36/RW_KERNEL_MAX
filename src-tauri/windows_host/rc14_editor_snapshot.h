#pragma once
// RC14 portable editor bridge DTO. Only geometry/camera values cross the wire.
// No HWND, DOM, WebView2, COM, shader, or Tauri types in this header.
#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstdlib>
#include <cerrno>
#include <cwchar>
#include <limits>
#include <memory>
#include <cstring>
#include <string>
#include <vector>
namespace rw_rc14 {
struct Camera {
 uint64_t generation=0;
 std::array<float,3> origin{},target{},up{};
 bool ortho=true; float half_span=1;
};
struct Mesh {
 std::vector<float> positions;
 std::vector<uint32_t> indices;
 std::array<float,12> transform{};
 std::array<float,3> color{};
};
struct Scene {
 uint64_t generation=0;
 std::vector<Mesh> objects;
 uint64_t geometry_hash=14695981039346656037ull;
};
struct OutputSize {uint32_t width=0,height=0;float scale_x=1,scale_y=1;};
inline bool outputSize(uint32_t desiredW,uint32_t desiredH,OutputSize& out){
 if(!desiredW||!desiredH||desiredW>32768||desiredH>32768)return false;
 const double factor=std::min({1.0,1920.0/double(desiredW),1080.0/double(desiredH),
    std::sqrt(2073600.0/(double(desiredW)*desiredH))});
 uint32_t w=std::max(1u,static_cast<uint32_t>(std::floor(desiredW*factor)));
 uint32_t h=std::max(1u,static_cast<uint32_t>(std::floor(desiredH*factor)));
 if(w>1920||h>1080||uint64_t(w)*h>2073600)return false;
 out={w,h,float(desiredW)/w,float(desiredH)/h};return true;
}
inline std::vector<std::wstring> split(const wchar_t* w,size_t limit=400000){
 std::vector<std::wstring> tokens;
 if(!w)return tokens;
 const size_t len=std::wcslen(w);
 if(len>limit)return {};
 const wchar_t* start=w;
 for(const wchar_t* p=w; ;++p){
  if(*p==L'|'||*p==0){tokens.emplace_back(start,p-start);start=p+1;}
  if(*p==0)break;
 }
 return tokens;
}
inline bool integer(const std::wstring& s,uint64_t& out){
 if(s.empty()||s[0]<L'0'||s[0]>L'9'||s.size()>20)return false;
 uint64_t v=0;
 for(wchar_t c:s){if(c<L'0'||c>L'9')return false;
  const unsigned n=unsigned(c-L'0');if(v>(UINT64_MAX-n)/10)return false;v=v*10+n;}
 out=v;return true;
}
inline bool real(const std::wstring& s,float& out){
 if(s.empty()||s.size()>64)return false;
 wchar_t* tail=nullptr;errno=0;
 const double d=std::wcstod(s.c_str(),&tail);
 if(errno==ERANGE||!tail||*tail||!std::isfinite(d)||std::abs(d)>1e8)return false;
 out=static_cast<float>(d);return std::isfinite(out);
}
inline uint64_t hashBytes(uint64_t value,uint32_t word){
 for(unsigned b=0;b<4;b++){value^=static_cast<uint8_t>((word>>(b*8))&255);value*=1099511628211ull;}
 return value;
}
inline bool parseCamera(const wchar_t* wire,Camera& out){
 const auto t=split(wire,2000);
 if(t.size()!=13||t[0]!=L"RWC14")return false;
 uint64_t generation=0,ortho=0;
 if(!integer(t[1],generation)||generation==0||!integer(t[11],ortho)||ortho>1)return false;
 Camera c{};c.generation=generation;c.ortho=ortho==1;
 std::array<float,10> fields{};
 for(size_t i=0;i<9;i++)if(!real(t[i+2],fields[i]))return false;
 if(!real(t[12],fields[9])||fields[9]<=0)return false;
 for(size_t i=0;i<3;i++){c.origin[i]=fields[i];c.target[i]=fields[i+3];c.up[i]=fields[i+6];}
 c.half_span=fields[9];
 const float d=std::sqrt(std::pow(c.origin[0]-c.target[0],2)+std::pow(c.origin[1]-c.target[1],2)+std::pow(c.origin[2]-c.target[2],2));
 if(d<1e-4f)return false;
 out=c;return true;
}
inline bool parseScene(const wchar_t* wire,Scene& out){
 const auto t=split(wire,1000000);
 if(t.size()<3||t[0]!=L"RWS14")return false;
 uint64_t gen=0,count=0;
 if(!integer(t[1],gen)||gen==0||!integer(t[2],count)||count>32)return false;
 Scene scene{};scene.generation=gen;
 size_t pos=3,totalVerts=0,totalIndices=0;
 for(size_t object=0;object<count;object++){
  if(pos+17>t.size())return false;
  uint64_t vertices=0,indices=0;
  if(!integer(t[pos++],vertices)||!integer(t[pos++],indices)||vertices<3||indices<3||
     vertices>12000||indices>72000||indices%3)return false;
  totalVerts+=size_t(vertices);totalIndices+=size_t(indices);
  if(totalVerts>12000||totalIndices>72000)return false;
  if(pos+15+3*vertices+indices>t.size())return false;
  Mesh m{};
  for(float &v:m.transform)if(!real(t[pos++],v))return false;
  for(float &v:m.color)if(!real(t[pos++],v)||v<0||v>1)return false;
  m.positions.resize(vertices*3);m.indices.resize(indices);
  scene.geometry_hash=hashBytes(scene.geometry_hash,static_cast<uint32_t>(vertices));
  scene.geometry_hash=hashBytes(scene.geometry_hash,static_cast<uint32_t>(indices));
  for(float &v:m.positions){if(!real(t[pos++],v))return false;
   uint32_t bits=0;static_assert(sizeof(bits)==sizeof(v),"float bits");
   std::memcpy(&bits,&v,4);scene.geometry_hash=hashBytes(scene.geometry_hash,bits);}
  for(uint32_t &v:m.indices){uint64_t index=0;
   if(!integer(t[pos++],index)||index>=vertices)return false;
   v=static_cast<uint32_t>(index);scene.geometry_hash=hashBytes(scene.geometry_hash,v);}
  scene.objects.push_back(std::move(m));
 }
 if(pos!=t.size())return false;
 out=std::move(scene);return true;
}
}
