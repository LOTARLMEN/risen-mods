"""Verify the Rev.2045 circle-array notifications and compare authored geometry with XNAV."""

import argparse
import ctypes
import hashlib
import json
import os
from pathlib import Path
import runpy
import struct


HERE = Path(__file__).resolve().parent
SPANS = {
    'Game.dll': (
        (0x4ae860, 0x4ae8a8, '8aabaf9b1d93831e07f9b17723eb3c5d4a6c7c82f90b61b338f3c2c6976669b8',
         'CircleCount setter dispatches notifications around the count write'),
        (0x4ae8b0, 0x4ae8f8, '73cfd6e875e2cc413a2386675cdd110c089a8ccda8336123626af96b4bf8d256',
         'DefaultRadius setter writes the default and dispatches the property notification'),
        (0x4ae900, 0x4ae94f, '70c7a95a802a5d3121d01144b0d2f2d3c68464c5dcd658ee9ab309ab4cdcbec6',
         'Offset setter copies the vector array and dispatches the property notification'),
        (0x4ae950, 0x4aea60, 'de498dddc073d309a7e7649eb0f27684426a7330dde3f4b467cc8a0b76a89d35',
         'Radius setter copies the float array and dispatches the property notification'),
        (0x926150, 0x92616e, '889fed6bf47ecf7bae6f0eb10b47762345d64b6e8c43ae3cabbebb7f62e7621a',
         'Post-read sets CircleCount from Offset length and changes an exact zero default to 200'),
        (0x92679d, 0x926a2b, 'a543230fccbf06c84baae9dbb09bb6ad423d298ccaea3ced74abaede908ffdef',
         'CircleCount notification changes both arrays and Offset resynchronizes the stored count'),
        (0x5499e0, 0x549a26, 'c13a051010dd4761ed0a4a089a79da96532d13f2427a5b5eaa9a75237cca2b1c',
         'Radius removal at index 1 for the two-to-one transition'),
        (0x927871, 0x9279cf, '19ea3b0f6e8718da0760dc2a6e48f4b55456bddd7b38755fc43656b5cd200bc0',
         'Copy the owner world Y separately and transform all local offsets'),
        (0x927a36, 0x927a70, 'ddc882cac55c83f42403a49a516fb09cb58bff6019665eb695e4d6926e75f86a',
         'Pass the authored radii and uniform scale to the native object and copy the type'),
        (0x91ff00, 0x92001a, '76b998c6e379c8291fffe920b5014e13656ef176b2c7883117a923c7c5cda257',
         'Copy each radius and multiply it by the supplied scale'),
    ),
    'Engine.dll': (
        (0x2216f0, 0x221764, '8c9ef2e39a896c70c5fb72de8c986e21f3dd0d795b128c97a796cd90515d1dd8',
         'GetUniformScaling measures the first basis row and snaps values near one'),
        (0x6aaeb0, 0x6aaeb8, '7ecca9a7b5a3038280b5ad7b20ea88c0cf54cabd5bf380c8008e861f1d47449b',
         'World position is the translation row of the owner matrix'),
        (0x6aaff0, 0x6aaff5, '959040ab1e0ed45ec32a88d4aa37edb913802509bd193f2a34a5eabf52aa76dc',
         'Supply the full world matrix to the native transform'),
    ),
    'SharedBase.dll': (
        (0x9ae90, 0x9aead, '26dae4b285dbe085d8dd0cdec90173c9ee544c8276a9a968812388b93930e475',
         'GetTransformed calls SetTransformed with a separate output'),
        (0x9a9fe, 0x9ab09, '1883739752f8627c535be24a6c17a0232e24711b6ec979803a369410738bde34',
         'Affine projection applies single-precision multiplication, addition and translation'),
        (0x9ab09, 0x9ac2f, '9ce88fc149784df64003f6bb0a2e77ef1c2e0352f1802aaffc0471489002818e',
         'Projective branch calculates the fourth coordinate and divides using its reciprocal'),
    ),
}


def check_native(game):
    pe = runpy.run_path(str(HERE / 'pe_disasm.py'))['PE']
    clusters = runpy.run_path(str(HERE / 'check-navigation-circle-clusters.py'))
    catalogue = HERE.parent / 'rust/risen-formats/data/property-set-types-rev2045.json'
    hashes = json.loads(catalogue.read_bytes())['module_sha256']
    hashes['SharedBase.dll'] = 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'
    modules = {name: pe(str(game / 'bin' / name)) for name in SPANS}
    spans = []
    for name, entries in SPANS.items():
        module = modules[name]
        assert hashlib.sha256(module.d).hexdigest() == hashes[name], name
        for start, end, digest, role in entries:
            offset = module.off(start)
            assert offset is not None
            assert hashlib.sha256(module.d[offset:offset + end - start]).hexdigest() == digest
            spans.append(dict(module=name, rva=hex(start), size=end - start, sha256=digest, role=role))
    for name, at, bits in [
        ('Game.dll', 0xf63404, 0xc0000000),             # -2 * the default radius
        ('Game.dll', 0xf63238, 0x3f800000),             # cache reconstruction scale
        ('Engine.dll', 0x9f1698, 0x3f800000),           # snapped uniform scale
        ('SharedBase.dll', 0xcc06c, 0x3727c5ac),        # initial g_fEpsilon
        ('SharedBase.dll', 0xd52f0, 0x3727c5ac),        # near-zero projective denominator
    ]:
        module = modules[name]
        assert struct.unpack_from('<I', module.d, module.off(at))[0] == bits, name
    return dict(spans=spans, cluster_dependency=clusters['check_native'](game, hashes))


