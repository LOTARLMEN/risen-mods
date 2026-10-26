"""Read-only Rev.2045 gCNPC_PS wire/version/accessor proof (not an edit authorization)."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct


OFFSETS = {
    'Voice': 0x20, 'RoleDescription': 0x28, 'Gender': 0x30, 'BraveryOverride': 0x40,
    'Species': 0x50, 'AttitudeLock': 0x60, 'LastPlayerCrime': 0x70,
    'LastPlayerComment': 0x80, 'LastCommentTimestamp': 0x90, 'Reason': 0x98,
    'LastReason': 0xa8, 'LastPlayerAR': 0xb8, 'LastFightAgainstPlayer': 0xc8,
    'LastFightTimestamp': 0xd8, 'PlayerWeaponTimestamp': 0xdc, 'LastDistToTarget': 0xe0,
    'DefeatedByPlayer': 0xe4, 'Ransacked': 0xe5, 'Discovered': 0xe6,
    'CurrentTargetEntity': 0xe8, 'CurrentAttackerEntity': 0xf8, 'LastAttackerEntity': 0x108,
    'GuardPoint': 0x118, 'GuardStatus': 0x128, 'LastDistToGuardPoint': 0x138,
    'AnimationBearing': 0x140, 'SpellTarget': 0x148, 'DamageCalculationType': 0x158,
    'Guild': 0x168, 'Group': 0x178, 'EffectSpecies': 0x180, 'EffectMaterial': 0x188,
}
LEGACY_ENUMS = ('gEPoliticalAlignment', 'gEClass', 'gEPlayerCrime', 'gEAttackReason',
                'gELastFightAgainstPlayer', 'gEBearing')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    pe_type = runpy.run_path(str(Path(__file__).with_name('pe_disasm.py')))['PE']
    catalogue = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    expected = {k: v for k, v in catalogue['module_sha256'].items() if k == 'Game.dll'}
    expected['SharedBase.dll'] = 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'
    modules = {name: pe_type(str(args.game / 'bin' / name)) for name in expected}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == expected[name], name
    pe = modules['Game.dll']

    def check(rva, code):
        raw = bytes.fromhex(code)
        assert pe.d[pe.off(rva):pe.off(rva) + len(raw)] == raw, hex(rva)

    # Complete OnRead/OnWrite except the separately resolved six-byte stream call.
    for rva, prefix, call, imported in [
        (0x94a5a0, '4883ec28488bca488d542440', 12, 'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEAG@Z'),
        (0x94a580, '4883ec28488bcaba50000000', 12, 'SharedBase.dll!??6bCOStream@@QEAAAEAV0@G@Z'),
    ]:
        check(rva, prefix)
        check(rva + call, 'ff15')
        iat = rva + call + 6 + struct.unpack_from('<i', pe.d, pe.off(rva + call + 2))[0]
        assert pe.iat[iat] == imported, pe.iat[iat]
        check(rva + call + 6, 'b0014883c428c3')
    sites = {0x94adc0: 'b850000000c3', 0x94adb0: 'b81e000000c3', 0x949da0: 'b801000000c3',
             0x949d79: 'e8a2100000'}  # OnPostRead -> GameReset (runtime status effects)
    for rva, code in sites.items():
        check(rva, code)
    assert pe.exports[0xf453d0] == '??_7gCNPC_PS@@6B@'
    slots = {0x08: 0x94adc0, 0x48: 0x94a5a0, 0x50: 0x94a580,
             0x160: 0x94a010, 0x168: 0x949db0, 0x170: 0x949da0, 0x180: 0x94a440}
    for slot, target in slots.items():
        assert struct.unpack_from('<Q', pe.d, pe.off(0xf453d0 + slot))[0] == pe.base + target
    # Historical enum types are absent, not aliases of current field types. Keep their numbers
    # and exact wire types; the reviewed SharedBase mismatching-type skip path still applies.
    for name in LEGACY_ENUMS:
        pattern = rb'(?<![A-Za-z0-9_])' + name.encode() + rb'(?![A-Za-z0-9_])'
        assert not any(re.search(pattern, p.d) for p in modules.values()), name
    target = struct.unpack_from('<Q', pe.d, pe.off(0xf453d0 + 0xa8))[0] - pe.base
    check(target, 'ff25')
    iat = target + 6 + struct.unpack_from('<i', pe.d, pe.off(target + 2))[0]
    assert pe.iat[iat] == 'SharedBase.dll!?HandleDeprecatedProperty@bCObjectBase@@UEAA_NAEBVbCString@@0AEAVbCIStream@@@Z'
    shared = modules['SharedBase.dll']
    assert shared.d[shared.off(0x7d290):shared.off(0x7d290) + 3] == bytes.fromhex('32c0c3')
    # Every exported NPC property accessor is a checked LEA of the reviewed native field.
    exports = (root / 'notes/exports/Game.txt').read_text(encoding='utf-8-sig')
    accessors = []
    rows = re.findall(r'^([0-9a-f]+)\t(\?Access([^@]+)@gCNPC_PS@@[^\t]+)\t', exports, re.M)
    assert {name for _, _, name in rows} == set(OFFSETS)
    for rva_text, symbol, name in rows:
        rva = int(rva_text, 16)
        assert symbol.encode() + b'\0' in pe.d, symbol
        offset = OFFSETS[name]
        code = b'\x48\x8d\x41' + bytes([offset]) if offset < 128 else b'\x48\x8d\x81' + struct.pack('<I', offset)
        check(rva, (code + b'\xc3').hex())
        accessors.append(dict(field=name, rva=hex(rva), offset=hex(offset), symbol=symbol))
    report = dict(module_sha256=expected, on_read='0x94a5a0', on_write='0x94a580',
                  version=80, type_id=30, save_relevance=1,
                  slots={hex(k): hex(v) for k, v in slots.items()},
                  accessors=accessors, absent_legacy_enum_types=LEGACY_ENUMS,
                  checked_sites={hex(k): v for k, v in sites.items()},
                  summary='u16-only NPC class payload, current v80/type30/save relevance1; 7 vtable slots, 32 field accessors, base deprecated handler checked')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(report['summary'])


if __name__ == '__main__':
    main()
