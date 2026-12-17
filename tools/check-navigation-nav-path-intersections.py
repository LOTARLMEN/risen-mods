"""Check cached NavPath intersections against the current compiler stretches."""

import argparse
from bisect import bisect_left, bisect_right
from collections import Counter
import ctypes as c
import hashlib
import json
from pathlib import Path
import runpy
from typing import NamedTuple
import uuid


HERE = Path(__file__).resolve().parent
SPANS = {
    'Game.dll': (
        (0x90e140, 0x90ee8b, 'b6a020099aa8d728d1b14ba84279fe603b706e8af8cdb15a00da87de35bf928d'),
        (0x906c90, 0x906e44, '11dcd50ef7fe0dddd91a4293ae5122269347f9c899ef499f113ad5ff5d7809a5'),
        (0x93fd60, 0x94073a, '1da525da09e1b5cb8fb4a18e31d05dc127a4097c31bfab664c65860bd0b6bccd'),
        (0xf631a4, 0xf631a8, 'fb360f7241a770dc32cade9a1d1273c92b13bd4959b1c130931312b7fe95e63f'),
        (0xf63238, 0xf6323c, 'e00e5eb9444182f352323374ef4e08ebcb784725fdd4fd612d7730540b3e0c8c'),
        (0xf63260, 0xf63264, 'c0e336a5f371ef22cd534e094269f2c1a9635cd080b71ffa671086832d3b60b7'),
    ),
    'SharedBase.dll': (
        (0x2dad0, 0x2daf5, 'c1ed0740bee8ff57b259639b2ddbb4684578bc7d3b4c2d9b508655f3b17af6a5'),
    ),
}
FIELDS = ('center', 'margin1', 'margin2')


class Stretch(NamedTuple):
    local_start: list
    local_direction: list
    cap: float
    world_start: list
    world_end: list


class CompilerMath:
    def __init__(self, game, methods):
        self.shared = methods['SharedMath'](game.resolve())
        self.float = methods['f32']
        self.bits = methods['f32_bits']
        pointer = c.c_void_p
        self.normalize = self.bind('?NormalizeSafe@bCVector@@QEAAAEBV1@XZ',
                                   [pointer], pointer)
        self.cross = self.bind('?SetCrossProduct@bCVector@@QEAAXAEBV1@0@Z',
                               [pointer] * 3, None)
        self.scale = self.bind('?GetScaled@bCVector@@QEBA?AV1@M@Z',
                               [pointer, pointer, c.c_float], pointer)
        self.add = self.bind('?GetTranslated@bCVector@@QEBA?AV1@AEBV1@@Z',
                             [pointer] * 3, pointer)
        self.shared.check_isolated()

    def bind(self, name, arguments, result):
        function = getattr(self.shared.shared, name)
        function.argtypes, function.restype = arguments, result
        return function

    def round(self, value):
        return self.float(self.bits(value))

    def stretches(self, endpoint):
        point = self.shared.point
        shape = endpoint['samples']
        start, end = [point(*coords) for coords in shape['local_pair_bits']]
        forward, lateral = point(), point()
        self.shared.subtract(end, forward, start)
        self.normalize(forward)
        self.cross(lateral, forward, point(0, self.bits(1.), 0))
        self.normalize(lateral)
        radii = list(map(self.float, [shape['radius_bits'], shape['adjacent_radius_bits']]))
        matrix = endpoint['matrix_bits']
        for translate in (None, self.add, self.shared.subtract):
            a, b = start, end
            if translate:
                a, b, offset = point(), point(), point()
                for original, output, radius in zip((start, end), (a, b), radii, strict=True):
                    self.scale(lateral, offset, radius)
                    translate(original, output, offset)
            world_a, world_b = (self.shared.project(v, matrix) for v in (a, b))
            cap = max(0., self.round(self.shared.distance(world_b, world_a) - self.round(0.1)))
            direction = point()
            self.shared.subtract(b, direction, a)
            self.normalize(direction)
            yield Stretch(list(a), list(direction), cap, world_a, world_b)

    def limited_point(self, start, direction, distance_bits):
        distance = self.round(self.float(distance_bits) - 1.5)
        return [self.bits(self.float(a) + self.round(self.float(d) * distance))
                for a, d in zip(start, direction, strict=True)]

    def find_distance(self, start, direction, target, cap):
        # Positive finite float words are ordered by value. Each output lane is
        # monotone with distance, including the two roundings in native code.
        lo, hi = 0, self.bits(cap)
        for origin_bits, direction_bits, target_bits in zip(start, direction, target, strict=True):
            origin, step = map(self.float, (origin_bits, direction_bits))
            sign = -1 if direction_bits & 0x80000000 else 1

            def lane(distance_bits):
                distance = self.round(self.float(distance_bits) - 1.5)
                word = self.bits(origin + self.round(step * distance))
                return sign * float_order(word)

            goal = sign * float_order(target_bits)
            lo = bisect_left(range(hi), goal, lo=lo, key=lane)
            hi = bisect_right(range(hi), goal, lo=lo, key=lane)
            if lo == hi:
                return None
        assert self.limited_point(start, direction, lo) == list(target)
        return lo

    def classify(self, stretch, target):
        start, direction, cap = stretch.local_start, stretch.local_direction, stretch.cap
        if start == list(target):
            return 'at stretch start'
        if self.find_distance(start, direction, target, cap) is not None:
            return 'compatible with clipped stretch'
        return 'outside reviewed stretch outputs'


