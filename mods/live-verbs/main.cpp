// Verbs of the live bridge (TODO 7.1), hot-reloadable: live_bridge.dll loads a shadow copy of
// bin\mods\live\live_verbs.dll and swaps it on `risen live reload`, so a rebuilt copy can be deployed
// while the game runs. Rules for this DLL: no hooks, threads, subclassing or registrations, and no engine pointer
// kept between calls - everything here may be unloaded after any request. All calls come on the game thread.
// Protocol, client and context rules: mods/live-bridge/main.cpp, notes/live-bridge.md.
#include <windows.h>
#include <algorithm>
#include <array>
#include <cctype>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <set>
#include <vector>
#include "common.h"
#include "rigid_body.h"

namespace {
constexpr char kVersion[]="0.9.62";
constexpr int kReply=32768,kArg=64; // reply line, one argument
// Rev.2045 PE timestamps: the bridge reads fields/layouts verified only for this build.
constexpr DWORD kGameStamp=0x63c9aff6,kScriptStamp=0x63c9b014,kEngineStamp=0x63ca945d;

struct Entity { void* e=nullptr; };
struct Vec3 {float x,y,z;};
// Native Template is an owning 8-byte eCTemplateEntityProxy. Spawn takes it by value via an ABI pointer
// and destroys that argument itself; keep our source proxy and pass a separately copy-constructed one.
struct Template {void* proxy=nullptr;};
struct Api {
    Entity* (*player)(Entity*);
    bool (*dialog)();
    Vec3* (*position)(const Entity*,Vec3*);
    Vec3* (*at)(const Entity*,Vec3*);
    void* (*pose)(const Entity*,float*);
    void (*moveTo)(Entity*,const float*);
    const char* (*stringText)(const void*);
    void (*stringFree)(void*);
    void* (*currentWorld)();
    void* (*worldEntity)(void*);
    void* (*fileBaseName)(const void*,void*);
    bool (*clockValid)(const Entity*);
    void* (*clock)(const Entity*);
    void (*setDay)(void*,const uint32_t*);
    void (*setHour)(void*,const uint32_t*);
    void (*setMinute)(void*,const uint32_t*);
    void (*setSecond)(void*,const uint32_t*);
    void (*enumEntities)(const void*,bool(*)(void*,void*),void*,unsigned long);
    bool (*item)(const Entity*);
    bool (*npc)(const Entity*);
    void* (*name)(const Entity*,void*);
    bool (*processing)(const Entity*);
    bool (*attached)(Entity*);
    Entity* (*owner)(const Entity*,Entity*);
    void* entityGetId;
    void* dynamicGetId;
    void* entityVtable;
    void* dynamicVtable;
} a{};
int g_api=0; // 0 not tried, 1 ready, -1 failed
int g_idSlot=0; // vtable slot of the virtual GetID (eCEntity / eCDynamicEntity), 0 = entity verbs disabled
bool g_clockOk=false,g_versionOk=false;

struct SpawnApi {
    Template* (*create)(Template*,const char*);
    Template* (*copy)(Template*,const Template*);
    void (*free)(Template*);
    bool (*valid)(const Template*);
    Entity* (*spawn)(Entity*,Template*,const float*,bool);
    void* (*systemSector)(void*);
    bool (*sectorData)(const void*);
    void* (*systemLayer)(void*);
    const void* (*layerContext)(const void*);
    void* createDynamic;
    Template* (*proxyCtor)(Template*);
} s{};
int g_spawnApi=0;
struct ClimbApi {
    const void* (*shape)(const Entity*);
    const bool* (*get)(const void*);
    bool (*effective)(const void*);
    void (*set)(void*,const bool*);
} c{};
int g_climbApi=0;
struct PhysicsApi {
    bool (*bodyValid)(const Entity*);
    void* (*body)(const Entity*);
    uint32_t (*flags)(const Entity*);
    void* (*setFlags)(Entity*,const uint32_t*);
    void (*stop)(void*);
    void (*enablePhysics)(void*,const bool*);
    const bool* (*physicsEnabled)(const void*);
    void (*wakeCounter)(void*,const float*);
    void (*sleep)(void*,bool);
} p{};
int g_physicsApi=0;
struct EnumValue {void* vtable;uint32_t value,padding;};
struct ShapeList {void** data;int count,capacity;};
struct SweepGroups {void* vtable;const int* data;int count,capacity;};
struct RigidApi {
    void* (*make)();
    bool (*add)(void*,void*);
    bool (*remove)(void*,void*);
    unsigned long (*release)(void*);
    void (*mass)(void*,const float*);
    const float* (*getMass)(const void*);
    const ShapeList* (*shapes)(const void*);
    const EnumValue* (*type)(const void*);
    const EnumValue* (*group)(const void*);
    void (*setGroup)(void*,const EnumValue*);
    void (*destroyPhysics)(void*);
    void (*createPhysics)(void*);
    const void* (*physicsObject)(const void*);
    bool (*validPhysics)(const void*);
    void (*enter)(void*);
    const EnumValue* (*shapeGroup)(const void*);
    void* (*shapeOwner)(void*);
    void (*setShapeGroup)(void*,int,int);
    const bool* (*disabled)(const void*);
    const bool* (*noResponse)(const void*);
    void* (*scene)();
    bool (*canCollide)(const void*,int,int);
    const SweepGroups* (*sweepGroups)();
    void* (*clone)(void*);
    int (*addShape)(void*,void*);
    void (*removeShape)(void*,void*);
    const void* (*character)(const Entity*);
    const float* (*spatial)(const void*);
    void (*refreshFloor)(void*,bool);
    void (*checkChangedStates)(void*);
    int (*movementMode)(const void*);
    void (*setMovementMode)(void*,int);
    void* (*goalGround)(const void*);
    bool (*standing)(const void*);
    const bool* (*pushIdle)(const void*);
    void (*setPushIdle)(void*,const bool*);
    void* (*proxyEntity)(void*);
} d{};
int g_rigidApi=0;

// One request in flight. The pipe thread owns it until it posts; the game thread claims it

DWORD Stamp(HMODULE m) {
    auto base=reinterpret_cast<const uint8_t*>(m);
    return reinterpret_cast<const IMAGE_NT_HEADERS*>(base+reinterpret_cast<const IMAGE_DOS_HEADER*>(base)->e_lfanew)->FileHeader.TimeDateStamp;
}
template<class T> bool Resolve(HMODULE module,T& fn,const char* name) {
    fn=module?reinterpret_cast<T>(GetProcAddress(module,name)):nullptr;
    if(!fn)Log("missing API: %s",name);
    return fn!=nullptr;
}
// Retail omits the clock getters; the exported setters' field stores prove the layout (as in World Debug).
const uint32_t* ClockField(const void* clock,int offset){return reinterpret_cast<const uint32_t*>(static_cast<const uint8_t*>(clock)+offset);}
bool ApiInit() {
    if(g_api)return g_api>0;
    HMODULE script=GetModuleHandleA("Script.dll"),engine=GetModuleHandleA("Engine.dll"),
        game=GetModuleHandleA("Game.dll"),base=GetModuleHandleA("SharedBase.dll");
    if(!script||!engine||!game||!base)return false;
    g_versionOk=Stamp(game)==kGameStamp&&Stamp(script)==kScriptStamp&&Stamp(engine)==kEngineStamp;
    bool ok=true;
#define API(MEMBER,MODULE,SYMBOL) ok=Resolve(MODULE,a.MEMBER,SYMBOL)&&ok
    API(player,script,"?GetPlayer@Entity@@SA?AV1@XZ");
    API(dialog,script,"?IsDialogCameraActive@Entity@@SA_NXZ");
    API(position,script,"?GetPosition@Entity@@QEBA?AVbCVector@@XZ");
    API(at,script,"?GetAtVector@Entity@@QEBA?AVbCVector@@XZ");
    API(pose,script,"?GetPose@Entity@@QEBA?AVbCMatrix@@XZ");
    API(moveTo,script,"?MoveTo@Entity@@QEAAXAEBVbCMatrix@@@Z");
    API(stringText,base,"?GetText@bCString@@QEBAPEBDXZ");
    API(stringFree,base,"??1bCString@@QEAA@XZ");
    API(currentWorld,game,"?GetCurrentWorld@gCWorld@@SAPEAV1@XZ");
    API(worldEntity,game,"?GetWorldEntity@gCWorld@@QEAAPEAVeCDynamicEntity@@XZ");
    API(fileBaseName,engine,"?GetFileBaseName@eCProcessibleElement@@QEBA?AVbCString@@XZ");
    API(clockValid,script,"?IsValid@PSClock@@QEBA_NXZ");
    API(clock,script,"??CPSClock@@QEBAPEBVgCClock_PS@@XZ");
    API(setDay,game,"?SetDay@gCClock_PS@@QEAAXAEBK@Z");
    API(setHour,game,"?SetHour@gCClock_PS@@QEAAXAEBK@Z");
    API(setMinute,game,"?SetMinute@gCClock_PS@@QEAAXAEBK@Z");
    API(setSecond,game,"?SetSecond@gCClock_PS@@QEAAXAEBK@Z");
    API(enumEntities,game,"?EnumEntities@gCWorld@@QEBAXP6A_NPEAVeCEntity@@PEAX@Z1K@Z");
    API(item,script,"?IsItem@Entity@@QEBA_NXZ");
    API(npc,script,"?IsNPC@Entity@@QEBA_NXZ");
    API(name,script,"?GetName@Entity@@QEBA?AVbCString@@XZ");
    API(processing,script,"?IsProcessingRangeEntered@Entity@@QEBA_NXZ");
    API(attached,script,"?IsAttachedToSlot@PSInteraction@@QEAA_NXZ");
    API(owner,script,"?GetOwner@Entity@@QEBA?AV1@XZ");
    API(entityGetId,engine,"?GetID@eCEntity@@UEBAAEBVbCPropertyID@@XZ");
    API(dynamicGetId,engine,"?GetID@eCDynamicEntity@@UEBAAEBVbCPropertyID@@XZ");
    API(entityVtable,engine,"??_7eCEntity@@6B@");
    API(dynamicVtable,engine,"??_7eCDynamicEntity@@6B@");
#undef API
    // GetID is virtual: find its slot in both vtables (must agree) and call it through the entity's own vtable.
    if(ok) {
        auto ev=static_cast<void**>(a.entityVtable),dv=static_cast<void**>(a.dynamicVtable);
        for(int i=1;i<256&&!g_idSlot;++i)if(ev[i]==a.entityGetId&&dv[i]==a.dynamicGetId)g_idSlot=i;
        Log("GetID vtable slot: %d%s",g_idSlot,g_idSlot?"":" (not found; near/show disabled)");
    }
    // gCWorld's eCProcessibleElement base is at offset 0 (gCWorld::gCWorld calls its ctor with rcx=this);
    // GetFileBaseName copies the bCString at +0x18.
    const uint8_t nameField[]={0x48,0x8d,0x51,0x18};
    if(ok&&memcmp(reinterpret_cast<const uint8_t*>(a.fileBaseName)+9,nameField,4)){Log("unexpected GetFileBaseName code");ok=false;}
    if(ok) {
        const uint8_t day[]={0x89,0x47,0x2c},hour[]={0x89,0x47,0x30},minute[]={0x89,0x47,0x34};
        g_clockOk=!memcmp(reinterpret_cast<const uint8_t*>(a.setDay)+0x2c,day,3)&&
            !memcmp(reinterpret_cast<const uint8_t*>(a.setHour)+0x2c,hour,3)&&
            !memcmp(reinterpret_cast<const uint8_t*>(a.setMinute)+0x2c,minute,3);
    }
    g_api=ok?1:-1;
    Log("API: %s, game build %s, clock %s",ok?"resolved":"disabled",g_versionOk?"Rev.2045":"UNKNOWN",g_clockOk?"ok":"unavailable");
    return ok;
}

bool SpawnInit() {
    if(g_spawnApi)return g_spawnApi>0;
    if(!g_versionOk)return false;
    HMODULE script=GetModuleHandleA("Script.dll"),game=GetModuleHandleA("Game.dll"),engine=GetModuleHandleA("Engine.dll");
    bool ok=true;
#define SPAWN_API(MEMBER,MODULE,SYMBOL) ok=Resolve(MODULE,s.MEMBER,SYMBOL)&&ok
    SPAWN_API(create,script,"??0Template@@QEAA@PEBD@Z");
    SPAWN_API(copy,script,"??0Template@@QEAA@AEBV0@@Z");
    SPAWN_API(free,script,"??1Template@@QEAA@XZ");
    SPAWN_API(valid,script,"?IsValid@Template@@QEBA_NXZ");
    SPAWN_API(spawn,script,"?Spawn@Entity@@SA?AV1@VTemplate@@AEBVbCMatrix@@_N@Z");
    SPAWN_API(systemSector,game,"?GetSystemSector@gCWorld@@QEAAAEAVgCSector@@XZ");
    SPAWN_API(sectorData,game,"?IsDataAvailable@gCSector@@UEBA_NXZ");
    SPAWN_API(systemLayer,game,"?GetSystemLayer@gCWorld@@QEAAAEAVgCDynamicLayer@@XZ");
    SPAWN_API(layerContext,game,"?GetEntityContext@gCDynamicLayer@@QEBAAEBVeCEntityDynamicContext@@XZ");
    SPAWN_API(createDynamic,game,"?CreateDynamicEntity@gCWorld@@QEAAPEAVeCDynamicEntity@@XZ");
    SPAWN_API(proxyCtor,engine,"??0eCTemplateEntityProxy@@QEAA@XZ");
#undef SPAWN_API
    // CreateDynamicEntity refuses world flag +0x71 == 1. Check that exact test before reading it.
    // Spawn also proves hidden return rcx / by-value Template rdx / matrix r8 / bool r9b and destroys its
    // consumed proxy on both branches. A different binary must disable only spawning.
    const uint8_t worldFlag[]={0x80,0x7b,0x71,0x01};
    const uint8_t spawnAbi[]={0x48,0x8b,0xf9,0x45,0x0f,0xb6,0xf9,0x48,0x8b,0xca};
    const uint8_t proxyLayout[]={0x48,0xc7,0x01,0,0,0,0,0x48,0x8b,0xc1,0xc3};
    if(ok)ok=!memcmp(static_cast<const uint8_t*>(s.createDynamic)+0x1e,worldFlag,sizeof(worldFlag))&&
        !memcmp(reinterpret_cast<const uint8_t*>(s.spawn)+0x19,spawnAbi,sizeof(spawnAbi))&&
        !memcmp(reinterpret_cast<const void*>(s.proxyCtor),proxyLayout,sizeof(proxyLayout));
    g_spawnApi=ok?1:-1;Log("spawn API: %s",ok?"resolved, Rev.2045 ABI checked":"disabled (API/ABI mismatch)");
    return ok;
}

bool ClimbInit() {
    if(g_climbApi)return g_climbApi>0;
    if(!g_versionOk)return false;
    HMODULE script=GetModuleHandleA("Script.dll"),engine=GetModuleHandleA("Engine.dll");bool ok=true;
#define CLIMB_API(MEMBER,MODULE,SYMBOL) ok=Resolve(MODULE,c.MEMBER,SYMBOL)&&ok
    CLIMB_API(shape,script,"??CPSCollisionShape@@QEBAPEBVeCCollisionShape_PS@@XZ");
    CLIMB_API(get,engine,"?GetIsClimbable@eCCollisionShape_PS@@QEBAAEB_NXZ");
    CLIMB_API(effective,engine,"?IsClimbable@eCCollisionShape_PS@@QEBA_NXZ");
    CLIMB_API(set,engine,"?SetIsClimbable@eCCollisionShape_PS@@QEAAXAEB_N@Z");
#undef CLIMB_API
    const uint8_t getter[]={0x48,0x8d,0x41,0x44,0xc3},store[]={0x88,0x47,0x44};
    if(ok)ok=!memcmp(reinterpret_cast<const void*>(c.get),getter,sizeof(getter))&&
        !memcmp(reinterpret_cast<const uint8_t*>(c.set)+0x2d,store,sizeof(store));
    g_climbApi=ok?1:-1;Log("climbable API: %s",ok?"resolved, native property setter checked":"disabled (API/ABI mismatch)");
    return ok;
}

bool PhysicsInit() {
    if(g_physicsApi)return g_physicsApi>0;
    if(!g_versionOk)return false;
    HMODULE script=GetModuleHandleA("Script.dll"),engine=GetModuleHandleA("Engine.dll");bool ok=true;
#define PHYSICS_API(MEMBER,MODULE,SYMBOL) ok=Resolve(MODULE,p.MEMBER,SYMBOL)&&ok
    PHYSICS_API(bodyValid,script,"?IsValid@PSRigidBody@@QEBA_NXZ");
    PHYSICS_API(body,script,"??CPSRigidBody@@QEBAPEBVeCRigidBody_PS@@XZ");
    PHYSICS_API(flags,script,"??BPropertyBodyFlag@PSRigidBody@@QEBA?BW4eERigidbody_Flag@@XZ");
    PHYSICS_API(setFlags,script,"??4PropertyBodyFlag@PSRigidBody@@QEAAAEAV01@AEBW4eERigidbody_Flag@@@Z");
    PHYSICS_API(stop,engine,"?StopMotion@eCRigidBody_PS@@UEAAXXZ");
    PHYSICS_API(enablePhysics,engine,"?SetPhysicsEnabled@eCRigidBodyBase_PS@@QEAAXAEB_N@Z");
    PHYSICS_API(physicsEnabled,engine,"?GetPhysicsEnabled@eCRigidBodyBase_PS@@QEBAAEB_NXZ");
    PHYSICS_API(wakeCounter,engine,"?SetWakeUpCounter@eCRigidBody_PS@@QEAAXAEBM@Z");
    PHYSICS_API(sleep,engine,"?SetIsSleeping@eCRigidBody_PS@@UEAAX_N@Z");
#undef PHYSICS_API
    g_physicsApi=ok?1:-1;Log("physics API: %s",ok?"resolved (World Debug native sequence)":"disabled");return ok;
}

bool RigidInit() {
    if(g_rigidApi)return g_rigidApi>0;
    if(!g_versionOk||!PhysicsInit()||!ClimbInit())return false;
    HMODULE engine=GetModuleHandleA("Engine.dll"),base=GetModuleHandleA("SharedBase.dll"),game=GetModuleHandleA("Game.dll"),script=GetModuleHandleA("Script.dll");bool ok=true;
#define RIGID_API(MEMBER,MODULE,SYMBOL) ok=Resolve(MODULE,d.MEMBER,SYMBOL)&&ok
    RIGID_API(make,engine,"?CreateObject@eCRigidBody_PS@@SAPEAVbCObjectBase@@XZ");
    RIGID_API(add,engine,"?AddPropertySet@eCEntity@@UEAA_NPEAVeCEntityPropertySet@@@Z");
    RIGID_API(remove,engine,"?RemovePropertySet@eCEntity@@QEAA_NPEAVeCEntityPropertySet@@@Z");
    RIGID_API(release,base,"?ReleaseReference@bCObjectRefBase@@UEAAKXZ");
    RIGID_API(mass,engine,"?SetTotalMass@eCRigidBody_PS@@QEAAXAEBM@Z");
    RIGID_API(getMass,engine,"?GetTotalMass@eCRigidBody_PS@@QEBAAEBMXZ");
    RIGID_API(shapes,engine,"?GetShapes@eCCollisionShape_PS@@QEBAAEBV?$bTRefPtrArray@PEAVeCCollisionShape@@@@XZ");
    RIGID_API(type,engine,"?GetShapeType@eCCollisionShape@@QEBAAEBV?$bTPropertyContainer@W4eECollisionShapeType@@@@XZ");
    RIGID_API(group,engine,"?GetGroup@eCCollisionShape_PS@@QEBAAEBV?$bTPropertyContainer@W4eECollisionGroup@@@@XZ");
    RIGID_API(setGroup,engine,"?SetGroup@eCCollisionShape_PS@@QEAAXAEBV?$bTPropertyContainer@W4eECollisionGroup@@@@@Z");
    RIGID_API(destroyPhysics,engine,"?DestroyPhysicObject@eCGeometryEntity@@QEAAXXZ");
    RIGID_API(createPhysics,engine,"?CreatePhysicObject@eCGeometryEntity@@QEAAXXZ");
    RIGID_API(physicsObject,engine,"?GetPhysicObject@eCGeometryEntity@@QEBAPEBVeCPhysicObject@@XZ");
    RIGID_API(validPhysics,engine,"?IsValid@eCPhysicObject@@QEBA_NXZ");
    RIGID_API(enter,engine,"?EnterProcessingRange@eCEntityPropertySet@@UEAAXXZ");
    RIGID_API(shapeGroup,engine,"?GetGroup@eCCollisionShape@@QEBAAEBV?$bTPropertyContainer@W4eEShapeGroup@@@@XZ");
    RIGID_API(shapeOwner,engine,"?GetSourceShapePS@eCCollisionShape@@QEAAPEAVeCCollisionShape_PS@@XZ");
    RIGID_API(setShapeGroup,engine,"?SetShapeGroup@eCCollisionShape_PS@@QEAAXW4eEShapeGroup@@0@Z");
    RIGID_API(disabled,engine,"?GetDisableCollision@eCCollisionShape@@QEBAAEB_NXZ");
    RIGID_API(noResponse,engine,"?GetDisableResponse@eCCollisionShape@@QEBAAEB_NXZ");
    RIGID_API(scene,engine,"?GetInstance@eCPhysicsScene@@SAAEAV1@XZ");
    RIGID_API(canCollide,engine,"?GetGroupsCanCollide@eCPhysicsScene@@QEBA_NW4eEShapeGroup@@0@Z");
    RIGID_API(sweepGroups,game,"?GetSweepTestGroups@gCCharacterMovement_PS@@SAPEAV?$bTValArray@W4eEShapeGroup@@@@XZ");
    RIGID_API(clone,base,"?Clone@bCObjectBase@@QEAAPEAV1@XZ");
    RIGID_API(addShape,engine,"?AddShape@eCCollisionShape_PS@@UEAA?AW4bEResult@@PEAVeCCollisionShape@@@Z");
    RIGID_API(removeShape,engine,"?RemoveShape@eCCollisionShape_PS@@UEAAXPEAVeCCollisionShape@@@Z");
    RIGID_API(character,script,"??CPSCharacterMovement@@QEBAPEBVgCCharacterMovement_PS@@XZ");
    RIGID_API(spatial,game,"?GetSpatialState@gCCharacterMovement_PS@@QEBAAEBUgSSpatialState@@XZ");
    RIGID_API(refreshFloor,game,"?MarkSpatialStateAsUninited@gCCharacterMovement_PS@@QEAAX_N@Z");
    RIGID_API(checkChangedStates,game,"?CheckChangedMovementStates@gCCharacterMovement_PS@@QEAAXXZ");
    RIGID_API(movementMode,game,"?GetMovementMode@gCCharacterMovement_PS@@QEBA?AW4gECharMovementMode@@XZ");
    RIGID_API(setMovementMode,game,"?SetMovementMode@gCCharacterMovement_PS@@QEAAXW4gECharMovementMode@@@Z");
    RIGID_API(goalGround,game,"?GetGoalGroundEntity@gCCharacterMovement_PS@@QEBAPEAVeCEntity@@XZ");
    RIGID_API(standing,game,"?IsStanding@gCCharacterMovement_PS@@QEBA_NXZ");
    RIGID_API(pushIdle,game,"?GetCanBePushedWhileIdle@gCCharacterMovement_PS@@QEBAAEB_NXZ");
    RIGID_API(setPushIdle,game,"?SetCanBePushedWhileIdle@gCCharacterMovement_PS@@QEAAXAEB_N@Z");
    RIGID_API(proxyEntity,engine,"?GetEntity@eCEntityProxy@@QEAAPEAVeCEntity@@XZ");
#undef RIGID_API
    const uint8_t shapes[]={0x48,0x8d,0x41,0x48,0xc3},type[]={0x48,0x8d,0x41,0x10,0xc3},
        group[]={0x48,0x8d,0x41,0x20,0xc3},enumInput[]={0x8b,0x43,0x08};
    if(ok)ok=!memcmp(reinterpret_cast<const void*>(d.shapes),shapes,sizeof(shapes))&&
        !memcmp(reinterpret_cast<const void*>(d.type),type,sizeof(type))&&
        !memcmp(reinterpret_cast<const void*>(d.group),group,sizeof(group))&&
        !memcmp(reinterpret_cast<const uint8_t*>(d.setGroup)+0x23,enumInput,sizeof(enumInput));
    g_rigidApi=ok?1:-1;Log("rigid-body conversion API: %s",ok?"resolved, native array/enum layouts checked":"disabled");return ok;
}

// --- minimal JSON: flat request objects only -------------------------------------------------------------
// Copies the string value of "key" (escapes \" \\ only) into out; false when absent.
bool JsonString(const char* json,const char* key,char* out,size_t size) {
    char pattern[64];snprintf(pattern,sizeof(pattern),"\"%s\"",key);
    const char* p=strstr(json,pattern);if(!p)return false;
    p+=strlen(pattern);while(*p==' '||*p==':')++p;
    if(*p!='"')return false;++p;
    size_t n=0;
    for(;*p&&*p!='"';++p){if(*p=='\\'&&p[1])++p;if(n+1<size)out[n++]=*p;}
    out[n]=0;return *p=='"';
}
// Appends text to out, escaped as a JSON string body.
void JsonEscape(char* out,size_t size,const char* text) {
    size_t n=strlen(out);
    for(const char* p=text;*p&&n+7<size;++p){
        unsigned char c=*p;
        if(c=='"'||c=='\\'){out[n++]='\\';out[n++]=c;}
        else if(c<0x20)n+=snprintf(out+n,size-n,"\\u%04x",c);
        else out[n++]=c;
    }
    out[n]=0;
}
void Error(char* reply,const char* message) {
    snprintf(reply,kReply,"{\"ok\":false,\"err\":\"");JsonEscape(reply,kReply-2,message);
    size_t n=strlen(reply);snprintf(reply+n,kReply-n,"\"}");
}

// --- verbs (game thread) ----------------------------------------------------------------------------------
// Y is up; yaw 0 = +Z, 90 = +X (atan2 of the horizontal at-vector; confirmed by walking, 2026-10-17).
float Yaw(const Vec3& at){float yaw=std::atan2(at.x,at.z)*57.2957795f;return yaw<0?yaw+360.f:yaw;}
bool WorldName(char* out,size_t size) {
    void* world=a.currentWorld();if(!world)return false;
    void* text=nullptr;a.fileBaseName(world,&text);
    const char* name=text?a.stringText(&text):nullptr;
    snprintf(out,size,"%s",name?name:"");a.stringFree(&text);
    return out[0]!=0;
}
void* WorldClock() {
    if(!g_clockOk)return nullptr;
    void* world=a.currentWorld();if(!world)return nullptr;
    Entity entity{a.worldEntity(world)};
    return entity.e&&a.clockValid(&entity)?a.clock(&entity):nullptr;
}
void Ping(char* reply) {
    snprintf(reply,kReply,"{\"ok\":true,\"verbs\":\"%s\",\"game\":\"%s\"}",kVersion,g_versionOk?"Rev.2045":"unknown");
}
void Status(char* reply) {
    char world[128]{},name[160]{};
    int n=snprintf(reply,kReply,"{\"ok\":true,\"world\":");
    if(WorldName(world,sizeof(world))){JsonEscape(name,sizeof(name),world);n+=snprintf(reply+n,kReply-n,"\"%s\"",name);}
    else n+=snprintf(reply+n,kReply-n,"null");
    Entity player;a.player(&player);
    if(player.e) {
        Vec3 p{},at{};a.position(&player,&p);a.at(&player,&at);
        n+=snprintf(reply+n,kReply-n,",\"hero\":{\"pos\":[%.0f,%.0f,%.0f],\"yaw\":%.0f},\"dialog\":%s",
            p.x,p.y,p.z,Yaw(at),a.dialog()?"true":"false");
    } else n+=snprintf(reply+n,kReply-n,",\"hero\":null");
    if(void* clock=WorldClock())
        n+=snprintf(reply+n,kReply-n,",\"day\":%u,\"time\":\"%02u:%02u\"",*ClockField(clock,0x2c),*ClockField(clock,0x30),*ClockField(clock,0x34));
    snprintf(reply+n,kReply-n,"}");
}
// "123" absolute, "~-50" relative to base, "~" = base. False when not a finite number.
bool Coordinate(const char* text,float base,float& out) {
    bool relative=*text=='~';if(relative)++text;
    if(!*text&&!relative)return false;
    char* end=nullptr;float v=*text?std::strtof(text,&end):0.f;
    if(*text&&(!end||*end))return false;
    out=relative?base+v:v;return std::isfinite(out)&&std::fabs(out)<1e6f;
}
// Hero pose (row-major bCMatrix: X axis +0x00, Z axis = at +0x20, translation +0x30), cross-checked against
// GetPosition so a different matrix layout refuses instead of teleporting somewhere random.
bool HeroPose(Entity& player,float* m,char* reply) {
    a.player(&player);
    if(!player.e){Error(reply,"no hero: load a game first");return false;}
    if(a.dialog()){Error(reply,"dialog camera active");return false;}
    Vec3 p{};a.position(&player,&p);a.pose(&player,m);
    if(std::fabs(m[12]-p.x)>5.f||std::fabs(m[13]-p.y)>5.f||std::fabs(m[14]-p.z)>5.f) {
        Log("pose/position mismatch: %.1f %.1f %.1f vs %.1f %.1f %.1f",m[12],m[13],m[14],p.x,p.y,p.z);
        Error(reply,"unexpected pose layout; refused (see log)");return false;
    }
    return true;
}
void SetYaw(float* m,float yaw) {
    // Upright hero: Y axis stays up, at = (sin, 0, cos), right = (cos, 0, -sin) (left-handed, Y up).
    float r=yaw*0.0174532925f,s=std::sin(r),c=std::cos(r);
    const float rows[12]={c,0,-s,0, 0,1,0,0, s,0,c,0};
    memcpy(m,rows,sizeof(rows));
}
void PoseReply(Entity& player,char* reply) {
    Vec3 p{},at{};a.position(&player,&p);a.at(&player,&at);
    snprintf(reply,kReply,"{\"ok\":true,\"pos\":[%.0f,%.0f,%.0f],\"yaw\":%.0f}",p.x,p.y,p.z,Yaw(at));
}
// teleport x y z [yaw]: Entity::MoveTo = world matrix + rigid body pose + navigation reset + stop movement
// (what the vanilla Entity::Teleport does). Without yaw the rotation is kept.
void Teleport(char args[][kArg],int count,char* reply) {
    if(count<3||count>4){Error(reply,"usage: teleport x y z [yaw]  (~ = relative, e.g. ~0 ~200 ~0)");return;}
    Entity player;alignas(16) float m[16];if(!HeroPose(player,m,reply))return;
    float x,y,z;
    if(!Coordinate(args[0],m[12],x)||!Coordinate(args[1],m[13],y)||!Coordinate(args[2],m[14],z)){Error(reply,"bad coordinate");return;}
    if(count==4) {
        Vec3 at{};a.at(&player,&at);float yaw;
        if(!Coordinate(args[3],Yaw(at),yaw)){Error(reply,"bad yaw");return;}
        SetYaw(m,yaw);
    }
    m[12]=x;m[13]=y;m[14]=z;a.moveTo(&player,m);PoseReply(player,reply);
}
// look <yaw|~delta>: turn the hero in place.
void Look(char args[][kArg],int count,char* reply) {
    if(count!=1){Error(reply,"usage: look yaw  (degrees, 0 = +Z, 90 = +X; ~90 = turn right)");return;}
    Entity player;alignas(16) float m[16];if(!HeroPose(player,m,reply))return;
    Vec3 at{};a.at(&player,&at);float yaw;
    if(!Coordinate(args[0],Yaw(at),yaw)){Error(reply,"bad yaw");return;}
    SetYaw(m,std::fmod(yaw,360.f));a.moveTo(&player,m);PoseReply(player,reply);
}
// --- entities: gCWorld::EnumEntities walks every layer of the enabled sectors (flag 1), statics included ----
// Pointers from the walk live only for this command.
const uint8_t* EntityId(void* entity){return static_cast<const uint8_t*>(reinterpret_cast<void*(*)(void*)>((*static_cast<void***>(entity))[g_idSlot])(entity));}
void FormatGuid(const uint8_t* b,char* out,size_t size) {
    uint32_t d1;uint16_t d2,d3;memcpy(&d1,b,4);memcpy(&d2,b+4,2);memcpy(&d3,b+6,2);
    snprintf(out,size,"{%08X-%04X-%04X-%02X%02X-%02X%02X%02X%02X%02X%02X}",d1,d2,d3,b[8],b[9],b[10],b[11],b[12],b[13],b[14],b[15]);
}
// Same text form as risen-formats format_guid; braces optional, case ignored.
bool ParseGuid(const char* text,uint8_t* b) {
    if(*text=='{')++text;
    unsigned v[11];
    if(sscanf_s(text,"%8x-%4x-%4x-%2x%2x-%2x%2x%2x%2x%2x%2x",&v[0],&v[1],&v[2],&v[3],&v[4],&v[5],&v[6],&v[7],&v[8],&v[9],&v[10])!=11)return false;
    uint32_t d1=v[0];uint16_t d2=static_cast<uint16_t>(v[1]),d3=static_cast<uint16_t>(v[2]);
    memcpy(b,&d1,4);memcpy(b+4,&d2,2);memcpy(b+6,&d3,2);
    for(int i=0;i<8;++i)b[8+i]=static_cast<uint8_t>(v[3+i]);
    return true;
}
// Equipment / inventory: an item with an owner (Entity::GetOwner), or attached to a slot.
bool Carried(Entity& e){if(!a.item(&e))return false;if(a.attached(&e))return true;Entity o;a.owner(&e,&o);return o.e!=nullptr;}
const char* Kind(Entity& e){return a.npc(&e)?"npc":a.item(&e)?"item":"object";}
void EntityName(Entity& e,char* out,size_t size) {
    void* text=nullptr;a.name(&e,&text);
    snprintf(out,size,"%s",text?a.stringText(&text):"");a.stringFree(&text);
}
bool Contains(const char* text,const char* part) {
    for(;*text;++text){size_t i=0;while(part[i]&&tolower(static_cast<unsigned char>(text[i]))==tolower(static_cast<unsigned char>(part[i])))++i;if(!part[i])return true;}
    return !*part;
}
// "--key value" among args; nullptr when absent.
const char* Option(char args[][kArg],int count,const char* key) {
    for(int i=0;i+1<count;++i)if(!strcmp(args[i],key))return args[i+1];
    return nullptr;
}
constexpr int kNearMax=100;
struct NearScan {
    Vec3 center;float radius2;const char* kind;const char* name;void* skip;bool all;
    int scanned=0,matched=0,count=0,limit=20;
    struct Hit{void* e;float d2;} hits[kNearMax];
};
bool NearVisit(void* entity,void* context) {
    auto& s=*static_cast<NearScan*>(context);++s.scanned;
    if(!entity||entity==s.skip)return true;
    Entity e{entity};Vec3 p{};a.position(&e,&p);
    float dx=p.x-s.center.x,dy=p.y-s.center.y,dz=p.z-s.center.z,d2=dx*dx+dy*dy+dz*dz;
    if(!(d2<=s.radius2))return true;
    if(s.kind&&strcmp(Kind(e),s.kind))return true;
    // Default: what is actually in the world around the hero. Loaded but not spawned entities (e.g. of
    // disabled sectors) are outside the processing range; carried items are equipment/inventory.
    if(!s.all&&(!a.processing(&e)||Carried(e)))return true;
    if(s.name){char name[128];EntityName(e,name,sizeof(name));if(!Contains(name,s.name))return true;}
    ++s.matched;
    // Keep the nearest `limit` hits, sorted by distance.
    int i;
    if(s.count<s.limit)i=s.count++;
    else if(s.hits[s.limit-1].d2<=d2)return true;
    else i=s.limit-1;
    while(i>0&&s.hits[i-1].d2>d2){s.hits[i]=s.hits[i-1];--i;}
    s.hits[i]={entity,d2};
    return true;
}
// near [--radius cm] [--limit n] [--kind item|npc|object] [--name part] [--all]: entities around the hero,
// nearest first; --all includes entities outside the processing range and carried items.
void Near(char args[][kArg],int count,char* reply) {
    Entity player;a.player(&player);if(!player.e){Error(reply,"no hero: load a game first");return;}
    void* world=a.currentWorld();if(!world){Error(reply,"no world");return;}
    NearScan s{}; // entity pointers are local to this request, including the sorted hits
    float radius=2000.f;
    if(const char* r=Option(args,count,"--radius"))radius=std::strtof(r,nullptr);
    if(const char* l=Option(args,count,"--limit"))s.limit=atoi(l);
    if(!(radius>0&&radius<=100000.f)||s.limit<1||s.limit>kNearMax){Error(reply,"usage: near [--radius 1..100000 cm] [--limit 1..100] [--kind item|npc|object] [--name part] [--all]");return;}
    s.kind=Option(args,count,"--kind");s.name=Option(args,count,"--name");s.skip=player.e;
    for(int i=0;i<count;++i)if(!strcmp(args[i],"--all"))s.all=true;
    if(s.kind&&strcmp(s.kind,"item")&&strcmp(s.kind,"npc")&&strcmp(s.kind,"object")){Error(reply,"--kind is item, npc or object");return;}
    a.position(&player,&s.center);s.radius2=radius*radius;
    a.enumEntities(world,NearVisit,&s,1);
    int n=snprintf(reply,kReply,"{\"ok\":true,\"scanned\":%d,\"matched\":%d,\"entities\":[",s.scanned,s.matched);
    for(int i=0;i<s.count&&n<kReply-512;++i) {
        Entity e{s.hits[i].e};Vec3 p{};a.position(&e,&p);
        char guid[40],name[128],escaped[256]{};FormatGuid(EntityId(e.e),guid,sizeof(guid));
        EntityName(e,name,sizeof(name));JsonEscape(escaped,sizeof(escaped),name);
        n+=snprintf(reply+n,kReply-n,"%s{\"guid\":\"%s\",\"name\":\"%s\",\"kind\":\"%s\",\"pos\":[%.0f,%.0f,%.0f],\"d\":%.0f}",
            i?",":"",guid,escaped,Kind(e),p.x,p.y,p.z,std::sqrt(s.hits[i].d2));
    }
    snprintf(reply+n,kReply-n,"]}");
}
struct FindScan {uint8_t id[16];void* found=nullptr;};
bool FindVisit(void* entity,void* context) {
    auto& s=*static_cast<FindScan*>(context);
    if(entity&&!memcmp(EntityId(entity),s.id,16)){s.found=entity;return false;}
    return true;
}
// The entity with this GUID in the current world, or null.
void* FindEntity(const char* guid,char* reply,bool includeDisabledSectors=false) {
    FindScan s;
    if(!ParseGuid(guid,s.id)){Error(reply,"bad GUID, expected {XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}");return nullptr;}
    void* world=a.currentWorld();if(!world){Error(reply,"no world");return nullptr;}
    a.enumEntities(world,FindVisit,&s,includeDisabledSectors?2:1);
    if(!s.found)Error(reply,includeDisabledSectors?"no loaded entity with this GUID":"no entity with this GUID in the enabled sectors");
    return s.found;
}
// show <guid>: one entity in more detail (rotation rows, dynamic or static, distance to the hero).
void Show(char args[][kArg],int count,char* reply) {
    if(count!=1){Error(reply,"usage: show <guid>");return;}
    void* found=FindEntity(args[0],reply);if(!found)return;
    Entity e{found},player;a.player(&player);
    alignas(16) float m[16];a.pose(&e,m);
    Vec3 p{},at{},h{};a.position(&e,&p);a.at(&e,&at);
    char guid[40],name[128],escaped[256]{};FormatGuid(EntityId(found),guid,sizeof(guid));
    EntityName(e,name,sizeof(name));JsonEscape(escaped,sizeof(escaped),name);
    bool dynamic=*static_cast<void**>(found)==a.dynamicVtable;
    int n=snprintf(reply,kReply,"{\"ok\":true,\"guid\":\"%s\",\"name\":\"%s\",\"kind\":\"%s\",\"dynamic\":%s,\"processing\":%s,\"carried\":%s,\"pos\":[%.1f,%.1f,%.1f],\"yaw\":%.1f,"
        "\"rot\":[%.3f,%.3f,%.3f,%.3f,%.3f,%.3f,%.3f,%.3f,%.3f]",guid,escaped,Kind(e),dynamic?"true":"false",a.processing(&e)?"true":"false",Carried(e)?"true":"false",p.x,p.y,p.z,Yaw(at),
        m[0],m[1],m[2],m[4],m[5],m[6],m[8],m[9],m[10]);
    if(player.e){a.position(&player,&h);float dx=p.x-h.x,dy=p.y-h.y,dz=p.z-h.z;n+=snprintf(reply+n,kReply-n,",\"d\":%.0f",std::sqrt(dx*dx+dy*dy+dz*dz));}
    snprintf(reply+n,kReply-n,"}");
}
// Entity to move/rotate: spawned (processing range), not the hero (teleport), not carried, within 100 m.
bool Editable(const char* guid,Entity& e,float* m,char* reply) {
    Entity player;a.player(&player);if(!player.e){Error(reply,"no hero: load a game first");return false;}
    e.e=FindEntity(guid,reply);if(!e.e)return false;
    if(e.e==player.e){Error(reply,"that is the hero: use teleport / look");return false;}
    if(Carried(e)){Error(reply,"carried item (inventory/equipment); refused");return false;}
    if(!a.processing(&e)){Error(reply,"not spawned (outside the processing range); refused");return false;}
    Vec3 p{},h{};a.position(&e,&p);a.position(&player,&h);
    float dx=p.x-h.x,dy=p.y-h.y,dz=p.z-h.z;
    if(!(dx*dx+dy*dy+dz*dz<=10000.f*10000.f)){Error(reply,"more than 100 m from the hero; refused");return false;}
    a.pose(&e,m);
    if(std::fabs(m[12]-p.x)>5.f||std::fabs(m[13]-p.y)>5.f||std::fabs(m[14]-p.z)>5.f){Error(reply,"unexpected pose layout; refused");return false;}
    return true;
}
void EditReply(Entity& e,char* reply) {
    Vec3 p{},at{};a.position(&e,&p);a.at(&e,&at);
    bool dynamic=*static_cast<void**>(e.e)==a.dynamicVtable;
    snprintf(reply,kReply,"{\"ok\":true,\"pos\":[%.0f,%.0f,%.0f],\"yaw\":%.0f,\"dynamic\":%s}",p.x,p.y,p.z,Yaw(at),dynamic?"true":"false");
}
// move <guid> x y z (~ = relative to the entity): Entity::MoveTo, rotation kept.
void Move(char args[][kArg],int count,char* reply) {
    if(count!=4){Error(reply,"usage: move <guid> x y z  (~ = relative, e.g. ~0 ~50 ~0)");return;}
    Entity e;alignas(16) float m[16];if(!Editable(args[0],e,m,reply))return;
    float x,y,z;
    if(!Coordinate(args[1],m[12],x)||!Coordinate(args[2],m[13],y)||!Coordinate(args[3],m[14],z)){Error(reply,"bad coordinate");return;}
    m[12]=x;m[13]=y;m[14]=z;a.moveTo(&e,m);EditReply(e,reply);
}
// rotate <guid> <yaw|~delta>: turn around the world Y axis; tilt/roll and scale of the axes are kept.
void Rotate(char args[][kArg],int count,char* reply) {
    if(count!=2){Error(reply,"usage: rotate <guid> yaw  (degrees, ~90 = turn right)");return;}
    Entity e;alignas(16) float m[16];if(!Editable(args[0],e,m,reply))return;
    Vec3 at{};a.at(&e,&at);float now=Yaw(at),target;
    if(!Coordinate(args[1],now,target)){Error(reply,"bad yaw");return;}
    // Same convention as SetYaw: (x, z) -> (x cos d + z sin d, -x sin d + z cos d) for every axis row.
    float d=(target-now)*0.0174532925f,s=std::sin(d),c=std::cos(d);
    for(int row=0;row<3;++row){float* v=m+row*4;float x=v[0],z=v[2];v[0]=x*c+z*s;v[2]=-x*s+z*c;}
    a.moveTo(&e,m);EditReply(e,reply);
}

void Climbable(char args[][kArg],int count,char* reply) {
    if((count!=1&&count!=2)||(count==2&&strcmp(args[1],"on")&&strcmp(args[1],"off"))) {
        Error(reply,"usage: climbable <guid> [on|off]");return;
    }
    if(!g_versionOk||!g_idSlot||!ClimbInit()){Error(reply,"climbable API/build unavailable (see log)");return;}
    if(a.dialog()){Error(reply,"dialog camera active");return;}
    Entity e;alignas(16) float m[16];if(!Editable(args[0],e,m,reply))return;
    if(a.npc(&e)){Error(reply,"NPC collision settings refused");return;}
    const void* shape=c.shape(&e);if(!shape){Error(reply,"entity has no collision shape");return;}
    const bool before=*c.get(shape);
    if(count==2) {
        const bool enabled=!strcmp(args[1],"on");
        if(enabled!=before)c.set(const_cast<void*>(shape),&enabled); // native before/after property notifications
        if(*c.get(shape)!=enabled){Error(reply,"engine did not apply climbable flag");return;}
    }
    char guid[40];FormatGuid(EntityId(e.e),guid,sizeof(guid));
    snprintf(reply,kReply,"{\"ok\":true,\"guid\":\"%s\",\"before\":%s,\"climbable\":%s,\"effective\":%s}",
        guid,before?"true":"false",*c.get(shape)?"true":"false",c.effective(shape)?"true":"false");
}

void FreezeItem(char args[][kArg],int count,char* reply,bool frozen) {
    if(count!=1){Error(reply,frozen?"usage: freeze <guid>":"usage: release <guid>");return;}
    if(!g_versionOk||!g_idSlot||!PhysicsInit()){Error(reply,"physics API/build unavailable (see log)");return;}
    if(a.dialog()){Error(reply,"dialog camera active");return;}
    Entity e;alignas(16) float m[16];if(!Editable(args[0],e,m,reply))return;
    if(a.npc(&e)||(!a.item(&e)&&*static_cast<void**>(e.e)!=a.dynamicVtable)||!p.bodyValid(&e)) {
        Error(reply,"needs a loose item/dynamic object with a rigid body; NPC/static object refused");return;
    }
    const uint32_t before=p.flags(&e);
    if(!RisenPhysics::SetFrozen(p,e,frozen)){Error(reply,"rigid body unavailable");return;}
    void* body=p.body(&e);const uint32_t after=p.flags(&e);
    if(!body||after!=RisenPhysics::Flags(before,frozen)||!*p.physicsEnabled(body)) {
        Error(reply,"engine did not apply physics state");return;
    }
    char guid[40];FormatGuid(EntityId(e.e),guid,sizeof(guid));
    snprintf(reply,kReply,"{\"ok\":true,\"guid\":\"%s\",\"frozen\":%s,\"flags\":%u,\"physics\":true,\"gravity\":%s}",
        guid,frozen?"true":"false",after,(after&RisenPhysics::NoGravity)?"false":"true");
}

bool CharacterGroup(int group) {
    const SweepGroups* groups=d.sweepGroups();
    if(!groups||!groups->data||groups->count<1||groups->count>32)return false;
    for(int i=0;i<groups->count;++i)if(groups->data[i]==group)return true;
    return false;
}
struct NativeRef {void* value=nullptr;~NativeRef(){if(value)d.release(value);}};
// Keep the original Static shape for character floor rays/sweeps. An identical Dynamic shape in the SAME
// actor provides ground contacts. PhysX never collides shapes within one actor. TotalMass remains unchanged.
bool PreparePhysicalBox(void* box,NativeRef& copy,char* reply) {
    if(!d.canCollide(d.scene(),2,1)||!CharacterGroup(1)){Error(reply,"scene lacks required Static/Dynamic filters");return false;}
    copy.value=d.clone(box);if(!copy.value){Error(reply,"could not clone instance box");return false;}
    EnumValue group=*d.shapeGroup(copy.value);group.value=2;d.setGroup(copy.value,&group);
    if(d.type(copy.value)->value!=3||d.shapeGroup(copy.value)->value!=2){Error(reply,"physical box clone invalid");return false;}
    return true;
}
bool HasPhysicalBox(void* ps,void* copy) {
    const ShapeList* list=d.shapes(ps);
    return list&&list->count==2&&list->data&&list->data[1]==copy&&d.shapeOwner(copy)==ps&&d.shapeGroup(copy)->value==2;
}
// Native OnCopyFrom clones each collision shape and sets its source PS; refuse shared/template shapes.
void* OwnedBox(void* ps,char* reply) {
    const ShapeList* shapes=d.shapes(ps);
    if(!shapes||shapes->count!=1||!shapes->data||!shapes->data[0]||d.type(shapes->data[0])->value!=3) {
        Error(reply,"rigid conversion currently supports one box collider only");return nullptr;
    }
    void* box=shapes->data[0];
    if(d.shapeOwner(box)!=ps||*d.disabled(box)||*d.noResponse(box)) {
        Error(reply,"needs an instance-owned box with collision and response enabled");return nullptr;
    }
    return box;
}
// Add a native body to a unit-scale dynamic entity with exactly one box collider, initially frozen.
void MakeRigid(char args[][kArg],int count,char* reply) {
    if(count!=1&&count!=2){Error(reply,"usage: rigid <guid> [mass-kg, default 25]");return;}
    float mass=25.f;
    if(count==2) {char* end=nullptr;mass=std::strtof(args[1],&end);
        if(!args[1][0]||!end||*end||!std::isfinite(mass)||mass<.1f||mass>10000.f){Error(reply,"mass must be 0.1..10000 kg");return;}}
    if(!g_versionOk||!g_idSlot||!RigidInit()){Error(reply,"rigid-body conversion API/build unavailable (see log)");return;}
    if(a.dialog()){Error(reply,"dialog camera active");return;}
    Entity e;alignas(16) float m[16];if(!Editable(args[0],e,m,reply))return;
    if(a.npc(&e)||a.item(&e)||*static_cast<void**>(e.e)!=a.dynamicVtable){Error(reply,"needs a non-NPC dynamic object (e.g. spawned crate)");return;}
    if(p.bodyValid(&e)){Error(reply,"object already has a rigid body; use freeze/release");return;}
    for(int row=0;row<3;++row)for(int other=row;other<3;++other) {
        float dot=0;for(int col=0;col<3;++col)dot+=m[row*4+col]*m[other*4+col];
        if(!std::isfinite(dot)||std::fabs(dot-(row==other?1.f:0.f))>.001f){Error(reply,"rigid conversion requires an unscaled orthogonal pose");return;}
    }
    void* shape=const_cast<void*>(c.shape(&e));if(!shape){Error(reply,"object has no collider");return;}
    void* box=OwnedBox(shape,reply);if(!box)return;
    const uint32_t oldShapeGroup=d.shapeGroup(box)->value;
    if(oldShapeGroup!=1){Error(reply,"conversion requires a Static shape group");return;}
    const EnumValue oldGroup=*d.group(shape);
    if(oldGroup.value!=1){Error(reply,"conversion requires the original Static collision group");return;}
    NativeRef physical;if(!PreparePhysicalBox(box,physical,reply))return;
    // CreateObject post-initializes native property defaults and gives us one reference. AddPropertySet
    // takes its own reference; we release ours on every path, including failed attach/rollback.
    NativeRef body{d.make()};
    if(!body.value){Error(reply,"could not create native body");return;}
    d.mass(body.value,&mass);const bool enabled=true;p.enablePhysics(body.value,&enabled);
    if(!d.add(e.e,body.value)){Error(reply,"could not attach native body");return;}
    bool shapeAdded=false;
    auto rollback=[&]() {
        d.destroyPhysics(e.e);const bool removed=d.remove(e.e,body.value);
        if(shapeAdded)d.removeShape(shape,physical.value);
        d.setGroup(shape,&oldGroup);d.createPhysics(e.e);a.moveTo(&e,m);
        const void* restored=d.physicsObject(e.e);
        return removed&&!p.bodyValid(&e)&&d.group(shape)->value==oldGroup.value&&d.shapeGroup(box)->value==oldShapeGroup&&restored&&d.validPhysics(restored);
    };
    bool ok=p.body(&e)==body.value&&RisenPhysics::SetFrozen(p,e,true);
    EnumValue dynamicGroup=oldGroup;dynamicGroup.value=2; // native eECollisionGroup_Dynamic
    if(ok) {
        d.setGroup(shape,&dynamicGroup);
        // A static NxActor cannot acquire a dynamic body in place. Recreate through engine ownership APIs.
        d.destroyPhysics(e.e);
        shapeAdded=d.addShape(shape,physical.value)==1;
        d.createPhysics(e.e);
        const void* object=d.physicsObject(e.e);
        ok=shapeAdded&&HasPhysicalBox(shape,physical.value)&&object&&d.validPhysics(object)&&d.group(shape)->value==2&&d.shapeGroup(box)->value==1;
    }
    if(ok) {
        a.moveTo(&e,m);d.enter(body.value);
        ok=RisenPhysics::SetFrozen(p,e,true)&&std::fabs(*d.getMass(body.value)-mass)<.001f&&
            (p.flags(&e)&RisenPhysics::Frozen)==RisenPhysics::Frozen;
    }
    if(!ok){Error(reply,rollback()?"native conversion failed; original static physics restored":"native conversion failed; rollback incomplete (see log)");return;}
    char guid[40];FormatGuid(EntityId(e.e),guid,sizeof(guid));
    snprintf(reply,kReply,"{\"ok\":true,\"guid\":\"%s\",\"body_added\":true,\"mass\":%.1f,\"frozen\":true}",guid,mass);
}

// Inspect filtering even on a fallen, cached-out entity. No writes or retained pointers.
void PhysicsInfo(char args[][kArg],int count,char* reply) {
    if(count!=1){Error(reply,"usage: physics <guid>");return;}
    if(!g_versionOk||!g_idSlot||!RigidInit()){Error(reply,"physics API unavailable");return;}
    Entity e{FindEntity(args[0],reply)};if(!e.e)return;
    const void* ps=c.shape(&e);if(!ps){Error(reply,"no collision PS");return;}
    const ShapeList* list=d.shapes(ps);const void* box=list&&list->count>=1&&list->data?list->data[0]:nullptr;
    const bool body=p.bodyValid(&e);void* rb=body?p.body(&e):nullptr;
    snprintf(reply,kReply,"{\"ok\":true,\"body\":%s,\"flags\":%u,\"mass\":%.1f,\"group\":%u,\"shapes\":%d,\"shape_group\":%u,\"physical_shape_group\":%u,\"disabled\":%s,\"no_response\":%s,\"static_static\":%s,\"dynamic_static\":%s,\"movement_static\":%s,\"door_static\":%s,\"character_sweep\":%s}",
        rb?"true":"false",body?p.flags(&e):0,rb?*d.getMass(rb):0,d.group(ps)->value,list?list->count:0,
        box?d.shapeGroup(box)->value:0,list&&list->count==2?d.shapeGroup(list->data[1])->value:0,box&&*d.disabled(box)?"true":"false",box&&*d.noResponse(box)?"true":"false",
        d.canCollide(d.scene(),1,1)?"true":"false",d.canCollide(d.scene(),2,1)?"true":"false",
        d.canCollide(d.scene(),6,1)?"true":"false",d.canCollide(d.scene(),20,1)?"true":"false",
        box&&CharacterGroup(d.shapeGroup(box)->value)?"true":"false");
}

// No raw character fields: GetSpatialState returns a native gSSpatialState whose first float is FloorY
// (verified in Script GetFloorY). Refresh is the same native operation as that getter, explicitly requested.
void FloorInfo(char args[][kArg],int count,char* reply) {
    if(count>1||(count==1&&strcmp(args[0],"refresh")&&strcmp(args[0],"check")&&strcmp(args[0],"wake")&&strcmp(args[0],"idle-on")&&strcmp(args[0],"idle-off"))) {
        Error(reply,"usage: floor [refresh|check|wake|idle-on|idle-off]");return;
    }
    if(!g_versionOk||!g_idSlot||!RigidInit()){Error(reply,"floor API unavailable");return;}
    Entity hero;a.player(&hero);if(!hero.e||a.dialog()){Error(reply,"needs a hero and no dialog");return;}
    void* character=const_cast<void*>(d.character(&hero));if(!character){Error(reply,"no character movement");return;}
    const float before=*d.spatial(character);
    if(count==1) {
        if(!strcmp(args[0],"refresh"))d.refreshFloor(character,true);
        else if(!strcmp(args[0],"check"))d.checkChangedStates(character);
        else if(!strcmp(args[0],"wake")) {
            if(d.movementMode(character)!=1){Error(reply,"wake requires native idle mode");return;}
            // Diagnostic only: native CheckChangedMovementStates uses mode 4 when idle support is invalid.
            // No pose/velocity writes. This one-shot experiment does not establish continuous riding.
            d.refreshFloor(character,false);d.setMovementMode(character,4);
        }
        else {const bool enabled=!strcmp(args[0],"idle-on");d.setPushIdle(character,&enabled);}
    }
    void* ground=d.goalGround(character);char guid[40]{};if(ground)FormatGuid(EntityId(ground),guid,sizeof(guid));
    Vec3 pos{};a.position(&hero,&pos);
    char currentGuid[40]{},goalGuid[40]{};
    void* currentProxy=static_cast<uint8_t*>(character)+0x160;
    void* goalProxy=static_cast<uint8_t*>(character)+0x200;
    void* currentGround=currentProxy?d.proxyEntity(currentProxy):nullptr;
    void* goalGround=goalProxy?d.proxyEntity(goalProxy):nullptr;
    if(currentGround)FormatGuid(EntityId(currentGround),currentGuid,sizeof(currentGuid));
    if(goalGround)FormatGuid(EntityId(goalGround),goalGuid,sizeof(goalGuid));
    // 0x1fb is written by CheckChangedMovementStates when the current support moved.
    const auto ps=static_cast<const uint8_t*>(character);
    snprintf(reply,kReply,"{\"ok\":true,\"hero_y\":%.2f,\"cached_floor_y\":%.2f,\"floor_y\":%.2f,\"standing\":%s,\"push_idle\":%s,\"movement_mode\":%d,\"movement_flags_174\":%u,\"support_changed_1fb\":%s,\"current_ground\":\"%s\",\"goal_ground\":\"%s\",\"same_ground\":%s}",
        pos.y,before,*d.spatial(character),d.standing(character)?"true":"false",*d.pushIdle(character) ? "true":"false",
        d.movementMode(character),static_cast<unsigned>(ps[0x174]),ps[0x1fb]?"true":"false",currentGuid,goalGuid,
        currentGround&&goalGround&&currentGround==goalGround?"true":"false");
}

// Recovery alone allows cached-out objects. Destination <=100m from hero, source <=100m horizontally.
// Only a non-NPC dynamic object with a body; freeze BEFORE moving so it cannot fall again on cache-in.
void Recover(char args[][kArg],int count,char* reply) {
    if(count!=4){Error(reply,"usage: recover <guid> x y z");return;}
    if(!g_versionOk||!g_idSlot||!RigidInit()){Error(reply,"physics API unavailable");return;}
    Entity hero;a.player(&hero);if(!hero.e||a.dialog()){Error(reply,"needs a hero and no dialog");return;}
    Entity e{FindEntity(args[0],reply)};if(!e.e)return;
    if(e.e==hero.e||a.npc(&e)||a.item(&e)||*static_cast<void**>(e.e)!=a.dynamicVtable||!p.bodyValid(&e)) {
        Error(reply,"recovery requires a non-NPC dynamic object with a body");return;
    }
    Vec3 h{},pos{};a.position(&hero,&h);a.position(&e,&pos);
    float x,y,z;
    if(!Coordinate(args[1],pos.x,x)||!Coordinate(args[2],pos.y,y)||!Coordinate(args[3],pos.z,z)){Error(reply,"bad coordinate");return;}
    const float dx=x-h.x,dy=y-h.y,dz=z-h.z,sx=pos.x-h.x,sz=pos.z-h.z;
    if(!(dx*dx+dy*dy+dz*dz<=10000.f*10000.f&&sx*sx+sz*sz<=10000.f*10000.f)) {
        Error(reply,"recovery source/destination more than 100 m from hero");return;
    }
    alignas(16) float m[16];a.pose(&e,m);
    if(!RisenPhysics::SetFrozen(p,e,true)){Error(reply,"body unavailable");return;}
    m[12]=x;m[13]=y;m[14]=z;a.moveTo(&e,m);EditReply(e,reply);
}

// Repair a previous conversion's Static/Dynamic filter, leaving it frozen for a coordinated release.
void RepairRigid(char args[][kArg],int count,char* reply) {
    if(count!=1){Error(reply,"usage: rigid-repair <guid>");return;}
    if(!g_versionOk||!g_idSlot||!RigidInit()){Error(reply,"physics API unavailable");return;}
    if(a.dialog()){Error(reply,"dialog camera active");return;}
    Entity e;alignas(16) float m[16];if(!Editable(args[0],e,m,reply))return;
    if(a.npc(&e)||a.item(&e)||*static_cast<void**>(e.e)!=a.dynamicVtable||!p.bodyValid(&e)) {
        Error(reply,"needs a converted dynamic object with a body");return;
    }
    void* ps=const_cast<void*>(c.shape(&e));if(!ps){Error(reply,"no collision PS");return;}
    void* box=OwnedBox(ps,reply);if(!box)return;
    const int before=d.shapeGroup(box)->value;
    if(d.group(ps)->value!=2||(before!=1&&before!=2&&before!=6)){Error(reply,"unsupported actor/box group");return;}
    NativeRef physical;if(!PreparePhysicalBox(box,physical,reply))return;
    if(!RisenPhysics::SetFrozen(p,e,true)){Error(reply,"body unavailable");return;}
    d.destroyPhysics(e.e);
    if(before!=1)d.setShapeGroup(ps,before,1);
    const bool added=d.addShape(ps,physical.value)==1;
    d.createPhysics(e.e);const void* object=d.physicsObject(e.e);
    if(!added||!HasPhysicalBox(ps,physical.value)||!object||!d.validPhysics(object)) {
        d.destroyPhysics(e.e);if(added)d.removeShape(ps,physical.value);
        if(before!=1)d.setShapeGroup(ps,1,before);
        d.createPhysics(e.e);a.moveTo(&e,m);
        Error(reply,"dual-box repair failed; restored original collider");return;
    }
    a.moveTo(&e,m);RisenPhysics::SetFrozen(p,e,true);
    snprintf(reply,kReply,"{\"ok\":true,\"shapes\":2,\"shape_group\":1,\"physical_shape_group\":2,\"frozen\":true}");
}

struct CompoundBoundsFixture {
    const char* name;
    const char* path;
    const char* rootId;
};
bool LoadCompoundBoundsFixture(const CompoundBoundsFixture& fixture,Template& source,char* reply);

// spawn <exact-template-name> [x y z [yaw]], one entity, relative coordinates use hero position/yaw.
// Default: 3 m ahead of the hero and 50 cm above their feet. No ground snapping or overlap solver here.
void Spawn(char args[][kArg],int count,char* reply,const CompoundBoundsFixture* compound=nullptr,bool temporary=false) {
    if(count!=1&&count!=4&&count!=5){Error(reply,"usage: spawn <template> [x y z [yaw]] (~ = relative to hero)");return;}
    if(!g_versionOk||!g_idSlot||!SpawnInit()){Error(reply,"spawn API/build unavailable (see log)");return;}
    for(const unsigned char* p=reinterpret_cast<const unsigned char*>(args[0]);*p;++p)
        if(!isalnum(*p)&&*p!='_'&&*p!='-'){Error(reply,"template must be an exact engine name (letters, digits, _ or -)");return;}
    if(!args[0][0]){Error(reply,"template name is empty");return;}
    Entity player;alignas(16) float m[16];if(!HeroPose(player,m,reply))return;
    const Vec3 hero{m[12],m[13],m[14]};Vec3 at{};a.at(&player,&at);
    float yaw=Yaw(at);
    float x=hero.x+300.f*std::sin(yaw*0.0174532925f),y=hero.y+50.f,z=hero.z+300.f*std::cos(yaw*0.0174532925f);
    if(count>=4&&(!Coordinate(args[1],hero.x,x)||!Coordinate(args[2],hero.y,y)||!Coordinate(args[3],hero.z,z))) {
        Error(reply,"bad coordinate");return;
    }
    if(count==5&&!Coordinate(args[4],yaw,yaw)){Error(reply,"bad yaw");return;}
    const float dx=x-hero.x,dy=y-hero.y,dz=z-hero.z;
    if(!std::isfinite(dx*dx+dy*dy+dz*dz)||dx*dx+dy*dy+dz*dz>10000.f*10000.f){Error(reply,"spawn is farther than 100 m from hero");return;}
    void* world=a.currentWorld();
    if(!world||static_cast<const uint8_t*>(world)[0x71]==1){Error(reply,"world is not ready for spawning");return;}
    void* sector=s.systemSector(world);
    if(!sector||!s.sectorData(sector)){Error(reply,"system sector is not ready");return;}
    void* layer=s.systemLayer(world);
    if(!layer||!s.layerContext(layer)){Error(reply,"system layer is not ready");return;}
    struct ScopedTemplate {
        Template value;
        explicit ScopedTemplate(const char* name){if(name)s.create(&value,name);else s.proxyCtor(&value);}
        ~ScopedTemplate(){s.free(&value);}
    } source(compound?nullptr:args[0]);
    if(compound&&!LoadCompoundBoundsFixture(*compound,source.value,reply))return;
    if(!s.valid(&source.value)) {
        Error(reply,compound?"compound fixture proxy has no valid ID":"template not found by exact engine name");return;
    }
    // Build a unit-scale upright pose, not the hero's animation/scale matrix.
    SetYaw(m,yaw);m[12]=x;m[13]=y;m[14]=z;m[15]=1.f;
    Template argument;s.copy(&argument,&source.value);
    Entity created;s.spawn(&created,&argument,m,temporary||compound); // native Spawn consumes argument, not source
    if(!created.e){Error(reply,"engine did not create an entity");return;}
    char guid[40],name[128],escaped[256]{};FormatGuid(EntityId(created.e),guid,sizeof(guid));
    EntityName(created,name,sizeof(name));JsonEscape(escaped,sizeof(escaped),name);
    Vec3 pos{};a.position(&created,&pos);
    snprintf(reply,kReply,"{\"ok\":true,\"guid\":\"%s\",\"name\":\"%s\",\"kind\":\"%s\",\"pos\":[%.1f,%.1f,%.1f]}",
        guid,escaped,Kind(created),pos.x,pos.y,pos.z);
}
// time HH:MM: world clock through the exported setters (saved with the game; affects NPC schedules).
void Time(char args[][kArg],int count,char* reply) {
    unsigned hour=0,minute=0;
    if(count!=1||sscanf_s(args[0],"%u:%u",&hour,&minute)!=2||hour>23||minute>59){Error(reply,"usage: time HH:MM");return;}
    void* clock=WorldClock();if(!clock){Error(reply,"no world clock: load a game first");return;}
    uint32_t h=hour,m=minute,sec=0;a.setHour(clock,&h);a.setMinute(clock,&m);a.setSecond(clock,&sec);
    snprintf(reply,kReply,"{\"ok\":true,\"day\":%u,\"time\":\"%02u:%02u\"}",*ClockField(clock,0x2c),*ClockField(clock,0x30),*ClockField(clock,0x34));
}
// weather on|off|list: World Debug owns the forced weather (exports RisenDebugClearWeather / RisenDebugWeatherList).
void Weather(char args[][kArg],int count,char* reply) {
    HMODULE debug=GetModuleHandleA("world_debug.dll");
    using ClearFn=int(*)(int,char*,int);using ListFn=bool(*)(char*,int);using ForceFn=int(*)(const char*,char*,int);
    auto clear=debug?reinterpret_cast<ClearFn>(GetProcAddress(debug,"RisenDebugClearWeather")):nullptr;
    auto list=debug?reinterpret_cast<ListFn>(GetProcAddress(debug,"RisenDebugWeatherList")):nullptr;
    auto force=debug?reinterpret_cast<ForceFn>(GetProcAddress(debug,"RisenDebugForceWeather")):nullptr;
    if(!clear||!list||!force){Error(reply,"needs world_debug.dll 0.2.2+");return;}
    if(count!=1){Error(reply,"usage: weather on|off|list|<state>  (on = forced state, default Sunny_Full; off = native weather)");return;}
    if(!strcmp(args[0],"list")) {
        int n=snprintf(reply,kReply,"{\"ok\":true,\"weather\":");
        if(!list(reply+n,kReply-n-2)){Error(reply,"weather unavailable: load a game first");return;}
        n=static_cast<int>(strlen(reply));snprintf(reply+n,kReply-n,"}");return;
    }
    bool on=strcmp(args[0],"off")!=0;
    char message[180]{};
    int state=!strcmp(args[0],"on")||!on?clear(on?1:0,message,sizeof(message)):force(args[0],message,sizeof(message));
    if(state<0){Error(reply,message);return;}
    char escaped[400]{};JsonEscape(escaped,sizeof(escaped),message);
    snprintf(reply,kReply,"{\"ok\":%s,\"forced\":%s,\"msg\":\"%s\"}",(state==1)==on?"true":"false",state==1?"true":"false",escaped);
}
// Splits "args":["a","b",..] into fixed slots; returns the count, -1 on a malformed or too long list.
int JsonArgs(const char* json,char out[][kArg],int max) {
    const char* p=strstr(json,"\"args\"");if(!p)return 0;
    p=strchr(p,'[');if(!p)return -1;++p;
    int count=0;
    for(;;) {
        while(*p==' '||*p==',')++p;
        if(*p==']')return count;
        if(*p!='"'||count==max)return -1;
        size_t n=0;
        for(++p;*p&&*p!='"';++p){if(*p=='\\'&&p[1])++p;if(n+1>=kArg)return -1;out[count][n++]=*p;}
        if(*p!='"')return -1;
        out[count++][n]=0;++p;
    }
}
#include "nav_target_probe.h"
#include "nav_door_probe.h"
#include "nav_path_edit_probe.h"
bool StoryMapInfo(const void*,char*,size_t);
#include "nav_label_probe.h"
#include "nav_story_probe.h"
#include "mesh_bounds_probe.h"
#include "template_bounds_probe.h"
#include "anchor_bounds_probe.h"
#include "particle_bounds_probe.h"
#include "particle_master_probe.h"
#include "light_streaks_probe.h"
#include "tree_billboard_probe.h"
#include "collider_adapt_probe.h"
#include "physics_scene_probe.h"
#include "body_actor_rebuild_probe.h"

void Handle(const char* line,char* reply) {
    char cmd[32],args[8][kArg];
    if(!JsonString(line,"cmd",cmd,sizeof(cmd))){Error(reply,"request needs {\"cmd\":\"<verb>\"}");return;}
    int count=JsonArgs(line,args,8);
    if(count<0){Error(reply,"args must be a list of at most 8 short strings");return;}
    if(!ApiInit()){Error(reply,"game API unavailable (see RisenMods.log)");return;}
    if(!strcmp(cmd,"ping"))Ping(reply);
    else if(!strcmp(cmd,"status"))Status(reply);
    else if(!strcmp(cmd,"teleport"))Teleport(args,count,reply);
    else if(!strcmp(cmd,"look"))Look(args,count,reply);
    else if(!strcmp(cmd,"near")||!strcmp(cmd,"show")||!strcmp(cmd,"move")||!strcmp(cmd,"rotate")) {
        if(!g_idSlot){Error(reply,"entity API unavailable (see RisenMods.log)");return;}
        if(!strcmp(cmd,"near"))Near(args,count,reply);
        else if(!strcmp(cmd,"show"))Show(args,count,reply);
        else if(!strcmp(cmd,"move"))Move(args,count,reply);
        else Rotate(args,count,reply);
    }
    else if(!strcmp(cmd,"time"))Time(args,count,reply);
    else if(!strcmp(cmd,"weather"))Weather(args,count,reply);
    else if(!strcmp(cmd,"spawn"))Spawn(args,count,reply);
    else if(!strcmp(cmd,"climbable"))Climbable(args,count,reply);
    else if(!strcmp(cmd,"freeze")||!strcmp(cmd,"release"))FreezeItem(args,count,reply,!strcmp(cmd,"freeze"));
    else if(!strcmp(cmd,"rigid"))MakeRigid(args,count,reply);
    else if(!strcmp(cmd,"physics"))PhysicsInfo(args,count,reply);
    else if(!strcmp(cmd,"floor"))FloorInfo(args,count,reply);
    else if(!strcmp(cmd,"recover"))Recover(args,count,reply);
    else if(!strcmp(cmd,"rigid-repair"))RepairRigid(args,count,reply);
    else if(!strcmp(cmd,"nav-target"))ProbeNavTarget(args,count,reply);
    else if(!strcmp(cmd,"nav-door"))ProbeNavDoor(args,count,reply);
    else if(!strcmp(cmd,"nav-path-edit"))ProbeNavPathEdit(args,count,reply);
    else if(!strcmp(cmd,"nav-label"))ProbeNavLabel(args,count,reply);
    else if(!strcmp(cmd,"nav-label-guid"))ProbeNavLabel(args,count,reply,true);
    else if(!strcmp(cmd,"nav-story-point"))ProbeNavLabel(args,count,reply,true,true);
    else if(!strcmp(cmd,"nav-story-quest"))ProbeStoryQuest(args,count,reply);
    else if(!strcmp(cmd,"nav-guard-point"))ProbeNavGuardPoint(args,count,reply);
    else if(!strcmp(cmd,"nav-label-names"))ProbeNavLabelNames(args,count,reply);
    else if(!strcmp(cmd,"mesh-bounds"))ProbeMeshBounds(args,count,reply);
    else if(!strcmp(cmd,"template-bounds"))ProbeTemplateBounds(args,count,reply);
    else if(!strcmp(cmd,"spawn-compound-fixture")) SpawnCompoundBoundsFixture(args,count,reply);
    else if(!strcmp(cmd,"spawn-anchor-fixture")) SpawnAnchorBoundsFixture(args,count,reply);
    else if(!strcmp(cmd,"anchor-bounds")) ProbeAnchorBounds(args,count,reply);
    else if(!strcmp(cmd,"spawn-particle-fixture")) SpawnParticleBoundsFixture(args,count,reply);
    else if(!strcmp(cmd,"particle-bounds")) ProbeParticleBounds(args,count,reply);
    else if(!strcmp(cmd,"spawn-particle-master-fixture")) SpawnParticleMasterFixture(args,count,reply);
    else if(!strcmp(cmd,"particle-master-bounds")) ProbeParticleMaster(args,count,reply);
    else if(!strcmp(cmd,"light-streaks-bounds")) ProbeLightStreaks(count,reply);
    else if(!strcmp(cmd,"spawn-light-streaks-fixture")) SpawnLightStreaksFixture(args,count,reply);
    else if(!strcmp(cmd,"light-streaks-owner-bounds")) ProbeLightStreaksOwner(args,count,reply);
    else if(!strcmp(cmd,"tree-billboard-bounds")) ProbeTreeBillboardBounds(count,reply);
    else if(!strcmp(cmd,"tree-billboard-owner-bounds")) ProbeTreeBillboardOwnerBounds(args,count,reply);
    else if(!strcmp(cmd,"collider-adapt"))ProbeColliderAdapt(args,count,reply);
    else if(!strcmp(cmd,"physics-scene"))ProbePhysicsScene(count,reply);
    else if(!strcmp(cmd,"body-actor-rebuild"))ProbeBodyActorRebuild(args,count,reply);
    else if(!strcmp(cmd,"body-actor-state"))ProbeBodyActorState(args,count,reply);
    else Error(reply,"unknown cmd; verbs: ping, status, teleport, look, near, show, move, rotate, time, weather, spawn, climbable, freeze, release, rigid");
}
}

extern "C" __declspec(dllexport) const char* LiveVersion(){return kVersion;}
// One request line -> one reply line (JSON). size must be at least LiveReplySize().
extern "C" __declspec(dllexport) int LiveReplySize(){return kReply;}
extern "C" __declspec(dllexport) void LiveHandle(const char* line,char* reply,int size){
    if(size<kReply){snprintf(reply,size,"{\"ok\":false,\"err\":\"reply buffer too small\"}");return;}
    Handle(line,reply);
}

BOOL WINAPI DllMain(HINSTANCE instance,DWORD reason,LPVOID) {
    // Shadow copies live in bin\mods\live: log to the shared bin\mods\RisenMods.log.
    if(reason==DLL_PROCESS_ATTACH){DisableThreadLibraryCalls(instance);ModInitIn(instance,"live_verbs","..");}
    return TRUE;
}
