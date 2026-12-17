#pragma once

bool LoadCompoundBoundsFixture(const CompoundBoundsFixture& fixture,Template& source,char* reply) {
    const auto engine=GetModuleHandleA("Engine.dll"),base=GetModuleHandleA("SharedBase.dll");
    void* (*stringCtor)(void*,const char*){};
    void* (*load)(const void*,bool){};
    const uint8_t* (*id)(const void*){};
    void (*setEntity)(Template*,void*){};
    const void* table{};
    const uint8_t stringCode[]={0x48,0x89,0x74,0x24,0x10,0x57,0x48,0x83,0xec,0x20};
    const uint8_t loadCode[]={0x40,0x55,0x53,0x56,0x57,0x41,0x54,0x41,0x56,0x41,0x57};
    const uint8_t idCode[]={0x48,0x8b,0x81,0xa0,0,0,0,0x48,0x85,0xc0,0x74,0x16,0x48,0x8b,0x40,0x10};
    const uint8_t setCode[]={0x48,0x89,0x5c,0x24,0x08,0x57,0x48,0x83,0xec,0x20,0x48,0x8b,0xda};
    if(!Resolve(base,stringCtor,"??0bCString@@QEAA@PEBD@Z")||!NativeBytes(stringCtor,stringCode)||
        !Resolve(engine,load,"?Load@eCTemplateEntity@@SAPEAV1@AEBVbCString@@_N@Z")||!NativeBytes(load,loadCode)||
        !Resolve(engine,id,"?GetID@eCTemplateEntity@@UEBAAEBVbCPropertyID@@XZ")||
        !NativeBytes(reinterpret_cast<const uint8_t*>(id)+0x13,idCode)||
        !Resolve(engine,setEntity,"?SetEntity@eCTemplateEntityProxy@@QEAAXPEAVeCTemplateEntity@@@Z")||
        !NativeBytes(setEntity,setCode)||!Resolve(engine,table,"??_7eCTemplateEntity@@6B@")) {
        Error(reply,"compound fixture API/build unavailable");return false;
    }
    void* path=nullptr;
    stringCtor(&path,fixture.path);
    void* root=load(&path,true);
    a.stringFree(&path);
    if(!root) {Error(reply,"compound fixture could not be loaded");return false;}
    if(*static_cast<const void* const*>(root)!=table) {
        Error(reply,"compound fixture returned an unexpected root class");return false;
    }
    char guid[40];
    FormatGuid(id(root),guid,sizeof(guid));
    if(strcmp(guid,fixture.rootId)) {
        Error(reply,"compound fixture returned an unexpected root ID");return false;
    }
    setEntity(&source,root);
    return true;
}

void SpawnCompoundBoundsFixture(char args[][kArg],int count,char* reply) {
    constexpr CompoundBoundsFixture fixtures[]={
        {"stone","#G3:/data/common/templates/Objects/_MultiTemplates/MT_Nature_Stone_01.tple",
            "{294E50BA-3E1B-4B0C-AA08-15983CE23A95}"},
        {"urn","#G3:/data/common/templates/Objects/_MultiTemplates/Obj_Dec_Temple_Urn_01(2).tple",
            "{C7B9A955-8D04-4C19-AFBF-C04424BA48BD}"},
        {"bones","#G3:/data/common/templates/Objects/_MultiTemplates/Obj_Nat_Bone_Pile_01(2).tple",
            "{7240CEF4-A824-4453-A464-D8A171E0092B}"},
    };
    char world[64]{};
    if((count==1||count==4||count==5)&&WorldName(world,sizeof(world))&&!strcmp(world,"Testlevel_Plane")) {
        for(const auto& fixture:fixtures) {
            if(!strcmp(args[0],fixture.name)) {Spawn(args,count,reply,&fixture);return;}
        }
    }
    Error(reply,"usage: spawn-compound-fixture stone|urn|bones [x y z [yaw]] in Testlevel_Plane");
}

struct TemplateBoundsNode {
    const void* entity;
    int parent;
};

using TemplateCreatorId=const uint8_t* (*)(const void*);
using TemplateEntityFlags=const uint32_t* (*)(const void*);

struct NamedBoundsFixture {
    const char* name;
    const char* templateName;
    const char* creatorId;
};

template<size_t N>
void SpawnNamedBoundsFixture(char args[][kArg],int count,char* reply,
        const NamedBoundsFixture (&fixtures)[N],const char* usage) {
    char world[64]{};
    if((count==1||count==4||count==5)&&WorldName(world,sizeof(world))&&!strcmp(world,"Testlevel_Plane")) {
        for(const auto& fixture:fixtures) {
            if(!strcmp(args[0],fixture.name)) {
                strcpy_s(args[0],fixture.templateName);
                Spawn(args,count,reply,nullptr,true);
                return;
            }
        }
    }
    Error(reply,usage);
}

