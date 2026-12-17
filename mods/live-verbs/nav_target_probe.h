#pragma once

// Included by live-verbs after its game-thread entity and coordinate helpers.
struct NavArea {
    alignas(4) uint8_t id[20]{};
    bool path=false;
};

struct NavRoutes {
    bool point[2]{};
    bool player[2]{};
};

struct NavProbeApi {
    void* (*admin)();
    void* (*property)(const void*,int);
    unsigned long (*zone)(void*,const Vec3*,uint8_t*,bool*,bool);
    uint8_t* (*flag)(void*);
    bool (*canGotoPoint)(const Entity*,const Vec3*);
    bool (*canGotoEntity)(const Entity*,const Entity*);
};

template<class T,size_t N>
bool NativeBytes(T fn,const uint8_t (&expected)[N]) {
    return fn&&!memcmp(reinterpret_cast<const void*>(fn),expected,N);
}

bool NavProbeInit(NavProbeApi& nav) {
    HMODULE game=GetModuleHandleA("Game.dll"),script=GetModuleHandleA("Script.dll"),
        engine=GetModuleHandleA("Engine.dll");
    if(!g_versionOk||!game||!script||!engine)return false;
    const auto image=reinterpret_cast<const uint8_t*>(script);
    const auto headers=reinterpret_cast<const IMAGE_NT_HEADERS*>(
        image+reinterpret_cast<const IMAGE_DOS_HEADER*>(image)->e_lfanew);
    if(headers->OptionalHeader.SizeOfImage!=0x4d1000)return false;
    // The wrapper uses this helper to look up and cast the navigation module by its native class name.
    nav.admin=reinterpret_cast<void*(*)()>(reinterpret_cast<uintptr_t>(script)+0x1e9370);
    const uint8_t adminCode[]={0x48,0x83,0xec,0x38,0xff,0x15,0xbe,0x0c,0x0b,0x00,0x3c,0x01,0x75,0x2f};
    const uint8_t zoneCode[]={0x48,0x83,0xec,0x48,0xf3,0x0f,0x10,0x05,0x0c,0x7a,0x66,0x00,0x48,0x81,0xc1,0xb8,0,0,0};
    const uint8_t flagCode[]={0x48,0x8d,0x41,0x51,0xc3};
    const uint8_t propertyCode[]={0x48,0x8b,0x01,0x48,0xff,0xa0,0x98,0x01,0,0};
    const uint8_t pointCode[]={0x48,0x89,0x6c,0x24,0x18,0x57,0x48,0x83,0xec,0x30};
    const uint8_t entityCode[]={0x40,0x56,0x57,0x41,0x56,0x48,0x83,0xec,0x40};
    return NativeBytes(nav.admin,adminCode)&&
        Resolve(engine,nav.property,"?GetPropertySet@eCEntity@@QEBAPEBVeCEntityPropertySet@@W4eEPropertySetType@@@Z")&&
        Resolve(game,nav.zone,"?GetZone@gCNavigationAdmin@@QEAA?AW4bEResult@@AEBVbCVector@@AEAVbCPropertyID@@AEA_N_N@Z")&&
        Resolve(game,nav.flag,"?AccessOnlyPlayerAsTarget@gCNavPath_PS@@QEAAAEA_NXZ")&&
        Resolve(script,nav.canGotoPoint,"?CanGoto@Entity@@QEBA_NAEBVbCVector@@@Z")&&
        Resolve(script,nav.canGotoEntity,"?CanGoto@Entity@@QEBA_NAEBV1@@Z")&&
        NativeBytes(nav.zone,zoneCode)&&NativeBytes(nav.flag,flagCode)&&
        NativeBytes(nav.property,propertyCode)&&NativeBytes(nav.canGotoPoint,pointCode)&&
        NativeBytes(nav.canGotoEntity,entityCode);
}

// Use the native accessor for this synchronous probe. Avoid the setter's height/date notification.
// Restore the byte before returning to the engine, even if a query propagates a native exception.
void CompareNavRoutes(const NavProbeApi& nav,const Entity& source,const Vec3& position,
                      const Entity* player,uint8_t* flag,NavRoutes& routes) {
    const uint8_t original=*flag;
    __try {
        for(uint8_t value=0;value<2;++value) {
            *flag=value;
            routes.point[value]=nav.canGotoPoint(&source,&position);
            if(player)routes.player[value]=nav.canGotoEntity(&source,player);
        }
    } __finally {
        *flag=original;
    }
}

