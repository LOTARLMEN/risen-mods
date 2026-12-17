#pragma once

constexpr NamedBoundsFixture kParticleBoundsFixtures[]={
    {"independent","VFX_EMT_AFire_Test01","{E9B562CE-B2F8-456A-A1E5-8F374F11DF0E}"},
    {"relative","VFX_EMT_AFire_Test01b","{714FEC46-A6A2-4159-B594-A2C35B96564E}"},
};

void SpawnParticleBoundsFixture(char args[][kArg],int count,char* reply) {
    SpawnNamedBoundsFixture(args,count,reply,kParticleBoundsFixtures,
        "usage: spawn-particle-fixture independent|relative [x y z [yaw]] in Testlevel_Plane");
}

struct ParticleBoundsApi {
    TemplateCreatorId creatorId;
    TemplateEntityFlags flags;
    const void* (*owner)(const void*);
    const int32_t* (*maximum)(const void*);
    void (*box)(void*,float*,bool);
    void (*reset)(void*);
    void (*inverse)(const float*,float*);
    const void* table;
};

bool ParticleBoundsInit(ParticleBoundsApi& api) {
    const auto engine=GetModuleHandleA("Engine.dll"),base=GetModuleHandleA("SharedBase.dll");
    const auto image=reinterpret_cast<const uint8_t*>(engine);
    const uint8_t owner[]={0xf6,0x41,0x18,0x10,0x75,0x05,0x48,0x8b,0x41,0x10,0xc3};
    const uint8_t maximum[]={0x48,0x8d,0x41,0x20,0xc3};
    const uint8_t inverse[]={0x40,0x53,0x48,0x83,0xec,0x60,0xf3,0x0f,0x10,0x41,0x0c};
    const uint8_t boxJump[]={0xe9,0xeb,0xec,0xff,0xff};
    const uint8_t instanceGate[]={0x80,0xb9,0x9d,0x02,0,0,0x01};
    const uint8_t liveCount[]={0x48,0x63,0xae,0x90,0x03,0,0};
    const uint8_t recordStart[]={0x48,0x8b,0x8e,0x88,0x03,0,0,0xf3,0x0f,0x10,0x84,0x0f,0xb8,0,0,0};
    const uint8_t stride[]={0xff,0x86,0x14,0x04,0,0,0x48,0x81,0xc7,0xd0,0,0,0};
    const uint8_t coordinates[]={0x44,0x39,0xb6,0xb0,0,0,0};
    const uint8_t resetCount[]={0x89,0xbb,0x90,0x03,0,0};
    return ResolveTemplateCreatorId(api.creatorId)&&ResolveTemplateFlags(api.flags)&&
        Resolve(engine,api.owner,"?GetGeometryEntity@eCEntityPropertySet@@QEAAPEAVeCGeometryEntity@@XZ")&&
        NativeBytes(api.owner,owner)&&
        Resolve(engine,api.maximum,"?GetMaxNumParticles@eCParticle_PS@@QEBAAEBHXZ")&&NativeBytes(api.maximum,maximum)&&
        Resolve(engine,api.box,"?GetBoundary@eCParticle_PS@@UEAAXAEAVbCBox@@_N@Z")&&NativeBytes(api.box,boxJump)&&
        Resolve(engine,api.reset,"?Reset@eCParticle_PS@@QEAAXXZ")&&
        reinterpret_cast<const uint8_t*>(api.reset)==image+0x5d7ab0&&
        Resolve(base,api.inverse,"?GetInverted@bCMatrix@@QEBAXAEAV1@@Z")&&NativeBytes(api.inverse,inverse)&&
        Resolve(engine,api.table,"??_7eCParticle_PS@@6B@")&&
        static_cast<const void* const*>(api.table)[0x240/8]==reinterpret_cast<const void*>(api.box)&&
        !memcmp(image+0x5d841d,instanceGate,sizeof(instanceGate))&&
        !memcmp(image+0x5d848e,liveCount,sizeof(liveCount))&&
        !memcmp(image+0x5d84d0,recordStart,sizeof(recordStart))&&
        !memcmp(image+0x5d85c0,stride,sizeof(stride))&&
        !memcmp(image+0x5d8636,coordinates,sizeof(coordinates))&&
        !memcmp(image+0x5d7b0d,resetCount,sizeof(resetCount));
}

template<class T>
T ParticleField(const uint8_t* source,size_t offset) {
    T result;
    memcpy(&result,source+offset,sizeof(result));
    return result;
}

using ParticleRecord=std::array<uint32_t,14>;

ParticleRecord CaptureParticleRecord(const uint8_t* record) {
    return {ParticleField<uint32_t>(record,0x0c),ParticleField<uint32_t>(record,0x10),
        ParticleField<uint32_t>(record,0x14),ParticleField<uint32_t>(record,0x60),
        ParticleField<uint32_t>(record,0x64),ParticleField<uint32_t>(record,0x68),
        ParticleField<uint32_t>(record,0x6c),ParticleField<uint32_t>(record,0x70),
        ParticleField<uint32_t>(record,0x74),ParticleField<uint32_t>(record,0xb8),
        ParticleField<uint32_t>(record,0xbc),ParticleField<uint32_t>(record,0x90),
        ParticleField<uint32_t>(record,0xb0),ParticleField<uint32_t>(record,0xc8)};
}

