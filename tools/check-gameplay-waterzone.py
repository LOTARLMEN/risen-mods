"""Read-only Rev.2045 WaterZone/WaterSubZone wire, registrations and accessor offsets; not an edit policy."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct

# StaticConstructor ranges (up to the next export) and member offsets (exported accessors,
# or the Set/Get pair for the two proxies, which have no Access export).
CLASSES = {
    'gCWaterZone_PS': dict(vtable=0xf41de8, ctor=(0x9457e0, 0x946160), fields={
        'SubZones': 0x20, 'UseWadeMovement': 0x30, 'EffectMaterial': 0x38, 'DepthRange': 0x40,
        'OnContact': 0x48, 'EmitterTemplate': 0x60, 'Emitter': 0x68}),
    'gCWaterSubZone_PS': dict(vtable=0xeb58e0, ctor=(0x946f10, 0x9477d0), fields={
        'FaceNormal': 0x08, 'CoveringPoint': 0x18, 'SquareRadius': 0x30, 'RadiusOffset': 0x34,
        'MinX': 0x40, 'MaxX': 0x44, 'MinZ': 0x48, 'MaxZ': 0x4c}),
}
PROXIES = {'EmitterTemplate': 0x9453e0, 'Emitter': 0x945360}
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

    def call(rva, symbol):
        check(game, rva, 'ff15', symbol)
        target = rva + 6 + struct.unpack('<i', raw(game, rva + 2, 4))[0]
        assert game.iat[target] == symbol, (hex(rva), game.iat[target])

    def slot(vtable, offset):
        return struct.unpack('<Q', raw(game, vtable + offset, 8))[0] - game.base

    def literal(rva):
        assert raw(game, rva, 3) == b'\x48\x8d\x15', hex(rva)
        text = raw(game, rva + 7 + struct.unpack('<i', raw(game, rva + 3, 4))[0], 96)
        return text.split(b'\0')[0].decode()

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
            check(game, int(address, 16), f'488d41{offset:02x}c3', f'{cls}::{name} at +{offset:#x}')
            found[name] = hex(offset)
        return found

    report = dict(module_sha256=hashes, classes={})
    for cls, c in CLASSES.items():
        assert game.exports[c['vtable']] == f'??_7{cls}@@6B@'
        names = [s for s in literals(*c['ctor']) if s in c['fields']]
        assert names == list(c['fields']), (cls, names)
        found = accessors(cls, c['fields'])
        if cls == 'gCWaterZone_PS':
            for name, rva in PROXIES.items():
                assert game.exports[rva].startswith(f'?Set{name}@{cls}@@'), name
                offset = c['fields'][name]
                check(game, rva, f'4883c1{offset:02x}48ff25', f'{cls}::Set{name} at +{offset:#x}')
                found[name] = hex(offset)
        assert set(found) == set(c['fields']), (cls, set(c['fields']) ^ set(found))
        categories = sorted({s for s in literals(*c['ctor']) if s not in c['fields']})
        report['classes'][cls] = dict(properties=names, offsets={n: found[n] for n in names},
                                      categories=categories)

    # The set: type 91, class version 79, OnWrite always writes a u16 1 (and stores it in the
    # member +0x58); OnRead reads that u16 back into +0x58 without checking it.
    z = CLASSES['gCWaterZone_PS']['vtable']
    types = {c['class_name']: c['type_id'] for c in catalogue['classes']}
    assert types['gCWaterZone_PS'] == 91
    for offset, rva, code, meaning in [
            (0xe8, 0x945430, 'b85b000000c3', 'type 91'),
            (0x08, 0x945440, 'b84f000000c3', 'class version 79'),
            (0x50, 0x9452d0, '4883ec28488bc2ba0100000066895158488bc8', 'OnWrite stores and writes u16 1'),
            (0x48, 0x945300, '4883ec28488bc2488d5158488bc8', 'OnRead reads the u16 into +0x58'),
            (0x110, 0x945450, '32c0c3', 'IsReferencedByTemplate false')]:
        assert slot(z, offset) == rva, (meaning, hex(slot(z, offset)))
        check(game, rva, code, f'gCWaterZone_PS {meaning}')
    call(0x9452e3, 'SharedBase.dll!??6bCOStream@@QEAAAEAV0@G@Z')
    call(0x94530e, 'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEAG@Z')
    check(game, 0x9452e9, 'b0014883c428c3', 'OnWrite returns true')
    check(game, 0x945314, 'b0014883c428c3', 'OnRead returns true')
    for offset, symbol in INHERITED.items():
        thunk(slot(z, offset), symbol)
    check(engine, 0x6b03b0, '33c0c3', 'base save relevance 0 (not saved)')
    assert not any(s['class_name'] == 'gCWaterZone_PS' for s in saved['profiles'])

    # PostInitializeProperties defaults: UseWadeMovement true, EffectMaterial "water", DepthRange 200.
    check(game, 0x945473, 'c6433001', 'default UseWadeMovement true')
    assert literal(0x945477) == 'water'
    sites.append(dict(rva='0x945477', bytes='488d15', meaning='default EffectMaterial "water"'))
    check(game, 0x945489, 'c7434000004843', 'default DepthRange 200.0')
    # GetEmitter recreates the emitter (CreateEmitter) when the Emitter proxy does not resolve.
    check(game, 0x945395, '4883c168ff15', 'GetEmitter resolves Emitter +0x68')
    check(game, 0x94539f, '4885c07508488bcfe8a4010000', 'GetEmitter calls CreateEmitter if missing')

    # Sub-zones: bCObjectBase version 201 and their own OnRead/OnWrite payload: u16 version,
    # FaceNormal, CoveringPoint (u8 1, u32 count, count vectors), SquareRadius, RadiusOffset,
    # MinX/MaxX/MinZ/MaxZ. OnRead skips the payload below version 2; it reads the array's u8
    # without branching on it, so a payload is only native-readable with the count present.
    s = CLASSES['gCWaterSubZone_PS']['vtable']
    check(shared, 0x7c180, 'b8c9000000c3', 'bCObjectBase::GetVersion 201')
    thunk(slot(s, 0x08), OBJECT_BASE_VERSION)
    assert (slot(s, 0x48), slot(s, 0x50)) == (0x947b00, 0x947ba0)
    check(game, 0x947bb3, 'ff5008', 'sub-zone OnWrite writes GetVersion()')
    check(game, 0x947b1e, '66837c2440027267', 'sub-zone OnRead skips the payload below version 2')
    check(game, 0x947bcf, 'b201', 'sub-zone OnWrite writes CoveringPoint u8 1')
    check(game, 0x947b3a, 'e8a133d7ff', 'sub-zone OnRead reads CoveringPoint (bTValArray<bCVector>)')
    check(game, 0x6baef0, '488bcb488d542430', 'bTValArray<bCVector> read: u8')
    check(game, 0x6baefe, '488d542438c744243800000000488bcbff15', 'then always a u32 count')

    report.update(type_id=91, class_version=79, project_wire='u16 1 (OnWrite constant, OnRead into +0x58)',
                  save_relevance=0, savegame='not saved (inherited base relevance 0)',
                  referenced_by_template=False,
                  defaults=dict(UseWadeMovement=True, EffectMaterial='water', DepthRange=200.0),
                  sub_zone_wire='bCObjectBase version 201; u16 version, FaceNormal, CoveringPoint '
                                '(u8 1, u32 count, vectors), SquareRadius, RadiusOffset, MinX, MaxX, '
                                'MinZ, MaxZ',
                  sites=sites,
                  summary='WaterZone type91/v79: class data u16 1, not saved, not template-referenced; '
                          '7 properties; WaterSubZone v201 with 8 registered members in its own payload')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(report['summary'])


if __name__ == '__main__':
    main()
