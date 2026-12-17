"""Replay the outer NavZone crossing used when compiling NavPath endpoints."""

import argparse
from collections import Counter, defaultdict
import ctypes as c
import hashlib
import json
import math
from pathlib import Path
import runpy
import struct
import uuid


HERE = Path(__file__).resolve().parent
SPANS = {
    'Game.dll': (
        (0x93bf70, 0x93bf8e, 'a6f430a00b4ecba435f562727f2ebe8bfbf5dca3ba1c2d98351f5dd1bf4d2ecd'),
        (0x93bfa0, 0x93c01d, 'ab7bf3e2d5ae0fe7623efab4fa31e678cc7a6342ca606eac9fd701d819384c24'),
        (0x93fd60, 0x94073a, '1da525da09e1b5cb8fb4a18e31d05dc127a4097c31bfab664c65860bd0b6bccd'),
        (0x923400, 0x923ded, 'd58964340c24c316d9287c815718f928544095b11e623da76c248128b8b5724a'),
        (0x940940, 0x940d30, '901d429493834bf57a6c36ca4ef0d5046c12e0df703e3c57dc2a02073c84856f'),
        (0xf63158, 0xf6315c, 'e6540c5b3269d9a6e3646dd482c2a7fe6b58e101e80007556892bb770099a68c'),
        (0xf631a4, 0xf631a8, 'fb360f7241a770dc32cade9a1d1273c92b13bd4959b1c130931312b7fe95e63f'),
        (0xf631e8, 0xf631ec, 'd99e58435243d9fef9c88273b8d553b4fba4d0baf8009d29eae74fa99e0d9f57'),
    ),
    'SharedBase.dll': (
        (0x22630, 0x22710, 'b10e3062e1177bf3ce766b83b044803a8d635205965c43bfb4627720aaad7134'),
        (0x22e30, 0x23018, '4fefb24435d21c94d91cde79a5410953562597d4e08174d5130881e1fe25b5bd'),
        (0x23450, 0x234a9, 'd8196b0b9425436c956f8dd7e8e2eaa58e0b83c726e50fceed5001e0676715dd'),
        (0x24510, 0x24555, 'c3072faffc3ecdcb08f510646e9649c6ac7043df26578819cac31210097f8e7b'),
        (0x832a0, 0x835ec, '4e5209c8ce165d686afa571cbb675daa31b83a9ebf6419be527fe7626a125e51'),
        (0x83950, 0x8399b, 'da4e9948347bb44e5cbc945a457289efa148052fb0a72c78df2df7c4616c043a'),
        (0xd52f0, 0xd52f4, 'e6540c5b3269d9a6e3646dd482c2a7fe6b58e101e80007556892bb770099a68c'),
        (0xd5344, 0xd5348, '0a98d79a54da181f4416e7bb1cf3d406f72b008a36d7e7d43665e0ca1173ee1f'),
    ),
}


