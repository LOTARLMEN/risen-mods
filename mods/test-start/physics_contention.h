#pragma once

using SceneLockCall = bool (*)(void*);
using TestHandle = std::unique_ptr<void, decltype(&CloseHandle)>;
constexpr DWORD kPhysicsLockTimeoutMs = 1500;

struct PhysicsLockFixture {
    void* lock;
    SceneLockCall acquire;
    SceneLockCall release;
    HANDLE ready;
    HANDLE finish;
    bool acquired = false;
    bool released = false;
};

DWORD WINAPI HoldPhysicsLock(void* data)
{
    auto& fixture = *static_cast<PhysicsLockFixture*>(data);
    fixture.acquired = fixture.acquire(fixture.lock);
    SetEvent(fixture.ready);
    if (fixture.acquired) {
        const DWORD wait = WaitForSingleObject(fixture.finish, kPhysicsLockTimeoutMs);
        const bool released = fixture.release(fixture.lock);
        fixture.released = wait == WAIT_OBJECT_0 && released;
    }
    return 0;
}

bool WithHeldPhysicsLock(void* lock, SceneLockCall acquire, SceneLockCall release,
    bool (*notify)(void*), void* data, DWORD& ownerThread)
{
    TestHandle ready(CreateEventW(nullptr, FALSE, FALSE, nullptr), CloseHandle);
    TestHandle finish(CreateEventW(nullptr, FALSE, FALSE, nullptr), CloseHandle);
    if (!ready || !finish)
        return false;
    PhysicsLockFixture fixture{lock, acquire, release, ready.get(), finish.get()};
    DWORD workerId = 0;
    TestHandle worker(CreateThread(nullptr, 0, HoldPhysicsLock, &fixture, 0, &workerId), CloseHandle);
    if (!worker)
        return false;

    const bool notified = WaitForSingleObject(ready.get(), kPhysicsLockTimeoutMs) == WAIT_OBJECT_0 &&
        fixture.acquired && notify(data);
    SetEvent(finish.get());
    // Join before the game thread fetches results or releases the scene.
    WaitForSingleObject(worker.get(), INFINITE);
    if (!notified || !fixture.released)
        return false;
    ownerThread = workerId;
    return true;
}

bool WithPhysicsSceneContention(void* sdkScene, bool (*notify)(void*), void* data, DWORD* ownerThread)
{
    const auto engine = reinterpret_cast<const uint8_t*>(GetModuleHandleA("Engine.dll"));
    if (!engine || !sdkScene || !notify || !ownerThread)
        return false;
    const auto dos = reinterpret_cast<const IMAGE_DOS_HEADER*>(engine);
    const auto headers = reinterpret_cast<const IMAGE_NT_HEADERS*>(engine + dos->e_lfanew);
    if (headers->FileHeader.TimeDateStamp != 0x63ca945d || headers->OptionalHeader.SizeOfImage != 0xd3a000)
        return false;
    constexpr uint8_t acquireCall[] = {0x48,0x8b,0x49,0x20,0xe8,0x3e,0xd3,0xfd,0xff};
    constexpr uint8_t releaseCall[] = {0x48,0x8b,0x4b,0x20,0xe8,0xa1,0xd3,0xfd,0xff};
    constexpr uint8_t claim[] = {0xf0,0x0f,0xb1,0x7a,0x28,0x74,0x1b};
    constexpr uint8_t release[] = {0xf0,0x44,0x0f,0xb1,0x42,0x28};
    const auto table = *static_cast<const void* const* const*>(sdkScene);
    if (static_cast<const void*>(table) != engine + 0x836918 || table[0x460 / 8] != engine + 0x3019f0 ||
        !Matches(engine, 0x3019f9, acquireCall, sizeof(acquireCall)) ||
        !Matches(engine, 0x301a06, releaseCall, sizeof(releaseCall)) ||
        !Matches(engine, 0x2ded57, claim, sizeof(claim)) || !Matches(engine, 0x2dedbf, release, sizeof(release)))
        return false;
    void* lock = *reinterpret_cast<void* const*>(static_cast<const uint8_t*>(sdkScene) + 0x20);
    if (!lock || !*static_cast<void* const*>(lock))
        return false;
    return WithHeldPhysicsLock(lock, reinterpret_cast<SceneLockCall>(engine + 0x2ded40),
        reinterpret_cast<SceneLockCall>(engine + 0x2dedb0), notify, data, *ownerThread);
}
