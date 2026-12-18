#pragma once
// RC11 portable layout bridge. No D3D, Tauri or DOM dependencies.
#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cwchar>
struct RwRc11ViewportCss { uint64_t generation=0; double left=0,top=0,width=0,height=0,windowWidth=0,windowHeight=0; };
struct RwRc11ViewportPixels { int x=0,y=0,width=0,height=0; };
inline bool rwRc11ParseViewport(const wchar_t* wire,RwRc11ViewportCss& candidate){
 if(!wire || std::wcsncmp(wire,L"RWV1|",5)!=0)return false;
 unsigned long long seq=0;int end=0;
 const int fields=std::swscanf(wire,L"RWV1|%llu|%lf|%lf|%lf|%lf|%lf|%lf%n",
  &seq,&candidate.left,&candidate.top,&candidate.width,&candidate.height,&candidate.windowWidth,&candidate.windowHeight,&end);
 if(fields!=7||end<1||wire[end]!=0||seq==0)return false;
 const double a[]={candidate.left,candidate.top,candidate.width,candidate.height,candidate.windowWidth,candidate.windowHeight};
 for(double v:a)if(!std::isfinite(v))return false;
 if(candidate.width<1||candidate.height<1||candidate.windowWidth<1||candidate.windowHeight<1||
    candidate.width>32768||candidate.height>32768||candidate.windowWidth>32768||candidate.windowHeight>32768||
    candidate.left< -4096||candidate.top< -4096)return false;
 candidate.generation=static_cast<uint64_t>(seq);return true;
}
inline bool rwRc11CssToPixels(const RwRc11ViewportCss& css,int clientW,int clientH,RwRc11ViewportPixels& out){
 if(clientW<=0||clientH<=0||clientW>32768||clientH>32768||css.windowWidth<=0||css.windowHeight<=0)return false;
 const double sx=double(clientW)/css.windowWidth,sy=double(clientH)/css.windowHeight;
 const auto pixel=[&](double v,double scale){return static_cast<int>(std::round(v*scale));};
 const int x=std::clamp(pixel(css.left,sx),0,clientW);
 const int y=std::clamp(pixel(css.top,sy),0,clientH);
 const int w=std::clamp(pixel(css.width,sx),0,std::min(8192,clientW-x));
 const int h=std::clamp(pixel(css.height,sy),0,std::min(8192,clientH-y));
 if(w<1||h<1)return false;
 out={x,y,w,h};return true;
}
