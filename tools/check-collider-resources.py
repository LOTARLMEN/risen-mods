"""Pin collision resource loading, indexed-header boundaries and bounded cooking fallback."""
import argparse
import hashlib
import json
from pathlib import Path
import runpy
import struct


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--game', type=Path, required=True)
    p.add_argument('--out', type=Path, required=True)
    args = p.parse_args()
    root = Path(__file__).resolve().parents[1]
    PE = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    pe = PE(str(args.game / 'bin/Engine.dll'))
    digest = '89ff6dcc07053e876948b02faa3a098fc66b9443d7e0c7e5525ecaa7a7b07c76'
    assert hashlib.sha256(pe.d).hexdigest() == digest
    sites, footprints = [], []

    def check(at, code, meaning):
        expected = bytes.fromhex(code)
        actual = pe.d[pe.off(at):pe.off(at) + len(expected)]
        assert actual == expected, (hex(at), meaning, actual.hex())
        sites.append(dict(rva=hex(at), bytes=code, meaning=meaning))

    def direct(at, target, meaning):
        check(at, 'e8', meaning)
        assert at + 5 + struct.unpack_from('<i', pe.d, pe.off(at + 1))[0] == target
        sites[-1]['target'] = hex(target)

    def imported(at, name, meaning, jump=False):
        size = 7 if jump else 6
        check(at, '48ff25' if jump else 'ff15', meaning)
        target = at + size + struct.unpack_from('<i', pe.d, pe.off(at + size - 4))[0]
        assert name in pe.iat[target], (hex(at), pe.iat[target])
        sites[-1]['import'] = pe.iat[target]

    for at, size, sha in [
        (0x652a00, 240, '5b2a800fe843969bc5ebf7abff37bee785b4d877d3dc4414964a45f2f7605f33'),
        (0x5eb820, 603, '70c492b948c016355e0f19fa51228bea34da2749a94c968ce13faebe6f7516b6'),
        (0x68a0d0, 955, '7e4146fc57946a0dd274814aed0616444e2ca4ba97814322da932cc7f564d77f'),
        (0x68ada0, 42, 'b4e494f240fdf698419d7afea5a33cb2f6e333d3d55d72e094649a9b8180a2f3'),
        (0x6898b0, 199, '37ddbbb7793f9d2fd37b06ea39eef09ad68e96298965495bbaea96aead0aa3c4'),
    ]:
        assert hashlib.sha256(pe.d[pe.off(at):pe.off(at) + size]).hexdigest() == sha
        footprints.append(dict(rva=hex(at), size=size, sha256=sha))
    for at, name in [(0x91c5c8, 'IsConvex'), (0x91c5d8, 'Boundary'), (0x91c4c8, 'SubBoundaries')]:
        assert pe.cstr(pe.off(at)) == name
        check(at, (name.encode() + b'\0').hex(), 'Native registered collision resource field')
    for at, code, meaning in [
        (0x68a75e, 'c705c0f45f0058000000', 'IsConvex registration binds native offset+0x58'),
        (0x68a89a, 'c705c4f35f005c000000', 'Aggregate Boundary registration binds+0x5c'),
        (0x68a9db, 'c705c3f25f0078000000', 'SubBoundaries registration binds array+0x78'),
        (0x68ada7, '3b8180000000', 'IndexedBoundary checks native array count at+0x80'),
        (0x68adad, '731a', 'Absent indexed header leaves output unchanged'),
        (0x68adb3, '4c8d0440', 'IndexedBoundary multiplies index by3'),
        (0x68adb7, '488b4178', 'IndexedBoundary uses serialized SubBoundaries array'),
        (0x68adbe, '4a8d14c0', 'IndexedBoundary uses stride24, without cooked-kind offset'),
        (0x68adc9, 'c3', 'Missing index returns without fallback'),
        (0x652a3f, '488b4348488b10', 'Collider prefetch examines first primary shape'),
        (0x652a49, '83f801', 'First-shape triangle type test'),
        (0x652a4e, '83f806', 'First-shape convex type test'),
        (0x652a6a, 'b907000000', 'Prefetch collision resource type7'),
        (0x652a8d, '397038', 'Prefetch checks resource state before RequestData'),
        (0x652a9f, 'ff4724', 'Prefetch retains resource usage count'),
        (0x652aad, '837b3802', 'Visibility-range collider may create native physics object'),
        (0x68a0ea, '80781800', 'Resource loader requires native physics readiness'),
        (0x68a1da, 'ff5040', 'Triangle cooked stream delegates to SDK factory'),
        (0x68a1dd, '4885c0', 'Null triangle factory result stops creation loop'),
        (0x68a2ba, 'ff9090000000', 'Convex cooked stream uses separate SDK factory'),
        (0x68a2c0, '4885c0', 'Null convex factory result stops creation loop'),
        (0x68a386, '80e11f', 'Native material surface uses low five bits'),
        (0x68a47d, 'b001', 'Loader final true does not prove each SDK factory succeeded'),
        (0x5eb83c, '83f801', 'Mesh-name setter distinguishes triangle source'),
        (0x5eb89c, '83f806', 'Convex setter has separate generation fallback'),
        (0x5eb919, '41b001', 'Generation fallback passes explicit mode to CreateFromMesh'),
        (0x5eb925, 'e816f50900', 'CreateFromMesh result is not tested before filename handling'),
        (0x6898b4, '837a1000', 'Reviewed ComputeNovodexMesh tests nonempty source vertices'),
        (0x6898be, '4584c9', 'Reviewed ComputeNovodexMesh has mode-dependent early exit'),
        (0x68995f, '32c0', 'Reviewed export ends false after cleanup'),
        (0x689970, '32c0', 'Reviewed early exit also returns false'),
    ]:
        check(at, code, meaning)
    for at, target, meaning in [
        (0x652a6f, 0x684050, 'Prefetch resolves collision resource'),
        (0x652a9a, 0x684100, 'Prefetch RequestData mode1'),
        (0x652ac0, 0x6aadb0, 'Visibility-range path creates physics object'),
        (0x5eb831, 0x684160, 'SetMeshResourceName enters general resource lookup'),
        (0x5eb925, 0x68ae40, 'Convex-name fallback calls CreateFromMesh'),
        (0x5eba0a, 0x682f80, 'Generation fallback may write a resource through SaveAs'),
    ]:
        direct(at, target, meaning)
    for at, name, meaning, jump in [
        (0x68adc2, 'SetBox@bCBox', 'IndexedBoundary copies raw stored box without IsValid', True),
        (0x68a136, 'bCIStream', 'Triangle array count read', False),
        (0x68a213, 'bCIStream', 'Convex array count read', False),
        (0x68a2e5, 'bCIStream', 'Material count read after both cooked arrays', False),
    ]:
        imported(at, name, meaning, jump)
    result = dict(module_sha256={'Engine.dll': digest}, sites=sites, footprints=footprints,
                  scope='Bounded static prefetch, cooked resource loading, raw indexed header dispatch '
                  'and generation fallback review. Factory/loading/CacheIn/native shape/cooking are '
                  'not executed. The reviewed ComputeNovodexMesh export returns false; this is not '
                  'a proof about every indirect cooking path or external SDK. Name setter fallback '
                  'can SaveAs and is not used as a read-only probe. No structural authorization.')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print('Collider resources:', len(sites), 'native sites;', len(footprints), 'reviewed spans')


if __name__ == '__main__':
    main()
