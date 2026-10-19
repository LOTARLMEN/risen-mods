// Wake the native floor check when an idle hero's rigid support moved since SaveFrameStates.
// No entity/PS pointers retained, no timers, no position/velocity writes or persistent hero properties.
#include <windows.h>
#include <intrin.h>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include "common.h"
#include "iat_patch.h"
#include "support.h"

namespace MovingSupport {
struct Entity {void* e;};
struct Api {
    Entity* (*player)(Entity*);
    bool (*dialog)();
    const void* (*character)(const Entity*);
    const float* (*spatial)(const void*);
    int (*mode)(const void*);
    void (*setMode)(void*,int);
    void* (*proxyEntity)(void*);
    const void* (*property)(const void*,int);
    const float* (*matrix)(const void*);
    bool (*equal)(const float*,const float*);
    void (*dirty)(void*,bool);
} api{};
using FlagsFn=uint32_t* (*)(void*);
FlagsFn original;
uintptr_t site;
int installed;
bool enabled=true;
uint64_t calls,refreshes;

void BeforeProcess(void* entity,uintptr_t caller) {
    if(caller!=site||!enabled)return;
    ++calls;
    Entity hero{};api.player(&hero);
    if(!hero.e||entity!=hero.e||api.dialog())return;
    void* character=const_cast<void*>(api.character(&hero));
    // Standing mode only. Jumping, climbing, swimming and scripted movement keep their native paths.
    if(!character||api.mode(character)!=1)return;
    const float* spatial=api.spatial(character);
    void* support=api.proxyEntity(reinterpret_cast<uint8_t*>(const_cast<float*>(spatial))+0x30);
    if(!support||support==hero.e||!api.property(support,13))return; // eCRigidBody_PS
    const auto saved=reinterpret_cast<const float*>(static_cast<const uint8_t*>(character)+0x210);
    if(api.equal(saved,api.matrix(support)))return;
    // false only sets the native dirty bit. CheckChangedMovementStates does the query later in this
    // SAME OnProcess, then ProcessMovements/ContributeFloorMovements run once in their normal order.
    api.dirty(character,false);
    // Dirty floor alone still leaves mode 1 in ProcessControledTranslation's zero-velocity branch.
    // Re-enter native locomotion (the same 1->4 transition used on invalid support). Its normal
    // PutToGround / collision checks run this frame; reaching rest returns to mode 1 automatically.
    api.setMode(character,4);
    ++refreshes;
}
uint32_t* Flags(void* entity) {
    BeforeProcess(entity,reinterpret_cast<uintptr_t>(_ReturnAddress()));
    return original(entity);
}
bool Identity(HMODULE module,DWORD stamp,DWORD imageSize) {
    if(!module)return false;
    const auto base=reinterpret_cast<const uint8_t*>(module);
    const auto nt=reinterpret_cast<const IMAGE_NT_HEADERS*>(base+reinterpret_cast<const IMAGE_DOS_HEADER*>(base)->e_lfanew);
    return nt->FileHeader.TimeDateStamp==stamp&&nt->OptionalHeader.SizeOfImage==imageSize;
}
template<class T> bool Resolve(HMODULE module,T& fn,const char* name) {
    fn=reinterpret_cast<T>(GetProcAddress(module,name));
    if(!fn)Log("moving support: missing API %s",name);
    return fn!=nullptr;
}
bool Install(HMODULE game,HMODULE engine,HMODULE script,HMODULE base) {
    if(!Identity(game,0x63c9aff6,0x1417000)||!Identity(engine,0x63ca945d,0xd3a000)||
       !Identity(script,0x63c9b014,0x4d1000)||!Identity(base,0x63c569b6,0x25a000))return false;
    const auto code=reinterpret_cast<const uint8_t*>(game);
    // Validate the hook caller, native saved support matrix and early-exit/dirty-bit layouts.
    const uint8_t call[]={0xff,0x15,0x5c,0xd8,0x1c,0x00};
    const uint8_t save[]={0x48,0x8d,0x8b,0x10,0x02,0x00,0x00,0xff,0x15,0xad,0x1f,0x1e,0x00};
    const uint8_t compare[]={0x48,0x8d,0x8f,0x10,0x02,0x00,0x00,0xff,0x15,0x3b,0x7f,0x1d,0x00};
    const uint8_t early[]={0xf6,0x87,0x74,0x01,0x00,0x00,0x02};
    const uint8_t spatial[]={0x48,0x8d,0x81,0x30,0x01,0x00,0x00,0xc3};
    const uint8_t dirty[]={0x80,0x89,0x74,0x01,0x00,0x00,0x02};
    const uint8_t floor[]={0x48,0x8d,0x48,0x30}; // Script GetFloorEntity: spatial+0x30
    const uint8_t mode[]={0x8b,0x81,0x78,0x01,0x00,0x00,0xc3};
    const uint8_t setMode[]={0x89,0xbb,0x78,0x01,0x00,0x00};
    const uint8_t wake[]={0xba,0x04,0x00,0x00,0x00,0x48,0x8b,0xcf,0xe8,0x7c,0xe6,0x00,0x00};
    if(memcmp(code+0x8eda7e,call,sizeof(call))||memcmp(code+0x8db49e,save,sizeof(save))||
       memcmp(code+0x8e5898,compare,sizeof(compare))||memcmp(code+0x8e55a3,early,sizeof(early))||
       memcmp(code+0x8e03a0,spatial,sizeof(spatial))||memcmp(code+0x8f4e66,dirty,sizeof(dirty))||
       memcmp(reinterpret_cast<const uint8_t*>(script)+0x21a94d,floor,sizeof(floor))||
       memcmp(code+0x8f4ed0,mode,sizeof(mode))||memcmp(code+0x8f3d76,setMode,sizeof(setMode))||
       memcmp(code+0x8e5517,wake,sizeof(wake)))return false;
    bool ok=true;
#define SUPPORT_API(MEMBER,MODULE,NAME) ok=Resolve(MODULE,api.MEMBER,NAME)&&ok
    SUPPORT_API(player,script,"?GetPlayer@Entity@@SA?AV1@XZ");
    SUPPORT_API(dialog,script,"?IsDialogCameraActive@Entity@@SA_NXZ");
    SUPPORT_API(character,script,"??CPSCharacterMovement@@QEBAPEBVgCCharacterMovement_PS@@XZ");
    SUPPORT_API(spatial,game,"?GetSpatialState@gCCharacterMovement_PS@@QEBAAEBUgSSpatialState@@XZ");
    SUPPORT_API(mode,game,"?GetMovementMode@gCCharacterMovement_PS@@QEBA?AW4gECharMovementMode@@XZ");
    SUPPORT_API(setMode,game,"?SetMovementMode@gCCharacterMovement_PS@@QEAAXW4gECharMovementMode@@@Z");
    SUPPORT_API(proxyEntity,engine,"?GetEntity@eCEntityProxy@@QEAAPEAVeCEntity@@XZ");
    SUPPORT_API(property,engine,"?GetPropertySet@eCEntity@@QEBAPEBVeCEntityPropertySet@@W4eEPropertySetType@@@Z");
    SUPPORT_API(matrix,engine,"?GetWorldMatrix@eCGeometryEntity@@QEBAAEBVbCMatrix@@XZ");
    SUPPORT_API(equal,base,"?IsEqual@bCMatrix@@QEBA_NAEBV1@@Z");
    SUPPORT_API(dirty,game,"?MarkSpatialStateAsUninited@gCCharacterMovement_PS@@QEAAX_N@Z");
#undef SUPPORT_API
    constexpr char name[]="?GetEntityFlags@eCEntity@@QEAAAEAUeSEntityFlags@@XZ";
    const auto native=GetProcAddress(engine,name);
    // This import is shared by many callers. Accept only the expected native entry, then publish it
    // before the swap; every other caller is forwarded unchanged.
    if(!ok||!native||*reinterpret_cast<const void*const*>(code+0xabb2e0)!=reinterpret_cast<const void*>(native))return false;
    site=reinterpret_cast<uintptr_t>(code+0x8eda84);
    return PatchImport(game,"Engine.dll",name,reinterpret_cast<void*>(Flags),reinterpret_cast<void**>(&original))!=nullptr;
}
}

