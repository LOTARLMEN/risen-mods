"""Verify Rev.2045 sorted Occluder geometry and isolated sphere merges."""
import argparse
import ctypes as c
import hashlib
import json
import os
from pathlib import Path
import runpy
import struct


HERE = Path(__file__).parent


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
        ('Engine.dll', 0x4a4aa0, 0x3bd, '13f37ae5d9cac207c1ffe12216c7968b415e5efb5eee1aaf742db0bed02ac38b'),
        ('Engine.dll', 0x677d60, 5, '512dc1935911ef5b0208e44bd31670404ecc0792ecf0c6106d69a1d6f31a8601'),
        ('Engine.dll', 0x677a60, 0x190, 'e11beb1e9f5706905f508202b20836f7add58e5286b704c39136b951130192b1'),
        ('SharedBase.dll', 0x310c0, 0x3c, 'ba78ddd5143587dac2ff3eecf19923d31a8c3ae4ce0c41397aecaa99c904028c'),
        ('SharedBase.dll', 0x31100, 0x16b, '165af43201182b3e6315c8df1f43f9abf7e857c338c47e7612306962d8c031dd'),
    ):
        module = modules[name]
        offset = module.off(start)
        assert hashlib.sha256(module.d[offset:offset + size]).hexdigest() == digest
        spans.append(dict(module=name, rva=hex(start), size=size, sha256=digest))
    engine = modules['Engine.dll']
    direct_calls = {}
    for source, target in ((0x677a74, 0x4a4aa0), (0x677b7e, 0x677320)):
        offset = engine.off(source)
        assert engine.d[offset] == 0xe8
        assert source + 5 + struct.unpack_from('<i', engine.d, offset + 1)[0] == target
        direct_calls[hex(source)] = hex(target)
    imports = {}
    for source in (0x677b11, 0x677b36, 0x677b5b):
        offset = engine.off(source)
        assert engine.d[offset:offset + 2] == b'\xff\x15'
        slot = source + 6 + struct.unpack_from('<i', engine.d, offset + 2)[0]
        assert engine.iat[slot] == 'SharedBase.dll!?Merge@bCSphere@@QEAAXAEBVbCVector@@@Z'
        imports[hex(source)] = engine.iat[slot]
    shared = modules['SharedBase.dll']
    seed = struct.unpack_from('<I', shared.d, shared.off(0xcc02c))[0]
    assert seed == 0xff7fffff
    return dict(modules=digests, spans=spans, direct_calls=direct_calls, imports=imports, seed_bits=seed)


class LegacyOrder:
    row = c.c_int * 2
    callback = c.CFUNCTYPE(c.c_int, c.POINTER(row), c.POINTER(row))

    def __init__(self):
        runtime = Path(os.environ['WINDIR']) / 'System32' / 'msvcrt.dll'
        self.qsort = c.CDLL(str(runtime)).qsort
        self.qsort.argtypes = (c.c_void_p, c.c_size_t, c.c_size_t, self.callback)
        self.qsort.restype = None
        self.compare = self.callback(lambda a, b: b.contents[0] - a.contents[0])

    def sort(self, ids):
        rows = (self.row * len(ids))(*(self.row(id_, index) for index, id_ in enumerate(ids)))
        self.qsort(rows, len(rows), c.sizeof(self.row), self.compare)
        return [index for _, index in rows]


