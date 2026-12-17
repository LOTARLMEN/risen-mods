#pragma once

struct TreeBillboardApi {
    void* (*create)();
    uint32_t (*release)(void*);
    void (*setName)(void*,const void*);
    void* (*getName)(const void*,void*);
    const void* (*getMesh)(const void*);
    void (*boundary)(void*,float*,bool);
    const void* (*resolveResource)(int,const void*);
    void* (*stringConstruct)(void*,const char*);
    const void* const* table;
};

bool TreeBillboardInit(TreeBillboardApi& api,const MeshBoundsApi& mesh) {
    const auto engine=GetModuleHandleA("Engine.dll");
    const auto base=GetModuleHandleA("SharedBase.dll");
    const auto image=reinterpret_cast<const uint8_t*>(engine);
    const uint8_t factorySize[]={0x8d,0x4a,0x68};
    const uint8_t resourcePointer[]={0x48,0x8b,0x41,0x30,0xc3};
    const uint8_t resultGate[]={0x48,0x85,0xc0,0x74,0x0a,0x83,0x78,0x38,0,0x74,4,0x48,0x89,0x47,0x30};
    const uint8_t absentResource[]={0x48,0x85,0xc0,0x74,0x1b};
    const uint8_t returnsSelf[]={0x48,0x8b,0xc1,0xc3};
    if(!Resolve(engine,api.create,"?CreateObject@eCSpeedTreeBBMesh_PS@@SAPEAVbCObjectBase@@XZ")||
        !Resolve(base,api.release,"?ReleaseReference@bCObjectRefBase@@UEAAKXZ")||
        !Resolve(engine,api.setName,"?SetMeshFileName@eCSpeedTreeBBMesh_PS@@QEAAXAEBVbCString@@@Z")||
        !Resolve(engine,api.getName,"?GetMeshFileName@eCSpeedTreeBBMesh_PS@@QEBA?AVbCString@@XZ")||
        !Resolve(engine,api.getMesh,"?GetMeshResource@eCSpeedTreeBBMesh_PS@@QEBAPEAVeCMeshResource2@@XZ")||
        !Resolve(engine,api.boundary,"?GetBoundary@eCSpeedTreeBBMesh_PS@@UEAAXAEAVbCBox@@_N@Z")||
        !Resolve(engine,api.resolveResource,"?GetResource@eCResource2@@CAPEAV1@W4eEResourceType@@AEBVbCString@@@Z")||
        !Resolve(base,api.stringConstruct,"??0bCString@@QEAA@PEBD@Z")||
        !Resolve(engine,api.table,"??_7eCSpeedTreeBBMesh_PS@@6B@"))return false;

    const auto meshTable=static_cast<const void* const*>(mesh.resourceTable);
    return NativeBytes(image+0x6ec956,factorySize)&&NativeBytes(api.getMesh,resourcePointer)&&
        NativeBytes(image+0x6ec3f5,absentResource)&&NativeBytes(image+0x6ec406,resultGate)&&
        api.table[0x240/8]==reinterpret_cast<const void*>(api.boundary)&&
        meshTable[0x108/8]==image+0x801f0&&NativeBytes(image+0x801f0,returnsSelf);
}

constexpr const char* kTreeBillboardNames[]={"SpeedTreeBillboardMesh_World._xmsh","Obj_Dec_Crate_01._xmsh",
    "RisenProbe_Billboard_Missing_333CCB25._xmsh"};

struct TreeBillboardResources {
    void* names[3]{};
    const void* bindings[3]{};
    int states[3]{};

    ~TreeBillboardResources() { for(auto& name:names)a.stringFree(&name); }

    bool ResolveAll(const TreeBillboardApi& api,const MeshBoundsApi& mesh) {
        for(size_t i=0;i<3;++i) {
            api.stringConstruct(&names[i],kTreeBillboardNames[i]);
            bindings[i]=api.resolveResource(2,&names[i]);
            const auto* resource=bindings[i];
            states[i]=!resource?-1:*static_cast<const void* const*>(resource)==mesh.resourceTable?
                static_cast<int>(mesh.state(resource)):-2;
        }
        return states[0]>0&&states[0]<=3&&states[1]>0&&states[1]<=3&&bindings[0]!=bindings[1]&&
            (states[2]==-1||states[2]==0);
    }
};

