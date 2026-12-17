#pragma once

constexpr NamedBoundsFixture kParticleMasterFixtures[]={
    {"titan","VFX_EMT_Titan_Appear_02","{3D1A6F2D-48A0-40C8-9EBD-EFA60AD3C63B}"},
};

void SpawnParticleMasterFixture(char args[][kArg],int count,char* reply) {
    SpawnNamedBoundsFixture(args,count,reply,kParticleMasterFixtures,
        "usage: spawn-particle-master-fixture titan [x y z [yaw]] in Testlevel_Plane");
}

struct ParticleMasterApi {
    ParticleBoundsApi particle;
    const uint8_t* (*module)();
    const void* (*templateEntity)(Template*);
    const uint8_t* (*templateId)(const void*);
    const void* (*creator)(const void*);
    const float* (*geometryLocalBox)(const void*);
    const bool* (*enabled)(const void*);
    void (*setLocalBox)(void*,const float*);
    void (*kill)(void*);
    const void* moduleTable;
    const void* templateTable;
    const void* geometryTable;
};

bool ParticleMasterInit(ParticleMasterApi& api,const MeshBoundsApi& bounds) {
    const auto engine=GetModuleHandleA("Engine.dll");
    const auto image=reinterpret_cast<const uint8_t*>(engine);
    const uint8_t moduleJump[]={0xe9,0x6b,0xab,0xbd,0xff};
    const uint8_t moduleGate[]={0x48,0x83,0xec,0x38,0x80,0x3d,0x25,0x63,0xab,0,1,0x75,0x6d};
    const uint8_t templateGetter[]={0x40,0x53,0x48,0x83,0xec,0x20,0x48,0x8b,0x19,0x48,0x85,0xdb};
    const uint8_t templateId[]={0x48,0x8b,0x81,0xa0,0,0,0,0x48,0x85,0xc0,0x74,0x16,0x48,0x8b,0x40,0x10};
    const uint8_t creator[]={0x48,0x83,0xec,0x28,0x48,0x81,0xc1,0xd0,0x01,0,0};
    const uint8_t geometryLocalBox[]={0x48,0x8d,0x81,0xa0,0,0,0,0xc3};
    const uint8_t enabled[]={0x48,0x8d,0x41,0x2b,0xc3};
    const uint8_t setLocalBox[]={0x48,0x89,0x5c,0x24,0x08,0x57,0x48,0x83,0xec,0x20,
        0x48,0x8b,0xf9,0x48,0x81,0xc1,0xa8,0x01,0,0};
    const uint8_t kill[]={0x40,0x56,0x48,0x83,0xec,0x20,0xf6,0x41,0x28,0x08};
    const uint8_t bucket[]={0x8b,0x4b,0x60,0x33,0xd2,0xc1,0xe8,0x04,0x33,0xed,0xf7,0xf1,
        0x85,0xc9,0x74,0x23,0x3b,0xd1,0x73,0x1f,0x48,0x8b,0x43,0x58,0x48,0x63,0xca,0x48,0x8b,0x04,0xc8};
    const uint8_t chain[]={0x4c,0x3b,0,0x74,0x0c,0x48,0x8b,0x40,0x30,0x48,0x85,0xc0,0x75,0xf2};
    const uint8_t entry[]={0x48,0x85,0xc0,0x48,0x8d,0x70,0x08,0x48,0x0f,0x44,0xf5,
        0x48,0x85,0xf6,0x0f,0x84,0x74,0x01,0,0,0x48,0x8b,0x06};
    const uint8_t members[]={0x8b,0x4b,0x18,0x85,0xc9,0x74,0x1d,0x48,0x8b,0x53,0x10};
    const uint8_t dispatch[]={0xe8,0x54,0x8e,0xff,0xff,0x48,0x85,0xc0,0x74,0x34};
    const uint8_t masterBox[]={0x49,0x8b,0x06,0x49,0x8b,0xce,0xff,0x90,0x58,0x02,0,0};
    if(!ParticleBoundsInit(api.particle)||
        !Resolve(engine,api.module,"?GetInstance@eCParticleModule@@SAAEAV1@XZ")||!NativeBytes(api.module,moduleJump)||
        !Resolve(engine,api.templateEntity,"?GetEntity@eCTemplateEntityProxy@@QEAAPEAVeCTemplateEntity@@XZ")||
        !NativeBytes(api.templateEntity,templateGetter)||
        !Resolve(engine,api.templateId,"?GetID@eCTemplateEntity@@UEBAAEBVbCPropertyID@@XZ")||
        !NativeBytes(reinterpret_cast<const uint8_t*>(api.templateId)+0x13,templateId)||
        !Resolve(engine,api.creator,"?GetCreator@eCDynamicEntity@@UEBAPEBVeCTemplateEntity@@XZ")||!NativeBytes(api.creator,creator)||
        !Resolve(engine,api.geometryLocalBox,"?GetLocalNodeBoundary@eCGeometryEntity@@UEBAAEBVbCBox@@XZ")||
        !NativeBytes(api.geometryLocalBox,geometryLocalBox)||
        !Resolve(engine,api.enabled,"?GetEnabled@eCParticle_PS@@QEBAAEB_NXZ")||!NativeBytes(api.enabled,enabled)||
        !Resolve(engine,api.setLocalBox,"?SetLocalNodeBoundary@eCDynamicEntity@@UEAAXAEBVbCBox@@@Z")||
        !NativeBytes(api.setLocalBox,setLocalBox)||
        !Resolve(engine,api.kill,"?Kill@eCEntity@@QEAAXXZ")||!NativeBytes(api.kill,kill)||
        !Resolve(engine,api.templateTable,"??_7eCTemplateEntity@@6B@")||
        !Resolve(engine,api.moduleTable,"??_7eCParticleModule@@6B@")||
        !Resolve(engine,api.geometryTable,"??_7eCGeometryEntity@@6B@")||
        !NativeBytes(image+0x1ac230,moduleGate)||!NativeBytes(image+0x5d12fb,bucket)||
        !NativeBytes(image+0x5d1320,chain)||!NativeBytes(image+0x5d1331,entry)||
        !NativeBytes(image+0x5d1165,members)||!NativeBytes(image+0x5d8437,dispatch)||
        !NativeBytes(image+0x5d8450,masterBox))return false;
    const auto dynamic=static_cast<const void* const*>(a.dynamicVtable);
    const auto geometry=static_cast<const void* const*>(api.geometryTable);
    return dynamic[0x170/8]==reinterpret_cast<const void*>(api.creator)&&
        dynamic[0x258/8]==reinterpret_cast<const void*>(bounds.localBox)&&
        dynamic[0x2c0/8]==reinterpret_cast<const void*>(api.setLocalBox)&&
        geometry[0x258/8]==reinterpret_cast<const void*>(api.geometryLocalBox)&&
        geometry[g_idSlot]==a.entityGetId;
}

