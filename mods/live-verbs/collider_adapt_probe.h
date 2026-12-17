#pragma once

struct ColliderAdaptRequest {
    const void* shape;
    float box[6];
};
static_assert(sizeof(ColliderAdaptRequest)==32);

struct ColliderAdaptQueue {
    const ColliderAdaptRequest* entries;
    int count;
    int capacity;
};

struct ColliderAdaptApi {
    const void* table;
    const void* (*owner)(const void*);
    const EnumValue* (*mode)(const void*);
    const float* (*scale)(const void*);
    const float* (*outer)(const void*);
    const float* (*worldMatrix)(const void*);
    const void* (*liveShape)(const void*);
    void* (*buffer)(void*);
    void (*notify)(void*);
    CRITICAL_SECTION* lock;
};

bool ColliderAdaptInit(ColliderAdaptApi& api) {
    const HMODULE engine=GetModuleHandleA("Engine.dll");
    const auto image=reinterpret_cast<const uint8_t*>(engine);
    constexpr uint8_t mode[]={0x48,0x8d,0x41,0x40,0xc3};
    constexpr uint8_t scale[]={0x48,0x8d,0x41,0x64,0xc3};
    constexpr uint8_t outer[]={0x48,0x8d,0x41,0x6c,0xc3};
    constexpr uint8_t matrix[]={0x48,0x8d,0x41,0x60,0xc3};
    constexpr uint8_t live[]={0x48,0x8b,0x81,0x88,0,0,0,0xc3};
    constexpr uint8_t bufferOwner[]={0x48,0x89,0x82,0x80,0x02,0,0};
    constexpr uint8_t queue[]={0x48,0x8d,0x8b,0x20,0x01,0,0};
    constexpr uint8_t stride[]={0x48,0xc1,0xe1,0x05,0x48,0x03,0x0e};
    constexpr uint8_t setCenter[]={0xff,0x53,0x40};
    constexpr uint8_t boxCast[]={0xff,0x90,0xd8,0,0,0};
    constexpr uint8_t noPrimitive[]={0x48,0x8b,0xd8,0x48,0x85,0xc0,0x0f,0x84,0xb5,0,0,0};
    constexpr uint8_t boxDimensions[]={0xff,0x90,0x38,0x01,0,0};
    constexpr uint8_t capsuleRadius[]={0xff,0x90,0x48,0x01,0,0};
    constexpr uint8_t capsuleHeight[]={0xff,0x90,0x50,0x01,0,0};
    constexpr uint8_t worldObb[]={0x41,0xff,0x90,0x48,0x01,0,0};
    if(!Resolve(engine,api.table,"??_7eCCollisionShape_PS@@6B@")||
        !Resolve(engine,api.owner,"?GetGeometryEntity@eCEntityPropertySet@@QEBAPEBVeCGeometryEntity@@XZ")||
        !Resolve(engine,api.mode,"?GetShapeAABBAdaptMode@eCCollisionShape@@QEBAAEBV?$bTPropertyContainer@W4eEShapeAABBAdapt@@@@XZ")||
        !Resolve(engine,api.scale,"?GetAdaptScale@eCCollisionShape@@QEBAAEBMXZ")||
        !Resolve(engine,api.outer,"?GetOuterAABBLocal@eCCollisionShape@@QEBAAEBVbCBox@@XZ")||
        !Resolve(engine,api.worldMatrix,"?GetWorldMatrix@eCGeometryEntity@@QEBAAEBVbCMatrix@@XZ")||
        !Resolve(engine,api.liveShape,"?GetProprietaryShape@eCCollisionShape@@QEBAPEAVNxShape@@XZ")||
        !Resolve(engine,api.buffer,"?GetBuffer@eCPhysicObjectStateBuffer@@SAAEAV1@AEAVeCGeometryEntity@@@Z")||
        !Resolve(engine,api.notify,"?OnUpdatedWorldTreeBoundary@eCCollisionShape_PS@@MEAAXXZ")||
        !Resolve(engine,api.lock,"?ms_csExecuteBuffer@eCPhysicObjectStateBuffer@@1VbCCriticalSection@@A"))
        return false;
    return NativeBytes(api.mode,mode)&&NativeBytes(api.scale,scale)&&NativeBytes(api.outer,outer)&&
        NativeBytes(api.worldMatrix,matrix)&&
        NativeBytes(api.liveShape,live)&&reinterpret_cast<const uint8_t*>(api.buffer)==image+0x5f17d0&&
        reinterpret_cast<const uint8_t*>(api.notify)==image+0x651290&&
        static_cast<const void* const*>(api.table)[0x288/8]==image+0x651290&&
        reinterpret_cast<const uint8_t*>(api.lock)==image+0xc68178&&
        !memcmp(image+0x5ef1b1,bufferOwner,sizeof(bufferOwner))&&
        !memcmp(image+0x5f18d7,queue,sizeof(queue))&&
        !memcmp(image+0x1d11f3,stride,sizeof(stride))&&
        !memcmp(image+0x5ebb0f,setCenter,sizeof(setCenter))&&
        !memcmp(image+0x5ebb67,boxCast,sizeof(boxCast))&&
        !memcmp(image+0x5ebbec,noPrimitive,sizeof(noPrimitive))&&
        !memcmp(image+0x5ebbcc,boxDimensions,sizeof(boxDimensions))&&
        !memcmp(image+0x5ebc4c,capsuleRadius,sizeof(capsuleRadius))&&
        !memcmp(image+0x5ebca2,capsuleHeight,sizeof(capsuleHeight))&&
        !memcmp(image+0x358631,worldObb,sizeof(worldObb));
}

