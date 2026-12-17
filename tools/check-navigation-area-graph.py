"""Check terminal XNAV graph arrays against native code and both extracted archives."""

import argparse
from collections import Counter
import hashlib
import json
import math
from pathlib import Path
import runpy
import struct


HERE = Path(__file__).resolve().parent
SPANS = {
    'Game.dll': (
        (0x90b097, 0x90b234, '18680dab69f89c394e353aa07f1028f203e74245e8797f26ce08c6577c2809d2'),
        (0x90d1e4, 0x90d40a, 'feb15bf2cd036d7bef0c20daa8f8568eae51d3436495652a669e2edb6837dda7'),
        (0x906229, 0x9066c1, 'e96cbca14d13e9cde5c421f0ae190c4aaa37bdfa04afa008ce92c7315d867ca5'),
        (0x906a40, 0x906b4d, '6ec5a5226a03af9aeb9c0e86bf7b8fce050e33ec656ae3d6a7649b3350d285b4'),
        (0x93a8d0, 0x93a96b, 'cd10e4e5f4f9504e7d51c38dd82d1f38e678e9d554a877343047a23c76e6ad0a'),
    ),
    'Engine.dll': (
        (0x6b32f0, 0x6b339c, '00dc70e1431353b174bd935d5ef794a0eb2eb9b130fa2fe19496b06c964dbd8f'),
        (0x6b33b0, 0x6b3482, 'bc2e4ea25936360b534941d03b524392e5c1fc61bc7725c82d7884b24c994426'),
    ),
}
EXPECTED = {
    'Testlevel': (20, 16, 32, 52, 32, 1, 4839),
    'World': (1089, 1188, 2376, 5612, 2376, 4, 365745),
}
CLASSES = (b'gCNavZone_PS', b'gCNavPath_PS')
KINDS = ('zone', 'path')


def inspect_archive(data, remaining_after_helpers):
    return scan_archive(data, remaining_after_helpers)[0]


