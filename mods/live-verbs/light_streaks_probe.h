#pragma once

constexpr const char* kStreakWindowMesh="Obj_Streak_Window_Curch_01._xmsh";
constexpr const char* kStreakCrateMesh="Obj_Dec_Crate_01._xmsh";
constexpr NamedBoundsFixture kStreakFixtures[]={
    {"window","Obj_Streak_Window_Curch_01","{8D3926D1-8FBE-4588-B33B-EE2D4F6BC08D}"},
};
constexpr int kStreakSnapshot=1200;

struct LightStreaksApi {
    void* (*construct)(void*);
    void (*destroy)(void*);
    void (*setMesh)(void*,const void*);
    void (*setLength)(void*,const float*);
    bool (*write)(void*,void*);
    void (*boundary)(void*,float*,bool);
    const void* (*resource)(int,const void*);
    void* (*stringConstruct)(void*,const char*);
    const void* const* table;
};

bool LightStreaksInit(LightStreaksApi& api,const MeshBoundsApi& mesh) {
    const auto engine=GetModuleHandleA("Engine.dll");
    const auto base=GetModuleHandleA("SharedBase.dll");
    const auto image=reinterpret_cast<const uint8_t*>(engine);
    const uint8_t meshNotify[]={0xe8,0x31,0x12,0,0};
    const uint8_t lookup[]={0xe8,0x9a,0x12,0x0c,0,0x48,0x85,0xc0};
    const uint8_t resourceGate[]={0x83,0x7f,0x38,0,0x75,0x2f};
    const uint8_t polyRebuild[]={0xe8,0x69,0,0,0,0xf3,0x0f,0x10,0x46,0x28};
    const uint8_t returnsSelf[]={0x48,0x8b,0xc1,0xc3};
    const uint8_t fixtureSize[]={0xb9,0x90,0,0,0};
    const uint8_t writeHeader[]={0xba,1,0,0,0,0xff,0x15};
    if(!Resolve(engine,api.construct,"??0eCLightStreaks_PS@@QEAA@XZ")||
        !Resolve(engine,api.destroy,"??1eCLightStreaks_PS@@UEAA@XZ")||
        !Resolve(engine,api.setMesh,"?SetMesh@eCLightStreaks_PS@@QEAAXAEBVbCMeshResourceString@@@Z")||
        !Resolve(engine,api.setLength,"?SetMaxLenght@eCLightStreaks_PS@@QEAAXAEBM@Z")||
        !Resolve(engine,api.write,"?OnWrite@eCLightStreaks_PS@@UEAA_NAEAVbCOStream@@@Z")||
        !Resolve(engine,api.boundary,"?GetBoundary@eCLightStreaks_PS@@UEAAXAEAVbCBox@@_N@Z")||
        !Resolve(engine,api.resource,"?GetResource@eCResource2@@CAPEAV1@W4eEResourceType@@AEBVbCString@@@Z")||
        !Resolve(base,api.stringConstruct,"??0bCString@@QEAA@PEBD@Z")||
        !Resolve(engine,api.table,"??_7eCLightStreaks_PS@@6B@")||
        !NativeBytes(image+0x5c4a96,fixtureSize)||!NativeBytes(image+0x5c1bf6,writeHeader)||
        !NativeBytes(image+0x5c1b2a,meshNotify)||!NativeBytes(image+0x5c2db1,lookup)||
        !NativeBytes(image+0x5c2df9,resourceGate)||!NativeBytes(image+0x5c2e42,polyRebuild)||
        api.table[0xb8/8]!=image+0x2a8abc||api.table[0x240/8]!=reinterpret_cast<const void*>(api.boundary))return false;
    const auto meshTable=static_cast<const void* const*>(mesh.resourceTable);
    return meshTable[0x108/8]==image+0x801f0&&NativeBytes(image+0x801f0,returnsSelf);
}

struct LightStreaksStream {
    using WriteFn=unsigned long (*)(LightStreaksStream*,const uint8_t*,unsigned long);
    const WriteFn* table;
    std::vector<uint8_t> data;
    bool overflow=false;

    static unsigned long Write(LightStreaksStream* stream,const uint8_t* data,unsigned long size) {
        if(size>1024*1024-stream->data.size()) {
            stream->overflow=true;
            return 0;
        }
        if(size)stream->data.insert(stream->data.end(),data,data+size);
        return size;
    }
};

uint64_t LightStreaksHash(const void* data,size_t size) {
    const auto* bytes=static_cast<const uint8_t*>(data);
    uint64_t hash=14695981039346656037ull;
    for(size_t i=0;i<size;++i)hash=(hash^bytes[i])*1099511628211ull;
    return hash;
}

