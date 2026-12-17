"""Compare XNAV v6 geometry reports with native code and an independent archive scan."""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import runpy
import struct


HERE = Path(__file__).resolve().parent
MODULES = {
    'Game.dll': '63d7c9a6df9dc69d9fe3f768dff840adcf8f402d32cd20326b647abf9e239fd3',
    'SharedBase.dll': 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088',
}
SPANS = {
    'Game.dll': (
        (0x90929a, 0x909395, '998992e5dc5a76d811984214cc092fb881030d2c434cb16faa905835821a0ff2'),
        (0x9098c8, 0x9099df, '362136bd78de323a26d9712a6810e5d762a51c9aed21cacb2ac97ffb43431d06'),
        (0x909ea5, 0x909fd2, 'f74e32c8b9161a0bf50287dd0ac5da68a2e309eb8632b5360b9af65342336c7d'),
        (0x90b818, 0x90baa0, 'f9bee461f496fb5d7feee70efa1b2cf15fcc28e3e1338c6a5abe594d02783c0c'),
        (0x90baa0, 0x90be08, '42ade02b23529b190d19deb5035887e80247294d85acadbf63919e9748f93d0c'),
        (0x90be08, 0x90c23f, '3727f214e90f0a130fed007819539224dd8f4a535ee6b372f72011d537f4a97c'),
        (0x6bb5c0, 0x6bb784, '399c677132a9cea885aed7add07028f593b4104d8b97d1facba71c45dcc92fed'),
        (0x6bb790, 0x6bba1f, '4ba0d24b7c4c52ef841ca44d8f9d619676a7a685703046fcee34f3de3ad0ec61'),
        (0x6bba20, 0x6bbbd7, 'c54a281f0a42b6d89192fe37a7a2d438355bcff384ec93e9832a9dc7f6d73afe'),
        (0x924650, 0x924655, '959040ab1e0ed45ec32a88d4aa37edb913802509bd193f2a34a5eabf52aa76dc'),
        (0x9256b0, 0x9256b5, 'd2b8d944da14fb69d8d63b5b25083fc9236a87df16331a5d953593321d3bed5f'),
    ),
    'SharedBase.dll': (
        (0xa58a0, 0xa58eb, 'dafefa659c88f3d83839ac3d9dbe0e4539d81b48e030acc839a464d741ea7e21'),
        (0xa5900, 0xa594b, '6d0284b69af49d3a077f97fb053c5c23171fcd8f86932e8ad2412c6a2b639603'),
    ),
}


def check_native(game):
    pe = runpy.run_path(str(HERE / 'pe_disasm.py'))['PE']
    spans = []
    for name, expected_hash in MODULES.items():
        module = pe(str(game / 'bin' / name))
        assert hashlib.sha256(module.d).hexdigest() == expected_hash
        for start, end, expected in SPANS[name]:
            offset = module.off(start)
            assert hashlib.sha256(module.d[offset:offset + end - start]).hexdigest() == expected
            spans.append(dict(module=name, rva=hex(start), size=end - start, sha256=expected))
        if name == 'Game.dll':
            for site, target in [(0x90b923, 0x6bb5c0), (0x90bab4, 0x6bb790), (0x90bea2, 0x6bba20)]:
                opcode, rel = struct.unpack_from('<Bi', module.d, module.off(site))
                assert opcode == 0xe8 and site + 5 + rel == target
    return spans


def scan_geometry(data, cache, *, negative_records=None, circle_records=None):
    assert data.startswith(b'GENOMFLE') and len(data) == cache['bytes']
    end = struct.unpack_from('<I', data, 10)[0]
    body = memoryview(data)[:end]
    offset = start = 14 + cache['grid']['inspected_body_bytes']

    def take(fmt):
        nonlocal offset
        values = struct.unpack_from('<' + fmt, body, offset)
        offset += struct.calcsize('<' + fmt)
        return values

    def sequence(item):
        marker, count = take('Bi')
        assert marker == 1 and 0 <= count <= end - offset
        return [item() for _ in range(count)]

    def array(fmt):
        return sequence(lambda: take(fmt))

    zone_test = array('I')
    zones = sequence(lambda: (array('12s'), take('16sB20s20s')))
    circles = sequence(lambda: (array('12s'), array('4s'), take('I'), array('20s'), take('20s4s')))
    path_meta = array('I20s')
    paths = sequence(lambda: (array('12s'), array('4s'), take('16s20s')))
    assert len(zone_test) == len(zones) and len(path_meta) == len(paths)
    assert all(fields[1] in (0, 1) for _, fields in zones)

    classes = cache['list_counts']
    assert len(zones) == classes['gCNegZone_PS']
    assert len(circles) == classes['gCCollisionCircle_PS']
    assert len(paths) == classes['gCPrefPath_PS']
    if negative_records is not None:
        for points, (cylinder, _, zone, _) in zones:
            negative_records.append((zone, cylinder, points))
    if circle_records is not None:
        for positions, radii, _, _, _ in circles:
            assert len(positions) == len(radii)
            circle_records.extend((struct.unpack('<3f', position), struct.unpack('<f', radius)[0])
                                  for (position,), (radius,) in zip(positions, radii, strict=True))
    counts = dict(
        inspected_bytes_after_grid=offset - start,
        remaining_graph_bytes=end - offset,
        negative_zones=len(zones), collision_circles=len(circles), preferred_paths=len(paths),
        negative_test_results=Counter(str(code) for code, in zone_test),
        circle_obstacle_types=Counter(str(code) for _, _, (code,), _, _ in circles),
        preferred_test_results=Counter(str(code) for code, _ in path_meta),
        negative_shapes=Counter(f'points{len(points)}/ccw{str(bool(fields[1])).lower()}' for points, fields in zones),
        circle_shapes=Counter(f'offsets{len(points)}/radii{len(radii)}/areas{len(areas)}' for points, radii, _, areas, _ in circles),
        preferred_shapes=Counter(f'points{len(points)}/radii{len(radii)}' for points, radii, _ in paths),
    )
    area_ids = {
        'negative_zones': [[fields[2]] for _, fields in zones],
        'collision_circles': [[key for key, in areas] for _, _, _, areas, _ in circles],
        'preferred_paths': [[zone] for _, _, (_, zone) in paths],
    }
    ids = {
        'gCNegZone_PS': [fields[3] for _, fields in zones],
        'gCCollisionCircle_PS': [owner for _, _, _, _, (owner, _) in circles],
        'gCPrefPath_PS': [owner for _, owner in path_meta],
        'negative-zone area': [key for record in area_ids['negative_zones'] for key in record],
        'collision-circle area': [key for record in area_ids['collision_circles'] for key in record],
        'preferred-path area': [key for record in area_ids['preferred_paths'] for key in record],
    }
    return counts, ids, area_ids


