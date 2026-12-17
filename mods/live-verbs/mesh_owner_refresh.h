#pragma once

struct MeshRefreshApi {
    void (*update)(void*);
    int (*setCount)(const void*);
    const float* (*localMatrix)(const void*);
    const float* (*worldMatrix)(const void*);
    const void* illuminationTable;
};

bool MeshRefreshInit(MeshRefreshApi& api) {
    HMODULE engine=GetModuleHandleA("Engine.dll");
    const auto image=reinterpret_cast<const uint8_t*>(engine);
    const uint8_t update[]={0x40,0x53,0x48,0x83,0xec,0x20,0x48,0x8b,0x01,0x48,0x8b,0xd9,
        0xff,0x90,0xc0,0x01,0,0,0x48,0x83,0x7b,0x10,0,0x74};
    const uint8_t setCount[]={0x8b,0x41,0x48,0xc3};
    const uint8_t localMatrix[]={0x48,0x8d,0x81,0x40,0x01,0,0,0xc3};
    const uint8_t worldMatrix[]={0x48,0x8d,0x41,0x60,0xc3};
    const uint8_t children[]={0x48,0x8b,0x5f,0x20},sibling[]={0x48,0x8b,0x5b,0x18};
    if(!Resolve(engine,api.update,"?UpdateBoundary@eCEntity@@QEAAXXZ")||
        !Resolve(engine,api.setCount,"?GetPropertySetCount@eCEntity@@QEBAHXZ")||
        !Resolve(engine,api.localMatrix,"?GetLocalMatrix@eCDynamicEntity@@UEBAAEBVbCMatrix@@XZ")||
        !Resolve(engine,api.worldMatrix,"?GetWorldMatrix@eCGeometryEntity@@QEBAAEBVbCMatrix@@XZ")||
        !Resolve(engine,api.illuminationTable,"??_7eCIlluminated_PS@@6B@")||
        !NativeBytes(api.update,update)||!NativeBytes(api.setCount,setCount)||
        !NativeBytes(api.localMatrix,localMatrix)||!NativeBytes(api.worldMatrix,worldMatrix)||
        memcmp(image+0x69e2d7,children,sizeof(children))||memcmp(image+0x69e302,sibling,sizeof(sibling)))return false;
    const auto table=static_cast<const uint8_t* const*>(a.dynamicVtable);
    const auto illumination=static_cast<const uint8_t* const*>(api.illuminationTable);
    return table[0x1c0/8]==image+0x69e070&&table[0x2e0/8]==image+0x69e1a0&&
        table[0x130/8]==image+0x69e350&&illumination[0x240/8]==image+0x6b03f0;
}

const void* MeshFixtureLink(const void* entity,size_t offset) {
    return *reinterpret_cast<const void* const*>(static_cast<const uint8_t*>(entity)+offset);
}

template<size_t Count,size_t Capacity>
void MeshFixtureWords(const float* values,char (&json)[Capacity]) {
    static_assert(Capacity>=Count*11+2);
    uint32_t words[Count];
    memcpy(words,values,sizeof(words));
    int at=snprintf(json,Capacity,"[");
    for(size_t i=0;i<Count;++i)
        at+=snprintf(json+at,Capacity-at,"%s%u",i?",":"",words[i]);
    snprintf(json+at,Capacity-at,"]");
}

bool MeshRefreshHierarchy(const MeshBoundsApi& bounds,const void* entity,char (&json)[640]) {
    const void* parent=MeshFixtureLink(entity,0x10);
    if(!parent||*static_cast<const void* const*>(parent)!=a.dynamicVtable||MeshFixtureLink(parent,0x10)||
        MeshFixtureLink(parent,0x20)!=entity||MeshFixtureLink(entity,0x18))return false;
    char parentBox[80],childBox[6][80];
    MeshBoxJson(bounds.treeBox(parent),parentBox);
    const void* child=MeshFixtureLink(entity,0x20);
    for(auto& box:childBox) {
        if(!child||*static_cast<const void* const*>(child)!=a.dynamicVtable||MeshFixtureLink(child,0x10)!=entity)
            return false;
        MeshBoxJson(bounds.treeBox(child),box);
        child=MeshFixtureLink(child,0x18);
    }
    if(child)return false;
    snprintf(json,sizeof(json),"{\"parent_tree\":%s,\"child_trees\":[%s,%s,%s,%s,%s,%s]}",
        parentBox,childBox[0],childBox[1],childBox[2],childBox[3],childBox[4],childBox[5]);
    return true;
}

void ProbeMeshRefresh(const char* guid,char* reply) {
    char world[64]{};
    if(_stricmp(guid,"{D8C18117-50F8-448C-8B2A-2069FB606A6A}")||
        !WorldName(world,sizeof(world))||_stricmp(world,"Testlevel")) {
        Error(reply,"mesh refresh requires the reviewed Testlevel church fixture");return;
    }
    MeshBoundsApi bounds{};
    MeshRefreshApi refresh{};
    if(!g_idSlot||!MeshBoundsInit(bounds,false)||!MeshRefreshInit(refresh)) {
        Error(reply,"mesh refresh API/build unavailable");return;
    }
    void* entity=FindEntity(guid,reply,true);
    if(!entity)return;
    if(*static_cast<const void* const*>(entity)!=a.dynamicVtable||refresh.setCount(entity)!=2) {
        Error(reply,"unexpected mesh fixture owner");return;
    }
    void* mesh=const_cast<void*>(bounds.property(entity,2));
    const void* light=bounds.property(entity,61);
    if(!mesh||*static_cast<const void* const*>(mesh)!=bounds.meshTable||
        !light||*static_cast<const void* const*>(light)!=refresh.illuminationTable) {
        Error(reply,"unexpected mesh fixture property sets");return;
    }
    char before[1024],after[1024],repeated[1024],entry[640],result[640],again[640];
    char worldMatrix[192],localTranslation[40];
    if(!MeshRefreshHierarchy(bounds,entity,entry)||!MeshBoundsSnapshot(bounds,entity,mesh,before)) {
        Error(reply,"unexpected mesh fixture hierarchy or resource");return;
    }
    MeshFixtureWords<3>(refresh.localMatrix(entity)+12,localTranslation);
    MeshFixtureWords<16>(refresh.worldMatrix(entity),worldMatrix);
    refresh.update(entity);
    if(!MeshRefreshHierarchy(bounds,entity,result)||!MeshBoundsSnapshot(bounds,entity,mesh,after)) {
        Error(reply,"mesh fixture changed shape during refresh");return;
    }
    refresh.update(entity);
    if(!MeshRefreshHierarchy(bounds,entity,again)||!MeshBoundsSnapshot(bounds,entity,mesh,repeated)) {
        Error(reply,"mesh fixture changed shape during the repeat");return;
    }
    snprintf(reply,kReply,"{\"ok\":true,\"local_translation\":%s,\"world_matrix\":%s,"
        "\"before\":%s,\"after\":%s,\"repeat\":%s,\"entry_tree\":%s,\"result_tree\":%s,\"repeat_tree\":%s}",
        localTranslation,worldMatrix,before,after,repeated,entry,result,again);
}
