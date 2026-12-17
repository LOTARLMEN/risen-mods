#pragma once

constexpr NamedBoundsFixture kAnchorBoundsFixtures[]={
    {"anchor","Anchor_Event","{ECBC1F37-85B1-48C4-8A3A-E5512621CF2B}"},
    {"point","FP_Pace","{4D3BA102-E5D8-43E8-83D0-B68141AE8D66}"},
};

void SpawnAnchorBoundsFixture(char args[][kArg],int count,char* reply) {
    SpawnNamedBoundsFixture(args,count,reply,kAnchorBoundsFixtures,
        "usage: spawn-anchor-fixture anchor|point [x y z [yaw]] in Testlevel_Plane");
}

struct AnchorBoundsApi {
    TemplateCreatorId creatorId;
    TemplateEntityFlags flags;
    bool (*attach)(void*,void*);
    const void* (*owner)(const void*);
    const void* (*points)(const void*);
    const void* (*anchorOf)(const void*);
    const float* (*position)(const void*);
    void (*box)(void*,float*,bool);
    const void* anchorTable;
    const void* pointTable;
};

bool AnchorBoundsInit(AnchorBoundsApi& api) {
    const auto game=GetModuleHandleA("Game.dll"),engine=GetModuleHandleA("Engine.dll");
    if(!g_versionOk||!game||!engine)return false;
    const auto image=reinterpret_cast<const uint8_t*>(game);
    const auto headers=reinterpret_cast<const IMAGE_NT_HEADERS*>(
        image+reinterpret_cast<const IMAGE_DOS_HEADER*>(image)->e_lfanew);
    if(headers->OptionalHeader.SizeOfImage!=0x1417000)return false;
    const uint8_t nodePrologue[]={0x48,0x89,0x5c,0x24,0x08,0x57,0x48,0x83,0xec,0x20,
        0x48,0x8b,0xda,0x48,0x8b,0xf9,0x48,0x85,0xd2};
    const uint8_t owner[]={0xf6,0x41,0x18,0x10,0x75,0x05,0x48,0x8b,0x41,0x10,0xc3};
    const uint8_t points[]={0x48,0x8d,0x41,0x38,0xc3};
    const uint8_t anchorOf[]={0x48,0x81,0xc1,0x98,0x01,0,0,0x48,0xff,0x25};
    const uint8_t position[]={0x48,0x8d,0x81,0x90,0,0,0,0xc3};
    const uint8_t countRead[]={0x39,0x5e,0x48};
    const uint8_t arrayRead[]={0x48,0x8b,0x4e,0x40,0x48,0x8b,0x0c,0x0f};
    return ResolveTemplateCreatorId(api.creatorId)&&ResolveTemplateFlags(api.flags)&&
        Resolve(engine,api.attach,"?AttachChild@eCNode@@QEAA_NPEAV1@@Z")&&NativeBytes(api.attach,nodePrologue)&&
        Resolve(engine,api.owner,"?GetGeometryEntity@eCEntityPropertySet@@QEAAPEAVeCGeometryEntity@@XZ")&&
        NativeBytes(api.owner,owner)&&
        Resolve(engine,api.position,"?GetWorldPosition@eCGeometryEntity@@QEBAAEBVbCVector@@XZ")&&
        NativeBytes(api.position,position)&&
        Resolve(game,api.points,"?GetInteractPoints@gCAnchor_PS@@QEBAAEBV?$bTValArray@PEAVgCInteraction_PS@@@@XZ")&&
        NativeBytes(api.points,points)&&
        Resolve(game,api.anchorOf,"?GetAnchorPoint@gCInteraction_PS@@QEBAPEAVeCEntity@@XZ")&&
        NativeBytes(api.anchorOf,anchorOf)&&
        Resolve(game,api.box,"?GetBoundary@gCAnchor_PS@@UEAAXAEAVbCBox@@_N@Z")&&
        Resolve(game,api.anchorTable,"??_7gCAnchor_PS@@6B@")&&
        Resolve(game,api.pointTable,"??_7gCInteraction_PS@@6B@")&&
        reinterpret_cast<const uint8_t*>(api.box)==image+0x7a66f0&&
        static_cast<const void* const*>(api.anchorTable)[0x240/8]==reinterpret_cast<const void*>(api.box)&&
        !memcmp(image+0x7a674d,countRead,sizeof(countRead))&&
        !memcmp(image+0x7a6760,arrayRead,sizeof(arrayRead));
}

