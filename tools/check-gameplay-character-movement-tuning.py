"""Read-only Rev.2045 movement-mode modifiers and directional speed evidence."""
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
    catalog = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    game = PE(str(args.game / 'bin/Game.dll'))
    digest = hashlib.sha256(game.d).hexdigest()
    assert digest == catalog['module_sha256']['Game.dll']

    def raw(rva, n):
        return game.d[game.off(rva):game.off(rva) + n]

    def check(rva, code):
        expected = bytes.fromhex(code)
        assert raw(rva, len(expected)) == expected, hex(rva)

    # Check the complete dispatch to the 16-entry tables (argument is mode - 1).
    check(0x8e1a70, 'ffca83fa0f77334863c24c8d057fe571ff')
    check(0x8e1a81, '418b9480b41a8e004903d0ffe2')
    check(0x8e1b00, 'ffca83fa0f0f878b0000004863c24c8d05ebe471ff')
    check(0x8e1b15, '418b9480ac1b8e004903d0ffe2')
    check(0x8e1aaa, 'f30f100586176800c3')
    check(0x8e1b96, 'f30f10059a166800b001f30f1181d8010000c3')
    assert struct.unpack('<f', raw(0xf63238, 4))[0] == 1.0
    getter = {0x8e1a8e: 'SlowModifier', 0x8e1a94: 'LevitationModifier',
              0x8e1a9a: 'SneakModifier', 0x8e1aa0: 'FastModifier',
              0x8e1aa6: 'zero', 0x8e1aaa: 'one'}
    setter = {0x8e1b22: 'SlowModifier', 0x8e1b32: 'LevitationModifier',
              0x8e1b42: 'SneakModifier', 0x8e1b52: 'FastModifier',
              0x8e1b62: 'zero', 0x8e1b70: 'JumpFrontSpeedFactor',
              0x8e1b83: 'FallSteerScaleFactor', 0x8e1b96: 'one'}
    for rva, offset in [(0x8e1a8e, 0x5c), (0x8e1a94, 0x68),
                        (0x8e1a9a, 0x64), (0x8e1aa0, 0x60)]:
        assert raw(rva, 6) == bytes.fromhex('f30f1041') + bytes([offset, 0xc3])
    check(0x8e1aa6, '0f57c0c3')
    for rva, offset in [(0x8e1b22, 0x5c), (0x8e1b32, 0x68),
                        (0x8e1b42, 0x64), (0x8e1b52, 0x60)]:
        assert raw(rva, 16) == (bytes.fromhex('f30f1041') + bytes([offset])
                                + bytes.fromhex('b001f30f1181d8010000c3'))
    check(0x8e1b62, '0f57c0b001f30f1181d8010000c3')
    check(0x8e1b70, 'f30f1081e0000000b001f30f1181d8010000c3')
    check(0x8e1b83, 'f30f108190000000b001f30f1181d8010000c3')
    get_table = struct.unpack('<16I', raw(0x8e1ab4, 64))
    set_table = struct.unpack('<16I', raw(0x8e1bac, 64))
    get_modes = {str(i + 1): getter[target] for i, target in enumerate(get_table)}
    set_modes = {str(i + 1): setter[target] for i, target in enumerate(set_table)}
    differences = {mode: dict(get=get_modes[mode], set=set_modes[mode])
                   for mode in get_modes if get_modes[mode] != set_modes[mode]}
    assert differences == {'6': dict(get='one', set='JumpFrontSpeedFactor'),
                           '15': dict(get='one', set='FallSteerScaleFactor')}
    # Directional calculation uses geometry and weighted speed fields; not a raw field getter.
    sites = {0x8f41fa: 'f30f104138',
             0x8f44b4: 'f30f597340f30f594338',
             0x8f44cc: 'f30f594b3cf30f595b3c',
             0x8f44e0: 'f30f104b3c410f28f4f30f597360',
             0x8f44f1: 'f3440f595b40f30f597338',
             0x8f4594: 'f30f59b3e0000000',
             0x8f45ab: 'f30f10bbf8040000',
             0x8f45b3: 'f30f59fe'}
    for rva, code in sites.items():
        check(rva, code)
    imports = {}
    for rva, symbol in {
        0x8f428a: 'Engine.dll!?GetGeometryEntity@eCEntityPropertySet@@QEBAPEBVeCGeometryEntity@@XZ',
        0x8f4293: 'Engine.dll!?GetWorldMatrix@eCGeometryEntity@@QEBAAEBVbCMatrix@@XZ',
    }.items():
        check(rva, 'ff15')
        target = rva + 6 + struct.unpack('<i', raw(rva + 2, 4))[0]
        assert game.iat[target] == symbol, game.iat[target]
        imports[hex(rva)] = symbol
    for rva, name in [(0x8e1a70, '?GetSpeedByMode@'), (0x8e1b00, '?SetSpeedByMode@'),
                       (0x8f41b0, '?GetCurrentMaxSpeedOfDir@')]:
        assert game.exports[rva].startswith(name)
    report = dict(module_sha256={'Game.dll': digest},
                  get_mode_modifiers=get_modes, set_mode_modifiers=set_modes,
                  differences=differences, out_of_range_modifier=1.0,
                  runtime_modifier_offset='0x1d8', geometry_imports=imports,
                  directional_arithmetic={hex(k): v for k, v in sites.items()},
                  scope='Pinned dispatch/branches and selected directional arithmetic; no full numeric, animation, physics, owner or savegame safety proof. Mode numbers are not given unverified enum aliases. No game APIs invoked.',
                  summary='Both 16-mode tables checked; modes6/15 differ, direction blends three speed maxima and modifiers. Donor policy is checked separately.')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n')
    print(report['summary'])


if __name__ == '__main__':
    main()
