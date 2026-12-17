#pragma once

constexpr char kEditDoor[]="{0A948F4B-51E8-42EB-9CE5-2A4ABD73B047}";
constexpr char kEditGate[]="{80E5A764-518F-4E99-A3CB-1387CA403FCA}";

struct NavPathEditFixture {
    const char* path;
    const char* zones[2];
    uint32_t points[6],matrix[16],radii[2],editedX;
};

constexpr NavPathEditFixture kTestlevelPath={
    "{F2389BA6-9207-421A-92B4-8F3E5DBBC528}",
    {"{2E05EF62-4BF3-4F32-9359-7B6DDE63568A}","{16B31A17-A72D-466E-AA0E-B58A2F23018D}"},
    {1133910499,956301312,3295590226,1102229920,0,3268573824},
    {3211885341,0,1051326945,0,0,1065353216,0,0,3198810593,0,3211885341,0,
     3255648904,3103784960,3306823930,1065353216},
    {1114636286,1114636286},1134729699,
};
constexpr NavPathEditFixture kMonasteryPath={
    "{C329296A-0702-4CA2-B840-0EAF23EF72F9}",
    {"{6E15AAB4-C457-4D24-B07C-73DC589F8472}","{588BF865-36F9-4529-802C-CFA8E380081C}"},
    {1127177032,994050048,1114737152,3273233048,981467136,3261842432},
    {3211885341,0,1051326945,0,0,1065353216,0,0,3198810593,0,3211885341,0,
     1170599115,1178866705,1185693870,1065353216},
    {1114636286,1103102070},1128815432,
};
constexpr NavPathEditFixture kMonasteryExclusionPath={
    "{485950EF-893E-48EC-AE58-A694EF510EE3}",
    {"{9D9AE8DE-5228-4F02-83B1-CC0A9901B6BC}","{3002467E-676F-4F14-99B6-0A87C7ADD9AB}"},
    {3257054912,3137339392,1122550528,1111382400,3219955712,3272390016},
    {3211885341,0,1051326947,0,0,1065353216,0,0,3198810595,0,3211885341,0,
     1171184652,1179090710,1188643846,1065353216},
    {1118175247,1119092783},3246054144,
};

template<class T> struct NavPathValues {
    void* vtable;
    T* data;
    int count,capacity;
};
struct NavPathStretch { Vec3 start,end; };
static_assert(sizeof(NavPathStretch)==24);

struct NavPathEditApi {
    NavPathValues<Vec3>* (*points)(void*);
    const NavPathValues<float>* (*radii)(const void*);
    const void* (*geometry)(const void*);
    const float* (*matrix)(const void*);
    void* (*tester)(void*);
    int (*test)(void*,const void*,uint8_t*,uint8_t*);
    bool (*cross)(void*,const NavPathStretch*,float*,void*,bool);
};

