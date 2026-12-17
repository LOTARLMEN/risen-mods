"""Compare Rev.2045 NavZone height bands and replay horizontal transition containment."""

import argparse
from collections import Counter
import ctypes as c
import hashlib
import json
from pathlib import Path
import runpy
import uuid


HERE = Path(__file__).resolve().parent
SPANS = {
    'Game.dll': (
        (0x93c7f0, 0x93c93d, '4846d9fd38fcac734ee053478ca3841ee5c395fbfa1f4d95ec01179baa44b9a1'),
        (0x93f450, 0x93f48e, '73971d369d0e5e01225b8792d51eec8f3bd475ad922e48e91e82b48b9c8d0e2d'),
        (0x93f4a0, 0x93f4e2, '9b2ae4161e6ca8174b7eefa4e566d3f67098d2089573e87bdcf1b2ae1a7b53fe'),
        (0x940790, 0x94085c, 'ff86a5d20db4a79a769570f64302396e81bad68832aa817d66dbe2724f070879'),
        (0x940940, 0x940d30, '901d429493834bf57a6c36ca4ef0d5046c12e0df703e3c57dc2a02073c84856f'),
        (0x941250, 0x941382, '918917e425c73e88577bb1cee8a92acf2a8af6b348297fd446ad50a2290f919a'),
        (0xf63160, 0xf63164, '0835a5c87ba00a93f8d84fb3bdf20866024a13fc710fc1225e3d67073543bba0'),
    ),
}


class ZoneMath:
    def __init__(self, game, methods):
        self.math = methods['SharedMath'](game.resolve())
        self.f32 = methods['f32']
        self.bits = methods['f32_bits']
        self.pi = c.c_float.in_dll(self.math.shared, 'g_fPI').value
        self.edge_angle = self.round(self.pi - self.f32(0x3a83126f))
        pointer = c.c_void_p
        self.invert = self.bind(
            '?GetInverted@bCMatrix@@QEBA?AV1@XZ', [pointer] * 2, pointer)
        self.magnitude_2d = self.bind(
            '?GetMagnitude2D@bCVector@@QEBAMW4bECoordinate@1@@Z', [pointer, c.c_int], c.c_float)
        self.divide = self.bind('??_0bCVector@@QEAAAEAV0@M@Z', [pointer, c.c_float], pointer)
        self.angle = self.bind('?GetAngleUnitRad@bCVector@@QEBAMAEBV1@@Z', [pointer] * 2, c.c_float)
        self.cross = self.bind('?SetCrossProduct@bCVector@@QEAAXAEBV1@0@Z', [pointer] * 3, None)
        self.zero = self.bind('?HasZeroMagnitude@bCVector@@QEBA_NXZ', [pointer], c.c_bool)
        self.math.check_isolated()

    def bind(self, name, arguments, result):
        method = getattr(self.math.shared, name)
        method.argtypes, method.restype = arguments, result
        return method

    def round(self, value):
        return self.f32(self.bits(value))

    def height_values(self, zone):
        heights = [self.math.project(point, zone['matrix_bits'])[1] for point in zone['point_bits']]
        assert heights == zone['vertex_height_bits']
        values = list(map(self.f32, heights))
        total = values[0]
        for height in values[1:]:
            total = self.round(total + height)
        average = self.round(total / len(values))
        top, bottom = map(self.f32, zone['tolerance_bits'])
        lower = self.round(self.round(average - self.round(average - min(values))) - bottom)
        upper = self.round(self.round(average + self.round(max(values) - average)) + top)
        assert dict(average_bits=self.bits(average), lower_bits=self.bits(lower),
                    upper_bits=self.bits(upper)) == zone['bands']
        sample_heights = (self.round(min(lower, upper) - 1), lower, average, upper,
                          self.round(max(lower, upper) + 1))
        for probe, y in zip(zone['probes'], sample_heights, strict=True):
            assert probe['height_bits'] == self.bits(y)
            self.check_sample(probe, zone)
        return len(heights)

    def check_sample(self, sample, zone):
        y = self.f32(sample['height_bits'])
        lower, upper = (self.f32(zone['bands'][key]) for key in ('lower_bits', 'upper_bits'))
        band, difference = ('above', y - upper) if y > upper else (
            ('below', y - lower) if y < lower else ('inside', 0.))
        index = {'inside': 0, 'above': 1, 'below': 2}[band]
        assert sample['inside'] == (band == 'inside')
        assert sample['priority'] == zone['flags'][index]
        assert sample['difference_bits'] == self.bits(difference)
        return band

    def inverse(self, matrix):
        source, inverted = self.math.matrix(*matrix), self.math.matrix()
        self.invert(source, inverted)
        return list(inverted)

    def containment(self, position, zone, inverse):
        point = self.math.point
        local = point(*self.math.project(position, inverse))
        vectors = []
        for index, vertex in enumerate(zone['point_bits']):
            delta = point()
            self.math.subtract(point(*vertex), delta, local)
            delta[1] = 0
            magnitude = self.magnitude_2d(delta, 1) if index in (0, len(zone['point_bits']) - 1) else self.math.magnitude(delta)
            if magnitude == 0.:
                return 'boundary'
            self.divide(delta, magnitude)
            vectors.append(delta)
        total = 0.
        for previous, current in zip(vectors[-1:] + vectors[:-1], vectors, strict=True):
            angle = self.angle(previous, current)
            if abs(angle) > self.edge_angle:
                return 'boundary'
            cross = point()
            self.cross(cross, previous, current)
            if not self.zero(cross) and self.f32(cross[1]) > 0.:
                angle = -abs(angle)
            total = self.round(total + angle)
        return 'inside' if abs(total) > self.pi else 'outside'


