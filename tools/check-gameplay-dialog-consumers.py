"""Read-only Rev.2045 Dialog consumers; bounded static scan, not exhaustive control flow."""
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
    # Constant EDX=55 or LEA EDX,[zero register+55], followed by entity vtable+0x198.
    # Register-computed IDs and calls through the exported API are outside this scan.
    return re.compile(rb'(?:\xba\x37\x00\x00\x00|\x8d[\x50-\x57]\x37)'
                      rb'(?:(?!\xba).){0,' + str(gap).encode() + rb'}?'
                      rb'\x41?\xff[\x90-\x97]\x98\x01\x00\x00', re.S)


def text_sections(pe):
    return [(va, pe.d[ro:ro + rs]) for name, _, va, rs, ro in pe.secs if name.startswith(b'.text')]


@functools.cache
def export_keys(pe):
    return sorted(pe.exports)


def export_at(pe, rva):
    keys = export_keys(pe)
    index = bisect.bisect_right(keys, rva) - 1
    assert index >= 0
    return keys[index], pe.exports[keys[index]]


@functools.cache
def runtime_table(pe):
    start, size = pe.dirs[3]
    rows = [struct.unpack_from('<III', pe.d, pe.off(start) + i) for i in range(0, size, 12)]
    return [r[0] for r in rows], rows


def lookups(pe):
    def scan(gap):
        return {va + m.end(): va + m.start() for va, data in text_sections(pe)
                for m in lookup_pattern(gap).finditer(data)}
    found = scan(16)
    assert found == scan(64), 'wider scan differs; review required'
    keys, rows = runtime_table(pe)
    sites = []
    for end, start in sorted(found.items()):
        n = bisect.bisect_right(keys, start) - 1
        assert n >= 0 and rows[n][0] <= start < rows[n][1]
        symbol_rva, symbol = export_at(pe, start)
        after = pe.d[pe.off(end):pe.off(end) + 48]
        test = re.search(rb'\x48\x85\xc0(?:[\x74\x75]|\x0f[\x84\x85\x94\x95])', after[:16])
        sites.append(dict(start=hex(start), end=hex(end), nearest_export=symbol,
                          nearest_export_rva=hex(symbol_rva),
                          runtime_code_range=[hex(rows[n][0]), hex(rows[n][1])],
                          after=after.hex(), post_test_offset=test.start() if test else None))
    return sites


def imported_calls(pe):
    imports = {rva: name for rva, name in pe.iat.items() if 'PSDialog@@' in name}
    calls = collections.defaultdict(lambda: collections.defaultdict(list))
    for va, data in text_sections(pe):
        for m in re.finditer(rb'\xff[\x15\x25]', data):
            rva = va + m.start()
            target = rva + 6 + struct.unpack_from('<i', data, m.start() + 2)[0]
            if target in imports:
                assert data[m.start() + 1] == 0x15, 'tail jump requires separate caller review'
                _, symbol = export_at(pe, rva)
                calls[symbol][imports[target]].append(hex(rva))
    return {hex(k): v for k, v in imports.items()}, calls


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    pe_type = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    catalogue = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    hashes = {name: catalogue['module_sha256'][name] for name in ('Game.dll', 'Engine.dll')}
    hashes.update({'Script.dll': '40b5a9334d136b2e87231afefce211838c5dfe7d063f0edc55834bb6ef5a4549',
                   'scripts/Script_Game.dll': 'f38f333910b7f171f8eb9a99936b5386c78dd758c3283e93a2b6a3f32e1d2383'})
    modules = {name: pe_type(str(args.game / 'bin' / name)) for name in hashes}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[name], name
    found = {name: lookups(pe) for name, pe in modules.items()}
    assert {name: len(sites) for name, sites in found.items()} == {
        'Game.dll': 23, 'Engine.dll': 0, 'Script.dll': 34, 'scripts/Script_Game.dll': 0}
    game = modules['Game.dll']

    def check(pe, rva, code):
        raw = bytes.fromhex(code)
        assert pe.d[pe.off(rva):pe.off(rva) + len(raw)] == raw, hex(rva)

    casts = {0x897351, 0x897901, 0x8991e1, 0x899f11, 0x89a4c1}
    unchecked = {0x8b4ef3: 'OnDelivery updates Party/Slavery/Mob flags',
                 0x8b62dc: 'OnEndInfo updates Party/Slavery/Mob flags'}
    kinds = collections.Counter()
    for s in found['Game.dll']:
        end = int(s['end'], 16)
        if s['post_test_offset'] is not None:
            kind = 'local result test'
        elif end in casts:
            check(game, end + 27, 'e8')
            assert end + 32 + struct.unpack_from('<i', game.d, game.off(end + 28))[0] == 0x9a4fc8
            check(game, end + 32, '4885c0740c')
            kind = 'nullable cast then result test'
        elif end == 0x86aa34:
            check(game, end, '4c8bf0488d4de7ff152ffb24004d85f67469')
            kind = 'saved R14 result tested after proxy destruction'
        else:
            assert end in unchecked, s
            check(game, end, '4533c0488d15')
            # Returned property set is used as a virtual-call receiver without a result test.
            check(game, end + 16, '4c8b08')
            kind = 'unchecked Dialog receiver: ' + unchecked[end]
        s['review'] = kind
        kinds[kind] += 1
    assert kinds['local result test'] == 15
    check(game, 0x9a4fed, '4885c9751c33c0')  # cast helper returns null for null input
    check(game, 0x8a167b, '4885c00f84bd000000')  # CanTeachSkill checks Dialog
    check(game, 0x8a16cf, '4885c0746d')          # checks learner Skills separately
    check(game, 0x8a172a, '3b5418187c063b54181c')  # inclusive min/max comparisons
    lifecycle = []
    for slot, method in [(0x128, 'IsVisual'), (0x138, 'IsPhysicRelevant'),
                         (0x1f0, 'OnEnterProcessingRange'), (0x240, 'GetBoundary'),
                         (0x278, 'OnUpdatedWorldMatrix')]:
        target = struct.unpack_from('<Q', game.d, game.off(0xf33e50 + slot))[0] - game.base
        check(game, target, 'ff25')
        iat = target + 6 + struct.unpack_from('<i', game.d, game.off(target + 2))[0]
        imported = game.iat[iat]
        assert imported.startswith(f'Engine.dll!?{method}@eCEntityPropertySet@@')
        lifecycle.append(dict(slot=hex(slot), thunk=hex(target), imported=imported))

    first = {}
    for s in found['Script.dll']:
        first.setdefault(s['nearest_export'], s)
    assert len(first) == 27
    assert all(s['post_test_offset'] == 0 for s in first.values())
    imports, calls = imported_calls(modules['scripts/Script_Game.dll'])
    call_count = sum(len(addresses) for group in calls.values() for addresses in group.values())
    assert (len(imports), len(calls), call_count) == (5, 37, 43)
    report = dict(module_sha256=hashes, lookup_counts={k: len(v) for k, v in found.items()},
                  game_review=dict(kinds), lookups=found, inherited_lifecycle=lifecycle,
                  script_first_lookup_guards={k: v['end'] for k, v in first.items()},
                  script_game_imports=imports, script_game_calls=calls,
                  scope='Constant EDX/LEA type55 -> vtable+0x198; gap16/64 identical; IAT PSDialog calls. Not exhaustive dataflow/CFG or script-owner proof.',
                  summary='Dialog: 23 Game / 34 Script lookups, 27 guarded wrappers; 43 PSDialog calls in 37 Script_Game exports; 2 unchecked Info receivers')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(report['summary'])


if __name__ == '__main__':
    main()
