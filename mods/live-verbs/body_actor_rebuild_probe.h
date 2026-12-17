#pragma once

struct BodyActorApi {
    const void* (*actor)(const void*);
    void (*setActor)(void*,void*);
    const void* actorTable;
    const void* objectTable;
    const void* bodyTable;
};

bool BodyActorInit(BodyActorApi& api) {
    const HMODULE engine=GetModuleHandleA("Engine.dll");
    const auto image=reinterpret_cast<const uint8_t*>(engine);
    constexpr uint8_t actorField[]={0x48,0x8b,0x41,0x10,0xc3};
    constexpr uint8_t objectField[]={0x48,0x8b,0x41,0x58,0xc3};
    constexpr uint8_t binding[]={0x48,0x89,0x91,0x20,0x01,0,0,0x48,0x8b,0xd9,0x48,0x85,0xd2,0x74,0x52};
    constexpr uint8_t create[]={0x40,0x53,0x48,0x83,0xec,0x30,0x48,0x83,0x79,0x58,0,0x48,0x8b,0xd9,0x75,0x48};
    constexpr uint8_t destroy[]={0x40,0x53,0x48,0x83,0xec,0x20,0x48,0x8b,0xd9,0x48,0x8b,0x49,0x58};
    if(!Resolve(engine,api.actor,"?GetActor@eCPhysicObject@@QEBAAEBVNxActor@@XZ")||
        !Resolve(engine,api.setActor,"?SetActor@eCRigidBody_PS@@IEAAXPEAVNxActor@@@Z")||
        !Resolve(engine,api.objectTable,"??_7eCPhysicObject@@6B@")||
        !Resolve(engine,api.bodyTable,"??_7eCRigidBody_PS@@6B@"))return false;
    api.actorTable=image+0x83f578;
    const auto table=static_cast<const void* const*>(api.actorTable);
    return NativeBytes(api.actor,actorField)&&NativeBytes(d.physicsObject,objectField)&&
        NativeBytes(image+0x65bb76,binding)&&reinterpret_cast<const uint8_t*>(api.setActor)==image+0x65bb70&&
        NativeBytes(d.createPhysics,create)&&NativeBytes(d.destroyPhysics,destroy)&&
        table[0x98/8]==image+0x35dee0&&table[0xa0/8]==image+0x35e1d0&&
        table[0xe8/8]==image+0x35e2c0&&table[0x170/8]==image+0x35ddc0;
}

struct BodyActorState {
    const void* object{};
    const void* actor{};
    const void* bodyBinding{};
    bool hasBody{};
    bool dynamic{};
    bool cached{};
    bool processing{};
    float mass{};
    float geometry[6]{};
};

const char* ReadBodyActor(const BodyActorApi& api,const ColliderAdaptApi& collider,CRITICAL_SECTION* sceneLock,
    const Entity& entity,const void* box,const void* probeBody,BodyActorState& state) {
    ColliderAdaptLock lock(sceneLock);
    uint32_t ownerFlags{};
    memcpy(&ownerFlags,static_cast<const uint8_t*>(entity.e)+0x28,sizeof(ownerFlags));
    state.cached=(ownerFlags&0x20)!=0;
    state.processing=(ownerFlags&0x10)!=0;
    state.hasBody=p.bodyValid(&entity);
    state.bodyBinding=probeBody?MeshFixtureLink(probeBody,0x120):nullptr;
    state.object=d.physicsObject(entity.e);
    const auto liveShape=collider.liveShape(box);
    if(!state.object)return !liveShape?nullptr:"live shape without a physics object";
    if(*static_cast<const void* const*>(state.object)!=api.objectTable||!d.validPhysics(state.object))return "invalid physics object";
    state.actor=api.actor(state.object);
    if(!state.actor||*static_cast<const void* const*>(state.actor)!=api.actorTable)return "invalid SDK actor";
    if(!liveShape)return "collider has no SDK shape binding";
    if(state.bodyBinding&&state.bodyBinding!=state.actor)return "body binding differs from the active actor";
    const auto table=static_cast<const void* const*>(api.actorTable);
    const auto shapeCount=reinterpret_cast<uint32_t (*)(const void*)>(table[0x98/8]);
    const auto shapes=reinterpret_cast<const void* const* (*)(const void*)>(table[0xa0/8]);
    const auto actorShapes=shapes(state.actor);
    if(shapeCount(state.actor)!=1||!actorShapes||actorShapes[0]!=liveShape)return "active actor has a different shape list";
    const auto isDynamic=reinterpret_cast<bool (*)(const void*)>(table[0xe8/8]);
    state.dynamic=isDynamic(state.actor);
    if(state.dynamic) {
        const auto mass=reinterpret_cast<float (*)(const void*)>(table[0x170/8]);
        state.mass=mass(state.actor);
    }
    return std::isfinite(state.mass)&&ColliderAdaptReadGeometry(liveShape,3,state.geometry)?nullptr:"invalid SDK mass or box geometry";
}