void ProbeParticleBounds(char args[][kArg],int count,char* reply) {
    const bool reset=count==2&&!strcmp(args[1],"reset");
    char world[64]{};
    if((count!=1&&!reset)||!WorldName(world,sizeof(world))||strcmp(world,"Testlevel_Plane")) {
        Error(reply,"usage: particle-bounds <fixture GUID> [reset] in Testlevel_Plane");return;
    }
    MeshBoundsApi bounds{};
    MeshRefreshApi refresh{};
    ParticleBoundsApi api{};
    if(!g_idSlot||!MeshBoundsInit(bounds,false)||!MeshRefreshInit(refresh)||!ParticleBoundsInit(api)) {
        Error(reply,"particle bounds API/build unavailable");return;
    }
    void* owner=FindEntity(args[0],reply,true);
    if(!owner)return;
    int expectedCoordinates=-1;
    for(int i=0;i<static_cast<int>(_countof(kParticleBoundsFixtures));++i) {
        if(MatchesTemporaryBoundsFixture(owner,kParticleBoundsFixtures[i],api.creatorId,api.flags)) {
            expectedCoordinates=i;break;
        }
    }
    if(expectedCoordinates<0||!MeshFixtureLink(owner,0x10)||MeshFixtureLink(owner,0x20)||
        refresh.setCount(owner)!=1) {
        Error(reply,"expected a temporary leaf particle fixture");return;
    }
    auto particle=const_cast<uint8_t*>(static_cast<const uint8_t*>(bounds.property(owner,73)));
    if(!particle||*reinterpret_cast<const void* const*>(particle)!=api.table||api.owner(particle)!=owner||
        particle[0x29d]!=0||ParticleField<int32_t>(particle,0xb0)!=expectedCoordinates) {
        Error(reply,"unexpected particle property set or simulation coordinates");return;
    }
    constexpr int maxRecords=64;
    const int max=*api.maximum(particle);
    const int entryCount=ParticleField<int32_t>(particle,0x390);
    if(max<=0||max>maxRecords||entryCount<0||entryCount>max) {
        Error(reply,"particle buffer exceeds the fixture limits");return;
    }
    if(reset)api.reset(particle);
    const int live=ParticleField<int32_t>(particle,0x390);
    const auto buffer=ParticleField<const uint8_t*>(particle,0x388);
    if((reset&&live!=0)||live<0||live>max||(live&&!buffer)) {
        Error(reply,"invalid particle buffer state");return;
    }
    ParticleRecord records[maxRecords];
    for(int i=0;i<live;++i)records[i]=CaptureParticleRecord(buffer+i*0xd0);

    float callback[6]{};
    char before[80],calculated[80],local[80],node[80],tree[80],matrix[192],inverse[192]="null";
    MeshBoxJson(bounds.localBox(owner),before);
    api.box(particle,callback,false);
    const int accepted=ParticleField<int32_t>(particle,0x414);
    refresh.update(owner);
    if(ParticleField<int32_t>(particle,0x390)!=live||ParticleField<const uint8_t*>(particle,0x388)!=buffer||
        ParticleField<int32_t>(particle,0x414)!=accepted||accepted<0||accepted>live) {
        Error(reply,"particle buffer or accepted count changed during the snapshot");return;
    }
    for(int i=0;i<live;++i) {
        if(records[i]!=CaptureParticleRecord(buffer+i*0xd0)) {
            Error(reply,"particle record changed during the snapshot");return;
        }
    }
    const float* worldMatrix=refresh.worldMatrix(owner);
    if(expectedCoordinates==0&&accepted) {
        alignas(16) float inverted[16];
        api.inverse(worldMatrix,inverted);
        MeshFixtureWords<16>(inverted,inverse);
    }
    MeshFixtureWords<16>(worldMatrix,matrix);
    MeshBoxJson(callback,calculated);
    MeshBoxJson(bounds.localBox(owner),local);
    MeshBoxJson(bounds.worldBox(owner),node);
    MeshBoxJson(bounds.treeBox(owner),tree);
    int at=snprintf(reply,kReply,
        "{\"ok\":true,\"reset\":%s,\"coordinates\":%d,\"entry_count\":%d,\"accepted\":%d,"
        "\"callback\":%s,\"before\":%s,\"local\":%s,\"world_node\":%s,\"world_tree\":%s,"
        "\"matrix\":%s,\"inverse\":%s,\"records\":[",
        reset?"true":"false",expectedCoordinates,entryCount,accepted,calculated,before,local,node,tree,matrix,inverse);
    for(int i=0;i<live;++i) {
        float words[14];
        memcpy(words,records[i].data(),sizeof(words));
        char record[160];
        MeshFixtureWords<14>(words,record);
        at+=snprintf(reply+at,kReply-at,"%s%s",i?",":"",record);
    }
    snprintf(reply+at,kReply-at,"]}");
}
