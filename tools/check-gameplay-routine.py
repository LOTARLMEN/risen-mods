"""Read-only Rev.2045 ScriptRoutine wire, version and property registrations; not an edit authorization."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct

PROPERTIES = ['Routine', 'CurrentTask', 'TaskTime', 'TaskPosition', 'StateTime', 'StatePosition',
              'CommandTime', 'LockAIInterrupt', 'LockAIResult', 'AIDelay', 'LastTask', 'CurrentState',
              'CurrentBreakBlock', 'AniState', 'FallbackAniState', 'ActionString', 'ActionTarget',
              'AmbientAction', 'AIMode', 'LastAIMode', 'EndAttackTimestamp', 'HitDirection', 'RoutineChanged']
# Names stored by older saves only; none is registered by Rev.2045.
LEGACY = ['Action', 'LockDamageInterrupt']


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

    vtable = 0xf4ed10
    assert pe.exports[vtable] == '??_7gCScriptRoutine_PS@@6B@'
    assert next(c['type_id'] for c in catalogue['classes'] if c['class_name'] == 'gCScriptRoutine_PS') == 36
    entries = [struct.unpack('<Q', raw(vtable + i * 8, 8))[0] - pe.base for i in range(64)]
    slots = {}
    for name, target in [('OnWrite', 0x966140), ('OnRead', 0x966160), ('GetVersion', 0x9665a0),
                         ('GetPropertySetType', 0x966590), ('GetSaveGameRelevance', 0x9659f0),
                         ('IsReferencedByTemplate', 0x966580)]:
        assert entries.count(target) == 1, name
        slots[name] = hex(entries.index(target) * 8)
    check(0x966590, 'b824000000c3', 'type 36')
    check(0x9665a0, 'b801000000c3', 'current class version 1')
    check(0x9659f0, 'b801000000c3', 'save relevance 1')
    check(0x966580, '32c0c3', 'IsReferencedByTemplate false')
    saved = json.loads((root / 'rust/risen-formats/data/savegame-sets-rev2045.json').read_text())
    assert next(p['encoding'] for p in saved['profiles'] if p['class_name'] == 'gCScriptRoutine_PS') == 'Native'

    # OnWrite: u16 1 and nothing else; OnRead: one u16 into a stack slot, discarded, any version.
    check(0x966144, '488bcaba01000000', 'OnWrite version 1')
    imported(0x96614c, 'SharedBase.dll!??6bCOStream@@QEAAAEAV0@G@Z')
    check(0x966152, 'b0014883c428c3', 'OnWrite writes nothing after the version')
    check(0x966164, '488bca488d542440', 'OnRead target is a stack temporary')
    imported(0x96616c, 'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEAG@Z')
    check(0x966172, 'b0014883c428c3', 'OnRead ignores the version and reads nothing else')

    # StaticConstructor registration order (literal operands of lea rdx, [rip+x]).
    start, end = 0x966d30, 0x96a9b0
    body = raw(start, end - start)
    literals = []
    for m in re.finditer(rb'\x48\x8d\x15(.{4})', body, re.S):
        target = start + m.start() + 7 + struct.unpack('<i', m[1])[0]
        text = raw(target, 64).split(b'\0')[0]
        if text.isascii() and text:
            literals.append(text.decode())
    names = [s for s in literals if s in PROPERTIES + LEGACY]
    # Each property registers its name twice in a row (name and display name).
    deduped = [s for i, s in enumerate(names) if i == 0 or names[i - 1] != s]
    assert deduped == PROPERTIES, deduped
    assert 'The start routine script' in literals
    enum = json.loads((root / 'rust/risen-formats/data/enum-catalog-rev2045.json').read_text())
    enums = {s['name']: len(s['members']) for s in enum['schemas']
             if s['name'] in ('gEAniState', 'gEAmbientAction', 'gEAIMode', 'gEHitDirection', 'gEAction')}
    # The legacy Action property's enum is gone from Rev.2045 too.
    assert enums == {'gEAniState': 30, 'gEAmbientAction': 3, 'gEAIMode': 13, 'gEHitDirection': 2}, enums

    report = dict(module_sha256={'Game.dll': expected}, class_version=1, type_id=36, save_relevance=1,
                  savegame_encoding='Native', is_referenced_by_template=False, slots=slots,
                  project_wire={'any': 'u16 version only (OnWrite writes 1, OnRead discards it)'},
                  properties=PROPERTIES, legacy_properties=LEGACY, enum_members=enums, sites=sites,
                  summary='ScriptRoutine type36/v1/relevance1: class data u16 only, 23 registered properties')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n')
    print(report['summary'])


if __name__ == '__main__':
    main()
