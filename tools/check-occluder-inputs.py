"""Verify occluder triangle inputs with pinned Rev.2045 code and isolated SharedBase math."""
import argparse
from collections import Counter
import ctypes as c
import hashlib
import json
from pathlib import Path
import runpy
import struct


HERE = Path(__file__).parent


def check_code(game):
    PE = runpy.run_path(str(HERE / 'pe_disasm.py'))['PE']
    module_digests = {
        'Engine.dll': '89ff6dcc07053e876948b02faa3a098fc66b9443d7e0c7e5525ecaa7a7b07c76',
        'SharedBase.dll': 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088',
    }
    modules = {name: PE(str(game / 'bin' / name)) for name in module_digests}
    for name, module in modules.items():
        assert hashlib.sha256(module.d).hexdigest() == module_digests[name], name
    spans = []
    for name, start, size, digest, purpose in (
        ('Engine.dll', 0x676720, 0xbc3, '62366ff5f4c0fcdf329730e95ab7b49a7282cdecbc496d1b6fc647585fc39a02', 'Create occluder from a mesh'),
        ('Engine.dll', 0x674be0, 0x1c0, '38ae658a4583e160c86a3aea4a583c2658dc4516546cfdcabb0a969e77609074', 'Write stored geometry'),
        ('SharedBase.dll', 0x23200, 0xb5, 'bb2a78eb5df5766eaaaa19f289e9f42422a8a6055aafa05f253ff44b3817caab', 'Transform normal direction'),
        ('SharedBase.dll', 0x23a10, 0x2b, '55cc18d7ff6a031919314acf2b367fe7414d61ed4e3dd1418db768a25dccad23', 'Compare local points'),
        ('SharedBase.dll', 0x22d90, 0x9b, '889b16994499b5f92929d90960c613665601fe3555824b1a5744982757139c44', 'Normalize local normal'),
        ('SharedBase.dll', 0x23450, 0x59, 'd8196b0b9425436c956f8dd7e8e2eaa58e0b83c726e50fceed5001e0676715dd', 'Compute cross product'),
        ('SharedBase.dll', 0x23a40, 0x27, '3b3ee02c07af74331d1cbb62dae8495a53a1a93f02f0f2133d814e96082e0406', 'Compute edge length'),
        ('SharedBase.dll', 0xa8550, 5, '057fd7ebf3d68f89ed4b0deb25f48487503f8191b25fa910214ae3eb380617de', 'Square root export'),
        ('SharedBase.dll', 0x9b0f0, 0x42, 'c1c4791159076639e3a3c613dadedc4053ae913d0a9fb1a1ae53afde3704e554', 'Transform point operator'),
        ('SharedBase.dll', 0x9a9c0, 0x26f, 'aa45c1d074e062e5251b135f5316d6cdff046b3741507265fb7c66ce9219d953', 'Transform point arithmetic'),
    ):
        module = modules[name]
        offset = module.off(start)
        assert hashlib.sha256(module.d[offset:offset + size]).hexdigest() == digest, purpose
        spans.append(dict(module=name, rva=hex(start), size=size, sha256=digest, purpose=purpose))
    engine = modules['Engine.dll']
    imports = {}
    for rva, name in (
        (0x676d57, '?GetInvTranslated@bCVector@@QEBA?AV1@AEBV1@@Z'),
        (0x676d6b, '?GetInvTranslated@bCVector@@QEBA?AV1@AEBV1@@Z'),
        (0x676d7f, '?GetInvTranslated@bCVector@@QEBA?AV1@AEBV1@@Z'),
        (0x676d95, '?SetCrossProduct@bCVector@@QEAAXAEBV1@0@Z'),
        (0x676d9f, '?Normalize@bCVector@@QEAAAEBV1@XZ'),
        (0x676da9, '?GetMagnitude@bCVector@@QEBAMXZ'),
        (0x676db6, '?GetMagnitude@bCVector@@QEBAMXZ'),
        (0x676dc3, '?GetMagnitude@bCVector@@QEBAMXZ'),
        (0x676dfa, 'g_sqrtf'),
        (0x676e0e, '?TransformDirection@bCVector@@QEAAXAEBVbCMatrix@@@Z'),
        (0x677122, '?IsEqual@bCVector@@QEBA_NAEBV1@@Z'),
        (0x6771d3, '??XbCVector@@QEAAAEAV0@AEBVbCMatrix@@@Z'),
    ):
        offset = engine.off(rva)
        assert engine.d[offset:offset + 2] == b'\xff\x15'
        slot = rva + 6 + struct.unpack_from('<i', engine.d, offset + 2)[0]
        assert engine.iat[slot] == 'SharedBase.dll!' + name
        imports[hex(rva)] = name
    for rva, expected in ((0x852a0, '488d4128c3'), (0x85300, '488d412cc3'), (0x9f1630, '0000003f')):
        offset = engine.off(rva)
        assert engine.d[offset:offset + len(expected) // 2].hex() == expected
    calls = {}
    for source, target in ((0x67689d, 0xdbcc0), (0x6771e7, 0x677320), (0x6771ef, 0x677700)):
        offset = engine.off(source)
        assert engine.d[offset] == 0xe8
        assert source + 5 + struct.unpack_from('<i', engine.d, offset + 1)[0] == target
        calls[hex(source)] = hex(target)
    return dict(modules=module_digests, spans=spans, imports=imports, direct_calls=calls)


class OccluderMath:
    point = c.c_float * 3

    def __init__(self, helpers, game):
        self.shared = helpers['SharedMath'](game / 'bin')
        self.bits = helpers['bits']
        self.read_float = helpers['read_float']
        self.f32 = helpers['f32']
        self.cross = self.shared.bind('?SetCrossProduct@bCVector@@QEAAXAEBV1@0@Z', None, [c.c_void_p] * 3)
        self.normalize = self.shared.bind('?Normalize@bCVector@@QEAAAEBV1@XZ', c.c_void_p, [c.c_void_p])
        self.magnitude = self.shared.bind('?GetMagnitude@bCVector@@QEBAMXZ', c.c_float, [c.c_void_p])
        self.direction = self.shared.bind('?TransformDirection@bCVector@@QEAAXAEBVbCMatrix@@@Z', None, [c.c_void_p] * 2)
        self.transform = self.shared.bind('??XbCVector@@QEAAAEAV0@AEBVbCMatrix@@@Z', c.c_void_p, [c.c_void_p] * 2)
        self.equal = self.shared.bind('?IsEqual@bCVector@@QEBA_NAEBV1@@Z', c.c_bool, [c.c_void_p] * 2)
        self.sqrt = self.shared.bind('g_sqrtf', c.c_float, [c.c_float])

    def triangle(self, a, b, d, matrix):
        first, second, third, normal = [self.point() for _ in range(4)]
        self.shared.subtract(b, first, d)
        self.shared.subtract(a, second, d)
        self.shared.subtract(b, third, a)
        self.cross(normal, first, second)
        self.normalize(normal)
        self.direction(normal, matrix)
        x, y, z = map(self.magnitude, (first, second, third))
        half = self.f32(self.f32(self.f32(y + x) + z) * 0.5)
        product = self.f32(self.f32(half - x) * half)
        product = self.f32(product * self.f32(half - y))
        area = self.sqrt(self.f32(product * self.f32(half - z)))
        return self.bits(normal), self.bits([area])[0]

    def check(self, item, key):
        points = [self.point(*map(self.read_float, row)) for row in item['positions_bits']]
        matrix = (c.c_float * 16)(*map(self.read_float, item['matrix_bits']))
        unique, triangles = [], []
        offset = 0
        for submesh, count in enumerate(item['submesh_counts']):
            for indices in item['triangles'][offset:offset + count]:
                a, b, d = [points[i] for i in indices]
                normal, area = self.triangle(a, b, d, matrix)
                remapped = []
                for point in (d, b, a):
                    index = next((i for i, old in enumerate(unique) if self.equal(old, point)), None)
                    if index is None:
                        index = len(unique)
                        unique.append(self.point(*point))
                    remapped.append(index)
                triangles.append(dict(submesh_or_shape=submesh, vertices=remapped, normal_bits=normal, area_bits=area))
            offset += count
        assert offset == len(item['triangles'])
        for point in unique:
            self.transform(point, matrix)
        world = [self.bits(point) for point in unique]
        assert world == item['preview_positions'], (key, 'world positions', world, item['preview_positions'])
        assert triangles == item['preview_triangles'], (key, 'triangles', triangles, item['preview_triangles'])


def stored_comparison(item):
    preview, stored = item['preview_positions'], item['stored_positions']
    triangles, saved = item['preview_triangles'], item['stored_triangles']
    source_order = [tuple(t['vertices']) for t in triangles]
    stored_order = [tuple(t['vertices']) for t in saved]
    same_order = source_order == stored_order

    def matches(key):
        return sum((Counter(map(key, triangles)) & Counter(map(key, saved))).values())

    pairs = [(a, b) for a, b in zip(triangles, saved) if a['vertices'] == b['vertices']]
    return dict(world_positions=len(preview), stored_positions=len(stored), world_bits_match=preview == stored,
                triangles=len(triangles), stored_triangles=len(saved), triangle_order_matches=same_order,
                triangle_order_rotated_once=not same_order and source_order[1:] + source_order[:1] == stored_order,
                matching_triangle_indices=matches(lambda t: tuple(t['vertices'])),
                matching_triangle_normals=matches(lambda t: (tuple(t['vertices']), tuple(t['normal_bits']))),
                matching_triangle_areas=matches(lambda t: (tuple(t['vertices']), t['area_bits'])),
                same_ordinal_indices=len(pairs), same_ordinal_normals=sum(a['normal_bits'] == b['normal_bits'] for a, b in pairs),
                same_ordinal_areas=sum(a['area_bits'] == b['area_bits'] for a, b in pairs),
                same_ordinal_group_words=sum(a['submesh_or_shape'] == b['submesh_or_shape'] for a, b in pairs),
                stored_edges=item['stored_edge_count'], stored_shapes=item['stored_shape_count'])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', required=True, type=Path)
    parser.add_argument('--survey', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    game = args.game.resolve()
    report = check_code(game)
    helpers = runpy.run_path(str(HERE / 'check-portal-bsp-split.py'))
    arithmetic = OccluderMath(helpers, game)
    survey = json.loads(args.survey.read_bytes())
    inputs = survey['occluder_inputs']
    assert len(inputs) == 39
    for key, item in inputs.items():
        arithmetic.check(item, key)
    arithmetic.shared.check_engine_absent()
    report.update(exact_documents=survey['files'], occluders={key: stored_comparison(item) for key, item in inputs.items()})
    args.out.write_text(json.dumps(report, sort_keys=True, indent=2) + '\n', encoding='utf-8')
    print('Occluder inputs checked:', len(inputs))


if __name__ == '__main__':
    main()
