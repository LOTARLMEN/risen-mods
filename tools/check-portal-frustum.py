"""Verify room frustum previews with pinned Rev.2045 code and isolated geometry routines."""
import argparse
from collections import Counter
import ctypes as c
import hashlib
import json
from pathlib import Path
import runpy
import struct


HERE = Path(__file__).parent
FACE_EDGES = [[2, 5, 3, 4], [2, 4, 3, 5], [0, 4, 1, 5], [0, 5, 1, 4], [2, 0, 3, 1], [2, 1, 3, 0]]
SPANS = {
    'Engine.dll': (
        (0x6728c0, 0x46f, '6cc874b09c6291b3945cb031e0ab59d9c0ab3d3016d852cdd9c140815d506150', 'Select and build opening'),
        (0x672d40, 0xc5, '33990f85b0e02322bd7abf9091bc7d6244bb59f569f774aabffefe0cc245ffd2', 'Intersect three planes'),
        (0x673bd0, 0x227, 'ada72eb26128576549816d8351812043cb0bd8fa34ac6d51928fa5ec0ae895f3', 'Clip polygon against one plane'),
        (0x674100, 0x3e1, '00afad4e3c8b82db08393db4f6bcb25c9ae78cdc27762f9f279fb8f4c1761865', 'Traverse room tree'),
    ),
    'SharedBase.dll': (
        (0x820b0, 0xd9, '1c728e259b7d45bcd114e5dff04bc6dd805747d5fb86f8a2df1c66fcdf6716ad', 'Get frustum vertex'),
        (0x272a0, 0x26f, 'f4c4a3aa386abd10dd60bb71d8a395841e3f5473d10fe32c2d2243c99db692b8', 'Invert matrix'),
        (0x28050, 0x1d, '4da75f3014bdab984a48d17e3e5f57eed39d080d1793d7d0cd599db1bf44c1ad', 'Matrix inverse wrapper'),
        (0x28e90, 0x30, '03cc9d8dcfdc638c6f17f6311598a1da649d58021ebc9c6446fff5aacc6084ed', 'Transform vector by matrix'),
        (0x9a810, 0xc9, '238d7a61ffaed9249621ca73fe1ba969ce3b6b9a80c7a3315a2f5af123d4d189', 'Transform vector arithmetic'),
    ),
}


def check_code(game, helpers):
    report = helpers['check_code'](game, tree=True)
    PE = runpy.run_path(str(HERE / 'pe_disasm.py'))['PE']
    modules = {name: PE(str(game / 'bin' / name)) for name in SPANS}
    for name, spans in SPANS.items():
        module = modules[name]
        for address, size, expected, purpose in spans:
            offset = module.off(address)
            assert hashlib.sha256(module.d[offset:offset + size]).hexdigest() == expected, purpose
            report['spans'].append(dict(module=name, rva=hex(address), length=size, sha256=expected, purpose=purpose))

    engine = modules['Engine.dll']
    threshold_bits, = struct.unpack_from('<I', engine.d, engine.off(0x9f165c))
    assert threshold_bits == 0x3f34fdf4
    rows = (0x9f19c0, 0x9f19e0, 0x9f19d0, 0x9f19b0, 0x9f1990, 0x9f18f0)
    assert [list(struct.unpack_from('<4i', engine.d, engine.off(rva))) for rva in rows] == FACE_EDGES
    for rva, name in (
        (0x672dbd, '?GetInverted@bCMatrix3@@QEBA?AV1@XZ'),
        (0x672dd3, '??DbCMatrix3@@QEBA?AVbCVector@@AEBV1@@Z'),
        (0x67445a, '?GetVertex@bCFrustum@@QEBAXHAEAVbCVector@@@Z'),
        (0x674469, '?ClassifyPoint@bCPlane@@QEBAMAEBVbCVector@@@Z'),
        (0x673cea, '?GetInvTranslated@bCVector@@QEBA?AV1@AEBV1@@Z'),
        (0x673d0c, '?GetScaled@bCVector@@QEBA?AV1@M@Z'),
        (0x673d1f, '?GetTranslated@bCVector@@QEBA?AV1@AEBV1@@Z'),
    ):
        offset = engine.off(rva)
        assert engine.d[offset:offset + 2] == b'\xff\x15'
        slot = rva + 6 + struct.unpack_from('<i', engine.d, offset + 2)[0]
        assert engine.iat[slot] == 'SharedBase.dll!' + name
        report['imports'][hex(rva)] = name
    report['frustum_face_edges'] = FACE_EDGES
    report['constants']['face_normal_threshold'] = threshold_bits
    return report


def indexed_tree(helpers, shared, planes, polygons):
    choice = helpers['choose_splitter'](shared, planes, polygons)
    if choice is None:
        return polygons, None, None
    index, parts = choice
    children = []
    for side in (0, 1):
        pending = [(polygons[i][0], parts[i][side])
                   for i in reversed(range(len(parts))) if parts[i][side]]
        children.append(indexed_tree(helpers, shared, planes, pending) if pending else None)
    return [polygons[index]], *children


