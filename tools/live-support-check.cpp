// Exercise the actual host callback with fake native APIs. No game files/loaded modules touched.
#include "../mods/live-bridge/support.cpp"
#include <cstdlib>
#include <initializer_list>

namespace {
using namespace MovingSupport;
unsigned checks,dirtyCalls,modeWrites,forwards;
uint32_t flags=0x12345678;
alignas(16) uint8_t character[0x300]{};
float matrix[16]{};
int hero,crate,npc,mode=1;
bool hasHero=true,hasCharacter=true,hasBody=true,dialog=false;
void* ground=&crate;
Entity* Player(Entity* out){out->e=hasHero?&hero:nullptr;return out;}
bool Dialog(){return dialog;}
const void* Character(const Entity*){return hasCharacter?character:nullptr;}
const float* Spatial(const void*){return reinterpret_cast<const float*>(character+0x130);}
int Mode(const void*){return mode;}
void SetMode(void* ps,int value){if(ps!=character||value!=4)exit(4);mode=value;++modeWrites;}
void* Proxy(void* proxy){if(proxy!=character+0x160)exit(2);return ground;}
const void* Property(const void* entity,int type){return entity==&crate&&type==13&&hasBody?&crate:nullptr;}
const float* Matrix(const void*){return matrix;}
bool Equal(const float* first,const float* second){return !memcmp(first,second,64);}
void Dirty(void* ps,bool immediate){if(ps!=character||immediate)exit(3);++dirtyCalls;character[0x174]|=2;}
uint32_t* Original(void*){++forwards;return &flags;}
void Check(bool ok,const char* name){++checks;if(!ok){fprintf(stderr,"FAIL: %s\n",name);exit(1);}}
void Tick(void* entity=&hero,uintptr_t caller=0x1234){BeforeProcess(entity,caller);}
}
int main(){
    using namespace MovingSupport;
    api={Player,Dialog,Character,Spatial,Mode,SetMode,Proxy,Property,Matrix,Equal,Dirty};
    original=Original;site=0x1234;installed=1;
    auto saved=reinterpret_cast<float*>(character+0x210);
    matrix[0]=matrix[5]=matrix[10]=matrix[15]=1;
    memcpy(saved,matrix,64);
    Tick();Check(!dirtyCalls,"unchanged rigid support keeps idle fast path");
    matrix[13]=-1;Tick();Check(dirtyCalls==1&&character[0x174]==2,"falling support invalidates cache without immediate floor query");
    Check(mode==4&&modeWrites==1,"moving support leaves idle via the native mode setter");
    mode=1; // native locomotion returns to idle after reaching the floor
    memcpy(saved,matrix,64);Tick();Check(dirtyCalls==1,"native saved pose ends invalidation after landing");
    matrix[0]=0;matrix[2]=1;Tick();Check(dirtyCalls==2,"rotating support triggers native update");
    mode=1;
    Tick(&npc);Tick(&hero,0xbeef);Check(dirtyCalls==2,"other characters and callers are excluded");
    for(int m:{0,4,6,7,13,14}){mode=m;Tick();}mode=1;
    Check(dirtyCalls==2,"airborne/climbing/swimming modes excluded");
    ground=nullptr;Tick();ground=&hero;Tick();ground=&crate;
    hasBody=false;Tick();hasBody=true;Check(dirtyCalls==2,"missing/static/self support excluded");
    hasHero=false;Tick();hasHero=true;hasCharacter=false;Tick();hasCharacter=true;
    dialog=true;Tick();dialog=false;Check(dirtyCalls==2,"missing hero/movement and dialogs excluded");
    enabled=false;Tick();enabled=true;Check(dirtyCalls==2,"disabled experiment leaves native behavior");
    // Real hook entered from a different caller: returns the original reference, preserving all bits.
    Check(Flags(&hero)==&flags&&flags==0x12345678&&forwards==1&&dirtyCalls==2,"hook forwards original flags/reference unchanged");
    LiveRequest r{};strcpy_s(r.cmd,"support");char reply[512];
    r.count=1;strcpy_s(r.args[0],"off");LiveSupportCommand(r,reply,sizeof(reply));
    Check(!enabled&&strstr(reply,"\"enabled\":false"),"support off is reversible");
    strcpy_s(r.args[0],"invalid");LiveSupportCommand(r,reply,sizeof(reply));
    Check(!enabled&&strstr(reply,"usage"),"invalid command cannot enable hook");
    strcpy_s(r.args[0],"on");LiveSupportCommand(r,reply,sizeof(reply));
    Check(enabled&&strstr(reply,"\"floor_invalidations\":2"),"support on retains diagnostic counters");
    installed=-1;LiveSupportCommand(r,reply,sizeof(reply));Check(strstr(reply,"unavailable"),"unsupported build refuses control");
    printf("%u moving support checks passed\n",checks);return 0;
}