def check_native_projection(game):
    ctypes.WinDLL(str(Path(os.environ['WINDIR']) / 'System32/version.dll'))
    shared = ctypes.WinDLL(str(game.resolve() / 'bin/SharedBase.dll'), winmode=0x1100)
    transform = getattr(shared, '?SetTransformed@bCVector@@QEAAXAEBV1@AEBVbCMatrix@@@Z')
    vector = ctypes.c_float * 3
    matrix = ctypes.c_float * 16
    transform.argtypes = (ctypes.POINTER(vector), ctypes.POINTER(vector), ctypes.POINTER(matrix))
    transform.restype = None
    point = vector(2, 0, -2)
    cases = {}
    for label, m3, m15, expected in [
        ('affine', 0, 1, 8.0),
        ('projective', 0.5, 1, 4.0),
        ('negative denominator', 0, -2, -4.0),
        ('zero denominator', 0.5, -1, 0.0),
        ('near-zero denominator', 0, 1e-6, 0.0),
    ]:
        world = matrix(2, 0, 0, m3, 0, 3, 0, 0, 0, 0, 4, 0, 4, 8, 16, m15)
        out = vector()
        transform(ctypes.byref(out), ctypes.byref(point), ctypes.byref(world))
        assert tuple(out) == (expected,) * 3, label
        cases[label] = list(out)
    return cases


def check_report(report):
    flags = runpy.run_path(str(HERE / 'check-navigation-circle-obstacles.py'))
    data = flags['check_report'](report)
    shapes = data['shapes']
    assert not shapes['invalid_geometry'], shapes['invalid_geometry']
    assert shapes['projective_owner_matrices'] == 1319
    assert {kind: sum(counts.values()) for kind, counts in shapes['counts'].items()} == {
        'layer': 15096, 'template': 241,
    }
    counts = {'count 1/offsets 1/radii 1': 8382, 'count 2/offsets 2/radii 2': 6955}
    for kind, rows in shapes['counts'].items():
        assert set(rows) == set(counts), kind
        assert sum(rows.values()) == sum(shapes['default_radius'][kind].values())
        for name, count in rows.items():
            counts[name] -= count
    assert not any(counts.values())
    assert set(shapes['refusals']) == {
        f'{kind}/count {count}/{label}'
        for kind in ('layer', 'template') for count in (1, 2)
        for label in ('count only', 'offset count only', 'radius count only', 'paired resize',
                      'default radius only', 'move offset', 'change radius')
    }
    assert all(reason.endswith('gCCollisionCircle_PS: structural dependency policy not reviewed')
               for reason in shapes['refusals'].values())

    geometry = {}
    for path, cache in data['caches'].items():
        row = cache['shapes']
        geometry[Path(path).stem.lower().removeprefix('compiled_navigation_')] = row
        assert row['matched_owners'] == cache['rows_by_owner']['enabled']
        assert row['unsupported_projections'] == 0
        assert row['owner_y']['scalars'] == row['matched_owners']
        assert row['projected_offsets']['scalars'] == 3 * row['scaled_radii']['scalars']
        for name in ('projected_offsets', 'scaled_radii', 'owner_y'):
            stats = row[name]
            assert stats['nonfinite'] == 0
            assert stats['scalars'] == sum(stats[k] for k in (
                'bit_matches', 'differences_up_to_centimeter', 'differences_over_centimeter', 'nonfinite'))
    assert geometry.keys() == {'testlevel', 'world'}
    testlevel, world = (geometry[name] for name in ('testlevel', 'world'))
    assert testlevel['different_array_counts'] == {
        '{836204AC-DE74-4C31-A59F-81123F65524F} / 0': 'authored 1/1 cached 2/2',
        '{F6794CBB-ACE9-47B6-B848-FB3AA7A6DDC2} / 0': 'authored 1/1 cached 2/2',
    }
    assert not world['different_array_counts']
    assert testlevel['different_types'] == world['different_types'] == 0
    for row, counts in [(testlevel, (384, 128, 76)), (world, (34815, 11605, 7888))]:
        assert tuple(row[key]['scalars'] for key in ('projected_offsets', 'scaled_radii', 'owner_y')) == counts
        assert row['scaled_radii']['bit_matches'] == counts[1]
    assert testlevel['projected_offsets']['bit_matches'] == 384
    assert testlevel['owner_y']['bit_matches'] == 76
    assert world['projected_offsets']['bit_matches'] == 34804
    assert world['projected_offsets']['max_delta_cm'] == 0.00390625
    assert world['owner_y']['bit_matches'] == 7887
    assert world['owner_y']['max_delta_cm'] == 0.00048828125
    return dict(authored=shapes, compared=geometry)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', required=True, type=Path)
    parser.add_argument('--evidence', required=True, type=Path)
    args = parser.parse_args()
    raw = (args.evidence / 'owners-1.json').read_bytes()
    assert raw == (args.evidence / 'owners-2.json').read_bytes()
    mounted = check_report(json.loads(raw))
    native = check_native(args.game)
    native['isolated_projection_cases'] = check_native_projection(args.game)
    report = dict(native=native, report_sha256=hashlib.sha256(raw).hexdigest(), mounted=mounted)
    (args.evidence / 'verification.json').write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(f'Circle geometry: {len(native["spans"])} focused native spans, '
          f'{len(mounted["authored"]["refusals"])} planner refusals')


if __name__ == '__main__':
    main()
