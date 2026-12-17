"""Verify Rev.2045 NavPath endpoint samples, candidate membership and height gates."""

import argparse
from collections import Counter
import ctypes as c
import hashlib
import json
from pathlib import Path
import runpy
import struct
import uuid


HERE = Path(__file__).resolve().parent
SPANS = {
    'Game.dll': (
        (0x91ccf0, 0x91d119, 'a5989a732269d1534b8771ca5cdb819faec8a7ee265a37f979522e84af9f2626'),
        (0x91d810, 0x91d8f4, '7667fc83649d59b458b7334b957775f1f3a7850980d7b4b282461f7d04ff44fa'),
        (0x9046c0, 0x90480f, '8474afa1906fb01275ce4ba56e4703a3883a86e76be6ce92ac43032579b89352'),
        (0x91d58f, 0x91d5d3, 'e9027f86644c00e88e10093c16e4c702fa593567596ea0bc9e5943d573daa173'),
        (0x90e140, 0x90e30d, '018f42822ed94f3b5ba31e71c187d33ffa0daf80ba8abd477e5edd1b6959e5f2'),
        (0x93a340, 0x93a352, '4f3d78594d06efbb82c0a77ea199c1793ca703bd002cd29dab5b2470966d445a'),
    ),
    'SharedBase.dll': (
        (0x22e30, 0x23018, '4fefb24435d21c94d91cde79a5410953562597d4e08174d5130881e1fe25b5bd'),
        (0x23450, 0x234a9, 'd8196b0b9425436c956f8dd7e8e2eaa58e0b83c726e50fceed5001e0676715dd'),
        (0x24140, 0x2417f, 'd3765e5623b9d05ba45312e4fb3159120acd40c339489a554f935d08bc5ba485'),
    ),
}
HEIGHT_SPANS = {
    'Game.dll': (
        (0x937a00, 0x937a82, '23aa2b762f031a3a819994f8f7d2dc48406c1bbc14e5580a0f0c2893e7e81ade'),
        (0x937ab0, 0x937beb, 'fc7946bf88cb33b30436f4e7f7573e1c7bb128c6b99b725f26cf6df410e8a347'),
        (0x937c00, 0x937cc8, '96e48e920b8da1b8632cf8fdc20191809ac08e3095501fcf8b24c228b875b71f'),
        (0x93a2a0, 0x93a2e1, '66ef27ea4bf86ae29155c91aac925ff7b09dccdb2928f056555a146ceaa32260'),
        (0x93a2f0, 0x93a335, '66c5912a675f9e98ed0b6532cbf25b9cafd606aca56f62bcb564417894b48530'),
        (0x93a980, 0x93aa5b, '870319cd72364b3e8c3bea83e504308195dca217480a6bcfc9d92c8af6a2c921'),
        (0x93ab10, 0x93afd2, '6e752fa307f9c1394bbb844bf932bfc99f555ce3465d470e11902fb6d7111390'),
        (0x8ff821, 0x8ff91b, '479f54912b2e08cf8eb95aaf7c5e05b89610f5e1d79320e5073da5938b9d6f65'),
        (0x499dc0, 0x499dc5, '10aec37038105b08ff244816cceb3050bdbb1c210be88f6fd926e39d016cd4a8'),
        (0x4a7ed0, 0x4a7f20, 'a3bb93bd8979d2e2dbc35b1ec604fda613bad96b3bccea25e629d9c6008ff472'),
    ),
}


def native_replay(methods, game):
    math = methods['SharedMath'](game.resolve())
    point = math.point
    f32 = methods['f32']
    normalize = getattr(math.shared, '?NormalizeSafe@bCVector@@QEAAAEBV1@XZ')
    cross = getattr(math.shared, '?SetCrossProduct@bCVector@@QEAAXAEBV1@0@Z')
    scale = getattr(math.shared, '?GetScaled@bCVector@@QEBA?AV1@M@Z')
    add = getattr(math.shared, '?GetTranslated@bCVector@@QEBA?AV1@AEBV1@@Z')
    normalize.argtypes, normalize.restype = [c.c_void_p], c.c_void_p
    cross.argtypes, cross.restype = [c.c_void_p] * 3, None
    scale.argtypes, scale.restype = [c.c_void_p, c.c_void_p, c.c_float], c.c_void_p
    add.argtypes, add.restype = [c.c_void_p] * 3, c.c_void_p
    up = point(0, 0x3f800000, 0)

    def samples(endpoint):
        case = endpoint['samples']
        center, adjacent = [point(*math.project(p, endpoint['matrix_bits']))
                            for p in case['local_pair_bits']]
        delta, normal, offset, plus, minus = [point() for _ in range(5)]
        math.subtract(center, delta, adjacent)
        normalize(delta)
        cross(normal, up, delta)
        normalize(normal)
        scale(normal, offset, f32(case['radius_bits']))
        add(center, plus, offset)
        math.subtract(center, minus, offset)
        return [list(center), list(plus), list(minus)]

    math.check_isolated()
    return samples


