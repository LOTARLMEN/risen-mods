#pragma once

bool StoryMapInfo(const void* object,char* output,size_t size) {
    const auto game=GetModuleHandleA("Game.dll"),engine=GetModuleHandleA("Engine.dll");
    const void* (*image)(const void*)=nullptr;
    const void* (*tip)(const void*)=nullptr;
    const bool* (*rotation)(const void*)=nullptr;
    void* (*bitmapName)(const void*,void*)=nullptr;
    void* (*locId)(const void*,void*)=nullptr;
    const uint8_t imageCode[]={0x48,0x8d,0x41,0x20,0xc3},tipCode[]={0x48,0x8d,0x41,0x28,0xc3},
        rotationCode[]={0x48,0x8d,0x41,0x40,0xc3};
    const uint8_t bitmapCode[]={0x48,0x89,0x5c,0x24,0x18,0x48,0x89,0x74,0x24,0x20,0x57,0x48,0x83,0xec,0x20,0x48,0x8b,0xda,0x48,0x8b,0x11};
    const uint8_t locCode[]={0x40,0x53,0x48,0x83,0xec,0x20,0x48,0x8b,0xda,0x48,0x83,0xc1,0x08};
    if(!object||!Resolve(game,image,"?GetMapImage@gCMapInfo_PS@@QEBAAEBVeCGuiBitmapProxy2@@XZ")||
       !Resolve(game,tip,"?GetToolTip@gCMapInfo_PS@@QEBAAEBVeCLocString@@XZ")||
       !Resolve(game,rotation,"?GetCalcRotation@gCMapInfo_PS@@QEBAAEB_NXZ")||
       !Resolve(engine,bitmapName,"?GetName@eCGuiBitmapProxy2@@QEBA?AVbCString@@XZ")||
       !Resolve(engine,locId,"?GetID@eCLocString@@QEBA?AVbCString@@XZ")||
       !NativeBytes(image,imageCode)||!NativeBytes(tip,tipCode)||!NativeBytes(rotation,rotationCode)||
       !NativeBytes(bitmapName,bitmapCode)||!NativeBytes(locId,locCode))return false;
    void* imageName=nullptr;
    void* tooltipId=nullptr;
    bitmapName(image(object),&imageName);
    locId(tip(object),&tooltipId);
    char imageJson[256]{},tooltipJson[256]{};
    const auto imageText=a.stringText(&imageName),tipText=a.stringText(&tooltipId);
    JsonEscape(imageJson,sizeof(imageJson),imageText?imageText:"");
    JsonEscape(tooltipJson,sizeof(tooltipJson),tipText?tipText:"");
    a.stringFree(&tooltipId);
    a.stringFree(&imageName);
    snprintf(output,size,",\"map_info\":{\"map_image\":\"%s\",\"tool_tip\":\"%s\",\"calc_rotation\":%s}",
        imageJson,tooltipJson,*rotation(object)?"true":"false");
    return true;
}

struct StoryMapApi {
    void* (*construct)(void*)=nullptr;
    void (*destroy)(void*)=nullptr;
    bool (*insertQuest)(void*,const void*)=nullptr;
    int (*count)(const void*)=nullptr;
    bool (*entity)(const void*,int,void**)=nullptr;
    bool (*calculate)(const void*,int,float*,float*,float*)=nullptr;
    void (*setTopLeft)(void*,const float*)=nullptr;
    void (*setBottomRight)(void*,const float*)=nullptr;
};

