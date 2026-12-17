#pragma once

struct ColliderAdaptCommands {
    uint64_t reserved;
    const uint32_t* entries;
    int count;
    int capacity;
};

struct ColliderQueueApi {
    void* (*scene)(void*);
    CRITICAL_SECTION* (*sceneLock)(void*);
    bool (*locked)(void*);
    void (*fetch)(void*);
    void (*execute)(void*);
};

using WithPhysicsSceneContention = bool (*)(void*,bool (*)(void*),void*,DWORD*);

bool FillColliderReplay(void* buffer,const void* shape,const float* local,
                        const float* tree,const float* world,const uint32_t* modes,int count) {
    const HMODULE shared=GetModuleHandleA("SharedBase.dll");
    const auto image=reinterpret_cast<const uint8_t*>(GetModuleHandleA("Engine.dll"));
    void (*invert)(const float*,float*);
    void (*transform)(float*,const float*);
    void (*scale)(float*,float);
    bool (*valid)(const float*);
    constexpr uint8_t appendBox[]={0xe8,0xc8,0xf7,0xbd,0xff};
    constexpr uint8_t appendOpcode[]={0xe8,0xc7,0xf6,0xbd,0xff};
    if(!Resolve(shared,invert,"?GetInverted@bCMatrix@@QEBAXAEAV1@@Z")||
        !Resolve(shared,transform,"?Transform@bCBox@@QEAAXAEBVbCMatrix@@@Z")||
        !Resolve(shared,scale,"?Scale@bCBox@@QEAAXM@Z")||
        !Resolve(shared,valid,"?IsValid@bCBox@@QEBA_NXZ")||
        memcmp(image+0x5f18e3,appendBox,sizeof(appendBox))||
        memcmp(image+0x5f18f4,appendOpcode,sizeof(appendOpcode)))return false;

    ColliderAdaptRequest pending[2]{};
    for(int i=0;i<count;++i) {
        auto& request=pending[i];
        request.shape=shape;
        const bool useTree=modes[i]==2;
        memcpy(request.box,useTree?tree:local,sizeof(request.box));
        if(useTree) {
            float inverse[16]{};
            invert(world,inverse);
            transform(request.box,inverse);
        }
        scale(request.box,useTree?0.5f:1.5f);
        for(float value:request.box)if(!std::isfinite(value))return false;
        if(!valid(request.box))return false;
    }
    const auto addBox=reinterpret_cast<void (*)(void*,const ColliderAdaptRequest*)>(image+0x1d10b0);
    const auto addOpcode=reinterpret_cast<void (*)(void*,uint32_t)>(image+0x1d0fc0);
    auto storage=static_cast<uint8_t*>(buffer);
    for(int i=0;i<count;++i) {
        addBox(storage+0x120,&pending[i]);
        addOpcode(storage+0x2a0,0x22);
    }
    return true;
}

bool ColliderQueueInit(ColliderQueueApi& api) {
    const HMODULE engine=GetModuleHandleA("Engine.dll");
    const auto image=reinterpret_cast<const uint8_t*>(engine);
    constexpr uint8_t scene[]={0x48,0x8b,0x41,0x48,0xc3};
    constexpr uint8_t start[]={0xff,0x90,0x68,0x04,0,0};
    constexpr uint8_t flush[]={0xff,0x90,0x88,0x02,0,0};
    constexpr uint8_t pending[]={0x44,0x88,0xaf,0xcb,0,0,0,0xe8,0x2b,0x8f,0xff,0xff};
    constexpr uint8_t lockTest[]={0xff,0x90,0x60,0x04,0,0,0x84,0xc0};
    constexpr uint8_t completed[]={0xc6,0x83,0xcb,0,0,0,1};
    constexpr uint8_t step[]={0xf3,0x0f,0x10,0x8f,0x24,0x01,0,0};
    constexpr uint8_t opcode[]={0xba,0x22,0,0,0};
    constexpr uint8_t drain[]={0xe8,0xd2,0x6b,0xff,0xff};
    if(!Resolve(engine,api.scene,"?GetScene@eCPhysicsScene@@QEAAAEAVNxScene@@XZ")||
        !Resolve(engine,api.sceneLock,"?GetCriticalSection@eCPhysicsScene@@QEAAAEAVbCCriticalSection@@XZ")||
        !Resolve(engine,api.locked,"?IsLocked@eCPhysicsScene@@IEAA_NXZ")||
        !Resolve(engine,api.fetch,"?FetchResults@eCPhysicsScene@@AEAAXXZ")||
        !Resolve(engine,api.execute,"?Execute@eCPhysicObjectStateBuffer@@QEAAXXZ"))return false;
    return NativeBytes(api.scene,scene)&&
        reinterpret_cast<const uint8_t*>(api.sceneLock)==image+0x5e9da0&&
        reinterpret_cast<const uint8_t*>(api.locked)==image+0x5e7db0&&
        reinterpret_cast<const uint8_t*>(api.fetch)==image+0x5e36c0&&
        reinterpret_cast<const uint8_t*>(api.execute)==image+0x5f3fa0&&
        !memcmp(image+0x5ea773,start,sizeof(start))&&!memcmp(image+0x5ea780,flush,sizeof(flush))&&
        !memcmp(image+0x5e7dc9,lockTest,sizeof(lockTest))&&
        !memcmp(image+0x5f18ba,lockTest,sizeof(lockTest))&&
        !memcmp(image+0x5ea789,pending,sizeof(pending))&&!memcmp(image+0x5e3769,completed,sizeof(completed))&&
        !memcmp(image+0x5ea727,step,sizeof(step))&&!memcmp(image+0x5f18ef,opcode,sizeof(opcode))&&
        !memcmp(image+0x5f4eb9,drain,sizeof(drain));
}

