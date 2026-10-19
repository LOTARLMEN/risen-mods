// Actual shared hook code with a fake COM factory: repeated Direct3DCreate9 calls plus a second mod.
#include "../shared/d3d9_hook.cpp"
#include <cstdio>
#include <cstdlib>

namespace {
void* table[17]{};
struct FakeFactory {void** vtable=table;} factory;
unsigned nativeCalls,otherCalls;
CreateDeviceFn otherOriginal;
HRESULT STDMETHODCALLTYPE Native(IDirect3D9*,UINT,D3DDEVTYPE,HWND,DWORD,D3DPRESENT_PARAMETERS*,IDirect3DDevice9**) {
    ++nativeCalls;return E_FAIL;
}
HRESULT STDMETHODCALLTYPE Other(IDirect3D9* obj,UINT adapter,D3DDEVTYPE type,HWND window,DWORD flags,
    D3DPRESENT_PARAMETERS* params,IDirect3DDevice9** output) {
    ++otherCalls;return otherOriginal(obj,adapter,type,window,flags,params,output);
}
IDirect3D9* WINAPI Factory(UINT) {return reinterpret_cast<IDirect3D9*>(&factory);}
void Check(bool ok,const char* what) {if(!ok){fprintf(stderr,"FAIL: %s\n",what);exit(1);}}
}
int main() {
    table[kCreateDeviceIndex]=reinterpret_cast<void*>(Native);g_origCreate9=Factory;
    auto obj=HookDirect3DCreate9(D3D_SDK_VERSION);
    Check(g_origCreateDevice==Native,"first hook keeps native target");
    PatchVtable(obj,kCreateDeviceIndex,reinterpret_cast<void*>(Other),otherOriginal);
    Check(otherOriginal==HookCreateDevice,"second mod chains to first");
    for(int i=0;i<3;++i) {
        HookDirect3DCreate9(D3D_SDK_VERSION);
        Check(g_origCreateDevice==Native&&table[kCreateDeviceIndex]==reinterpret_cast<void*>(Other),"repeated factories preserve chain");
    }
    auto create=reinterpret_cast<CreateDeviceFn>(table[kCreateDeviceIndex]);
    Check(create(obj,0,D3DDEVTYPE_HAL,nullptr,0,nullptr,nullptr)==E_FAIL&&nativeCalls==1&&otherCalls==1,"both hooks forward once");
    printf("D3D9 hook: 6 chaining checks passed\n");return 0;
}