class Crossing:
    pair = c.c_uint32 * 2

    def __init__(self, zone_math):
        self.zone_math = zone_math
        self.round = zone_math.round
        self.bits, self.f32 = zone_math.bits, zone_math.f32
        pointer = c.c_void_p
        self.normalized = zone_math.bind('?GetNormalized@bCVector2@@QEBA?AV1@XZ',
                                         [pointer] * 2, pointer)
        self.normalize_safe = zone_math.bind('?NormalizeSafe@bCVector2@@QEAAAEBV1@XZ',
                                             [pointer], pointer)
        self.magnitude = zone_math.bind('?GetMagnitude@bCVector2@@QEBAMXZ', [pointer], c.c_float)

    def xz(self, point):
        return self.f32(point[0]), self.f32(point[2])

    def world_polygon(self, zone):
        return [self.xz(self.zone_math.math.project(point, zone['matrix_bits']))
                for point in zone['point_bits']]

    def difference(self, a, b):
        return tuple(self.round(x - y) for x, y in zip(a, b, strict=True))

    def start_position(self, start, end, zone, inverse):
        delta = self.pair(*map(self.bits, self.difference(end, start)))
        normal = self.pair()
        self.normalized(delta, normal)
        # The native code tries half a centimetre back, then forward.
        offset = [self.round(self.f32(word ^ 0x80000000) * 0.5) for word in normal]
        for sign in (1, -1):
            x, z = (self.round(axis + sign * step) for axis, step in zip(start, offset, strict=True))
            if self.zone_math.containment([self.bits(x), 0, self.bits(z)], zone, inverse) == 'inside':
                return (x, z), 'backward' if sign == 1 else 'forward'
        return start, 'original'

    def ratio(self, numerator, denominator):
        if denominator != 0.:
            return self.round(numerator / denominator)
        if numerator != 0.:
            return math.copysign(math.inf, numerator * math.copysign(1., denominator))
        return math.nan

    def parameter(self, a, b, start, vector):
        dx, dz = self.difference(b, a)
        x, z = self.difference(start, a)
        vx, vz = vector
        if dx == 0.:
            return 0. if x == 0. else self.ratio(-x, vx)
        if dz == 0.:
            return 0. if z == 0. else self.ratio(-z, vz)
        if x == z == 0.:
            return 0.
        numerator = self.round(self.ratio(x, dx) - self.ratio(z, dz))
        denominator = self.round(self.ratio(vz, dz) - self.ratio(vx, dx))
        return self.ratio(numerator, denominator)

    def signed_sides(self, start, direction, polygon):
        dx, dz = direction
        normal = self.pair(*map(self.bits, (dz, -dx)))
        self.normalize_safe(normal)
        nx, nz = map(self.f32, normal)
        sides = []
        for point in polygon:
            x, z = self.difference(point, start)
            sides.append(self.round(self.round(x * nx) + self.round(z * nz)))
        return sides

    def edge_parameters(self, start, vector, polygon, sides):
        for index, (left, right) in enumerate(zip(sides[-1:] + sides[:-1], sides, strict=True)):
            if self.round(left * right) < 0.:
                yield self.parameter(polygon[index - 1], polygon[index], start, vector)
            elif index == 0:
                if right == 0. and self.round(left * sides[1]) <= 0.:
                    yield self.parameter(polygon[-1], polygon[0], start, vector)
            elif ((left == 0. and self.round(right * sides[index - 2]) <= 0.)
                  or (right == 0. and self.round(left * sides[(index + 1) % len(sides)]) <= 0.)):
                yield 0.

    def short(self, vector):
        x, z = vector
        return self.round(self.round(x * x) + self.round(z * z)) <= self.f32(0x3727c5ac)

    def length(self, vector):
        return self.magnitude(self.pair(*map(self.bits, vector)))

    def closest(self, world_start, world_end, zone, polygon, inverse):
        original_start, end = self.xz(world_start), self.xz(world_end)
        start, nudge = self.start_position(original_start, end, zone, inverse)
        vector = self.difference(end, start)
        direction = self.difference(end, original_start)
        if self.short(direction):
            return nudge, 'short query', 0.
        sides = self.signed_sides(start, direction, polygon)
        if not (min(sides) < 0. < max(sides)):
            return nudge, 'one side', 0.
        length = self.length(vector)
        candidates = []
        for parameter in self.edge_parameters(start, vector, polygon, sides):
            distance = self.round(parameter * length)
            if distance >= 0. and self.round(length - distance) >= self.round(0.1):
                candidates.append((parameter, distance))
        if not candidates:
            return nudge, 'no accepted crossing', 0.
        return nudge, 'crossing', min(candidates)[1]


class NegativeCrossing:
    def __init__(self, crossing):
        self.crossing = crossing
        bind = crossing.zone_math.bind
        pointer = c.c_void_p
        self.intersects = bind('?Intersects@bCInfCylinder@@QEBA_NAEBVbCStretch@@AEAMAEAVbCVector2@@_N3@Z',
                               [pointer] * 4 + [c.c_bool] * 2, c.c_bool)
        self.cull = bind('?Cull@bCInfCylinder@@QEBA_NAEBVbCVector@@_N@Z',
                         [pointer, pointer, c.c_bool], c.c_bool)

    def passes_cylinder(self, cylinder, world_start, world_end):
        stretch = (c.c_uint32 * 6)(*world_start, *world_end)
        start, end = (c.c_uint32 * 3)(*world_start), (c.c_uint32 * 3)(*world_end)
        return (self.intersects(cylinder, stretch, c.byref(c.c_float()), Crossing.pair(), True, False)
                or self.cull(cylinder, start, False) or self.cull(cylinder, end, False))

    def distance(self, world_start, world_end, polygon):
        cross = self.crossing
        start, end = cross.xz(world_start), cross.xz(world_end)
        direction = cross.difference(end, start)
        if cross.short(direction):
            return None
        sides = cross.signed_sides(start, direction, polygon)
        if not min(sides) < 0. < max(sides):
            return None
        parameter = min((value for value in cross.edge_parameters(start, direction, polygon, sides)
                         if 0. <= value < 1.), default=1.)
        return cross.round(parameter * cross.length(direction))


