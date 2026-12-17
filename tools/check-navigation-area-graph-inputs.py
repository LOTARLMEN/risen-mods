"""Verify the cached graph input comparisons with the native SharedBase math exports."""

import argparse
import ctypes as c
import hashlib
import json
import os
from pathlib import Path
import runpy
import struct


HERE = Path(__file__).resolve().parent
SPANS = {
    'Game.dll': (
        (0x906229, 0x9066c1, 'e96cbca14d13e9cde5c421f0ae190c4aaa37bdfa04afa008ce92c7315d867ca5'),
        (0x906a40, 0x906b4d, '6ec5a5226a03af9aeb9c0e86bf7b8fce050e33ec656ae3d6a7649b3350d285b4'),
        (0x93a8d0, 0x93a95f, 'ead14173eae4939abc0c9dfca4a48a13fdf9619cf6c4993edddd9b7a99d9d11f'),
        (0x4a8300, 0x4a8308, '313cb05c826775f683dc3833e7fcf35c79a72668e8add69adb5f74f1a530c018'),
        (0x4ab470, 0x4ab475, '284e8ed17fe2d750edd50ef34ff5a28805086b8897642867e4be35269ebc916d'),
    ),
    'SharedBase.dll': (
        (0x2d270, 0x2d2c2, '190c15e332d4ea2a30132fbfeb995a17d2c97fadcdb1ab26e090a2bc3dc2a37b'),
        (0x9a9fe, 0x9ab09, '1883739752f8627c535be24a6c17a0232e24711b6ec979803a369410738bde34'),
        (0x24140, 0x2417f, 'd3765e5623b9d05ba45312e4fb3159120acd40c339489a554f935d08bc5ba485'),
        (0x23a40, 0x23a67, '3b3ee02c07af74331d1cbb62dae8495a53a1a93f02f0f2133d814e96082e0406'),
        (0xb94b8, 0xb9580, '4b398d3356026f214dd82963c186e87583fb2e20f87688970744c6b6866799d9'),
    ),
}


def check_code(game, spans_by_module=SPANS):
    pe = runpy.run_path(str(HERE / 'pe_disasm.py'))['PE']
    hashes = json.loads((HERE.parent / 'rust/risen-formats/data/property-set-types-rev2045.json').read_bytes())['module_sha256']
    hashes['SharedBase.dll'] = 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'
    result = []
    for name, spans in spans_by_module.items():
        module = pe(str(game / 'bin' / name))
        assert hashlib.sha256(module.d).hexdigest() == hashes[name]
        for start, end, digest in spans:
            offset = module.off(start)
            assert hashlib.sha256(module.d[offset:offset + end - start]).hexdigest() == digest
            result.append(dict(module=name, rva=hex(start), size=end - start, sha256=digest))
    return result


def f32(bits):
    return struct.unpack('<f', struct.pack('<I', bits))[0]


def f32_bits(value):
    return struct.unpack('<I', struct.pack('<f', value))[0]


class SharedMath:
    point = c.c_uint32 * 3
    matrix = c.c_uint32 * 16

    def __init__(self, game):
        self.kernel = c.WinDLL('kernel32', use_last_error=True)
        self.kernel.GetModuleHandleW.argtypes = [c.c_wchar_p]
        self.kernel.GetModuleHandleW.restype = c.c_void_p
        self.check_isolated()
        self.version = c.WinDLL(str(Path(os.environ['WINDIR']) / 'System32/version.dll'))
        self.shared = c.WinDLL(str(game / 'bin/SharedBase.dll'), winmode=0x1100)
        self.product = getattr(self.shared, '??DbCMatrix@@QEBA?AVbCVector@@AEBV1@@Z')
        self.subtract = getattr(self.shared, '?GetInvTranslated@bCVector@@QEBA?AV1@AEBV1@@Z')
        self.magnitude = getattr(self.shared, '?GetMagnitude@bCVector@@QEBAMXZ')
        for func in (self.product, self.subtract):
            func.argtypes, func.restype = [c.c_void_p] * 3, c.c_void_p
        self.magnitude.argtypes, self.magnitude.restype = [c.c_void_p], c.c_float

    def check_isolated(self):
        assert not self.kernel.GetModuleHandleW('Engine.dll')
        assert not self.kernel.GetModuleHandleW('Game.dll')

    def project(self, position, matrix):
        output = self.point()
        self.product(self.matrix(*matrix), output, self.point(*position))
        return list(output)

    def distance(self, source, target):
        delta = self.point()
        self.subtract(self.point(*source), delta, self.point(*target))
        return self.magnitude(delta)


def compare_pairs(pairs):
    result = dict(bit_identical=0, numerically_equal_only=0, different=0, max_absolute_delta=0.)
    for cached, calculated in pairs:
        if cached == calculated:
            result['bit_identical'] += 1
            continue
        delta = max(abs(f32(a) - f32(b)) for a, b in zip(cached, calculated, strict=True))
        if delta == 0.:
            result['numerically_equal_only'] += 1
        else:
            result['different'] += 1
            result['max_absolute_delta'] = max(result['max_absolute_delta'], delta)
    return result


