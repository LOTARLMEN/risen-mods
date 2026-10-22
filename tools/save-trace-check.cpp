// Exercise mods/save-trace with fake native objects, without loading the game.
#include "../mods/save-trace/save_trace.cpp"
#include <cstddef>
#include <cstdlib>
#include <string>

namespace {
unsigned checks;
void Check(bool value, const char* message)
{
    if (!value) { fprintf(stderr, "FAIL: %s\n", message); ExitProcess(1); }
    ++checks;
}

// Fake bCString: first 8 bytes point at the text.
const char* FakeText(const void* s) { return *static_cast<const char* const*>(s); }
void FakeFree(void* s) { *static_cast<const char**>(s) = nullptr; }
void* FakeFileName(const void* layer, void* out)
{
    *static_cast<const char**>(out) = *reinterpret_cast<const char* const*>(static_cast<const BYTE*>(layer) + 0x18);
    return out;
}
bool FakeSysTemp(const void* layer) { return static_cast<const BYTE*>(layer)[0x20] != 0; }

// Fake scene admin / ID map: dynamic nodes answer themselves at vtable +0xF8, template nodes null.
void* QuerySelf(void* node) { return node; }
void* QueryNull(void*) { return nullptr; }
void* dynamicVtable[0x20] , *templateVtable[0x20];
struct Node { void** vtable; PropertyId id; bool present; };
Node nodes[8];
int sceneVtableTag, otherVtableTag;
void* scene[1] = {&sceneVtableTag}, *other[1] = {&otherVtableTag};
bool sceneAvailable = true;
unsigned lookups;
void* FakeLookup(void* s, const PropertyId* id, int type)
{
    Check(s == scene && type == 0, "lookup on the scene admin with type 0");
    ++lookups;
    for (Node& n : nodes)
        if (n.present && !memcmp(&n.id.guid, &id->guid, sizeof(GUID))) return &n; // GUID-only equality
    return nullptr;
}
int adminTag;
void* FakeAdmin() { return &adminTag; }
int FakeCount(void*) { return sceneAvailable ? 2 : 1; }
void* FakeModuleAt(void*, int i) { return i == 0 ? static_cast<void*>(other) : static_cast<void*>(scene); }

PropertyId Id(DWORD n, DWORD extra = 0) { PropertyId id = {}; id.guid.Data1 = n; id.guid.Data4[7] = BYTE(n); id.extra = extra; return id; }
Node* Add(DWORD n, bool dynamic)
{
    for (Node& node : nodes)
        if (!node.present) { node = {dynamic ? dynamicVtable : templateVtable, Id(n), true}; return &node; }
    Check(false, "node table full");
    return nullptr;
}

struct Record { PropertyId self, parent, creator; BYTE flag; DWORD size; bool killed; };
const Record* records;
unsigned recordCount;
void* expectedContext, *expectedStream;
int FakeContextRead(void* context, void* stream)
{
    Check(context == expectedContext && stream == expectedStream, "context arguments forwarded");
    for (unsigned i = 0; i < recordCount; ++i) {
        BYTE header[0x41] = {};
        const Record& r = records[i];
        memcpy(header, &r.self, 20); memcpy(header + 0x14, &r.parent, 20); memcpy(header + 0x28, &r.creator, 20);
        header[0x3c] = r.flag; memcpy(header + 0x3d, &r.size, 4);
        // The native read hashes self (flag 1) or parent (flag 0); our own GetEntity hashes elsewhere.
        Dispatch(g_engine + 0x697ba1, reinterpret_cast<PropertyId*>(header));
        Dispatch(g_engine + (r.flag ? kAfterSelfHash : kAfterParentHash),
                 reinterpret_cast<PropertyId*>(header + (r.flag ? 0 : 0x14)));
        if (!r.flag && !r.killed) Add(r.self.guid.Data1, true); // SetID registers the spawned GUID
    }
    return -7;
}
bool FakeLayerRead(void* layer, void* stream, const void* map, __int64 base)
{
    Check(map && base == 0x1234, "layer arguments forwarded");
    void* context = *reinterpret_cast<void**>(static_cast<BYTE*>(layer) + 0x30);
    if (!FakeSysTemp(layer) && context) ContextRead(context, stream);
    return true;
}
void Fault(void*, void*) { RaiseException(0xe0123456, 0, 0, nullptr); }
int FaultContext(void* c, void* s) { Fault(c, s); return 0; }

// Fake saved map: buckets +0x08, count +0x10; node key +0x00, offset +0x08, next +0x10.
struct MapNode { const char* key; DWORD offset; MapNode* next; };
static_assert(offsetof(MapNode, offset) == 8 && offsetof(MapNode, next) == 0x10, "map node layout");
struct Map { void* vtable; MapNode** buckets; DWORD count; };
static_assert(offsetof(Map, buckets) == 8 && offsetof(Map, count) == 0x10, "map layout");

std::string ReadAll(const char* path)
{
    std::string text;
    FILE* f = nullptr;
    if (fopen_s(&f, path, "rb") == 0 && f) {
        char buf[4096]; size_t n;
        while ((n = fread(buf, 1, sizeof(buf), f)) > 0) text.append(buf, n);
        fclose(f);
    }
    return text;
}
bool Has(const std::string& text, const char* line) { return text.find(line) != std::string::npos; }
bool Propagates(void* layer, void* stream, const void* map)
{
    __try { LayerRead(layer, stream, map, 0x1234); }
    __except (GetExceptionCode() == 0xe0123456 ? EXCEPTION_EXECUTE_HANDLER : EXCEPTION_CONTINUE_SEARCH) { return true; }
    return false;
}
}

