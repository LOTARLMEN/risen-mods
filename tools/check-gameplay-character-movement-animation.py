"""Read-only Rev.2045 movement/animation arithmetic and mounted motion-name evidence."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct
import subprocess


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--vfs-cli', type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    PE = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    catalog = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    hashes = {'Game.dll': catalog['module_sha256']['Game.dll'],
              'SharedBase.dll': 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'}
    modules = {name: PE(str(args.game / 'bin' / name)) for name in hashes}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[name], name
    game, shared = modules.values()

    def raw(pe, rva, count):
        return pe.d[pe.off(rva):pe.off(rva) + count]

    def check(pe, rva, code):
        expected = bytes.fromhex(code)
        assert raw(pe, rva, len(expected)) == expected, hex(rva)

    # Selected arithmetic, full local guards and argument construction. These are not
    # claims of complete control flow or a safe interval for arbitrary authored values.
    sites = {
        # Animation velocity: exact zero frame times skip the calculation. The smoothing
        # coefficient uses constants, not the obsolete authored AniVelocityInertia.
        0x8ef2c4: '0f57c9410f2ec87a060f84f80100000f2ece7a060f84ed010000',
        0x8ef3ff: 'f3440f5e058c3d6700f30f59d2f30f59c0f30f59c9f30f58d0f30f58d1f30f5e15a03f67000f28f2f30f58d7f30f59358d3e6700f30f58f7f30f5ef2f3410f59f00f28d6',
        # Normalized measured velocity -> directional maximum -> scaled desired vector.
        0x8ef5e4: '488bd0488bcf',
        0x8ef5ef: '0f28d0488d55f7488bcb',
        # StrafeSpeedMax == 0 has its own branch; zero is not universally invalid.
        0x8ef692: '0f2e7f3c0f8a9f0000000f8599000000',
        0x8ef742: '488d8fa003000048894424204c8d4de74c8d45d7',
        # Motion filename -> parsed nominal speed, stored in XMM8.
        0x8d6c6f: '488bd0', 0x8d6c77: '488d8c24e8000000440f28c0',
        # Three selection branches: requested speed / filename speed, not / max field.
        0x8d6e24: 'f3410f5ec04c8939f30f114108f3440f114110',
        0x8d6e39: 'f3410f5ec34c8931f30f114108f3440f115910',
        0x8d6e4e: 'f3410f5ec1488929f30f114108f3440f114910',
        0x8d6f10: 'f30f5efef30f117e08f30f117610',
        0x8d6ff1: 'f30f5efef30f117f08f30f117710',
        # Filename parser finds '%' then three underscores, finally GetFloat(index).
        0x8d7289: '4533c0488bcb488d15269e2700',
        0x8d729c: '3c017558',
        0x8d72a6: 'b225', 0x8d72b4: 'b25f',
        0x8d72c5: 'b25f', 0x8d72d7: 'b25f',
        0x8d72e6: '488bcb8d50014883c4205b',
        0x8d72f8: '0f57c04883c4205bc3',
        # Selected motion weights/duration determine play speed, with zero-vector guard.
        0x8d61ee: '440f2ee0440f28a424a00000007a02740df30f10bc2460010000f30f5ef8',
        0x8d6242: 'f20f5ec6f20f5ad0f30f59d78bd7498bce',
        # Controlled translation accelerates towards directional max; stopping distance
        # divides by -2 * MoveDecceleration. No local zero clamp here.
        0x8ec68e: 'f3440f103d6d6d6700',
        0x8ecdf6: '410f28c9f30f594f4c0f28f0f30f1097d0010000f30f58ca7406f30f5df1eb0bf30f5dc10f28f2f30f5ff0',
        0x8ed764: 'f30f104f50440f28c0f3450f59c0f3410f59cff3440f5ec1',
        # Setter stores raw bits; its property notifications do not clamp the argument.
        0x4ab2e3: '8b03488d1524b1a000894738',
        # Animation root translation uses the retained animation and cached body.
        0x8e9e0d: '488b8ee0010000488d542420488b01ff90e8020000',
        # Animation resource lookup depends on NPC, ScriptRoutine and CombatSystem.
        0x8d7340: 'ba1e000000', 0x8d7352: '4885c00f84ec010000',
        0x8d738d: 'ba24000000', 0x8d739f: '4885c00f849f010000',
        0x8d73ff: 'ba60000000', 0x8d7414: '4885c00f84b9000000',
    }
    for rva, code in sites.items():
        check(game, rva, code)
    for rva in (0xb510bc, 0xb51044):
        assert game.cstr(game.off(rva)) == '%'
    constants = {0xf63194: 0.025, 0xf633c4: 100000.0, 0xf632c0: 4.0,
                 0xf63238: 1.0, 0xf63404: -2.0}
    for rva, expected in constants.items():
        assert raw(game, rva, 4) == struct.pack('<f', expected)

    direct = {
        0x8ed9e2: 0x8e9d60, 0x8ed9f2: 0x8ed930, 0x8ed9f9: 0x8e9e40,
        0x8eda01: 0x8ef4f0, 0x8ef5ea: 0x8f41b0, 0x8ef756: 0x8d7720,
        0x8d7bd4: 0x8d6bc0, 0x8d7c4d: 0x8d68c0, 0x8d7c85: 0x8d63e0,
        0x8d7cba: 0x8d5ca0, 0x8d6c72: 0x8d7280,
        0x8d6cdc: 0x8d7280, 0x8d6d6d: 0x8d7280,
        0x8d6efa: 0x8d7280, 0x8d6fdb: 0x8d7280,
        0x8ecdea: 0x8f41b0, 0x8ed6af: 0x8f41b0,
        0x8d7420: 0x7f8b30,
    }
    for rva, target in direct.items():
        check(game, rva, 'e8')
        assert rva + 5 + struct.unpack('<i', raw(game, rva + 1, 4))[0] == target, hex(rva)
    imports = {
        0x8ef5cd: ('ff15', 'SharedBase.dll!?GetNormalizedSafe@bCVector@@QEBA?AV1@XZ'),
        0x8ef5de: ('ff15', 'SharedBase.dll!?GetNormalizedSafe@bCVector@@QEBA?AV1@XZ'),
        0x8ef5f9: ('ff15', 'SharedBase.dll!?GetScaled@bCVector@@QEBA?AV1@M@Z'),
        0x8d6c69: ('ff15', 'Engine.dll!?GetFileName@eCResource2@@QEBA?AVbCString@@XZ'),
        0x8d72f1: ('48ff25', 'SharedBase.dll!?GetFloat@bCString@@QEBAMH@Z'),
        0x8d6253: ('ff15', 'Engine.dll!?SetPlaySpeed@eCWrapper_emfx3ActorInstance@@QEAAXW4eEMotionType@eAnimShared@@M@Z'),
        0x8e9dc6: ('ff15', 'Engine.dll!?GetRepositioningVector@eCAnimation_PS@@QEBAAEBVbCVector@@XZ'),
        0x8ef2a8: ('ff15', 'Engine.dll!?GetLastFrameTimeInSeconds@eCTimer@@QEBAMXZ'),
    }
    for rva, (opcode, symbol) in imports.items():
        check(game, rva, opcode)
        n = len(bytes.fromhex(opcode))
        iat = rva + n + 4 + struct.unpack('<i', raw(game, rva + n, 4))[0]
        assert game.iat[iat] == symbol, (hex(rva), game.iat[iat])
    # SharedBase's GetFloat bounds check returns zero outside the string and forwards
    # a valid suffix to its conversion thunk; do not invent stricter native parsing.
    check(shared, 0xae330, '4883ec28488b014885c074193b50f87d14')
    check(shared, 0xae341, '4863ca4803c8e85c78fafff20f5ac04883c428c30f57c04883c428c3')

    cli = (args.vfs_cli or root / 'rust/target/release/risen.exe').resolve()
    command = [str(cli), 'vfs', 'data/compiled/animations/', '--game', str(args.game.resolve()), '--json']
    assets = json.loads(subprocess.run(command, capture_output=True, text=True, check=True).stdout)
    motions = [a for a in assets if a['path'].lower().endswith('._xmot')]
    counts, samples, untagged, malformed = Counter(), {}, [], []
    move_zero, nx = [], []
    for asset in motions:
        path = asset['path']
        stem = Path(path).stem
        if '%' not in stem:
            untagged.append(path)
            continue
        # Diagnostic grammar for this corpus only; not an emulation of bCString::GetFloat.
        match = re.fullmatch(r'([^%]+)%_([^_]+)_([^_]+)_([0-9]+)', stem)
        if not match:
            malformed.append(path)
            continue
        nominal = str(int(match[4]))
        counts[nominal] += 1
        samples.setdefault(nominal, path)
        if '_Move_' in stem and nominal == '0':
            move_zero.append(path)
        if match[3] == 'NX':
            nx.append(path)
    # The second mounted listing detects name/source/size changes during this survey;
    # animation payloads, resource selection and runtime resolution remain uninspected.
    again = json.loads(subprocess.run(command, capture_output=True, text=True, check=True).stdout)
    assert assets == again, 'mounted animation listing changed during inspection'
    assert motions, 'no mounted motion resources'
    report = dict(
        module_sha256=hashes,
        arithmetic_sites={hex(k): v for k, v in sites.items()},
        direct_edges={hex(k): hex(v) for k, v in direct.items()},
        imports={hex(k): v[1] for k, v in imports.items()},
        arithmetic_constants={hex(k): v for k, v in constants.items()},
        mounted_motion_names=dict(
            files=len(assets), motions=len(motions), nominal_speed_counts=dict(sorted(counts.items())),
            samples=samples, untagged=untagged, malformed=malformed,
            zero_speed_move_names=move_zero, nx_names=nx,
            listing_sha256=hashlib.sha256(json.dumps(
                [(a['path'], a['size']) for a in assets], separators=(',', ':')).encode()).hexdigest()),
        scope='Selected native numeric/animation paths and mounted names only. Filename numbers are not authored movement edit domains. Zero suffixes do not establish a reachable division by zero. No animation payload decoding, complete motion selection/CFG, donor policy, actor construction, final-save or runtime safety proof. No game APIs invoked.',
        summary=f'{len(sites)} arithmetic/guard sites, {len(direct)} direct edges, {len(imports)} imports; {len(motions)} mounted motion names. Donor policy is checked separately.')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n')
    print(report['summary'])


if __name__ == '__main__':
    main()
