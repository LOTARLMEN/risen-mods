#include "frame.h"
#include "common.h"
#include "d3d9_hook.h"
#include <wincodec.h>
#include <wrl/client.h>
#include <atomic>
#include <cstdio>
#include <vector>
#include <exception>

#pragma comment(lib,"ole32.lib")
#pragma comment(lib,"windowscodecs.lib")

using Microsoft::WRL::ComPtr;
namespace {
enum FrameState {Idle,Pending,Reading,Ready};
std::atomic<int> g_state{Idle};
HANDLE g_done;
bool g_installed;
HRESULT g_result;
UINT g_width,g_height;
std::vector<BYTE> g_pixels; // copied BGRA, owned by renderer until Ready, then pipe worker until Idle
wchar_t g_directory[MAX_PATH];
unsigned g_serial;

HRESULT ReadPixels(IDirect3DDevice9* device) {
    ComPtr<IDirect3DSurface9> back,resolved,system;
    HRESULT hr=device->GetBackBuffer(0,0,D3DBACKBUFFER_TYPE_MONO,&back);
    if(FAILED(hr))return hr;
    D3DSURFACE_DESC desc{};hr=back->GetDesc(&desc);if(FAILED(hr))return hr;
    if((desc.Format!=D3DFMT_X8R8G8B8&&desc.Format!=D3DFMT_A8R8G8B8)||!desc.Width||!desc.Height||
       desc.Width>16384||desc.Height>16384||static_cast<size_t>(desc.Width)*desc.Height>64*1024*1024)return E_INVALIDARG;
    IDirect3DSurface9* source=back.Get();
    if(desc.MultiSampleType!=D3DMULTISAMPLE_NONE) {
        hr=device->CreateRenderTarget(desc.Width,desc.Height,desc.Format,D3DMULTISAMPLE_NONE,0,FALSE,&resolved,nullptr);
        if(FAILED(hr))return hr;
        hr=device->StretchRect(back.Get(),nullptr,resolved.Get(),nullptr,D3DTEXF_NONE);
        if(FAILED(hr))return hr;
        source=resolved.Get();
    }
    hr=device->CreateOffscreenPlainSurface(desc.Width,desc.Height,desc.Format,D3DPOOL_SYSTEMMEM,&system,nullptr);
    if(FAILED(hr))return hr;
    hr=device->GetRenderTargetData(source,system.Get());if(FAILED(hr))return hr;
    // Allocate before LockRect, so a failed allocation cannot leave the surface locked.
    g_pixels.resize(static_cast<size_t>(desc.Width)*desc.Height*4);
    D3DLOCKED_RECT locked{};hr=system->LockRect(&locked,nullptr,D3DLOCK_READONLY);
    if(FAILED(hr))return hr;
    for(UINT y=0;y<desc.Height;++y) {
        BYTE* row=g_pixels.data()+static_cast<size_t>(y)*desc.Width*4;
        memcpy(row,static_cast<const BYTE*>(locked.pBits)+static_cast<ptrdiff_t>(y)*locked.Pitch,desc.Width*4);
        for(UINT x=0;x<desc.Width;++x)row[x*4+3]=255; // backbuffer alpha is not meaningful
    }
    hr=system->UnlockRect();g_width=desc.Width;g_height=desc.Height;return hr;
}
HRESULT ReadPixelsGuarded(IDirect3DDevice9* device) {
    __try {return ReadPixels(device);}
    __except(GetExceptionCode()==0xe06d7363?EXCEPTION_CONTINUE_SEARCH:EXCEPTION_EXECUTE_HANDLER) {return E_FAIL;}
}
void BeforePresent(IDirect3DDevice9* device) {
    int pending=Pending;if(!g_state.compare_exchange_strong(pending,Reading))return;
    try {g_result=ReadPixelsGuarded(device);}catch(const std::exception&) {g_result=E_OUTOFMEMORY;}
    g_state=Ready;SetEvent(g_done);
}
void BeforeReset() {
    int pending=Pending;if(!g_state.compare_exchange_strong(pending,Reading))return;
    g_result=D3DERR_DEVICELOST;g_state=Ready;SetEvent(g_done);
}
HRESULT WritePng(const wchar_t* path,unsigned requested) {
    ComPtr<IWICImagingFactory> factory;
    HRESULT hr=CoCreateInstance(CLSID_WICImagingFactory,nullptr,CLSCTX_INPROC_SERVER,IID_PPV_ARGS(&factory));
    if(FAILED(hr))return hr;
    ComPtr<IWICBitmap> bitmap;
    hr=factory->CreateBitmapFromMemory(g_width,g_height,GUID_WICPixelFormat32bppBGRA,g_width*4,
        static_cast<UINT>(g_pixels.size()),g_pixels.data(),&bitmap);if(FAILED(hr))return hr;
    UINT width=(requested<g_width?requested:g_width);
    UINT height=static_cast<UINT>((static_cast<unsigned long long>(g_height)*width+g_width/2)/g_width);
    if(!height)height=1;
    ComPtr<IWICBitmapScaler> scaler;
    hr=factory->CreateBitmapScaler(&scaler);if(FAILED(hr))return hr;
    hr=scaler->Initialize(bitmap.Get(),width,height,WICBitmapInterpolationModeFant);if(FAILED(hr))return hr;
    ComPtr<IWICBitmapSource> rgb;
    hr=WICConvertBitmapSource(GUID_WICPixelFormat24bppBGR,scaler.Get(),&rgb);if(FAILED(hr))return hr;
    ComPtr<IWICStream> stream;hr=factory->CreateStream(&stream);if(FAILED(hr))return hr;
    hr=stream->InitializeFromFilename(path,GENERIC_WRITE);if(FAILED(hr))return hr;
    ComPtr<IWICBitmapEncoder> encoder;
    hr=factory->CreateEncoder(GUID_ContainerFormatPng,nullptr,&encoder);if(FAILED(hr))return hr;
    hr=encoder->Initialize(stream.Get(),WICBitmapEncoderNoCache);if(FAILED(hr))return hr;
    ComPtr<IWICBitmapFrameEncode> frame;
    hr=encoder->CreateNewFrame(&frame,nullptr);if(FAILED(hr))return hr;
    hr=frame->Initialize(nullptr);if(FAILED(hr))return hr;
    hr=frame->SetSize(width,height);if(FAILED(hr))return hr;
    WICPixelFormatGUID format=GUID_WICPixelFormat24bppBGR;
    hr=frame->SetPixelFormat(&format);if(FAILED(hr)||format!=GUID_WICPixelFormat24bppBGR)return E_FAIL;
    hr=frame->WriteSource(rgb.Get(),nullptr);if(FAILED(hr))return hr;
    hr=frame->Commit();if(FAILED(hr))return hr;
    return encoder->Commit();
}
}

