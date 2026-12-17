#pragma once

// Inspect the live bindings after the world has finished loading.
struct NavDoorApi {
    const void* (*first)(const void*);
    const void* (*second)(const void*);
    void* (*doorPath)(void*);
    void* (*pathDoor)(void*);
    const uint8_t* (*proxyId)(const void*);
    const void* (*geometry)(const void*);
    const void* (*ownerGeometry)(const void*);
    void* (*entity)(void*);
    const Vec3* (*position)(const void*);
};

bool NavDoorInit(NavDoorApi& door) {
    const HMODULE game=GetModuleHandleA("Game.dll"),engine=GetModuleHandleA("Engine.dll");
    if(!g_versionOk||!game||!engine)return false;
    const auto imageSize=[](HMODULE module) {
        const auto base=reinterpret_cast<const uint8_t*>(module);
        const auto headers=reinterpret_cast<const IMAGE_NT_HEADERS*>(
            base+reinterpret_cast<const IMAGE_DOS_HEADER*>(base)->e_lfanew);
        return headers->OptionalHeader.SizeOfImage;
    };
    if(imageSize(game)!=0x1417000||imageSize(engine)!=0xd3a000)return false;
    const uint8_t firstCode[]={0x48,0x8d,0x41,0x20,0xc3};
    const uint8_t secondCode[]={0x48,0x8d,0x41,0x30,0xc3};
    const uint8_t pathCode[]={0x48,0x8d,0x41,0x30,0xc3};
    const uint8_t doorCode[]={0x48,0x81,0xc1,0x00,0x01,0x00,0x00,0x48,0xff,0x25,0x5a,0x33,0x18,0x00};
    const uint8_t proxyIdCode[]={0x48,0x83,0xec,0x28,0x48,0x8b,0x41,0x08,0x48,0x85,0xc0,0x74,0x09,0x48,0x8b,0x40,0x10,0x48,0x83,0xc4,0x28,0xc3};
    const uint8_t geometryCode[]={0x48,0x83,0xec,0x38,0x48,0x8b,0x01,0x48,0x8b,0x50,0x08,0x48,0x8d,0x05,0xde,0xfd,0xff,0xff};
    const uint8_t ownerGeometryCode[]={0xf6,0x41,0x18,0x10,0x75,0x05,0x48,0x8b,0x41,0x10,0xc3};
    const uint8_t proxyEntityCode[]={0x48,0x83,0xec,0x28,0x48,0x8b,0x01,0x48,0x8b,0x50,0x08,0x48,0x8d,0x05,0x7e,0xfa,0xff,0xff};
    const uint8_t positionCode[]={0x48,0x8d,0x81,0x90,0x00,0x00,0x00,0xc3};
    // EnumEntities skips the sector's enabled check for flag 2.
    const uint8_t enumerationCode[]={0x8b,0xc7,0x83,0xe0,0x01,0x3b,0xf8,0x75,0x06,0x80,0x79,0x32,0x00,0x74,0x0f};
    const auto enumeration=reinterpret_cast<const uint8_t*>(a.enumEntities);
    if(!enumeration||!NativeBytes(enumeration+0x4d,enumerationCode))return false;
    return Resolve(game,door.first,"?GetLinkedToEntityProxy@gCNavHelper_PS@@QEBAAEBVeCEntityProxy@@XZ")&&
        Resolve(game,door.second,"?GetLinkedToSecondEntityProxy@gCNavHelper_PS@@QEBAAEBVeCEntityProxy@@XZ")&&
        Resolve(game,door.doorPath,"?GetNavPathEntityProxy@gCDoor_PS@@QEAAAEAVeCEntityProxy@@XZ")&&
        Resolve(game,door.pathDoor,"?GetDoorEntity@gCNavPath_PS@@QEAAPEAVeCEntity@@XZ")&&
        Resolve(engine,door.proxyId,"?GetEntityID@eCEntityProxy@@QEBAAEBVbCPropertyID@@XZ")&&
        Resolve(engine,door.geometry,"?GetGeometryEntity@eCEntityProxy@@QEBAPEBVeCGeometryEntity@@XZ")&&
        Resolve(engine,door.ownerGeometry,"?GetGeometryEntity@eCEntityPropertySet@@QEBAPEBVeCGeometryEntity@@XZ")&&
        Resolve(engine,door.entity,"?GetEntity@eCEntityProxy@@QEAAPEAVeCEntity@@XZ")&&
        Resolve(engine,door.position,"?GetWorldPosition@eCGeometryEntity@@QEBAAEBVbCVector@@XZ")&&
        NativeBytes(door.first,firstCode)&&NativeBytes(door.second,secondCode)&&
        NativeBytes(door.doorPath,pathCode)&&NativeBytes(door.pathDoor,doorCode)&&
        NativeBytes(door.proxyId,proxyIdCode)&&NativeBytes(door.geometry,geometryCode)&&
        NativeBytes(door.ownerGeometry,ownerGeometryCode)&&
        NativeBytes(door.entity,proxyEntityCode)&&NativeBytes(door.position,positionCode);
}

void NavDoorIdJson(const uint8_t* id,char (&json)[96]) {
    const uint8_t empty[16]{};
    if(!id||!memcmp(id,empty,sizeof(empty))) {
        memcpy(json,"null",5);
        return;
    }
    char guid[40];
    FormatGuid(id,guid,sizeof(guid));
    uint32_t metadata;
    memcpy(&metadata,id+16,sizeof(metadata));
    snprintf(json,sizeof(json),"{\"guid\":\"%s\",\"metadata\":%u}",guid,metadata);
}