class FrustumMath:
    point = c.c_float * 3
    plane = c.c_float * 4
    matrix = c.c_float * 9

    def __init__(self, helpers, game):
        self.shared = helpers['SharedMath'](game / 'bin')
        self.bits = helpers['bits']
        self.f32 = helpers['f32']
        self.read_float = helpers['read_float']
        self.normal_dot = helpers['normal_dot']
        self.get_vertex = self.shared.bind('?GetVertex@bCFrustum@@QEBAXHAEAVbCVector@@@Z', None,
                                           [c.c_void_p, c.c_int, c.c_void_p])
        self.inverse = self.shared.bind('?GetInverted@bCMatrix3@@QEBA?AV1@XZ', c.c_void_p, [c.c_void_p] * 2)
        self.transform = self.shared.bind('??DbCMatrix3@@QEBA?AVbCVector@@AEBV1@@Z', c.c_void_p, [c.c_void_p] * 3)

    def corners(self, frustum):
        points = [self.point() for _ in range(8)]
        for index, point in enumerate(points):
            self.get_vertex(frustum, index, point)
        return points

    def clip(self, points, plane):
        dots = [self.normal_dot(plane, point) for point in points]
        inside = [self.shared.classify(plane, point) >= 0. for point in points]
        result = []
        for index, point in enumerate(points):
            next_index = (index + 1) % len(points)
            if inside[index]:
                result.append(point)
            if inside[index] != inside[next_index]:
                numerator = self.f32(plane[3] + dots[index])
                denominator = self.f32(dots[index] - dots[next_index])
                t = self.f32(numerator / denominator)
                result.append(self.shared.intersection(point, points[next_index], t))
        assert len(result) <= 9
        return result if len(result) >= 3 else []

    def intersect(self, first, second, third):
        planes = (first, second, third)
        matrix = self.matrix(*(plane[axis] for axis in range(3) for plane in planes))
        inverse, point = self.matrix(), self.point()
        offsets = self.point(*(-plane[3] for plane in planes))
        self.inverse(matrix, inverse)
        self.transform(inverse, point, offsets)
        return self.bits(point)

    def collect(self, node, planes, frustum, corners, output):
        polygons, negative, positive = node
        for source, points in polygons:
            for side in frustum:
                points = self.clip(points, side)
                if not points:
                    break
            if points:
                output.append((source, points))
        if negative is not None or positive is not None:
            plane = planes[polygons[0][0]]
            sides = [self.shared.classify(plane, corner) for corner in corners]
            if negative is not None and min(sides) < 0.:
                self.collect(negative, planes, frustum, corners, output)
            if positive is not None and max(sides) >= 0.:
                self.collect(positive, planes, frustum, corners, output)

    def opening(self, polygons, planes, frustum):
        threshold = self.read_float(0x3f34fdf4)
        choice = None
        for index, _ in polygons:
            for face, side in enumerate(frustum):
                alignment = self.normal_dot(side, planes[index][:3])
                if alignment > threshold:
                    threshold, choice = alignment, (index, face)
        if choice is None:
            return None
        index, face = choice
        ring = FACE_EDGES[face]
        corners = [self.intersect(frustum[a], frustum[b], planes[index])
                   for a, b in zip(ring, ring[1:] + ring[:1], strict=True)]
        return dict(face=face, source_triangle=index, normal=self.bits(planes[index][:3]), corners=corners)

    def check(self, tree, planes, sample, label):
        sides = (self.plane * 6)(*(self.plane(*map(self.read_float, row)) for row in sample['planes']))
        polygons = []
        self.collect(tree, planes, sides, self.corners(sides), polygons)
        fragments = [[index, [self.bits(point) for point in vertices]] for index, vertices in polygons]
        assert sample['fragments'] == fragments, (label, 'fragments', sample['fragments'], fragments)
        opening = self.opening(polygons, planes, sides)
        assert sample['opening'] == opening, (label, 'opening', sample['opening'], opening)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', required=True, type=Path)
    parser.add_argument('--survey', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    game = args.game.resolve()
    helpers = runpy.run_path(str(HERE / 'check-portal-bsp-split.py'))
    report = check_code(game, helpers)
    survey = json.loads(args.survey.read_bytes())
    assert len(survey['room_trees']) == 9 and set(survey['room_trees']) == set(survey['room_inputs'])
    arithmetic = FrustumMath(helpers, game)
    queries = Counter()
    faces = Counter()
    rooms = {}
    for key, room in survey['room_trees'].items():
        planes, polygons = helpers['mesh_polygons'](survey['room_inputs'][key])
        tree = indexed_tree(helpers, arithmetic.shared, planes, polygons)
        rooms[key] = {}
        assert len(room['frusta']) == 10
        for name, sample in room['frusta'].items():
            arithmetic.check(tree, planes, sample, (key, name))
            opening = sample['opening']
            count = len(sample['fragments'])
            queries['opening' if opening else 'unaligned' if count else 'empty'] += 1
            queries['fragments'] += count
            queries['vertices'] += sum(len(vertices) for _, vertices in sample['fragments'])
            if opening:
                faces[opening['face']] += 1
            rooms[key][name] = dict(fragments=count, face=opening['face'] if opening else None)
    arithmetic.shared.check_engine_absent()
    report.update(exact_documents=survey['files'], queries=queries, selected_faces=faces, rooms=rooms)
    args.out.write_text(json.dumps(report, sort_keys=True, indent=2) + '\n', encoding='utf-8')
    print('Portal frustum checks:', sum(queries[name] for name in ('opening', 'unaligned', 'empty')), 'queries.')


if __name__ == '__main__':
    main()