bool TreeBillboardSnapshot(const TreeBillboardApi& api,const MeshBoundsApi& mesh,void* fixture,
    const char* assigned,const void* expected,char (&json)[480]) {
    void* name=nullptr;
    api.getName(fixture,&name);
    const char* stored=a.stringText(&name);
    const bool correctName=stored?!strcmp(stored,assigned):!*assigned;
    a.stringFree(&name);
    if(!correctName||api.getMesh(fixture)!=expected)return false;

    char resource[130]="null";
    if(expected) {
        if(*static_cast<const void* const*>(expected)!=mesh.resourceTable)return false;
        const uint32_t state=mesh.state(expected);
        if(!state||state>3)return false;
        char box[80];
        MeshBoxJson(mesh.resourceBox(expected),box);
        snprintf(resource,sizeof(resource),"{\"state\":%u,\"box\":%s}",state,box);
    }

    float lower[6]{},upper[6]{};
    api.boundary(fixture,lower,false);
    api.boundary(fixture,upper,true);
    char first[80],second[80];
    MeshBoxJson(lower,first);
    MeshBoxJson(upper,second);
    snprintf(json,sizeof(json),"{\"name\":\"%s\",\"resource\":%s,\"bounds\":[%s,%s]}",
        assigned,resource,first,second);
    return true;
}

void ProbeTreeBillboardBounds(int count,char* reply) {
    char world[64];
    if(count||!WorldName(world,sizeof(world))||strcmp(world,"Testlevel_Plane")) {
        Error(reply,"usage: tree-billboard-bounds in Testlevel_Plane");return;
    }

    MeshBoundsApi mesh{};
    TreeBillboardApi api{};
    if(!MeshBoundsInit(mesh,false)||!TreeBillboardInit(api,mesh)) {
        Error(reply,"unsupported tree billboard API");return;
    }
    TreeBillboardResources resources;
    const bool resolved=resources.ResolveAll(api,mesh);
    const void* stock=resources.bindings[0];
    const void* replacement=resources.bindings[1];
    void* fixture=resolved?api.create():nullptr;
    char empty[480],missingFirst[480],initial[480],replaced[480],missingAfter[480],restored[480];
    const char* failure="resource lookup";
    auto read=[&](const char* stage,size_t i,const void* expected,char (&snapshot)[480]) {
        failure=stage;
        if(i<3)api.setName(fixture,&resources.names[i]);
        return TreeBillboardSnapshot(api,mesh,fixture,i<3?kTreeBillboardNames[i]:"",expected,snapshot);
    };
    if(resolved)failure="factory";
    const bool ok=fixture&&*static_cast<const void* const*>(fixture)==api.table&&read("empty",3,nullptr,empty)&&
        read("missing initial",2,nullptr,missingFirst)&&read("stock",0,stock,initial)&&
        read("replacement",1,replacement,replaced)&&read("missing replacement",2,replacement,missingAfter)&&
        read("restored",0,stock,restored);
    const bool released=!fixture||api.release(fixture)==0;
    if(!ok||!released) {
        char message[160];
        snprintf(message,sizeof(message),"billboard %s failed (stock state %d, replacement state %d, missing state %d)",
            released?failure:"release",resources.states[0],resources.states[1],resources.states[2]);
        Error(reply,message);return;
    }
    snprintf(reply,kReply,"{\"ok\":true,\"missing_lookup_state\":%d,\"empty\":%s,\"missing_initial\":%s,\"stock\":%s,"
        "\"replacement\":%s,\"missing_replacement\":%s,\"restored\":%s}",
        resources.states[2],empty,missingFirst,initial,replaced,missingAfter,restored);
}

struct TreeBillboardOwnerApi {
    void* (*makeContext)();
    void* (*makeEntity)(void*);
    uint32_t (*releaseEntity)(void*);
    bool (*attach)(void*,void*);
    bool (*detach)(void*,void*);
    bool (*add)(void*,void*);
    bool (*remove)(void*,void*);
    void* (*parent)(void*);
    void* (*owner)(void*);
    void (*setMatrix)(void*,const float*);
    const uint8_t* const* contextTable;
};

