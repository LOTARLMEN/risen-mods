"""Verify the endpoint probes and compare native results with the offline previews."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct
import subprocess
import uuid


HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
EXPORTS = (
    ('Game.dll', 0x499ce0, '?AccessPoint@gCNavPath_PS@@QEAAAEAV?$bTValArray@VbCVector@@@@XZ', 'pointCode'),
    ('Game.dll', 0x499d50, '?GetRadius@gCNavPath_PS@@QEBAAEBV?$bTValArray@M@@XZ', 'radiusCode'),
    ('Engine.dll', 0x6b02f0, '?GetGeometryEntity@eCEntityPropertySet@@QEBAPEBVeCGeometryEntity@@XZ', 'geometryCode'),
    ('Engine.dll', 0x6aaff0, '?GetWorldMatrix@eCGeometryEntity@@QEBAAEBVbCMatrix@@XZ', 'matrixCode'),
    ('Game.dll', 0x8fcdc0, '?GetNavigationMapTester@gCNavigationAdmin@@QEAAPEAVgCNavigationMapTester@@XZ', 'testerCode'),
    ('Game.dll', 0x91d810, '?TestNavPath@gCNavigationMapTester@@QEAA?AW4gENavTestResult@@AEBVgCNavPath_PS@@PEAVbCPropertyID@@1@Z', 'testCode'),
    ('Game.dll', 0x93fd60, '?IntersectsStretch@gCNavZone_PS@@QEAA_NAEBVbCStretch@@AEAMPEAVgCNavigation_PS@@_N@Z', 'crossCode'),
    ('Game.dll', 0x900ac0, '?IsRunningWithCompiledData@gCNavigationMap@@QEAA_NXZ', 'compiledCode'),
    ('Game.dll', 0x93a970, '?GetNetIndex@gCNavPath_PS@@QEAAKXZ', 'networkCode'),
    ('Game.dll', 0x8bac90, '?GetNavigationZoneID@gCInteraction_PS@@QEBAAEBVbCPropertyID@@XZ', 'interactionIdCode'),
    ('Engine.dll', 0x69eec0, '?GetWorldNodeBoundary@eCDynamicEntity@@UEBAAEBVbCBox@@XZ', 'worldBoxCode'),
    ('Engine.dll', 0x8cd20, '?GetParent@eCNode@@QEBAPEBV1@XZ', 'parentCode'),
)
VECTOR_GETTERS = (0x4a8140, 0x4a8060, 0x4a80d0, 0x4a8290, 0x4a81b0, 0x4a8220)
EDITOR_GATES = {
    0x91ca9b: '41ff90080500003c010f85f1010000',
    0x91d161: '41ff920805000084c00f841f040000',
    0x91cbb1: 'ff1581e81900',
    0x91cc46: 'e80512feff',
    0x91d26a: 'ff1540f31900',
    0x91d5c0: 'e8ab3efeff',
}


def check_native():
    original = runpy.run_path(str(HERE / 'check-live-nav-target.py'))
    source = (ROOT / 'mods/live-verbs/nav_path_edit_probe.h').read_text(encoding='utf-8')
    for dll, offset, export, guard in EXPORTS:
        assert export in source and original['export_tables'][dll][export] == offset
        values = re.search(rf'\b{guard}\[\]\s*=\s*\{{([^}}]+)\}}', source)[1]
        expected = bytes(int(value.strip(), 0) for value in values.split(','))
        assert original['read'](dll, offset, len(expected)) == expected
    assert original['read']('Game.dll', 0x93c500, 6) == bytes.fromhex('b808000000c3')
    assert original['read']('Game.dll', 0x91d825, 4) == bytes.fromhex('837a3002')
    names = re.findall(r'"(\?GetZone[AB]Intersection\w+@gCNavPath_PS@@\S+)"', source)
    offsets = re.search(r'offsets\[\]=\{([^}]+)\}', source)[1]
    for name, rva, offset in zip(names, VECTOR_GETTERS, map(lambda value: int(value, 0), offsets.split(',')), strict=True):
        assert original['export_tables']['Game.dll'][name] == rva
        expected = bytes((0x48, 0x8d, 0x41, offset, 0xc3)) if offset < 0x80 else bytes((0x48, 0x8d, 0x81, offset, 0, 0, 0, 0xc3))
        assert original['read']('Game.dll', rva, len(expected)) == expected
    assert original['read']('Game.dll', 0x8fb9ec, 7) == bytes.fromhex('4881c1b8000000')
    assert original['read']('Game.dll', 0x90b73c, 7) == bytes.fromhex('c680dc01000001')
    game = original['MODULES']['Game.dll']
    table = original['export_tables']['Game.dll']['??_7gCGameApp@@6B@']
    assert struct.unpack('<Q', original['read']('Game.dll', table + 0x508, 8))[0] == game.base + 0x781c5b
    assert original['read']('Game.dll', 0x781c5b, 6) == bytes.fromhex('ff25178a3300')
    assert game.iat[0xaba678] == 'Engine.dll!?IsEditorRunning@eCApplication@@UEBA_NXZ'
    assert original['export_tables']['Engine.dll']['?IsEditorRunning@eCApplication@@UEBA_NXZ'] == 0x4c1a90
    assert original['read']('Engine.dll', 0x4c1a90, 3) == bytes.fromhex('32c0c3')
    for rva, expected in EDITOR_GATES.items():
        assert original['read']('Game.dll', rva, len(expected) // 2).hex() == expected
    assert original['read']('Game.dll', 0x90cf22, 7).hex() == '418886f8010000'
    assert original['read']('Game.dll', 0x8baee0, 6).hex() == 'b828000000c3'
    assert original['read']('Game.dll', 0x8fafd8, 6).hex() == 'ff9260020000'
    assert original['read']('Game.dll', 0x8fb046, 5).hex() == 'f30f104004'
    engine = original['MODULES']['Engine.dll']
    table = original['export_tables']['Engine.dll']['??_7eCDynamicEntity@@6B@']
    assert struct.unpack('<Q', original['read']('Engine.dll', table + 0x260, 8))[0] == engine.base + 0x69eec0
    assert 'points[0].x=original;' in source and '__finally' in source
    print('Live path edit: 18 export guards, cache flags, door box slot and editor-gate code spans')
    return source


def inputs(folder, source, world):
    root = folder.parent
    paths_folder = root / 'step4-nav-path-intersections'
    if world == 'World':
        preview_file = 'step4-nav-path-edit-world-preview/verification.json'
        previews = json.loads((root / preview_file).read_bytes())
        assert (root / preview_file).read_bytes() == (
            root / 'step4-nav-path-edit-world-preview-repeat/verification.json').read_bytes()
        cases = (
            (('monastery',), 'kMonasteryPath', previews['reviewed_candidates']['no linked exclusions']),
            (('monastery-exclusion',), 'kMonasteryExclusionPath',
             previews['reviewed_candidates']['linked exclusions']),
        )
    else:
        previews = json.loads((root / 'step4-nav-path-edit-preview/verification.json').read_bytes())
        cases = (((), 'kTestlevelPath', previews['preview']),)
    raw = (paths_folder / 'owners-1.json').read_bytes()
    assert raw == (paths_folder / 'owners-2.json').read_bytes()
    raw_zones = (root / 'step4-nav-zone-geometry/owners-1.json').read_bytes()
    assert raw_zones == (root / 'step4-nav-zone-geometry/owners-2.json').read_bytes()
    report = json.loads(raw)
    zones = json.loads(raw_zones)['nav_zone_geometry']['zones']
    cache, = [entry for entry in report['caches'] if entry['path'].endswith(f'_{world}.xnav')]
    archive = (paths_folder / f'{world}.xnav').read_bytes()
    assert hashlib.sha256(archive).hexdigest() == previews['archive_sha256']
    scan_graph = runpy.run_path(str(HERE / 'check-navigation-area-graph.py'))['scan_archive']
    _, nodes = scan_graph(archive, cache['helper_test_results']['remaining_graph_bytes'])
    for command, fixture, preview in cases:
        pair, expected_zones = check_fixture(source, fixture, preview, report, cache, nodes)
        yield command, preview, pair, zones, expected_zones


def check_fixture(source, name, preview, report, cache, nodes):
    fixture = re.search(rf'\b{name}=\{{\n(.*?)\n\}};', source, re.DOTALL)[1]
    key = preview['path']
    pair = sorted((entry for entry in report['nav_path_geometry']['caches'][cache['path']]['endpoints']
                   if entry['height_key'] == key), key=lambda entry: entry['side'])
    assert len(pair) == 2
    expected_zones = []
    for entry in pair:
        zone, _ = nodes[entry['graph_index']]
        guid, extra = zone
        text = '{' + str(uuid.UUID(bytes_le=guid)).upper() + '}'
        assert extra == 0
        expected_zones.append(dict(guid=text, metadata=extra))
    guid, metadata = key.split(' / ')
    assert int(metadata) == 0
    assert re.findall(r'"(\{[0-9A-F-]+\})"', fixture) == [guid, *(zone['guid'] for zone in expected_zones)]
    words = re.findall(r'\{([0-9,\s]+)\}', fixture)
    expected = (sum(pair[0]['samples']['local_pair_bits'], []), pair[0]['matrix_bits'],
                [entry['samples']['radius_bits'] for entry in pair])
    assert [[int(word) for word in row.split(',')] for row in words] == list(expected)
    local = pair[0]['samples']['local_pair_bits']
    assert preview['new_point_bits'][1:] == local[0][1:]
    assert int(re.search(r'\},(\d+),\s*$', fixture)[1]) == preview['new_point_bits'][0]
    return pair, expected_zones


def compare(game, command, preview, pair, zones, expected_zones, *, expected=None):
    cli = ROOT / 'rust/target/release/risen.exe'

    def live(*args):
        called = subprocess.run([str(cli), 'live', 'nav-path-edit', *args], cwd=ROOT,
                                capture_output=True, text=True, encoding='utf-8', timeout=25)
        if called.returncode:
            raise RuntimeError(called.stdout.strip() or called.stderr.strip())
        response = json.loads(called.stdout)
        assert response['ok'], response
        return response

    if expected is not None:
        loaded = live(*command, 'loaded')
        assert loaded == expected, (command, 'before', loaded, expected)
    tested = live(*command, 'test')
    assert tested['restored_point']
    for stage in ('stock', 'edited', 'restored'):
        assert tested[stage] == 0 and tested[stage + '_zones'] == expected_zones, (stage, tested)

    methods = runpy.run_path(str(HERE / 'check-navigation-area-graph-inputs.py'))
    compiler_tools = runpy.run_path(str(HERE / 'check-navigation-nav-path-intersections.py'))
    crossing_tools = runpy.run_path(str(HERE / 'check-navigation-nav-path-zone-crossings.py'))
    zone_tools = runpy.run_path(str(HERE / 'check-navigation-nav-zone-geometry.py'))
    compiler = compiler_tools['CompilerMath'](game, methods)
    zone_math = zone_tools['ZoneMath'](game, methods)
    crossing = crossing_tools['Crossing'](zone_math)
    observations = []
    for side, (endpoint, identity) in enumerate(zip(pair, expected_zones, strict=True)):
        zone = zones[f'{identity["guid"]} / {identity["metadata"]}']
        geometry = zone, crossing.world_polygon(zone), zone_math.inverse(zone['matrix_bits'])
        sample = endpoint['samples']
        pair_old = sample['local_pair_bits']
        pair_new = list(pair_old)
        pair_new[side] = preview['new_point_bits']
        for stage, local in (('stock', pair_old), ('edited', pair_new)):
            variant = dict(endpoint, samples=dict(sample, local_pair_bits=local))
            for field, stretch in enumerate(compiler.stretches(variant)):
                args = [f'{word:08x}' for word in stretch.world_start + stretch.world_end]
                actual = live('crossing', identity['guid'], *args)
                _, branch, expected = crossing.closest(stretch.world_start, stretch.world_end, *geometry)
                assert actual['hit'] == (branch == 'crossing'), (side, stage, field, actual, branch)
                assert actual['distance_bits'] == methods['f32_bits'](expected), (side, stage, field, actual, expected)
                emitted = crossing_tools['write_point'](compiler, stretch, methods['f32'](actual['distance_bits']))
                expected_vectors = preview['old_intersections_bits' if stage == 'stock' else 'new_intersections_bits']
                assert emitted == expected_vectors[side][field]
                observations.append(dict(side='AB'[side], stage=stage, vector=compiler_tools['FIELDS'][field],
                                         distance_bits=actual['distance_bits'], vector_bits=emitted))
    result = dict(native_test=tested, crossings=observations)
    if expected is not None:
        restored = live(*command, 'loaded')
        assert restored == loaded, (command, 'after', restored, loaded)
        result['loaded_before_and_after'] = loaded
    return result


def expected_loaded(folder, preview, pair, version, world):
    source = folder.parent / 'step4-nav-path-intersections'
    report = json.loads((source / 'owners-1.json').read_bytes())
    cache, = [row for row in report['caches'] if row['path'].endswith(f'_{world}.xnav')]
    archive = (source / f'{world}.xnav').read_bytes()
    scan = runpy.run_path(str(HERE / 'check-navigation-path-topology.py'))['inspect_archive']
    offsets = {}
    scan(archive, cache, offsets=offsets)
    guid, metadata = preview['path'].split(' / ')
    vector_offset = offsets[uuid.UUID(guid).bytes_le, int(metadata)]
    network, = struct.unpack_from('<I', archive, vector_offset - 4)
    first, second = pair[0]['samples']['local_pair_bits']
    return dict(ok=True, compiled=True, network=network,
                points=[first if version == 'stock' else preview['new_point_bits'], second],
                intersections=preview['old_intersections_bits' if version == 'stock' else 'new_intersections_bits'])


def check_loaded(folder, command, preview, pair, version, world):
    expected = expected_loaded(folder, preview, pair, version, world)
    cli = ROOT / 'rust/target/release/risen.exe'
    for _ in range(2):
        actual = json.loads(subprocess.check_output([str(cli), 'live', 'nav-path-edit', *command, 'loaded'],
                                                   cwd=ROOT, encoding='utf-8', timeout=25))
        assert actual == expected, (version, actual, expected)
    print(f'{preview["path"]} {version}: two matching reads of points, network and six cached vectors')
    return actual


def check_door(folder, fixture, preview, version, *, gate=False):
    source = folder.parent / 'step4-nav-path-intersections'
    report = json.loads((source / 'owners-1.json').read_bytes())
    cache, = [row for row in report['caches'] if row['path'].endswith('_Testlevel.xnav')]
    edited_cache = folder.parent / 'step4-nav-path-edit-typed-save' / 'staged-cache.xnav'
    name = 'Gate' if gate else 'Door'
    door_guid = re.search(rf'kEdit{name}\[\]="([^"]+)"', fixture)[1]
    path_guid, meta = preview['path'].split(' / ')
    owner = (uuid.UUID(door_guid).bytes_le, 0)
    path = (uuid.UUID(path_guid).bytes_le, int(meta))
    scan = runpy.run_path(str(HERE / 'check-navigation-interaction-bindings.py'))['inspect_archive']
    for archive_file in (source / 'Testlevel.xnav', edited_cache):
        records = []
        scan(archive_file.read_bytes(), cache['path_topology']['remaining_graph_bytes'], records=records)
        expected = [] if gate else [('gCNavPath_PS', path)]
        assert [area for (_, identity), area in records if identity == owner] == expected

    cli = ROOT / 'rust/target/release/risen.exe'
    args = [str(cli), 'live', 'nav-path-edit', 'door'] + (['gate'] if gate else [])
    reads = [json.loads(subprocess.check_output(args, cwd=ROOT, encoding='utf-8', timeout=25)) for _ in range(2)]
    (folder / f'{version}-{name.lower()}.json').write_text(json.dumps(reads, indent=2) + '\n', encoding='utf-8')
    first, second = reads
    assert first == second, reads
    assert first['door'] == dict(guid=door_guid, metadata=0)
    assert first['fixture_path'] == dict(guid=path_guid, metadata=int(meta))
    if gate:
        assert first['interaction_area'] is first['interaction_is_path'] is None
    else:
        assert first['interaction_area'] == first['fixture_path'] and first['interaction_is_path'] is True
    print(f'{version}: two matching {name.lower()} observations and matching compiled Interaction status')


def compare_door_owners(folder):
    def read_owner(version, owner):
        first, second = json.loads((folder / f'{version}-{owner}.json').read_bytes())
        assert first == second
        return first

    versions = ('stock', 'edited')
    doors = [read_owner(version, 'door') for version in versions]
    gates = [read_owner(version, 'gate') for version in versions]
    stable = ('door', 'fixture_path', 'interaction_area', 'interaction_is_path', 'door_path',
              'resolved_path', 'reciprocal_door', 'bounds_point', 'bounds_area', 'bounds_is_path',
              'bounds_on_path', 'path_owner_count', 'door_sets_scanned', 'all_owner_path_ids_exact')
    for stock, edited in (doors, gates):
        assert all(stock[field] == edited[field] for field in stable)
    for door, gate in zip(doors, gates, strict=True):
        path = door['fixture_path']
        for owner in (door, gate):
            assert owner['fixture_path'] == owner['door_path'] == owner['resolved_path'] == owner['bounds_area'] == path
            assert owner['reciprocal_door'] == gate['door']
            assert owner['bounds_is_path'] and owner['bounds_on_path'] and owner['all_owner_path_ids_exact']
            assert owner['path_owner_count'] == 2
        assert door['interaction_area'] == path and door['interaction_is_path'] is True
        assert gate['interaction_area'] is gate['interaction_is_path'] is None
        assert door['stored'] == gate['stored']
        assert gate['stored']['segment'] == gate['projection']['segment'] == door['projection']['segment'] == 0
        assert gate['stored']['factor_bits'] == gate['stored']['current_factor_bits'] == gate['projection']['factor_bits']
        assert door['projection']['factor_bits'] != gate['projection']['factor_bits']

    factors = [gate['stored']['factor_bits'] for gate in gates]
    assert factors[0] != factors[1]
    percentages = [struct.unpack('<f', struct.pack('<I', bits))[0] * 100 for bits in factors]
    result = dict(path=gates[0]['fixture_path'], blue_door=doors[0]['door'], reciprocal_gate=gates[0]['door'],
                  doors_scanned=gates[0]['door_sets_scanned'], path_owners=2, segment=0,
                  stock_factor_bits=factors[0], edited_factor_bits=factors[1],
                  stock_percent=percentages[0], edited_percent=percentages[1])
    (folder / 'verification.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print(f'Both bindings are stable. Gate projection matches the stored threshold: {percentages[0]:.4f}% -> {percentages[1]:.4f}%')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--evidence', type=Path, required=True)
    parser.add_argument('--live', action='store_true')
    parser.add_argument('--world', choices=('Testlevel', 'World'), default='Testlevel')
    parser.add_argument('--loaded', choices=('stock', 'edited'))
    parser.add_argument('--edited-world-path', choices=('monastery', 'monastery-exclusion', 'both'))
    parser.add_argument('--door', choices=('stock', 'edited'))
    parser.add_argument('--gate', action='store_true')
    parser.add_argument('--compare-door-owners', action='store_true')
    args = parser.parse_args()
    if args.world == 'World' and (args.door or args.gate or args.compare_door_owners):
        parser.error('Door options require Testlevel')
    if bool(args.edited_world_path) != (args.world == 'World' and args.loaded == 'edited'):
        parser.error('--world World --loaded edited requires --edited-world-path')
    fixture = check_native()
    cases = list(inputs(args.evidence, fixture, args.world))
    if args.loaded:
        results = {}
        for command, preview, pair, _, _ in cases:
            version = 'edited' if args.loaded == 'edited' and (
                not command or args.edited_world_path == 'both' or command == (args.edited_world_path,)) else 'stock'
            results[preview['path']] = check_loaded(args.evidence, command, preview, pair, version, args.world)
        label = args.edited_world_path or args.loaded
        evidence = results if args.world == 'World' else next(iter(results.values()))
        (args.evidence / f'{label}-loaded.json').write_text(json.dumps(evidence, indent=2) + '\n', encoding='utf-8')
    if args.door:
        _, preview, _, _, _ = cases[0]
        check_door(args.evidence, fixture, preview, args.door)
        if args.gate:
            check_door(args.evidence, fixture, preview, args.door, gate=True)
    if args.compare_door_owners:
        compare_door_owners(args.evidence)
    if args.live:
        results = {}
        for command, preview, pair, zones, expected_zones in cases:
            expected = expected_loaded(args.evidence, preview, pair, 'stock', 'World') if command else None
            inputs_for_pass = ROOT.parent, command, preview, pair, zones, expected_zones
            first = compare(*inputs_for_pass, expected=expected)
            second = compare(*inputs_for_pass, expected=expected)
            assert first == second
            results[preview['path']] = first
            print(f'{preview["path"]}: two identical live runs, restoration and 12 crossing checks each')
        evidence = results if args.world == 'World' else next(iter(results.values()))
        (args.evidence / 'verification.json').write_text(json.dumps(evidence, indent=2) + '\n', encoding='utf-8')


if __name__ == '__main__':
    main()