def identity(key):
    guid, metadata = key.split(' / ')
    return uuid.UUID(guid).bytes_le, int(metadata)


def read_reports(folder):
    raw = (folder / 'owners-1.json').read_bytes()
    assert raw == (folder / 'owners-2.json').read_bytes()
    report = json.loads(raw)
    assert report['files'] == 3092 and report['reference_gaps'] == report['registry_gaps'] == 0
    return report, hashlib.sha256(raw).hexdigest()


def check_fixture(crossing):
    bits = crossing.bits
    # One edge is vertical in X/Z; the query starts inside and leaves on that edge.
    polygon = [(-10., -10.), (10., -10.), (10., 10.), (-10., 10.)]
    zone = dict(matrix_bits=[bits(float(i % 5 == 0)) for i in range(16)],
                point_bits=[[bits(x), 0, bits(z)] for x, z in polygon])
    inverse = crossing.zone_math.inverse(zone['matrix_bits'])
    for start, end, expected in (
            ((0., 0., 0.), (20., 6., 0.), ('backward', 'crossing', 10.5)),
            ((0., 0., 0.), (5., 0., 0.), ('backward', 'no accepted crossing', 0.)),
            ((-10., 0., 0.), (20., 0., 0.), ('forward', 'crossing', 9.5 + 10.)),
            ((-12., 0., 12.), (12., 0., 12.), ('original', 'one side', 0.))):
        assert crossing.closest(list(map(bits, start)), list(map(bits, end)),
                                zone, polygon, inverse) == expected


def check_negative_fixture(negative, compiler, stretch_type):
    bits = negative.crossing.bits
    start, end = ([bits(x), bits(0.), bits(0.)] for x in (0., 20.))
    cylinder = (c.c_uint32 * 4)(*map(bits, (3., 6., 0., 0.)))
    polygon = [(4., -2.), (8., -2.), (8., 2.), (4., 2.)]
    assert negative.passes_cylinder(cylinder, start, end)
    distance = negative.distance(start, end, polygon)
    assert distance == 4.
    stretch = stretch_type(start, [bits(1.), 0, 0], 19.9, start, end)
    assert write_point(compiler, stretch, min(10.5, distance)) == [bits(2.5), 0, 0]
    far = (c.c_uint32 * 4)(*map(bits, (3., 6., 0., 10.)))
    assert not negative.passes_cylinder(far, start, end)
    assert negative.distance(start, end, [(x, z + 10.) for x, z in polygon]) is None


def write_point(compiler, stretch, distance):
    if distance >= stretch.cap:
        return stretch.local_start
    return compiler.limited_point(stretch.local_start, stretch.local_direction, compiler.bits(distance))