bool LightStreaksTailGrowsArray(uint32_t pointsBeforeTail) {
    uint32_t capacity=0;
    while(capacity<pointsBeforeTail)
        capacity+=1+(std::min)(1024u,(std::max)(4u,capacity/8));
    return capacity==pointsBeforeTail;
}

bool ReadLightStreaksSnapshot(const LightStreaksApi& api,void* fixture,const MeshBoundsApi& mesh,
    const void* resource,uint32_t before,float length,char (&json)[kStreakSnapshot]) {
    const LightStreaksStream::WriteFn table[]={nullptr,LightStreaksStream::Write};
    LightStreaksStream stream{table,{}};
    if(!api.write(fixture,&stream)||stream.overflow||stream.data.size()<30||stream.data[0]!=1||stream.data[1])return false;
    const auto* bytes=stream.data.data();
    const size_t end=stream.data.size()-24;
    uint32_t polygons=0;
    memcpy(&polygons,bytes+2,sizeof(polygons));
    if(polygons>(end-6)/29)return false;
    std::vector<uint64_t> records;
    std::vector<uint64_t> pointSets;
    std::vector<uint64_t> originalRecords;
    records.reserve(polygons);
    pointSets.reserve(polygons);
    originalRecords.reserve(polygons);
    float vertexBox[6]={INFINITY,INFINITY,INFINITY,-INFINITY,-INFINITY,-INFINITY};
    size_t offset=6,vertices=0,finiteVertices=0,tailGrowths=0,tailMismatches=0,growingTailMismatches=0;
    for(uint32_t i=0;i<polygons;++i) {
        const auto start=offset;
        if(end-offset<29||bytes[offset+24]!=1)return false;
        uint32_t points=0;
        memcpy(&points,bytes+offset+25,sizeof(points));
        offset+=29;
        if(points>(end-offset)/12)return false;
        if(points) {
            const size_t tail=offset+12ull*(points-1);
            const bool grows=LightStreaksTailGrowsArray(points-1);
            const bool mismatch=memcmp(bytes+offset,bytes+tail,12)!=0;
            tailGrowths+=grows;
            tailMismatches+=mismatch;
            growingTailMismatches+=grows&&mismatch;
            originalRecords.push_back(LightStreaksHash(bytes+start,tail-start));
        }
        std::vector<uint64_t> pointHashes;
        pointHashes.reserve(points);
        for(uint32_t j=0;j<points;++j) {
            float point[3];
            memcpy(point,bytes+offset,sizeof(point));
            if(std::isfinite(point[0])&&std::isfinite(point[1])&&std::isfinite(point[2])) {
                ++finiteVertices;
                for(int axis=0;axis<3;++axis) {
                    vertexBox[axis]=(std::min)(vertexBox[axis],point[axis]);
                    vertexBox[axis+3]=(std::max)(vertexBox[axis+3],point[axis]);
                }
            }
            pointHashes.push_back(LightStreaksHash(bytes+offset,sizeof(point)));
            offset+=sizeof(point);
        }
        std::sort(pointHashes.begin(),pointHashes.end());
        pointSets.push_back(LightStreaksHash(pointHashes.data(),pointHashes.size()*sizeof(uint64_t)));
        records.push_back(LightStreaksHash(bytes+start,offset-start));
        vertices+=points;
    }
    float box[6],other[6];
    api.boundary(fixture,box,false);
    api.boundary(fixture,other,true);
    if(offset!=end||memcmp(box,other,sizeof(box))||memcmp(box,bytes+end,sizeof(box)))return false;
    std::sort(records.begin(),records.end());
    std::sort(pointSets.begin(),pointSets.end());
    std::sort(originalRecords.begin(),originalRecords.end());
    char cached[80],resourceBox[80],vertexBoxJson[80]="null";
    MeshBoxJson(box,cached);
    MeshBoxJson(mesh.resourceBox(resource),resourceBox);
    if(finiteVertices)MeshBoxJson(vertexBox,vertexBoxJson);
    snprintf(json,sizeof(json),"{\"before_state\":%u,\"state\":%u,\"length\":%.9g,\"resource\":%s,\"cached\":%s,"
        "\"polygons\":%u,\"vertices\":%zu,\"bytes\":%zu,\"vertex_box\":%s,"
        "\"wire\":\"%016llx\",\"polygon_wire\":\"%016llx\",\"polygon_records\":\"%016llx\",\"polygon_points\":\"%016llx\","
        "\"without_tails\":\"%016llx\",\"nonfinite_vertices\":%zu,\"tail_growths\":%zu,\"tail_mismatches\":%zu,"
        "\"growing_tail_mismatches\":%zu}",
        before,mesh.state(resource),length,resourceBox,cached,polygons,vertices,stream.data.size(),vertexBoxJson,
        LightStreaksHash(bytes,stream.data.size()),LightStreaksHash(bytes,end),
        LightStreaksHash(records.data(),records.size()*sizeof(uint64_t)),
        LightStreaksHash(pointSets.data(),pointSets.size()*sizeof(uint64_t)),
        LightStreaksHash(originalRecords.data(),originalRecords.size()*sizeof(uint64_t)),
        vertices-finiteVertices,tailGrowths,tailMismatches,growingTailMismatches);
    return true;
}