void LiveSupportInstall() {
    using namespace MovingSupport;
    if(installed)return;
    HMODULE game=GetModuleHandleA("Game.dll"),engine=GetModuleHandleA("Engine.dll"),script=GetModuleHandleA("Script.dll"),base=GetModuleHandleA("SharedBase.dll");
    if(!game||!engine||!script||!base)return; // retry on the next game-thread request
    installed=Install(game,engine,script,base)?1:-1;
    Log("moving support: %s",installed>0?"native floor invalidation installed":"disabled (API, code or PE identity mismatch)");
}
void LiveSupportCommand(const LiveRequest& request,char* reply,size_t size) {
    using namespace MovingSupport;
    if(request.count>1||(request.count==1&&strcmp(request.args[0],"on")&&strcmp(request.args[0],"off"))) {
        snprintf(reply,size,"{\"ok\":false,\"err\":\"usage: support [on|off]\"}");return;
    }
    if(installed!=1){snprintf(reply,size,"{\"ok\":false,\"err\":\"moving support hook unavailable\"}");return;}
    if(request.count)enabled=!strcmp(request.args[0],"on");
    snprintf(reply,size,"{\"ok\":true,\"enabled\":%s,\"process_calls\":%llu,\"floor_invalidations\":%llu}",enabled?"true":"false",calls,refreshes);
}