// Keep the same JSON layout for each primitive. Zero-fill unused dimensions.
bool ColliderAdaptReadGeometry(const void* live,uint32_t kind,float (&geometry)[6],const void*& mesh) {
    if(!live)return false;
    const auto image=reinterpret_cast<const uint8_t*>(GetModuleHandleA("Engine.dll"));
    const auto table=*static_cast<const void* const* const*>(live);
    constexpr uint32_t tables[]={0,0x854878,0,0x853a30,0x8535d8,0x853070,0x854328};
    if(kind>=_countof(tables)||!tables[kind]||static_cast<const void*>(table)!=image+tables[kind]||
        table[0x58/8]!=image+0x40a840)return false;
    using ReadVector=void* (*)(const void*,float*);
    using ReadScalar=float (*)(const void*);
    mesh=nullptr;
    if(kind==3) {
        if(table[0x140/8]!=image+0x411ab0)return false;
        reinterpret_cast<ReadVector>(table[0x140/8])(live,geometry+3);
        if(geometry[4]<=0.f||geometry[5]<=0.f)return false;
    } else if(kind==4) {
        if(table[0x148/8]!=image+0x40f250||table[0x158/8]!=image+0x410470)return false;
        geometry[3]=reinterpret_cast<ReadScalar>(table[0x148/8])(live);
        geometry[4]=reinterpret_cast<ReadScalar>(table[0x158/8])(live);
        geometry[5]=0.f;
    } else if(kind==5) {
        if(table[0x140/8]!=image+0x40f250)return false;
        geometry[3]=reinterpret_cast<ReadScalar>(table[0x140/8])(live);
        geometry[4]=geometry[5]=0.f;
    } else {
        // These SDK getters return the cooked mesh referenced by the attached shape.
        constexpr uint8_t triangle[]={0x48,0x8b,0x49,0x30,0x48,0x8b,0x01,0x48,0xff,0xa0,0xb8,0x02,0,0};
        constexpr uint8_t convex[]={0x48,0x8b,0x49,0x30,0x48,0x8b,0x01,0x48,0xff,0xa0,0x98,0x02,0,0};
        const auto getter=reinterpret_cast<const void* (*)(const void*)>(table[0x140/8]);
        if(kind==1 ? table[0x140/8]!=image+0x415280||!NativeBytes(getter,triangle)
                   : table[0x140/8]!=image+0x414140||!NativeBytes(getter,convex))return false;
        mesh=getter(live);
        if(!mesh)return false;
        geometry[3]=geometry[4]=geometry[5]=0.f;
    }
    reinterpret_cast<ReadVector>(table[0x58/8])(live,geometry);
    for(float value:geometry)if(!std::isfinite(value))return false;
    return mesh||(geometry[3]>0.f&&geometry[4]>=0.f);
}

