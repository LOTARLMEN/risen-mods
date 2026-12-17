// Isolated tests for stale list entries. No game process or memory access outside this test.
#include <windows.h>
#include <cassert>
#include <cstdio>
#include "../mods/autoloot/game.cpp"
// Exercise the real message handlers with a simulated engine instead of loading the game.
#define GameApiInit() true
#include "../mods/autoloot/main.cpp"
#undef GameApiInit

bool InstallFocusNameHook(FocusSuffixFn) { return false; }

static void* registered;
static LootId expected{42};
static int lookups;
static void* hero;
static LootId heroId{11};
static bool isLoading, removeDuringPlunder, knockedOut, armed;
static int distanceCalls, transfers;

static void* Lookup(void*, const LootPropertyId* key, int)
{
    ++lookups;
    assert(!key->hash);
    if (key->core == heroId)
        return hero;
    return key->core == expected ? registered : nullptr;
}

static bool Read(const void* src, void* dest, size_t size)
{
    SIZE_T copied = 0;
    return ReadProcessMemory(GetCurrentProcess(), src, dest, size, &copied) && copied == size;
}

int main()
{
    struct Registration { uint64_t unused[2]; const LootId* key; } reg{{}, &expected};
    struct Object { void* table; char padding[0x1c8 - sizeof(void*)]; Registration* record; } object{};
    int table, other;
    LootScene scene{&scene, &table, Lookup, Read};
    Entity e{&object};
    LootId id;
    registered = e.e;
    assert(!scene.identify({}, id));
    assert(!scene.identify({reinterpret_cast<void*>(4)}, id));
    object.table = &other;
    assert(!scene.identify(e, id));
    object.table = &table;
    assert(!scene.identify(e, id));
    object.record = reinterpret_cast<Registration*>(4);
    assert(!scene.identify(e, id));
    object.record = &reg;
    reg.key = nullptr;
    assert(!scene.identify(e, id));
    LootId zero{};
    reg.key = &zero;
    assert(!scene.identify(e, id));
    assert(!lookups);
    reg.key = &expected;
    assert(scene.identify(e, id) && id == expected);
    registered = nullptr;
    assert(!scene.matches(e, id));
    registered = &other;
    assert(!scene.matches(e, id));
    registered = e.e;
    expected[0]++;
    assert(!scene.matches(e, id));
    assert(scene.matches(e, expected));
    scene.scene = nullptr;
    assert(!scene.matches(e, expected));
    puts("AutoLoot: unreadable, wrong type, broken registration, removed, replaced and reused targets OK");

    Registration playerReg{{}, &heroId};
    Object player{&table, {}, &playerReg};
    hero = &player;
    dynamicTable = &table;
    sceneTable = &other;
    moduleAdmin = session = []() -> void* { return &sceneTable; };
    moduleCount = [](const void*) { return 1; };
    moduleAt = [](const void*, int) -> void* { return &sceneTable; };
    lookup = Lookup;
    running = [](const void*) { return true; };
    loading = [](const void*) { return isLoading; };
    Entity entries[] = {{hero}, {reinterpret_cast<void*>(4)}, e, e};
    EntityArray all{entries, 4, 4};
    g_game.entities = &all;
    g_game.updateEntityLists = []() {};
    g_game.getPlayer = [](Entity* p) { p->e = hero; return p; };
    g_game.worldFocus = [](const void*, Entity* p) { p->e = registered; return p; };
    g_game.isDialogCamera = []() { return false; };
    g_game.combatValid = [](const Entity*) { return armed; };
    g_game.combatMode = [](const Entity*) { return 1; };
    g_game.distanceTo = [](const Entity*, const Entity* p) {
        assert(p->e == registered && registered);
        ++distanceCalls;
        return 20.f;
    };
    g_game.isDead = [](const Entity* p) { return p->e != hero && !knockedOut; };
    g_game.isDown = [](const Entity*) { return knockedOut; };
    g_game.isNpc = g_game.invValid = [](const Entity* p) { assert(p->e == registered && registered); return true; };
    g_game.isItem = g_game.lockValid = [](const Entity*) { return false; };
    g_game.invStackCount = [](const Entity* p) { assert(p->e == registered && registered); return 1; };
    g_game.canInteractWith = [](Entity*, Entity*) {
        if (removeDuringPlunder) registered = nullptr;
        return true;
    };
    g_game.invTemplateItem = [](const Entity*, Entity* tpl, int) { return tpl; };
    g_game.getName = [](const Entity*, void* s) { return s; };
    g_game.stringText = [](const void*) { return "Test"; };
    g_game.stringNew = [](void* s, const char*) { return s; };
    g_game.stringFree = [](void*) {};
    g_game.proxyNew = [](void* p, const void*) { return p; };
    g_game.proxyCall = [](const void*, void*, void* target, int64_t) -> int64_t {
        assert(target && target == registered);
        ++transfers;
        registered = nullptr;
        return armed ? 0 : 1;
    };
    g_game.getPosition = [](const Entity* p, Vec3* pos) { assert(p->e == registered && registered); return pos; };
    g_game.physicsScene = []() -> void* { return nullptr; };
    g_autoActive = true;
    g_config.autoQuest = true;
    g_config.autoBodies = false;
    AutoLootTick();
    assert(!transfers && distanceCalls == 2);
    g_config.autoBodies = true;
    removeDuringPlunder = true;
    AutoLootTick();
    assert(!registered && !transfers);
    removeDuringPlunder = false;
    registered = e.e;
    AutoLootTick();
    AutoLootTick();
    assert(!registered && transfers == 1 && distanceCalls == 6);
    isLoading = true;
    HookedWndProc(nullptr, WM_LOOT_AUTO_TICK, 0, 0);
    assert(g_looted.empty());
    isLoading = false;
    registered = e.e;
    armed = true;
    AutoLootTick();
    assert(!registered && transfers == 2);
    armed = false;
    registered = e.e;
    QuickLoot(false);
    assert(!registered && transfers == 3);
    registered = e.e;
    knockedOut = true;
    QuickLoot(false);
    assert(!registered && transfers == 4);
    registered = e.e;
    HookedWndProc(nullptr, WM_LOOT_AUTO_TICK, 0, static_cast<DWORD>(GetTickCount() - 1500));
    assert(registered && g_looted.empty() && transfers == 4);
    puts("AutoLoot and QuickLoot: duplicate entries, plunder removal, combat, corpse, knockout, load and stale tick OK");
}