def read_grid(data, cache, methods, *, details=None):
    offset = 14 + 51
    f32, bits = methods['f32'], methods['f32_bits']

    def take(fmt):
        nonlocal offset
        values = struct.unpack_from('<' + fmt, data, offset)
        offset += struct.calcsize('<' + fmt)
        return values

    def count():
        marker, size = take('Bi')
        assert marker == 1 and size >= 0
        return size

    def ids():
        result = set()
        for _ in range(count()):
            assert take('HB') == (1, 1)
            result.add(take('16sI'))
        return result

    def zone_candidates():
        return ids(), ids()

    grid = [[zone_candidates() for _ in range(count())] for _ in range(count())]
    min_x, _, min_z, _, width_x, width_z = take('6f')
    assert offset == 14 + cache['grid']['inspected_body_bytes']

    def index(lane, origin, width, size):
        delta = f32(bits(f32(lane) - origin))
        scaled = f32(bits(delta / width))
        return min(int(scaled), size - 1) if 0 <= scaled < 2147483648 else 0

    def candidates(position):
        x, _, z = position
        col = grid[index(x, min_x, width_x, len(grid))]
        return col[index(z, min_z, width_z, len(col))][0]

    if details is not None:
        details.update(cells=grid, origins=(min_x, min_z), widths=(width_x, width_z))
    return candidates


def classify_height(y, lower, upper, flags):
    index = 1 if y > upper else 2 if y < lower else 0
    return [index == 0, flags[index]]


def verify_heights(data, math, f32, bits):
    def rounded(value):
        return f32(bits(value))

    vertices = segment_probes = 0
    for path in data.values():
        points, matrix = path['local_point_bits'], path['matrix_bits']
        heights = [math.project(point, matrix)[1] for point in points]
        assert heights == path['vertex_height_bits']
        values = list(map(f32, heights))
        total = values[0]
        for height in values[1:]:
            total = rounded(total + height)
        mean = rounded(total / len(values))
        top, bottom = map(rounded, path['settings']['tolerances'])
        upper = rounded(rounded(rounded(max(values) - mean) + mean) + top)
        lower = rounded(rounded(mean - rounded(mean - min(values))) - bottom)
        assert [bits(lower), bits(upper)] == path['band_bits']

        flags = path['settings']['flags']
        for a, b, probes in zip(points[:-1], points[1:], path['segment_probes'], strict=True):
            local_y = [f32(point[1]) for point in (a, b)]
            lower = rounded(min(local_y) - bottom)
            upper = rounded(max(local_y) + top)
            samples = [rounded(min(lower, upper) - 1.), lower, upper,
                       rounded(max(lower, upper) + 1.)]
            decisions = []
            for y in samples:
                inside, priority = classify_height(y, lower, upper, flags)
                decisions.append(inside or priority or flags[0])
            assert decisions == probes
            segment_probes += len(samples)
        vertices += len(heights)
    return vertices, segment_probes


def verify_height_profiles(data, frames, game, methods):
    heights = data['heights']
    assert len(heights) == sum(count for frame, count in frames.items() if frame.startswith('layer/'))
    profiles = data['authored_height_profiles']
    unlimited = '[43160000, 42c80000]/[false, false, false, true]'
    limited = '[43160000, 42c80000]/[false, false, false, false]'
    assert profiles == {
        'layer/v42': {unlimited: 16},
        'layer/v43': {unlimited: 435, limited: 754},
        'template/v42': {unlimited: 1, limited: 1},
        'template/v43': {unlimited: 1, limited: 1},
    }
    vertices, segment_probes = verify_heights(
        heights, methods['SharedMath'](game.resolve()), methods['f32'], methods['f32_bits'])
    assert (vertices, segment_probes) == (2742, 6148)
    return dict(authored_height_profiles=profiles, vertex_projections=vertices,
                segment_height_probes=segment_probes)


