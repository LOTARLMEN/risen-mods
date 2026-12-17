#pragma once

struct MeshBoundsApi {
    const void* (*property)(const void*,int);
    void* (*resource)(const void*,uint8_t);
    uint32_t (*state)(const void*);
    const float* (*resourceBox)(const void*);
    void (*meshBox)(void*,float*,bool);
    const float* (*localBox)(const void*);
    const float* (*worldBox)(const void*);
    const float* (*treeBox)(const void*);
    uint32_t (*prefetch)(void*,int,void (*)(void*,int),int);
    const void* meshTable;
    const void* resourceTable;
};

bool MeshBoundsInit(MeshBoundsApi& api,bool load) {
    HMODULE engine=GetModuleHandleA("Engine.dll");
    if(!g_versionOk||!engine)return false;
    const auto image=reinterpret_cast<const uint8_t*>(engine);
    const auto headers=reinterpret_cast<const IMAGE_NT_HEADERS*>(
        image+reinterpret_cast<const IMAGE_DOS_HEADER*>(image)->e_lfanew);
    if(headers->OptionalHeader.SizeOfImage!=0xd3a000)return false;

    const uint8_t property[]={0x48,0x8b,0x01,0x48,0xff,0xa0,0x98,0x01,0,0};
    const uint8_t resource[]={0x0f,0xb6,0xc2,0x48,0x8b,0x44,0xc1,0x40,0xc3};
    const uint8_t state[]={0x8b,0x41,0x38,0xc3};
    const uint8_t resourceBox[]={0x48,0x8d,0x41,0x70,0xc3};
    const uint8_t localBox[]={0x48,0x8d,0x81,0xa8,0x01,0,0,0xc3};
    const uint8_t worldBox[]={0x48,0x8d,0x81,0x80,0x01,0,0,0xc3};
    const uint8_t treeBox[]={0x48,0x8d,0x81,0xa0,0,0,0,0xc3};
    const uint8_t boxGate[]={0x83,0x7a,0x38,0,0x74,0x0d,0x48,0x83,0xc2,0x70};
    const uint8_t prefetch[]={0x48,0x83,0xec,0x38,0x48,0x8b,0x41,0x30,0x48,0x85,0xc0};
    if(!Resolve(engine,api.property,"?GetPropertySet@eCEntity@@QEBAPEBVeCEntityPropertySet@@W4eEPropertySetType@@@Z")||
        !Resolve(engine,api.resource,"?GetMeshResource@eCMesh_PS@@QEBAPEAVeCMeshResource2@@E@Z")||
        !Resolve(engine,api.state,"?GetResourceState@eCResource2@@QEBA?AW4eEResourceState@@XZ")||
        !Resolve(engine,api.resourceBox,"?GetBoundary@eCMeshResource2@@QEBAAEBVbCBox@@XZ")||
        !Resolve(engine,api.meshBox,"?GetBoundary@eCMesh_PS@@UEAAXAEAVbCBox@@_N@Z")||
        !Resolve(engine,api.localBox,"?GetLocalNodeBoundary@eCDynamicEntity@@UEBAAEBVbCBox@@XZ")||
        !Resolve(engine,api.worldBox,"?GetWorldNodeBoundary@eCDynamicEntity@@UEBAAEBVbCBox@@XZ")||
        !Resolve(engine,api.treeBox,"?GetWorldTreeBoundary@eCGeometryEntity@@QEBAAEBVbCBox@@XZ")||
        !Resolve(engine,api.meshTable,"??_7eCMesh_PS@@6B@")||
        !Resolve(engine,api.resourceTable,"??_7eCMeshResource2@@6B@")||
        !NativeBytes(api.property,property)||!NativeBytes(api.resource,resource)||
        !NativeBytes(api.state,state)||!NativeBytes(api.resourceBox,resourceBox)||
        !NativeBytes(api.localBox,localBox)||!NativeBytes(api.worldBox,worldBox)||
        !NativeBytes(api.treeBox,treeBox)||
        reinterpret_cast<const uint8_t*>(api.meshBox)!=image+0x5c5b80||
        memcmp(image+0x5c5bad,boxGate,sizeof(boxGate)))return false;
    return !load||(Resolve(engine,api.prefetch,"?PrefetchData@eCResource2@@QEAA?AW4eEResourceState@@HP6AXPEAV1@H@ZW4eEResourceLoadMode@@@Z")&&
        NativeBytes(api.prefetch,prefetch));
}