bool TreeBillboardOwnerInit(TreeBillboardOwnerApi& api) {
    const auto engine=GetModuleHandleA("Engine.dll");
    const auto image=reinterpret_cast<const uint8_t*>(engine);
    const uint8_t type[]={0xb8,0x69,0,0,0,0xc3};
    const uint8_t owner[]={0x48,0x8b,0x41,0x10,0xc3};
    const uint8_t retainChild[]={0xff,0x90,0x80,0,0,0};
    const uint8_t releaseChild[]={0xff,0x90,0x88,0,0,0};
    return Resolve(engine,api.makeContext,"?CreateObject@eCEntityDynamicContext@@SAPEAVbCObjectBase@@XZ")&&
        Resolve(engine,api.makeEntity,"?CreateSpecificEntity@eCEntityDynamicContext@@UEAAPEAVeCDynamicEntity@@XZ")&&
        Resolve(engine,api.releaseEntity,"?ReleaseReference@eCNode@@UEAAKXZ")&&
        Resolve(engine,api.attach,"?AttachChild@eCNode@@QEAA_NPEAV1@@Z")&&
        Resolve(engine,api.detach,"?DetachChild@eCNode@@QEAA_NPEAV1@@Z")&&
        Resolve(engine,api.add,"?AddPropertySet@eCEntity@@UEAA_NPEAVeCEntityPropertySet@@@Z")&&
        Resolve(engine,api.remove,"?RemovePropertySet@eCEntity@@QEAA_NPEAVeCEntityPropertySet@@@Z")&&
        Resolve(engine,api.parent,"?GetParent@eCNode@@QEAAPEAV1@XZ")&&
        Resolve(engine,api.owner,"?GetEntity@eCEntityPropertySet@@UEAAPEAVeCEntity@@XZ")&&
        Resolve(engine,api.setMatrix,"?SetLocalMatrix@eCDynamicEntity@@UEAAXAEBVbCMatrix@@@Z")&&
        Resolve(engine,api.contextTable,"??_7eCEntityDynamicContext@@6B@")&&
        api.contextTable[0x128/8]==reinterpret_cast<const uint8_t*>(api.makeEntity)&&
        api.contextTable[0x88/8]==image+0x2a8ac8&&NativeBytes(image+0x6ec3c0,type)&&
        NativeBytes(api.parent,owner)&&NativeBytes(api.owner,owner)&&
        NativeBytes(image+0x69d46b,retainChild)&&NativeBytes(image+0x21cae4,releaseChild);
}