bool NavPathEditInit(NavPathEditApi& api) {
    const auto game=GetModuleHandleA("Game.dll"),engine=GetModuleHandleA("Engine.dll");
    const uint8_t pointCode[]={0x48,0x8d,0x41,0x20,0xc3};
    const uint8_t radiusCode[]={0x48,0x8d,0x41,0x38,0xc3};
    const uint8_t geometryCode[]={0xf6,0x41,0x18,0x10,0x75,0x05,0x48,0x8b,0x41,0x10,0xc3};
    const uint8_t matrixCode[]={0x48,0x8d,0x41,0x60,0xc3};
    const uint8_t testerCode[]={0x48,0x8b,0x81,0xa8,0x02,0,0,0xc3};
    const uint8_t testCode[]={0x48,0x89,0x5c,0x24,0x10,0x48,0x89,0x6c,0x24,0x18,0x48,0x89,0x7c,0x24,0x20,0x41,0x56,0x48,0x83,0xec,0x50};
    const uint8_t crossCode[]={0x48,0x8b,0xc4,0x48,0x89,0x58,0x10,0x4c,0x89,0x40,0x18,0x55,0x56,0x57};
    return g_versionOk&&
        Resolve(game,api.points,"?AccessPoint@gCNavPath_PS@@QEAAAEAV?$bTValArray@VbCVector@@@@XZ")&&
        Resolve(game,api.radii,"?GetRadius@gCNavPath_PS@@QEBAAEBV?$bTValArray@M@@XZ")&&
        Resolve(engine,api.geometry,"?GetGeometryEntity@eCEntityPropertySet@@QEBAPEBVeCGeometryEntity@@XZ")&&
        Resolve(engine,api.matrix,"?GetWorldMatrix@eCGeometryEntity@@QEBAAEBVbCMatrix@@XZ")&&
        Resolve(game,api.tester,"?GetNavigationMapTester@gCNavigationAdmin@@QEAAPEAVgCNavigationMapTester@@XZ")&&
        Resolve(game,api.test,"?TestNavPath@gCNavigationMapTester@@QEAA?AW4gENavTestResult@@AEBVgCNavPath_PS@@PEAVbCPropertyID@@1@Z")&&
        Resolve(game,api.cross,"?IntersectsStretch@gCNavZone_PS@@QEAA_NAEBVbCStretch@@AEAMPEAVgCNavigation_PS@@_N@Z")&&
        NativeBytes(api.points,pointCode)&&NativeBytes(api.radii,radiusCode)&&
        NativeBytes(api.geometry,geometryCode)&&NativeBytes(api.matrix,matrixCode)&&
        NativeBytes(api.tester,testerCode)&&NativeBytes(api.test,testCode)&&NativeBytes(api.cross,crossCode);
}

struct NavPathTestResult {
    int code;
    alignas(4) uint8_t zones[2][20];
};

void* FindPathFixtureEntity(const char* guid,char* reply) {
    void* entity=FindEntity(guid,reply,true);
    if(!entity)return nullptr;
    const uint8_t* id=EntityId(entity);
    const uint8_t metadata[4]{};
    if(!id||memcmp(id+16,metadata,sizeof(metadata))) {
        Error(reply,"NavPath fixture entity has a different full ID");
        return nullptr;
    }
    return entity;
}

void TestEditedPoint(const NavPathEditApi& api,void* tester,void* path,Vec3* points,uint32_t editedX,
                     NavPathTestResult& output) {
    const float original=points[0].x;
    __try {
        memcpy(&points[0].x,&editedX,sizeof(float));
        output.code=api.test(tester,path,output.zones[0],output.zones[1]);
    } __finally {
        points[0].x=original;
    }
}

void TestPathEdit(const NavProbeApi& nav,const NavPathEditApi& api,
                  const NavPathEditFixture& fixture,char* reply) {
    void* entity=FindPathFixtureEntity(fixture.path,reply);
    if(!entity)return;
    void* path=nav.property(entity,10);
    void* admin=nav.admin();
    void* tester=admin?api.tester(admin):nullptr;
    if(!path||!tester){Error(reply,"NavPath or native tester unavailable");return;}
    auto* points=api.points(path);
    const auto* radii=api.radii(path);
    const void* geometry=api.geometry(path);
    if(!points->data||!radii->data||points->count!=2||radii->count!=2||!geometry||
        memcmp(points->data,fixture.points,sizeof(fixture.points))||
        memcmp(radii->data,fixture.radii,sizeof(fixture.radii))||
        memcmp(api.matrix(geometry),fixture.matrix,sizeof(fixture.matrix))) {
        Error(reply,"NavPath differs from the offline preview");
        return;
    }
    char doorEvidence[64]{};
    if(&fixture!=&kTestlevelPath) {
        NavDoorApi door{};
        if(!NavDoorInit(door)){Error(reply,"World Door APIs unavailable");return;}
        NavDoorOwnerScan scan{nav,door,EntityId(entity),entity};
        a.enumEntities(a.currentWorld(),CollectNavDoorOwners,&scan,2);
        if(!scan.scanned||scan.missingIdentity||!scan.owners.empty()||door.pathDoor(path)) {
            Error(reply,"World fixture has a Door binding or the scan is incomplete");
            return;
        }
        snprintf(doorEvidence,sizeof(doorEvidence),",\"door_sets_scanned\":%u",scan.scanned);
    }
    NavPathTestResult stock{},edited{},restored{};
    stock.code=api.test(tester,path,stock.zones[0],stock.zones[1]);
    TestEditedPoint(api,tester,path,points->data,fixture.editedX,edited);
    restored.code=api.test(tester,path,restored.zones[0],restored.zones[1]);
    char zones[3][2][96];
    const NavPathTestResult* results[]={&stock,&edited,&restored};
    for(int run=0;run<3;++run)
        for(int side=0;side<2;++side)NavDoorIdJson(results[run]->zones[side],zones[run][side]);
    snprintf(reply,kReply,"{\"ok\":true,\"stock\":%d,\"edited\":%d,\"restored\":%d,"
        "\"stock_zones\":[%s,%s],\"edited_zones\":[%s,%s],\"restored_zones\":[%s,%s],\"restored_point\":%s%s}",
        stock.code,edited.code,restored.code,zones[0][0],zones[0][1],zones[1][0],zones[1][1],
        zones[2][0],zones[2][1],memcmp(points->data,fixture.points,sizeof(fixture.points))?"false":"true",doorEvidence);
}

