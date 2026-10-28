"""Read-only Rev.2045 Skills wire and base/modifier separation; not an edit authorization."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct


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

    def call(rva, target):
        check(rva, 'e8', f'call {hex(target)}')
        assert rva + 5 + struct.unpack('<i', raw(rva + 1, 4))[0] == target

    assert pe.exports[0xf50ff0] == '??_7gCSkills_PS@@6B@'
    assert next(c['type_id'] for c in catalogue['classes'] if c['class_name'] == 'gCSkills_PS') == 86
    slots = {0x08: 0x977780, 0x48: 0x976c70, 0x50: 0x976c20, 0x58: 0x9777c0,
             0x60: 0x9777f0, 0xa0: 0x977790, 0xe8: 0x977770,
             0x160: 0x976bb0, 0x168: 0x976b30, 0x170: 0x976b20}
    for slot, target in slots.items():
        assert struct.unpack('<Q', raw(0xf50ff0 + slot, 8))[0] == pe.base + target, hex(slot)
    check(0x977770, 'b856000000c3', 'type 86')
    check(0x977780, 'b804000000c3', 'current class version 4')
    check(0x976b20, 'b801000000c3', 'save relevance 1, Native profile')
    saved = json.loads((root / 'rust/risen-formats/data/savegame-sets-rev2045.json').read_text())
    assert next(p['encoding'] for p in saved['profiles'] if p['class_name'] == 'gCSkills_PS') == 'Native'
    check(0x9778d0, 'c20000', 'StaticConstructor registers no ordinary properties')
    check(0x9770e0, 'b822000000c3', '34 native editor converters, not serialized properties')
    check(0x976fe4, '49c1e607', 'native converter metadata stride 128')
    check(0x977078, '44897f18', 'converter retains the gESkill index')

    check(0x976c33, 'ba04000000', 'OnWrite writes u16 version 4')
    imported(0x976c38, 'SharedBase.dll!??6bCOStream@@QEAAAEAV0@G@Z')
    check(0x976c41, '488d532041b888000000488bcfff5008', 'OnWrite raw base array +0x20, 136 bytes')
    check(0x976c56, 'b0014883c4205fc3', 'OnWrite returns without modifier/base-set writes')
    imported(0x976c93, 'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEAG@Z')
    check(0x976ca1, '85d20f8493000000', 'OnRead version 0 returns false')
    check(0x976cb8, '8d42fe83f8017752', 'OnRead versions 2/3 select the historical 140-byte path')
    check(0x976cd2, '41b88c000000488d542420488bcbffd6', 'historical read: 35 words into a temporary')
    check(0x976ce2, '41b888000000488d542420488d4f20', 'historical copy keeps first 34 words')
    imported(0x976cf1, 'SharedBase.dll!g_MemCpy')
    check(0x976d12, '41b888000000488d5720488bcbffd6', 'other positive versions: 34 words into base array')

    check(0x977b50, '4863c28b448120c3', 'GetSkillBaseValue is signed long at +0x20 + index*4')
    check(0x977550, '4863c28b8481a8000000c3', 'GetSkillModifyValue is separate array at +0xa8')
    check(0x97808c, '8b849fa800000003449f20', 'GetSkillValue sums modifier and base')
    check(0x9770f6, '33d2', 'SetToDefaults zeros modifier registers')
    defaults = raw(0x9770f0, 0x21f)
    loads = [0x9770f0 + m.start() + 6 + struct.unpack('<i', m[1])[0]
             for m in re.finditer(rb'\x8b\x05(.{4})', defaults, re.S)]
    base_offsets = [m[1][0] for m in re.finditer(rb'\x89\x41(.)', defaults, re.S)]
    base_offsets += [struct.unpack('<I', m[1])[0] for m in re.finditer(rb'\x89\x81(.{4})', defaults, re.S)]
    modify_offsets = [struct.unpack('<I', m[1])[0] for m in re.finditer(rb'\x89\x91(.{4})', defaults, re.S)]
    assert loads == [0x127f918 + i * 128 for i in range(34)]
    assert sorted(base_offsets) == list(range(0x20, 0xa8, 4))
    assert modify_offsets == list(range(0xa8, 0x130, 4))
    call(0x9778bc, 0x9770f0)
    imported(0x977794, 'SharedBase.dll!?PostInitializeProperties@bCObjectBase@@UEAA?AW4bEResult@@XZ')
    check(0x977820, 'e9cbf8ffff', 'Invalidate delegates to SetToDefaults')
    check(0x976b63, '488d532041b888000000488bcfff5008', 'WriteSaveGame stores base array')
    check(0x976b76, '488d93a800000041b888000000488bcfff5008', 'WriteSaveGame also stores modifiers')
    check(0x976bd5, '66837c2440027629', 'ReadSaveGame only reads payload for version >2')
    check(0x976be0, '488d572041b888000000488bcbff5008', 'ReadSaveGame restores base array')
    check(0x976bf3, '488d97a800000041b888000000488bcbff5008', 'ReadSaveGame restores modifiers')

    enum = json.loads((root / 'rust/risen-formats/data/enum-catalog-rev2045.json').read_text())
    skills = next(s for s in enum['schemas'] if s['name'] == 'gESkill')
    labels = {m['value']: m['name'] for m in skills['members'] if 0 <= m['value'] < 34}
    assert set(labels) == set(range(34))
    report = dict(module_sha256={'Game.dll': expected}, class_version=4, type_id=86,
                  save_relevance=1, ordinary_properties=0, slots={hex(k): hex(v) for k, v in slots.items()},
                  project_wire='u16 version + 34 little-endian signed long base values; no modifier array',
                  unobserved_legacy='versions 2/3 read 35 words and discard the last; schema remains observed 1/4 only',
                  base_offsets=[hex(v) for v in sorted(base_offsets)],
                  modifier_offsets=[hex(v) for v in modify_offsets], skill_labels=labels, sites=sites,
                  summary='Skills type86/v4/relevance1: 34 base longs, separate runtime modifiers, no ordinary properties')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n')
    print(report['summary'])


if __name__ == '__main__':
    main()
