"""Verify Rev.2045 preferred paths, area links and planner refusals."""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import runpy


HERE = Path(__file__).resolve().parent
CLASS = 'gCPrefPath_PS'
SPANS = {
    'Game.dll': (
        (0x943700, 0x9437a4, '3a3906214eedc847cc6a0784e3f5a2ccee380db55a41a8451c0efd8a15750814'),
        (0x943a30, 0x943a9f, '8079baf570f513eaaadf8bfac80b237be75f42205d4f895d663019bc0e0f4ef4'),
        (0x944ca0, 0x94503c, '31c0618918169b365ecdb13fe459d8d337e1a3e832af80cde66c832d447a63bf'),
        (0x9035a0, 0x9036ec, '50a235f5a5b02e9f3fa35603a73eec2576498065716cb0ab0cda19166cd5eadb'),
        (0x9038c7, 0x9038ef, 'a27555efb3075b4ccb87959cba1a475ffc4d9a1a2cf7fde3142792e273a59128'),
        (0x91d610, 0x91d701, '98657c17beecd2bd35821705d682435480b8ad57540b47675c1af39e89f2f62e'),
        (0x91c780, 0x91c95c, '47b6912ea9bf5ea82eedccad7771e2875e1c97dd570163a6113abc1a8f389164'),
        (0x9150f0, 0x91515c, 'dc2055034b19b5e45c6951c4071748944a7e36c7443ab001938ef0895f3adb13'),
        (0x9340a0, 0x934134, '855489bc3e1fb9e782abd557140aa66adb1eea702766629941e5e5e6fb8091bb'),
        (0x9248a0, 0x924b60, 'f676836cd0c751e9826b4ea77a76934908b3ad1e0c3c2fa8ad76454342230f44'),
        (0x909ea5, 0x909fd2, 'f74e32c8b9161a0bf50287dd0ac5da68a2e309eb8632b5360b9af65342336c7d'),
        (0x90be08, 0x90c23f, '3727f214e90f0a130fed007819539224dd8f4a535ee6b372f72011d537f4a97c'),
        (0x90e0d0, 0x90e0ef, 'd6038f8079f65f77d05fc9232f1097ce1ad1102817eaf7cb02a65ca450497076'),
    ),
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--evidence', type=Path, required=True)
    args = parser.parse_args()
    folder = args.evidence
    raw = (folder / 'owners-1.json').read_bytes()
    assert raw == (folder / 'owners-2.json').read_bytes()
    report = json.loads(raw)
    assert report['files'] == 3092 and report['reference_gaps'] == report['registry_gaps'] == 0
    data = report['preferred_paths']
    kinds = {kind: sum(shapes.values()) for kind, shapes in data['authored_shapes'].items()}
    assert kinds == report['classes'][CLASS]['kinds'] == {'layer': 80, 'template': 1}
    assert data['authored_shapes']['template'] == {'1 points/1 radii': 1}
    expected_refusals = {
        f'{kind}/{change}'
        for kind in kinds
        for change in ('Point', 'PointRadius', 'Radius', 'RadiusOffset', 'ZoneEntityProxy',
                       'NavTestResult', 'paired resize', 'unpaired resize')
    }
    assert set(data['refusals']) == expected_refusals
    assert all(sample.endswith(f'{CLASS}: structural dependency policy not reviewed')
               for sample in data['refusals'].values())

    read_geometry = runpy.run_path(str(HERE / 'check-navigation-geometry.py'))
    read_topology = runpy.run_path(str(HERE / 'check-navigation-zone-topology.py'))
    worlds = {}
    for cache in report['caches']:
        path = cache['path']
        world = path.rsplit('_', 1)[1].removesuffix('.xnav')
        archive = (folder / f'{world}.xnav').read_bytes()
        geometry, ids, _ = read_geometry['scan_geometry'](archive, cache)
        _, links_by_class, _ = read_topology['inspect_archive'](archive, cache, read_geometry)
        stored = data['caches'][path]
        links = links_by_class['preferred_paths']
        assert stored['rows'] == geometry['preferred_paths'] == len(set(ids[CLASS]))
        assert stored['reciprocal_links'] == links['forward'] == links['reverse'] == stored['rows']
        assert not links['forward_only'] and not links['reverse_only']
        assert sum(stored['areas'].values()) == stored['rows']
        shapes = Counter()
        for shape, count in geometry['preferred_shapes'].items():
            points, radii = shape.split('/')
            shapes[f'{points.removeprefix("points")} points/{radii.removeprefix("radii")} radii'] += count
        assert stored['shapes'] == shapes
        results = Counter()
        for transition, count in stored['results'].items():
            results[transition.split(' -> ')[1]] += count
        assert results == geometry['preferred_test_results']
        for name in ('points', 'point_radii', 'center', 'radius'):
            comparison = stored[name]
            assert not comparison['nonfinite']
            assert comparison['scalars'] == sum(comparison[k] for k in (
                'bit_matches', 'differences_up_to_centimeter', 'differences_over_centimeter',
            ))
        worlds[world] = dict(sha256=hashlib.sha256(archive).hexdigest(), **stored)
    assert worlds.keys() == {'Testlevel', 'World'}
    world = worlds['World']
    assert world['rows'] == 80 and worlds['Testlevel']['rows'] == 0
    assert world['shapes'] == data['authored_shapes']['layer'] and not world['shape_differences']
    assert world['areas'] == {'absent authored proxy': 16, 'different GUID': 64}
    assert world['results'] == {'0 -> 0': 80}
    for name, count in (('points', 1092), ('point_radii', 364), ('center', 240), ('radius', 80)):
        assert world[name]['scalars'] == world[name]['bit_matches'] == count

    check_native = runpy.run_path(str(HERE / 'check-navigation-interaction-bindings.py'))['check_native']
    result = dict(native=check_native(args.game, SPANS), archives=worlds,
                  report_sha256=hashlib.sha256(raw).hexdigest(), refusals=data['refusals'])
    (folder / 'verification.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print(f'PrefPath: {len(result["native"])} native spans, '
          f'{worlds["World"]["reciprocal_links"]} reciprocal area links, {len(expected_refusals)} refusals')


if __name__ == '__main__':
    main()
