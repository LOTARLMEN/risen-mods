"""Check XNAV zone links against native code and an independent archive scan."""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import runpy
import struct
import uuid


HERE = Path(__file__).resolve().parent
SPANS = {
    'Game.dll': (
        (0x90a0b0, 0x90a4b0, '3a25922a859d18734976d874cb386d8c28e83d0e56f9345d539a18b336eb0b6b'),
        (0x90c26f, 0x90c7bb, 'fdea2eeb145541742d182cf749728a42ea3bf74dd53695a72fb32d343b8d7afc'),
        (0x6badf0, 0x6baedd, '0a3015d9a330d0060fc1a6e9b8ab920fbf97aa4380b1ea685a31949cd4038fa4'),
        (0x940780, 0x940787, 'f0b8b0eac78df31a613f1cc6bb7462c8faa3a678f053241dc04b3a7c0dc2b2ab'),
    ),
    'Engine.dll': (
        (0x6b32f0, 0x6b339c, '00dc70e1431353b174bd935d5ef794a0eb2eb9b130fa2fe19496b06c964dbd8f'),
        (0x6b33b0, 0x6b3482, 'bc2e4ea25936360b534941d03b524392e5c1fc61bc7725c82d7884b24c994426'),
        (0x6b12a0, 0x6b1364, '7a76f864eb69f7181337fe3e180fd1a64c51dd7f92dfde2a1cf5d41836d5e9bd'),
        (0x6b3e30, 0x6b3f2b, 'efd31dd2e5bb8e3f9eccdcf977509dc9e581dee21f899e8a23a09eb9a56c73d4'),
    ),
}


def check_native(game):
    pe = runpy.run_path(str(HERE / 'pe_disasm.py'))['PE']
    catalog = HERE.parent / 'rust/risen-formats/data/property-set-types-rev2045.json'
    hashes = json.loads(catalog.read_text())['module_sha256']
    spans = []
    for name, sites in SPANS.items():
        module = pe(str(game / 'bin' / name))
        assert hashlib.sha256(module.d).hexdigest() == hashes[name]
        for start, end, expected in sites:
            offset = module.off(start)
            assert hashlib.sha256(module.d[offset:offset + end - start]).hexdigest() == expected
            spans.append(dict(module=name, rva=hex(start), size=end - start, sha256=expected))
        if name == 'Game.dll':
            for site in (0x90c513, 0x90c520, 0x90c52d):
                opcode, rel = struct.unpack_from('<Bi', module.d, module.off(site))
                assert opcode == 0xe8 and site + 5 + rel == 0x6badf0
    return spans


