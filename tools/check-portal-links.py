"""Verify stored portal links and isolated Rev.2045 box and area arithmetic."""
import argparse
from collections import Counter
import ctypes as c
import hashlib
import json
import math
from pathlib import Path
import runpy
import struct
import uuid


HERE = Path(__file__).parent
SPANS = {
    'Engine.dll': (
        (0x671600, 0xc5, '2627fb2d1dbe58fb0eb15d2394d889326c657b4ccbafc410b09b537f4dc05605', 'Read link'),
        (0x6716d0, 0x128, '02e712de7ea1c7818b265ea640046530f04d0919bc480de26db5363c8c86a4d8', 'Write link'),
        (0x671840, 0x66, '99353cdea09183c191d927573514b3fd914081c2637bea3d4c789a8b8a8b4aa9', 'Set target cell'),
        (0x6718e0, 0xab, 'ff9937d711b19047fa97bf9d3efdcab90531a6c88cdf21145895c14ed402e3aa', 'Resolve target cell'),
        (0x674a50, 0x18e, '8dc7d063a4dab9379cad9f361e3888d275a877258b02ed9a7f8837faa273e3e7', 'Calculate link area'),
        (0x679170, 0x38f, '8072d5aa37c917b2a2134d3779dcfca424945ecd6c45620eb934623353af8ab3', 'Read portal cell'),
        (0x679500, 0x7c, '1fa390f5439bcb3f65c638f12630a9b090e76d4754924e805f44c3da2c35a243', 'Write portal cell'),
        (0x679fe0, 0x174, '46ee6ef771bc1c6bb8d2058730a7754c123303550ff0e286297d609fb7f9fac1', 'Append room link'),
        (0x676530, 0x1e2, '3beaf349f9a9fec4c03ae07e97d59a5a8c6e9f5ab2173b13172d3930595d298d', 'Append occluder link'),
        (0x677ee0, 6, '75e0eb7a8a07e309a4b2978be9316638a38032ea31cc24145fb24da7ccbaaa96', 'Occluder class ID'),
        (0x67a250, 6, '4d877aab08f0e7fc18f76f7ad56ba34f556692460a49c1cbec387d4f74caf6aa', 'Room class ID'),
    ),
    'SharedBase.dll': (
        (0x2f360, 0x2a, '34c7f41c7ab402298415a3d0e216c3cf92cda01acbef8381ed0a771f752115c1', 'Invalidate box'),
        (0x2f3e0, 0x69, 'd18ded291d959e3a15d343101b071a207bf976ce6c52d1a3032a9a8eda290d4f', 'Merge a point into a box'),
        (0x23a40, 0x27, '3b3ee02c07af74331d1cbb62dae8495a53a1a93f02f0f2133d814e96082e0406', 'Vector magnitude'),
        (0xa8550, 5, '057fd7ebf3d68f89ed4b0deb25f48487503f8191b25fa910214ae3eb380617de', 'Square root export'),
    ),
}


