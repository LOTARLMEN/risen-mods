"""Read-only Rev.2045 Damage/Door wire, accessor, save and lifecycle evidence."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct

OFFSETS = {
    'gCDamage_PS': {'DamageType': 0x20, 'Agressor': 0x30, 'DamageBonus': 0x40,
                    'DamageAmount': 0x44, 'DamageMultiplier': 0x48, 'HitBone': 0x4c,
                    'DamageScript': 0x50},
    'gCDoor_PS': {'Status': 0x20},
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    pe_type = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    catalogue = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    saved = json.loads((root / 'rust/risen-formats/data/savegame-sets-rev2045.json').read_text())
    hashes = {name: catalogue['module_sha256'][name] for name in ('Game.dll', 'Engine.dll')}
    modules = {name: pe_type(str(args.game / 'bin' / name)) for name in hashes}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[name], name
        assert saved['module_sha256'][name] == hashes[name]
    game, engine = modules['Game.dll'], modules['Engine.dll']

    def check(pe, rva, code):
        raw = bytes.fromhex(code)
        assert pe.d[pe.off(rva):pe.off(rva) + len(raw)] == raw, hex(rva)

    def imported(pe, rva, opcode, symbol):
        check(pe, rva, opcode)
        iat = rva + 6 + struct.unpack_from('<i', pe.d, pe.off(rva + 2))[0]
        assert pe.iat[iat] == symbol, pe.iat[iat]
        return symbol

    for rva, prefix in [(0x808150, '4883ec28488bcaba4e000000'),
                        (0x8d0cc0, '4883ec28488bcaba01000000')]:
        check(game, rva, prefix)
        imported(game, rva + 12, 'ff15', 'SharedBase.dll!??6bCOStream@@QEAAAEAV0@G@Z')
        check(game, rva + 18, 'b0014883c428c3')
    check(game, 0x808170, '40534883ec20488bc2488bd9488bc8488d542440')
    imported(game, 0x808184, 'ff15', 'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEAG@Z')
    # u16 <78 resets +0x48 to 1; no additional class data is read.
    check(game, 0x80818a, '66837c24404eb0017307c743480000803f4883c4205bc3')
    check(game, 0x8d0ce0, '4883ec28488bca488d542440')
    imported(game, 0x8d0cec, 'ff15', 'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEAG@Z')
    check(game, 0x8d0cf2, 'b0014883c428c3')
    for rva, code in {
        0x8082d0: 'b829000000c3', 0x8082e0: 'b84e000000c3',
        0x8d0de0: 'b839000000c3', 0x8d0df0: 'b801000000c3',
        0x8d0cb0: 'b802000000c3',
        0x808304: 'c743440a000000c7434000000000c743480000803fc7434cffffffff',
        0x8d0dd0: '0fb6c283f001894128c3',
    }.items():
        check(game, rva, code)
    exports = (root / 'notes/exports/Game.txt').read_text(encoding='utf-8-sig')
    accessors = {}
    for cls, offsets in OFFSETS.items():
        rows = re.findall(r'^([0-9a-f]+)\t(\?Access([^@]+)@' + cls + r'@@[^\t]+)\t', exports, re.M)
        assert {name for _, _, name in rows} == set(offsets)
        accessors[cls] = []
        for text, symbol, name in rows:
            rva = int(text, 16)
            assert symbol.encode() + b'\0' in game.d
            check(game, rva, '488d41' + f'{offsets[name]:02x}' + 'c3')
            accessors[cls].append(dict(field=name, rva=hex(rva), offset=hex(offsets[name])))
    # Native registration has 6 fields, excluding the HitBone runtime accessor.
    registrations = {
        0x80857b: (0x20, 0x128feb8),
        0x8086bb: (0x30, 0x128fef8),
        0x8087fb: (0x40, 0x128ff38),
        0x808930: (0x44, 0x128ff78),
        0x808a70: (0x48, 0x128ffb8),
        0x808bac: (0x50, 0x128fff8),
        0x8d1072: (0x20, 0x129b168),
    }
    for rva, (offset, address) in registrations.items():
        check(game, rva, 'c705')
        displacement, immediate = struct.unpack_from('<iI', game.d, game.off(rva + 2))
        assert rva + 10 + displacement == address
        assert immediate == offset

    inherited = {0xa8: 'HandleDeprecatedProperty', 0x128: 'IsVisual',
                 0x138: 'IsPhysicRelevant', 0x160: 'ReadSaveGame',
                 0x168: 'WriteSaveGame', 0x1f0: 'OnEnterProcessingRange',
                 0x240: 'GetBoundary', 0x278: 'OnUpdatedWorldMatrix'}
    classes = []
    for cls, vt, slots in [
        ('gCDamage_PS', 0xed6e38, {8: 0x8082e0, 0x48: 0x808170, 0x50: 0x808150, 0x170: 0x78202d}),
        ('gCDoor_PS', 0xf30c00, {8: 0x8d0df0, 0x48: 0x8d0ce0, 0x50: 0x8d0cc0, 0x170: 0x8d0cb0,
                                0x130: 0x8d0d90, 0x290: 0x8d0d00}),
    ]:
        assert game.exports[vt] == f'??_7{cls}@@6B@'
        for slot, target in slots.items():
            assert struct.unpack_from('<Q', game.d, game.off(vt + slot))[0] == game.base + target
        callbacks = []
        for slot, method in inherited.items():
            target = struct.unpack_from('<Q', game.d, game.off(vt + slot))[0] - game.base
            check(game, target, 'ff25')
            iat = target + 6 + struct.unpack_from('<i', game.d, game.off(target + 2))[0]
            symbol = game.iat[iat]
            owner = 'SharedBase.dll!' if slot == 0xa8 else 'Engine.dll!'
            assert symbol.startswith(owner + '?' + method + '@')
            callbacks.append(dict(slot=hex(slot), target=hex(target), imported=symbol))
        classes.append(dict(class_name=cls, vtable=hex(vt),
                            slots={hex(k): hex(v) for k, v in slots.items()}, inherited=callbacks))
    imported(game, 0x78202d, 'ff25', 'Engine.dll!?GetSaveGameRelevance@eCEntityPropertySet@@UEBA?AW4eEPSSaveGameRelevance@1@XZ')
    check(engine, 0x6b03b0, '33c0c3')
    # Door registration only retains the PS pointer (no StateGraph/collider lookup).
    # This does not prove arbitrary changes to an existing physical/nav door safe.
    check(game, 0x8fcba0, '40574883ec208b4160488bfa85c074104c8b4158ffc8')
    check(game, 0x8fcbdd, '48634b10488b5c243048897cc8f8b801000000')
    imported(game, 0x8d0d50, 'ff15', 'Engine.dll!?GetGeometryEntity@eCEntityPropertySet@@QEAAPEAVeCGeometryEntity@@XZ')
    check(game, 0x8d0d56, '4885c0742248391f740d')
    check(game, 0x8d0d78, 'e823be0200')  # event3 -> RegisterDoorPS
    assert not any(p['class_name'] == 'gCDamage_PS' for p in saved['profiles'])
    assert [p for p in saved['profiles'] if p['class_name'] == 'gCDoor_PS'] == [dict(
        type_id=57, class_name='gCDoor_PS', encoding='Object', module='Game.dll',
        vtable_rva=0xf30c00, type_getter_rva=0x8d0de0, relevance_getter_rva=0x8d0cb0)]
    report = dict(module_sha256=hashes, classes=classes, accessors=accessors,
                  registration_offsets={hex(k): hex(v[0]) for k, v in registrations.items()},
                  damage=dict(version=78, type_id=41, relevance=0, legacy='v77: OnRead resets multiplier to 1',
                              hit_bone='runtime accessor only; not registered as a serialized property'),
                  door=dict(version=1, type_id=57, relevance=2, status='SetIsOpen(true) stores 0; false stores 1',
                            registration=dict(register_rva='0x8fcba0', append_rva='0x8fcbe6',
                                              event3_call_rva='0x8d0d78',
                                              contract='geometry/sender checked; registration stores PS pointer only')),
                  summary='Damage v77/78 and Door v1 u16-only wire; 8 accessors/7 registered fields; 26 vtable slots; relevance0/2')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(report['summary'])


if __name__ == '__main__':
    main()