def inspect_world(archive, cache, endpoints, zones, readers, compiler, crossing, negative):
    read_graph, read_paths, scan_geometry = readers
    records = {}
    read_paths(archive, cache, records=records)
    _, nodes = read_graph(archive, cache['helper_test_results']['remaining_graph_bytes'])
    negative_records = []
    scan_geometry(archive, cache, negative_records=negative_records)
    negative_zones = defaultdict(list)
    for zone, cylinder, points in negative_records:
        shape = (c.c_uint32 * 4).from_buffer_copy(cylinder)
        polygon = [crossing.xz(struct.unpack('<3I', point[0])) for point in points]
        negative_zones[struct.unpack('<16sI', zone)].append((shape, polygon))
    prepared = {}
    counts, nudges, branches = Counter(), Counter(), Counter()
    negative_checks, combined = Counter(), Counter()
    examples = {}
    for endpoint in endpoints:
        index = endpoint['graph_index']
        zone_key, path_key = nodes[index]
        assert path_key == identity(endpoint['height_key'])
        cached = records[path_key][endpoint['side']]
        if zone_key not in prepared:
            zone = zones[zone_key]
            prepared[zone_key] = (zone, crossing.world_polygon(zone),
                                  crossing.zone_math.inverse(zone['matrix_bits']))
        exclusions = negative_zones.get(zone_key, ())
        group = 'negative zones present' if exclusions else 'no negative zones'
        for name, stretch, actual in zip(('center', 'margin1', 'margin2'),
                                         compiler.stretches(endpoint), cached, strict=True):
            nudge, branch, distance = crossing.closest(stretch.world_start, stretch.world_end,
                                                       *prepared[zone_key])
            prediction = write_point(compiler, stretch, distance)
            equal = tuple(prediction) == actual
            counts[f'{group}/{"exact" if equal else "different"}'] += 1
            nudges[nudge] += 1
            branches[branch] += 1
            if not equal and group not in examples:
                examples[group] = dict(path=endpoint['height_key'], side='AB'[endpoint['side']],
                                       field=name, graph_index=index, preview_bits=prediction,
                                       cached_bits=actual, outer_distance_cm=distance)
            outer_distance = min(distance, stretch.cap)
            final_distance = outer_distance
            for cylinder, polygon in exclusions:
                negative_checks['tested cylinders'] += 1
                if negative.passes_cylinder(cylinder, stretch.world_start, stretch.world_end):
                    negative_checks['cylinder candidates'] += 1
                    obstacle = negative.distance(stretch.world_start, stretch.world_end, polygon)
                    if obstacle is not None:
                        negative_checks['contour results'] += 1
                        final_distance = min(final_distance, obstacle)
            if final_distance < outer_distance:
                negative_checks['shortened distances'] += 1
            combined['exact' if tuple(write_point(compiler, stretch, final_distance)) == actual
                     else 'different'] += 1
    assert sum(counts.values()) == len(nodes) * 3
    return dict(nodes=len(nodes), negative_zone_owners=len(negative_zones), counts=counts,
                start_positions=nudges, branches=branches, first_difference=examples,
                negative_zone_checks=negative_checks, combined=combined)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--evidence', type=Path, required=True)
    args = parser.parse_args()
    folder = args.evidence
    path_folder = folder.parent / 'step4-nav-path-intersections'
    zone_folder = folder.parent / 'step4-nav-zone-geometry'
    paths, path_hash = read_reports(path_folder)
    zones, zone_hash = read_reports(zone_folder)
    zone_data = {identity(key): value for key, value in zones['nav_zone_geometry']['zones'].items()}
    assert len(zone_data) == 1115
    methods = runpy.run_path(str(HERE / 'check-navigation-area-graph-inputs.py'))
    native = methods['check_code'](args.game, SPANS)
    zone_math = runpy.run_path(str(HERE / 'check-navigation-nav-zone-geometry.py'))['ZoneMath']
    compiler_tools = runpy.run_path(str(HERE / 'check-navigation-nav-path-intersections.py'))
    compiler = compiler_tools['CompilerMath'](args.game, methods)
    crossing = Crossing(zone_math(args.game, methods))
    check_fixture(crossing)
    negative = NegativeCrossing(crossing)
    check_negative_fixture(negative, compiler, compiler_tools['Stretch'])
    readers = (
        runpy.run_path(str(HERE / 'check-navigation-area-graph.py'))['scan_archive'],
        runpy.run_path(str(HERE / 'check-navigation-path-topology.py'))['inspect_archive'],
        runpy.run_path(str(HERE / 'check-navigation-geometry.py'))['scan_geometry'],
    )
    worlds = {}
    for cache in paths['caches']:
        name = cache['path']
        world = name.rsplit('_', 1)[1].removesuffix('.xnav')
        archive = (path_folder / f'{world}.xnav').read_bytes()
        assert archive == (zone_folder / f'{world}.xnav').read_bytes()
        endpoints = paths['nav_path_geometry']['caches'][name]['endpoints']
        worlds[world] = inspect_world(archive, cache, endpoints, zone_data, readers, compiler, crossing, negative)
        worlds[world]['archive_sha256'] = hashlib.sha256(archive).hexdigest()
    assert {world: result['nodes'] for world, result in worlds.items()} == {'World': 2376, 'Testlevel': 32}
    for world, result in worlds.items():
        assert result['combined'] == {'exact': result['nodes'] * 3}, (world, result)
    assert worlds['World']['negative_zone_checks'] == {
        'tested cylinders': 1482, 'cylinder candidates': 50, 'contour results': 47,
    }
    result = dict(path_survey_sha256=path_hash, zone_survey_sha256=zone_hash, native=native, worlds=worlds)
    folder.mkdir(parents=True, exist_ok=True)
    (folder / 'verification.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    for world, report in worlds.items():
        print(world, dict(report['counts']), 'negative zones:', dict(report['negative_zone_checks']),
              'combined:', dict(report['combined']))


if __name__ == '__main__':
    main()