void MeshBoxJson(const float* box,char (&json)[80]) {
    uint32_t words[6];
    memcpy(words,box,sizeof(words));
    snprintf(json,sizeof(json),"[%u,%u,%u,%u,%u,%u]",words[0],words[1],words[2],words[3],words[4],words[5]);
}

bool MeshBoundsSnapshot(const MeshBoundsApi& api,const void* entity,void* mesh,char (&json)[1024]) {
    char slots[4][120],callback[80],local[80],world[80],tree[80];
    for(uint8_t index=0;index<4;++index) {
        const void* slot=api.resource(mesh,index);
        if(!slot) {strcpy_s(slots[index],"null");continue;}
        if(*static_cast<const void* const*>(slot)!=api.resourceTable)return false;
        const uint32_t state=api.state(slot);
        if(state>3)return false;
        char boundary[80];
        MeshBoxJson(api.resourceBox(slot),boundary);
        snprintf(slots[index],sizeof(slots[index]),"{\"state\":%u,\"box\":%s}",state,boundary);
    }
    float calculated[6]{};
    api.meshBox(mesh,calculated,false);
    MeshBoxJson(calculated,callback);
    MeshBoxJson(api.localBox(entity),local);
    MeshBoxJson(api.worldBox(entity),world);
    MeshBoxJson(api.treeBox(entity),tree);
    snprintf(json,sizeof(json),"{\"slots\":[%s,%s,%s,%s],\"mesh_box\":%s,\"owner_local\":%s,\"owner_world\":%s,\"owner_tree\":%s}",
        slots[0],slots[1],slots[2],slots[3],callback,local,world,tree);
    return true;
}

#include "mesh_owner_refresh.h"

void ProbeMeshBounds(char args[][kArg],int count,char* reply) {
    if(count==2&&!strcmp(args[1],"refresh")){ProbeMeshRefresh(args[0],reply);return;}
    const bool load=count==3&&!strcmp(args[1],"prefetch")&&strlen(args[2])==1&&args[2][0]>='0'&&args[2][0]<='3';
    if(count!=1&&!load){Error(reply,"usage: mesh-bounds <guid> [prefetch 0-3 | refresh]");return;}
    char world[64]{};
    if(load&&(!WorldName(world,sizeof(world))||_stricmp(world,"Testlevel"))) {
        Error(reply,"mesh prefetch needs Testlevel");return;
    }
    MeshBoundsApi api{};
    if(!g_idSlot||!MeshBoundsInit(api,load)){Error(reply,"mesh bounds API/build unavailable");return;}
    void* entity=FindEntity(args[0],reply,true);
    if(!entity)return;
    if(*static_cast<const void* const*>(entity)!=a.dynamicVtable){Error(reply,"expected a dynamic entity");return;}
    void* mesh=const_cast<void*>(api.property(entity,2)); // Verified native eCMesh_PS type.
    if(!mesh||*static_cast<const void* const*>(mesh)!=api.meshTable){Error(reply,"expected an eCMesh_PS");return;}
    char before[1024],after[1024];
    if(!MeshBoundsSnapshot(api,entity,mesh,before)){Error(reply,"unreviewed mesh resource slot");return;}
    if(!load){snprintf(reply,kReply,"{\"ok\":true,\"snapshot\":%s}",before);return;}
    const uint8_t index=static_cast<uint8_t>(args[2][0]-'0');
    void* resource=api.resource(mesh,index);
    if(!resource){Error(reply,"mesh slot is absent");return;}
    const uint32_t initial=api.state(resource);
    const bool requested=initial==1||initial==2;
    const uint32_t state=requested?api.prefetch(resource,0,nullptr,0):initial;
    if(!MeshBoundsSnapshot(api,entity,mesh,after)){Error(reply,"unreviewed mesh resource after prefetch");return;}
    snprintf(reply,kReply,"{\"ok\":true,\"slot\":%u,\"state\":%u,\"requested\":%s,\"before\":%s,\"after\":%s}",
        static_cast<unsigned int>(index),state,requested?"true":"false",before,after);
}