struct ParticleMasterEntry {
    const uint8_t* master=nullptr;
    const void* const* members=nullptr;
    int count=0;
};

bool ReadParticleMasterEntry(const uint8_t* module,const void* creator,ParticleMasterEntry& result) {
    result={};
    const auto buckets=ParticleField<const uint8_t* const*>(module,0x58);
    const auto size=ParticleField<uint32_t>(module,0x60);
    if(!size||!buckets)return !size&&!buckets;
    const auto key=static_cast<uint32_t>(reinterpret_cast<uintptr_t>(creator))>>4;
    const auto* entry=buckets[key%size];
    for(uint32_t i=0;entry&&i<1024;++i) {
        if(ParticleField<const void*>(entry,0)==creator) {
            result.master=ParticleField<const uint8_t*>(entry,0x08);
            result.members=ParticleField<const void* const*>(entry,0x18);
            result.count=ParticleField<int>(entry,0x20);
            return result.members&&result.count>0&&result.count<=64;
        }
        entry=ParticleField<const uint8_t*>(entry,0x30);
    }
    return !entry;
}

void ReadParticleMasterOwner(const char* guid,const ParticleMasterApi& api,const MeshBoundsApi& bounds,char* reply) {
    uint8_t id[16];
    if(!ParseGuid(guid,id)) {Error(reply,"bad particle master GUID");return;}
    const void* owner=FindEntity(guid,reply,true);
    if(!owner) {snprintf(reply,kReply,"{\"ok\":true,\"present\":false}");return;}
    const auto table=*static_cast<const void* const*>(owner);
    if((table!=a.dynamicVtable&&table!=api.geometryTable)||!(*api.particle.flags(owner)&0x100000)) {
        Error(reply,"expected a temporary geometry owner");return;
    }
    const auto engine=GetModuleHandleA("Engine.dll");
    const auto image=reinterpret_cast<const uint8_t*>(engine);
    const uint8_t getter[]={0x48,0x83,0xec,0x38,0x80,0x3d,0x75,0xcd,0xbc,0,1,0x75,0x6d};
    const uint8_t queueCount[]={0x8b,0x90,0xa8,0,0,0,0x48,0x8d,0x88,0x98,0,0,0};
    const uint8_t queueStore[]={0x48,0x63,0x97,0xa8,0,0,0,0x48,0x8b,0x8f,0xa0,0,0,0};
    const void* sceneTable{};
    if(!Resolve(engine,sceneTable,"??_7eCSceneAdmin@@6B@")||!NativeBytes(image+0x957e0,getter)||
        !NativeBytes(image+0x6a5df8,queueCount)||!NativeBytes(image+0x6a5e0c,queueStore)) {
        Error(reply,"scene kill queue API/build unavailable");return;
    }
    const auto scene=reinterpret_cast<const uint8_t* (*)()>(image+0x957e0)();
    if(!scene||ParticleField<const void*>(scene,0)!=sceneTable) {Error(reply,"scene admin unavailable");return;}
    const auto queue=ParticleField<const void* const*>(scene,0xa0);
    const auto count=ParticleField<int>(scene,0xa8);
    if(count<0||count>4096||(count&&!queue)) {Error(reply,"unexpected scene kill queue");return;}
    const bool queued=count&&std::find(queue,queue+count,owner)!=queue+count;
    const bool killed=(*api.particle.flags(owner)&8)!=0;
    const auto particle=bounds.property(owner,73);
    snprintf(reply,kReply,"{\"ok\":true,\"present\":true,\"kill_flag\":%s,\"kill_queued\":%s,"
        "\"particle_attached\":%s,\"parent_linked\":%s}",killed?"true":"false",queued?"true":"false",
        particle?"true":"false",MeshFixtureLink(owner,0x10)?"true":"false");
}

