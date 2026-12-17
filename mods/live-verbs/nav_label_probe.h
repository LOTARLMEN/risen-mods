#pragma once

struct LabelNameApi {
    void* (*scene)()=nullptr;
    void* (*stringCtor)(void*,const char*)=nullptr;
    void* (*byName)(void*,const void*)=nullptr;
};

bool InitLabelNames(LabelNameApi& api) {
    auto script=GetModuleHandleA("Script.dll"),engine=GetModuleHandleA("Engine.dll"),
        base=GetModuleHandleA("SharedBase.dll");
    if(!script||!engine||!base)return false;
    // Both Teleport(name) and the ordered script query use this SceneAdmin accessor.
    api.scene=reinterpret_cast<void*(*)()>(reinterpret_cast<uintptr_t>(script)+0x1e91f0);
    const uint8_t sceneCode[]={0x48,0x83,0xec,0x38,0xff,0x15,0x3e,0x0e,0x0b,0x00,0x3c,0x01,0x75,0x2f};
    const uint8_t stringCode[]={0x48,0x89,0x74,0x24,0x10,0x57,0x48,0x83,0xec,0x20};
    const uint8_t nameCode[]={0x48,0x83,0xec,0x28,0x48,0x83,0xc1,0x38,0xe8,0xe3,0x00,0xb8,0xff};
    return NativeBytes(api.scene,sceneCode)&&
        Resolve(base,api.stringCtor,"??0bCString@@QEAA@PEBD@Z")&&NativeBytes(api.stringCtor,stringCode)&&
        Resolve(engine,api.byName,"?GetEntityByName@eCSceneAdmin@@QEAAPEAVeCEntity@@AEBVbCString@@@Z")&&
        NativeBytes(api.byName,nameCode);
}

