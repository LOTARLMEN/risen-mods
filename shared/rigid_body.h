#pragma once
#include <cstdint>

// World Debug and hot-reloadable bridge commands use the same native actor/property sequence.
// Api supplies function pointers; Entity is the one-pointer Script wrapper. No retained game objects.
namespace RisenPhysics {
constexpr uint32_t Frozen=0x7e,Kinematic=0x80,NoGravity=1;
inline uint32_t Flags(uint32_t old,bool frozen) {
    return frozen?((old&~Kinematic)|Frozen):(old&~(Frozen|Kinematic|NoGravity));
}
template<class Api,class Entity> bool SetFrozen(Api& api,Entity& entity,bool frozen) {
    void* body=api.body(&entity);if(!body)return false;
    const bool enabled=true;api.enablePhysics(body,&enabled);api.stop(body);
    const uint32_t flags=Flags(api.flags(&entity),frozen);
    api.setFlags(&entity,&flags); // serialized property + buffered actor flags via native notification
    const float wake=frozen?0.f:1.f;api.wakeCounter(body,&wake);api.sleep(body,frozen);
    return true;
}
}