def check_code(game):
    PE = runpy.run_path(str(HERE / 'pe_disasm.py'))['PE']
    modules = {
        'Engine.dll': '89ff6dcc07053e876948b02faa3a098fc66b9443d7e0c7e5525ecaa7a7b07c76',
        'SharedBase.dll': 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088',
    }
    spans = []
    for module, module_digest in modules.items():
        pe = PE(str(game / 'bin' / module))
        assert hashlib.sha256(pe.d).hexdigest() == module_digest
        for address, size, expected, purpose in SPANS[module]:
            offset = pe.off(address)
            assert hashlib.sha256(pe.d[offset:offset + size]).hexdigest() == expected, purpose
            spans.append(dict(module=module, rva=hex(address), size=size, sha256=expected, purpose=purpose))

    engine = PE(str(game / 'bin/Engine.dll'))
    edges = {}
    for source, target in (
        (0x6716b2, 0x674a50), (0x67188a, 0x6b19f0), (0x67195d, 0x6b19f0),
        (0x6791fd, 0x671600), (0x67955e, 0x6716d0),
        (0x67a03d, 0x6728c0), (0x67a04e, 0x2031b0), (0x67a100, 0x671840), (0x67a10a, 0x674a50),
        (0x6765e2, 0x6728c0), (0x6765f3, 0x2031b0), (0x6766b5, 0x671840), (0x6766bf, 0x674a50),
    ):
        offset = engine.off(source)
        assert engine.d[offset] == 0xe8
        assert source + 5 + struct.unpack_from('<i', engine.d, offset + 1)[0] == target
        edges[hex(source)] = hex(target)
    for rva, expected in ((0x671926, 'ba62000000'), (0x671940, 'ba23000000'),
                          (0x677ee0, 'b823000000c3'), (0x67a250, 'b862000000c3')):
        offset = engine.off(rva)
        assert engine.d[offset:offset + len(expected) // 2].hex() == expected
    return dict(modules=modules, spans=spans, direct_calls=edges, target_class_ids=dict(room=0x62, occluder=0x23))


def check_wire(link):
    wire = bytes.fromhex(link['wire'])
    version, *geometry, proxy_version, flag = struct.unpack_from('<H15IHB', wire)
    assert version == link['version'] and version in (1, 2, 3)
    assert geometry == [x for point in link['points'] for x in point] + link['normal']
    assert (proxy_version, flag) == (link['proxy_version'], link['proxy_flag'])
    offset = 65
    guid = extra = box = area = None
    if flag:
        guid = '{' + str(uuid.UUID(bytes_le=wire[offset:offset + 16])).upper() + '}'
        extra, = struct.unpack_from('<I', wire, offset + 16)
        offset += 20
    if version > 1:
        box = list(struct.unpack_from('<6I', wire, offset))
        offset += 24
    if version > 2:
        area, = struct.unpack_from('<I', wire, offset)
        offset += 4
    assert offset == len(wire)
    assert (guid, extra, box, area) == tuple(link[k] for k in ('target_guid', 'target_extra', 'stored_box', 'stored_area'))


def arithmetic(game):
    helpers = runpy.run_path(str(HERE / 'check-portal-bsp-split.py'))
    shared = helpers['SharedMath'](game / 'bin')
    f32, bits, read_float = (helpers[name] for name in ('f32', 'bits', 'read_float'))
    invalidate = shared.bind('?Invalidate@bCBox@@QEAAXXZ', None, [c.c_void_p])
    merge = shared.bind('?Merge@bCBox@@QEAAXAEBVbCVector@@@Z', None, [c.c_void_p, c.c_void_p])
    magnitude = shared.bind('?GetMagnitude@bCVector@@QEBAMXZ', c.c_float, [c.c_void_p])
    square_root = shared.bind('g_sqrtf', c.c_float, [c.c_float])
    point = c.c_float * 3

    def box(points):
        result = (c.c_float * 6)()
        invalidate(result)
        for vertex in points:
            merge(result, vertex)
        return bits(result)

    def distance(end, start):
        delta = point()
        shared.subtract(end, delta, start)
        return magnitude(delta)

    def triangle(first, second, diagonal):
        half = f32(f32(f32(second + first) + diagonal) * 0.5)
        product = f32(f32(half - first) * half)
        product = f32(product * f32(half - second))
        return square_root(f32(product * f32(half - diagonal)))

    def area(a, b, d, e):
        diagonal = distance(d, a)
        second = triangle(distance(a, e), distance(e, d), diagonal)
        first = triangle(distance(b, a), distance(d, b), diagonal)
        result = f32(second + first)
        return bits([result])[0] if math.isfinite(result) else None

    def check(link):
        points = [point(*map(read_float, row)) for row in link['points']]
        assert all(math.isfinite(value) for vertex in points for value in vertex)
        assert (box(points), area(*points), area(*reversed(points))) == tuple(
            link[k] for k in ('point_box', 'point_area', 'reversed_point_area'))

    return shared, check, area


def census(report, check):
    cells = report['cells']
    assert len({(cell['path'], cell['entity'], cell['class']) for cell in cells}) == len(cells)
    cell_owners = {(cell['path'], cell['entity'], cell['class']): cell['guid'] for cell in cells}
    versions, records, owners, graph, geometry = (Counter() for _ in range(5))
    edges = {(cell['guid'], link['target_guid']) for cell in cells for link in cell['links'] if link['target_guid']}
    for cell in cells:
        source = cell['class']
        versions[f'{source}/v{cell["version"]}'] += 1
        for link in cell['links']:
            check_wire(link)
            check(link)
            records[f'v{link["version"]}'] += 1
            owners[f'{source}/v{link["proxy_version"]}/flag{link["proxy_flag"]}'] += 1
            candidates = link['target_owners']
            if len(candidates) == 1:
                target, = candidates
                if target['cell']:
                    assert cell_owners[target['path'], target['entity'], target['cell']] == link['target_guid']
                graph[f'{source} -> {target["cell"] or "non-cell"}'] += 1
                graph['same_layer' if target['path'] == cell['path'] else 'other_layer'] += 1
                pair = (link['target_guid'], cell['guid'])
                graph['has_reverse' if pair in edges else 'without_reverse'] += 1
            else:
                graph['ambiguous' if candidates else 'missing' if link['target_guid'] else 'empty'] += 1
            expected_area = link['reversed_point_area'] if source == 'eCOccluder_PS' else link['point_area']
            for name, value, expected in (('box', link['stored_box'], link['point_box']),
                                          ('area', link['stored_area'], expected_area)):
                result = 'absent' if value is None else 'same_bits' if value == expected else 'different_bits'
                geometry[f'{source}/{name}/{result}'] += 1
    return dict(cells=versions, link_versions=records, proxy_metadata=owners,
                target_observations=graph, stored_geometry=geometry)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', required=True, type=Path)
    parser.add_argument('--survey', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    game = args.game.resolve()
    report = json.loads(args.survey.read_bytes())
    code = check_code(game)
    shared, check, _ = arithmetic(game)
    observations = census(report, check)
    shared.check_engine_absent()
    args.out.write_text(json.dumps(dict(exact_documents=report['exact_documents'], native=code, **observations),
                                   sort_keys=True, indent=2) + '\n', encoding='utf-8')
    print('Portal link wire and arithmetic checks:', sum(observations['link_versions'].values()))


if __name__ == '__main__':
    main()