def scan_archive(data, remaining_after_helpers, *, positions=None, path_nodes=None, offsets=None):
    assert data.startswith(b'GENOMFLE')
    body_end, = struct.unpack_from('<I', data, 10)
    offset = body_end

    def take(fmt):
        nonlocal offset
        values = struct.unpack_from('<' + fmt, data, offset)
        offset += struct.calcsize('<' + fmt)
        return values

    magic, version, string_count = take('IBI')
    assert (magic, version) == (0xdeadbeef, 1)
    strings = []
    for _ in range(string_count):
        length, = take('H')
        strings.append(take(f'{length}s')[0])
    assert offset == len(data)

    def count(minimum_size):
        marker, length = take('Bi')
        assert marker == 1 and 0 <= length <= (body_end - offset) // minimum_size
        return length

    def proxy():
        version, has_class, index = take('HBH')
        assert (version, has_class) == (1, 1)
        version, has_entity, guid, extra = take('HB16sI')
        assert (version, has_entity) == (1, 1)
        return strings[index], (guid, extra)

    offset = body_end - remaining_after_helpers
    areas = count(12)
    owners = {}
    incidence_counts = Counter()
    for _ in range(areas):
        cls, entity = proxy()
        flag, = take('B')
        assert flag in (0, 1) and cls == CLASSES[flag]
        size = count(4)
        assert (flag, entity) not in owners
        owners[flag, entity] = take(f'{size}I')
        if flag and path_nodes is not None:
            path_nodes[entity] = owners[flag, entity]
        incidence_counts[f'{KINDS[flag]}/{size}'] += 1

    node_count = count(24)
    endpoints = []
    position_sums = [0, 0, 0]
    for _ in range(node_count):
        if offsets is not None:
            offsets['positions'].append(offset)
        words = take('3I')
        if positions is not None:
            positions.append(words)
        zone_class, zone = proxy()
        path_class, path = proxy()
        assert (zone_class, path_class) == CLASSES
        endpoints.append((zone, path))
        for lane, word in enumerate(words):
            assert math.isfinite(struct.unpack('<f', struct.pack('<I', word))[0])
            position_sums[lane] += word
    incidence = Counter()
    for (flag, owner), nodes in owners.items():
        for node in nodes:
            assert node < node_count and endpoints[node][flag] == owner
            incidence[flag, node] += 1
    assert len(incidence) == 2 * node_count and set(incidence.values()) == {1}

    assert count(5) == node_count
    edge_counts = Counter()
    padding_counts = Counter()
    cost_bits_sum = 0
    edges = {}
    for source in range(node_count):
        for _ in range(count(12)):
            edge_offset = offset
            cost_bits, flag, padding, target = take('IB3sI')
            cost, = struct.unpack('<f', struct.pack('<I', cost_bits))
            assert math.isfinite(cost) and cost >= 0
            assert flag in (0, 1) and target < node_count and source != target
            assert endpoints[source][flag] == endpoints[target][flag]
            assert (source, target, flag) not in edges
            edges[source, target, flag] = cost_bits
            if offsets is not None:
                offsets['edges'][source, target, flag] = edge_offset
            edge_counts[KINDS[flag]] += 1
            padding_counts[padding.hex()] += 1
            cost_bits_sum += cost_bits
    assert all(edges.get((target, source, flag)) == cost
               for (source, target, flag), cost in edges.items())
    assert offset == body_end
    summary = dict(areas=areas, nodes=node_count,
                area_classes=Counter(KINDS[flag] for flag, _ in owners),
                incidence_counts=incidence_counts, matching_incidence=dict.fromkeys(KINDS, node_count),
                edge_counts=edge_counts, edge_padding=padding_counts, edge_cost_bits_sum=cost_bits_sum,
                position_bits_sum=position_sums, duplicated_zone_path_pairs=node_count - len(set(endpoints)),
                remaining_graph_bytes=body_end - offset)
    return summary, endpoints


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--evidence', type=Path, required=True)
    args = parser.parse_args()
    folder = args.evidence
    raw = (folder / 'owners-area-graph.json').read_bytes()
    assert raw == (folder / 'owners-area-graph-repeat.json').read_bytes()
    report = json.loads(raw)
    assert report['files'] == 3092 and report['reference_gaps'] == report['registry_gaps'] == 0
    runpy.run_path(str(HERE / 'check-navigation-grid.py'))['check_caches'](report)
    paths = runpy.run_path(str(HERE / 'check-navigation-path-topology.py'))['inspect_archive']
    interactions = runpy.run_path(str(HERE / 'check-navigation-interaction-bindings.py'))
    helpers = runpy.run_path(str(HERE / 'check-navigation-helper-test-results.py'))['inspect_archive']
    worlds = {}
    for cache in report['caches']:
        world = cache['path'].rsplit('_', 1)[1].removesuffix('.xnav')
        data = (folder / f'{world}.xnav').read_bytes()
        path_tail = paths(data, cache)['remaining_graph_bytes']
        interaction_tail = interactions['inspect_archive'](data, path_tail)['remaining_graph_bytes']
        graph_length = helpers(data, interaction_tail)['remaining_graph_bytes']
        assert graph_length == cache['helper_test_results']['remaining_graph_bytes']
        summary = inspect_archive(data, graph_length)
        graph = cache['area_graph']
        assert all(graph[k] == value for k, value in summary.items())
        zones, paths_count, nodes, zone_edges, path_edges, duplicate_pairs, length = EXPECTED[world]
        assert graph_length == length and summary['nodes'] == nodes
        assert summary['area_classes'] == {'zone': zones, 'path': paths_count}
        assert summary['edge_counts'] == {'zone': zone_edges, 'path': path_edges}
        assert summary['edge_padding'] == {'ffce00': zone_edges + path_edges}
        assert summary['duplicated_zone_path_pairs'] == duplicate_pairs
        assert graph['owners'] == {'zone/selected world': zones, 'path/selected world': paths_count}
        assert not graph['grid_only_areas']
        assert all(graph[key] == 0 for key in (
            'graph_only_areas', 'mismatched_incidence', 'node_incidence_gaps',
            'edges_with_other_area', 'edges_without_exact_reverse', 'self_edges',
            'duplicate_edges', 'nonfinite_nodes', 'invalid_costs',
        ))
        worlds[world] = dict(sha256=hashlib.sha256(data).hexdigest(), **graph)
    assert worlds.keys() == EXPECTED.keys()
    result = dict(spans=interactions['check_native'](args.game, SPANS),
                  report_sha256=hashlib.sha256(raw).hexdigest(), caches=worlds)
    (folder / 'verification.json').write_text(json.dumps(result, indent=2, sort_keys=True) + '\n', encoding='utf-8')
    print('Verified 2408 transition nodes and 8072 directed edges across both XNAV caches')


if __name__ == '__main__':
    main()