bool InitStoryMap(StoryMapApi& map) {
    const auto game=GetModuleHandleA("Game.dll");
    if(!g_versionOk||!game)return false;
    const auto base=reinterpret_cast<const uint8_t*>(game);
    const uint8_t allocationCode[]={0xb9,0x80,0,0,0,0xff,0x15,0x1f,0xbb,0x11,0};
    const uint8_t constructCode[]={0x40,0x53,0x48,0x83,0xec,0x20,0x48,0x8b,0xd9,0xff,0x15,0x01,0xc6,0x11,0};
    const uint8_t destroyCode[]={0x40,0x53,0x48,0x83,0xec,0x20,0x48,0x8d,0x05,0x83,0x69,0x55,0,0x48,0x8b,0xd9};
    const uint8_t insertCode[]={0x40,0x55,0x53,0x41,0x54,0x41,0x56,0x48,0x8b,0xec,0x48,0x83,0xec,0x78};
    const uint8_t countCode[]={0x8b,0x41,0x28,0xc3};
    const uint8_t entityCode[]={0x40,0x53,0x48,0x83,0xec,0x20,0x49,0x8b,0xd8,0x48,0x8b,0xc1};
    const uint8_t calcCode[]={0x48,0x89,0x5c,0x24,0x08,0x48,0x89,0x6c,0x24,0x10,0x48,0x89,0x74,0x24,0x18};
    const uint8_t topCode[]={0x89,0x47,0x58},bottomCode[]={0x89,0x47,0x60};
    return Resolve(game,map.construct,"??0gCMap_PS@@QEAA@XZ")&&
        Resolve(game,map.destroy,"??1gCMap_PS@@UEAA@XZ")&&
        Resolve(game,map.insertQuest,"?InsertQuest@gCMap_PS@@QEAA_NAEBVbCString@@@Z")&&
        Resolve(game,map.count,"?GetMarkerCount@gCMap_PS@@QEBAHXZ")&&
        Resolve(game,map.entity,"?GetMarkerEntity@gCMap_PS@@QEBA_NHPEAPEAVeCEntity@@@Z")&&
        Resolve(game,map.calculate,"?CalcMarkerData@gCMap_PS@@QEBA_NHAEAM00@Z")&&
        Resolve(game,map.setTopLeft,"?SetMapTopLeft@gCMap_PS@@QEAAXAEBVbCVector2@@@Z")&&
        Resolve(game,map.setBottomRight,"?SetMapBottomRight@gCMap_PS@@QEAAXAEBVbCVector2@@@Z")&&
        NativeBytes(base+0x99f096,allocationCode)&&NativeBytes(map.construct,constructCode)&&
        NativeBytes(map.destroy,destroyCode)&&
        NativeBytes(map.insertQuest,insertCode)&&NativeBytes(map.count,countCode)&&
        NativeBytes(map.entity,entityCode)&&NativeBytes(map.calculate,calcCode)&&
        NativeBytes(reinterpret_cast<const uint8_t*>(map.setTopLeft)+0x2c,topCode)&&
        NativeBytes(reinterpret_cast<const uint8_t*>(map.setBottomRight)+0x2c,bottomCode);
}

// Use the retail marker code on a private map. Never change the player's map or quest state.
void ProbeStoryQuest(char args[][kArg],int count,char* reply) {
    char world[64]{};
    Entity player;
    a.player(&player);
    constexpr char allowed[]="ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_";
    if(count!=1||!args[0][0]||strspn(args[0],allowed)!=strlen(args[0])||!player.e||a.dialog()||
       !WorldName(world,sizeof(world))||_stricmp(world,"World")) {
        Error(reply,"usage: nav-story-quest QUEST_NAME in a loaded World");return;
    }
    StoryMapApi map{};
    LabelNameApi names{};
    if(!g_idSlot||!InitLabelNames(names)||!InitStoryMap(map)) {
        Error(reply,"quest map ABI differs from Rev.2045");return;
    }
    struct TemporaryMap {
        alignas(16) uint8_t storage[0x80]{};
        const StoryMapApi& api;
        explicit TemporaryMap(const StoryMapApi& map):api(map){api.construct(storage);}
        ~TemporaryMap(){api.destroy(storage);}
    } temporary(map);
    void* object=temporary.storage;
    const float topLeft[2]={-131072.f,131072.f},bottomRight[2]={131072.f,-131072.f};
    map.setTopLeft(object,topLeft);
    map.setBottomRight(object,bottomRight);
    void* name=nullptr;
    names.stringCtor(&name,args[0]);
    const bool inserted=map.insertQuest(object,&name);
    a.stringFree(&name);
    const int markers=map.count(object);
    if(!inserted||markers<0||markers>32){Error(reply,"quest map refused the marker list");return;}
    int used=snprintf(reply,kReply,"{\"ok\":true,\"quest\":\"%s\",\"markers\":[",args[0]);
    for(int i=0;i<markers;++i) {
        void* owner=nullptr;
        map.entity(object,i,&owner);
        char ownerId[96],name[128]{},escaped[256]{};
        NavDoorIdJson(owner?EntityId(owner):nullptr,ownerId);
        Entity entity{owner};
        if(owner)EntityName(entity,name,sizeof(name));
        JsonEscape(escaped,sizeof(escaped),name);
        float projected[3]{};
        const bool found=owner&&map.calculate(object,i,&projected[0],&projected[1],&projected[2]);
        uint32_t bits[3]{};
        memcpy(bits,projected,sizeof(bits));
        used+=snprintf(reply+used,kReply-used,"%s{\"owner\":%s,\"name\":\"%s\",\"projected\":%s,\"projection\":[%u,%u,%u]}",
            i?",":"",ownerId,escaped,found?"true":"false",bits[0],bits[1],bits[2]);
    }
    snprintf(reply+used,kReply-used,"]}");
}