def check_mounted_bindings(caches):
    testlevel = caches['Testlevel']
    world = caches['World']
    circle = 'gCCollisionCircle_PS'
    assert testlevel['references'][circle]['resolutions'] == {f'selected world {circle}': 76}
    assert testlevel['references']['collision-circle area']['resolutions'] == {'selected world gCNavZone_PS': 73}
    assert not any(testlevel['selected_owners_outside_cache'].values())
    assert not testlevel['owners_in_revealed_layers'] and testlevel['revealed_layers_checked'] == 0
    refs = world['references']
    assert refs[circle]['resolutions'] == {f'selected world {circle}': 7888, 'missing target': 1}
    assert refs['collision-circle area']['resolutions'] == {'selected world gCNavZone_PS': 4503, 'selected world gCNavPath_PS': 55}
    for owner_class, area_list, count in [('gCNegZone_PS', 'negative-zone area', 115), ('gCPrefPath_PS', 'preferred-path area', 80)]:
        assert refs[owner_class]['resolutions'] == {f'selected world {owner_class}': count}
        assert refs[area_list]['resolutions'] == {'selected world gCNavZone_PS': count}
        assert not world['selected_owners_outside_cache'][owner_class]
    removed = '{1691C51D-DB42-4716-9FF7-8195132E667A}'
    assert refs[circle]['unresolved_ids'] == [removed] and world['revealed_layers_checked'] == 3
    assert world['owners_in_revealed_layers'] == {
        removed: ['data/common/projects/World/Outdoor/Game_Start/Game_Start_Dyn.lrent#1126 '
                  'Obj_Dec_Barrel_Broken [eCMesh_PS,gCCollisionCircle_PS,eCCollisionShape_PS,eCIlluminated_PS]'],
    }
    layers = Counter(s.split('#', 1)[0] for s in world['selected_owners_outside_cache'][circle])
    assert layers == {
        'data/common/projects/world/risenmods/risenmods_newlayer_test.lrent': 42,
        'data/common/projects/world/risenmods/risenmods_assets_test.lrent': 4,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--evidence', type=Path, required=True)
    args = parser.parse_args()
    folder = args.evidence
    raw_report = (folder / 'owners-geometry.json').read_bytes()
    assert raw_report == (folder / 'owners-geometry-repeat.json').read_bytes()
    report = json.loads(raw_report)
    assert report['files'] == 3092 and report['reference_gaps'] == report['registry_gaps'] == 0
    runpy.run_path(str(HERE / 'check-navigation-grid.py'))['check_caches'](report)

    result = {}
    for cache in report['caches']:
        world = cache['path'].rsplit('_', 1)[1].removesuffix('.xnav')
        data = (folder / f'{world}.xnav').read_bytes()
        counts, ids, _ = scan_geometry(data, cache)
        geometry = cache['geometry']
        for key, expected in counts.items():
            assert geometry[key] == expected, (world, key)
        assert geometry['references'].keys() == ids.keys()
        for role, properties in ids.items():
            references = geometry['references'][role]
            assert references['distinct_ids'] == len({prop[:16] for prop in properties})
            assert references['nonzero_metadata'] == sum(prop[16:] != bytes(4) for prop in properties)
            assert sum(references['resolutions'].values()) == len(properties)
        result[world] = dict(sha256=hashlib.sha256(data).hexdigest(), **geometry)
    assert result.keys() == {'Testlevel', 'World'}
    check_mounted_bindings(result)
    evidence = dict(spans=check_native(args.game), report_sha256=hashlib.sha256(raw_report).hexdigest(), caches=result)
    (folder / 'verification.json').write_text(json.dumps(evidence, indent=2, sort_keys=True) + '\n', encoding='utf-8')
    records = sum(c[k] for c in result.values() for k in ('negative_zones', 'collision_circles', 'preferred_paths'))
    print(f'Verified {records} geometry records across two XNAV caches')


if __name__ == '__main__':
    main()