void ReadLoadedPath(const NavProbeApi& nav,const NavPathEditApi& api,
                    const NavPathEditFixture& fixture,char* reply) {
    void* entity=FindPathFixtureEntity(fixture.path,reply);
    if(!entity)return;
    void* path=nav.property(entity,10);
    void* admin=nav.admin();
    if(!path||!admin){Error(reply,"NavPath or navigation admin unavailable");return;}

    const auto game=GetModuleHandleA("Game.dll");
    bool (*compiled)(void*)=nullptr;
    unsigned long (*network)(void*)=nullptr;
    const uint8_t compiledCode[]={0x0f,0xb6,0x81,0xdc,0x01,0,0,0xc3};
    const uint8_t networkCode[]={0x8b,0x81,0x28,0x01,0,0,0xc3};
    if(!Resolve(game,compiled,"?IsRunningWithCompiledData@gCNavigationMap@@QEAA_NXZ")||
        !Resolve(game,network,"?GetNetIndex@gCNavPath_PS@@QEAAKXZ")||
        !NativeBytes(compiled,compiledCode)||!NativeBytes(network,networkCode)) {
        Error(reply,"loaded NavPath getters unavailable");
        return;
    }
    const auto* points=api.points(path);
    const auto* radii=api.radii(path);
    const void* geometry=api.geometry(path);
    if(!points->data||!radii->data||points->count!=2||radii->count!=2||!geometry||
        memcmp(radii->data,fixture.radii,sizeof(fixture.radii))||
        memcmp(api.matrix(geometry),fixture.matrix,sizeof(fixture.matrix))) {
        Error(reply,"loaded NavPath differs from the fixture shape");
        return;
    }
    using VectorGetter=const Vec3* (*)(const void*);
    const char* names[]={
        "?GetZoneAIntersectionCenter@gCNavPath_PS@@QEBAAEBVbCVector@@XZ",
        "?GetZoneAIntersectionMargin1@gCNavPath_PS@@QEBAAEBVbCVector@@XZ",
        "?GetZoneAIntersectionMargin2@gCNavPath_PS@@QEBAAEBVbCVector@@XZ",
        "?GetZoneBIntersectionCenter@gCNavPath_PS@@QEBAAEBVbCVector@@XZ",
        "?GetZoneBIntersectionMargin1@gCNavPath_PS@@QEBAAEBVbCVector@@XZ",
        "?GetZoneBIntersectionMargin2@gCNavPath_PS@@QEBAAEBVbCVector@@XZ",
    };
    const uint8_t offsets[]={0x90,0x78,0x84,0xb4,0x9c,0xa8};
    uint32_t vectors[6][3]{};
    for(int i=0;i<6;++i) {
        VectorGetter getter=nullptr;
        const uint8_t shortCode[]={0x48,0x8d,0x41,offsets[i],0xc3};
        const uint8_t longCode[]={0x48,0x8d,0x81,offsets[i],0,0,0,0xc3};
        if(!Resolve(game,getter,names[i])||
            !(offsets[i]<0x80?NativeBytes(getter,shortCode):NativeBytes(getter,longCode))) {
            Error(reply,"loaded NavPath vector getter differs from Rev.2045");
            return;
        }
        memcpy(vectors[i],getter(path),sizeof(vectors[i]));
    }
    uint32_t pointBits[2][3]{};
    memcpy(pointBits,points->data,sizeof(pointBits));
    // NavProbeInit pins the GetZone call's adjustment to the embedded map.
    const bool fromCache=compiled(static_cast<uint8_t*>(admin)+0xb8);
    snprintf(reply,kReply,"{\"ok\":true,\"compiled\":%s,\"network\":%lu,"
        "\"points\":[[%u,%u,%u],[%u,%u,%u]],\"intersections\":["
        "[[%u,%u,%u],[%u,%u,%u],[%u,%u,%u]],[[%u,%u,%u],[%u,%u,%u],[%u,%u,%u]]]}",
        fromCache?"true":"false",network(path),
        pointBits[0][0],pointBits[0][1],pointBits[0][2],pointBits[1][0],pointBits[1][1],pointBits[1][2],
        vectors[0][0],vectors[0][1],vectors[0][2],vectors[1][0],vectors[1][1],vectors[1][2],
        vectors[2][0],vectors[2][1],vectors[2][2],vectors[3][0],vectors[3][1],vectors[3][2],
        vectors[4][0],vectors[4][1],vectors[4][2],vectors[5][0],vectors[5][1],vectors[5][2]);
}