bool CaptureAnchorBounds(const AnchorBoundsApi& api,const MeshBoundsApi& bounds,const MeshRefreshApi& refresh,
        void* anchor,const void* point,void* anchorSet,const void* pointSet,bool linked,char (&json)[800]) {
    const auto list=static_cast<const uint8_t*>(api.points(anchorSet));
    uint32_t count;
    memcpy(&count,list+0x10,sizeof(count));
    const auto entries=static_cast<const void* const*>(MeshFixtureLink(list,0x08));
    if(count!=static_cast<uint32_t>(linked)||(linked&&(!entries||entries[0]!=pointSet))||
        api.anchorOf(pointSet)!=(linked?anchor:nullptr))return false;
    float callback[6]{};
    api.box(anchorSet,callback,false);
    char local[80],node[80],tree[80],calculated[80],pointTree[80],position[40],matrix[192];
    MeshBoxJson(callback,calculated);
    MeshBoxJson(bounds.localBox(anchor),local);
    MeshBoxJson(bounds.worldBox(anchor),node);
    MeshBoxJson(bounds.treeBox(anchor),tree);
    MeshBoxJson(bounds.treeBox(point),pointTree);
    MeshFixtureWords<3>(api.position(point),position);
    MeshFixtureWords<16>(refresh.worldMatrix(anchor),matrix);
    snprintf(json,sizeof(json),
        "{\"members\":%u,\"callback\":%s,\"local\":%s,\"world_node\":%s,\"world_tree\":%s,"
        "\"matrix\":%s,\"point_position\":%s,\"point_tree\":%s}",
        count,calculated,local,node,tree,matrix,position,pointTree);
    return true;
}

void ProbeAnchorBounds(char args[][kArg],int count,char* reply) {
    char world[64]{};
    if(count!=2||!WorldName(world,sizeof(world))||strcmp(world,"Testlevel_Plane")) {
        Error(reply,"usage: anchor-bounds <anchor GUID> <point GUID> in Testlevel_Plane");return;
    }
    MeshBoundsApi bounds{};
    MeshRefreshApi refresh{};
    AnchorBoundsApi api{};
    if(!g_idSlot||!MeshBoundsInit(bounds,false)||!MeshRefreshInit(refresh)||!AnchorBoundsInit(api)) {
        Error(reply,"Anchor bounds API/build unavailable");return;
    }
    void* anchor=FindEntity(args[0],reply,true);
    if(!anchor)return;
    void* point=FindEntity(args[1],reply,true);
    if(!point)return;
    void* parent=const_cast<void*>(MeshFixtureLink(point,0x10));
    if(!MatchesTemporaryBoundsFixture(anchor,kAnchorBoundsFixtures[0],api.creatorId,api.flags)||
        !MatchesTemporaryBoundsFixture(point,kAnchorBoundsFixtures[1],api.creatorId,api.flags)||
        !parent||MeshFixtureLink(anchor,0x10)!=parent||MeshFixtureLink(anchor,0x20)||
        MeshFixtureLink(point,0x20)||refresh.setCount(anchor)!=1) {
        Error(reply,"expected a temporary empty Anchor_Event and an FP_Pace leaf under the same parent");return;
    }
    auto anchorSet=const_cast<void*>(bounds.property(anchor,65));
    const void* pointSet=bounds.property(point,40);
    if(!anchorSet||!pointSet||*static_cast<const void* const*>(anchorSet)!=api.anchorTable||
        *static_cast<const void* const*>(pointSet)!=api.pointTable||api.owner(anchorSet)!=anchor||
        api.owner(pointSet)!=point) {
        Error(reply,"unexpected Anchor or Interaction property set");return;
    }
    char before[800],attached[800],refreshed[800],detached[800],restored[800];
    if(!CaptureAnchorBounds(api,bounds,refresh,anchor,point,anchorSet,pointSet,false,before)) {
        Error(reply,"initial Anchor membership is not empty");return;
    }
    api.attach(anchor,point);
    const bool attachedOk=MeshFixtureLink(point,0x10)==anchor&&MeshFixtureLink(anchor,0x20)==point&&
        CaptureAnchorBounds(api,bounds,refresh,anchor,point,anchorSet,pointSet,true,attached);
    bool refreshedOk=false;
    if(attachedOk) {
        refresh.update(anchor);
        refreshedOk=CaptureAnchorBounds(api,bounds,refresh,anchor,point,anchorSet,pointSet,true,refreshed);
    }
    // Restore the original hierarchy before reporting any failed observation.
    if(MeshFixtureLink(point,0x10)==anchor)api.attach(parent,point);
    if(MeshFixtureLink(point,0x10)!=parent||MeshFixtureLink(anchor,0x20)||
        !CaptureAnchorBounds(api,bounds,refresh,anchor,point,anchorSet,pointSet,false,detached)) {
        Error(reply,"could not restore initial Anchor membership");return;
    }
    refresh.update(anchor);
    if(!attachedOk||!refreshedOk||
        !CaptureAnchorBounds(api,bounds,refresh,anchor,point,anchorSet,pointSet,false,restored)) {
        Error(reply,"unexpected Anchor membership after attach or refresh");return;
    }
    snprintf(reply,kReply,
        "{\"ok\":true,\"before\":%s,\"attached\":%s,\"refreshed\":%s,\"detached\":%s,\"restored\":%s}",
        before,attached,refreshed,detached,restored);
}
