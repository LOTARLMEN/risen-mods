"""Verify Rev.2045 Occluder grouping with isolated SharedBase plane arithmetic."""
import argparse
from collections import Counter
import ctypes as c
import hashlib
import json
from pathlib import Path
import runpy
import struct


HERE = Path(__file__).parent
CONSTRUCTOR = '??0bCPlane@@QEAA@AEBVbCVector@@0@Z'
CLASSIFIER = '?ClassifyPoint@bCPlane@@QEBAMAEBVbCVector@@@Z'


def check_code(game):
    PE = runpy.run_path(str(HERE / 'pe_disasm.py'))['PE']
    digests = {
        'Engine.dll': '89ff6dcc07053e876948b02faa3a098fc66b9443d7e0c7e5525ecaa7a7b07c76',
        'SharedBase.dll': 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088',
    }
    modules = {name: PE(str(game / 'bin' / name)) for name in digests}
    for name, module in modules.items():
        assert hashlib.sha256(module.d).hexdigest() == digests[name], name
    spans = []
    for name, start, size, digest in (
        ('Engine.dll', 0x677700, 0x64e, 'f26fda7cd18bd9cb2dee002f3ee8341eb39c20903df51d7bf1ef159863c417c4'),
        ('Engine.dll', 0x677d70, 0xa9, 'e8c678cf5bd372f0484314f88c3f5c4f3a4cecfa55d5db8319d786bf8793aa1d'),
        ('SharedBase.dll', 0x2f040, 0x45, '71b4cce99a25511bca595b0b80bd18483cde9d773203ec5d1932e9c408804ae4'),
        ('SharedBase.dll', 0x2f090, 0x2a, 'a3ead9955ee80735e057395868d9e1c656737eb96fbbcfeca8871db3e8450d8c'),
    ):
        module = modules[name]
        offset = module.off(start)
        assert hashlib.sha256(module.d[offset:offset + size]).hexdigest() == digest
        spans.append(dict(module=name, rva=hex(start), size=size, sha256=digest))
    engine = modules['Engine.dll']
    direct_calls = {}
    for source, target in ((0x6771ef, 0x677700), (0x6777d8, 0x677d70), (0x6777f7, 0x677d70),
                           (0x677dd1, 0x677d70), (0x677df5, 0x677d70), (0x677a74, 0x4a4aa0)):
        offset = engine.off(source)
        assert engine.d[offset] == 0xe8
        assert source + 5 + struct.unpack_from('<i', engine.d, offset + 1)[0] == target
        direct_calls[hex(source)] = hex(target)
    imports = {}
    for source, name in ((0x677923, CONSTRUCTOR), (0x67797a, CLASSIFIER)):
        offset = engine.off(source)
        assert engine.d[offset:offset + 2] == b'\xff\x15'
        slot = source + 6 + struct.unpack_from('<i', engine.d, offset + 2)[0]
        assert engine.iat[slot] == 'SharedBase.dll!' + name
        imports[hex(source)] = name
    tolerance = [struct.unpack_from('<I', engine.d, engine.off(rva))[0]
                 for rva in (0x9f1830, 0x9f156c)]
    assert tolerance == [0xbc23d70a, 0x3c23d70a]
    return dict(modules=digests, spans=spans, direct_calls=direct_calls,
                imports=imports, tolerance_bits=tolerance)


def connected_groups(edges, triangle_edges):
    assigned = [None] * len(triangle_edges)

    def visit(triangle, group):
        if assigned[triangle] is not None:
            return
        assigned[triangle] = group
        for index in triangle_edges[triangle]:
            first, second = edges[index][2:4]
            visit(first, group)
            visit(second, group)

    groups = []
    for index, group in enumerate(assigned):
        if group is None:
            visit(index, len(groups))
            groups.append([])
    for index, group in enumerate(assigned):
        groups[group].append(index)
    return groups