void ProbeBodyActorState(char args[][kArg],int count,char* reply) {
    char world[64]{};
    if(count!=1||!WorldName(world,sizeof(world))||strcmp(world,"Testlevel_Plane")) {
        Error(reply,"usage: body-actor-state <crate GUID> in Testlevel_Plane");return;
    }
    BodyActorApi api{};
    ColliderAdaptApi collider{};
    ColliderQueueApi scene{};
    TemplateCreatorId creatorId{};
    if(!g_idSlot||!RigidInit()||!BodyActorInit(api)||!ColliderAdaptInit(collider)||
        !ColliderQueueInit(scene)||!ResolveTemplateCreatorId(creatorId)) {
        Error(reply,"body actor state API/build unavailable");return;
    }
    Entity entity{FindEntity(args[0],reply)};
    if(!entity.e)return;
    if(*static_cast<const void* const*>(entity.e)!=a.dynamicVtable) {
        Error(reply,"expected a dynamic entity");return;
    }
    char name[64],creator[40];
    EntityName(entity,name,sizeof(name));
    FormatGuid(creatorId(entity.e),creator,sizeof(creator));
    if(strcmp(name,"Obj_Dec_Crate_01")||strcmp(creator,"{32996769-CFC3-4447-8103-17E3DDD84DA2}")) {
        Error(reply,"expected the stock crate creator");return;
    }
    auto collisionSet=const_cast<void*>(c.shape(&entity));
    if(!collisionSet||*static_cast<const void* const*>(collisionSet)!=collider.table||
        collider.owner(collisionSet)!=entity.e) {
        Error(reply,"expected an attached collider");return;
    }
    const auto box=OwnedBox(collisionSet,reply);
    if(!box)return;
    const auto body=p.bodyValid(&entity)?p.body(&entity):nullptr;
    if(body&&*static_cast<const void* const*>(body)!=api.bodyTable) {
        Error(reply,"unexpected body type");return;
    }
    const auto image=reinterpret_cast<const uint8_t*>(GetModuleHandleA("Engine.dll"));
    const auto sceneLock=scene.sceneLock(d.scene());
    if(reinterpret_cast<const uint8_t*>(sceneLock)!=image+0xc67ed8) {
        Error(reply,"unexpected physics scene lock");return;
    }
    BodyActorState state{};
    if(const auto error=ReadBodyActor(api,collider,sceneLock,entity,box,body,state)) {
        Error(reply,error);return;
    }
    const float authoredMass=body?*d.getMass(body):0.f;
    if(!std::isfinite(authoredMass)){Error(reply,"invalid authored mass");return;}
    snprintf(reply,kReply,"{\"ok\":true,\"creator\":\"%s\",\"body\":%d,\"body_mass\":%.6g,\"flags\":%u,\"group\":%u,\"shape_group\":%u,\"actor\":\"%s\",\"actor_mass\":%.6g,\"binding\":%d,\"cached\":%d,\"processing\":%d}",
        creator,state.hasBody,authoredMass,body?p.flags(&entity):0,d.group(collisionSet)->value,d.shapeGroup(box)->value,
        !state.actor?"none":state.dynamic?"dynamic":"static",state.mass,state.bodyBinding!=nullptr,state.cached,state.processing);
}

