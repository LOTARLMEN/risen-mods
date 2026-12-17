#pragma once

struct NavDoorSegment {
    int32_t index=-1;
    float factor=-1.f;
    float currentFactor=-1.f;
};
static_assert(sizeof(NavDoorSegment)==12);

using NavDoorProjection=bool(*)(void*,const Vec3*,int32_t*,float*);

bool InitNavDoorProjection(NavDoorProjection& project) {
    const HMODULE game=GetModuleHandleA("Game.dll"),engine=GetModuleHandleA("Engine.dll");
    const void* (*application)();
    bool (*inEditor)(const void*);
    const uint8_t* setter;
    const uint8_t projectCode[]={0x48,0x89,0x5c,0x24,0x18,0x48,0x89,0x7c,0x24,0x20};
    const uint8_t editorBranchCode[]={0xff,0x15,0x6b,0xfb,0x17,0x00,0x48,0x8b,0xc8,0x48,0x8b,0x10,0xff,0x92,0x08,0x05,0x00,0x00,0x3c,0x01,0x75,0x3d};
    const uint8_t applicationCode[]={0x48,0x8b,0x05,0x81,0xc0,0x79,0x00,0xc3};
    const uint8_t editorCode[]={0x32,0xc0,0xc3};
    const uint8_t segmentSlotsCode[]={0x4c,0x8d,0x8f,0x14,0x01,0x00,0x00,0x48,0x8b,0xd3,0x4c,0x8d,0x87,0x10,0x01,0x00,0x00,0x48,0x8b,0xcf,0xe8,0x4f,0x00,0x00,0x00};
    const uint8_t currentFactorCode[]={0xf3,0x0f,0x10,0x87,0x14,0x01,0x00,0x00,0xf3,0x0f,0x11,0x87,0x18,0x01,0x00,0x00};
    if(!Resolve(game,project,"?Test3DPointOnPath@gCNavPath_PS@@QEAA_NAEBVbCVector@@PEAHPEAM@Z")||
       !Resolve(game,setter,"?SetDoorEntity@gCNavPath_PS@@QEAAXPEAVeCEntity@@AEBVbCVector@@@Z")||
       !Resolve(engine,application,"?GetInstance@eCApplication@@SAAEAV1@XZ")||
       !Resolve(engine,inEditor,"?IsEditorRunning@eCApplication@@UEBA_NXZ")||
       !NativeBytes(project,projectCode)||
       !NativeBytes(reinterpret_cast<const uint8_t*>(project)+0x3f,editorBranchCode)||
       !NativeBytes(setter+0x28,segmentSlotsCode)||!NativeBytes(setter+0x63,currentFactorCode)||
       !NativeBytes(application,applicationCode)||!NativeBytes(inEditor,editorCode))return false;
    // The projection can refresh the stored inverse matrix in editor mode.
    const void* app=application();
    if(!app)return false;
    const auto vtable=*static_cast<const uintptr_t* const*>(app);
    const auto editorSlot=vtable[0x508/sizeof(uintptr_t)];
    const auto expected=reinterpret_cast<uintptr_t>(inEditor);
    if(editorSlot==expected)return true;

    const HMODULE exe=GetModuleHandleW(nullptr);
    if(!exe||Stamp(exe)!=0x63c9b026)return false;
    const auto base=reinterpret_cast<const uint8_t*>(exe);
    const auto headers=reinterpret_cast<const IMAGE_NT_HEADERS*>(
        base+reinterpret_cast<const IMAGE_DOS_HEADER*>(base)->e_lfanew);
    if(headers->OptionalHeader.SizeOfImage!=0x105000)return false;
    const uint8_t editorThunkCode[]={0xff,0x25,0xc7,0x95,0x01,0x00};
    if(editorSlot!=reinterpret_cast<uintptr_t>(base+0x2a93)||
       !NativeBytes(base+0x2a93,editorThunkCode))return false;
    uintptr_t destination;
    memcpy(&destination,base+0x1c060,sizeof(destination));
    return destination==expected;
}

struct NavDoorOwnerScan {
    const NavProbeApi& nav;
    const NavDoorApi& door;
    const uint8_t* path;
    void* pathEntity;
    std::set<std::array<uint8_t,20>> owners;
    unsigned scanned=0;
    bool missingIdentity=false;
    bool allIdsExact=true;
};

