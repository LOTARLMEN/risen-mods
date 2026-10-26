"""Read-only Rev.2045 gCCombatSystem_PS wire, registration and species-cache checks."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct

# Native registration order, verified against StaticConstructor and the exported accessors.
OFFSETS = {
    'CombatSpecies': 0x20, 'ActiveFightAI': 0x28, 'PassiveFightAI': 0x30,
    'FightAIMode': 0x38, 'ActiveAttacker': 0x48, 'FightVoice': 0x58,
}
TYPES = {
    'CombatSpecies': 'bCString', 'ActiveFightAI': 'bCString', 'PassiveFightAI': 'bCString',
    'FightAIMode': 'bTPropertyContainer<enum gECombatFightAIMode>',
    'ActiveAttacker': 'eCEntityProxy', 'FightVoice': 'bCString',
}
VTABLE = 0xed53d0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    PE = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    catalog = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    saved = json.loads((root / 'rust/risen-formats/data/savegame-sets-rev2045.json').read_text())
    hashes = {name: catalog['module_sha256'][name] for name in ('Game.dll', 'Engine.dll')}
    hashes['SharedBase.dll'] = 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'
    modules = {name: PE(str(args.game / 'bin' / name)) for name in hashes}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[name], name
    game, engine, shared = [modules[name] for name in hashes]

    def raw(pe, rva, n):
        return pe.d[pe.off(rva):pe.off(rva) + n]

    def check(pe, rva, code):
        assert raw(pe, rva, len(bytes.fromhex(code))) == bytes.fromhex(code), hex(rva)

    def imported(pe, rva, opcode, symbol):
        check(pe, rva, opcode)
        target = rva + 6 + struct.unpack('<i', raw(pe, rva + 2, 4))[0]
        assert pe.iat[target] == symbol, pe.iat[target]

    def slot(offset):
        return struct.unpack('<Q', raw(game, VTABLE + offset, 8))[0] - game.base

    types = {c['class_name']: c['type_id'] for c in catalog['classes']}
    assert types['gCCombatSystem_PS'] == 96
    assert game.exports[VTABLE] == '??_7gCCombatSystem_PS@@6B@'
    check(game, 0x7f6610, 'b801000000c3')  # GetVersion: class version 1
    check(game, 0x7f6600, 'b860000000c3')  # GetPropertySetType: 96
    check(game, 0x7f65f0, 'b001c3')        # IsReferencedByTemplate: true
    slots = {0x08: 0x7f6610, 0xe8: 0x7f6600, 0x110: 0x7f65f0, 0x58: 0x7f6640, 0x60: 0x7f6670,
             0xa0: 0x7f6620, 0xc8: 0x7f6710, 0x180: 0x7f6580, 0x1d0: 0x4e4ec0, 0x1d8: 0x4e4ed0,
             0x1e0: 0x4e4e10, 0x1e8: 0x4e4e70, 0x248: 0x7f6700, 0x290: 0x7f65a0}
    inherited = {
        0x48: 'Engine.dll!?OnRead@eCEntityPropertySet@@UEAA_NAEAVbCIStream@@@Z',
        0x50: 'Engine.dll!?OnWrite@eCEntityPropertySet@@UEAA_NAEAVbCOStream@@@Z',
        0xa8: 'SharedBase.dll!?HandleDeprecatedProperty@bCObjectBase@@UEAA_NAEBVbCString@@0AEAVbCIStream@@@Z',
        0x160: 'Engine.dll!?ReadSaveGame@eCEntityPropertySet@@UEAA?AW4bEResult@@AEAVbCIStream@@@Z',
        0x168: 'Engine.dll!?WriteSaveGame@eCEntityPropertySet@@UEAA?AW4bEResult@@AEAVbCOStream@@@Z',
        0x170: 'Engine.dll!?GetSaveGameRelevance@eCEntityPropertySet@@UEBA?AW4eEPSSaveGameRelevance@1@XZ',
        0x1f0: 'Engine.dll!?OnEnterProcessingRange@eCEntityPropertySet@@MEAAXXZ',
        0x1f8: 'Engine.dll!?OnExitProcessingRange@eCEntityPropertySet@@MEAAXXZ',
        0x250: 'Engine.dll!?OnPostRead@eCEntityPropertySet@@UEAAXXZ',
        0x278: 'Engine.dll!?OnUpdatedWorldMatrix@eCEntityPropertySet@@MEAAXAEBVbCMatrix@@0@Z',
    }
    for offset, target in slots.items():
        assert slot(offset) == target, hex(offset)
    for offset, symbol in inherited.items():
        imported(game, slot(offset), 'ff25', symbol)
    # Base eCEntityPropertySet wire: u16 2 plus the RenderingEnabled bit (+0x18 bit0).
    # Version <= 1 sets the bit without reading a byte; there is no class payload.
    check(engine, 0x6b0563, 'ba02000000')
    check(engine, 0x6b056e, '0fb65318488bcf80e201')
    check(engine, 0x6b04fe, '66837c2448017628')  # cmp version,1; jbe set-bit path
    check(engine, 0x6b0514, '0fb64424403243182401304318')
    check(engine, 0x6b052e, '804b1801b001')
    check(engine, 0x6b0150, '806118fe085118c3')  # EnableRendering
    check(engine, 0x6b0160, '0fb641182401c3')    # IsRenderingEnabled
    check(engine, 0x6b03b0, '33c0c3')            # inherited save relevance 0
    check(shared, 0x7d290, '32c0c3')             # base deprecated handler returns false
    assert not any(p['class_name'] == 'gCCombatSystem_PS' for p in saved['profiles'])
    # PostInitializeProperties only calls the base: no authored defaults.
    imported(game, 0x7f6624, 'ff15', 'SharedBase.dll!?PostInitializeProperties@bCObjectBase@@UEAA?AW4bEResult@@XZ')
    check(game, 0x7f662a, 'b8010000004883c428c3')
    # Changing CombatSpecies releases and clears the cached species (+0x80); GetSpecies
    # re-resolves it lazily, lower-cased, from gCCombatAdmin's map and may return null.
    check(game, 0x7f6728, '488d1569dd3c00')
    check(game, 0x7f673c, '488b8b80000000'), check(game, 0x7f6751, '48c7838000000000000000')
    check(game, 0x7f8cb6, '488b8180000000'), check(game, 0x7f8cdd, '488d5620')
    imported(game, 0x7f8cf6, 'ff15', 'SharedBase.dll!?MakeLower@bCString@@QEAAAEAV1@XZ')
    check(game, 0x7f8d6b, '4889be80000000')
    check(game, 0x7f776e, 'e83d150000'), check(game, 0x7f7776, '4885c0')  # GetStyle checks null
    loader = {0x7ca7ec: 'compiled_combatspecies', 0x7ca7fd: '#G3:/data/compiled/library/',
              0x7ca80e: '#G3:/data/raw/library/combatspecies/', 0x7ca81f: '.xcs'}
    for rva, text in loader.items():
        target = rva + 7 + struct.unpack('<i', raw(game, rva + 3, 4))[0]
        assert game.cstr(game.off(target)) == text, text

    exports = (root / 'notes/exports/Game.txt').read_text(encoding='utf-8-sig')
    rows = re.findall(r'^([0-9a-f]+)\t(\?Access([^@]+)@gCCombatSystem_PS@@[^\t]+)\t', exports, re.M)
    assert {name for _, _, name in rows} == set(OFFSETS)
    accessors = []
    for address, symbol, name in rows:
        rva = int(address, 16)
        assert symbol.encode() + b'\0' in game.d
        check(game, rva, '488d41%02xc3' % OFFSETS[name])
        accessors.append(dict(field=name, rva=hex(rva), offset=hex(OFFSETS[name])))
    check(game, 0x4e4ee0, 'f30f1081c4000000c3')  # runtime NextAttackTimeStamp, not authored

    begin, end = 0x7f7bd0, 0x7f8540
    code = raw(game, begin, end - begin)
    names = []
    for match in re.finditer(rb'\x48\x8d\x15(.{4})', code, re.S):
        rva = begin + match.start()
        target = rva + 7 + struct.unpack('<i', match[1])[0]
        offset = game.off(target)
        if offset is not None and game.cstr(offset) in OFFSETS:
            names.append((rva, game.cstr(offset)))
    assert [name for _, name in names] == list(OFFSETS)
    registrations = []
    for i, (rva, name) in enumerate(names):
        block = raw(game, rva, (names[i + 1][0] if i + 1 < len(names) else end) - rva)
        stores = [m for m in re.finditer(rb'\xc7\x05(.{4})(.{4})', block, re.S)
                  if struct.unpack('<I', m[2])[0] == OFFSETS[name]]
        assert len(stores) == 1, name
        assert block.count(b'\xff\x15') >= 2, name
        types_vt = sorted({struct.unpack('<I', m[1])[0] for m in re.finditer(rb'\x48\x8d\x86(.{4})', block, re.S)})
        registrations.append(dict(field=name, type=TYPES[name], offset=hex(OFFSETS[name]),
                                  site=hex(rva + stores[0].start()), type_vtables=[hex(v) for v in types_vt]))
    by_type = {}
    for r in registrations:
        by_type.setdefault(r['type'], set()).add(tuple(r['type_vtables']))
    assert all(len(v) == 1 for v in by_type.values()) and len(by_type) == 3, by_type
    report = dict(module_sha256=hashes, class_version=1, type_id=96, save_relevance=0,
                  wire='base eCEntityPropertySet: u16 2 + RenderingEnabled bit; v<=1 sets the bit',
                  slots={hex(k): hex(v) for k, v in slots.items()},
                  inherited={hex(k): v for k, v in inherited.items()},
                  accessors=accessors, registrations=registrations,
                  runtime_only={'NextAttackTimeStamp': '0xc4', 'CachedSpecies': '0x80'},
                  species=dict(loader={hex(k): v for k, v in loader.items()},
                               lookup='lower-cased gCCombatAdmin map, null when absent; GetStyle checks null'),
                  summary='CombatSystem v1/type96/relevance0, base u16+bool wire; 6 registrations, 6 accessors, 14 own + 10 inherited slots')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n')
    print(report['summary'])


if __name__ == '__main__':
    main()