class ShapeReplay:
    def __init__(self, game, seed):
        helpers = runpy.run_path(str(HERE / 'check-portal-bsp-split.py'))
        edges = runpy.run_path(str(HERE / 'check-occluder-edges.py'))
        groups = runpy.run_path(str(HERE / 'check-occluder-groups.py'))
        self.shared = helpers['SharedMath'](game / 'bin')
        self.bits = helpers['bits']
        self.read_float = helpers['read_float']
        self.replay_edges = edges['replay']
        self.connect = groups['connected_groups']
        self.seed = self.read_float(seed)
        self.order = LegacyOrder()

    def sort(self, triangles, point_count):
        edges, indices = self.replay_edges(triangles, point_count)
        groups = self.connect(edges, indices)
        ids = [None] * len(triangles)
        for id_, group in enumerate(groups):
            for index in group:
                ids[index] = id_
        order = self.order.sort(ids)
        sorted_rows = [dict(triangles[index], submesh_or_shape=ids[index]) for index in order]
        return order, sorted_rows

    def shapes(self, triangles, points, edges, count):
        points = [(c.c_float * 3)(*map(self.read_float, row)) for row in points]
        shapes = []
        for group in range(count):
            triangle_ids = [i for i, row in enumerate(triangles) if row['submesh_or_shape'] == group]
            edge_ids = [i for i, row in enumerate(edges) if row[4] == group]
            assert triangle_ids == list(range(triangle_ids[0], triangle_ids[0] + len(triangle_ids)))
            assert edge_ids == list(range(edge_ids[0], edge_ids[0] + len(edge_ids)))
            sphere = (c.c_float * 4)(self.seed, 0., 0., 0.)
            for i in triangle_ids:
                for vertex in triangles[i]['vertices']:
                    self.shared.merge_point(sphere, points[vertex])
            shapes.append(dict(sphere_bits=self.bits(sphere),
                               first_triangle=triangle_ids[0], triangle_count=len(triangle_ids),
                               first_edge=edge_ids[0], edge_count=len(edge_ids)))
        return shapes

    def check(self, item):
        geometry = item['geometry']
        points = item['preview_positions']
        order, triangles = self.sort(item['preview_triangles'], len(points))
        assert order == geometry['triangle_order']
        edges, indices = self.replay_edges(triangles, len(points))
        assert edges == geometry['preview_edges']
        assert indices == geometry['preview_triangle_edges']
        shapes = self.shapes(triangles, points, edges, item['stored_shape_count'])
        assert shapes == geometry['preview_shapes']
        observed_triangles = [(row['submesh_or_shape'], row['vertices']) for row in item['stored_triangles']]
        predicted_triangles = [(row['submesh_or_shape'], row['vertices']) for row in triangles]
        assert observed_triangles == predicted_triangles
        assert points == item['stored_positions']
        assert edges == geometry['stored_edges']
        assert indices == geometry['stored_triangle_edges']
        shape_pairs = list(zip(shapes, geometry['stored_shapes'], strict=True))
        for preview, stored in shape_pairs:
            assert {key: value for key, value in preview.items() if key != 'sphere_bits'} == {
                key: value for key, value in stored.items() if key != 'sphere_bits'}
        same_spheres = sum(a['sphere_bits'] == b['sphere_bits'] for a, b in shape_pairs)
        sphere_deltas = [abs(self.read_float(a) - self.read_float(b))
                         for preview, stored in shape_pairs
                         for a, b in zip(preview['sphere_bits'], stored['sphere_bits'])]
        return dict(triangles=len(triangles), edges=len(edges), shapes=len(shapes),
                    sphere_merges=3 * len(triangles), same_spheres=same_spheres,
                    maximum_stored_sphere_component_delta=max(sphere_deltas, default=0.))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', required=True, type=Path)
    parser.add_argument('--survey', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    game = args.game.resolve()
    report = check_code(game)
    replay = ShapeReplay(game, report['seed_bits'])
    survey = json.loads(args.survey.read_bytes())
    inputs = survey['occluder_inputs']
    assert len(inputs) == 39
    report.update(exact_documents=survey['files'],
                  occluders={key: replay.check(item) for key, item in inputs.items()})
    replay.shared.check_engine_absent()
    args.out.write_text(json.dumps(report, sort_keys=True, indent=2) + '\n', encoding='utf-8')
    print('Occluder geometry sets checked:', len(inputs))


if __name__ == '__main__':
    main()
