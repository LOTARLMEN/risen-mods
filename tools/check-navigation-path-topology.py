"""Check XNAV path records against native code and an independent archive scan."""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import runpy
import struct


HERE = Path(__file__).resolve().parent
INTERSECTIONS = (
    'ZoneAIntersectionCenter', 'ZoneAIntersectionMargin1', 'ZoneAIntersectionMargin2',
    'ZoneBIntersectionCenter', 'ZoneBIntersectionMargin1', 'ZoneBIntersectionMargin2',
)
SPANS = {
    'Game.dll': (
        (0x90a88b, 0x90abf0, '69aede0cb1e26ca96ac41b9aea6c42246616740970c1986911cdbfe9646c170c'),
        (0x90caa3, 0x90ce3a, '3f4a138b4fdd884e13001242dfe966faeaaceb9e20219e4a2faac667dd6be6dd'),
        (0x93a970, 0x93a977, 'e7b938e2aa1744fef75520ce7a615aec821cf0347a5dc2b2ddf73755ee7903ae'),
    ),
    'Engine.dll': (
        (0x6b32f0, 0x6b339c, '00dc70e1431353b174bd935d5ef794a0eb2eb9b130fa2fe19496b06c964dbd8f'),
        (0x6b33b0, 0x6b3482, 'bc2e4ea25936360b534941d03b524392e5c1fc61bc7725c82d7884b24c994426'),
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
    return spans


def inspect_archive(data, cache, *, records=None, offsets=None):
    assert data.startswith(b'GENOMFLE') and len(data) == cache['bytes']
    end, = struct.unpack_from('<I', data, 10)
    offset = end

    def take(fmt):
        nonlocal offset
        values = struct.unpack_from('<' + fmt, data, offset)
        offset += struct.calcsize('<' + fmt)
        return values

    def count():
        marker, size = take('Bi')
        assert marker == 1 and 0 <= size <= end - offset
        return size

    def entity_proxy(*, full_id=False):
        version, present = take('HB')
        assert version == 1 and present in (0, 1)
        if not present:
            return None
        identity = take('16sI')
        return identity if full_id else identity[0]

    magic, version, strings = take('IBI')
    assert (magic, version) == (0xdeadbeef, 1)
    table = []
    for _ in range(strings):
        length, = take('H')
        table.append(take(f'{length}s')[0])
    assert offset == len(data)
    offset = 14 + 51
    grid_paths = set()
    for _ in range(count()):
        for _ in range(count()):
            for _ in range(count()):
                entity_proxy()
            grid_paths.update(entity_proxy() for _ in range(count()))
    assert offset + 24 == 14 + cache['grid']['inspected_body_bytes']
    assert None not in grid_paths

    offset = start = end - cache['circle_clusters']['remaining_graph_bytes']
    results = [take('I')[0] for _ in range(count())]
    size = count()
    assert size == len(results) == cache['list_counts']['gCNavPath_PS']
    paths = set()
    indices = Counter()
    sums = {field: [0, 0, 0] for field in INTERSECTIONS}
    for _ in range(size):
        version, present, class_index = take('HBH')
        assert (version, present) == (1, 1) and table[class_index] == b'gCNavPath_PS'
        path, metadata = entity_proxy(full_id=True)
        assert path not in paths
        paths.add(path)
        indices[str(take('I')[0])] += 1
        if offsets is not None:
            offsets[path, metadata] = offset
        vectors = []
        for field in INTERSECTIONS:
            words = take('3I')
            vectors.append(words)
            for lane, bits in enumerate(words):
                sums[field][lane] += bits
        if records is not None:
            records[path, metadata] = (vectors[:3], vectors[3:])
    assert offset <= end
    return dict(
        inspected_bytes_after_circle_clusters=offset - start, remaining_graph_bytes=end - offset,
        paths=size, unique_path_ids=len(paths), grid_paths_only=len(grid_paths - paths),
        topology_paths_only=len(paths - grid_paths), net_indices=indices,
        cached_test_results=Counter(str(result) for result in results), cached_vector_bits=sums,
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--evidence', type=Path, required=True)
    args = parser.parse_args()
    folder = args.evidence
    raw = (folder / 'owners-path-topology.json').read_bytes()
    assert raw == (folder / 'owners-path-topology-repeat.json').read_bytes()
    report = json.loads(raw)
    assert report['files'] == 3092 and report['reference_gaps'] == report['registry_gaps'] == 0
    runpy.run_path(str(HERE / 'check-navigation-grid.py'))['check_caches'](report)
    expected = {'Testlevel': (16, 4, 1738, 25574), 'World': (1188, 42, 128314, 778644)}
    changed = {'Testlevel': (15, [10, 13, 13, 13, 12, 15], 0.000244140625),
               'World': (1177, [733, 742, 747, 890, 891, 882], 495.9605255126953)}
    worlds = {}
    for cache in report['caches']:
        world = cache['path'].rsplit('_', 1)[1].removesuffix('.xnav')
        data = (folder / f'{world}.xnav').read_bytes()
        topology = cache['path_topology']
        summary = inspect_archive(data, cache)
        assert all(topology[k] == v for k, v in summary.items()), world
        shape = (summary['paths'], len(summary['net_indices']), summary['inspected_bytes_after_circle_clusters'],
                 summary['remaining_graph_bytes'])
        assert shape == expected[world]
        assert summary['grid_paths_only'] == summary['topology_paths_only'] == 0
        assert summary['cached_test_results'] == {'0': summary['paths']}
        assert topology['owner_resolutions'] == {'selected world path': summary['paths']}
        assert topology['intersections'].keys() == set(INTERSECTIONS)
        for comparison in topology['intersections'].values():
            assert sum(comparison[k] for k in ('bit_identical', 'numerically_equal_only', 'different_values')) == summary['paths']
            assert comparison['numerically_equal_only'] == 0
        path_count, difference_counts, max_delta = changed[world]
        observed = [topology['intersections'][name]['different_values'] for name in INTERSECTIONS]
        assert observed == difference_counts and topology['paths_with_intersection_changes'] == path_count
        assert max(c['max_component_delta_cm'] for c in topology['intersections'].values()) == max_delta
        if world == 'World':
            assert topology['authored_test_results'] == {'0': 1186, '1': 2}
            assert topology['authored_test_result_changes'] == [
                'data/common/projects/world/outdoor/gyrger_island/gyrger_island_nav.lrent#23 Nav_Path_Low: 1 -> 0',
                'data/common/projects/world/outdoor/dungeons/dungeon_gyrger/dungeon_gyrger_nav.lrent#32 Nav_Path_High: 1 -> 0',
            ]
        else:
            assert topology['authored_test_results'] == {'0': 16}
            assert not topology['authored_test_result_changes']
        worlds[world] = dict(sha256=hashlib.sha256(data).hexdigest(), **topology)
    assert worlds.keys() == expected.keys()
    result = dict(spans=check_native(args.game), report_sha256=hashlib.sha256(raw).hexdigest(), caches=worlds)
    (folder / 'verification.json').write_text(json.dumps(result, indent=2, sort_keys=True) + '\n', encoding='utf-8')
    print('Verified 1204 paths and 7224 intersection vectors across two XNAV caches')


if __name__ == '__main__':
    main()