class Convexity:
    def __init__(self, helpers, game, tolerance_bits):
        self.shared = helpers['SharedMath'](game / 'bin')
        self.bits = helpers['bits']
        self.read_float = helpers['read_float']
        self.threshold = list(map(self.read_float, tolerance_bits))
        self.construct = self.shared.bind(CONSTRUCTOR, c.c_void_p, [c.c_void_p] * 3)

    def check(self, triangles, points, group):
        points = [(c.c_float * 3)(*map(self.read_float, point)) for point in points]
        distances = []
        for source in group:
            triangle = triangles[source]
            normal = (c.c_float * 3)(*map(self.read_float, triangle['normal_bits']))
            plane = (c.c_float * 4)()
            self.construct(plane, normal, points[triangle['vertices'][0]])
            for other in group:
                if other != source:
                    distances.extend(self.shared.classify(plane, points[vertex])
                                     for vertex in triangles[other]['vertices'])
        low, high = min(distances), max(distances)
        valid = not (low < self.threshold[0] and high > self.threshold[1])
        return valid, len(distances), self.bits([low or 0., high or 0.])

    def check_probes(self):
        points = [self.bits(point) for point in ((0, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, 1))]
        triangles = [
            dict(vertices=[0, 1, 2], normal_bits=[0, 0, 0x3c23d70a]),
            dict(vertices=[1, 0, 3], normal_bits=self.bits([0, -1, 0])),
            dict(vertices=[2, 1, 3], normal_bits=[0, 0, 0]),
            dict(vertices=[0, 2, 3], normal_bits=[0, 0, 0]),
        ]
        order = list(range(len(triangles)))
        accepted = self.check(triangles, points, order)
        triangles[0]['normal_bits'][2] += 1
        rejected = self.check(triangles, points, order)
        assert accepted[0] and not rejected[0]
        return dict(at_tolerance=accepted, beyond_tolerance=rejected)


def check_item(item, replay_edges, convexity):
    triangles = item['preview_triangles']
    points = item['preview_positions']
    edges, triangle_edges = replay_edges(triangles, len(points))
    members = connected_groups(edges, triangle_edges)
    assert len(members) == item['stored_shape_count'] == len(item['shape_groups'])
    comparisons = []
    for group, (member_indices, preview) in enumerate(zip(members, item['shape_groups'])):
        assert member_indices == preview['triangles']
        valid, checks, limits = convexity.check(triangles, points, member_indices)
        assert valid and limits == preview['distance_range_bits']
        stored = item['stored_triangles']
        stored_indices = [index for index, row in enumerate(stored)
                          if row['submesh_or_shape'] == group]
        assert Counter(tuple(triangles[index]['vertices']) for index in member_indices) == Counter(
            tuple(stored[index]['vertices']) for index in stored_indices)
        stored_valid, stored_checks, stored_limits = convexity.check(
            stored, item['stored_positions'], stored_indices)
        comparisons.append(dict(triangles=len(member_indices), checks=checks, distance_range_bits=limits,
                                stored_valid=stored_valid, stored_checks=stored_checks,
                                stored_distance_range_bits=stored_limits))
    return comparisons


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', required=True, type=Path)
    parser.add_argument('--survey', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    game = args.game.resolve()
    report = check_code(game)
    helpers = runpy.run_path(str(HERE / 'check-portal-bsp-split.py'))
    replay = runpy.run_path(str(HERE / 'check-occluder-edges.py'))['replay']
    convexity = Convexity(helpers, game, report['tolerance_bits'])
    survey = json.loads(args.survey.read_bytes())
    inputs = survey['occluder_inputs']
    assert len(inputs) == 39
    report.update(exact_documents=survey['files'], probes=convexity.check_probes(),
                  occluders={key: check_item(item, replay, convexity) for key, item in inputs.items()})
    convexity.shared.check_engine_absent()
    args.out.write_text(json.dumps(report, sort_keys=True, indent=2) + '\n', encoding='utf-8')
    print('Occluder group sets checked:', len(inputs))


if __name__ == '__main__':
    main()
