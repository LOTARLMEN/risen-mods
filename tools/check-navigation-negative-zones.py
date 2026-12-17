"""Verify NegZone geometry and area links from the Rev.2045 archive and native code."""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import runpy


HERE = Path(__file__).resolve().parent
CLASS = 'gCNegZone_PS'
SPANS = {
    'Game.dll': (
        (0x941390, 0x941432, '7dac607225c416b6c8526f8620b94a88f9a2a45e38b3f431e2845f5e5cb2d492'),
        (0x941af0, 0x941b5c, '94e19a046fbfc3253501691ed29c4df2a52472be054363767616ba3c97cc7658'),
        (0x9430a0, 0x943389, '0578660bb156afe2735ef1c247893420a6580575497e87f75e6897e098ef3130'),
        (0x9435d0, 0x9436fa, 'c1f1ff7663a389f6b030bc50a3f741cd58c6153050c36ccb3776b37e6e82f2cc'),
        (0x904120, 0x90420b, '63b9daa26c80b84fa13f30a06c03a646283dfc272e88c30670676aeab67650ce'),
        (0x9043e9, 0x90440e, 'f4649f74584d4adc8e847dc5e1c97894f7a411e4f22e2fe0ba1f8883819ec3e1'),
        (0x91acc0, 0x91ae46, 'c7d5493e9ef4bc75e67bb53ec3d6e480bbb045403a81d751deb653e27a70e98e'),
        (0x91d710, 0x91d7a7, '40003b7eb686478f548c41b948a7e5f2de6f255e8e2fb10eaf4e7b74ae35c262'),
        (0x940d40, 0x940dd0, '1ccd4b42725d032d5cb031190e9f7e1a7dc8970481147af7a3eaad804a46d134'),
        (0x90929a, 0x9092c0, '698b6dbc38c7383d09901cca6639d3cc4eb2337ae5a4da7d3c22b6fc8b67997d'),
    ),
    'SharedBase.dll': (
        (0x24c50, 0x24c82, 'd251a64c6192c718fd7c4aea417b5eb6fcc170f244a50cde6bcf7ed24cca4b74'),
        (0x23a40, 0x23a67, '3b3ee02c07af74331d1cbb62dae8495a53a1a93f02f0f2133d814e96082e0406'),
        (0x9a9fe, 0x9ac28, '221641da1c94c7fa19595e11c37fc2391a841cbfe6a3d19b0e9f85d3972b6af9'),
    ),
}


def check_native(game):
    pe = runpy.run_path(str(HERE / 'pe_disasm.py'))['PE']
    catalogue = HERE.parent / 'rust/risen-formats/data/property-set-types-rev2045.json'
    hashes = json.loads(catalogue.read_bytes())['module_sha256']
    hashes['SharedBase.dll'] = 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'
    checked = []
    for name, spans in SPANS.items():
        module = pe(game / 'bin' / name)
        assert hashlib.sha256(module.d).hexdigest() == hashes[name]
        for start, end, digest in spans:
            offset = module.off(start)
            assert hashlib.sha256(module.d[offset:offset + end - start]).hexdigest() == digest
            checked.append(dict(module=name, rva=hex(start), size=end - start, sha256=digest))
    return checked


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
    data = report['negative_zones']
    kinds = {kind: sum(item['point_counts'].values()) for kind, item in data['authored'].items()}
    assert kinds == report['classes'][CLASS]['kinds'] == {'layer': 115, 'template': 1}
    expected_refusals = {
        f'{kind}/{field}'
        for kind in kinds
        for field in ('Point', 'Radius', 'RadiusOffset', 'ZoneIsCCW', 'ZoneEntityProxy', 'NavTestResult')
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
        _, links, _ = read_topology['inspect_archive'](archive, cache, read_geometry)
        stored = data['caches'][path]
        assert stored['rows'] == geometry['negative_zones'] == len(set(ids[CLASS]))
        assert stored['zone_links'] == links['negative_zones']['forward'] == stored['rows']
        assert links['negative_zones']['forward_only'] == links['negative_zones']['reverse_only'] == 0
        assert sum(stored['area_changes'].values()) == stored['rows']
        points = Counter()
        for shape, count in geometry['negative_shapes'].items():
            points[shape.split('/')[0].removeprefix('points')] += count
        assert stored['point_counts'] == points
        results = Counter()
        for transition, count in stored['result_changes'].items():
            results[transition.split(' -> ')[1]] += count
        assert results == geometry['negative_test_results']
        for name in ('world_points', 'world_center', 'radius'):
            comparison = stored[name]
            assert not comparison['nonfinite']
            assert comparison['scalars'] == sum(comparison[k] for k in (
                'bit_matches', 'differences_up_to_centimeter', 'differences_over_centimeter',
            ))
        worlds[world] = dict(sha256=hashlib.sha256(archive).hexdigest(), **stored)
    assert worlds.keys() == {'Testlevel', 'World'}
    assert worlds['World']['rows'] == 115 and worlds['Testlevel']['rows'] == 0

    result = dict(native=check_native(args.game), archives=worlds, authored=data['authored'],
                  report_sha256=hashlib.sha256(raw).hexdigest(), refusals=data['refusals'])
    (folder / 'verification.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print(f'NegZone: {len(result["native"])} native spans, '
          f'{worlds["World"]["zone_links"]} reciprocal area links, {len(expected_refusals)} refusals')


if __name__ == '__main__':
    main()
