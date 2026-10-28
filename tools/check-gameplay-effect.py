"""Read-only Rev.2045 Effect wire, property registrations and accessor offsets; not an edit policy."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct

PROPERTIES = ['Effect', 'EffectMedium', 'EffectHigh', 'Offset', 'Static', 'Enabled',
              'TargetMode', 'TargetScript', 'LoopMode', 'DecayMode', 'StopMode',
              'SecondsBetweenRepeats', 'RepeatProbability', 'UseMaxRepeats', 'MaxNumRepeats']


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    PE = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    catalogue = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    pe = PE(str(args.game / 'bin/Game.dll'))
    expected = catalogue['module_sha256']['Game.dll']
    assert hashlib.sha256(pe.d).hexdigest() == expected

    def raw(rva, count):
        offset = pe.off(rva)
        assert offset is not None, hex(rva)
        return pe.d[offset:offset + count]

    sites = []

    def check(rva, code, meaning):
        assert raw(rva, len(bytes.fromhex(code))) == bytes.fromhex(code), (hex(rva), meaning)
        sites.append(dict(rva=hex(rva), bytes=code, meaning=meaning))

    def imported(rva, symbol):
        check(rva, 'ff15', symbol)
        target = rva + 6 + struct.unpack('<i', raw(rva + 2, 4))[0]
        assert pe.iat[target] == symbol, (hex(rva), pe.iat[target])

    vtable = 0xee4ea0
    assert pe.exports[vtable] == '??_7gCEffect_PS@@6B@'
    assert next(c['type_id'] for c in catalogue['classes'] if c['class_name'] == 'gCEffect_PS') == 76
    entries = [struct.unpack('<Q', raw(vtable + i * 8, 8))[0] - pe.base for i in range(64)]
    slots = {}
    for name, target in [('OnWrite', 0x82b700), ('OnRead', 0x82b720), ('GetVersion', 0x82b840),
                         ('GetPropertySetType', 0x82b830), ('GetSaveGameRelevance', 0x82b620),
                         ('WriteSaveGame', 0x82b5c0), ('ReadSaveGame', 0x82b5f0),
                         ('IsReferencedByTemplate', 0x82b5a0)]:
        assert entries.count(target) == 1, name
        slots[name] = hex(entries.index(target) * 8)
    check(0x82b830, 'b84c000000c3', 'type 76')
    check(0x82b840, 'b801000000c3', 'class version 1')
    check(0x82b620, 'b801000000c3', 'save relevance 1')
    check(0x82b5a0, '32c0c3', 'IsReferencedByTemplate false')
    saved = json.loads((root / 'rust/risen-formats/data/savegame-sets-rev2045.json').read_text())
    assert next(p['encoding'] for p in saved['profiles'] if p['class_name'] == 'gCEffect_PS') == 'Native'

    check(0x82b704, '488bcaba01000000', 'OnWrite emits u16 1')
    imported(0x82b70c, 'SharedBase.dll!??6bCOStream@@QEAAAEAV0@G@Z')
    check(0x82b712, 'b0014883c428c3', 'OnWrite has no other payload')
    check(0x82b724, '488bca488d542440', 'OnRead version goes to a discarded stack temporary')
    imported(0x82b72c, 'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEAG@Z')
    check(0x82b732, 'b0014883c428c3', 'OnRead has no version branch or further fields')
    check(0x82b5c4, '488bc20fb65145488bc8', 'native save writes Enabled at +0x45')
    imported(0x82b5ce, 'SharedBase.dll!??6bCOStream@@QEAAAEAV0@_N@Z')
    check(0x82b5d4, 'b8010000004883c428c3', 'native save ends after the bool')
    check(0x82b5f4, '488bc2488d5145488bc8', 'native save restores Enabled at +0x45')
    imported(0x82b5fe, 'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEA_N@Z')
    check(0x82b604, 'b8010000004883c428c3', 'native save read ends after the bool')

    start, end = 0x82bf10, 0x82da00
    body = raw(start, end - start)
    literals = []
    for m in re.finditer(rb'\x48\x8d\x15(.{4})', body, re.S):
        target = start + m.start() + 7 + struct.unpack('<i', m[1])[0]
        text = raw(target, 96).split(b'\0')[0]
        if text.isascii() and text:
            literals.append(text.decode())
    names = [s for s in literals if s in PROPERTIES]
    deduped = [s for i, s in enumerate(names) if i == 0 or names[i - 1] != s]
    assert deduped == PROPERTIES, deduped
    enums = json.loads((root / 'rust/risen-formats/data/enum-catalog-rev2045.json').read_text())
    enum_members = {}
    for name in ['gEEffectTargetMode', 'gEEffectLoopMode', 'gEEffectDecayMode', 'gEEffectStopMode']:
        schema = next(s for s in enums['schemas'] if s['name'] == name)
        observed = [s for s in literals if s.startswith(name + '_')]
        expected_names = [m['name'] for m in sorted(schema['members'], key=lambda m: m['value'])]
        assert observed == expected_names, (name, observed, expected_names)
        enum_members[name] = schema['members']

    accessors = {}
    export_text = (root / 'notes/exports/Game.txt').read_text()
    for name in PROPERTIES:
        symbol = f'?Get{name}@gCEffect_PS@@'
        # PE helper stores one name per RVA; use the full export text for folded accessors.
        rows = [line.split('\t') for line in export_text.splitlines() if '\t' + symbol in line]
        assert len(rows) == 1, name
        rva = int(rows[0][0], 16)
        code = raw(rva, 8)
        if code[:3] == bytes.fromhex('488d41'):
            offset, count = code[3], 5
        else:
            assert code[:3] == bytes.fromhex('488d81'), (name, code.hex())
            offset, count = struct.unpack('<I', code[3:7])[0], 8
        assert code[count - 1] == 0xc3
        check(rva, code[:count].hex(), f'{name} accessor at +{offset:#x}')
        accessors[name] = dict(rva=hex(rva), offset=hex(offset))
    assert accessors['Enabled']['offset'] == '0x45'
    report = dict(module_sha256={'Game.dll': expected}, class_version=1, type_id=76,
                  save_relevance=1, savegame_encoding='Native', slots=slots,
                  project_wire='u16 1 only; OnRead ignores the value',
                  native_save_wire='bool Enabled only (+0x45)', properties=PROPERTIES,
                  enum_members=enum_members, accessors=accessors, sites=sites,
                  summary='Effect type76/v1/relevance1: project u16 only; native save Enabled; 15 properties')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n')
    print(report['summary'])


if __name__ == '__main__':
    main()
