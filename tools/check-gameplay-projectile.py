"""Read-only Rev.2045 Projectile2/FlightPath wire, registrations and accessor offsets; not an edit policy."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct

# StaticConstructor ranges (up to the next export) and exported accessor offsets.
CLASSES = {
    'gCProjectile2_PS': dict(vtable=0xf48640, ctor=(0x954900, 0x955c10), fields={
        'StartVelocity': 0x20, 'PivotOffset': 0x24, 'PivotStuckOffset': 0x28,
        'FlightPathType': 0x30, 'FlightPathBallistic': 0x40, 'FlightPathSeeking': 0x58,
        'EnableSweepTest': 0x70, 'SweepTestRadius': 0x74, 'ShootEffect': 0x78,
        'ShootScript': 0x80, 'OnIntersectScript': 0x90, 'OnHitScript': 0xa0,
        'DistanceToImpact': 0xb0, 'EnableSpining': 0xb4, 'SpiningSpeed': 0xb8}),
    'gCFlightPathBallistic': dict(vtable=0xec4108, ctor=(0x951ac0, 0x951e30), on=(0x951ed0, 0x951ee0),
                                  fields={'VelocityLoss': 0x08, 'DeactivationVelocity': 0x0c,
                                          'Gravity': 0x10}),
    'gCFlightPathSeeking': dict(vtable=0xec4008, ctor=(0x9526f0, 0x952850), on=(0x952910, 0x952920),
                                fields={'TargetEntity': 0x08}),
    'gCFlightPathBase': dict(vtable=0xec4208, ctor=(0x9524c0, 0x9524d0), on=(0x9525a0, 0x9525b0),
                             fields={}),
}
INHERITED = {
    0x160: 'Engine.dll!?ReadSaveGame@eCEntityPropertySet@@UEAA?AW4bEResult@@AEAVbCIStream@@@Z',
    0x168: 'Engine.dll!?WriteSaveGame@eCEntityPropertySet@@UEAA?AW4bEResult@@AEAVbCOStream@@@Z',
    0x170: 'Engine.dll!?GetSaveGameRelevance@eCEntityPropertySet@@UEBA?AW4eEPSSaveGameRelevance@1@XZ',
}
OBJECT_BASE_VERSION = 'SharedBase.dll!?GetVersion@bCObjectBase@@UEBAGXZ'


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

    def thunk(rva, symbol):
        check(game, rva, 'ff25', symbol)
        target = rva + 6 + struct.unpack('<i', raw(game, rva + 2, 4))[0]
        assert game.iat[target] == symbol, (hex(rva), game.iat[target])

    def slot(vtable, offset):
        return struct.unpack('<Q', raw(game, vtable + offset, 8))[0] - game.base

    def literals(begin, end):
        code = raw(game, begin, end - begin)
        out = []
        for m in re.finditer(rb'\x48\x8d\x15(.{4})', code, re.S):
            text = raw(game, begin + m.start() + 7 + struct.unpack('<i', m[1])[0], 96).split(b'\0')[0]
            if text and text.isascii():
                out.append(text.decode())
        return out

    exports = (root / 'notes/exports/Game.txt').read_text(encoding='utf-8-sig')

    def accessors(cls, fields):
        rows = re.findall(rf'^([0-9a-f]+)\t\?Access([^@]+)@{cls}@@[^\t]+\t', exports, re.M)
        found = {}
        for address, name in rows:
            offset = fields[name]
            code = f'488d41{offset:02x}c3' if offset < 0x80 else '488d81' + struct.pack('<I', offset).hex() + 'c3'
            check(game, int(address, 16), code, f'{cls}::{name} at +{offset:#x}')
            found[name] = hex(offset)
        assert set(found) == set(fields), (cls, set(fields) ^ set(found))
        return found

    report = dict(module_sha256=hashes, classes={})
    for cls, c in CLASSES.items():
        assert game.exports[c['vtable']] == f'??_7{cls}@@6B@'
        names = [s for s in literals(*c['ctor']) if s in c['fields']]
        assert names == list(c['fields']), (cls, names)
        report['classes'][cls] = dict(properties=names, accessors=accessors(cls, c['fields']))

    # The set: type 70, class version 1, no project payload at all, own IsReferencedByTemplate.
    p = CLASSES['gCProjectile2_PS']['vtable']
    types = {c['class_name']: c['type_id'] for c in catalogue['classes']}
    assert types['gCProjectile2_PS'] == 70
    for offset, rva, code, meaning in [
            (0xe8, 0x953ec0, 'b846000000c3', 'type 70'),
            (0x08, 0x953ed0, 'b801000000c3', 'class version 1'),
            (0x48, 0x953de0, 'b001c3', 'OnRead reads nothing'),
            (0x50, 0x953dd0, 'b001c3', 'OnWrite writes nothing (empty class data)'),
            (0x110, 0x953df0, 'b001c3', 'IsReferencedByTemplate true')]:
        assert slot(p, offset) == rva, (meaning, hex(slot(p, offset)))
        check(game, rva, code, f'gCProjectile2_PS {meaning}')
    for offset, symbol in INHERITED.items():
        thunk(slot(p, offset), symbol)
    check(engine, 0x6b03b0, '33c0c3', 'base save relevance 0 (not saved)')
    assert not any(s['class_name'] == 'gCProjectile2_PS' for s in saved['profiles'])

    # Embedded flight paths: bCObjectBase version 201 and OnRead/OnWrite without payload.
    check(shared, 0x7c180, 'b8c9000000c3', 'bCObjectBase::GetVersion 201')
    for cls in ('gCFlightPathBallistic', 'gCFlightPathSeeking', 'gCFlightPathBase'):
        c = CLASSES[cls]
        thunk(slot(c['vtable'], 0x08), OBJECT_BASE_VERSION)
        assert (slot(c['vtable'], 0x48), slot(c['vtable'], 0x50)) == c['on'], cls
        check(game, c['on'][0], 'b001c3', f'{cls} OnRead reads nothing')
        check(game, c['on'][1], 'b001c3', f'{cls} OnWrite writes nothing')

    enums = json.loads((root / 'rust/risen-formats/data/enum-catalog-rev2045.json').read_text())
    schema = next(s for s in enums['schemas'] if s['name'] == 'gEFlightPathType')
    observed = [s for s in literals(*CLASSES['gCProjectile2_PS']['ctor']) if s.startswith('gEFlightPathType_')]
    members = sorted(schema['members'], key=lambda m: m['value'])
    assert observed == [m['name'] for m in members], observed
    report.update(type_id=70, class_version=1, project_wire='none (OnRead/OnWrite return true)',
                  save_relevance=0, savegame='not saved (inherited base relevance 0)',
                  referenced_by_template=True,
                  flight_path_wire='bCObjectBase version 201, no class data',
                  enum_members={'gEFlightPathType': members}, sites=sites,
                  summary='Projectile2 type70/v1: no project class data, not saved; 15 properties; '
                          'FlightPathBallistic 3 / Seeking 1 property, no class data')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(report['summary'])


if __name__ == '__main__':
    main()