void ProbeLightStreaks(int count,char* reply) {
    char world[64];
    if(count||!WorldName(world,sizeof(world))||strcmp(world,"Testlevel_Plane")) {
        Error(reply,"usage: light-streaks-bounds in Testlevel_Plane");
        return;
    }
    MeshBoundsApi mesh{};
    LightStreaksApi api{};
    if(!MeshBoundsInit(mesh,false)||!LightStreaksInit(api,mesh)) {
        Error(reply,"unsupported LightStreaks API");
        return;
    }
    constexpr const char* names[]={kStreakWindowMesh,kStreakCrateMesh};
    struct MeshName {void* value=nullptr;};
    MeshName meshes[2];
    for(size_t i=0;i<2;++i)api.stringConstruct(&meshes[i],names[i]);
    alignas(16) uint8_t fixture[0x90]{};
    api.construct(fixture);
    const void* const* fixtureTable=nullptr;
    memcpy(&fixtureTable,fixture,sizeof(fixtureTable));
    float length=1800.f;
    auto capture=[&](size_t index,bool rebuild,char (&json)[kStreakSnapshot]) {
        const auto* resource=api.resource(2,&meshes[index]);
        // The native rebuild dereferences its lookup result even when it is null.
        if(!resource||*static_cast<const void* const*>(resource)!=mesh.resourceTable)return false;
        const auto before=mesh.state(resource);
        if(rebuild)api.setMesh(fixture,&meshes[index]);
        return ReadLightStreaksSnapshot(api,fixture,mesh,resource,before,length,json);
    };
    char initial[kStreakSnapshot],lengthOnly[kStreakSnapshot],replacement[kStreakSnapshot],
        restored[kStreakSnapshot],originalLength[kStreakSnapshot];
    bool ok=false;
    if(fixtureTable==api.table) {
        api.setLength(fixture,&length);
        if(capture(0,true,initial)) {
            length=37.f;
            api.setLength(fixture,&length);
            if(capture(0,false,lengthOnly)&&capture(1,true,replacement)&&capture(0,true,restored)) {
                length=1800.f;
                api.setLength(fixture,&length);
                ok=capture(0,true,originalLength);
            }
        }
    }
    api.destroy(fixture);
    for(auto& name:meshes)a.stringFree(&name);
    if(!ok) {Error(reply,"LightStreaks lookup or snapshot failed");return;}
    snprintf(reply,kReply,"{\"ok\":true,\"initial\":%s,\"length_only\":%s,\"replacement\":%s,"
        "\"original_mesh\":%s,\"original_length\":%s}",initial,lengthOnly,replacement,restored,originalLength);
}

void SpawnLightStreaksFixture(char args[][kArg],int count,char* reply) {
    SpawnNamedBoundsFixture(args,count,reply,kStreakFixtures,
        "usage: spawn-light-streaks-fixture window [x y z [yaw]] in Testlevel_Plane");
}

void ReadLightStreaksOwner(const LightStreaksApi& api,const MeshBoundsApi& mesh,void* entity,
    void* fixture,char (&json)[480]) {
    float callbackBox[6];
    api.boundary(fixture,callbackBox,false);
    char callback[80],local[80],node[80],tree[80];
    MeshBoxJson(callbackBox,callback);
    MeshBoxJson(mesh.localBox(entity),local);
    MeshBoxJson(mesh.worldBox(entity),node);
    MeshBoxJson(mesh.treeBox(entity),tree);
    snprintf(json,sizeof(json),"{\"callback\":%s,\"local\":%s,\"world_node\":%s,\"world_tree\":%s}",
        callback,local,node,tree);
}

