// Name Trace (developer tool, not for release): which entity/sector names the running game looks up.
// For task 2.2.3 of openspec/changes/editor-core-world-dependencies: runtime check of the static script-name
// analysis (notes/project-compatibility.md). IAT hooks only, forwarding to the original import:
//  - Script.dll / Game.dll -> Engine.dll eCSceneAdmin::GetUniqueEntityByName / GetEntityByName / GetEntitiesByName
//    (Script.dll Entity::GetEntity, GetEntitiesByName, Teleport(name) and Game.dll internals end there);
//  - Script_Game.dll -> Script.dll Entity::GetRoamingPointsByName, World::SetSectorStatus / GetSectorStatus.
// Each distinct (function, name, first two caller frames) is written once to mods\name_trace.log as
// "time<TAB>function<TAB>name<TAB>result<TAB>frames". Not copied by "build.bat deploy"; enable with
// [Trace] Enabled=1 in mods\name_trace.ini. Game pointers are used only inside the call that passed them.

#include <windows.h>
#include <cstdarg>
#include <cstdio>
#include <cstring>
#include <unordered_set>

#include "common.h"
#include "iat_patch.h"

namespace {

const char kDefaultIni[] =
    "[Trace]\r\n"
    "; 1 = log entity/sector name lookups to mods\\name_trace.log (developer diagnostics)\r\n"
    "Enabled=0\r\n";

const char* (*g_text)(const void* string);
char g_tracePath[MAX_PATH];
CRITICAL_SECTION g_lock;
std::unordered_set<unsigned long long> g_seen;
unsigned g_lines;
thread_local bool t_busy;

unsigned long long Fnv(unsigned long long h, const void* data, size_t size)
{
    auto p = static_cast<const unsigned char*>(data);
    for (size_t i = 0; i < size; ++i)
        h = (h ^ p[i]) * 0x100000001b3ull;
    return h;
}

void Frame(void* address, char* out, size_t size)
{
    HMODULE mod = nullptr;
    char path[MAX_PATH] = "?";
    if (GetModuleHandleExA(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                           static_cast<const char*>(address), &mod) && mod)
        GetModuleFileNameA(mod, path, MAX_PATH);
    const char* name = strrchr(path, '\\') ? strrchr(path, '\\') + 1 : path;
    snprintf(out, size, "%s+0x%llx", name,
             static_cast<unsigned long long>(static_cast<char*>(address) - reinterpret_cast<char*>(mod)));
}

// Called after the original import returned; frames skip Record and the hook itself.
const char* Text(const void* name)
{
    const char* text = name && g_text ? g_text(name) : nullptr;
    return text ? text : "";
}

void Record(const char* function, const char* text, const char* result)
{
    if (t_busy)
        return;
    t_busy = true;
    void* frames[4] = {};
    USHORT count = RtlCaptureStackBackTrace(2, 3, frames, nullptr);
    unsigned long long key = Fnv(0xcbf29ce484222325ull, function, strlen(function));
    key = Fnv(key, text, strlen(text));
    key = Fnv(key, result, strlen(result));
    key = Fnv(key, frames, sizeof(void*) * (count < 2 ? count : 2));
    EnterCriticalSection(&g_lock);
    bool fresh = g_seen.insert(key).second;
    LeaveCriticalSection(&g_lock);
    if (fresh) {
        char stack[3][96] = {};
        for (USHORT i = 0; i < count && i < 3; ++i)
            Frame(frames[i], stack[i], sizeof(stack[i]));
        SYSTEMTIME t;
        GetLocalTime(&t);
        char line[1024];
        int n = snprintf(line, sizeof(line), "%02u:%02u:%02u.%03u\t%s\t%s\t%s\t%s %s %s\r\n", t.wHour, t.wMinute,
                         t.wSecond, t.wMilliseconds, function, text, result, stack[0], stack[1], stack[2]);
        EnterCriticalSection(&g_lock);
        FILE* f = nullptr;
        if (n > 0 && fopen_s(&f, g_tracePath, "ab") == 0 && f) {
            fwrite(line, 1, n < int(sizeof(line)) ? n : sizeof(line) - 1, f);
            fclose(f);
        }
        ++g_lines;
        LeaveCriticalSection(&g_lock);
    }
    t_busy = false;
}

// Originals: one per import, shared by all patched modules (a module whose entry differs is skipped).
bool (*o_unique)(const void*, const void*, void**);
void* (*o_byName)(void*, const void*);
const void* (*o_byNameConst)(const void*, const void*);
bool (*o_all)(void*, const void*, void*);
bool (*o_allConst)(const void*, const void*, void*);
void* (*o_roaming)(void*, void*);
bool (*o_setSector)(void*, const void*, bool);
bool (*o_getSector)(void*, const void*);

bool H_unique(const void* self, const void* name, void** out)
{
    bool ok = o_unique(self, name, out);
    Record("GetUniqueEntityByName", Text(name), ok && out && *out ? "found" : "missing");
    return ok;
}
void* H_byName(void* self, const void* name)
{
    void* entity = o_byName(self, name);
    Record("GetEntityByName", Text(name), entity ? "found" : "missing");
    return entity;
}
const void* H_byNameConst(const void* self, const void* name)
{
    const void* entity = o_byNameConst(self, name);
    Record("GetEntityByName", Text(name), entity ? "found" : "missing");
    return entity;
}
bool H_all(void* self, const void* name, void* array)
{
    bool ok = o_all(self, name, array);
    Record("GetEntitiesByName", Text(name), ok ? "found" : "missing");
    return ok;
}
bool H_allConst(const void* self, const void* name, void* array)
{
    bool ok = o_allConst(self, name, array);
    Record("GetEntitiesByName", Text(name), ok ? "found" : "missing");
    return ok;
}
// bCString by value: the callee destroys the caller's temporary, so copy the text before forwarding.
void* H_roaming(void* result, void* name)
{
    char copy[256] = {};
    strncpy_s(copy, Text(name), _TRUNCATE);
    void* r = o_roaming(result, name);
    Record("GetRoamingPointsByName", copy, "-");
    return r;
}
bool H_setSector(void* world, const void* name, bool enabled)
{
    bool ok = o_setSector(world, name, enabled);
    Record(enabled ? "SetSectorStatus(on)" : "SetSectorStatus(off)", Text(name), ok ? "ok" : "failed");
    return ok;
}
bool H_getSector(void* world, const void* name)
{
    bool on = o_getSector(world, name);
    Record("GetSectorStatus", Text(name), on ? "on" : "off");
    return on;
}

template <class F>
void Patch(HMODULE mod, const char* modName, const char* dll, const char* import, F hook, F& original)
{
    void* entry = PatchImport(mod, dll, import, reinterpret_cast<void*>(hook));
    if (!entry)
        return;
    if (!original) {
        original = reinterpret_cast<F>(entry);
    } else if (reinterpret_cast<void*>(original) != entry) {
        PatchImport(mod, dll, import, entry);
        LogAlways("name trace: %s %s has a different import entry (other hook?); skipped", modName, import);
        return;
    }
    Log("name trace: %s -> %s hooked", modName, import);
}

DWORD WINAPI Install(void*)
{
    HMODULE base = nullptr, script = nullptr, game = nullptr, scriptGame = nullptr;
    for (unsigned i = 0; i < 1200 && !(base && script && game && scriptGame); ++i) {
        base = GetModuleHandleA("SharedBase.dll");
        script = GetModuleHandleA("Script.dll");
        game = GetModuleHandleA("Game.dll");
        scriptGame = GetModuleHandleA("Script_Game.dll");
        if (!(base && script && game && scriptGame))
            Sleep(100);
    }
    g_text = base ? reinterpret_cast<const char* (*)(const void*)>(
                        GetProcAddress(base, "?GetText@bCString@@QEBAPEBDXZ"))
                  : nullptr;
    if (!g_text || !script || !game || !scriptGame) {
        LogAlways("name trace: SharedBase/Script/Game/Script_Game not found; hooks skipped");
        return 0;
    }
    const char* kUnique = "?GetUniqueEntityByName@eCSceneAdmin@@QEBA_NAEBVbCString@@AEAPEAVeCEntity@@@Z";
    const char* kByName = "?GetEntityByName@eCSceneAdmin@@QEAAPEAVeCEntity@@AEBVbCString@@@Z";
    const char* kByNameConst = "?GetEntityByName@eCSceneAdmin@@QEBAPEBVeCEntity@@AEBVbCString@@@Z";
    const char* kAll = "?GetEntitiesByName@eCSceneAdmin@@QEAA_NAEBVbCString@@AEAV?$bTPtrArray@PEAVeCEntity@@@@@Z";
    const char* kAllConst = "?GetEntitiesByName@eCSceneAdmin@@QEBA_NAEBVbCString@@AEAV?$bTPtrArray@PEAVeCEntity@@@@@Z";
    for (auto [mod, name] : {std::pair{script, "Script.dll"}, std::pair{game, "Game.dll"}}) {
        Patch(mod, name, "Engine.dll", kUnique, &H_unique, o_unique);
        Patch(mod, name, "Engine.dll", kByName, &H_byName, o_byName);
        Patch(mod, name, "Engine.dll", kByNameConst, &H_byNameConst, o_byNameConst);
        Patch(mod, name, "Engine.dll", kAll, &H_all, o_all);
        Patch(mod, name, "Engine.dll", kAllConst, &H_allConst, o_allConst);
    }
    Patch(scriptGame, "Script_Game.dll", "Script.dll",
          "?GetRoamingPointsByName@Entity@@SA?AV?$bTValArray@PEAVeCEntity@@@@VbCString@@@Z", &H_roaming, o_roaming);
    Patch(scriptGame, "Script_Game.dll", "Script.dll", "?SetSectorStatus@World@@QEAA_NAEBVbCString@@_N@Z",
          &H_setSector, o_setSector);
    Patch(scriptGame, "Script_Game.dll", "Script.dll", "?GetSectorStatus@World@@QEAA_NAEBVbCString@@@Z",
          &H_getSector, o_getSector);
    LogAlways("name trace: installed, log %s", g_tracePath);
    return 0;
}

} // namespace

BOOL WINAPI DllMain(HINSTANCE instance, DWORD reason, LPVOID)
{
    if (reason == DLL_PROCESS_ATTACH) {
        DisableThreadLibraryCalls(instance);
        ModInit(instance, "name_trace");
        Log("Risen Name Trace 0.1 (dev)");
        IniPath(kDefaultIni);
        if (!IniInt("Trace", "Enabled", 0)) {
            Log("name trace: off");
            return TRUE;
        }
        InitializeCriticalSection(&g_lock);
        GetModuleFileNameA(instance, g_tracePath, MAX_PATH);
        strcpy_s(strrchr(g_tracePath, '.'), 5, ".log");
        char previous[MAX_PATH];
        strcpy_s(previous, g_tracePath);
        strcpy_s(strrchr(previous, '.'), 10, ".prev.log");
        MoveFileExA(g_tracePath, previous, MOVEFILE_REPLACE_EXISTING);
        if (HANDLE t = CreateThread(nullptr, 0, Install, nullptr, 0, nullptr))
            CloseHandle(t);
    }
    return TRUE;
}