void ReadTestlevelPathDoor(const NavProbeApi& nav,bool gate,char* reply) {
    NavDoorApi door{};
    NavDoorProjection project{};
    const auto game=GetModuleHandleA("Game.dll"),engine=GetModuleHandleA("Engine.dll");
    const uint8_t* (*interactionArea)(const void*)=nullptr;
    const float* (*worldBox)(const void*)=nullptr;
    const void* (*parentOf)(const void*)=nullptr;
    const uint8_t interactionIdCode[]={0x48,0x81,0xc1,0xe8,0x01,0,0,0x48,0xff,0x25,0xfa,0x04,0x20,0};
    const uint8_t interactionWriteCode[]={0x41,0x88,0x86,0xf8,0x01,0,0};
    const uint8_t worldBoxCode[]={0x48,0x8d,0x81,0x80,0x01,0,0,0xc3};
    const uint8_t parentCode[]={0x48,0x8b,0x41,0x10,0xc3};
    if(!NavDoorInit(door)||!InitNavDoorProjection(project)||
        !Resolve(game,interactionArea,"?GetNavigationZoneID@gCInteraction_PS@@QEBAAEBVbCPropertyID@@XZ")||
        !Resolve(engine,worldBox,"?GetWorldNodeBoundary@eCDynamicEntity@@UEBAAEBVbCBox@@XZ")||
        !Resolve(engine,parentOf,"?GetParent@eCNode@@QEBAPEBV1@XZ")||
        !NativeBytes(interactionArea,interactionIdCode)||!NativeBytes(worldBox,worldBoxCode)||
        !NativeBytes(parentOf,parentCode)||!NativeBytes(reinterpret_cast<const uint8_t*>(game)+0x90cf22,interactionWriteCode)) {
        Error(reply,"Testlevel door API/build unavailable");
        return;
    }
    void* entity=FindEntity(gate?kEditGate:kEditDoor,reply,true);
    if(!entity)return;
    void* path=FindPathFixtureEntity(kTestlevelPath.path,reply);
    if(!path)return;
    void* doorSet=nav.property(entity,57);
    void* pathSet=nav.property(path,10);
    const auto* interaction=static_cast<const uint8_t*>(nav.property(entity,40));
    const void* helper=nav.property(entity,12);
    const bool expectedPeers=gate?(helper&&!interaction):(interaction&&!helper);
    const void* geometry=doorSet?door.ownerGeometry(doorSet):nullptr;
    void* admin=nav.admin();
    void* world=a.currentWorld();
    if(!doorSet||!pathSet||!geometry||!admin||!world||!expectedPeers||
        (*static_cast<const uintptr_t* const*>(geometry))[0x260/sizeof(uintptr_t)]!=reinterpret_cast<uintptr_t>(worldBox)) {
        Error(reply,"Testlevel fixture door or path differs from the reviewed owner profile");
        return;
    }
    if(helper) {
        char marker[96];
        NavDoorIdJson(door.proxyId(door.first(helper)),marker);
        if(strcmp(marker,"null")){Error(reply,"Testlevel fixture has a NavHelper marker");return;}
    }
    const void* parent=parentOf(geometry);
    const bool parentMarker=parent&&nav.property(parent,49)&&!nav.property(parent,40);
    if(parentMarker){Error(reply,"Testlevel fixture has a parent NavOffset marker");return;}
    // The door pass uses the world node box center with the owner's Y.
    const float* box=worldBox(geometry);
    const Vec3 point{(box[3]+box[0])*0.5f,door.position(geometry)->y,(box[5]+box[2])*0.5f};
    NavDoorMarkerQuery query;
    if(!QueryNavDoorMarker(nav,admin,point,query,reply))return;
    NavDoorSegment projected,stored;
    const auto* fields=static_cast<const uint8_t*>(pathSet)+0x110;
    memcpy(&stored,fields,sizeof(stored));
    const bool onPath=project(pathSet,&point,&projected.index,&projected.factor);
    if(memcmp(&stored,fields,sizeof(stored))){Error(reply,"door segment changed during projection");return;}
    NavDoorOwnerScan scan{nav,door,EntityId(path),path};
    a.enumEntities(world,CollectNavDoorOwners,&scan,2);
    if(scan.missingIdentity){Error(reply,"a fixture path owner has no identity");return;}
    void* pathProxy=door.doorPath(doorSet);
    void* resolved=door.entity(pathProxy);
    void* reverse=door.pathDoor(pathSet);
    char ownerId[96],pathId[96],cachedId[96],doorPathId[96],queryId[96],resolvedId[96],reverseId[96];
    NavDoorIdJson(EntityId(entity),ownerId);
    NavDoorIdJson(EntityId(path),pathId);
    NavDoorIdJson(interaction?interactionArea(interaction):nullptr,cachedId);
    NavDoorIdJson(door.proxyId(pathProxy),doorPathId);
    NavDoorIdJson(query.area.id,queryId);
    NavDoorIdJson(resolved?EntityId(resolved):nullptr,resolvedId);
    NavDoorIdJson(reverse?EntityId(reverse):nullptr,reverseId);
    snprintf(reply,kReply,"{\"ok\":true,\"door\":%s,\"fixture_path\":%s,\"interaction_area\":%s,"
        "\"interaction_is_path\":%s,\"door_path\":%s,\"resolved_path\":%s,\"reciprocal_door\":%s,"
        "\"bounds_point\":%s,\"bounds_area\":%s,\"bounds_is_path\":%s,\"bounds_on_path\":%s,"
        "\"path_owner_count\":%zu,\"door_sets_scanned\":%u,\"all_owner_path_ids_exact\":%s,"
        "\"stored\":{\"segment\":%d,\"factor_bits\":%u,\"current_factor_bits\":%u},"
        "\"projection\":{\"segment\":%d,\"factor_bits\":%u}}",
        ownerId,pathId,cachedId,interaction?(interaction[0x1f8]?"true":"false"):"null",doorPathId,resolvedId,reverseId,
        query.position,queryId,query.area.path?"true":"false",onPath?"true":"false",scan.owners.size(),
        scan.scanned,scan.allIdsExact?"true":"false",stored.index,NavDoorFactorBits(stored.factor),
        NavDoorFactorBits(stored.currentFactor),projected.index,NavDoorFactorBits(projected.factor));
}