// Read the fixture through the same name lookup used by Entity::Teleport.
void ProbeNavLabel(char args[][kArg],int count,char* reply,bool byGuid=false,bool story=false) {
    char world[64]{};
    Entity player;
    a.player(&player);
    if(!player.e||a.dialog()||!WorldName(world,sizeof(world))) {
        Error(reply,"nav-label requires a loaded world with no dialog camera");return;
    }
    struct Owner { const char* name; const char* guid; const char* world="World"; };
    constexpr Owner owners[]={
        {"SP_Monastery","{6AFE2DE7-A247-4DEE-9860-C090F69A3690}"},
        {"SP_Harbour","{868D0580-636F-4508-89A4-DA6BD3080BB6}"},
        {"SP_Sound","{43D05C6A-8286-4685-BCB7-A0ACA206AA6C}"},
        {"SP_Don","{B4F5E3BD-C221-453C-A10E-40D66220B369}"},
        {"SP_BD_VulcanRight","{C2800C6A-14B6-4CBC-80E2-49257E9A6C91}"},
        {"SP_TitanDoor","{B460F088-4C55-4333-8786-546FFAEB0725}"},
        {"SP_BD_VulcanLeft","{07FCECF1-7A87-474A-8EBF-1DB58557B1D7}"},
        {"SP_BD_DonCamp","{BD141F31-235C-4B9E-9BF5-A1E102156EEF}"},
        {"SP_BD_Waterfall","{C8D47362-2256-413D-96BD-FFEC614D7F7D}"},
        {"SP_BD_Farm","{2E625ECB-210F-47DC-8181-2D265FB68746}"},
        {"SP_BD_Druidjail","{C0C696F7-B3A5-4C32-9320-E77458A34F66}"},
        {"SP_BD_Oldmine","{0441306B-F0C9-4678-A79D-9BD4E580B77E}"},
        {"SP_BD_Gyrger","{BCB79083-3970-4CE8-B0FE-C2EE6E243C05}"},
        {"SP_Start","{2106D0FD-40F1-43E7-B80F-45238DAFFAA2}"},
        {"SP_EnterBeach","{7F039293-21E8-4F28-9E4D-D26C054A8F92}"},
        {"SP_EnterBeach","{1324CB68-501B-4924-B06A-6853226C39AF}"},
        {"SP_EnterBeach","{6F6A76F6-2210-4559-998B-99883255D6DC}"},
        {"SP_EnterHarbour","{A411CD82-B29A-4F63-90E9-CF058F35B4F6}"},
        {"SP_EnterBeach","{45B6A6E0-7AA5-48C1-BC0F-B6EC3B532249}"},
        {"SP_Start","{DC1ECECE-D75D-44D3-B607-D42CDD8EC74C}","Testlevel"},
        {"SP_Quake1","{60444C07-E4B5-4771-B731-BD23B6657F15}","Testlevel"},
        {"SP_Quake2","{3C5BE8B9-3D3D-4551-AF05-459CD1E8DA51}","Testlevel"},
        {"SP_Wallfire","{06D41CA5-AE77-4B36-B5F6-21B5F669B014}","Testlevel"},
    };
    if(byGuid&&(count!=1||(_stricmp(world,"World")&&_stricmp(world,"Testlevel")))) {
        Error(reply,"usage: nav-label-guid GUID in World or Testlevel");return;
    }
    const Owner* fixture=!count&&!_stricmp(world,"World")?&owners[0]:nullptr;
    if(!byGuid&&(count==1||count==2)) {
        for(const auto& candidate:owners) {
            if(strcmp(args[0],candidate.name)||_stricmp(world,candidate.world))continue;
            if(count==2&&_stricmp(args[1],candidate.guid))continue;
            if(fixture){Error(reply,"nav-label needs the GUID for this name");return;}
            fixture=&candidate;
        }
    }
    if(!byGuid&&!fixture){Error(reply,"usage: nav-label [reviewed start-point name [GUID]]");return;}
    const char* guid=byGuid?args[0]:fixture->guid;
    NavProbeApi nav{};
    NavPathEditApi geometry{};
    if(!g_idSlot||!NavProbeInit(nav)||!NavPathEditInit(geometry)) {
        Error(reply,"nav-label API/build unavailable");return;
    }
    const auto game=GetModuleHandleA("Game.dll");
    LabelNameApi names{};
    const uint8_t* (*stored)(const void*)=nullptr;
    int (*test)(void*,const void*,uint8_t*,bool*)=nullptr;
    bool (*compiled)(void*)=nullptr;
    const uint8_t* setter=nullptr;
    const uint8_t storedCode[]={0x48,0x8d,0x41,0x20,0xc3};
    const uint8_t copyFrom[]={0x8b,0x43,0x08},copyTo[]={0x89,0x47,0x28};
    const uint8_t testCode[]={0x48,0x89,0x5c,0x24,0x10,0x48,0x89,0x6c,0x24,0x20,0x56,0x57,0x41,0x56,0x48,0x81,0xec,0x80,0,0,0};
    const uint8_t compiledCode[]={0x0f,0xb6,0x81,0xdc,0x01,0,0,0xc3};
    if((!byGuid&&!InitLabelNames(names))||
        !Resolve(game,stored,"?GetNavTestResult@gCAIHelper_FreePoint_PS@@QEBAAEBV?$bTPropertyContainer@W4gENavTestResult@@@@XZ")||!NativeBytes(stored,storedCode)||
        !Resolve(game,setter,"?SetNavTestResult@gCAIHelper_FreePoint_PS@@QEAAXAEBV?$bTPropertyContainer@W4gENavTestResult@@@@@Z")||
        !NativeBytes(setter+0x23,copyFrom)||!NativeBytes(setter+0x2d,copyTo)||
        !Resolve(game,test,"?TestFreePoint@gCNavigationMapTester@@QEAA?AW4gENavTestResult@@AEBVgCAIHelper_FreePoint_PS@@PEAVbCPropertyID@@PEA_N@Z")||!NativeBytes(test,testCode)||
        !Resolve(game,compiled,"?IsRunningWithCompiledData@gCNavigationMap@@QEAA_NXZ")||!NativeBytes(compiled,compiledCode)) {
        Error(reply,"nav-label getters differ from Rev.2045");return;
    }
    const bool needNameLookup=!byGuid&&count<2;
    void* admin=nav.admin();
    void* tester=admin?geometry.tester(admin):nullptr;
    if(!tester){Error(reply,"nav-label tester is unavailable");return;}
    void* guidOwner=FindEntity(guid,reply,true);
    if(!guidOwner)return;
    void* owner=guidOwner;
    if(needNameLookup) {
        void* sceneAdmin=names.scene();
        if(!sceneAdmin){Error(reply,"nav-label scene is unavailable");return;}
        void* text=nullptr;
        names.stringCtor(&text,fixture->name);
        owner=names.byName(sceneAdmin,&text);
        a.stringFree(&text);
        if(owner!=guidOwner){Error(reply,"nav-label name does not resolve to the reviewed owner");return;}
    }
    const auto id=EntityId(owner);
    const uint8_t metadata[4]{};
    void* point=nav.property(owner,27);
    const void* node=point?geometry.geometry(point):nullptr;
    if(!id||memcmp(id+16,metadata,sizeof(metadata))||!node) {
        Error(reply,"nav-label owner or FreePoint differs from the fixture");return;
    }
    uint32_t pose[16]{};
    memcpy(pose,geometry.matrix(node),sizeof(pose));
    uint32_t cached=0,after=0;
    memcpy(&cached,stored(point)+8,sizeof(cached));
    NavArea area{};
    const int result=test(tester,point,area.id,&area.path);
    memcpy(&after,stored(point)+8,sizeof(after));
    if(cached!=after){Error(reply,"native FreePoint test changed its stored result");return;}
    char idJson[96],areaJson[96];
    Entity entity{owner};
    char name[128]{},escaped[256]{};
    EntityName(entity,name,sizeof(name));
    JsonEscape(escaped,sizeof(escaped),name);
    char mapInfo[640]{};
    if(story&&!StoryMapInfo(nav.property(owner,103),mapInfo,sizeof(mapInfo))) {
        Error(reply,"nav-story-point requires a reviewed MapInfo set");return;
    }
    NavDoorIdJson(id,idJson);
    NavDoorIdJson(area.id,areaJson);
    snprintf(reply,kReply,"{\"ok\":true,\"name\":\"%s\",\"owner\":%s,\"label\":%s,\"compiled\":%s,"
        "\"pose\":[%u,%u,%u,%u,%u,%u,%u,%u,%u,%u,%u,%u,%u,%u,%u,%u],"
        "\"stored\":%u,\"test\":%d,\"area\":%s,\"area_is_path\":%s%s}",escaped,idJson,
        nav.property(owner,26)?"true":"false",compiled(static_cast<uint8_t*>(admin)+0xb8)?"true":"false",
        pose[0],pose[1],pose[2],pose[3],pose[4],pose[5],pose[6],pose[7],pose[8],pose[9],pose[10],pose[11],
        pose[12],pose[13],pose[14],pose[15],cached,result,areaJson,area.path?"true":"false",mapInfo);
}

