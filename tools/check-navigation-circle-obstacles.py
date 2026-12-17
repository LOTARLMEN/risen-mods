"""Verify CollisionCircle registration and the separation between mounted and cached data."""

import argparse
import hashlib
import json
from pathlib import Path
import runpy


HERE = Path(__file__).resolve().parent
CLASS = 'gCCollisionCircle_PS'
SPANS = (
    (0x4ae810, 0x4ae859, 'fa29f13ef7098f006fd3acd97d3f5dbab2331c3079afbec2cb0ef08d3981885f',
     'Setter notifies before and after the bool write at +0x20'),
    (0x926150, 0x92616e, '889fed6bf47ecf7bae6f0eb10b47762345d64b6e8c43ae3cabbebb7f62e7621a',
     'Post-read fixes CircleCount and zero DefaultRadius'),
    (0x926180, 0x92622e, 'b761bb4041fa98c08df6241e39f38aba3297e986f2c0bc0bf8f0101c852c382f',
     'Event 3 registers an attached enabled set and event 4 deregisters it and clears its object'),
    (0x6baa80, 0x6baac7, '90302e0373c90ece90c14af0c6e25b13c91b61c9aa62325b20cde46f2d704d68',
     'Destroy the circle object and clear the property-set pointer'),
    (0x926250, 0x926318, '9765a2275861a0f228b1356bd2f0f1c249ebb6719843ffa34539928760a82964',
     'Bounds use HasVisual and the circle arrays'),
    (0x9266d0, 0x92679d, '3d0fc60869b1c2c572dd5770060d0914e83c36fcd1f653a4e0b39fdca1662f04',
     'Exit updates the date, registers or deregisters, and removes the owner from the dummy collector'),
    (0x80a750, 0x80a810, '8fc98561737e97dd4517f697019bc71736cac00c0c49cde61fe95d68c45a3931',
     'Dummy collector dispatches removal and drops the owner pointer from its list'),
    (0x900280, 0x9002f2, '294e251276e13cebf6bd372bf9195d591cd7f520c159618331b4fe5f76ffae36',
     'Map appends a property-set pointer if that pointer is absent'),
    (0x900300, 0x90037d, '62bbd19f6799f5d1422a3880afadc0f378de58a5ddb4140f1cf2f6a0a69beae6',
     'Map removes a registered pointer and shifts subsequent entries'),
    (0x90e077, 0x90e0b7, '8be7c2e972947d0e92dc182000ec968c71b226acdf910247d46714e81b9922f3',
     'Compiler creates circle objects from the registered set list'),
    (0x90bab5, 0x90be08, '8b29d334aef9975bc408f4836276e7f48edb5fa37d590e0f9e912f7c62de5e60',
     'ReadLists reconstructs the runtime circle list from cached geometry and owner IDs'),
    (0x90c7bb, 0x90caa3, 'e3774278253b2a5141c5a6b500862069f0aaefeea0899144cfd2b13ff0d9c555',
     'ReadLists restores circle cluster indices against the cached object array'),
    (0x908ced, 0x908cf9, '185abe741017bbca9b2c6aa59c4418e06f6037dd54381c0d1956e483638076df',
     'WriteLists stores the circle registration count in the header'),
)


def check_native(game):
    freshness = runpy.run_path(str(HERE / 'check-navigation-cache-freshness.py'))
    cache_selection = freshness['check_code'](game)
    pe = runpy.run_path(str(HERE / 'pe_disasm.py'))['PE'](str(game / 'bin/Game.dll'))
    spans = []
    for start, end, expected, role in SPANS:
        off = pe.off(start)
        assert off is not None
        assert hashlib.sha256(pe.d[off:off + end - start]).hexdigest() == expected, hex(start)
        spans.append(dict(rva=hex(start), size=end - start, sha256=expected, role=role))
    return dict(spans=spans, cache_selection=cache_selection)


def check_report(report):
    assert report['files'] == 3092 and report['reference_gaps'] == report['registry_gaps'] == 0
    data = report['circle_obstacles']
    owners = report['classes'][CLASS]
    assert {kind: sum(flags.values()) for kind, flags in data['authored'].items()} == owners['kinds']
    assert data['authored'] == {'layer': {'disabled': 7028, 'enabled': 8068},
                                'template': {'enabled': 241}}
    assert {world: sum(flags.values()) for world, flags in data['selected'].items()} == owners['worlds']
    for world, flags in data['selected'].items():
        assert flags.get('enabled', 0) == report['world_set_counts'][world].get(CLASS + '/EnabledAsObstacle', 0)
    assert set(data['refusals']) == {f'{kind}/{flag}' for kind, flags in data['authored'].items() for flag in flags}
    assert all(reason.endswith(f'{CLASS}: structural dependency policy not reviewed')
               for reason in data['refusals'].values())

    assert set(data['caches']) == {cache['path'] for cache in report['caches']}
    worlds = {}
    for cache in report['caches']:
        path = cache['path']
        world = Path(path).stem.lower().removeprefix('compiled_navigation_')
        selected = data['selected'][f'data/common/projects/{world}/{world}.wrl/selectedtrue']
        rows = data['caches'][path]
        worlds[world] = rows
        assert sum(rows['rows_by_owner'].values()) == cache['list_counts'][CLASS]
        assert rows['cluster_rows_by_owner'] == rows['rows_by_owner']
        assert sum(rows['rows_by_owner'].values()) - len(rows['unmatched_rows']) == sum(
            rows['rows_by_owner'].get(flag, 0) for flag in selected)
        for flag, count in selected.items():
            assert count == rows['rows_by_owner'].get(flag, 0) + rows['selected_owners_outside_cache'].get(flag, 0)
        for use in ('area_ids_by_owner', 'zone_links_by_owner', 'cluster_groups_by_owner',
                    'cluster_neighbor_links_by_owner'):
            assert rows[use].keys() <= rows['rows_by_owner'].keys()
    assert worlds.keys() == {'testlevel', 'world'}
    testlevel = worlds['testlevel']
    assert testlevel['rows_by_owner'] == {'enabled': 76}
    assert not testlevel['selected_owners_outside_cache'] and not testlevel['unmatched_rows']
    world = worlds['world']
    assert world['rows_by_owner'] == {'enabled': 7888, 'missing mounted circle': 1}
    assert world['selected_owners_outside_cache'] == {'disabled': 7028, 'enabled': 46}
    assert world['unmatched_rows'] == {'3243': '{1691C51D-DB42-4716-9FF7-8195132E667A} / 0'}
    assert world['area_ids_by_owner'] == {'enabled': 4557, 'missing mounted circle': 1}
    assert world['zone_links_by_owner'] == {'enabled': 4502, 'missing mounted circle': 1}
    assert world['cluster_groups_by_owner'] == {'enabled': 3121}
    assert world['cluster_neighbor_links_by_owner'] == {'enabled': 6550}
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', required=True, type=Path)
    parser.add_argument('--evidence', required=True, type=Path)
    args = parser.parse_args()
    folder = args.evidence
    raw = (folder / 'owners-1.json').read_bytes()
    assert raw == (folder / 'owners-2.json').read_bytes()
    mounted = check_report(json.loads(raw))
    native = check_native(args.game)
    report = dict(native=native, report_sha256=hashlib.sha256(raw).hexdigest(), mounted=mounted)
    (folder / 'verification.json').write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(f'CollisionCircle: {len(native["spans"])} focused native spans, '
          f'{len(mounted["caches"])} caches, {len(mounted["refusals"])} planner refusals')


if __name__ == '__main__':
    main()