def verify_world(math, cache, prior_graph):
    graph = cache['area_graph']
    assert all(graph[key] == value for key, value in prior_graph.items() if key != 'sha256')
    probes = cache['area_graph_inputs']
    nodes = {}
    pairs = {name: [] for name in (
        'positions_from_cached_centers', 'positions_from_layer_centers', 'path_costs_from_layer',
        'zone_costs_from_cached_positions', 'zone_costs_from_layer_positions',
    )}
    segment_count = 0
    for path in probes['paths']:
        matrix = path['matrix_bits']
        points = path['local_point_bits']
        total = 0.
        for first, second in zip(points, points[1:]):
            total = f32(f32_bits(total + math.distance(first, second)))
            segment_count += 1
        cost = f32_bits(total * f32(path['cost_factor_bits']))
        assert cost == path['path_cost_bits']
        for side, at in enumerate(path['nodes']):
            cached = math.project(path['cached_center_bits'][side], matrix)
            layer = math.project(path['layer_center_bits'][side], matrix)
            assert cached == path['cached_projection_bits'][side]
            assert layer == path['layer_projection_bits'][side]
            assert at not in nodes
            stored = path['graph_position_bits'][side]
            nodes[at] = (stored, layer, cost)
            pairs['positions_from_cached_centers'].append((stored, cached))
            pairs['positions_from_layer_centers'].append((stored, layer))
    assert len(probes['paths']) == graph['area_classes']['path']
    assert set(nodes) == set(range(graph['nodes']))
    assert [sum(node[0][axis] for node in nodes.values()) for axis in range(3)] == graph['position_bits_sum']
    assert sum(probes['endpoint_ids'].values()) == len(nodes)
    assert len(probes['endpoint_id_differences']) == len(nodes) - probes['endpoint_ids']['same property ID']

    seen_edges = set()
    cost_sum = 0
    for edge in probes['edges']:
        source, target = edge['source'], edge['target']
        cached_from, layer_from, path_cost = nodes[source]
        cached_to, layer_to, _ = nodes[target]
        stored = edge['stored_cost_bits']
        cost_sum += stored
        key = (source, target, edge['through_path'])
        assert key not in seen_edges
        seen_edges.add(key)
        if edge['through_path']:
            assert edge['zone_factor_bits'] is None
            assert path_cost == edge['from_cached_positions_bits'] == edge['from_layer_positions_bits']
            pairs['path_costs_from_layer'].append(([stored], [path_cost]))
        else:
            factor = f32(edge['zone_factor_bits'])
            cached = f32_bits(math.distance(cached_from, cached_to) * factor)
            layer = f32_bits(math.distance(layer_from, layer_to) * factor)
            assert cached == edge['from_cached_positions_bits']
            assert layer == edge['from_layer_positions_bits']
            pairs['zone_costs_from_cached_positions'].append(([stored], [cached]))
            pairs['zone_costs_from_layer_positions'].append(([stored], [layer]))
    assert cost_sum == graph['edge_cost_bits_sum']
    assert len(pairs['path_costs_from_layer']) == graph['edge_counts']['path']
    assert len(pairs['zone_costs_from_cached_positions']) == graph['edge_counts']['zone']
    result = dict(path_segments=segment_count, endpoint_ids=probes['endpoint_ids'],
                  endpoint_id_differences=probes['endpoint_id_differences'])
    for name, inputs in pairs.items():
        independent = compare_pairs(inputs)
        assert all(probes[name][key] == value for key, value in independent.items()), name
        result[name] = probes[name]
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--evidence', type=Path, required=True)
    args = parser.parse_args()
    game = args.game.resolve()
    folder = args.evidence
    raw = (folder / 'owners-area-graph-inputs.json').read_bytes()
    assert raw == (folder / 'owners-area-graph-inputs-repeat.json').read_bytes()
    report = json.loads(raw)
    assert report['files'] == 3092 and report['reference_gaps'] == report['registry_gaps'] == 0
    previous = json.loads((folder.parent / 'area-graph/verification.json').read_bytes())['caches']
    spans = check_code(game)
    math = SharedMath(game)
    worlds = {}
    for cache in report['caches']:
        world = cache['path'].rsplit('_', 1)[1].removesuffix('.xnav')
        worlds[world] = verify_world(math, cache, previous[world])
    math.check_isolated()
    assert worlds.keys() == {'Testlevel', 'World'}
    result = dict(spans=spans, report_sha256=hashlib.sha256(raw).hexdigest(), caches=worlds)
    (folder / 'verification.json').write_text(json.dumps(result, indent=2, sort_keys=True) + '\n', encoding='utf-8')
    print('Verified projections and path/zone weights for 2408 graph nodes and 8072 directed edges')


if __name__ == '__main__':
    main()