// Use the NPC accessor and the same const proxy resolver as PSNpc::GetGuardPoint.
void ProbeNavGuardPoint(char args[][kArg],int count,char* reply) {
    char world[64]{};
    Entity player;
    a.player(&player);
    if(count!=1||!player.e||a.dialog()||!WorldName(world,sizeof(world))||_stricmp(world,"World")) {
        Error(reply,"usage: nav-guard-point NPC_GUID in a loaded World");return;
    }
    NavProbeApi nav{};
    NavDoorApi proxyApi{};
    const void* (*guardPoint)(const void*)=nullptr;
    const void* (*resolveGuard)(const void*)=nullptr;
    const uint8_t getterCode[]={0x48,0x8d,0x81,0x18,0x01,0,0,0xc3};
    const uint8_t resolveCode[]={0x48,0x83,0xec,0x28,0x48,0x8b,0x01,0x48,0x8b,0x50,0x08,
        0x48,0x8d,0x05,0x3e,0xfa,0xff,0xff,0x48,0x3b,0xd0,0x75,0x1b};
    if(!g_idSlot||!NavProbeInit(nav)||!NavDoorInit(proxyApi)||
       !Resolve(GetModuleHandleA("Game.dll"),guardPoint,"?GetGuardPoint@gCNPC_PS@@QEBAAEBVeCEntityProxy@@XZ")||
       !Resolve(GetModuleHandleA("Engine.dll"),resolveGuard,"?GetEntity@eCEntityProxy@@QEBAPEBVeCEntity@@XZ")||
       !NativeBytes(guardPoint,getterCode)||!NativeBytes(resolveGuard,resolveCode)) {
        Error(reply,"nav-guard-point getters differ from Rev.2045");return;
    }
    void* npc=FindEntity(args[0],reply,true);
    if(!npc)return;
    const void* set=nav.property(npc,30);
    if(!set){Error(reply,"nav-guard-point owner has no NPC set");return;}
    const void* proxy=guardPoint(set);
    const void* target=resolveGuard(proxy);
    char npcId[96],proxyId[96],targetId[96];
    NavDoorIdJson(EntityId(npc),npcId);
    NavDoorIdJson(proxyApi.proxyId(proxy),proxyId);
    NavDoorIdJson(target?EntityId(const_cast<void*>(target)):nullptr,targetId);
    snprintf(reply,kReply,"{\"ok\":true,\"npc\":%s,\"proxy\":%s,\"target\":%s}",
        npcId,proxyId,targetId);
}

