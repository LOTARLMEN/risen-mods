// Actual spawn handler with fake APIs; no game DLLs loaded, no game files changed.
#include "../mods/live-verbs/main.cpp"
#include <initializer_list>

namespace {
unsigned checks,creates,copies,frees,spawns;
bool hasHero=true,dialog=false,hasWorld=true,sectorReady=true,layerReady=true,contextReady=true,nullResult=false;
bool temporary=true,isNpc=false;
bool climbFlag=false,hasShape=true,processing=true,writeApplies=true;
bool isItem=true,attached=false,owned=false,hasBody=true,bodyPointer=true,physicsEnabled=false,bodySleeping=false,flagsApply=true;
uint32_t bodyFlags=0;
float wakeValue=-1;
char physicsOrder[32]{};
bool scaledPose=false,makeOk=true,attachOk=true,physicalObject=true,physicalValid=true,failNextCreate=false;
int references=0,bodyMakes=0,bodyRemoves=0,physicsCreates=0;
float bodyMass=0;
EnumValue groupValue{nullptr,1,0},shapeType{nullptr,3,0};
EnumValue shapeGroupValue{nullptr,1,0};
bool privateShape=true,shapeDisabled=false,shapeNoResponse=false;
int sweepGroupValues[]={1,6,9,12,20};
SweepGroups sweepGroupList{nullptr,sweepGroupValues,5,5};
bool movementGround=true,doorGround=true;
bool dynamicGround=true,cloneOk=true,addShapeOk=true;
int shapeReferences=0;
bool characterPresent=true,pushIdle=false;
float floorHeight=170;
int floorRefreshes=0,pushWrites=0;
int movementMode=1,modeWrites=0;
EnumValue cloneGroupValue{nullptr,1,0};
void* shapePointers[2]{};
ShapeList shapeList{shapePointers,1,1};
unsigned climbWrites=0;
uint8_t world[128]{};
uint8_t characterState[0x300]{};
void* vtable[42]{};
struct FakeEntity {void** vt=vtable;uint8_t guid[16]{1,2,3,4};} hero,created;
Vec3 heroPos{100,20,200},heroAt{1,0,0},createdPos;
float resultPose[16];
char selected[64];
Entity* Player(Entity* out){out->e=hasHero?&hero:nullptr;return out;}
bool Dialog(){return dialog;}
Vec3* Position(const Entity* e,Vec3* out){*out=e->e==&hero?heroPos:createdPos;return out;}
Vec3* At(const Entity*,Vec3* out){*out=heroAt;return out;}
void* Pose(const Entity*,float* out){memset(out,0,64);out[0]=scaledPose?2.f:1.f;out[5]=out[10]=out[15]=1;out[12]=heroPos.x;out[13]=heroPos.y;out[14]=heroPos.z;return out;}
void MoveTo(Entity*,const float* pose){createdPos={pose[12],pose[13],pose[14]};}
void* World(){return hasWorld?world:nullptr;}
void* Sector(void*){return world;}
bool SectorData(const void*){return sectorReady;}
void* Layer(void*){return layerReady?world:nullptr;}
const void* Context(const void*){return contextReady?world:nullptr;}
Template* Create(Template* t,const char* name){++creates;strcpy_s(selected,name);t->proxy=!strcmp(name,"Missing")?nullptr:&created;return t;}
Template* Copy(Template* to,const Template* from){++copies;to->proxy=from->proxy;return to;}
void Free(Template* t){++frees;t->proxy=nullptr;}
bool Valid(const Template* t){return t->proxy!=nullptr;}
Entity* NativeSpawn(Entity* out,Template* argument,const float* pose,bool temp) {
    ++spawns;temporary=temp;memcpy(resultPose,pose,64);createdPos={pose[12],pose[13],pose[14]};
    Free(argument);out->e=nullResult?nullptr:&created;return out;
}
void* Id(void* p){return static_cast<FakeEntity*>(p)->guid;}
void* Name(const Entity*,void* out){*static_cast<const char**>(out)=selected;return out;}
const char* Text(const void* p){return *static_cast<const char*const*>(p);}
void TextFree(void*){}
bool Item(const Entity*){return isItem&&!isNpc;}
bool Npc(const Entity*){return isNpc;}
bool Processing(const Entity*){return processing;}
bool Attached(Entity*){return attached;}
Entity* Owner(const Entity*,Entity* out){out->e=owned?&hero:nullptr;return out;}
void Enumerate(const void*,bool(*visit)(void*,void*),void* ctx,unsigned long){visit(&created,ctx);}
const void* Shape(const Entity*){return hasShape?world:nullptr;}
const bool* ClimbGet(const void*){return &climbFlag;}
bool ClimbEffective(const void*){return climbFlag;}
void ClimbSet(void*,const bool* value){++climbWrites;if(writeApplies)climbFlag=*value;}
void Order(const char* step){strcat_s(physicsOrder,step);}
bool BodyValid(const Entity*){return hasBody;}
void* Body(const Entity*){return bodyPointer?world:nullptr;}
uint32_t BodyFlags(const Entity*){return bodyFlags;}
void* SetFlags(Entity*,const uint32_t* flags){Order("F");if(flagsApply)bodyFlags=*flags;return nullptr;}
void Stop(void*){Order("S");}
void Enable(void*,const bool* enabled){Order("E");physicsEnabled=*enabled;}
const bool* Enabled(const void*){return &physicsEnabled;}
void Wake(void*,const float* value){Order("W");wakeValue=*value;}
void Sleep(void*,bool value){Order("T");bodySleeping=value;}
void* MakeBody(){++bodyMakes;if(!makeOk)return nullptr;references=1;bodyFlags=0;return world;}
bool AddBody(void*,void*){if(!attachOk)return false;++references;hasBody=true;return true;}
bool RemoveBody(void*,void*){++bodyRemoves;--references;hasBody=false;return true;}
unsigned long ReleaseBody(void* object){return object==world+1?--shapeReferences:--references;}
void Mass(void*,const float* mass){bodyMass=*mass;}
const float* GetMass(const void*){return &bodyMass;}
const ShapeList* Shapes(const void*){return &shapeList;}
const EnumValue* ShapeType(const void*){return &shapeType;}
const EnumValue* Group(const void*){return &groupValue;}
void SetGroup(void* object,const EnumValue* group){(object==world+1?cloneGroupValue:groupValue)=*group;}
void DestroyPhysics(void*){physicalObject=false;}
void CreatePhysics(void*){++physicsCreates;physicalObject=true;physicalValid=!failNextCreate;failNextCreate=false;}
const void* PhysicsObject(const void*){return physicalObject?world:nullptr;}
bool ValidPhysics(const void*){return physicalValid;}
void Enter(void*){}
const EnumValue* ShapeGroup(const void* object){return object==world+1?&cloneGroupValue:&shapeGroupValue;}
void* ShapeOwner(void*){return privateShape?world:nullptr;}
void SetShapeGroup(void*,int from,int to){if(shapeGroupValue.value==unsigned(from))shapeGroupValue.value=to;}
const bool* Disabled(const void*){return &shapeDisabled;}
const bool* NoResponse(const void*){return &shapeNoResponse;}
void* Scene(){return world;}
bool CanCollide(const void*,int first,int second){if(second==1&&first==2)return dynamicGround;if(second==1&&first==6)return movementGround;if(second==1&&first==20)return doorGround;return first!=1||second!=1;}
const SweepGroups* Sweeps(){return &sweepGroupList;}
void* Clone(void*){if(!cloneOk)return nullptr;shapeReferences=1;cloneGroupValue=shapeGroupValue;return world+1;}
int AddShape(void*,void* copy){if(!addShapeOk)return 0;++shapeReferences;shapePointers[1]=copy;shapeList.count=2;return 1;}
void RemoveShape(void*,void*){--shapeReferences;shapeList.count=1;shapePointers[1]=nullptr;}
const void* Character(const Entity*){return characterPresent?characterState:nullptr;}
const float* Spatial(const void*){return &floorHeight;}
void RefreshFloor(void*,bool refresh){if(refresh){++floorRefreshes;floorHeight=70;}}
void CheckChangedStates(void*){characterState[0x1fb]=1;}
int MovementMode(const void*){return movementMode;}
void SetMovementMode(void*,int mode){movementMode=mode;++modeWrites;}
void* GoalGround(const void*){return &created;}
void* ProxyEntity(void*){return &created;}
bool Standing(const void*){return true;}
const bool* PushIdle(const void*){return &pushIdle;}
void SetPushIdle(void*,const bool* enabled){++pushWrites;pushIdle=*enabled;}
void Check(bool good,const char* label){++checks;if(!good){fprintf(stderr,"FAIL: %s\n",label);exit(1);}}
char reply[kReply];
void Call(std::initializer_list<const char*> values) {
    char args[8][kArg]{};int count=0;for(const char* value:values)strcpy_s(args[count++],value);
    creates=copies=frees=spawns=0;reply[0]=0;Spawn(args,count,reply);
}
void Refused(std::initializer_list<const char*> values,const char* why) {
    Call(values);Check(strstr(reply,"\"ok\":false")&&strstr(reply,why)&&!spawns,why);
}
bool Close(float x,float y){return std::fabs(x-y)<0.001f;}
void Climb(const char* value=nullptr) {
    char args[2][kArg]{};strcpy_s(args[0],"{04030201-0000-0000-0000-000000000000}");
    if(value)strcpy_s(args[1],value);
    reply[0]=0;Climbable(args,value?2:1,reply);
}
void Physics(bool frozen) {
    char args[1][kArg]{};strcpy_s(args[0],"{04030201-0000-0000-0000-000000000000}");
    physicsOrder[0]=0;reply[0]=0;FreezeItem(args,1,reply,frozen);
}
void Rigid(const char* mass=nullptr) {
    char args[2][kArg]{};strcpy_s(args[0],"{04030201-0000-0000-0000-000000000000}");
    if(mass)strcpy_s(args[1],mass);
    physicsOrder[0]=0;bodyMakes=bodyRemoves=physicsCreates=0;reply[0]=0;MakeRigid(args,mass?2:1,reply);
}
void Other(void(*handler)(char[][kArg],int,char*),std::initializer_list<const char*> values) {
    char args[8][kArg]{};int count=0;for(const char* value:values)strcpy_s(args[count++],value);
    physicsOrder[0]=0;reply[0]=0;handler(args,count,reply);
}
}
int main() {
    a.player=Player;a.dialog=Dialog;a.position=Position;a.at=At;a.pose=Pose;a.currentWorld=World;
    a.name=Name;a.stringText=Text;a.stringFree=TextFree;a.item=Item;a.npc=Npc;
    s.create=Create;s.copy=Copy;s.free=Free;s.valid=Valid;s.spawn=NativeSpawn;
    s.systemSector=Sector;s.sectorData=SectorData;s.systemLayer=Layer;s.layerContext=Context;
    g_versionOk=true;g_idSlot=41;g_spawnApi=1;vtable[41]=reinterpret_cast<void*>(Id);
    Refused({},"usage");Refused({"Item","1"},"usage");
    g_versionOk=false;Refused({"Item"},"unavailable");g_versionOk=true;
    g_idSlot=0;Refused({"Item"},"unavailable");g_idSlot=41;
    hasHero=false;Refused({"Item"},"no hero");hasHero=true;
    dialog=true;Refused({"Item"},"dialog");dialog=false;
    Refused({"Item.tple"},"exact engine name");Refused({""},"empty");
    Refused({"Item","nan","0","0"},"bad coordinate");
    Refused({"Item","0","0","0","inf"},"bad yaw");
    Refused({"Item","~10001","~0","~0"},"100 m");
    hasWorld=false;Refused({"Item"},"world is not ready");hasWorld=true;
    world[0x71]=1;Refused({"Item"},"world is not ready");world[0x71]=0;
    sectorReady=false;Refused({"Item"},"system sector");sectorReady=true;
    layerReady=false;Refused({"Item"},"system layer");layerReady=true;
    contextReady=false;Refused({"Item"},"system layer");contextReady=true;
    Refused({"Missing"},"not found");Check(creates==1&&copies==0&&frees==1,"invalid template released once");
    Call({"Item"});Check(strstr(reply,"\"ok\":true")&&spawns==1,"one entity created");
    Check(creates==1&&copies==1&&frees==2,"source and consumed copy released exactly once");
    Check(!temporary,"normal world entity requested");
    Check(Close(createdPos.x,400)&&Close(createdPos.y,70)&&Close(createdPos.z,200),"default 3m forward 50cm up");
    Check(Close(resultPose[0],0)&&Close(resultPose[2],-1)&&Close(resultPose[8],1)&&Close(resultPose[15],1),"upright unit-scale yaw");
    Check(strstr(reply,"{04030201-0000-0000-0000-000000000000}")&&strstr(reply,"\"kind\":\"item\""),"GUID and kind in compact reply");
    Call({"Item","~10","~20","~-30","~90"});
    Check(Close(createdPos.x,110)&&Close(createdPos.y,40)&&Close(createdPos.z,170)&&Close(resultPose[10],-1),"relative position and yaw");
    isNpc=true;Call({"Chicken","5","30","40","0"});
    Check(strstr(reply,"\"kind\":\"npc\"")&&Close(createdPos.x,5)&&Close(resultPose[10],1),"absolute NPC placement");
    nullResult=true;Call({"Item"});
    Check(strstr(reply,"engine did not create")&&creates==1&&copies==1&&frees==2,"native failure releases both proxies");
    isNpc=false;createdPos=heroPos;
    a.processing=Processing;a.attached=Attached;a.owner=Owner;a.enumEntities=Enumerate;
    c.shape=Shape;c.get=ClimbGet;c.effective=ClimbEffective;c.set=ClimbSet;g_climbApi=1;
    Climb();Check(strstr(reply,"\"climbable\":false")&&!climbWrites,"query does not mutate");
    Climb("on");Check(climbFlag&&climbWrites==1&&strstr(reply,"\"effective\":true"),"enable and readback");
    Climb("on");Check(climbWrites==1,"idempotent enable avoids notifications");
    Climb("off");Check(!climbFlag&&climbWrites==2,"disable");
    Climb("yes");Check(strstr(reply,"usage")&&climbWrites==2,"invalid flag refused");
    g_versionOk=false;Climb("on");Check(strstr(reply,"unavailable")&&!climbFlag,"unknown build refused");g_versionOk=true;
    dialog=true;Climb("on");Check(strstr(reply,"dialog")&&!climbFlag,"dialog refused");dialog=false;
    hasShape=false;Climb("on");Check(strstr(reply,"no collision shape")&&!climbFlag,"no shape refused");hasShape=true;
    isNpc=true;Climb("on");Check(strstr(reply,"NPC")&&!climbFlag,"NPC refused");isNpc=false;
    processing=false;Climb("on");Check(strstr(reply,"not spawned")&&!climbFlag,"unprocessed entity refused");processing=true;
    createdPos.x+=20000;Climb("on");Check(strstr(reply,"100 m")&&!climbFlag,"distant entity refused");createdPos=heroPos;
    writeApplies=false;Climb("on");Check(strstr(reply,"did not apply")&&!climbFlag,"failed write reported");
    p.bodyValid=BodyValid;p.body=Body;p.flags=BodyFlags;p.setFlags=SetFlags;p.stop=Stop;
    p.enablePhysics=Enable;p.physicsEnabled=Enabled;p.wakeCounter=Wake;p.sleep=Sleep;g_physicsApi=1;
    bodyFlags=0x80000081u;Physics(true);
    Check(strstr(reply,"\"ok\":true")&&bodyFlags==0x8000007fu,"freeze preserves unknown/gravity flags and clears kinematic");
    Check(!strcmp(physicsOrder,"ESFWT")&&physicsEnabled&&bodySleeping&&wakeValue==0,"native freeze order and sleep");
    Physics(false);Check(bodyFlags==0x80000000u&&strstr(reply,"\"gravity\":true"),"release retains unknown flags and clears freeze/kinematic/no-gravity");
    Check(!strcmp(physicsOrder,"ESFWT")&&!bodySleeping&&wakeValue==1&&physicsEnabled,"release wakes enabled actor");
    Physics(false);Check(bodyFlags==0x80000000u&&strstr(reply,"\"ok\":true"),"repeated release succeeds");
    owned=true;Physics(true);Check(strstr(reply,"carried")&&!physicsOrder[0],"owned item refused before physics writes");owned=false;
    attached=true;Physics(true);Check(strstr(reply,"carried")&&!physicsOrder[0],"equipped item refused");attached=false;
    isNpc=true;Physics(true);Check(strstr(reply,"refused")&&!physicsOrder[0],"NPC physics refused");isNpc=false;
    isItem=false;Physics(true);Check(strstr(reply,"refused")&&!physicsOrder[0],"static object physics refused");isItem=true;
    hasBody=false;Physics(true);Check(strstr(reply,"rigid body")&&!physicsOrder[0],"item without body refused");hasBody=true;
    bodyPointer=false;Physics(true);Check(strstr(reply,"unavailable")&&!physicsOrder[0],"missing native body refuses without writes");bodyPointer=true;
    dialog=true;Physics(true);Check(strstr(reply,"dialog")&&!physicsOrder[0],"dialog physics refused");dialog=false;
    g_versionOk=false;Physics(true);Check(strstr(reply,"unavailable")&&!physicsOrder[0],"unknown game build physics refused");g_versionOk=true;
    flagsApply=false;Physics(true);Check(strstr(reply,"did not apply"),"flags readback failure reported");
    flagsApply=true;hasBody=false;isItem=false;a.dynamicVtable=vtable;a.moveTo=MoveTo;g_rigidApi=1;
    d.make=MakeBody;d.add=AddBody;d.remove=RemoveBody;d.release=ReleaseBody;d.mass=Mass;d.getMass=GetMass;
    d.shapes=Shapes;d.type=ShapeType;d.group=Group;d.setGroup=SetGroup;d.destroyPhysics=DestroyPhysics;
    d.createPhysics=CreatePhysics;d.physicsObject=PhysicsObject;d.validPhysics=ValidPhysics;d.enter=Enter;
    d.shapeGroup=ShapeGroup;d.shapeOwner=ShapeOwner;d.setShapeGroup=SetShapeGroup;
    d.disabled=Disabled;d.noResponse=NoResponse;d.scene=Scene;d.canCollide=CanCollide;
    d.sweepGroups=Sweeps;
    d.clone=Clone;d.addShape=AddShape;d.removeShape=RemoveShape;
    shapePointers[0]=world;
    Rigid("nan");Check(strstr(reply,"mass")&&!bodyMakes,"invalid mass refuses before allocation");
    Rigid("0");Check(strstr(reply,"mass")&&!bodyMakes,"non-positive mass refused");
    isNpc=true;Rigid();Check(strstr(reply,"non-NPC")&&!bodyMakes,"NPC body creation refused");isNpc=false;
    scaledPose=true;Rigid();Check(strstr(reply,"unscaled")&&!bodyMakes,"scaled conversion refused");scaledPose=false;
    shapeType.value=1;Rigid();Check(strstr(reply,"box collider")&&!bodyMakes,"triangle mesh conversion refused");shapeType.value=3;
    shapeList.count=2;Rigid();Check(strstr(reply,"box collider")&&!bodyMakes,"compound collider conversion refused");shapeList.count=1;
    privateShape=false;Rigid();Check(strstr(reply,"instance-owned")&&!bodyMakes,"shared collider refused");privateShape=true;
    shapeDisabled=true;Rigid();Check(strstr(reply,"enabled")&&!bodyMakes,"disabled collider refused");shapeDisabled=false;
    shapeNoResponse=true;Rigid();Check(strstr(reply,"enabled")&&!bodyMakes,"trigger-only collider refused");shapeNoResponse=false;
    groupValue.value=6;Rigid();Check(strstr(reply,"Static")&&!bodyMakes,"non-static conversion refused");groupValue.value=1;
    makeOk=false;Rigid();Check(strstr(reply,"could not create")&&!hasBody,"factory failure leaves object alone");makeOk=true;
    attachOk=false;Rigid();Check(strstr(reply,"could not attach")&&references==0&&!hasBody,"attach failure releases factory reference");attachOk=true;
    failNextCreate=true;Rigid();
    Check(strstr(reply,"original static physics restored")&&!hasBody&&groupValue.value==1&&shapeGroupValue.value==1&&references==0&&bodyRemoves==1&&physicsCreates==2,
        "failed actor creation rolls back body/group/actor and both references");
    Rigid();Check(strstr(reply,"\"body_added\":true")&&hasBody&&references==1,"entity owns body after factory reference released");
    Check(bodyMass==25&&groupValue.value==2&&shapeGroupValue.value==1&&shapeList.count==2&&cloneGroupValue.value==2&&shapeReferences==1&&bodyFlags==RisenPhysics::Frozen&&bodySleeping&&physicalValid,"converted body has Static support and Dynamic physical boxes in one actor");
    Rigid();Check(strstr(reply,"already has")&&!bodyMakes&&references==1,"duplicate body addition refused");
    Physics(false);Check(strstr(reply,"\"ok\":true")&&bodyFlags==0&&!bodySleeping,"converted non-item object can release with gravity");
    const char* id="{04030201-0000-0000-0000-000000000000}";
    Other(PhysicsInfo,{id});Check(strstr(reply,"\"static_static\":false")&&strstr(reply,"\"dynamic_static\":true"),"diagnostic reports shape filter matrix without mutation");
    RemoveShape(world,world+1);shapeGroupValue.value=6;cloneOk=false;Other(RepairRigid,{id});
    Check(strstr(reply,"could not clone")&&!physicsOrder[0]&&shapeList.count==1,"clone failure does not change legacy collider");cloneOk=true;
    addShapeOk=false;Other(RepairRigid,{id});
    Check(strstr(reply,"restored original")&&shapeGroupValue.value==6&&shapeList.count==1&&shapeReferences==0,"add-shape failure restores original collider and clone reference");addShapeOk=true;
    failNextCreate=true;Other(RepairRigid,{id});
    Check(strstr(reply,"restored original")&&shapeGroupValue.value==6&&shapeList.count==1&&shapeReferences==0&&physicalValid,"repair actor failure restores original shape and actor");
    dynamicGround=false;Other(RepairRigid,{id});
    Check(strstr(reply,"required Static/Dynamic")&&shapeGroupValue.value==6&&!physicsOrder[0],"unsupported scene refuses without mutation");dynamicGround=true;
    sweepGroupList.count=0;Other(RepairRigid,{id});
    Check(strstr(reply,"required Static/Dynamic")&&!physicsOrder[0],"missing character sweep groups refuse before mutation");sweepGroupList.count=5;
    Other(RepairRigid,{id});
    Check(strstr(reply,"\"ok\":true")&&shapeGroupValue.value==1&&shapeList.count==2&&cloneGroupValue.value==2&&shapeReferences==1&&bodyFlags==RisenPhysics::Frozen,"repair creates Static support plus identical Dynamic physical box");
    Other(RepairRigid,{id});Check(strstr(reply,"one box"),"repeated repair refuses a compound collider without adding more shapes");
    processing=false;createdPos.y=-20000;Other(Recover,{id,"100","120","200"});
    Check(strstr(reply,"\"ok\":true")&&Close(createdPos.y,120)&&bodyFlags==RisenPhysics::Frozen,"recover cached-out fallen body frozen before teleport");
    Check(!strcmp(physicsOrder,"ESFWT"),"recover uses native freeze sequence before move");
    Other(Recover,{id,"nan","120","200"});Check(strstr(reply,"bad coordinate")&&!physicsOrder[0],"invalid recovery coordinate refuses before mutation");
    Other(Recover,{id,"20100","120","200"});Check(strstr(reply,"100 m")&&!physicsOrder[0],"far recovery target refused");
    createdPos.x=20100;Other(Recover,{id,"100","120","200"});Check(strstr(reply,"100 m")&&!physicsOrder[0],"horizontally distant recovery source refused");createdPos=heroPos;
    isNpc=true;Other(Recover,{id,"100","120","200"});Check(strstr(reply,"non-NPC")&&!physicsOrder[0],"NPC recovery refused");isNpc=false;
    hasBody=false;Other(Recover,{id,"100","120","200"});Check(strstr(reply,"with a body")&&!physicsOrder[0],"bodyless recovery refused");hasBody=true;
    d.character=Character;d.spatial=Spatial;d.refreshFloor=RefreshFloor;d.goalGround=GoalGround;d.standing=Standing;
    d.movementMode=MovementMode;d.setMovementMode=SetMovementMode;
    d.pushIdle=PushIdle;d.setPushIdle=SetPushIdle;d.proxyEntity=ProxyEntity;d.checkChangedStates=CheckChangedStates;characterState[0x1fb]=0;
    Other(FloorInfo,{});if(!(strstr(reply,"170.00")&&strstr(reply,"\"standing\":true")&&strstr(reply,"\"support_changed_1fb\":false")&&strstr(reply,"\"same_ground\":true")&&!floorRefreshes&&!pushWrites))fprintf(stderr,"reply=%s refreshes=%d writes=%d\\n",reply,floorRefreshes,pushWrites);Check(strstr(reply,"170.00")&&strstr(reply,"\"standing\":true")&&strstr(reply,"\"support_changed_1fb\":false")&&strstr(reply,"\"same_ground\":true")&&!floorRefreshes&&!pushWrites,"floor query reports support state without mutation");
    Other(FloorInfo,{"refresh"});Check(floorRefreshes==1&&floorHeight==70&&strstr(reply,"\"cached_floor_y\":170.00"),"explicit native refresh reports cached and refreshed heights");
    Other(FloorInfo,{"check"});Check(strstr(reply,"\"support_changed_1fb\":true"),"explicit native support-state check is exposed");
    Other(FloorInfo,{"idle-on"});Check(pushIdle&&pushWrites==1&&floorRefreshes==1,"idle pushing option uses native setter only");
    Other(FloorInfo,{"idle-off"});Check(!pushIdle&&pushWrites==2,"idle pushing option can restore original setting");
    Other(FloorInfo,{"invalid"});Check(strstr(reply,"usage")&&pushWrites==2&&floorRefreshes==1,"invalid floor action refuses before mutation");
    characterPresent=false;Other(FloorInfo,{"refresh"});Check(strstr(reply,"no character")&&floorRefreshes==1,"missing character movement refuses");characterPresent=true;
    dialog=true;Other(FloorInfo,{"refresh"});Check(strstr(reply,"no dialog")&&floorRefreshes==1,"floor action refuses dialog");dialog=false;
    Other(FloorInfo,{"wake"});Check(movementMode==4&&modeWrites==1&&strstr(reply,"\"movement_mode\":4"),"wake uses native locomotion mode setter");
    Other(FloorInfo,{"wake"});Check(modeWrites==1&&strstr(reply,"requires native idle"),"wake refuses non-idle movement");
    printf("live bridge object controls: %u checks passed\n",checks);return 0;
}