bool NavPathVector(char args[][kArg],Vec3& result) {
    uint32_t words[3]{};
    for(int coordinate=0;coordinate<3;++coordinate) {
        char* end=nullptr;
        if(strlen(args[coordinate])!=8)return false;
        for(const char* digit=args[coordinate];*digit;++digit)
            if(!std::isxdigit(static_cast<unsigned char>(*digit)))return false;
        words[coordinate]=strtoul(args[coordinate],&end,16);
        if(!end||*end)return false;
    }
    memcpy(&result,words,sizeof(words));
    return std::isfinite(result.x)&&std::isfinite(result.y)&&std::isfinite(result.z);
}

bool IsFixtureZone(const NavPathEditFixture& fixture,const char* guid) {
    return !_stricmp(guid,fixture.zones[0])||!_stricmp(guid,fixture.zones[1]);
}

void TestPathCrossing(const NavProbeApi& nav,const NavPathEditApi& api,const NavPathEditFixture& fixture,
                      char args[][kArg],char* reply) {
    if(!IsFixtureZone(fixture,args[1])) {
        Error(reply,"crossing needs a reviewed preview zone");
        return;
    }
    NavPathStretch stretch{};
    if(!NavPathVector(args+2,stretch.start)||!NavPathVector(args+5,stretch.end)){
        Error(reply,"crossing needs six finite float words in hexadecimal");
        return;
    }
    void* entity=FindPathFixtureEntity(args[1],reply);
    if(!entity)return;
    void* zone=nav.property(entity,8);
    if(!zone){Error(reply,"preview NavZone unavailable");return;}
    float distance=0.f;
    const bool hit=api.cross(zone,&stretch,&distance,nullptr,true);
    uint32_t word;
    memcpy(&word,&distance,sizeof(word));
    snprintf(reply,kReply,"{\"ok\":true,\"hit\":%s,\"distance_bits\":%u}",hit?"true":"false",word);
}

