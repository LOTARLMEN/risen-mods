// Exercise the actual request parser and frame/PNG code; writes only under the supplied scratch path.
#include "../mods/live-bridge/request.h"
#include "../mods/live-bridge/frame.cpp"
#include <cstdlib>

namespace {
unsigned checks;
void Check(bool ok,const char* label) {++checks;if(!ok){fprintf(stderr,"FAIL: %s\n",label);exit(1);}}
}
int wmain(int argc,wchar_t** argv) {
    if(argc!=2)return 2;
    LiveRequest r;
    Check(LiveJson::Parse(" { \"args\" : [\"--width\",\"640\"], \"cmd\":\"frame\" } ",r),"whitespace and key order");
    unsigned width=0;Check(!strcmp(r.cmd,"frame")&&LiveJson::FrameWidth(r,width)&&width==640,"width parsed");
    Check(LiveJson::Parse("{\"cmd\":\"frame\"}",r)&&LiveJson::FrameWidth(r,width)&&width==960,"default width");
    Check(!LiveJson::Parse("{\"cmd\":\"frame\",\"cmd\":\"reload\"}",r),"duplicate command rejected");
    Check(!LiveJson::Parse("{\"cmd\":\"frame\"}garbage",r),"trailing data rejected");
    Check(!LiveJson::Parse("{\"cmd\":\"frame\",\"args\":[\"--width\",]}",r),"bad list rejected");
    Check(!LiveJson::Parse("{\"cmd\":\"frame\",\"args\":[[\"960\"]]}",r),"nested list rejected");
    Check(LiveJson::Parse("{\"cmd\":\"near\",\"args\":[\"--name\",\"\\\"cmd\\\":\\\"reload\\\"\"]}",r)&&!strcmp(r.cmd,"near"),"embedded command stays in args");
    Check(LiveJson::Parse("{\"cmd\":\"near\",\"args\":[\"\\u0416\\ud83d\\ude00\"]}",r)&&
        !strcmp(r.args[0],"\xd0\x96\xf0\x9f\x98\x80"),"Unicode escapes");
    Check(!LiveJson::Parse("{\"cmd\":\"\\ud800\"}",r),"unpaired surrogate rejected");
    Check(!LiveJson::Parse("{\"cmd\":\"\\u0000\"}",r),"embedded null rejected");
    for(const char* value:{"0","63","2561","-1","960junk","999999999999999999999999999999999999999"}) {
        r=LiveRequest{};r.count=2;strcpy_s(r.args[0],"--width");strcpy_s(r.args[1],value);
        Check(!LiveJson::FrameWidth(r,width),"invalid width rejected");
    }
    char path[4*MAX_PATH],error[400];
    Check(!LiveFrameCapture(960,path,sizeof(path),error,sizeof(error))&&!strcmp(error,"frame hook unavailable"),"no hook refused");
    g_installed=true;g_done=CreateEventW(nullptr,TRUE,FALSE,nullptr);
    ULONGLONG start=GetTickCount64();
    Check(!LiveFrameCapture(960,path,sizeof(path),error,sizeof(error))&&strstr(error,"timeout")&&
        GetTickCount64()-start>=1900&&g_state==Idle,"no Present timeout releases request");
    g_state=Pending;BeforeReset();
    Check(g_state==Ready&&g_result==D3DERR_DEVICELOST&&WaitForSingleObject(g_done,0)==WAIT_OBJECT_0,"reset cancels pending capture");
    g_state=Idle;CloseHandle(g_done);g_done=nullptr;g_installed=false;
    Check(SUCCEEDED(CoInitializeEx(nullptr,COINIT_MULTITHREADED)),"COM init");
    g_width=128;g_height=64;g_pixels.resize(g_width*g_height*4);
    for(size_t i=0;i<g_pixels.size();i+=4) {g_pixels[i]=20;g_pixels[i+1]=60;g_pixels[i+2]=220;g_pixels[i+3]=255;}
    Check(SUCCEEDED(WritePng(argv[1],64)),"PNG encode and resize");
    ComPtr<IWICImagingFactory> factory;ComPtr<IWICBitmapDecoder> decoder;ComPtr<IWICBitmapFrameDecode> frame;
    Check(SUCCEEDED(CoCreateInstance(CLSID_WICImagingFactory,nullptr,CLSCTX_INPROC_SERVER,IID_PPV_ARGS(&factory)))&&
        SUCCEEDED(factory->CreateDecoderFromFilename(argv[1],nullptr,GENERIC_READ,WICDecodeMetadataCacheOnLoad,&decoder))&&
        SUCCEEDED(decoder->GetFrame(0,&frame)),"PNG independently decoded");
    UINT w=0,h=0;Check(SUCCEEDED(frame->GetSize(&w,&h))&&w==64&&h==32,"dimensions and aspect ratio");
    ComPtr<IWICBitmapSource> rgb;BYTE pixel[3]{};WICRect one{0,0,1,1};
    Check(SUCCEEDED(WICConvertBitmapSource(GUID_WICPixelFormat24bppBGR,frame.Get(),&rgb))&&
        SUCCEEDED(rgb->CopyPixels(&one,3,3,pixel))&&pixel[0]==20&&pixel[1]==60&&pixel[2]==220,"RGB channels preserved");
    // Codec failure must propagate, with no game file or D3D access.
    Check(FAILED(WritePng(L"Z:\\nonexistent-live-frame-check\\image.png",64)),"file write failure propagated");
    rgb.Reset();frame.Reset();decoder.Reset();factory.Reset();CoUninitialize();
    printf("live frame: %u checks passed\n",checks);return 0;
}