def float_order(bits):
    return bits ^ (0xffffffff if bits & 0x80000000 else 0x80000000)


def check_fixture(math):
    bits = math.bits
    start = list(map(bits, (1., 2., 3.)))
    direction = list(map(bits, (1., 0., 0.)))
    def classify(cap, point):
        return math.classify(Stretch(start, direction, cap, [], []), point)

    assert classify(0., start) == 'at stretch start'
    for distance in (0., 2.):
        point = math.limited_point(start, direction, bits(distance))
        assert classify(3., point) == 'compatible with clipped stretch'
    point = math.limited_point(start, direction, bits(3.))
    assert classify(3., point) == 'outside reviewed stretch outputs'
    point[1] = bits(2.01)
    assert classify(4., point) == 'outside reviewed stretch outputs'


def compare_archive(math, cache, surveyed, archive, read_topology, read_graph):
    records, positions, graph_paths = {}, [], {}
    read_topology(archive, cache, records=records)
    summary, _ = read_graph(archive, cache['helper_test_results']['remaining_graph_bytes'],
                            positions=positions, path_nodes=graph_paths)
    assert records.keys() == graph_paths.keys()
    node_paths = {index: (path, side) for path, indices in graph_paths.items()
                  for side, index in enumerate(indices)}
    assert len(node_paths) == len(positions) == summary['nodes'] == len(surveyed)
    authored, compiled = ({name: Counter() for name in FIELDS} for _ in range(2))
    equal = Counter()
    for endpoint in surveyed:
        index = endpoint['graph_index']
        identity, side = node_paths[index]
        guid, metadata = endpoint['height_key'].split(' / ')
        assert identity == (uuid.UUID(guid).bytes_le, int(metadata))
        assert side == endpoint['side']
        saved = records[identity][side]
        layer = endpoint['authored_intersections']
        assert math.shared.project(saved[0], endpoint['matrix_bits']) == list(positions[index])
        for name, stretch, left, right in zip(
                FIELDS, math.stretches(endpoint), layer, saved, strict=True):
            equal[name] += tuple(left) == right
            authored[name][math.classify(stretch, left)] += 1
            compiled[name][math.classify(stretch, right)] += 1
    return dict(nodes=len(positions), exact_mount_to_cache=equal, authored=authored, compiled=compiled)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', required=True, type=Path)
    parser.add_argument('--evidence', required=True, type=Path)
    args = parser.parse_args()
    folder = args.evidence
    raw = (folder / 'owners-1.json').read_bytes()
    assert raw == (folder / 'owners-2.json').read_bytes()
    report = json.loads(raw)
    assert report['files'] == 3092 and report['reference_gaps'] == report['registry_gaps'] == 0
    data = report['nav_path_geometry']
    refusals = [name for name in data['refusals'] if 'Intersection' in name]
    assert len(refusals) == 24
    methods = runpy.run_path(str(HERE / 'check-navigation-area-graph-inputs.py'))
    native = methods['check_code'](args.game, SPANS)
    math = CompilerMath(args.game, methods)
    check_fixture(math)
    read_topology = runpy.run_path(str(HERE / 'check-navigation-path-topology.py'))['inspect_archive']
    read_graph = runpy.run_path(str(HERE / 'check-navigation-area-graph.py'))['scan_archive']
    worlds = {}
    for cache in report['caches']:
        path = cache['path']
        world = path.rsplit('_', 1)[1].removesuffix('.xnav')
        archive = (folder / f'{world}.xnav').read_bytes()
        endpoints = data['caches'][path]['endpoints']
        worlds[world] = compare_archive(math, cache, endpoints, archive, read_topology, read_graph)
        worlds[world]['archive_sha256'] = hashlib.sha256(archive).hexdigest()
    assert {world: data['nodes'] for world, data in worlds.items()} == {'World': 2376, 'Testlevel': 32}
    for world, data in worlds.items():
        assert all(counts == {'compatible with clipped stretch': data['nodes']}
                   for counts in data['compiled'].values()), world
    assert sum(sum(data['exact_mount_to_cache'].values()) for data in worlds.values()) == 2263
    incompatible = sum(counts['outside reviewed stretch outputs'] for data in worlds.values()
                       for counts in data['authored'].values())
    assert incompatible == 2328
    output = dict(native=native, survey_sha256=hashlib.sha256(raw).hexdigest(), worlds=worlds)
    (folder / 'intersections.json').write_text(json.dumps(output, indent=2) + '\n', encoding='utf-8')
    print('NavPath intersections: 2,408 projected graph positions, 7,224 vector pairs and 24 refused replacements')


if __name__ == '__main__':
    main()
