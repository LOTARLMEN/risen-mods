// Savegame load trace (developer tool, not for release; off unless [Trace] Enabled=1 in mods\save_trace.ini).
// Observes the native load path from notes/savegames.md ("Native порядок загрузки") for task 1.4 of
// openspec/changes/editor-core-world-dependencies:
//  - gCDynamicLayer::ReadSaveGame (Game vtable slot +0x190): GetFileName, IsSysTempLayer, context +0x30 and
//    whether the saved block was found (= the context read below ran);
//  - eCEntityDynamicContext::ReadSaveGame (slot +0x120 of the Engine vtable and of Game's copy): one call per
//    found block;
//  - per record: the context read's own g_GetHashValue<bCPropertyID> import calls, filtered by return address,
//    point at the 65-byte record header on its stack. Before the native lookup we resolve self/parent/creator
//    with eCSceneAdmin::GetEntity; after the record (next record or block end) we check whether the spawned
//    self GUID became findable.
// Output: mods\save_trace.log (previous run: save_trace.prev.log). Game pointers are used only inside the
// synchronous native call that passed them; nothing is kept between calls.

#include "save_trace.h"
#include "common.h"
#include <intrin.h>
#include <cstdarg>
#include <cstdio>
#include <cstring>

namespace {

struct PropertyId { GUID guid; DWORD extra; };
static_assert(sizeof(PropertyId) == 20, "bCPropertyID is GUID + extra");

// Rev.2045 identity and sites; tools/check-save-trace.py checks the same table against the installed DLLs.
constexpr DWORD kEngineStamp = 0x63ca945d, kEngineSize = 0xd3a000, kGameStamp = 0x63c9aff6, kGameSize = 0x1417000;
constexpr ULONG64 kLayerSlot = 0xf30488 + 0x190, kLayerRead = 0x8cfb10;     // ??_7gCDynamicLayer@@6B@
constexpr ULONG64 kContextSlot = 0x9cf840 + 0x120, kContextRead = 0x69bde0; // ??_7eCEntityDynamicContext@@6B@
// Game.dll has its own (unexported) copy of that vtable and creates the layers' contexts with it; its slot
// holds a thunk jmp [IAT] to the same Engine function. In game 2026-10-22 only this copy was called.
constexpr ULONG64 kGameContextSlot = 0xf2fcb8 + 0x120, kGameContextThunk = 0x782465, kGameContextIat = 0xabc240;
constexpr ULONG64 kHashIat = 0x803f88;
constexpr ULONG64 kAfterSelfHash = 0x69bf79, kAfterParentHash = 0x69c01c;
constexpr size_t kParent = 0x14, kCreator = 0x28, kFlag = 0x3c, kSize = 0x3d;
const char kHashName[] = "??$g_GetHashValue@VbCPropertyID@@@@YAKAEBVbCPropertyID@@@Z";

struct Site { bool game; ULONG64 rva; const char* bytes; };
const Site kSites[] = {
    {false, 0x69bef0, "488d55c7"},       // record header read into rbp-39h
    {false, 0x69bef8, "41b841000000"},   // 65 bytes
    {false, 0x69bf5a, "807d0300"},       // flag at header+0x3c
    {false, 0x69bf69, "488d4dc7"},       // flag 1: self lookup, argument = header
    {false, 0x69bf73, "ff150f801600"},   // -> g_GetHashValue import
    {false, 0x69c00c, "488d4ddb"},       // flag 0: parent lookup, argument = header+0x14
    {false, 0x69c016, "ff156c7f1600"},
    {false, 0x69c07a, "488d4def"},       // creator lookup, argument = header+0x28
    {false, 0x69c084, "ff15fe7e1600"},
    {true, 0x8cfb3d, "48837e3000"},      // layer read skips a layer without context +0x30
    {true, 0x8cfb76, "8b4510"},          // saved map: bucket count +0x10
    {true, 0x8cfb81, "488b5d08"},        // buckets +0x08
    {true, 0x8cfba1, "488b5b10"},        // node next +0x10
    {true, 0x8cfc03, "448b7b08"},        // node offset +0x08 (key bCString at +0x00)
    {true, 0x8cfbd7, "488b4e30"},        // context = layer +0x30
    {true, 0x8cfbe1, "ff9020010000"},    // context vtable +0x120
    {true, 0x995f6a, "ff9090010000"},    // gCWorld::ReadSaveGame -> layer vtable +0x190
    {true, 0x782465, "ff25d59d3300"},    // Game context vtable thunk -> jmp [IAT +0xabc240]
};

struct Api {
    void* (*fileName)(const void* layer, void* result);
    bool (*sysTemp)(const void* layer);
    const char* (*text)(const void* string);
    void (*freeString)(void* string);
    void* (*lookup)(void* scene, const PropertyId* id, int type);
    void* (*moduleAdmin)();
    int (*moduleCount)(void* admin);
    void* (*moduleAt)(void* admin, int index);
    void* sceneVtable;
} g_api;
ULONG64 g_engine;
bool (*g_layerRead)(void*, void*, const void*, __int64);
int (*g_contextRead)(void*, void*);
unsigned long (*g_hash)(const PropertyId*);

char g_tracePath[MAX_PATH];
CRITICAL_SECTION g_bufLock;
char g_buf[1 << 16];
size_t g_bufLen;

struct Layer { unsigned index; bool block; unsigned records, own, spawn, visibleAfter; };
struct Pending { bool active; unsigned index; PropertyId self; };
unsigned g_load, g_layers;
ULONG64 g_lastTick;
const void* g_lastMap;
thread_local Layer* t_layer;
thread_local void* t_scene;
thread_local bool t_inContext, t_busy;
thread_local Pending t_pending;

void Flush()
{
    EnterCriticalSection(&g_bufLock);
    FILE* f = nullptr;
    if (g_bufLen && fopen_s(&f, g_tracePath, "ab") == 0 && f) {
        fwrite(g_buf, 1, g_bufLen, f);
        fclose(f);
    }
    g_bufLen = 0;
    LeaveCriticalSection(&g_bufLock);
}

void Append(const char* fmt, ...)
{
    char line[1024];
    va_list args;
    va_start(args, fmt);
    int n = vsnprintf(line, sizeof(line), fmt, args);
    va_end(args);
    if (n <= 0)
        return;
    if (n >= int(sizeof(line)))
        n = int(sizeof(line)) - 1;
    if (g_bufLen + n + 1 > sizeof(g_buf))
        Flush();
    EnterCriticalSection(&g_bufLock);
    memcpy(g_buf + g_bufLen, line, n);
    g_bufLen += n;
    g_buf[g_bufLen++] = '\n';
    LeaveCriticalSection(&g_bufLock);
}

// Same spelling as the Rust tools: {XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}/extra.
const char* Format(const PropertyId& id, char (&out)[56])
{
    const GUID& g = id.guid;
    snprintf(out, sizeof(out), "{%08lX-%04X-%04X-%02X%02X-%02X%02X%02X%02X%02X%02X}/%lu", g.Data1, g.Data2,
             g.Data3, g.Data4[0], g.Data4[1], g.Data4[2], g.Data4[3], g.Data4[4], g.Data4[5], g.Data4[6],
             g.Data4[7], id.extra);
    return out;
}

void CopyText(const void* string, char* out, size_t size)
{
    const char* s = g_api.text(string);
    snprintf(out, size, "%s", s ? s : "");
}

void* SceneAdmin()
{
    void* admin = g_api.moduleAdmin();
    if (!admin)
        return nullptr;
    int n = g_api.moduleCount(admin);
    if (n < 0 || n > 512)
        return nullptr;
    for (int i = 0; i < n; ++i)
        if (void* m = g_api.moduleAt(admin, i); m && *static_cast<void**>(m) == g_api.sceneVtable)
            return m;
    return nullptr;
}

// 1/0 = found/missing, -1 = no scene admin. Same steps as the native read: map node, then for self/parent
// the node's vtable +0xF8 query (a template node answers null there, a dynamic entity itself).
int Visible(const PropertyId& id, bool query)
{
    if (!t_scene)
        return -1;
    t_busy = true;
    void* node = g_api.lookup(t_scene, &id, 0);
    if (node && query)
        node = (*reinterpret_cast<void* (**)(void*)>(*static_cast<ULONG64*>(node) + 0xf8))(node);
    t_busy = false;
    return node != nullptr;
}

void FinishPending()
{
    if (!t_pending.active)
        return;
    t_pending.active = false;
    char self[56];
    int visible = Visible(t_pending.self, true);
    t_layer->visibleAfter += visible == 1;
    Append("after load=%u layer=%u #%u self=%s visible=%d", g_load, t_layer->index, t_pending.index,
           Format(t_pending.self, self), visible);
}

void OnRecord(const BYTE* header, bool own)
{
    FinishPending();
    PropertyId self, parent, creator;
    DWORD size;
    memcpy(&self, header, sizeof(self));
    memcpy(&parent, header + kParent, sizeof(parent));
    memcpy(&creator, header + kCreator, sizeof(creator));
    memcpy(&size, header + kSize, sizeof(size));
    const unsigned index = t_layer->records++;
    if (header[kFlag] != (own ? 1 : 0)) {
        Append("record load=%u layer=%u #%u unexpected flag=%u on the %s path; skipped", g_load, t_layer->index,
               index, header[kFlag], own ? "self" : "spawn");
        return;
    }
    own ? ++t_layer->own : ++t_layer->spawn;
    char s[56], p[56], c[56];
    Append("record load=%u layer=%u #%u flag=%u size=%lu self=%s self_before=%d parent=%s parent_before=%d "
           "creator=%s creator_before=%d", g_load, t_layer->index, index, header[kFlag], size, Format(self, s),
           Visible(self, true), Format(parent, p), Visible(parent, true), Format(creator, c),
           Visible(creator, false));
    if (!own)
        t_pending = {true, index, self};
}

void Dispatch(ULONG64 returnAddress, const PropertyId* id)
{
    if (!t_inContext || t_busy)
        return;
    const ULONG64 rva = returnAddress - g_engine;
    if (rva == kAfterSelfHash)
        OnRecord(reinterpret_cast<const BYTE*>(id), true);
    else if (rva == kAfterParentHash)
        OnRecord(reinterpret_cast<const BYTE*>(id) - kParent, false);
}

unsigned long Hash(const PropertyId* id)
{
    Dispatch(reinterpret_cast<ULONG64>(_ReturnAddress()), id);
    return g_hash(id);
}

int ContextRead(void* context, void* stream)
{
    Layer outside = {};
    Layer* const previousLayer = t_layer;
    void* const previousScene = t_scene;
    const bool previousIn = t_inContext;
    const Pending previousPending = t_pending;
    Layer* layer = previousLayer ? previousLayer : &outside;
    layer->block = true;
    t_layer = layer;
    t_scene = SceneAdmin();
    t_inContext = true;
    t_pending = {};
    if (!t_scene)
        Append("context load=%u layer=%u: eCSceneAdmin not found, lookups unknown (-1)", g_load, layer->index);
    int result = 0;
    __try {
        result = g_contextRead(context, stream);
        FinishPending();
    } __finally {
        t_layer = previousLayer;
        t_scene = previousScene;
        t_inContext = previousIn;
        t_pending = previousPending;
    }
    if (layer == &outside)
        Append("context outside a layer read: records=%u own=%u spawn=%u visible_after=%u", outside.records,
               outside.own, outside.spawn, outside.visibleAfter);
    return result;
}

// Saved block index of this load, in hash order (one line per key, exact spelling).
void DumpMap(const void* map)
{
    const auto* bytes = static_cast<const BYTE*>(map);
    void* const* buckets = *reinterpret_cast<void* const*const*>(bytes + 0x08);
    const DWORD count = *reinterpret_cast<const DWORD*>(bytes + 0x10);
    unsigned keys = 0;
    for (DWORD i = 0; buckets && i < count; ++i)
        for (const BYTE* node = static_cast<const BYTE*>(buckets[i]); node && keys < 100000;
             node = *reinterpret_cast<const BYTE* const*>(node + 0x10), ++keys) {
            char key[260];
            CopyText(node, key, sizeof(key));
            Append("block load=%u key=\"%s\" offset=%lu", g_load, key, *reinterpret_cast<const DWORD*>(node + 0x08));
        }
    Append("blocks load=%u count=%u buckets=%lu", g_load, keys, count);
}

bool LayerRead(void* layer, void* stream, const void* map, __int64 base)
{
    const ULONG64 now = GetTickCount64();
    if (map != g_lastMap || now - g_lastTick > 3000) {
        ++g_load;
        g_layers = 0;
        Append("load #%u tick=%llu", g_load, now);
        DumpMap(map);
    }
    g_lastMap = map;
    Layer state = {++g_layers};
    char name[260];
    alignas(8) unsigned char file[16] = {};
    g_api.fileName(layer, file);
    CopyText(file, name, sizeof(name));
    g_api.freeString(file);
    const bool temp = g_api.sysTemp(layer);
    const bool context = *reinterpret_cast<void* const*>(static_cast<const BYTE*>(layer) + 0x30) != nullptr;
    Append("layer load=%u #%u begin file=\"%s\" systemp=%d context=%d", g_load, state.index, name, temp, context);
    Layer* const previous = t_layer;
    t_layer = &state;
    bool result = false, complete = false;
    __try {
        result = g_layerRead(layer, stream, map, base);
        complete = true;
    } __finally {
        t_layer = previous;
        Append("layer load=%u #%u %s file=\"%s\" block=%d records=%u own=%u spawn=%u visible_after=%u", g_load,
               state.index, complete ? "end" : "unwind", name, state.block, state.records, state.own, state.spawn,
               state.visibleAfter);
        g_lastTick = GetTickCount64();
        Flush();
    }
    return result;
}

bool Version(HMODULE module, DWORD stamp, DWORD size)
{
    const auto* base = reinterpret_cast<const BYTE*>(module);
    const auto* dos = reinterpret_cast<const IMAGE_DOS_HEADER*>(base);
    if (!module || dos->e_magic != IMAGE_DOS_SIGNATURE)
        return false;
    const auto* nt = reinterpret_cast<const IMAGE_NT_HEADERS64*>(base + dos->e_lfanew);
    return nt->Signature == IMAGE_NT_SIGNATURE && nt->FileHeader.TimeDateStamp == stamp &&
           nt->OptionalHeader.SizeOfImage == size;
}

bool Bytes(HMODULE module, ULONG64 rva, const char* hex)
{
    const auto* code = reinterpret_cast<const BYTE*>(module) + rva;
    for (size_t i = 0; hex[2 * i]; ++i) {
        unsigned value = 0;
        if (sscanf_s(hex + 2 * i, "%2x", &value) != 1 || code[i] != value)
            return false;
    }
    return true;
}

template <class T> bool Resolve(HMODULE module, T& fn, const char* name)
{
    fn = module ? reinterpret_cast<T>(GetProcAddress(module, name)) : nullptr;
    if (!fn)
        Log("missing API: %s", name);
    return fn != nullptr;
}

bool Hook(HMODULE module, ULONG64 slot, void* expected, void* replacement, void** original)
{
    auto target = reinterpret_cast<void**>(reinterpret_cast<ULONG64>(module) + slot);
    if (*target != expected) {
        LogAlways("save trace: slot +%llx holds an unexpected target; skipped", slot);
        return false;
    }
    DWORD protection;
    if (!VirtualProtect(target, sizeof(void*), PAGE_READWRITE, &protection))
        return false;
    // Publish the original before making the replacement visible on another thread.
    *original = expected;
    const bool ok = InterlockedCompareExchangePointer(target, replacement, expected) == expected;
    DWORD ignored;
    VirtualProtect(target, sizeof(void*), protection, &ignored);
    Log("save trace: slot +%llx %s", slot, ok ? "installed" : "changed meanwhile; skipped");
    return ok;
}

} // namespace