void ProbeTreeBillboardOwnerBounds(char args[][kArg],int count,char* reply) {
    char world[64];
    if(count!=1||(strcmp(args[0],"0")&&strcmp(args[0],"1"))||
        !WorldName(world,sizeof(world))||strcmp(world,"Testlevel_Plane")) {
        Error(reply,"usage: tree-billboard-owner-bounds 0|1 in Testlevel_Plane");return;
    }
    MeshBoundsApi mesh{};
    MeshRefreshApi refresh{};
    TreeBillboardApi api{};
    TreeBillboardOwnerApi nodes{};
    if(!MeshBoundsInit(mesh,false)||!MeshRefreshInit(refresh)||!TreeBillboardInit(api,mesh)||!TreeBillboardOwnerInit(nodes)) {
        Error(reply,"unsupported tree billboard owner API");return;
    }
    TreeBillboardResources resources;
    if(!resources.ResolveAll(api,mesh)) {Error(reply,"billboard owner resource lookup failed");return;}

    const bool rotated=args[0][0]=='1';
    const float pose[16]={rotated?0.f:1.f,0,rotated?1.f:0.f,0,0,1,0,0,
        rotated?-1.f:0.f,0,rotated?0.f:1.f,0,rotated?-259.f:173.f,rotated?48.f:21.f,rotated?331.f:-39.f,1};
    void* context=nodes.makeContext();
    const bool validContext=context&&*static_cast<const void* const*>(context)==nodes.contextTable;
    void* parent=validContext?nodes.makeEntity(context):nullptr;
    void* child=parent?nodes.makeEntity(context):nullptr;
    void* fixture=child?api.create():nullptr;
    bool attached=false,added=false;
    char matrix[192],initial[960],replaced[960],refreshed[960],missing[960],missingRefreshed[960],restored[960],final[960];
    const char* failure="factory";
    auto snapshot=[&](const char* stage,size_t assigned,size_t bound,char (&out)[960]) {
        failure=stage;
        if(nodes.owner(fixture)!=child||nodes.parent(child)!=parent||refresh.setCount(child)!=1)return false;
        char property[480],local[80],worldNode[80],worldTree[80],parentNode[80],parentTree[80];
        if(!TreeBillboardSnapshot(api,mesh,fixture,kTreeBillboardNames[assigned],resources.bindings[bound],property))return false;
        MeshBoxJson(mesh.localBox(child),local);
        MeshBoxJson(mesh.worldBox(child),worldNode);
        MeshBoxJson(mesh.treeBox(child),worldTree);
        MeshBoxJson(mesh.worldBox(parent),parentNode);
        MeshBoxJson(mesh.treeBox(parent),parentTree);
        snprintf(out,sizeof(out),"{\"property\":%s,\"local\":%s,\"world_node\":%s,\"world_tree\":%s,"
            "\"parent_node\":%s,\"parent_tree\":%s}",property,local,worldNode,worldTree,parentNode,parentTree);
        return true;
    };
    auto sample=[&]() {
        if(!fixture||*static_cast<const void* const*>(fixture)!=api.table||
            *static_cast<const void* const*>(child)!=a.dynamicVtable||*static_cast<const void* const*>(parent)!=a.dynamicVtable)return false;
        failure="attach";
        attached=nodes.attach(parent,child);
        if(!attached||nodes.parent(child)!=parent)return false;
        nodes.setMatrix(child,pose);
        api.setName(fixture,&resources.names[0]);
        failure="add";
        added=nodes.add(child,fixture);
        if(!added||mesh.property(child,105)!=fixture)return false;
        refresh.update(child);
        MeshFixtureWords<16>(refresh.worldMatrix(child),matrix);
        if(!snapshot("initial",0,0,initial))return false;
        api.setName(fixture,&resources.names[1]);
        if(!snapshot("replacement",1,1,replaced))return false;
        refresh.update(child);
        if(!snapshot("refreshed replacement",1,1,refreshed))return false;
        api.setName(fixture,&resources.names[2]);
        if(!snapshot("missing replacement",2,1,missing))return false;
        refresh.update(child);
        if(!snapshot("refreshed miss",2,1,missingRefreshed))return false;
        api.setName(fixture,&resources.names[0]);
        if(!snapshot("restored",0,0,restored))return false;
        refresh.update(child);
        return snapshot("refreshed restoration",0,0,final);
    };
    const bool ok=sample();
    const bool removed=!added||nodes.remove(child,fixture);
    const bool detached=!attached||nodes.detach(parent,child);
    const bool setReleased=!fixture||api.release(fixture)==0;
    const bool childReleased=!child||nodes.releaseEntity(child)==0;
    const bool parentReleased=!parent||nodes.releaseEntity(parent)==0;
    const bool contextReleased=!context||api.release(context)==0;
    const bool cleaned=removed&&detached&&setReleased&&childReleased&&parentReleased&&contextReleased;
    if(!ok||!cleaned) {
        char message[160];
        snprintf(message,sizeof(message),"billboard owner %s failed (cleanup %s)",ok?"release":failure,cleaned?"ok":"failed");
        Error(reply,message);return;
    }
    snprintf(reply,kReply,"{\"ok\":true,\"matrix\":%s,\"initial\":%s,\"replacement\":%s,\"refreshed_replacement\":%s,"
        "\"missing\":%s,\"refreshed_missing\":%s,\"restored\":%s,\"refreshed_restoration\":%s}",
        matrix,initial,replaced,refreshed,missing,missingRefreshed,restored,final);
}
