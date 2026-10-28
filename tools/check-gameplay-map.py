"""Read-only Rev.2045 MapInfo/Map/MapEntry wire, registrations and accessor offsets; not an edit policy."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct

# Registration order (StaticConstructor literals) and exported accessor offsets.
CLASSES = {
    'gCMapInfo_PS': dict(type_id=103, version=1, vtable=0xf60f08, type_rva=0x9a09c0,
                         version_rva=0x9a08d0, on_read=0x9a08e0, on_write=0x9a0900,
                         ctor=(0x9a03d0, 0x9a0810),
                         fields={'MapImage': 0x20, 'ToolTip': 0x28, 'CalcRotation': 0x40}),
    'gCMap_PS': dict(type_id=68, version=2, vtable=0xef5ed0, type_rva=0x9a0360,
                     version_rva=0x9a0160, on_read=0x9a0170, on_write=0x9a0230,
                     ctor=(0x99e7b0, 0x99f080),
                     fields={'Marker': 0x20, 'Title': 0x30, 'Image': 0x48,
                             'DefaultMarkerImage': 0x50, 'MapTopLeft': 0x58,
                             'MapBottomRight': 0x60, 'CanUse': 0x68, 'Priority': 0x78}),
}
ENTRY = dict(vtable=0xef6188, ctor=(0x99f1c0, 0x99f4c0), fields={'Entity': 0x08, 'Overlay': 0x18})
INHERITED = {
    0x110: 'Engine.dll!?IsReferencedByTemplate@eCEntityPropertySet@@UEBA_NXZ',
    0x160: 'Engine.dll!?ReadSaveGame@eCEntityPropertySet@@UEAA?AW4bEResult@@AEAVbCIStream@@@Z',
    0x168: 'Engine.dll!?WriteSaveGame@eCEntityPropertySet@@UEAA?AW4bEResult@@AEAVbCOStream@@@Z',
    0x170: 'Engine.dll!?GetSaveGameRelevance@eCEntityPropertySet@@UEBA?AW4eEPSSaveGameRelevance@1@XZ',
}
I = 'SharedBase.dll!??5bCIStream@@QEAAAEAV0@'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    PE = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    catalogue = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    saved = json.loads((root / 'rust/risen-formats/data/savegame-sets-rev2045.json').read_text())
    hashes = {name: catalogue['module_sha256'][name] for name in ('Game.dll', 'Engine.dll')}
    hashes['SharedBase.dll'] = 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'
    modules = {name: PE(str(args.game / 'bin' / name)) for name in hashes}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[name], name
    game, engine, shared = [modules[name] for name in hashes]
    sites = []

    def raw(pe, rva, count):
        offset = pe.off(rva)
        assert offset is not None, hex(rva)
        return pe.d[offset:offset + count]

    def check(pe, rva, code, meaning):
        assert raw(pe, rva, len(bytes.fromhex(code))) == bytes.fromhex(code), (hex(rva), meaning)
        sites.append(dict(rva=hex(rva), bytes=code, meaning=meaning))

    def imported(rva, opcode, symbol):
        check(game, rva, opcode, symbol)
        target = rva + 6 + struct.unpack('<i', raw(game, rva + 2, 4))[0]
        assert game.iat[target] == symbol, (hex(rva), game.iat[target])

    def slot(vtable, offset):
        return struct.unpack('<Q', raw(game, vtable + offset, 8))[0] - game.base

    def names(begin, end):
        code = raw(game, begin, end - begin)
        out = []
        for m in re.finditer(rb'\x48\x8d\x15(.{4})', code, re.S):
            text = raw(game, begin + m.start() + 7 + struct.unpack('<i', m[1])[0], 64).split(b'\0')[0]
            if text and text.isascii() and text != b'Setup':
                out.append(text.decode())
        return out

    exports = (root / 'notes/exports/Game.txt').read_text(encoding='utf-8-sig')

    def accessors(cls, fields):
        rows = re.findall(rf'^([0-9a-f]+)\t\?(?:Access|Get)([^@]+)@{cls}@@[^\t]+\t', exports, re.M)
        found = {}
        for address, name in rows:
            if name not in fields:
                continue  # Derived helpers (GetMarkerCount, GetInfo, ...) are not field accessors.
            offset = fields[name]
            check(game, int(address, 16), f'488d41{offset:02x}c3', f'{cls}::{name} at +{offset:#x}')
            found[name] = hex(offset)
        assert set(found) == set(fields), (cls, set(fields) - set(found))
        return found

    types = {c['class_name']: c['type_id'] for c in catalogue['classes']}
    report = dict(module_sha256=hashes, classes={})
    for cls, c in CLASSES.items():
        assert game.exports[c['vtable']] == f'??_7{cls}@@6B@'
        assert types[cls] == c['type_id']
        check(game, c['type_rva'], 'b8' + struct.pack('<I', c['type_id']).hex() + 'c3', f'{cls} type')
        check(game, c['version_rva'], 'b8' + struct.pack('<I', c['version']).hex() + 'c3', f'{cls} version')
        assert slot(c['vtable'], 0x08) == c['version_rva']
        assert slot(c['vtable'], 0x48) == c['on_read'] and slot(c['vtable'], 0x50) == c['on_write']
        for offset, symbol in INHERITED.items():
            imported(slot(c['vtable'], offset), 'ff25', symbol)
        assert not any(p['class_name'] == cls for p in saved['profiles'])
        w = c['on_write']
        check(game, w, '4883ec28488bcaba' + struct.pack('<I', c['version']).hex(), f'{cls} OnWrite emits u16')
        imported(w + 12, 'ff15', 'SharedBase.dll!??6bCOStream@@QEAAAEAV0@G@Z')
        check(game, w + 18, 'b0014883c428c3', f'{cls} OnWrite has no other payload')
        assert names(*c['ctor']) == list(c['fields']), (cls, names(*c['ctor']))
        report['classes'][cls] = dict(type_id=c['type_id'], class_version=c['version'],
                                      properties=list(c['fields']),
                                      accessors=accessors(cls, c['fields']))
    check(engine, 0x6b03b0, '33c0c3', 'base save relevance 0 (not saved)')
    check(engine, 0x6b02b0, 'b001c3', 'base IsReferencedByTemplate true')

    # MapInfo OnRead: u16 into a discarded temporary, nothing else.
    check(game, 0x9a08e0, '4883ec28488bca488d542440', 'MapInfo OnRead version to a temporary')
    imported(0x9a08ec, 'ff15', I + 'AEAG@Z')
    check(game, 0x9a08f2, 'b0014883c428c3', 'MapInfo OnRead has no further fields')
    # Map OnRead: only v1 reads a legacy list (long count, ulong, count x string/vector/bool),
    # all into temporaries; v2 (and any other version) reads nothing more.
    imported(0x9a0181, 'ff15', I + 'AEAG@Z')
    check(game, 0x9a0187, '66837c246801', 'Map OnRead compares the version with 1')
    check(game, 0x9a018d, '0f8586000000', 'Map OnRead skips to return for other versions')
    for rva, symbol in [(0x9a01aa, I + 'AEAJ@Z'), (0x9a01b8, I + 'AEAK@Z'),
                        (0x9a01d7, I + 'AEAVbCString@@@Z'),
                        (0x9a01e5, 'SharedBase.dll!??6bCVector@@QEAAAEAVbCIStream@@AEAV1@@Z'),
                        (0x9a01f3, I + 'AEA_N@Z')]:
        imported(rva, 'ff15', symbol)
    check(game, 0x9a0219, 'b0014883c4405bc3', 'Map OnRead v2 returns without data')

    # gCMapEntry inherits bCObjectBase's u16 201 class data codec (as gCSkillRange does).
    assert game.exports[ENTRY['vtable']] == '??_7gCMapEntry@@6B@'
    for offset, symbol in [(0x08, 'SharedBase.dll!?GetVersion@bCObjectBase@@UEBAGXZ'),
                           (0x48, 'SharedBase.dll!?OnRead@bCObjectBase@@MEAA_NAEAVbCIStream@@@Z'),
                           (0x50, 'SharedBase.dll!?OnWrite@bCObjectBase@@MEAA_NAEAVbCOStream@@@Z')]:
        imported(slot(ENTRY['vtable'], offset), 'ff25', symbol)
    check(shared, 0x7b8e0, '4883ec28b8c9000000488bca668944243841b802000000488b02488d542438ff5008b0014883c428c3',
          'bCObjectBase OnWrite u16 201')
    check(shared, 0x7b910, '4883ec2833c0488bca668944243841b802000000488b02488d542438ff5008b0014883c428c3',
          'bCObjectBase OnRead u16 into a temporary')
    assert names(*ENTRY['ctor']) == list(ENTRY['fields'])
    report['entry'] = dict(class_name='gCMapEntry', class_data='u16 201 (bCObjectBase)',
                           properties=list(ENTRY['fields']),
                           accessors=accessors('gCMapEntry', ENTRY['fields']))
    report.update(save_relevance=0, savegame='not saved (inherited base relevance 0)',
                  referenced_by_template=True, sites=sites,
                  summary='MapInfo type103/v1, Map type68/v2: u16-only project data, not saved; '
                          '3 + 8 properties, gCMapEntry 2 properties')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(report['summary'])


if __name__ == '__main__':
    main()