struct NavDoorMarkerQuery {
    NavArea area{};
    char position[100]="null";
};

bool QueryNavDoorMarker(const NavProbeApi& nav,void* admin,const Vec3& point,
                        NavDoorMarkerQuery& marker,char* reply) {
    if(!std::isfinite(point.x)||!std::isfinite(point.y)||!std::isfinite(point.z)) {
        Error(reply,"nav-door marker position is nonfinite");
        return false;
    }
    // The wrapper and compiler use the same map, booleans false/true and radius -1.
    nav.zone(admin,&point,marker.area.id,&marker.area.path,true);
    snprintf(marker.position,sizeof(marker.position),"[%.9g,%.9g,%.9g]",point.x,point.y,point.z);
    return true;
}

bool NavDoorMarkerPoint(const NavProbeApi& nav,const NavDoorApi& door,void* entity,
                        Vec3& point,char* reply) {
    const void* billboard=nav.property(entity,94);
    Entity markerEntity{entity};
    char name[100]{};
    EntityName(markerEntity,name,sizeof(name));
    if(!billboard||strcmp(name,"Nav_Path_Door_Helper")) {
        Error(reply,"nav-door marker needs a stock Nav_Path_Door_Helper billboard");
        return false;
    }
    const void* marker=door.ownerGeometry(billboard);
    if(!marker) {
        Error(reply,"nav-door marker has no geometry owner");
        return false;
    }
    point=*door.position(marker);
    return true;
}

#include "nav_door_segment.h"

void ProbeStandaloneNavDoorMarker(const NavProbeApi& nav,const NavDoorApi& door,
                                  void* admin,void* entity,char* reply) {
    Vec3 point{};
    NavDoorMarkerQuery observation;
    if(!NavDoorMarkerPoint(nav,door,entity,point,reply)||
       !QueryNavDoorMarker(nav,admin,point,observation,reply))return;
    char id[96],area[96];
    NavDoorIdJson(EntityId(entity),id);
    NavDoorIdJson(observation.area.id,area);
    snprintf(reply,kReply,"{\"ok\":true,\"marker\":%s,\"marker_position\":%s,"
        "\"marker_area\":%s,\"marker_area_is_path\":%s}",
        id,observation.position,area,observation.area.path?"true":"false");
}

void ProbeNavDoor(char args[][kArg],int count,char* reply) {
    const bool markerOnly=count==2&&!strcmp(args[0],"marker");
    const bool compare=count==3&&!strcmp(args[0],"compare");
    if(count!=1&&!markerOnly&&!compare) {
        Error(reply,"usage: nav-door <door-guid>, nav-door marker <marker-guid>, or nav-door compare <door-guid> <marker-guid>");
        return;
    }
    NavProbeApi nav{};
    NavDoorApi door{};
    if(!g_idSlot||!NavProbeInit(nav)||!NavDoorInit(door)) {
        Error(reply,"nav-door API/build unavailable");
        return;
    }
    char world[64]{};
    Entity player;
    a.player(&player);
    if(!player.e||!WorldName(world,sizeof(world))||_stricmp(world,"World")) {
        Error(reply,"nav-door requires a loaded World");
        return;
    }
    void* entity=FindEntity(args[markerOnly||compare?1:0],reply,true);
    if(!entity)return;
    void* admin=nav.admin();
    if(!admin){Error(reply,"navigation admin is unavailable");return;}
    if(markerOnly){ProbeStandaloneNavDoorMarker(nav,door,admin,entity,reply);return;}
    void* doorSet=nav.property(entity,57);
    const void* helper=nav.property(entity,12);
    if(!doorSet||!helper){Error(reply,"nav-door needs Door and NavHelper");return;}
    if(compare){ProbeNavDoorSegment(nav,door,admin,entity,doorSet,args[2],reply);return;}
    const void* markerProxy=door.first(helper);
    void* pathProxy=door.doorPath(doorSet);
    char ownerId[96],markerId[96],secondId[96],pathId[96],areaId[96],reverseId[96];
    NavDoorIdJson(EntityId(entity),ownerId);
    NavDoorIdJson(door.proxyId(markerProxy),markerId);
    NavDoorIdJson(door.proxyId(door.second(helper)),secondId);
    NavDoorIdJson(door.proxyId(pathProxy),pathId);

    const void* marker=door.geometry(markerProxy);
    NavDoorMarkerQuery observation;
    if(marker&&!QueryNavDoorMarker(nav,admin,*door.position(marker),observation,reply))return;
    NavDoorIdJson(observation.area.id,areaId);
    void* path=door.entity(pathProxy);
    void* pathSet=path?nav.property(path,10):nullptr;
    void* reverseDoor=pathSet?door.pathDoor(pathSet):nullptr;
    NavDoorIdJson(reverseDoor?EntityId(reverseDoor):nullptr,reverseId);

    snprintf(reply,kReply,"{\"ok\":true,\"door\":%s,\"first\":%s,\"second\":%s,"
        "\"marker_position\":%s,\"marker_area\":%s,\"marker_area_is_path\":%s,"
        "\"door_path\":%s,\"path_resolved\":%s,\"path_has_nav_path\":%s,\"reciprocal_door\":%s}",
        ownerId,markerId,secondId,observation.position,areaId,observation.area.path?"true":"false",
        pathId,path?"true":"false",pathSet?"true":"false",reverseId);
}
