#pragma once
// RC15 WebView2 <-> authoritative Rust Document JSON-lines transport validation.
// This module is not used for GPU pixels or native handles.
#include <string>
#include <cwchar>
#include <windows.h>
namespace rw_rc15 {
inline bool decodeRequest(const wchar_t* wire,std::string& utf8){
 if(!wire || std::wcsncmp(wire,L"RWI15|",6)!=0)return false;
 const wchar_t* json=wire+6;
 const size_t len=std::wcslen(json);
 if(len<12||len>4*1024*1024||json[0]!=L'{'||json[len-1]!=L'}')return false;
 const int bytes=WideCharToMultiByte(CP_UTF8,WC_ERR_INVALID_CHARS,json,static_cast<int>(len),nullptr,0,nullptr,nullptr);
 if(bytes<=0||bytes>4*1024*1024)return false;
 utf8.resize(static_cast<size_t>(bytes));
 return WideCharToMultiByte(CP_UTF8,WC_ERR_INVALID_CHARS,json,static_cast<int>(len),utf8.data(),bytes,nullptr,nullptr)==bytes;
}
inline bool validResponseLine(const std::string& line){
 return line.size()>=30&&line.size()<=16*1024*1024&&line.front()=='{'&&line.back()=='}'&&
   line.find("rw.kernel.max.document-response/0.1")!=std::string::npos;
}
inline std::wstring utf8ToWide(const std::string& json){
 if(json.empty()||json.size()>16*1024*1024)return {};
 const int chars=MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,json.data(),static_cast<int>(json.size()),nullptr,0);
 if(chars<=0)return {};
 std::wstring out(static_cast<size_t>(chars),L'\0');
 if(MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,json.data(),static_cast<int>(json.size()),out.data(),chars)!=chars)return {};
 return out;
}
}
