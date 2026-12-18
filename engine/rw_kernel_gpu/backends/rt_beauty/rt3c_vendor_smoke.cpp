// RC83-RT3C1: link/load real pinned NRD 4.18 / NRI v191 release binaries.
// This is a vendor API *instance* proof, NOT an NRD GPU-dispatch acceptance.
#include "NRD.h"
#include "NRI.h"
#include <Windows.h>
#include <cstdio>
#include <filesystem>
#include <string>
static_assert(NRD_VERSION_MAJOR==4 && NRD_VERSION_MINOR==18 && NRD_VERSION_BUILD==0,
              "Requires NVIDIA NRD 4.18.0");
static_assert(NRI_VERSION==191,"Requires NVIDIA NRI v191");
int main(){
    wchar_t exe[32768]{};
    DWORD n=GetModuleFileNameW(nullptr,exe,32768);
    if(!n||n>=32768){std::fputs("[FAIL] RC83_RT3C1_EXE_PATH\n",stderr);return 1;}
    const auto nriPath=std::filesystem::path(exe).parent_path()/L"NRI.dll";
    // Absolute path: never pick up a different installed vendor version from PATH.
    HMODULE nri=LoadLibraryExW(nriPath.c_str(),nullptr,LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR|LOAD_LIBRARY_SEARCH_DEFAULT_DIRS);
    if(!nri){std::fputs("[FAIL] RC83_RT3C1_NRI_RELEASE_LOAD\n",stderr);return 2;}
    const nrd::LibraryDesc* vendor=nrd::GetLibraryDesc();
    if(vendor && (static_cast<unsigned>(vendor->normalEncoding)!=4u ||
                  static_cast<unsigned>(vendor->roughnessEncoding)!=1u)){
        std::fputs("[FAIL] RW_S19D_VENDOR_ENCODING_NOT_4_1\n",stderr);
        FreeLibrary(nri);return 6;
    }
    if(vendor==nullptr){
        std::fputs("[FAIL] RC83_RT3C1_NRD_LIBRARY_DESC\n",stderr);
        FreeLibrary(nri);return 3;
    }
    nrd::DenoiserDesc denoiser{};
    denoiser.identifier=83;
    denoiser.denoiser=nrd::Denoiser::RELAX_DIFFUSE_SPECULAR;
    nrd::InstanceCreationDesc desc{};
    desc.denoisers=&denoiser;
    desc.denoisersNum=1;
    nrd::Instance* instance=nullptr;
    const auto result=nrd::CreateInstance(desc,instance);
    if(result!=nrd::Result::SUCCESS||!instance){
        std::fputs("[FAIL] RC83_RT3C1_NRD_RELAX_INSTANCE_CREATE\n",stderr);
        FreeLibrary(nri);return 4;
    }
    const bool valid=nrd::GetInstanceDesc(*instance)!=nullptr;
    nrd::DestroyInstance(*instance);
    FreeLibrary(nri);
    if(!valid){std::fputs("[FAIL] RC83_RT3C1_NRD_INSTANCE_DESC\n",stderr);return 5;}
    std::puts("[PASS] RC83_RT3C1_NRDNRI_RELEASE_INSTANCE; gpuDispatch=NOT_TESTED");
    return 0;
}