struct ColliderAdaptLock {
    CRITICAL_SECTION* value;
    explicit ColliderAdaptLock(CRITICAL_SECTION* value):value(value){EnterCriticalSection(value);}
    ~ColliderAdaptLock(){LeaveCriticalSection(value);}
    ColliderAdaptLock(const ColliderAdaptLock&)=delete;
    ColliderAdaptLock& operator=(const ColliderAdaptLock&)=delete;
};

bool ColliderAdaptQueueEmpty(const uint8_t* buffer) {
    return reinterpret_cast<const ColliderAdaptQueue*>(buffer+0x120)->count==0&&
        reinterpret_cast<const ColliderAdaptCommands*>(buffer+0x2a0)->count==0;
}

void ProbeColliderAttachment(const ColliderAdaptApi& adapt,const MeshBoundsApi& bounds,
                             void* entity,void* ps,void* shape,char* reply) {
    const HMODULE engine=GetModuleHandleA("Engine.dll");
    const HMODULE shared=GetModuleHandleA("SharedBase.dll");
    const auto image=reinterpret_cast<const uint8_t*>(engine);
    uint8_t* fallback{};
    void (*setBox)(void*,void*,const float*);
    bool (*validBox)(const float*);
    void (*invalidateBox)(float*);
    ColliderQueueApi queue{};
    constexpr uint8_t disabledField[]={0x48,0x8d,0x41,0x53,0xc3};
    constexpr uint8_t physicsField[]={0x48,0x8b,0x41,0x58,0xc3};
    constexpr uint8_t mask[]={0xb8,0x10,0,0,0};
    constexpr uint8_t fallbackBranch[]={0x85,0x43,0x28,0x74,0x25,0x48,0x8b,0x4b,0x58,0x48,0x85,0xc9,0x74,0x1c};
    constexpr uint8_t actorGate[]={0x48,0x83,0xb9,0x88,0x02,0,0,0};
    constexpr uint8_t skipShape[]={0x80,0x7b,0x53,0x01,0x0f,0x84,0xa5,0,0,0,0x48,0x83,0xbb,0x88,0,0,0,0};
    if(!ColliderQueueInit(queue)||!Resolve(engine,fallback,"?ms_BufferDefault@eCPhysicObjectStateBuffer@@2V1@A")||
        !Resolve(engine,setBox,"?SetShapeByLocalAABB@eCPhysicObjectStateBuffer@@QEAAXPEAVeCCollisionShape@@AEBVbCBox@@@Z")||
        !Resolve(shared,validBox,"?IsValid@bCBox@@QEBA_NXZ")||!Resolve(shared,invalidateBox,"?Invalidate@bCBox@@QEAAXXZ")||
        fallback!=image+0xc690b0||reinterpret_cast<const uint8_t*>(setBox)!=image+0x5f1860||
        !NativeBytes(d.disabled,disabledField)||!NativeBytes(d.physicsObject,physicsField)||
        memcmp(image+0x5f17fe,mask,sizeof(mask))||memcmp(image+0x5f1811,fallbackBranch,sizeof(fallbackBranch))||
        memcmp(image+0x5f1878,actorGate,sizeof(actorGate))||memcmp(image+0x6512e3,skipShape,sizeof(skipShape))) {
        Error(reply,"attachment probe API/build unavailable");return;
    }
    void* scene=d.scene();
    auto sceneLock=queue.sceneLock(scene);
    if(reinterpret_cast<const uint8_t*>(sceneLock)!=image+0xc67ed8) {
        Error(reply,"unexpected physics scene lock");return;
    }
    ColliderAdaptLock lockScene(sceneLock);
    ColliderAdaptLock lockBuffer(adapt.lock);
    const auto attached=static_cast<const uint8_t*>(adapt.buffer(entity));
    const void* live=adapt.liveShape(shape);
    const auto local=bounds.localBox(entity);
    auto& flags=*reinterpret_cast<uint32_t*>(static_cast<uint8_t*>(entity)+0x28);
    auto& object=*reinterpret_cast<const void**>(static_cast<uint8_t*>(entity)+0x58);
    auto& link=*reinterpret_cast<const void**>(static_cast<uint8_t*>(shape)+0x88);
    auto& disabled=*const_cast<bool*>(d.disabled(shape));
    auto& mode=const_cast<EnumValue*>(adapt.mode(shape))->value;
    auto& scale=*const_cast<float*>(adapt.scale(shape));
    float before[6]{},outer[6]{},invalid[6]{};
    invalidateBox(invalid);
    if(static_cast<const uint8_t*>(scene)[0xcb]!=1||queue.locked(scene)||!object||!(flags&0x10)||mode||disabled||
        !validBox(local)||validBox(invalid)||MeshFixtureLink(attached,0x280)!=entity||!MeshFixtureLink(attached,0x288)||
        MeshFixtureLink(fallback,0x288)||!ColliderAdaptQueueEmpty(attached)||!ColliderAdaptQueueEmpty(fallback)||
        !ColliderAdaptReadGeometry(live,3,before)) {
        Error(reply,"attachment probe requires an idle attached crate and empty queues");return;
    }
    memcpy(outer,adapt.outer(shape),sizeof(outer));
    const auto held=[&]() {
        float after[6]{};
        return adapt.liveShape(shape)==live&&ColliderAdaptReadGeometry(live,3,after)&&
            memcmp(before,after,sizeof(before))==0&&memcmp(outer,adapt.outer(shape),sizeof(outer))==0&&
            ColliderAdaptQueueEmpty(attached)&&ColliderAdaptQueueEmpty(fallback);
    };

    const float originalScale=scale;
    const uint32_t originalFlags=flags;
    const void* originalObject=object;
    mode=1;
    scale=1.5f;
    disabled=true;
    adapt.notify(ps);
    disabled=false;
    const bool disabledHeld=held();
    link=nullptr;
    adapt.notify(ps);
    link=live;
    const bool missingShapeHeld=held();
    flags=originalFlags&~0x10u;
    const bool noFlagFallback=adapt.buffer(entity)==fallback;
    if(noFlagFallback)adapt.notify(ps);
    flags=originalFlags;
    const bool noFlagHeld=noFlagFallback&&held();
    object=nullptr;
    const bool noObjectFallback=adapt.buffer(entity)==fallback;
    if(noObjectFallback)adapt.notify(ps);
    object=originalObject;
    const bool noObjectHeld=noObjectFallback&&held();
    mode=0;
    scale=originalScale;
    setBox(const_cast<uint8_t*>(attached),shape,invalid);
    const bool invalidHeld=held()&&adapt.buffer(entity)==attached;
    const auto json=[](bool value){return value?"true":"false";};
    snprintf(reply,kReply,"{\"ok\":%s,\"disabled\":%s,\"missing_shape\":%s,"
        "\"without_flag\":%s,\"without_object\":%s,\"invalid_box\":%s}",
        json(disabledHeld&&missingShapeHeld&&noFlagHeld&&noObjectHeld&&invalidHeld),
        json(disabledHeld),json(missingShapeHeld),json(noFlagHeld),json(noObjectHeld),json(invalidHeld));
}