bool LiveFrameInstall(HINSTANCE instance) {
    wchar_t module[MAX_PATH],target[MAX_PATH];
    DWORD n=GetModuleFileNameW(instance,module,MAX_PATH);if(!n||n>=MAX_PATH)return false;
    while(n&&module[n-1]!=L'\\')--n;module[n]=0;
    int count=swprintf_s(target,L"%s..\\..\\risen-mods\\build\\live",module);
    if(count<0)return false;
    n=GetFullPathNameW(target,MAX_PATH,g_directory,nullptr);if(!n||n>=MAX_PATH)return false;
    g_done=CreateEventW(nullptr,TRUE,FALSE,nullptr);if(!g_done)return false;
    D3D9Callbacks callbacks{};callbacks.onBeforeReset=BeforeReset;callbacks.onBeforePresent=BeforePresent;
    g_installed=D3D9HookInstall(callbacks);
    if(!g_installed){CloseHandle(g_done);g_done=nullptr;}
    return g_installed;
}

bool LiveFrameCapture(unsigned width,char* path,size_t pathSize,char* error,size_t errorSize) {
    if(width<64||width>2560){snprintf(error,errorSize,"width must be 64..2560");return false;}
    if(!g_installed){snprintf(error,errorSize,"frame hook unavailable");return false;}
    ResetEvent(g_done);g_state=Pending;
    if(WaitForSingleObject(g_done,2000)!=WAIT_OBJECT_0) {
        int pending=Pending;
        if(g_state.compare_exchange_strong(pending,Idle)) {
            snprintf(error,errorSize,"frame timeout: no Present (minimized or loading?)");return false;
        }
        WaitForSingleObject(g_done,INFINITE); // renderer already owns the buffers: do not race its readback
    }
    HRESULT hr=g_result;
    wchar_t output[MAX_PATH]{};
    if(SUCCEEDED(hr)) {
        if(!CreateDirectoryW(g_directory,nullptr)&&GetLastError()!=ERROR_ALREADY_EXISTS)hr=HRESULT_FROM_WIN32(GetLastError());
        if(SUCCEEDED(hr)) {
            SYSTEMTIME time;GetLocalTime(&time);
            int n=swprintf_s(output,L"%s\\frame-%04u%02u%02u-%02u%02u%02u-%03u-%lu-%u.png",g_directory,
                time.wYear,time.wMonth,time.wDay,time.wHour,time.wMinute,time.wSecond,time.wMilliseconds,GetCurrentProcessId(),++g_serial);
            if(n<0)hr=HRESULT_FROM_WIN32(ERROR_FILENAME_EXCED_RANGE);
            else {
                HRESULT com=CoInitializeEx(nullptr,COINIT_MULTITHREADED);
                hr=SUCCEEDED(com)?WritePng(output,width):com;
                if(SUCCEEDED(com))CoUninitialize();
            }
        }
    }
    std::vector<BYTE>().swap(g_pixels);g_state=Idle;
    if(SUCCEEDED(hr)&&!WideCharToMultiByte(CP_UTF8,0,output,-1,path,static_cast<int>(pathSize),nullptr,nullptr))hr=E_FAIL;
    if(FAILED(hr)) {
        if(output[0])DeleteFileW(output);
        snprintf(error,errorSize,"frame capture failed (0x%08lX)",static_cast<unsigned long>(hr));return false;
    }
    return true;
}