void SaveTraceOpen(const char* tracePath)
{
    InitializeCriticalSection(&g_bufLock);
    strcpy_s(g_tracePath, tracePath);
    char previous[MAX_PATH];
    strcpy_s(previous, tracePath);
    if (char* dot = strrchr(previous, '.'))
        strcpy_s(dot, previous + sizeof(previous) - dot, ".prev.log");
    MoveFileExA(tracePath, previous, MOVEFILE_REPLACE_EXISTING);
    Append("save trace: per load the saved block keys, then per layer begin/records/end; before = GUID findable "
           "before the native lookup (-1 = unknown), after = spawned self GUID findable after its record");
    Flush();
}

DWORD WINAPI SaveTraceInstall(void*)
{
    HMODULE engine = nullptr, game = nullptr, base = nullptr;
    for (unsigned i = 0; i < 300; ++i) {
        engine = GetModuleHandleA("Engine.dll");
        game = GetModuleHandleA("Game.dll");
        base = GetModuleHandleA("SharedBase.dll");
        if (engine && game && base)
            break;
        Sleep(100);
    }
    if (!Version(engine, kEngineStamp, kEngineSize) || !Version(game, kGameStamp, kGameSize)) {
        LogAlways("save trace: unsupported/missing Engine.dll or Game.dll; hooks skipped");
        return 0;
    }
    for (const Site& site : kSites)
        if (!Bytes(site.game ? game : engine, site.rva, site.bytes)) {
            LogAlways("save trace: unexpected code at %s+0x%llx (other version?); hooks skipped",
                      site.game ? "Game" : "Engine", site.rva);
            return 0;
        }
    bool ok = true;
    ok = Resolve(engine, g_api.fileName, "?GetFileName@eCProcessibleElement@@QEBA?AVbCString@@XZ") && ok;
    ok = Resolve(game, g_api.sysTemp, "?IsSysTempLayer@gCDynamicLayer@@QEBA_NXZ") && ok;
    ok = Resolve(base, g_api.text, "?GetText@bCString@@QEBAPEBDXZ") && ok;
    ok = Resolve(base, g_api.freeString, "??1bCString@@QEAA@XZ") && ok;
    ok = Resolve(engine, g_api.lookup, "?GetEntity@eCSceneAdmin@@QEAAPEAVeCNode@@AEBVbCPropertyID@@W4eEEntityType@@@Z") && ok;
    ok = Resolve(engine, g_api.moduleAdmin, "?GetInstance@eCModuleAdmin@@SAAEAV1@XZ") && ok;
    ok = Resolve(engine, g_api.moduleCount, "?GetModuleCount@eCModuleAdmin@@QEBAHXZ") && ok;
    ok = Resolve(engine, g_api.moduleAt, "?GetModule@eCModuleAdmin@@QEBAPEAVeCEngineComponentBase@@H@Z") && ok;
    ok = Resolve(engine, g_api.sceneVtable, "??_7eCSceneAdmin@@6B@") && ok;
    void* hash = nullptr;
    ok = Resolve(base, hash, kHashName) && ok;
    if (!ok) {
        LogAlways("save trace: API missing; hooks skipped");
        return 0;
    }
    const auto at = [](HMODULE module, ULONG64 rva) { return reinterpret_cast<void*>(reinterpret_cast<ULONG64>(module) + rva); };
    if (*static_cast<void**>(at(game, kGameContextIat)) != at(engine, kContextRead)) {
        LogAlways("save trace: Game context thunk import does not lead to Engine ReadSaveGame; hooks skipped");
        return 0;
    }
    g_engine = reinterpret_cast<ULONG64>(engine);
    // Innermost first: each hook is inert until the outer one sets the thread state. Both context slots
    // forward to the Engine function itself (the Game thunk only jumps there).
    void* gameThunk = nullptr;
    if (Hook(engine, kHashIat, hash, reinterpret_cast<void*>(Hash), reinterpret_cast<void**>(&g_hash)) &&
        Hook(engine, kContextSlot, at(engine, kContextRead), reinterpret_cast<void*>(ContextRead),
             reinterpret_cast<void**>(&g_contextRead)) &&
        Hook(game, kGameContextSlot, at(game, kGameContextThunk), reinterpret_cast<void*>(ContextRead), &gameThunk) &&
        Hook(game, kLayerSlot, at(game, kLayerRead), reinterpret_cast<void*>(LayerRead),
             reinterpret_cast<void**>(&g_layerRead)))
        Log("save trace: ready, writing %s", g_tracePath);
    else
        LogAlways("save trace: not all hooks installed; trace incomplete");
    return 0;
}
