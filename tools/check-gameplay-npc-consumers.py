"""Read-only Rev.2045 NPC consumer evidence; bounded static scans, not a runtime safety proof."""
import argparse
import bisect
import collections
import functools
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct


def lookup_pattern(gap):
    # Constant type 30 in EDX, then entity GetPropertySet at vtable+0x198. The LEA variant
    # assumes the base register is zero (reviewed at these sites). No register dataflow scan.
    return re.compile(rb'(?:\xba\x1e\x00\x00\x00|\x8d[\x50-\x57]\x1e)'
                      rb'(?:(?!\xba).){0,' + str(gap).encode() + rb'}?'
                      rb'\x41?\xff[\x90-\x97]\x98\x01\x00\x00', re.S)


POST_TEST = re.compile(rb'\x48\x85\xc0(?:[\x74\x75]|\x0f[\x84\x85\x94\x95])')
CAST_SITES = {0x896da1, 0x8a2236, 0x8a6af7, 0x8a6b56, 0x8ee733, 0x958937, 0x958a16}
# No *local* null check before the shown field access. Animation paths may have earlier
# motion-selection guards; these sites alone do not prove that every path is reachable on null.
LOCAL_UNCHECKED = {
    0x823f11: ('PlayVoice reads Voice', 0x823f11, '488d5020488d4d28ff1519a62900'),
    0x8a707c: ('info condition reads LastPlayerCrime', 0x8a707c, '3970780f84031400'),
    0x8b645f: ('OnEndInfo writes fight/comment state', 0x8b645f, '488bd84c8b0b'),
    0x8b64ec: ('OnEndInfo sets guard status 1', 0x8b64ec, '4c8bf84d8b0f'),
    0x8b6570: ('OnEndInfo sets guard status 2', 0x8b6570, '4c8bf84d8b0f'),
    0x8d5f6c: ('animation helper writes CurrentMovementAni', 0x8d5f82, '488d8bc8010000ff1519861e00'),
    0x8d89c7: ('animation helper writes CurrentMovementAni', 0x8d89de, '488d8bc8010000ff15bd5b1e00'),
    0x8d8fea: ('animation helper writes CurrentMovementAni', 0x8d9001, '488d8bc8010000ff159a551e00'),
}
BYTES = {
    0x94ada0: '32c0c3',                      # NPC IsReferencedByTemplate false
    0x8e9d4c: '488983f0010000',               # CharacterMovement caches NPC at +0x1f0
    0x8e3e1d: '488b8bf00100004885c97435',     # IsFloorFixed rechecks the cached NPC
    0x94ac84: '4885c0740f',                   # NPC IsDown checks ScriptRoutine (type0x24)
    0x94f854: '4885c0740f',                   # NPC IsDead checks ScriptRoutine (type0x24)
    0x94ace0: '4885c00f84a3000000',           # NPC GetWeapon checks Inventory
    0x9a4fed: '4885c9751c33c0',               # nullable dynamic cast returns null
    0x8a6f4e: '498d4d40498bfeff15',           # unused lookup, then unrelated string call
    0x8d7352: '4885c00f84ec010000',           # animation selector checks NPC
    0x8d753e: '4885c00f8539feffff33c0',       # retry path also checks NPC
}


def text_sections(pe):
    return [(va, pe.d[ro:ro + rs]) for name, _, va, rs, ro in pe.secs if name.startswith(b'.text')]


@functools.cache
def export_keys(pe):
    return sorted(pe.exports)


def export_at(pe, rva):
    keys = export_keys(pe)
    index = bisect.bisect_right(keys, rva) - 1
    assert index >= 0, hex(rva)
    return keys[index], pe.exports[keys[index]]


@functools.cache
def runtime_table(pe):
    start, size = pe.dirs[3]
    rows = [struct.unpack_from('<III', pe.d, pe.off(start) + i) for i in range(0, size, 12)]
    return [r[0] for r in rows], rows


def runtime_range(pe, rva):
    # Exception-directory ranges identify code fragments, not necessarily a whole C++ method.
    keys, rows = runtime_table(pe)
    i = bisect.bisect_right(keys, rva) - 1
    assert i >= 0 and rows[i][0] <= rva < rows[i][1], hex(rva)
    return [hex(rows[i][0]), hex(rows[i][1])]