void ProbeBodyActorRebuild(char args[][kArg],int count,char* reply) {
    char world[64]{};
    if(count!=1||!g_colliderAdaptGuid[0]||g_colliderAdaptKind!=3||_stricmp(args[0],g_colliderAdaptGuid)||
        !WorldName(world,sizeof(world))||_stricmp(world,"Testlevel_Plane")) {
        Error(reply,"usage: body-actor-rebuild <GUID from collider-adapt spawn> in Testlevel_Plane");return;
    }
    BodyActorApi api{};
    ColliderAdaptApi collider{};
    ColliderQueueApi scene{};
    if(!RigidInit()||!BodyActorInit(api)||!ColliderAdaptInit(collider)||!ColliderQueueInit(scene)) {
        Error(reply,"body actor rebuild API/build unavailable");return;
    }
    Entity entity{FindEntity(args[0],reply)};
    if(!entity.e)return;
    if(*static_cast<const void* const*>(entity.e)!=a.dynamicVtable||p.bodyValid(&entity)) {
        Error(reply,"expected the body-less dynamic crate");return;
    }
    auto collisionSet=const_cast<void*>(c.shape(&entity));
    if(!collisionSet||*static_cast<const void* const*>(collisionSet)!=collider.table||
        collider.owner(collisionSet)!=entity.e||d.group(collisionSet)->value!=1) {
        Error(reply,"expected the crate's Static collider");return;
    }
    const auto box=OwnedBox(collisionSet,reply);
    if(!box)return;
    if(d.shapeGroup(box)->value!=1||collider.mode(box)->value!=0) {
        Error(reply,"expected the crate's Static box with adaptation off");return;
    }
    const EnumValue originalGroup=*d.group(collisionSet);
    EnumValue dynamicGroup=originalGroup;
    dynamicGroup.value=2;
    const auto image=reinterpret_cast<const uint8_t*>(GetModuleHandleA("Engine.dll"));
    const auto sceneLock=scene.sceneLock(d.scene());
    if(reinterpret_cast<const uint8_t*>(sceneLock)!=image+0xc67ed8) {
        Error(reply,"unexpected physics scene lock");return;
    }
    float pose[16];
    memcpy(pose,collider.worldMatrix(entity.e),sizeof(pose));
    const char* names[]={"initial","create_with_static","added","create_with_static_group",
        "destroyed_with_body","create_with_dynamic_group","removed","create_after_remove","destroyed","restored"};
    BodyActorState states[_countof(names)]{};
    const auto initialError=ReadBodyActor(api,collider,sceneLock,entity,box,nullptr,states[0]);
    if(initialError||!states[0].actor||states[0].dynamic) {
        Error(reply,initialError?initialError:"expected one live static actor on the crate");return;
    }

    NativeRef body{d.make()};
    if(!body.value||*static_cast<const void* const*>(body.value)!=api.bodyTable) {
        Error(reply,"unexpected native body factory result");return;
    }
    const float mass=25.f;
    const bool enabled=true;
    d.mass(body.value,&mass);
    p.enablePhysics(body.value,&enabled);
    size_t stage=1;
    const char* failure="unexpected transition";
    auto read=[&](size_t index) {
        stage=index;
        failure=ReadBodyActor(api,collider,sceneLock,entity,box,body.value,states[index]);
        return !failure;
    };
    auto transitions=[&]() {
        d.createPhysics(entity.e);
        if(!read(1)||states[1].actor!=states[0].actor)return false;
        failure="body addition refused";
        if(!d.add(entity.e,body.value))return false;
        failure="attached body lookup differs from factory result";
        if(p.body(&entity)!=body.value||!read(2))return false;
        d.createPhysics(entity.e);
        if(!read(3)||!states[3].actor)return false;
        d.destroyPhysics(entity.e);
        if(!read(4)||states[4].object)return false;
        d.setGroup(collisionSet,&dynamicGroup);
        d.createPhysics(entity.e);
        if(!read(5)||!states[5].dynamic||states[5].bodyBinding!=states[5].actor)return false;
        failure="body removal refused";
        if(!d.remove(entity.e,body.value)||p.bodyValid(&entity)||!read(6))return false;
        // This probe owns the detached set until the end of the command.
        api.setActor(body.value,nullptr);
        d.createPhysics(entity.e);
        if(!read(7)||!states[7].actor)return false;
        d.destroyPhysics(entity.e);
        if(!read(8)||states[8].object)return false;
        d.setGroup(collisionSet,&originalGroup);
        d.createPhysics(entity.e);
        return read(9)&&states[9].actor&&!states[9].dynamic&&!states[9].hasBody;
    };
    if(!transitions()) {
        if(!p.bodyValid(&entity))api.setActor(body.value,nullptr);
        d.destroyPhysics(entity.e);
        if(p.bodyValid(&entity)&&p.body(&entity)==body.value)d.remove(entity.e,body.value);
        d.setGroup(collisionSet,&originalGroup);
        d.createPhysics(entity.e);
        Log("body actor rebuild: failed near %s (%s): %s",names[stage],args[0],failure?failure:"unexpected transition");
        for(size_t i=0;i<=stage;++i) {
            const auto& s=states[i];
            Log("body actor rebuild %s: body %d object %d actor %d dynamic %d binding %d processing %d",
                names[i],s.hasBody,s.object!=nullptr,s.actor!=nullptr,s.dynamic,s.bodyBinding!=nullptr,s.processing);
        }
        char error[150];
        snprintf(error,sizeof(error),"%s: %s",names[stage],failure?failure:"unexpected transition");
        Error(reply,error);return;
    }
    const auto shapes=d.shapes(collisionSet);
    if(memcmp(pose,collider.worldMatrix(entity.e),sizeof(pose))||c.shape(&entity)!=collisionSet||
        memcmp(states[0].geometry,states[_countof(names)-1].geometry,sizeof(states[0].geometry))||
        !shapes||shapes->count!=1||!shapes->data||shapes->data[0]!=box||d.shapeGroup(box)->value!=1||
        d.group(collisionSet)->value!=1) {
        Error(reply,"restored crate differs in pose or collider");return;
    }

    int n=snprintf(reply,kReply,"{\"ok\":true,\"stages\":[");
    for(size_t i=0;i<_countof(names);++i) {
        const BodyActorState& s=states[i];
        const bool same=i&&s.actor&&states[i-1].actor==s.actor&&states[i-1].object==s.object;
        const bool sameBox=s.actor&&!memcmp(s.geometry,states[0].geometry,sizeof(s.geometry));
        n+=snprintf(reply+n,kReply-n,"%s{\"step\":\"%s\",\"body\":%d,\"actor\":\"%s\",\"binding\":%d,\"same\":%d,\"same_box\":%d,\"mass\":%.6g,\"cached\":%d,\"processing\":%d}",
            i?",":"",names[i],s.hasBody,!s.actor?"none":s.dynamic?"dynamic":"static",s.bodyBinding!=nullptr,same,sameBox,s.mass,
            s.cached,s.processing);
    }
    snprintf(reply+n,kReply-n,"]}");
}
