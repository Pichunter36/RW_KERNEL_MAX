// WIC only for bounded, static JPEG/TIFF. No implicit ICC transform, alpha
// premultiplication, palette expansion or high-precision truncation.
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <wincodec.h>
#include <propidl.h>
#include <wrl/client.h>
#include <cstdint>
using Microsoft::WRL::ComPtr;
struct RW_WicInfo { uint32_t width,height,channels,depth; };
struct Apartment { HRESULT hr=CoInitializeEx(nullptr,COINIT_MULTITHREADED); ~Apartment(){if(SUCCEEDED(hr))CoUninitialize();} };
extern "C" int rw_texture_wic_decode(const uint8_t* src,uint32_t len,uint32_t kind,RW_WicInfo* info,uint8_t* out,uint32_t cap){
    if(!src||!info||!len||len>80u*1024u*1024u||(kind!=1&&kind!=2))return 1;
    Apartment apartment;if(FAILED(apartment.hr)&&apartment.hr!=RPC_E_CHANGED_MODE)return 2;
    ComPtr<IWICImagingFactory> factory; if(FAILED(CoCreateInstance(CLSID_WICImagingFactory,nullptr,CLSCTX_INPROC_SERVER,IID_PPV_ARGS(factory.GetAddressOf()))))return 2;
    ComPtr<IWICStream> stream; if(FAILED(factory->CreateStream(stream.GetAddressOf()))||FAILED(stream->InitializeFromMemory(const_cast<BYTE*>(src),len)))return 3;
    ComPtr<IWICBitmapDecoder> decoder;if(FAILED(factory->CreateDecoderFromStream(stream.Get(),nullptr,WICDecodeMetadataCacheOnDemand,decoder.GetAddressOf())))return 3;
    GUID container{};if(FAILED(decoder->GetContainerFormat(&container))||!IsEqualGUID(container,kind==1?GUID_ContainerFormatJpeg:GUID_ContainerFormatTiff))return 4;
    UINT count=0;if(FAILED(decoder->GetFrameCount(&count))||count!=1)return 5;
    ComPtr<IWICBitmapFrameDecode> frame;if(FAILED(decoder->GetFrame(0,frame.GetAddressOf())))return 3;
    UINT w=0,h=0;if(FAILED(frame->GetSize(&w,&h))||!w||!h||w>4096||h>4096)return 6;
    // Reject non-default EXIF/TIFF orientation rather than silently flipping a data map.
    ComPtr<IWICMetadataQueryReader> meta;if(SUCCEEDED(frame->GetMetadataQueryReader(meta.GetAddressOf()))){
        PROPVARIANT value{};const HRESULT q=meta->GetMetadataByName(kind==1?L"/app1/ifd/{ushort=274}":L"/ifd/{ushort=274}",&value);
        const bool bad=SUCCEEDED(q)&&!((value.vt==VT_UI2&&value.uiVal==1)||(value.vt==VT_UI4&&value.ulVal==1));PropVariantClear(&value);if(bad)return 7;
    }
    UINT contexts=0;if(SUCCEEDED(frame->GetColorContexts(0,nullptr,&contexts))&&contexts){
        // ICC and non-sRGB color contexts require a dedicated color-management policy.
        if(contexts>16)return 8;IWICColorContext* ptrs[16]{};ComPtr<IWICColorContext> owned[16];
        for(UINT i=0;i<contexts;++i){if(FAILED(factory->CreateColorContext(owned[i].GetAddressOf())))return 8;ptrs[i]=owned[i].Get();}
        UINT actual=0;if(FAILED(frame->GetColorContexts(contexts,ptrs,&actual))||actual>contexts)return 8;
        for(UINT i=0;i<actual;++i){WICColorContextType type=WICColorContextUninitialized;if(FAILED(owned[i]->GetType(&type)))return 8;
            if(type==WICColorContextProfile)return 8;if(type==WICColorContextExifColorSpace){UINT cs=0;if(FAILED(owned[i]->GetExifColorSpace(&cs))||cs!=1)return 8;}}
    }
    WICPixelFormatGUID fmt{};if(FAILED(frame->GetPixelFormat(&fmt)))return 9;
    const GUID* target=nullptr;UINT c=0,depth=8;
    if(IsEqualGUID(fmt,GUID_WICPixelFormat8bppGray)){target=&GUID_WICPixelFormat8bppGray;c=1;}
    else if(IsEqualGUID(fmt,GUID_WICPixelFormat16bppGray)){target=&GUID_WICPixelFormat16bppGray;c=1;depth=16;}
    else if(IsEqualGUID(fmt,GUID_WICPixelFormat24bppBGR)||IsEqualGUID(fmt,GUID_WICPixelFormat24bppRGB)||IsEqualGUID(fmt,GUID_WICPixelFormat32bppBGR)){target=&GUID_WICPixelFormat24bppRGB;c=3;}
    else if(IsEqualGUID(fmt,GUID_WICPixelFormat32bppBGRA)||IsEqualGUID(fmt,GUID_WICPixelFormat32bppRGBA)){target=&GUID_WICPixelFormat32bppRGBA;c=4;}
    else if(IsEqualGUID(fmt,GUID_WICPixelFormat48bppRGB)||IsEqualGUID(fmt,GUID_WICPixelFormat48bppBGR)){target=&GUID_WICPixelFormat48bppRGB;c=3;depth=16;}
    else if(IsEqualGUID(fmt,GUID_WICPixelFormat64bppRGBA)||IsEqualGUID(fmt,GUID_WICPixelFormat64bppBGRA)){target=&GUID_WICPixelFormat64bppRGBA;c=4;depth=16;}
    else return 9;
    const UINT stride=w*c*(depth/8),bytes=stride*h;RW_WicInfo result{w,h,c,depth};
    if(!out){*info=result;return 0;}
    if(cap!=bytes||info->width!=w||info->height!=h||info->channels!=c||info->depth!=depth)return 10;
    if(IsEqualGUID(fmt,*target))return SUCCEEDED(frame->CopyPixels(nullptr,stride,bytes,out))?0:11;
    ComPtr<IWICFormatConverter> convert;if(FAILED(factory->CreateFormatConverter(convert.GetAddressOf())))return 9;
    BOOL can=FALSE;if(FAILED(convert->CanConvert(fmt,*target,&can))||!can||FAILED(convert->Initialize(frame.Get(),*target,WICBitmapDitherTypeNone,nullptr,0.0,WICBitmapPaletteTypeCustom)))return 9;
    return SUCCEEDED(convert->CopyPixels(nullptr,stride,bytes,out))?0:11;
}