bool ColliderAdaptReadGeometry(const void* live,uint32_t kind,float (&geometry)[6]) {
    const void* mesh{};
    return ColliderAdaptReadGeometry(live,kind,geometry,mesh);
}

#include "collider_adapt_queue.h"

// Keep a copied GUID. Resolve the engine objects anew in every request.
char g_colliderAdaptGuid[40]{};
uint32_t g_colliderAdaptKind{};

void AddColliderSphereFixture(const ColliderAdaptApi& api,void* entity,void* ps,void* box,char* reply) {
    const HMODULE engine=GetModuleHandleA("Engine.dll");
    const auto image=reinterpret_cast<const uint8_t*>(engine);
    uint32_t (*add)(void*,uint32_t,uint32_t,const Vec3*,const Vec3*);
    void (*setOwner)(void*,void*);
    constexpr uint8_t sphereCase[]={0x83,0xeb,0x01,0x74,0x23};
    constexpr uint8_t setSphere[]={0xe8,0x6c,0x05,0xa3,0xff};
    constexpr uint8_t ownerStore[]={0x48,0x89,0x91,0xa8,0,0,0,0xc3};
    if(!Resolve(engine,add,"?AddShape@eCCollisionShape_PS@@UEAA?AW4bEResult@@W4eECollisionShapeType@@W4eEShapeGroup@@AEBVbCVector@@2@Z")||
        !Resolve(engine,setOwner,"?SetSourceShapePS@eCCollisionShape@@QEAAXPEAVeCCollisionShape_PS@@@Z")||
        reinterpret_cast<const uint8_t*>(add)!=image+0x6547f0||
        reinterpret_cast<const uint8_t*>(d.destroyPhysics)!=image+0x6aad50||
        reinterpret_cast<const uint8_t*>(d.createPhysics)!=image+0x6aadb0||
        memcmp(image+0x654874,sphereCase,sizeof(sphereCase))||
        memcmp(image+0x6548bf,setSphere,sizeof(setSphere))||!NativeBytes(setOwner,ownerStore)) {
        Error(reply,"sphere fixture API/build unavailable");return;
    }
    const auto object=d.physicsObject(entity);
    if(!object||!d.validPhysics(object)||!api.liveShape(box)||api.mode(box)->value!=0||d.shapeGroup(box)->value!=1) {
        Error(reply,"expected the attached static crate box");return;
    }

    const Vec3 center{0.f,15.f,0.f},dimensions{12.f,0.f,0.f};
    d.destroyPhysics(entity);
    const bool added=add(ps,5,1,&center,&dimensions)==1;
    const auto shapes=d.shapes(ps);
    void* sphere=shapes->count==2&&shapes->data[0]==box?shapes->data[1]:nullptr;
    if(sphere&&!d.shapeOwner(sphere))setOwner(sphere,ps);
    d.createPhysics(entity);
    float geometry[6]{};
    const auto live=sphere?api.liveShape(sphere):nullptr;
    const bool reviewed=ColliderAdaptReadGeometry(live,5,geometry);
    if(!added||!sphere||d.type(sphere)->value!=5||d.shapeOwner(sphere)!=ps||api.mode(sphere)->value!=0||!reviewed) {
        Log("sphere fixture: add=%d kind=%u owner=%d mode=%u live=%d read=%d",added,
            sphere?d.type(sphere)->value:0,sphere&&d.shapeOwner(sphere)==ps,
            sphere?api.mode(sphere)->value:0,live!=nullptr,reviewed);
        if(sphere) {
            d.destroyPhysics(entity);
            d.removeShape(ps,sphere);
            d.createPhysics(entity);
        }
        Error(reply,"native sphere fixture did not attach");return;
    }
    g_colliderAdaptKind=5;
    char initial[80];
    MeshBoxJson(geometry,initial);
    snprintf(reply,kReply,"{\"ok\":true,\"kind\":5,\"shapes\":2,\"initial\":%s}",initial);
}