int main(int argc, char** argv)
{
    if (argc != 2) return 2;
    CreateDirectoryA(argv[1], nullptr);
    LogStartSession(argv[1]);
    std::string trace = std::string(argv[1]) + "\\save_trace.log";
    { FILE* f = nullptr; fopen_s(&f, trace.c_str(), "wb"); fputs("old run\n", f); fclose(f); }
    SaveTraceOpen(trace.c_str());
    Check(Has(ReadAll((std::string(argv[1]) + "\\save_trace.prev.log").c_str()), "old run"), "previous trace kept");

    dynamicVtable[0xf8 / 8] = reinterpret_cast<void*>(QuerySelf);
    templateVtable[0xf8 / 8] = reinterpret_cast<void*>(QueryNull);
    g_api = {FakeFileName, FakeSysTemp, FakeText, FakeFree, FakeLookup, FakeAdmin, FakeCount, FakeModuleAt, &sceneVtableTag};
    g_engine = 0x180000000;
    g_layerRead = FakeLayerRead;
    g_contextRead = FakeContextRead;

    // World before load: parent 0x10 (dynamic), template 0x20, native-saved self 0x30.
    Add(0x10, true); Add(0x20, false); Add(0x30, true);
    const Record block[] = {
        {Id(0x30), Id(0x10), Id(0x20), 1, 11, false},  // own: self found
        {Id(0x31), Id(0x10), Id(0x20), 1, 12, false},  // own: self missing
        {Id(0x40, 5), Id(0x10), Id(0x20), 0, 13, false}, // spawn attached; extra differs
        {Id(0x41), Id(0x40), Id(0x20), 0, 14, false},  // spawn whose parent is the previous spawn
        {Id(0x42), Id(0x99), Id(0x98), 0, 15, true},   // spawn without creator: killed
        {Id(0x43), Id(0x20), Id(0x20), 1, 16, false},  // template GUID as self: not an entity
    };
    records = block; recordCount = 6;
    BYTE layer[0x40] = {}, context[8] = {}, stream[8] = {};
    const char* file = "Testlevel_Plane_SysDyn_01.lrent";
    memcpy(layer + 0x18, &file, sizeof(file));
    void* contextPtr = context;
    memcpy(layer + 0x30, &contextPtr, sizeof(contextPtr));
    expectedContext = context; expectedStream = stream;
    MapNode second = {"b.lrent", 99, nullptr}, first = {"Testlevel_Plane_SysDyn_01.lrent", 28, &second};
    MapNode* buckets[3] = {&first, nullptr, nullptr};
    Map map = {nullptr, buckets, 3};

    Check(LayerRead(layer, stream, &map, 0x1234), "layer result forwarded");
    Check(!t_layer && !t_inContext && !t_scene && !t_pending.active, "thread state restored after a layer");
    std::string text = ReadAll(trace.c_str());
    Check(Has(text, "load #1 tick="), "first load numbered");
    Check(Has(text, "block load=1 key=\"Testlevel_Plane_SysDyn_01.lrent\" offset=28"), "saved key listed");
    Check(Has(text, "block load=1 key=\"b.lrent\" offset=99"), "chained saved key listed");
    Check(Has(text, "blocks load=1 count=2 buckets=3"), "saved key count");
    Check(Has(text, "layer load=1 #1 begin file=\"Testlevel_Plane_SysDyn_01.lrent\" systemp=0 context=1"), "layer begin");
    Check(Has(text, "record load=1 layer=1 #0 flag=1 size=11 self={00000030-0000-0000-0000-000000000030}/0 self_before=1 "
                    "parent={00000010-0000-0000-0000-000000000010}/0 parent_before=1 "
                    "creator={00000020-0000-0000-0000-000000000020}/0 creator_before=1"), "own record found");
    Check(Has(text, "#1 flag=1 size=12 self={00000031-0000-0000-0000-000000000031}/0 self_before=0"), "own record missing");
    Check(Has(text, "#2 flag=0 size=13 self={00000040-0000-0000-0000-000000000040}/5 self_before=0"), "spawn extra kept");
    Check(Has(text, "after load=1 layer=1 #2 self={00000040-0000-0000-0000-000000000040}/5 visible=1"), "spawn visible after");
    Check(Has(text, "#3 flag=0 size=14 self={00000041-0000-0000-0000-000000000041}/0 self_before=0 "
                    "parent={00000040-0000-0000-0000-000000000040}/0 parent_before=1"), "earlier spawn visible as parent");
    Check(Has(text, "parent={00000099-0000-0000-0000-000000000099}/0 parent_before=0 "
                    "creator={00000098-0000-0000-0000-000000000098}/0 creator_before=0"), "missing parent/creator");
    Check(Has(text, "after load=1 layer=1 #4 self={00000042-0000-0000-0000-000000000042}/0 visible=0"), "killed spawn absent");
    Check(Has(text, "#5 flag=1 size=16 self={00000043-0000-0000-0000-000000000043}/0 self_before=0 "
                    "parent={00000020-0000-0000-0000-000000000020}/0 parent_before=0 "
                    "creator={00000020-0000-0000-0000-000000000020}/0 creator_before=1"), "template node is no entity");
    Check(Has(text, "layer load=1 #1 end file=\"Testlevel_Plane_SysDyn_01.lrent\" block=1 records=6 own=3 spawn=3 visible_after=2"),
          "layer summary");

    // A layer without context and a SysDynTemp layer: no block; same map shortly after = same load.
    BYTE noContext[0x40] = {}, temp[0x40] = {};
    const char* other1 = "NoContext.lrent", *other2 = "SysDynTemp_x.lrent";
    memcpy(noContext + 0x18, &other1, 8); memcpy(temp + 0x18, &other2, 8); memcpy(temp + 0x30, &contextPtr, 8);
    temp[0x20] = 1;
    LayerRead(noContext, stream, &map, 0x1234);
    LayerRead(temp, stream, &map, 0x1234);
    text = ReadAll(trace.c_str());
    Check(Has(text, "layer load=1 #2 begin file=\"NoContext.lrent\" systemp=0 context=0"), "no context logged");
    Check(Has(text, "layer load=1 #2 end file=\"NoContext.lrent\" block=0 records=0"), "no block without context");
    Check(Has(text, "layer load=1 #3 begin file=\"SysDynTemp_x.lrent\" systemp=1 context=1"), "temp layer logged");
    Check(!Has(text, "load #2"), "same map continues the load");

    // New map = second load; no scene admin = unknown lookups; mismatched flag is reported, not interpreted.
    sceneAvailable = false;
    const Record odd[] = {{Id(0x50), Id(0x10), Id(0x20), 1, 1, false}};
    records = odd; recordCount = 1;
    Map map2 = {nullptr, buckets, 3};
    LayerRead(layer, stream, &map2, 0x1234);
    sceneAvailable = true;
    text = ReadAll(trace.c_str());
    Check(Has(text, "load #2 tick="), "new map starts a load");
    Check(Has(text, "context load=2 layer=1: eCSceneAdmin not found"), "missing scene admin reported");
    Check(Has(text, "record load=2 layer=1 #0 flag=1 size=1 self={00000050-0000-0000-0000-000000000050}/0 self_before=-1"), "unknown lookup");
    BYTE bad[0x41] = {};
    bad[0x3c] = 1;
    Layer badLayer = {7};
    t_layer = &badLayer; t_inContext = true;
    Dispatch(g_engine + kAfterParentHash, reinterpret_cast<PropertyId*>(bad + 0x14));
    t_inContext = false; t_layer = nullptr;
    Flush();
    Check(Has(ReadAll(trace.c_str()), "layer=7 #0 unexpected flag=1 on the spawn path; skipped"), "flag mismatch skipped");

    // Hash calls outside a context read or during our own lookup are ignored.
    const unsigned before = lookups;
    Dispatch(g_engine + kAfterSelfHash, reinterpret_cast<PropertyId*>(bad));
    t_inContext = true; t_busy = true;
    Dispatch(g_engine + kAfterSelfHash, reinterpret_cast<PropertyId*>(bad));
    t_inContext = false; t_busy = false;
    Check(lookups == before, "no record outside the native read");

    // Context read outside a layer read is still counted; an exception restores thread state.
    records = block; recordCount = 1;
    Check(ContextRead(context, stream) == -7, "context result forwarded");
    Flush();
    Check(Has(ReadAll(trace.c_str()), "context outside a layer read: records=1 own=1 spawn=0"), "outside context summary");
    g_contextRead = FaultContext;
    Check(Propagates(layer, stream, &map2) && !t_layer && !t_inContext && !t_scene, "exception propagated, thread state restored");
    Check(Has(ReadAll(trace.c_str()), "layer load=2 #2 unwind"), "unwind logged and flushed");

    // Hook installation: expected target, CAS, original published.
    void* slots[2] = {reinterpret_cast<void*>(FakeContextRead), reinterpret_cast<void*>(FakeLayerRead)};
    void* original = nullptr;
    HMODULE fakeModule = reinterpret_cast<HMODULE>(slots);
    Check(Hook(fakeModule, 0, reinterpret_cast<void*>(FakeContextRead), reinterpret_cast<void*>(ContextRead), &original) &&
          slots[0] == reinterpret_cast<void*>(ContextRead) && original == reinterpret_cast<void*>(FakeContextRead), "slot hooked");
    original = nullptr;
    Check(!Hook(fakeModule, 8, reinterpret_cast<void*>(FakeContextRead), reinterpret_cast<void*>(LayerRead), &original) &&
          slots[1] == reinterpret_cast<void*>(FakeLayerRead) && !original, "unexpected slot left alone");
    BYTE codeBytes[] = {0xff, 0x15, 0x0f, 0x80};
    Check(Bytes(reinterpret_cast<HMODULE>(codeBytes), 0, "ff150f80") && !Bytes(reinterpret_cast<HMODULE>(codeBytes), 0, "ff150f81"),
          "byte pattern check");
    printf("save trace: %u checks passed\n", checks);
    return 0;
}