def inspect_archive(data, cache, geometry):
    counts, ids, areas = geometry['scan_geometry'](data, cache)
    table, = struct.unpack_from('<I', data, 10)
    offset = table

    def take(fmt):
        nonlocal offset
        values = struct.unpack_from('<' + fmt, data, offset)
        offset += struct.calcsize('<' + fmt)
        return values

    def count():
        marker, size = take('Bi')
        assert marker == 1 and 0 <= size <= table - offset
        return size

    def entity_proxy():
        version, present = take('HB')
        assert version == 1 and present in (0, 1)
        return take('16sI')[0] if present else None

    magic, version, strings = take('IBI')
    assert (magic, version) == (0xdeadbeef, 1)
    table_strings = []
    for _ in range(strings):
        length, = take('H')
        table_strings.append(take(f'{length}s')[0])
    assert offset == len(data)

    offset = 14 + 51
    grid_ids = set()
    for _ in range(count()):
        for _ in range(count()):
            grid_ids.update(entity_proxy() for _ in range(count()))
            for _ in range(count()):
                entity_proxy()
    assert offset + 24 == 14 + cache['grid']['inspected_body_bytes']
    assert None not in grid_ids

    offset = start = table - counts['remaining_graph_bytes']
    results = [take('I')[0] for _ in range(count())]
    size = count()
    assert size == len(results) == cache['list_counts']['gCNavZone_PS']
    zones = []
    net_indices = Counter()
    forward = {name: Counter() for name in areas}
    for _ in range(size):
        version, present, class_index = take('HBH')
        assert (version, present) == (1, 1) and table_strings[class_index] == b'gCNavZone_PS'
        owner = entity_proxy()
        assert owner is not None
        zones.append(owner)
        net_indices[str(take('I')[0])] += 1
        for name, targets in areas.items():
            for _ in range(count()):
                index, = take('I')
                assert index < len(targets)
                forward[name][owner, index] += 1
    assert offset <= table
    zone_ids = set(zones)
    assert len(zone_ids) == size

    summary = dict(zones=size, unique_zone_ids=len(zone_ids), grid_zones_only=len(grid_ids - zone_ids),
                   topology_zones_only=len(zone_ids - grid_ids), net_indices=net_indices,
                   cached_test_results=Counter(str(result) for result in results),
                   inspected_bytes_after_geometry=offset - start, remaining_graph_bytes=table - offset)
    links = {}
    for name, targets in areas.items():
        reverse = Counter((key[:16], at) for at, keys in enumerate(targets) for key in keys if key[:16] in zone_ids)
        ahead = forward[name]
        links[name] = dict(forward=ahead.total(), reverse=reverse.total(), duplicates=ahead.total() - len(ahead),
                           distinct_targets=len({at for _, at in ahead}), forward_only=(ahead - reverse).total(),
                           reverse_only=(reverse - ahead).total(), unbound_zone_links=0)
    if size == 1089:
        removed = uuid.UUID('1691c51d-db42-4716-9ff7-8195132e667a').bytes_le
        barrel, = [at for at, key in enumerate(ids['gCCollisionCircle_PS']) if key[:16] == removed]
        area, = [owner for owner, at in forward['collision_circles'] if at == barrel]
        links['collision_circles']['barrel_binding'] = f'{{{str(uuid.UUID(bytes_le=area)).upper()}}} -> #{barrel} {{{str(uuid.UUID(bytes_le=removed)).upper()}}}'
    return summary, links, (zone_ids, forward['collision_circles'])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--evidence', type=Path, required=True)
    args = parser.parse_args()
    folder = args.evidence
    raw_report = (folder / 'owners-zone-topology.json').read_bytes()
    assert raw_report == (folder / 'owners-zone-topology-repeat.json').read_bytes()
    report = json.loads(raw_report)
    assert report['files'] == 3092 and report['reference_gaps'] == report['registry_gaps'] == 0
    geometry = runpy.run_path(str(HERE / 'check-navigation-geometry.py'))
    geometry['check_mounted_bindings']({c['path'].rsplit('_', 1)[1].removesuffix('.xnav'): c['geometry'] for c in report['caches']})
    runpy.run_path(str(HERE / 'check-navigation-grid.py'))['check_caches'](report)
    result = {}
    for cache in report['caches']:
        world = cache['path'].rsplit('_', 1)[1].removesuffix('.xnav')
        data = (folder / f'{world}.xnav').read_bytes()
        summary, links, _ = inspect_archive(data, cache, geometry)
        topology = cache['zone_topology']
        for field, expected in summary.items():
            assert topology[field] == expected, (world, field)
        assert topology['owner_resolutions'] == {'selected world zone': summary['zones']}
        assert topology['grid_zones_only'] == topology['topology_zones_only'] == 0
        assert topology['cached_test_results'] == {'0': summary['zones']}
        if world == 'World':
            assert topology['authored_test_results'] == {'0': 1087, '8': 2}
            assert topology['authored_test_result_changes'] == [
                f'data/common/projects/world/outdoor/gyrger_island/gyrger_island_nav.lrent#{entity} Nav_Zone_Pos: 8 -> 0'
                for entity in (3, 4)
            ]
        else:
            assert topology['authored_test_results'] == {'0': 20}
            assert not topology['authored_test_result_changes']
        for kind, independent in links.items():
            barrel = independent.pop('barrel_binding', None)
            found = topology['links'][kind]
            assert all(found[field] == expected for field, expected in independent.items()), (world, kind)
            assert found['forward_only'] == found['reverse_only'] == found['duplicates'] == 0
            missing = found['missing_target_owners']
            if barrel:
                assert len(missing) == 1 and missing[0].endswith(barrel)
            else:
                assert not missing
        result[world] = dict(sha256=hashlib.sha256(data).hexdigest(), **topology)
    assert result.keys() == {'Testlevel', 'World'}
    evidence = dict(spans=check_native(args.game), report_sha256=hashlib.sha256(raw_report).hexdigest(), caches=result)
    (folder / 'verification.json').write_text(json.dumps(evidence, indent=2, sort_keys=True) + '\n', encoding='utf-8')
    zones = sum(c['zones'] for c in result.values())
    links = sum(g['forward'] for c in result.values() for g in c['links'].values())
    print(f'Verified {zones} zones and {links} reciprocal geometry links across two XNAV caches')


if __name__ == '__main__':
    main()