struct ColliderNotifyFixture {
    const ColliderAdaptApi& adapt;
    const ColliderQueueApi& engine;
    void* scene;
    void* propertySet;
    uint32_t& mode;
    float& scale;
    const uint32_t* sequence;
    int count;
};

bool NotifyColliderWithSceneLocked(void* data) {
    const auto& fixture=*static_cast<ColliderNotifyFixture*>(data);
    if(!fixture.engine.locked(fixture.scene))return false;
    ColliderAdaptLock lock(fixture.adapt.lock);
    const float originalScale=fixture.scale;
    for(int i=0;i<fixture.count;++i) {
        fixture.mode=fixture.sequence[i];
        fixture.scale=fixture.mode==1?1.5f:0.5f;
        fixture.adapt.notify(fixture.propertySet);
    }
    fixture.mode=0;
    fixture.scale=originalScale;
    return fixture.engine.locked(fixture.scene);
}

void ProbeColliderQueue(const ColliderAdaptApi& adapt,const MeshBoundsApi& bounds,
                        void* entity,void* ps,void* shape,uint32_t kind,const char* order,char* reply) {
    const bool replay=!strncmp(order,"replay-",7);
    ColliderQueueApi engine{};
    if(!ColliderQueueInit(engine)){Error(reply,"physics queue API/build unavailable");return;}
    WithPhysicsSceneContention contend{};
    if(!replay&&!Resolve(GetModuleHandleA("test_start.dll"),contend,"RisenTestWithPhysicsSceneContention")) {
        Error(reply,"physics contention fixture requires Test Start 0.2");return;
    }
    auto scene=static_cast<uint8_t*>(d.scene());
    const auto image=reinterpret_cast<const uint8_t*>(GetModuleHandleA("Engine.dll"));
    auto sceneLock=engine.sceneLock(scene);
    if(!sceneLock||reinterpret_cast<const uint8_t*>(sceneLock)!=image+0xc67ed8) {
        Error(reply,"unexpected physics scene lock");return;
    }
    ColliderAdaptLock lockScene(sceneLock);
    float step=0.f;
    memcpy(&step,scene+0x124,sizeof(step));
    void* nxScene=engine.scene(scene);
    if(!nxScene||!scene[0x18]||scene[0xca]!=0||scene[0xcb]!=1||engine.locked(scene)||
        !std::isfinite(step)||step<=0.f||step>0.05f) {
        Error(reply,"test scene is not ready for a fixed physics step");return;
    }
    const auto nxTable=*static_cast<const void* const* const*>(nxScene);
    if(static_cast<const void*>(nxTable)!=image+0x836918||nxTable[0x460/8]!=image+0x3019f0||
        nxTable[0x468/8]!=image+0x308d10||nxTable[0x288/8]!=image+0x2ffd50||nxTable[0x478/8]!=image+0x2fe510) {
        Error(reply,"unexpected SDK scene dispatch");return;
    }
    const auto start=reinterpret_cast<void (*)(void*,float)>(nxTable[0x468/8]);
    const auto flush=reinterpret_cast<void (*)(void*)>(nxTable[0x288/8]);
    const auto live=adapt.liveShape(shape);
    float before[6]{},fetched[6]{},after[6]{};
    const void* meshBefore{};
    const void* meshFetched{};
    const void* meshAfter{};
    if(!ColliderAdaptReadGeometry(live,kind,before,meshBefore)) {
        Error(reply,"test entity has no reviewed live shape");return;
    }
    auto buffer=static_cast<uint8_t*>(adapt.buffer(entity));
    if(MeshFixtureLink(buffer,0x280)!=entity||!MeshFixtureLink(buffer,0x288)) {
        Error(reply,"test entity has no attached physics buffer");return;
    }
    const auto requests=reinterpret_cast<const ColliderAdaptQueue*>(buffer+0x120);
    const auto commands=reinterpret_cast<const ColliderAdaptCommands*>(buffer+0x2a0);
    auto& mode=const_cast<EnumValue*>(adapt.mode(shape))->value;
    auto& scale=*const_cast<float*>(adapt.scale(shape));
    if(mode!=0||requests->count!=0||commands->count!=0) {
        Error(reply,"test entity already has active or pending adaptation");return;
    }
    const float originalScale=scale;
    constexpr uint32_t localTree[]={1,2},treeLocal[]={2,1};
    const char* sequenceName=order+7;
    const bool tallReplay=!strcmp(order,"replay-tall");
    const uint32_t* sequence=!strcmp(sequenceName,"tree-local")?treeLocal:localTree;
    const int expected=tallReplay||!strcmp(sequenceName,"local")?1:2;
    constexpr float tallLocal[]={-20.f,0.f,-15.f,20.f,200.f,15.f};
    char localBox[80],treeBox[80],matrix[192],outerBefore[80],outerAfter[80],fixtureBox[80]="null";
    const auto local=bounds.localBox(entity),tree=bounds.treeBox(entity),world=adapt.worldMatrix(entity);
    MeshBoxJson(local,localBox);
    if(tallReplay)MeshBoxJson(tallLocal,fixtureBox);
    MeshBoxJson(tree,treeBox);
    MeshFixtureWords<16>(world,matrix);
    MeshBoxJson(adapt.outer(shape),outerBefore);

    DWORD lockOwner=0;
    const DWORD callbackThread=GetCurrentThreadId();
    if(!replay) {
        // Finish the worker's SDK lock scope before the native fetch.
        start(nxScene,step);
        flush(nxScene);
        scene[0xcb]=0;
        ColliderNotifyFixture fixture{adapt,engine,scene,ps,mode,scale,sequence,expected};
        const bool notified=contend(nxScene,NotifyColliderWithSceneLocked,&fixture,&lockOwner);
        const bool released=!engine.locked(scene);
        engine.fetch(scene);
        const bool fetchedStep=scene[0xcb]==1&&!engine.locked(scene);
        if(!notified||!released||!fetchedStep||!lockOwner||lockOwner==callbackThread) {
            snprintf(reply,kReply,"{\"ok\":false,\"err\":\"could not notify within the SDK lock interval\","
                "\"locked\":%s,\"released\":%s,\"fetched\":%s,\"lock_owner\":%lu,\"callback_thread\":%lu}",
                notified?"true":"false",released?"true":"false",fetchedStep?"true":"false",lockOwner,callbackThread);
            return;
        }
    }

    ColliderAdaptLock lockBuffer(adapt.lock);
    if(replay&&!FillColliderReplay(buffer,shape,tallReplay?tallLocal:local,tree,world,sequence,expected)) {
        Error(reply,"could not prepare the reviewed fixture boxes");return;
    }
    if(requests->count!=expected||commands->count!=expected||
        requests->capacity<expected||commands->capacity<expected||!requests->entries||!commands->entries) {
        Error(reply,"unexpected queued adaptation counts");return;
    }
    char first[80],second[80]="null";
    for(int i=0;i<expected;++i) {
        if(requests->entries[i].shape!=shape||commands->entries[i]!=0x22) {
            Error(reply,"unexpected queued adaptation shape or opcode");return;
        }
        MeshBoxJson(requests->entries[i].box,i?second:first);
    }
    const bool readFetched=adapt.liveShape(shape)==live&&ColliderAdaptReadGeometry(live,kind,fetched,meshFetched);
    engine.execute(buffer);
    if(requests->count||commands->count||!readFetched||adapt.liveShape(shape)!=live||
        !ColliderAdaptReadGeometry(live,kind,after,meshAfter)||meshBefore!=meshFetched||meshBefore!=meshAfter) {
        Error(reply,"fixture buffer did not drain to a valid live shape");return;
    }
    MeshBoxJson(adapt.outer(shape),outerAfter);
    char liveBefore[80],liveFetched[80],liveAfter[80];
    MeshBoxJson(before,liveBefore);
    MeshBoxJson(fetched,liveFetched);
    MeshBoxJson(after,liveAfter);
    snprintf(reply,kReply,"{\"ok\":true,\"kind\":%u,\"order\":\"%s\",\"locked\":%s,\"fetched\":%s,\"replay\":%s,"
        "\"lock_owner\":%lu,\"callback_thread\":%lu,"
        "\"queued_count\":%d,\"queued\":[%s,%s],\"opcodes\":[34%s],\"remaining\":0,"
        "\"local\":%s,\"tree\":%s,\"matrix\":%s,\"fixture_box\":%s,\"outer_before\":%s,\"outer_after\":%s,"
        "\"before\":%s,\"before_execute\":%s,\"after\":%s,\"mesh_retained\":%s,\"restored\":%s}",
        kind,order,replay?"false":"true",replay?"false":"true",replay?"true":"false",
        lockOwner,callbackThread,
        expected,first,second,expected==2?",34":"",localBox,treeBox,matrix,fixtureBox,outerBefore,outerAfter,
        liveBefore,liveFetched,liveAfter,meshBefore?"true":"null",
        mode==0&&memcmp(&scale,&originalScale,sizeof(float))==0?"true":"false");
}