def verify_graph_heights(endpoints, heights, nodes, positions, f32):
    cases = Counter()
    for endpoint in endpoints:
        at = endpoint['graph_index']
        path_id, extra = nodes[at][1]
        key = endpoint['height_key']
        guid, metadata = key.split(' / ')
        assert (uuid.UUID(guid).bytes_le, int(metadata)) == (path_id, extra)
        path = heights[key]
        assert endpoint['matrix_bits'] == path['matrix_bits']
        y = positions[at][1]
        assert endpoint['graph_height_bits'] == y
        lower, upper = map(f32, path['band_bits'])
        classification = classify_height(f32(y), lower, upper, path['settings']['flags'])
        assert endpoint['graph_height_flags'] == classification
        cases['/'.join(str(value).lower() for value in classification)] += 1
    assert cases == {'true/false': len(nodes)}
    return cases


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--evidence', type=Path, required=True)
    parser.add_argument('--require-heights', action='store_true')
    args = parser.parse_args()
    folder = args.evidence
    raw = (folder / 'owners-1.json').read_bytes()
    assert raw == (folder / 'owners-2.json').read_bytes()
    report = json.loads(raw)
    assert report['files'] == 3092 and report['reference_gaps'] == report['registry_gaps'] == 0
    runpy.run_path(str(HERE / 'check-navigation-grid.py'))['check_caches'](report)
    data = report['nav_path_geometry']
    has_heights = 'heights' in data
    assert not args.require_heights or has_heights
    frames = {frame: sum(shapes.values()) for frame, shapes in data['authored_shapes'].items()}
    assert sum(frames.values()) == 1209
    changes = ('Point', 'Radius', 'paired resize', 'unpaired resize',
               'ZoneAEntityProxy', 'ZoneBEntityProxy', 'ZoneAIntersectionCenter',
               'ZoneBIntersectionCenter')
    if has_heights:
        changes += ('TopToleranz', 'BottomToleranz', 'LinkInnerArea',
                    'LinkInnerTopArea', 'LinkInnerBottomArea', 'UnlimitedHeight')
    if any('authored_intersections' in endpoint
           for cache in data['caches'].values() for endpoint in cache['endpoints']):
        changes += ('ZoneAIntersectionMargin1', 'ZoneAIntersectionMargin2',
                    'ZoneBIntersectionMargin1', 'ZoneBIntersectionMargin2')
    expected_refusals = {f'{frame}/{change}' for frame in frames for change in changes}
    assert set(data['refusals']) == expected_refusals
    expected_reasons = {
        'layer/v42': 'NavPath target flag requires the existing v43 field',
        'layer/v43': 'NavPath replacement may change only OnlyPlayerAsTarget',
        'template/v42': 'NavPath target flag needs an existing mounted layer owner and project snapshot',
        'template/v43': 'NavPath target flag needs an existing mounted layer owner and project snapshot',
    }
    for label, sample in data['refusals'].items():
        assert sample.endswith(expected_reasons[label.rsplit('/', 1)[0]])

    methods = runpy.run_path(str(HERE / 'check-navigation-area-graph-inputs.py'))
    spans = methods['check_code'](args.game, SPANS)
    samples = native_replay(methods, args.game)
    height_evidence = {}
    if has_heights:
        spans.extend(methods['check_code'](args.game, HEIGHT_SPANS))
        height_evidence = verify_height_profiles(data, frames, args.game, methods)
    read_graph = runpy.run_path(str(HERE / 'check-navigation-area-graph.py'))['scan_archive']
    worlds = {}
    for cache in report['caches']:
        path = cache['path']
        world = path.rsplit('_', 1)[1].removesuffix('.xnav')
        archive = (folder / f'{world}.xnav').read_bytes()
        positions = []
        summary, nodes = read_graph(
            archive, cache['helper_test_results']['remaining_graph_bytes'], positions=positions)
        candidates = read_grid(archive, cache, methods)
        stored = data['caches'][path]
        endpoints = stored['endpoints']
        assert len(endpoints) == summary['nodes'] == cache['area_graph']['nodes']
        assert sorted(endpoint['graph_index'] for endpoint in endpoints) == list(range(len(nodes)))
        patterns = Counter()
        for endpoint in endpoints:
            at = endpoint['graph_index']
            sample_positions = samples(endpoint)
            assert sample_positions == endpoint['samples']['world_positions_bits'], (world, at)
            observed = [nodes[at][0] in candidates(position) for position in sample_positions]
            assert observed == endpoint['zone_in_cell'], (world, at)
            patterns[''.join('1' if match else '0' for match in observed)] += 1
        assert patterns == stored['zone_candidate_patterns']
        assert sum(stored['authored_bindings'].values()) == len(nodes)
        worlds[world] = dict(archive_sha256=hashlib.sha256(archive).hexdigest(),
                             verified_sample_positions=len(nodes) * 3,
                             **{key: value for key, value in stored.items() if key != 'endpoints'})
        if has_heights:
            worlds[world]['graph_height_cases'] = verify_graph_heights(
                endpoints, data['heights'], nodes, positions, methods['f32'])
    assert set(worlds) == {'Testlevel', 'World'}
    checked = sum(item['verified_sample_positions'] for item in worlds.values())
    assert checked == 7224
    evidence = dict(native=spans, report_sha256=hashlib.sha256(raw).hexdigest(),
                    worlds=worlds, frames=frames, refusals=data['refusals'], **height_evidence)
    (folder / 'verification.json').write_text(json.dumps(evidence, indent=2) + '\n', encoding='utf-8')
    print(f'NavPath: {checked} native sample positions and grid comparisons, {len(expected_refusals)} refusals')
    if has_heights:
        print(f'NavPath height: {height_evidence["vertex_projections"]} vertices, '
              f'{height_evidence["segment_height_probes"]} local probes and {checked // 3} graph nodes')


if __name__ == '__main__':
    main()