void ProbeParticleMaster(char args[][kArg],int count,char* reply) {
    const bool state=count==1&&!strcmp(args[0],"state");
    const bool inspect=count==2&&!strcmp(args[0],"owner");
    const bool remove=count==2&&!strcmp(args[1],"remove");
    const bool marker=count==2&&!strcmp(args[1],"marker");
    char world[64]{};
    if((count!=1&&!inspect&&!remove&&!marker)||!WorldName(world,sizeof(world))||strcmp(world,"Testlevel_Plane")) {
        Error(reply,"usage: particle-master-bounds state|owner <master GUID>|<fixture GUID> [marker|remove] in Testlevel_Plane");return;
    }
    MeshBoundsApi bounds{};
    MeshRefreshApi refresh{};
    ParticleMasterApi api{};
    if(!g_idSlot||!SpawnInit()||!MeshBoundsInit(bounds,false)||!MeshRefreshInit(refresh)||!ParticleMasterInit(api,bounds)) {
        Error(reply,"particle master API/build unavailable");return;
    }
    if(inspect) {ReadParticleMasterOwner(args[1],api,bounds,reply);return;}
    const auto& fixture=kParticleMasterFixtures[0];
    struct ScopedTemplate {
        Template value;
        explicit ScopedTemplate(const char* name){s.create(&value,name);}
        ~ScopedTemplate(){s.free(&value);}
    } source(fixture.templateName);
    const void* creator=api.templateEntity(&source.value);
    char creatorId[40]{};
    if(creator&&*static_cast<const void* const*>(creator)==api.templateTable)
        FormatGuid(api.templateId(creator),creatorId,sizeof(creatorId));
    if(strcmp(creatorId,fixture.creatorId)) {Error(reply,"unexpected particle master fixture template");return;}
    const auto* module=api.module();
    ParticleMasterEntry entry;
    if(!module||ParticleField<const void*>(module,0)!=api.moduleTable||!ReadParticleMasterEntry(module,creator,entry)) {
        Error(reply,"unexpected particle master registry");return;
    }

    void* instance=nullptr;
    uint8_t* particle=nullptr;
    if(!state) {
        instance=FindEntity(args[0],reply,true);
        if(!instance)return;
        if(!MatchesTemporaryBoundsFixture(instance,fixture,api.particle.creatorId,api.particle.flags)||
            (*api.particle.flags(instance)&8)||MeshFixtureLink(instance,0x20)||refresh.setCount(instance)!=1||
            api.creator(instance)!=creator) {Error(reply,"expected a live temporary Titan particle fixture");return;}
        particle=const_cast<uint8_t*>(static_cast<const uint8_t*>(bounds.property(instance,73)));
        if(!particle||ParticleField<const void*>(particle,0)!=api.particle.table||api.particle.owner(particle)!=instance||
            particle[0x29d]!=1||!entry.count||std::find(entry.members,entry.members+entry.count,particle)==entry.members+entry.count) {
            Error(reply,"expected a registered instanced particle fixture");return;
        }
        if(remove) {
            api.kill(instance);
            snprintf(reply,kReply,"{\"ok\":true,\"removal_scheduled\":true}");return;
        }
    }
    if(!entry.master) {
        if(marker) {Error(reply,"marker requires an existing particle master");return;}
        snprintf(reply,kReply,"{\"ok\":true,\"members\":%d,\"master\":null}",entry.count);return;
    }
    if(ParticleField<const void*>(entry.master,0)!=api.particle.table||entry.master[0x29d]!=0) {
        Error(reply,"unexpected cached master property set");return;
    }
    void* master=const_cast<void*>(api.particle.owner(entry.master));
    const auto table=master?*static_cast<const void* const*>(master):nullptr;
    if((table!=a.dynamicVtable&&table!=api.geometryTable)||master==instance||
        (*api.particle.flags(master)&0x100008)!=0x100000) {
        Error(reply,"unexpected cached master owner");return;
    }
    char masterId[40]{},masterBox[80];
    FormatGuid(EntityId(master),masterId,sizeof(masterId));
    const auto* masterLocal=table==a.dynamicVtable?bounds.localBox(master):api.geometryLocalBox(master);
    float originalMaster[6],originalInstance[6];
    if(marker) {
        if(table!=a.dynamicVtable||entry.count!=2) {Error(reply,"marker requires a shared temporary dynamic master");return;}
        memcpy(originalMaster,masterLocal,sizeof(originalMaster));
        memcpy(originalInstance,bounds.localBox(instance),sizeof(originalInstance));
        const float sample[]={-96.f,-21.f,-73.f,45.f,88.f,120.f};
        api.setLocalBox(master,sample);
    }
    MeshBoxJson(masterLocal,masterBox);
    const auto records=ParticleField<int>(entry.master,0x390);
    const auto accepted=ParticleField<int>(entry.master,0x414);
    int at=snprintf(reply,kReply,"{\"ok\":true,\"members\":%d,\"master\":\"%s\",\"master_local\":%s,"
        "\"master_records\":%d,\"master_accepted\":%d,\"master_enabled\":%s",entry.count,masterId,
        masterBox,records,accepted,*api.enabled(entry.master)?"true":"false");
    if(instance) {
        float callback[6]{};
        char calculated[80],before[80],local[80],node[80],tree[80],matrix[192];
        MeshBoxJson(bounds.localBox(instance),before);
        api.particle.box(particle,callback,false);
        refresh.update(instance);
        MeshBoxJson(callback,calculated);
        MeshBoxJson(bounds.localBox(instance),local);
        MeshBoxJson(bounds.worldBox(instance),node);
        MeshBoxJson(bounds.treeBox(instance),tree);
        MeshFixtureWords<16>(refresh.worldMatrix(instance),matrix);
        at+=snprintf(reply+at,kReply-at,",\"callback\":%s,\"before\":%s,\"local\":%s,\"world_node\":%s,"
            "\"world_tree\":%s,\"matrix\":%s,\"instance_records\":%d",calculated,before,local,node,tree,matrix,
            ParticleField<int>(particle,0x390));
    }
    if(marker) {
        api.setLocalBox(master,originalMaster);
        refresh.update(instance);
        if(memcmp(bounds.localBox(master),originalMaster,sizeof(originalMaster))||
            memcmp(bounds.localBox(instance),originalInstance,sizeof(originalInstance))) {
            Error(reply,"marker local box restoration differs");return;
        }
        at+=snprintf(reply+at,kReply-at,",\"marker_restored\":true");
    }
    snprintf(reply+at,kReply-at,"}");
}