def lookups(pe):
    def scan(gap):
        return {va + m.end(): va + m.start() for va, data in text_sections(pe)
                for m in lookup_pattern(gap).finditer(data)}
    found = scan(16)
    assert found.keys() == scan(64).keys(), 'wider scan found additional sites: review required'
    result = []
    for end, start in sorted(found.items()):
        symbol_rva, symbol = export_at(pe, start)
        after = pe.d[pe.off(end):pe.off(end) + 48]
        test = POST_TEST.search(after[:16])
        result.append(dict(start=hex(start), end=hex(end),
                           nearest_export=symbol, nearest_export_rva=hex(symbol_rva),
                           runtime_code_range=runtime_range(pe, start), after=after.hex(),
                           post_test_offset=test.start() if test else None))
    return result


def imported_calls(pe, fragment):
    imports = {rva: symbol for rva, symbol in pe.iat.items() if fragment in symbol}
    result = collections.defaultdict(lambda: collections.defaultdict(list))
    for va, data in text_sections(pe):
        for m in re.finditer(rb'\xff[\x15\x25]', data):
            rva = va + m.start()
            target = rva + 6 + struct.unpack_from('<i', data, m.start() + 2)[0]
            if target in imports:
                _, symbol = export_at(pe, rva)
                result[symbol][imports[target]].append(hex(rva))
                # No PSNpc tail-jump callers in the reviewed Script_Game image.
                assert data[m.start() + 1] == 0x15, hex(rva)
    return imports, result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    pe_type = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    catalogue = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    expected = {name: catalogue['module_sha256'][name] for name in ('Game.dll', 'Engine.dll')}
    expected.update({
        'Script.dll': '40b5a9334d136b2e87231afefce211838c5dfe7d063f0edc55834bb6ef5a4549',
        'scripts/Script_Game.dll': 'f38f333910b7f171f8eb9a99936b5386c78dd758c3283e93a2b6a3f32e1d2383',
    })
    modules = {name: pe_type(str(args.game / 'bin' / name)) for name in expected}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == expected[name], name
    found = {name: lookups(pe) for name, pe in modules.items()}
    assert {name: len(sites) for name, sites in found.items()} == {
        'Game.dll': 45, 'Engine.dll': 0, 'Script.dll': 114, 'scripts/Script_Game.dll': 0}
    game = modules['Game.dll']

    def check(pe, rva, code):
        raw = bytes.fromhex(code)
        assert pe.d[pe.off(rva):pe.off(rva) + len(raw)] == raw, hex(rva)

    for rva, code in BYTES.items():
        check(game, rva, code)
    for _, rva, code in LOCAL_UNCHECKED.values():
        check(game, rva, code)
    lifecycle = []
    for slot, method in [(0x128, 'IsVisual'), (0x138, 'IsPhysicRelevant'),
                         (0x1f0, 'OnEnterProcessingRange'), (0x240, 'GetBoundary'),
                         (0x278, 'OnUpdatedWorldMatrix')]:
        thunk = struct.unpack_from('<Q', game.d, game.off(0xf453d0 + slot))[0] - game.base
        check(game, thunk, 'ff25')
        target = thunk + 6 + struct.unpack_from('<i', game.d, game.off(thunk + 2))[0]
        imported = game.iat[target]
        assert imported.startswith(f'Engine.dll!?{method}@eCEntityPropertySet@@'), imported
        lifecycle.append(dict(slot=hex(slot), thunk=hex(thunk), imported=imported))
    engine = modules['Engine.dll']
    for rva, code in {0x6b0330: '32c0c3', 0x6b0690: '32c0c3',
                      0x6b03c0: 'c20000', 0x6b0420: 'c20000',
                      0x6b03f0: '488bca48ff25'}.items():
        check(engine, rva, code)
    empty_name_guards = []
    # All four direct RegisterNameInfo callers skip registration for an empty name. This is
    # why NPC removal can conservatively accept an otherwise isolated, unnamed metadata owner.
    for test_call, register_call in [(0x69f29d, 0x69f2b5), (0x6ae04a, 0x6ae062),
                                     (0x6ac035, 0x6ac04e), (0x6ae840, 0x6ae858)]:
        check(engine, test_call, 'ff15')
        imported = test_call + 6 + struct.unpack_from('<i', engine.d, engine.off(test_call + 2))[0]
        assert engine.iat[imported] == 'SharedBase.dll!?IsEmpty@bCString@@QEBA_NXZ'
        branch = test_call + 6
        check(engine, branch, '84c075')
        skip = branch + 4 + engine.d[engine.off(branch + 3)]
        check(engine, register_call, 'e8')
        target = register_call + 5 + struct.unpack_from('<i', engine.d, engine.off(register_call + 1))[0]
        assert target == 0x6984f0 and skip > register_call + 5
        empty_name_guards.append(dict(is_empty_call=hex(test_call), register_call=hex(register_call), skip=hex(skip)))
    kinds = collections.Counter()
    for site in found['Game.dll']:
        end = int(site['end'], 16)
        if end in LOCAL_UNCHECKED:
            kind = 'no_local_null_check'
            site['review'] = LOCAL_UNCHECKED[end][0]
        elif end in CAST_SITES:
            kind = 'nullable_cast'
            tail = game.d[game.off(end):game.off(end) + 40]
            calls = [end + m.start() + 5 + struct.unpack_from('<i', tail, m.start() + 1)[0]
                     for m in re.finditer(rb'\xe8....', tail, re.S)]
            assert 0x9a4fc8 in calls, hex(end)
        elif end == 0x8e9d4c:
            kind = 'cached_then_checked_by_IsFloorFixed'
        elif end == 0x8a6f4e:
            kind = 'discarded_result'
        else:
            kind = 'local_null_test'
            assert site['post_test_offset'] in (0, 3), site
            if site['post_test_offset'] == 3:
                assert site['after'][:6] in ('488bf0', '488bc8', '488bd8'), site
        site['classification'] = kind
        kinds[kind] += 1
    assert dict(kinds) == dict(local_null_test=28, no_local_null_check=8, nullable_cast=7,
                               discarded_result=1, cached_then_checked_by_IsFloorFixed=1)

    script = modules['Script.dll']
    first = {}
    for site in found['Script.dll']:
        first.setdefault(site['nearest_export'], site)
    assert len(first) == 86 and sum('PSNpc@@' in name for name in first) == 78
    for site in first.values():
        # First lookup in every wrapper is checked immediately (or after one register move).
        # Repeated lookups in a method rely on this guard; no interprocedural/CFG proof here.
        assert site['post_test_offset'] in (0, 3), site
    check(script, 0x20e044, 'ba05000000')  # Entity::IsNPC tests Navigation, NOT the NPC PS
    check(script, 0x20e04f, '4885c0741b')
    check(script, 0x20e062, '4839037408')  # excludes the current player
    check(script, 0x22c4ef, '8b4058')     # PropertySpecies reads NPC+0x58
    check(script, 0x22c4f7, '33c04883c428c3')  # missing NPC -> Species 0

    imports, consumers = imported_calls(modules['scripts/Script_Game.dll'], 'PSNpc')
    interaction = sorted(name[1:name.index('@@')] for name in consumers
                         if name.split('_')[0] in ('?CanInteract', '?Interact', '?PreInteract',
                                                  '?PostInteract', '?Telekinesis'))
    call_count = sum(len(sites) for methods in consumers.values() for sites in methods.values())
    assert len(imports) == 55 and len(consumers) == 257 and call_count == 584
    assert len(interaction) == 13
    report = dict(
        module_sha256=expected, lookups=found, game_lookup_classifications=dict(kinds),
        checked_bytes={hex(k): v for k, v in BYTES.items()}, inherited_geometry_lifecycle=lifecycle,
        empty_name_registration_guards=empty_name_guards,
        no_local_check_evidence={hex(k): dict(reason=r, rva=hex(a), bytes=b)
                                 for k, (r, a, b) in LOCAL_UNCHECKED.items()},
        script_lookup_functions=86, script_psnpc_functions=78,
        script_other_functions=sorted(name for name in first if 'PSNpc@@' not in name),
        script_game_imports=sorted(imports.values()), script_game_consumers=consumers,
        script_game_interaction_consumers=interaction,
        entity_is_npc='Navigation PS (type5) and not current player; not an NPC-PS presence test',
        limits=[
            'Only constant EDX type30 + vtable+0x198 patterns; gap16 and gap64 have equal sites.',
            'No exhaustive register dataflow, virtual dispatch or direct/cached field-use coverage.',
            'Nearest export is an address label, not a claim of containing C++ class/method.',
            'Runtime code ranges may be fragments; no full control-flow dominance proof.',
            '13 interaction callers may read actor/self/other; not an owner-requirement table.',
        ],
        summary='NPC: Game45 lookups (8 without local null checks); Script114 in 86 guarded-entry functions '
                '(78 PSNpc); Script_Game584 PSNpc calls / 257 exports / 55 imports; Entity::IsNPC tests Navigation',
    )
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(report['summary'])


if __name__ == '__main__':
    main()