void ProbeNavPathEdit(char args[][kArg],int count,char* reply) {
    char world[64]{};
    const bool haveWorld=WorldName(world,sizeof(world));
    if(count==1&&!strcmp(args[0],"start")) {
        const auto module=GetModuleHandleA("test_start.dll");
        bool (*arm)(bool)=nullptr;
        if(!g_versionOk||!haveWorld||_stricmp(world,"G3_Startup")||
            !Resolve(module,arm,"RisenTestArm")||!arm(true)) {
            Error(reply,"Testlevel start requires the test-start module and startup menu");
            return;
        }
        StartNavTest(reply);
        if(!strstr(reply,"\"new_game_posted\":true"))arm(false);
        return;
    }
    if(!haveWorld||a.dialog()) {
        Error(reply,"nav-path-edit needs a loaded fixture world with no dialog camera");
        return;
    }
    const NavPathEditFixture* fixture=nullptr;
    if(!_stricmp(world,"Testlevel"))fixture=&kTestlevelPath;
    if(!_stricmp(world,"World")) {
        if(count==2) {
            if(!strcmp(args[0],"monastery"))fixture=&kMonasteryPath;
            if(!strcmp(args[0],"monastery-exclusion"))fixture=&kMonasteryExclusionPath;
            if(fixture){++args;--count;}
        } else if(count==8&&!strcmp(args[0],"crossing")) {
            if(IsFixtureZone(kMonasteryPath,args[1]))fixture=&kMonasteryPath;
            if(IsFixtureZone(kMonasteryExclusionPath,args[1]))fixture=&kMonasteryExclusionPath;
        }
    }
    if(!fixture){Error(reply,"nav-path-edit needs Testlevel or a World Monastery fixture");return;}
    NavProbeApi nav{};
    NavPathEditApi edit{};
    if(!g_idSlot||!NavProbeInit(nav)||!NavPathEditInit(edit)){
        Error(reply,"nav-path-edit API/build unavailable");
        return;
    }
    if(count==1&&!strcmp(args[0],"test"))TestPathEdit(nav,edit,*fixture,reply);
    else if(count==1&&!strcmp(args[0],"loaded"))ReadLoadedPath(nav,edit,*fixture,reply);
    else if(count==8&&!strcmp(args[0],"crossing"))TestPathCrossing(nav,edit,*fixture,args,reply);
    else if(fixture==&kTestlevelPath&&count==1&&!strcmp(args[0],"door"))ReadTestlevelPathDoor(nav,false,reply);
    else if(fixture==&kTestlevelPath&&count==2&&!strcmp(args[0],"door")&&!strcmp(args[1],"gate"))
        ReadTestlevelPathDoor(nav,true,reply);
    else Error(reply,"usage: nav-path-edit [monastery|monastery-exclusion] test or loaded; crossing <zone> <six float words>; Testlevel also accepts start and door [gate]");
}
