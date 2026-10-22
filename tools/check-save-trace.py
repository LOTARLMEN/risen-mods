"""Check mods/save-trace constants, code sites, slots and exports against the installed Rev.2045 DLLs."""
import pathlib, re, runpy, struct

root = pathlib.Path(__file__).resolve().parent.parent
source = (root / 'mods/save-trace/save_trace.cpp').read_text(encoding='utf-8')
PE = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
images = {name: PE(str(root.parent / 'bin' / f'{name}.dll')) for name in ('Engine', 'Game', 'SharedBase')}
engine, game = images['Engine'], images['Game']


def const(name):
    match = re.search(r'\b' + name + r' = (0x[0-9a-f]+)(?: \+ (0x[0-9a-f]+))?', source)
    assert match, name
    return sum(int(part, 16) for part in match.groups() if part)


def header(pe):
    nt = struct.unpack_from('<I', pe.d, 0x3c)[0]
    return struct.unpack_from('<I', pe.d, nt + 8)[0], struct.unpack_from('<I', pe.d, nt + 0x50)[0]


def code(pe, rva, size):
    at = pe.off(rva)
    return pe.d[at:at + size]


def pointer(pe, rva):
    return struct.unpack_from('<Q', pe.d, pe.off(rva))[0] - pe.base


assert header(engine) == (const('kEngineStamp'), const('kEngineSize')), 'Engine.dll identity'
assert header(game) == (const('kGameStamp'), const('kGameSize')), 'Game.dll identity'
sites = re.findall(r'\{(true|false), (0x[0-9a-f]+), "([0-9a-f]+)"\}', source)
assert len(sites) == 18, len(sites)
for is_game, rva, value in sites:
    pe = game if is_game == 'true' else engine
    assert code(pe, int(rva, 16), len(value) // 2).hex() == value, (is_game, rva)
# Hash call sites all go through the hooked IAT slot, and the hook's return addresses follow them.
iat = const('kHashIat')
hash_name = re.search(r'kHashName\[\] = "([^"]+)"', source).group(1)
assert engine.iat[iat] == 'SharedBase.dll!' + hash_name
for call, after in [(0x69bf73, const('kAfterSelfHash')), (0x69c016, const('kAfterParentHash')), (0x69c084, None)]:
    assert call + 6 + struct.unpack_from('<i', code(engine, call + 2, 4))[0] == iat
    assert after in (None, call + 6)
# Both hooked vtable slots hold the reviewed native functions, and only these vtables reference them.
for pe, slot, target, vtable in [
    (game, const('kLayerSlot'), const('kLayerRead'), '??_7gCDynamicLayer@@6B@'),
    (engine, const('kContextSlot'), const('kContextRead'), '??_7eCEntityDynamicContext@@6B@'),
]:
    assert pointer(pe, slot) == target, hex(slot)
    owner = max(rva for rva in pe.exports if rva <= slot and pe.exports[rva].startswith('??_7'))
    assert pe.exports[owner] == vtable, pe.exports[owner]
    absolute = struct.pack('<Q', pe.base + target)
    assert pe.d.count(absolute) == 1, 'another vtable also uses ' + hex(target)
assert hash_name in images['SharedBase'].exports.values()
# Game's own copy of the context vtable (RTTI eCEntityDynamicContext): slot -> thunk -> IAT -> Engine function.
game_slot, thunk, game_iat = const('kGameContextSlot'), const('kGameContextThunk'), const('kGameContextIat')
vtable = game_slot - 0x120
locator = pointer(game, vtable - 8)
descriptor = struct.unpack_from('<I', code(game, locator + 12, 4))[0]
assert code(game, descriptor + 16, 29) == b'.?AVeCEntityDynamicContext@@\0'
assert pointer(game, game_slot) == thunk
assert thunk + 6 + struct.unpack_from('<i', code(game, thunk + 2, 4))[0] == game_iat
assert game.iat[game_iat] == 'Engine.dll!' + engine.exports[const('kContextRead')]
# Header layout used by OnRecord: self, parent +0x14, creator +0x28, flag +0x3c, size +0x3d (65 bytes).
assert (const('kParent'), const('kCreator'), const('kFlag'), const('kSize')) == (0x14, 0x28, 0x3c, 0x3d)
# The entity query used for self/parent is the native vtable +0xF8 call.
for rva in (0x69bfe8, 0x69c1ba):
    assert code(engine, rva, 6).hex() == 'ff90f8000000', hex(rva)
apis = re.findall(r'Resolve\((engine|game|base), g_api\.\w+, "([^"]+)"\)', source)
modules = {'engine': 'Engine', 'game': 'Game', 'base': 'SharedBase'}
for module, symbol in apis:
    assert symbol in images[modules[module]].exports.values(), symbol
assert len(apis) == 9, len(apis)
print(f'save trace: 2 PE identities, {len(sites)} code sites, 3 hash calls, 3 vtable slots (Game copy via thunk), '
      f'{len(apis) + 1} exports verified against installed DLLs')