void ProbeColliderAdapt(char args[][kArg],int count,char* reply) {
    char world[64]{};
    if(!g_versionOk||!g_idSlot||!WorldName(world,sizeof(world))||_stricmp(world,"Testlevel_Plane")) {
        Error(reply,"collider adaptation requires Testlevel_Plane");
        return;
    }
    const bool crate=count==1&&!strcmp(args[0],"spawn");
    const bool chicken=count==1&&!strcmp(args[0],"spawn-capsule");
    const bool sara=count==1&&!strcmp(args[0],"spawn-sara");
    const bool triangle=count==1&&!strcmp(args[0],"spawn-triangle");
    const bool convex=count==1&&!strcmp(args[0],"spawn-convex");
    if(crate||chicken||sara||triangle||convex) {
        char fixture[][kArg]={"Obj_Dec_Crate_01","~300","~900","~0","37"};
        if(chicken)strcpy_s(fixture[0],"Chicken");
        if(sara)strcpy_s(fixture[0],"Sara");
        if(triangle)strcpy_s(fixture[0],"Obj_Dec_Ship_01");
        if(convex)strcpy_s(fixture[0],"Obj_EVT_Story_Oldmine_01");
        g_colliderAdaptGuid[0]=0;
        Spawn(fixture,5,reply);
        if(JsonString(reply,"guid",g_colliderAdaptGuid,sizeof(g_colliderAdaptGuid)))
            g_colliderAdaptKind=triangle?1u:convex?6u:crate?3u:4u;
        return;
    }
    if(count!=2||!g_colliderAdaptGuid[0]||_stricmp(args[0],g_colliderAdaptGuid)) {
        Error(reply,"usage: collider-adapt spawn|spawn-capsule|spawn-sara|spawn-triangle|spawn-convex | <fixture GUID> add-sphere|attachment|off|local|tree|replay-tall|{queued,replay}-{local,local-tree,tree-local}");
        return;
    }
    const bool sphereSetup=!strcmp(args[1],"add-sphere")&&g_colliderAdaptKind==3;
    const bool attachment=!strcmp(args[1],"attachment")&&g_colliderAdaptKind==3;
    const bool local=!strcmp(args[1],"local"),tree=!strcmp(args[1],"tree");
    const bool tallReplay=!strcmp(args[1],"replay-tall")&&g_colliderAdaptKind==4;
    const bool buffered=tallReplay||((!strncmp(args[1],"queued-",7)||!strncmp(args[1],"replay-",7))&&
        (!strcmp(args[1]+7,"local")||!strcmp(args[1]+7,"local-tree")||!strcmp(args[1]+7,"tree-local")));
    if(!sphereSetup&&!attachment&&!local&&!tree&&!buffered&&strcmp(args[1],"off")) {
        Error(reply,"unknown collider adaptation mode");
        return;
    }

    MeshBoundsApi bounds{};
    ColliderAdaptApi api{};
    if(!MeshBoundsInit(bounds,false)||!RigidInit()||!ColliderAdaptInit(api)) {
        Error(reply,"collider adaptation API/build unavailable");
        return;
    }
    void* entity=FindEntity(args[0],reply);
    if(!entity)return;
    if(*static_cast<const void* const*>(entity)!=a.dynamicVtable) {
        Error(reply,"expected a dynamic test entity");
        return;
    }
    void* ps=const_cast<void*>(bounds.property(entity,14));
    if(!ps||*static_cast<const void* const*>(ps)!=api.table||api.owner(ps)!=entity) {
        Error(reply,"expected an attached collider property set");
        return;
    }
    const auto shapes=d.shapes(ps);
    const int index=g_colliderAdaptKind==5?1:0;
    if(!shapes||shapes->count!=index+1||!shapes->data||!shapes->data[index]||
        (index&&(!shapes->data[0]||d.type(shapes->data[0])->value!=3||api.mode(shapes->data[0])->value!=0))) {
        Error(reply,"unexpected fixture shapes");return;
    }
    void* shape=shapes->data[index];
    const uint32_t kind=d.type(shape)->value;
    if(kind!=g_colliderAdaptKind||d.shapeOwner(shape)!=ps||*d.disabled(shape)||*d.noResponse(shape)) {
        Error(reply,"expected a matching instance-owned enabled shape");return;
    }
    if(sphereSetup){AddColliderSphereFixture(api,entity,ps,shape,reply);return;}
    if(attachment){ProbeColliderAttachment(api,bounds,entity,ps,shape,reply);return;}
    if(buffered){ProbeColliderQueue(api,bounds,entity,ps,shape,kind,args[1],reply);return;}

    ColliderAdaptLock lock(api.lock);
    const void* live=api.liveShape(shape);
    if(!live) {
        Error(reply,"test entity has no live shape");
        return;
    }
    const auto buffer=static_cast<const uint8_t*>(api.buffer(entity));
    if(MeshFixtureLink(buffer,0x280)!=entity||!MeshFixtureLink(buffer,0x288)) {
        Error(reply,"test entity has no attached physics actor");
        return;
    }
    const auto queue=reinterpret_cast<const ColliderAdaptQueue*>(buffer+0x120);
    const int before=queue->count;
    if(before<0||before>32||before>queue->capacity) {
        Error(reply,"unreviewed adaptation queue state");
        return;
    }

    const uint32_t mode=local?1u:tree?2u:0u;
    const float scale=tree?0.5f:1.5f;
    auto& modeField=const_cast<EnumValue*>(api.mode(shape))->value;
    auto& scaleField=*const_cast<float*>(api.scale(shape));
    if(modeField!=0) {
        Error(reply,"test entity already has an active adaptation mode");
        return;
    }
    const float originalScale=scaleField;
    char localBox[80],treeBox[80],worldMatrix[192],outer[80],outerAfter[80];
    float geometry[6]{},updatedGeometry[6]{};
    const void* meshBefore{};
    const void* meshAfter{};
    if(!ColliderAdaptReadGeometry(live,kind,geometry,meshBefore)) {
        Error(reply,"unreviewed native getter or shape data");
        return;
    }
    MeshBoxJson(bounds.localBox(entity),localBox);
    MeshBoxJson(bounds.treeBox(entity),treeBox);
    MeshFixtureWords<16>(api.worldMatrix(entity),worldMatrix);
    MeshBoxJson(api.outer(shape),outer);
    modeField=mode;
    scaleField=scale;
    api.notify(ps);
    modeField=0;
    scaleField=originalScale;
    MeshBoxJson(api.outer(shape),outerAfter);
    if(api.liveShape(shape)!=live||!ColliderAdaptReadGeometry(live,kind,updatedGeometry,meshAfter)||meshBefore!=meshAfter) {
        Error(reply,"native shape or mesh changed identity or returned invalid geometry");
        return;
    }
    char liveBefore[80],liveAfter[80];
    MeshBoxJson(geometry,liveBefore);
    MeshBoxJson(updatedGeometry,liveAfter);

    char submitted[80]="null";
    if(queue->count==before+1&&queue->entries&&queue->count<=queue->capacity&&
        queue->entries[before].shape==shape) {
        MeshBoxJson(queue->entries[before].box,submitted);
    } else if(queue->count!=before) {
        Error(reply,"unexpected shape adaptation queue change");
        return;
    }
    snprintf(reply,kReply,"{\"ok\":true,\"kind\":%u,\"mode\":%u,\"scale\":%.2f,\"local\":%s,"
        "\"tree\":%s,\"matrix\":%s,\"outer_before\":%s,\"outer_after\":%s,"
        "\"live_before\":%s,\"live_after\":%s,"
        "\"queue_before\":%d,\"queued\":%s,\"mesh_retained\":%s,\"mode_restored\":%s,\"scale_restored\":%s}",
        kind,mode,scale,localBox,treeBox,worldMatrix,outer,outerAfter,liveBefore,liveAfter,before,submitted,
        meshBefore?"true":"null",
        modeField==0?"true":"false",memcmp(&scaleField,&originalScale,sizeof(float))==0?"true":"false");
}