void StartNavTest(char* reply) {
    char worldName[64]{};
    Entity player;
    a.player(&player);
    if(!g_versionOk||player.e||!WorldName(worldName,sizeof(worldName))||
        _stricmp(worldName,"G3_Startup")) {
        Error(reply,"nav-target start needs the startup menu and no loaded hero");
        return;
    }
    HMODULE script=GetModuleHandleA("Script.dll");
    void* world=nullptr;
    void* gui=nullptr;
    void (*setMode)(void*,const int*,bool);
    void (*newGame)(void*);
    const uint8_t startCode[]={0x48,0x83,0xec,0x28,0xff,0x15,0x26,0x55,0x06,0x00};
    if(!Resolve(script,world,"world")||!Resolve(script,gui,"gui2")||
        !Resolve(script,setMode,"?SetPageMode@GUI2@@QEAAXAEBW4gEPageMode@@_N@Z")||
        !Resolve(script,newGame,"?NewGame@World@@QEAAXXZ")||!NativeBytes(newGame,startCode)) {
        Error(reply,"nav-target start API unavailable");
        return;
    }
    const int mode=7;
    setMode(gui,&mode,true);
    newGame(world); // World::NewGame posts the request through gCHUDFileManager.
    snprintf(reply,kReply,"{\"ok\":true,\"new_game_posted\":true}");
}

void ProbeNavTarget(char args[][kArg],int count,char* reply) {
    if(count==1&&!strcmp(args[0],"start")){StartNavTest(reply);return;}
    if(count!=2&&count!=5) {
        Error(reply,"usage: nav-target <npc-guid> <path-guid> [x y z]");
        return;
    }
    NavProbeApi nav{};
    if(!g_idSlot||!NavProbeInit(nav)){Error(reply,"nav-target API/build unavailable");return;}
    char world[64]{};
    Entity player;
    a.player(&player);
    if(!player.e||a.dialog()||!WorldName(world,sizeof(world))||_stricmp(world,"World")) {
        Error(reply,"nav-target requires a loaded World with no dialog camera");
        return;
    }
    Entity source{FindEntity(args[0],reply)};
    if(!source.e)return;
    Entity path{FindEntity(args[1],reply)};
    if(!path.e)return;
    if(source.e==player.e||!a.npc(&source)||!nav.property(source.e,5)) {
        Error(reply,"nav-target source needs a non-player character with Navigation");
        return;
    }
    void* pathSet=nav.property(path.e,10);
    if(!pathSet){Error(reply,"nav-target destination needs NavPath");return;}
    void* admin=nav.admin();
    if(!admin){Error(reply,"navigation admin is unavailable");return;}

    Vec3 position{},origin{};
    a.position(&source,&origin);
    if(count==2)a.position(&player,&position);
    else if(args[2][0]=='~'||args[3][0]=='~'||args[4][0]=='~'||
        !Coordinate(args[2],0,position.x)||!Coordinate(args[3],0,position.y)||
        !Coordinate(args[4],0,position.z)) {
        Error(reply,"nav-target needs three finite absolute coordinates");
        return;
    }
    NavArea from{},to{};
    const auto targetResult=nav.zone(admin,&position,to.id,&to.path,true);
    const auto sourceResult=nav.zone(admin,&origin,from.id,&from.path,false);
    const auto id=EntityId(path.e);
    if(!id){Error(reply,"nav-target path has no identity");return;}
    char sourceArea[40]{},targetArea[40]{};
    if(sourceResult==1)FormatGuid(from.id,sourceArea,sizeof(sourceArea));
    if(targetResult==1)FormatGuid(to.id,targetArea,sizeof(targetArea));
    if(sourceResult!=1||targetResult!=1||!to.path||memcmp(to.id,id,sizeof(to.id))||
        !memcmp(from.id,id,sizeof(from.id))) {
        snprintf(reply,kReply,"{\"ok\":false,\"err\":\"need distinct source area and requested destination path\","
            "\"source_area\":\"%s\",\"target_area\":\"%s\",\"target_is_path\":%s}",
            sourceArea,targetArea,to.path?"true":"false");
        return;
    }
    uint8_t* flag=nav.flag(pathSet);
    if(flag!=static_cast<uint8_t*>(pathSet)+0x51||*flag>1) {
        Error(reply,"unexpected NavPath flag address or encoding");
        return;
    }
    const unsigned before=*flag;
    NavRoutes routes{};
    CompareNavRoutes(nav,source,position,count==2?&player:nullptr,flag,routes);
    const auto boolean=[](bool value){return value?"true":"false";};
    snprintf(reply,kReply,"{\"ok\":true,\"source_area\":\"%s\",\"target_area\":\"%s\","
        "\"position\":[%.3f,%.3f,%.3f],\"flag_before\":%u,\"flag_after\":%u,"
        "\"point_off\":%s,\"point_on\":%s,\"player_off\":%s,\"player_on\":%s}",
        sourceArea,targetArea,position.x,position.y,position.z,before,static_cast<unsigned>(*flag),
        boolean(routes.point[0]),boolean(routes.point[1]),
        count==2?boolean(routes.player[0]):"null",count==2?boolean(routes.player[1]):"null");
}
