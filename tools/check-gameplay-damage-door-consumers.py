"""Read-only Rev.2045 Damage/Door consumers; bounded scan, not exhaustive CFG."""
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


@functools.cache
def exports(pe):
    return sorted(pe.exports)


def export_at(pe, rva):
    keys = exports(pe)
    at = bisect.bisect_right(keys, rva) - 1
    assert at >= 0
    return keys[at], pe.exports[keys[at]]


def text_sections(pe):
    return [(va, pe.d[ro:ro + rs]) for name, _, va, rs, ro in pe.secs if name.startswith(b'.text')]


def lookups(pe, type_id, gap=16, comparison_gap=64):
    def scan(gap):
        constant = re.escape(bytes([type_id]))
        pattern = re.compile(rb'(?:\xba' + constant + rb'\x00\x00\x00|\x8d[\x50-\x57]' + constant + rb')'
                             rb'(?:(?!\xba).){0,' + str(gap).encode() + rb'}?'
                             rb'(?P<call>\x41?\xff[\x90-\x97]\x98\x01\x00\x00|\xff\x15....)', re.S)
        found = {}
        for va, data in text_sections(pe):
            for m in pattern.finditer(data):
                if m.group('call').startswith(b'\xff\x15'):
                    call = va + m.start('call')
                    target = call + 6 + struct.unpack_from('<i', data, m.start('call') + 2)[0]
                    if not pe.iat.get(target, '').startswith('Engine.dll!?GetPropertySet@eCEntity@@'):
                        continue
                found[va + m.end()] = va + m.start()
        return found
    found = scan(gap)
    assert found == scan(comparison_gap), 'wider scan differs; review required'
    start, size = pe.dirs[3]
    rows = [struct.unpack_from('<III', pe.d, pe.off(start) + i) for i in range(0, size, 12)]
    keys = [r[0] for r in rows]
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


def imported_calls(pe, classes):
    imports = {rva: name for rva, name in pe.iat.items() if any(c + '@@' in name for c in classes)}
    calls = collections.defaultdict(lambda: collections.defaultdict(list))
    for va, data in text_sections(pe):
        for m in re.finditer(rb'\xff[\x15\x25]', data):
            rva = va + m.start()
            target = rva + 6 + struct.unpack_from('<i', data, m.start() + 2)[0]
            if target in imports:
                _, symbol = export_at(pe, rva)
                calls[symbol][imports[target]].append(dict(rva=hex(rva), tail_jump=data[m.start() + 1] == 0x25))
    return dict(imports={hex(k): v for k, v in imports.items()}, calls=calls)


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
    classes = {}
    for cls, type_id, wrappers in [('gCDamage_PS', 41, ['PSDamage', 'gCDamage_PS']),
                                    ('gCDoor_PS', 57, ['PSDoor', 'gCDoor_PS'])]:
        found = {name: lookups(pe, type_id) for name, pe in modules.items()}
        expected = {'Game.dll': 10 if type_id == 41 else 2, 'Engine.dll': 0,
                    'Script.dll': 17 if type_id == 41 else 3, 'scripts/Script_Game.dll': 0}
        assert {name: len(sites) for name, sites in found.items()} == expected
        for s in found['Game.dll']:
            end = int(s['end'], 16)
            if end == 0x8cf441:
                s['review'] = 'saved RDI result checked at 0x8cf466 before +0x44 access'
                assert modules['Game.dll'].d[modules['Game.dll'].off(end):modules['Game.dll'].off(end)+3] == bytes.fromhex('488bf8')
            else:
                assert s['post_test_offset'] is not None, s
                s['review'] = 'local result test'
        first = {}
        for s in found['Script.dll']:
            first.setdefault(s['runtime_code_range'][0], s)
        assert len(first) == (14 if type_id == 41 else 3)
        assert all(s['post_test_offset'] == 0 for s in first.values())
        for s in found['Script.dll']:
            if s['post_test_offset'] is None:
                assert int(s['end'], 16) in {0x21fc0f, 0x21fcac, 0x21fd3e}
                s['review'] = 'repeated lookup after the same wrapper checked the first result'
            else:
                s['review'] = 'local result test'
        calls = {name: imported_calls(pe, wrappers) for name, pe in modules.items()}
        game_calls = calls['scripts/Script_Game.dll']
        call_count = sum(len(sites) for group in game_calls['calls'].values() for sites in group.values())
        assert (len(game_calls['imports']), len(game_calls['calls']), call_count) == (
            (11, 45, 81) if type_id == 41 else (1, 6, 6))
        assert not any(s['tail_jump'] for group in game_calls['calls'].values() for sites in group.values() for s in sites)
        classes[cls] = dict(type_id=type_id, lookup_counts={k: len(v) for k, v in found.items()},
                            lookups=found, imported_calls=calls, guarded_script_functions=len(first),
                            script_game_call_count=call_count)

    def check(module, rva, code):
        pe = modules[module]
        raw = bytes.fromhex(code)
        assert pe.d[pe.off(rva):pe.off(rva) + len(raw)] == raw, hex(rva)

    # Both Compare operands are tested after looking up the second template.
    check('Game.dll', 0x8cf466, '4885ff74058b5744eb028bd34885c074038b5844')
    # Missing native Damage: wrappers return zero (multiplier included), None or false.
    check('Script.dll', 0x21ff49, '0f57c04883c428c3')
    check('Script.dll', 0x220067, '33c04883c428c3')
    check('Script.dll', 0x21fe17, '33c04883c428c3')
    # A missing Door is reported as raw Status=0 (Open) by Script.dll.
    check('Script.dll', 0x220a17, '33c04883c428c3')
    # UI indexes the DamageType label table without a local bounds check.
    check('Game.dll', 0x86b073, '48635028488d4d7f488d057e4f79ff488b94d050ffbc00')
    # DoDamage: target/script guards, (Amount+Bonus)*Multiplier, script invocation.
    check('Game.dll', 0x8081bf, '4885d20f84ed0000004883c150')
    check('Game.dll', 0x8081da, '8b4644')
    check('Game.dll', 0x8081e4, '034640')
    check('Game.dll', 0x808211, 'f30f594648f3440f2ce0')
    check('Game.dll', 0x808291, 'ff15')
    check('Game.dll', 0x8d0d00, '48895c2408574883ec20488bd9488bfa8b4a0883e903')
    for rva, target in [(0x8d0d3b, 0x8fcc10), (0x8d0d78, 0x8fcba0)]:
        check('Game.dll', rva, 'e8')
        pe = modules['Game.dll']
        assert rva + 5 + struct.unpack_from('<i', pe.d, pe.off(rva + 1))[0] == target
    report = dict(module_sha256=hashes, classes=classes,
                  scope='Constant EDX/LEA type41/57 -> vtable+0x198 or imported eCEntity::GetPropertySet; gap16/64 identical. IAT PSDamage/PSDoor/gCDamage_PS/gCDoor_PS calls. Not exhaustive dataflow/CFG or owner proof.',
                  summary='Damage: 10 Game/17 Script lookups, 14 guarded wrappers, 81 Script_Game calls/45 exports; Door: 2/3 lookups, 3 guarded wrappers, 6 calls/6 exports; lifecycle and value fallbacks checked')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    for cls, data in classes.items():
        print(cls, data['lookup_counts'])


if __name__ == '__main__':
    main()
