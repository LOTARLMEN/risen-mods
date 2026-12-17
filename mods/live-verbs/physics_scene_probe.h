#pragma once

void ProbePhysicsScene(int count,char* reply) {
    char world[64]{};
    if(count||!WorldName(world,sizeof(world))||
        (strcmp(world,"G3_Startup")&&strcmp(world,"Testlevel_Physics")&&strcmp(world,"Testlevel_Plane"))) {
        Error(reply,"usage: physics-scene in the startup menu, Testlevel_Physics or Testlevel_Plane");return;
    }

    const auto engine=GetModuleHandleA("Engine.dll");
    const auto game=reinterpret_cast<const uint8_t*>(GetModuleHandleA("Game.dll"));
    const auto image=reinterpret_cast<const uint8_t*>(engine);
    void* (*instance)();
    const bool* (*enabled)(const void*);
    const void* (*sdk)(const void*);
    const void* (*scene)(const void*);
    const void* (*property)(const void*,int);
    CRITICAL_SECTION* (*sceneLock)(void*);
    constexpr uint8_t instanceCode[]={0xe9,0xeb,0x0d,0,0};
    constexpr uint8_t enabledCode[]={0x48,0x8d,0x41,0x18,0xc3};
    constexpr uint8_t sdkCode[]={0x48,0x8b,0x41,0x40,0xc3};
    constexpr uint8_t sceneCode[]={0x48,0x8b,0x41,0x48,0xc3};
    constexpr uint8_t ownerCode[]={0x48,0x8b,0x41,0x48,0xc3};
    constexpr uint8_t stepCode[]={0xc7,0x81,0x24,0x01,0,0,0x89,0x88,0x88,0x3c};
    if(!g_versionOk||!Resolve(engine,instance,"?GetInstance@eCPhysicsScene@@SAAEAV1@XZ")||
        !Resolve(engine,enabled,"?GetIsPhysicsEnabled@eCPhysicsScene@@QEBAAEB_NXZ")||
        !Resolve(engine,sdk,"?GetSDK@eCPhysicsScene@@QEAAAEAVNxPhysicsSDK@@XZ")||
        !Resolve(engine,scene,"?GetScene@eCPhysicsScene@@QEAAAEAVNxScene@@XZ")||
        !Resolve(engine,sceneLock,"?GetCriticalSection@eCPhysicsScene@@QEAAAEAVbCCriticalSection@@XZ")||
        !Resolve(engine,property,"?GetPropertySet@eCEntity@@QEBAPEBVeCEntityPropertySet@@W4eEPropertySetType@@@Z")||
        !NativeBytes(instance,instanceCode)||!NativeBytes(enabled,enabledCode)||!NativeBytes(sdk,sdkCode)||
        !NativeBytes(scene,sceneCode)||!NativeBytes(a.worldEntity,ownerCode)||!NativeBytes(image+0x5e461b,stepCode)||
        reinterpret_cast<const uint8_t*>(sceneLock)!=image+0x5e9da0) {
        Error(reply,"unsupported physics scene API");return;
    }
    auto active=static_cast<uint8_t*>(instance());
    if(!active||*reinterpret_cast<const void* const*>(active)!=image+0x9bc378||!sdk(active)||!scene(active)) {
        Error(reply,"active physics scene unavailable");return;
    }
    auto lock=sceneLock(active);
    if(reinterpret_cast<const uint8_t*>(lock)!=image+0xc67ed8) {
        Error(reply,"unexpected physics scene lock");return;
    }
    ColliderAdaptLock guard(lock);
    const auto nx=sdk(active),state=scene(active);
    const auto sdkTable=*static_cast<const void* const* const*>(nx);
    const auto stateTable=*static_cast<const void* const* const*>(state);
    if(static_cast<const void*>(sdkTable)!=image+0x835138||static_cast<const void*>(stateTable)!=image+0x836918||
        sdkTable[0x18/8]!=image+0x2dc120||stateTable[0x30/8]!=image+0x3006c0||
        stateTable[0x180/8]!=image+0x3006e0||stateTable[0x1a0/8]!=image+0x2fffb0||
        stateTable[0x298/8]!=image+0x301470) {
        Error(reply,"unexpected PhysX getter table");return;
    }

    auto owner=a.worldEntity(a.currentWorld());
    auto set=owner?property(owner,63):nullptr;
    const auto table=set?*static_cast<const void* const*>(set):nullptr;
    const char* profile=!table?"absent":table==image+0x9c51b8?"engine":table==game+0xf5dae8?"game":nullptr;
    if(!profile) {Error(reply,"unexpected World_MCP physics property type");return;}

    const auto parameter=reinterpret_cast<float (*)(const void*,unsigned)>(sdkTable[0x18/8]);
    const auto gravity=reinterpret_cast<void (*)(const void*,void*)>(stateTable[0x30/8]);
    const auto shape=reinterpret_cast<bool (*)(const void*,uint16_t,uint16_t)>(stateTable[0x180/8]);
    const auto actor=reinterpret_cast<uint32_t (*)(const void*,uint16_t,uint16_t)>(stateTable[0x1a0/8]);
    const auto timing=reinterpret_cast<void (*)(const void*,float*,uint32_t*,uint32_t*,void*)>(stateTable[0x298/8]);
    float step{};
    uint32_t iterations{},method{},gravityBits[3]{},engineStep{};
    gravity(state,gravityBits);
    timing(state,&step,&iterations,&method,nullptr);
    memcpy(&engineStep,active+0x124,sizeof(engineStep));
    uint32_t stepBits{};
    memcpy(&stepBits,&step,sizeof(stepBits));
    int n=snprintf(reply,kReply,"{\"ok\":true,\"world\":\"%s\",\"property\":\"%s\",\"enabled\":%s,"
        "\"gravity_bits\":[\"%08x\",\"%08x\",\"%08x\"],\"timing\":[\"%08x\",%u,%u,\"%08x\"],\"parameters\":{",
        world,profile,*enabled(active)?"true":"false",gravityBits[0],gravityBits[1],gravityBits[2],
        stepBits,iterations,method,engineStep);
    for(unsigned id:{1u,2u,3u,4u,5u,6u,7u,8u,9u,73u}) {
        const float value=parameter(nx,id);
        uint32_t bits{};
        memcpy(&bits,&value,sizeof(bits));
        n+=snprintf(reply+n,kReply-n,"%s\"%u\":\"%08x\"",id==1?"":",",id,bits);
    }
    n+=snprintf(reply+n,kReply-n,"},\"shape\":[");
    for(uint16_t i=0;i<21;++i) {
        n+=snprintf(reply+n,kReply-n,"%s\"",i?",":"");
        for(uint16_t j=0;j<21;++j)reply[n++]=shape(state,i,j)?'1':'0';
        reply[n++]='"';
    }
    n+=snprintf(reply+n,kReply-n,"],\"actor\":[");
    for(uint16_t i=0;i<20;++i) {
        n+=snprintf(reply+n,kReply-n,"%s[",i?",":"");
        for(uint16_t j=0;j<20;++j)n+=snprintf(reply+n,kReply-n,"%s%u",j?",":"",actor(state,i,j));
        reply[n++]=']';
    }
    snprintf(reply+n,kReply-n,"]}");
}