def check_containment_fixture(math):
    bits = math.bits
    points = [(-1., 0., -1.), (-1., 0., 1.), (1., 0., 1.), (1., 0., -1.)]
    matrix = [bits(float(i % 5 == 0)) for i in range(16)]
    local = dict(point_bits=[list(map(bits, point)) for point in points])
    inverse = math.inverse(matrix)
    for position, expected in [((0., 4., 0.), 'inside'), ((0., 0., 1.), 'boundary'),
                               ((1., 0., 1.), 'boundary'), ((2., 0., 0.), 'outside')]:
        assert math.containment(list(map(bits, position)), local, inverse) == expected


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--evidence', type=Path, required=True)
    args = parser.parse_args()
    folder = args.evidence
    raw = (folder / 'owners-1.json').read_bytes()
    assert raw == (folder / 'owners-2.json').read_bytes()
    report = json.loads(raw)
    assert report['files'] == 3092 and report['reference_gaps'] == report['registry_gaps'] == 0
    data = report['nav_zone_geometry']
    kinds = {kind: sum(shapes.values()) for kind, shapes in data['authored_shapes'].items()}
    assert kinds == {'layer': 1115, 'template': 2}
    assert data['authored_shapes']['template'] == {'1': 2}
    fields = ('Point', 'Radius', 'RadiusOffset', 'ZoneIsCCW', 'TopToleranz', 'BottomToleranz',
              'LinkInnerArea', 'LinkInnerTopArea', 'LinkInnerBottomArea')
    assert set(data['refusals']) == {f'{kind}/{name}' for kind in kinds for name in fields}
    assert all(sample.endswith('gCNavZone_PS: structural dependency policy not reviewed')
               for sample in data['refusals'].values())

    methods = runpy.run_path(str(HERE / 'check-navigation-area-graph-inputs.py'))
    spans = methods['check_code'](args.game, SPANS)
    math = ZoneMath(args.game, methods)
    check_containment_fixture(math)
    zones = data['zones']
    assert len(zones) == kinds['layer']
    vertices = sum(math.height_values(zone) for zone in zones.values())
    read_graph = runpy.run_path(str(HERE / 'check-navigation-area-graph.py'))['scan_archive']
    worlds = {}
    for cache in report['caches']:
        path = cache['path']
        world = path.rsplit('_', 1)[1].removesuffix('.xnav')
        archive = (folder / f'{world}.xnav').read_bytes()
        summary, nodes = read_graph(archive, cache['helper_test_results']['remaining_graph_bytes'])
        stored = data['caches'][path]
        assert summary['area_classes']['zone'] == stored['zones']
        ids, flag_counts, cases, inverses = Counter(), Counter(), Counter(), {}
        boundary_transitions = []
        position_sums = [0, 0, 0]
        for transition in stored['transitions']:
            key = transition['zone']
            zone = zones[key]
            guid, extra = key.split(' / ')
            ids[uuid.UUID(guid).bytes_le, int(extra)] += 1
            position = transition['position_bits']
            assert transition['sample']['height_bits'] == position[1]
            position_sums = [total + word for total, word in zip(position_sums, position)]
            sample = transition['sample']
            band = math.check_sample(sample, zone)
            flag_counts[f'inside={str(sample["inside"]).lower()}/priority={str(sample["priority"]).lower()}'] += 1
            if key not in inverses:
                inverses[key] = math.inverse(zone['matrix_bits'])
            horizontal = math.containment(position, zone, inverses[key])
            if horizontal == 'boundary':
                boundary_transitions.append(dict(zone=key, position_cm=list(map(math.f32, position))))
            cases[f'{horizontal}/{band}/priority={str(sample["priority"]).lower()}'] += 1
        assert ids == Counter(zone for zone, _ in nodes)
        assert position_sums == summary['position_bits_sum']
        assert flag_counts == stored['height_flags']
        worlds[world] = dict(zones=stored['zones'], transitions=len(nodes), cases=cases,
                             boundary_transitions=boundary_transitions,
                             archive_sha256=hashlib.sha256(archive).hexdigest())
    assert set(worlds) == {'Testlevel', 'World'}
    result = dict(native=spans, report_sha256=hashlib.sha256(raw).hexdigest(), worlds=worlds,
                  vertex_projections=vertices, height_boundary_probes=5 * len(zones),
                  authored_height_profiles=data['authored_height_profiles'], refusals=data['refusals'])
    (folder / 'verification.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print(f'NavZone: {vertices} vertex projections, {5 * len(zones)} height probes, '
          f'{sum(world["transitions"] for world in worlds.values())} graph transitions')


if __name__ == '__main__':
    main()