bool CollectNavDoorOwners(void* entity,void* context) {
    auto& scan=*static_cast<NavDoorOwnerScan*>(context);
    if(!entity)return true;
    void* set=scan.nav.property(entity,57);
    if(!set)return true;
    ++scan.scanned;
    void* proxy=scan.door.doorPath(set);
    const auto path=scan.door.proxyId(proxy);
    if((!path||memcmp(path,scan.path,16))&&scan.door.entity(proxy)!=scan.pathEntity)return true;
    if(!path||memcmp(path,scan.path,20))scan.allIdsExact=false;
    const auto owner=EntityId(entity);
    if(!owner){scan.missingIdentity=true;return false;}
    std::array<uint8_t,20> id{};
    memcpy(id.data(),owner,id.size());
    scan.owners.insert(id);
    return true;
}

uint32_t NavDoorFactorBits(float value) {
    uint32_t bits;
    memcpy(&bits,&value,sizeof(bits));
    return bits;
}

void ProbeNavDoorSegment(const NavProbeApi& nav,const NavDoorApi& door,void* admin,
                        void* entity,void* doorSet,const char* markerGuid,char* reply) {
    void* world=a.currentWorld();
    if(!world){Error(reply,"no loaded world");return;}
    void* marker=FindEntity(markerGuid,reply,true);
    if(!marker)return;
    Vec3 point{};
    NavDoorMarkerQuery observation;
    if(!NavDoorMarkerPoint(nav,door,marker,point,reply)||
       !QueryNavDoorMarker(nav,admin,point,observation,reply))return;

    void* pathProxy=door.doorPath(doorSet);
    const auto pathId=door.proxyId(pathProxy);
    void* path=door.entity(pathProxy);
    void* pathSet=path?nav.property(path,10):nullptr;
    if(!pathSet||!pathId||!observation.area.path||memcmp(observation.area.id,pathId,20)) {
        Error(reply,"marker does not resolve to the door's current NavPath");
        return;
    }
    const auto resolvedPath=EntityId(path);
    void* reverse=door.pathDoor(pathSet);
    const auto ownerId=EntityId(entity);
    const auto reverseId=reverse?EntityId(reverse):nullptr;
    if(!resolvedPath||memcmp(pathId,resolvedPath,20)||!ownerId||!reverseId||memcmp(ownerId,reverseId,20)) {
        Error(reply,"NavPath or reciprocal door identity differs");
        return;
    }
    NavDoorProjection project{};
    if(!InitNavDoorProjection(project)) {
        Error(reply,"nav-door comparison requires the verified game-mode projection");
        return;
    }
    NavDoorOwnerScan scan{nav,door,pathId,path};
    a.enumEntities(world,CollectNavDoorOwners,&scan,2);
    if(scan.missingIdentity||scan.owners.empty()) {
        Error(reply,"could not enumerate the Door owners of this path");
        return;
    }
    const auto fields=static_cast<const uint8_t*>(pathSet)+0x110;
    NavDoorSegment current,proposed;
    memcpy(&current,fields,sizeof(current));
    const bool found=project(pathSet,&point,&proposed.index,&proposed.factor);
    if(found)proposed.currentFactor=proposed.factor;
    else proposed=NavDoorSegment{};
    if(memcmp(&current,fields,sizeof(current))) {
        Error(reply,"live path binding changed during the projection");
        return;
    }

    char owner[96],pathJson[96],markerJson[96];
    NavDoorIdJson(ownerId,owner);
    NavDoorIdJson(pathId,pathJson);
    NavDoorIdJson(EntityId(marker),markerJson);
    snprintf(reply,kReply,"{\"ok\":true,\"door\":%s,\"path\":%s,\"marker\":%s,"
        "\"door_sets_scanned\":%u,\"path_owner_count\":%zu,\"all_owner_path_ids_exact\":%s,"
        "\"marker_on_path\":%s,\"same_binding\":%s,"
        "\"current\":{\"segment\":%d,\"factor_bits\":%u,\"current_factor_bits\":%u},"
        "\"proposed\":{\"segment\":%d,\"factor_bits\":%u,\"current_factor_bits\":%u}}",
        owner,pathJson,markerJson,scan.scanned,scan.owners.size(),scan.allIdsExact?"true":"false",found?"true":"false",
        found&&!memcmp(&current,&proposed,sizeof(current))?"true":"false",
        current.index,NavDoorFactorBits(current.factor),NavDoorFactorBits(current.currentFactor),
        proposed.index,NavDoorFactorBits(proposed.factor),NavDoorFactorBits(proposed.currentFactor));
}