bool ResolveTemplateFlags(TemplateEntityFlags& flags) {
    const auto engine=GetModuleHandleA("Engine.dll");
    const auto image=reinterpret_cast<const uint8_t*>(engine);
    const uint8_t getter[]={0x48,0x8d,0x41,0x28,0xc3};
    const uint8_t temporary[]={0x81,0x49,0x28,0,0,0x10,0};
    return Resolve(engine,flags,"?GetEntityFlags@eCEntity@@QEBAAEBUeSEntityFlags@@XZ")&&
        NativeBytes(flags,getter)&&!memcmp(image+0x6a5d46,temporary,sizeof(temporary));
}

bool ResolveTemplateCreatorId(TemplateCreatorId& creatorId) {
    const uint8_t lookup[]={0x48,0x83,0xec,0x28,0x48,0x8b,0x81,0xd8,0x01,0,0,
        0x48,0x85,0xc0,0x74,0x09,0x48,0x8b,0x40,0x10};
    return Resolve(GetModuleHandleA("Engine.dll"),creatorId,"?GetCreatorID@eCDynamicEntity@@QEBAAEBVbCPropertyID@@XZ")&&
        NativeBytes(creatorId,lookup);
}

bool MatchesTemporaryBoundsFixture(const void* entity,const NamedBoundsFixture& fixture,
        TemplateCreatorId creatorId,TemplateEntityFlags flags) {
    if(*static_cast<const void* const*>(entity)!=a.dynamicVtable||!(*flags(entity)&0x100000))return false;
    char creator[40];
    FormatGuid(creatorId(entity),creator,sizeof(creator));
    return !strcmp(creator,fixture.creatorId);
}

void ProbeTemplateBounds(char args[][kArg],int count,char* reply) {
    char world[64]{};
    if(count!=1||!WorldName(world,sizeof(world))||_stricmp(world,"Testlevel_Plane")) {
        Error(reply,"usage: template-bounds <fixture GUID> in Testlevel_Plane");return;
    }
    MeshBoundsApi bounds{};
    MeshRefreshApi refresh{};
    TemplateCreatorId creatorId{};
    if(!g_idSlot||!MeshBoundsInit(bounds,false)||!MeshRefreshInit(refresh)||!ResolveTemplateCreatorId(creatorId)) {
        Error(reply,"template bounds API/build unavailable");return;
    }
    const void* root=FindEntity(args[0],reply,true);
    if(!root)return;

    // Keep the traversal and all native pointers inside one game-thread request.
    TemplateBoundsNode nodes[16]={{root,-1}};
    size_t used=1;
    int at=snprintf(reply,kReply,"{\"ok\":true,\"nodes\":[");
    for(size_t index=0;index<used;++index) {
        const void* entity=nodes[index].entity;
        if(*static_cast<const void* const*>(entity)!=a.dynamicVtable||
            (nodes[index].parent>=0&&MeshFixtureLink(entity,0x10)!=nodes[nodes[index].parent].entity)) {
            Error(reply,"unexpected template owner or parent link");return;
        }
        for(const void* child=MeshFixtureLink(entity,0x20);child;child=MeshFixtureLink(child,0x18)) {
            if(used==_countof(nodes)) {Error(reply,"template fixture has too many nodes");return;}
            nodes[used++]={child,static_cast<int>(index)};
        }
        char creator[40],localMatrix[192],worldMatrix[192],local[80],node[80],tree[80];
        FormatGuid(creatorId(entity),creator,sizeof(creator));
        MeshFixtureWords<16>(refresh.localMatrix(entity),localMatrix);
        MeshFixtureWords<16>(refresh.worldMatrix(entity),worldMatrix);
        MeshBoxJson(bounds.localBox(entity),local);
        MeshBoxJson(bounds.worldBox(entity),node);
        MeshBoxJson(bounds.treeBox(entity),tree);
        void* mesh=const_cast<void*>(bounds.property(entity,2));
        char meshSnapshot[1024]="null";
        if(mesh&&(*static_cast<const void* const*>(mesh)!=bounds.meshTable||
            !MeshBoundsSnapshot(bounds,entity,mesh,meshSnapshot))) {
            Error(reply,"unreviewed template mesh slot");return;
        }
        const int written=snprintf(reply+at,kReply-at,
            "%s{\"parent\":%d,\"creator\":\"%s\",\"set_count\":%d,\"collider\":%s,"
            "\"local_matrix\":%s,\"world_matrix\":%s,\"local_box\":%s,\"world_node\":%s,\"world_tree\":%s,\"mesh\":%s}",
            index?",":"",nodes[index].parent,creator,refresh.setCount(entity),bounds.property(entity,14)?"true":"false",
            localMatrix,worldMatrix,local,node,tree,meshSnapshot);
        if(written<0||written>=kReply-at-2) {Error(reply,"template bounds reply is too long");return;}
        at+=written;
    }
    snprintf(reply+at,kReply-at,"]}");
}
