"""Read-only Rev.2045 Party value-domain evidence (setters, PartyArea gate); not an edit authorization."""
import argparse
import hashlib
import json
from pathlib import Path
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
    expected = {name: catalogue['module_sha256'][name] for name in ('Game.dll', 'Engine.dll')}
    modules = {name: PE(str(args.game / 'bin' / name)) for name in expected}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == expected[name], name
    sites = []

    def raw(pe, rva, count):
        return pe.d[pe.off(rva):pe.off(rva) + count]

    def check(module, rva, code, meaning):
        pe = modules[module]
        assert raw(pe, rva, len(bytes.fromhex(code))) == bytes.fromhex(code), (module, hex(rva), meaning)
        sites.append(dict(module=module, rva=hex(rva), bytes=code, meaning=meaning))

    def imported(module, rva, symbol, meaning):
        check(module, rva, 'ff15', meaning)
        pe = modules[module]
        assert pe.iat[rva + 6 + struct.unpack('<i', raw(pe, rva + 2, 4))[0]] == symbol, (hex(rva), meaning)

    # Setters: plain stores between the property-change notifications (vtable +0xB0 / +0xB8).
    for rva, store, field in [(0x604790, (0x6047bd, '894728'), 'PartyMemberType u32 at +0x28'),
                              (0x6047e0, (0x60480d, '884730'), 'Waiting byte at +0x30'),
                              (0x604830, (0x60485d, '884731'), 'AutoRejoin byte at +0x31'),
                              (0x604880, (0x6048a3, '488d4f38'), 'PartyArea bCString at +0x38')]:
        assert modules['Game.dll'].exports[rva].startswith('?Set'), hex(rva)
        check('Game.dll', store[0], store[1], field + ', no range check')
    imported('Game.dll', 0x6048aa, 'SharedBase.dll!??4bCString@@QEAAAEAV0@AEBV0@@Z', 'PartyArea copied as is')

    # gCRuntimeInfo::PrepareExecute: a nonempty PartyArea must contain the NPC, else the info is refused.
    check('Game.dll', 0x8b5d15, '488d5838', 'PartyArea of the info owner Party PS')
    imported('Game.dll', 0x8b5d1c, 'SharedBase.dll!?IsEmpty@bCString@@QEBA_NXZ', 'empty PartyArea: no gate')
    imported('Game.dll', 0x8b5d34,
             'Engine.dll!?IsInAreaWithProperty@eCAreaAdmin@@QEAA_NAEBVeCGeometryEntity@@AEBVbCString@@@Z',
             'NPC must be inside an area with that property name')
    assert modules['Game.dll'].string_at(0xd86748) == '"IS_2_Running_NotAllowedPartyArea"'
    check('Game.dll', 0x8b5d3e, '488d15', 'refusal reason IS_2_Running_NotAllowedPartyArea')

    # eCAreaAdmin::IsInAreaWithProperty: box test, then case-sensitive name match in PropertyNameList.
    engine = modules['Engine.dll']
    assert engine.exports[0x4e18b0].startswith('?IsInAreaWithProperty@eCAreaAdmin@@')
    imported('Engine.dll', 0x4e1953, 'SharedBase.dll!?Contains@bCBox@@QEBA_NAEBVbCVector@@@Z', 'area box test')
    imported('Engine.dll', 0x4e197e, 'SharedBase.dll!??8bCString@@QEBA_NAEBV0@@Z', 'case-sensitive name match')

    enum = json.loads((root / 'rust/risen-formats/data/enum-catalog-rev2045.json').read_text())
    schema = next(s for s in enum['schemas'] if s['name'] == 'gEPartyMemberType')
    members = {m['value']: m['name'] for m in schema['members']}
    assert sorted(members) == list(range(7)), members

    report = dict(
        module_sha256=expected, sites=sites, member_types=members,
        rules=dict(PartyMemberType='enum value 0..6, container header unchanged',
                   Waiting='raw byte 0 or 1', AutoRejoin='raw byte 0 or 1 (only where the property exists)',
                   PartyArea='empty, or an exact (case-sensitive) eCArea_StringProperty_PS name'),
        limits=['Setters have no range checks; the enum/bool domain comes from the property types.',
                'Area existence is a mounted-corpus fact; reachability of the area is not checked.'],
        summary='Party domain: plain setters (+0x28/+0x30/+0x31/+0x38); nonempty PartyArea gates infos '
                'by case-sensitive area property name',
    )
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(report['summary'])


if __name__ == '__main__':
    main()