void ProbeLightStreaksOwner(char args[][kArg],int count,char* reply) {
    char world[64];
    if(count!=1||!WorldName(world,sizeof(world))||strcmp(world,"Testlevel_Plane")) {
        Error(reply,"usage: light-streaks-owner-bounds <fixture GUID> in Testlevel_Plane");
        return;
    }
    MeshBoundsApi mesh{};
    LightStreaksApi api{};
    MeshRefreshApi refresh{};
    TemplateCreatorId creatorId{};
    TemplateEntityFlags flags{};
    if(!MeshBoundsInit(mesh,false)||!LightStreaksInit(api,mesh)||!MeshRefreshInit(refresh)||
        !ResolveTemplateCreatorId(creatorId)||!ResolveTemplateFlags(flags)) {
        Error(reply,"unsupported LightStreaks owner API");
        return;
    }
    const auto* image=reinterpret_cast<const uint8_t*>(GetModuleHandleA("Engine.dll"));
    const uint8_t typeId[]={0xb8,0x4d,0,0,0,0xc3};
    const uint8_t dispatch[]={0xff,0x90,0xc0,0x01,0,0,0x48,0x83,0x7b,0x10,0,0x74};
    if(!NativeBytes(image+0x5c1f50,typeId)||!NativeBytes(image+0x5c2e7c,dispatch)) {
        Error(reply,"unsupported LightStreaks owner dispatch");
        return;
    }
    void* entity=FindEntity(args[0],reply,true);
    if(!entity)return;
    if(!MatchesTemporaryBoundsFixture(entity,kStreakFixtures[0],creatorId,flags)||
        refresh.setCount(entity)!=2||MeshFixtureLink(entity,0x20)) {
        Error(reply,"expected a temporary LightStreaks window leaf");
        return;
    }
    void* fixture=const_cast<void*>(mesh.property(entity,77));
    const void* light=mesh.property(entity,61);
    if(!fixture||*static_cast<const void* const*>(fixture)!=api.table||MeshFixtureLink(fixture,0x10)!=entity||
        !light||*static_cast<const void* const*>(light)!=refresh.illuminationTable) {
        Error(reply,"unexpected LightStreaks property sets");
        return;
    }
    auto* fixtureBytes=static_cast<const uint8_t*>(fixture);
    const auto* currentMesh=a.stringText(fixtureBytes+0x20);
    const float originalLength=*reinterpret_cast<const float*>(fixtureBytes+0x28);
    if(!std::isfinite(originalLength)) {
        Error(reply,"nonfinite initial LightStreaks length");
        return;
    }
    constexpr char spawnedMesh[]="Obj_Streak_Window_Curch_01.xmsh";
    const size_t meshSize=currentMesh?strnlen_s(currentMesh,512):0;
    const size_t suffixSize=sizeof(spawnedMesh)-1;
    const bool hasTemplateMesh=meshSize>=suffixSize&&meshSize<512&&
        !_stricmp(currentMesh+meshSize-suffixSize,spawnedMesh);
    void* crate=nullptr;
    api.stringConstruct(&crate,kStreakCrateMesh);
    const void* resource=api.resource(2,&crate);
    if(!resource||*static_cast<const void* const*>(resource)!=mesh.resourceTable) {
        a.stringFree(&crate);
        Error(reply,"LightStreaks replacement resource unavailable");
        return;
    }
    char entry[480],lengthOnly[480],rebuild[480],explicitRefresh[480],matrix[192],resourceBox[80];
    const float length=37.f;
    ReadLightStreaksOwner(api,mesh,entity,fixture,entry);
    api.setLength(fixture,&length);
    ReadLightStreaksOwner(api,mesh,entity,fixture,lengthOnly);
    api.setMesh(fixture,&crate);
    a.stringFree(&crate);
    ReadLightStreaksOwner(api,mesh,entity,fixture,rebuild);
    refresh.update(entity);
    ReadLightStreaksOwner(api,mesh,entity,fixture,explicitRefresh);
    MeshFixtureWords<16>(refresh.worldMatrix(entity),matrix);
    MeshBoxJson(mesh.resourceBox(resource),resourceBox);
    snprintf(reply,kReply,"{\"ok\":true,\"parent\":%s,\"initial_template_mesh\":%s,\"initial_length\":%.9g,"
        "\"length\":37,\"state\":%u,\"matrix\":%s,\"resource\":%s,"
        "\"entry\":%s,\"length_only\":%s,\"rebuild\":%s,\"explicit_refresh\":%s}",
        MeshFixtureLink(entity,0x10)?"true":"false",hasTemplateMesh?"true":"false",originalLength,
        mesh.state(resource),matrix,resourceBox,
        entry,lengthOnly,rebuild,explicitRefresh);
}