// Script::GetEntitiesByName returns a bTValArray by value and destroys its string argument.
struct LabelNameArray {
    void* vtable;
    void** items;
    uint32_t count,capacity;
};
static_assert(sizeof(LabelNameArray)==24);

void ProbeNavLabelNames(char args[][kArg],int count,char* reply) {
    const char* name=nullptr;
    for(const char* candidate:{"SP_Start","SP_EnterBeach","SP_EnterHarbour","Hlp_Story_RupertParty_04a"}) {
        if(count==1&&!strcmp(args[0],candidate)){name=candidate;break;}
    }
    if(!name){Error(reply,"nav-label-names requires a reviewed start-point or Hlp_Story name");return;}
    char world[64]{};
    Entity player;
    a.player(&player);
    if(!player.e||a.dialog()||!WorldName(world,sizeof(world))||
        (_stricmp(world,"World")&&_stricmp(world,"Testlevel"))) {
        Error(reply,"nav-label-names requires loaded World or Testlevel");return;
    }
    auto script=GetModuleHandleA("Script.dll"),base=GetModuleHandleA("SharedBase.dll");
    LabelNameApi names{};
    LabelNameArray* (*get)(LabelNameArray*,void*)=nullptr;
    void* (*memory)()=nullptr;
    void (*free)(void*,void*)=nullptr;
    const uint8_t getCode[]={0x48,0x89,0x5c,0x24,0x08,0x48,0x89,0x6c,0x24,0x10,0x48,0x89,0x74,0x24,0x18,0x57,0x48,0x83,0xec,0x40};
    const uint8_t countCode[]={0x44,0x8b,0x72,0x10};
    const uint8_t copyCode[]={0x48,0x8b,0x56,0x08,0x48,0x63,0xc3};
    const uint8_t memoryCode[]={0x40,0x53,0x48,0x83,0xec,0x20};
    const uint8_t freeCode[]={0xe9,0x7b,0xea,0xff,0xff};
    if(!g_versionOk||!g_idSlot||!InitLabelNames(names)||
        !Resolve(script,get,"?GetEntitiesByName@Entity@@SA?AV?$bTValArray@PEAVeCEntity@@@@VbCString@@@Z")||
        !NativeBytes(get,getCode)||
        !NativeBytes(reinterpret_cast<const uint8_t*>(script)+0x1e96be,countCode)||
        !NativeBytes(reinterpret_cast<const uint8_t*>(script)+0x1e9750,copyCode)||
        !Resolve(base,memory,"?GetInstance@bCMemoryAdmin@@SAAEAV1@XZ")||!NativeBytes(memory,memoryCode)||
        !Resolve(base,free,"?Free@bCMemoryAdmin@@QEAAXPEAX@Z")||!NativeBytes(free,freeCode)) {
        Error(reply,"nav-label-names array ABI differs from Rev.2045");return;
    }
    void* scene=names.scene();
    void* allocator=memory();
    if(!scene||!allocator){Error(reply,"nav-label-names scene or allocator is unavailable");return;}
    void* text=nullptr;
    names.stringCtor(&text,name);
    void* first=names.byName(scene,&text);
    char firstId[96];
    NavDoorIdJson(first?EntityId(first):nullptr,firstId);
    LabelNameArray list{};
    auto result=get(&list,&text);
    bool valid=result==&list&&list.count<=16&&list.count<=list.capacity&&(!list.count||list.items);
    char ids[16][96]{};
    if(valid) {
        for(uint32_t i=0;i<list.count;++i) {
            const auto id=list.items[i]?EntityId(list.items[i]):nullptr;
            if(!id){valid=false;break;}
            NavDoorIdJson(id,ids[i]);
        }
    }
    if(list.items)free(allocator,list.items);
    if(!valid){Error(reply,"nav-label-names result differs from the reviewed array");return;}
    int used=snprintf(reply,kReply,"{\"ok\":true,\"world\":\"%s\",\"name\":\"%s\",\"first\":%s,\"owners\":[",
        world,name,firstId);
    for(uint32_t i=0;i<list.count;++i)
        used+=snprintf(reply+used,kReply-used,"%s%s",i?",":"",ids[i]);
    snprintf(reply+used,kReply-used,"]}");
}
