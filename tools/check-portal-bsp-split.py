"""Verify PortalRoom previews with pinned Rev.2045 code and SharedBase math."""
import argparse
import ctypes as c
import hashlib
import json
import os
from pathlib import Path
import runpy
import struct


FLOAT = struct.Struct('<f')
WORD = struct.Struct('<I')


def f32(value):
    return FLOAT.unpack(FLOAT.pack(value))[0]


def read_float(bits):
    return FLOAT.unpack(WORD.pack(bits))[0]


def bits(values):
    return [WORD.unpack(FLOAT.pack(value))[0] for value in values]


def check_code(root, tree):
    PE = runpy.run_path(str(Path(__file__).with_name('pe_disasm.py')))['PE']
    module_digests = {
        'Engine.dll': '89ff6dcc07053e876948b02faa3a098fc66b9443d7e0c7e5525ecaa7a7b07c76',
        'SharedBase.dll': 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088',
    }
    modules = {name: PE(str(root / 'bin' / name)) for name in module_digests}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == module_digests[name], name
    spans = []
    reviewed_spans = (
        ('Engine.dll', 0x672f80, 0x5bf, '92834b5ff645b3c13d72383afaacb05024afef05c1ddde4527df45c941774d83', 'Build node'),
        ('Engine.dll', 0x673550, 0x55d, 'f7c31d3209448f8c5a8a5e1499dc2c6d9245143c96d2873605c90477ff378039', 'Partition polygon'),
        ('Engine.dll', 0x673e00, 0x28a, 'dc4d061c1258056ea9065ff3619573aca5c2798a9417f1c37ecd5c6bfd276000', 'Select plane'),
        ('Engine.dll', 0x6747a0, 0x14f, '82b96847e347c7a1abd76244291479f1e63f1a705e71e31e0d937dbd803b891a', 'Write node'),
        ('SharedBase.dll', 0x2f090, 0x2a, 'a3ead9955ee80735e057395868d9e1c656737eb96fbbcfeca8871db3e8450d8c', 'Classify point'),
    )
    if tree:
        reviewed_spans += (
            ('SharedBase.dll', 0x310c0, 0x3c, 'ba78ddd5143587dac2ff3eecf19923d31a8c3ae4ce0c41397aecaa99c904028c', 'Merge point into sphere'),
            ('SharedBase.dll', 0x31100, 0x16b, '165af43201182b3e6315c8df1f43f9abf7e857c338c47e7612306962d8c031dd', 'Merge two spheres'),
            ('SharedBase.dll', 0xb94b8, 0xab, 'ad09bdc1671113357af6f80d78783603d6cf463b87c5eac8f9a96b8c06c4527b', 'Sphere square root'),
            ('SharedBase.dll', 0x1b780, 0x23, '776f2865c7d42d362afff0054d43ca73a380e96f2df80bf935ad18ba656963fb', 'Stream four sphere floats'),
        )
    for module, start, length, digest, purpose in reviewed_spans:
        pe = modules[module]
        offset = pe.off(start)
        assert hashlib.sha256(pe.d[offset:offset + length]).hexdigest() == digest, purpose
        spans.append(dict(module=module, rva=hex(start), length=length, sha256=digest, purpose=purpose))

    engine = modules['Engine.dll']
    imports = {}
    reviewed_imports = (
        (0x6735d2, '?ClassifyPoint@bCPlane@@QEBAMAEBVbCVector@@@Z'),
        (0x67377c, '?GetInvTranslated@bCVector@@QEBA?AV1@AEBV1@@Z'),
        (0x67379e, '?GetScaled@bCVector@@QEBA?AV1@M@Z'),
        (0x6737b2, '?GetTranslated@bCVector@@QEBA?AV1@AEBV1@@Z'),
    )
    if tree:
        reviewed_imports += (
            (0x673433, '?Merge@bCSphere@@QEAAXAEBV1@@Z'),
            (0x673449, '?Merge@bCSphere@@QEAAXAEBV1@@Z'),
            (0x6734d9, '?Merge@bCSphere@@QEAAXAEBVbCVector@@@Z'),
            (0x674800, '??5bCSphere@@QEBAAEAVbCOStream@@AEAV1@@Z'),
        )
    for rva, name in reviewed_imports:
        offset = engine.off(rva)
        assert engine.d[offset:offset + 2] == b'\xff\x15'
        slot = rva + 6 + struct.unpack_from('<i', engine.d, offset + 2)[0]
        assert engine.iat[slot] == 'SharedBase.dll!' + name
        imports[hex(rva)] = name
    constants = {key: WORD.unpack_from(engine.d, engine.off(rva))[0] for key, rva in (
        ('initial_balance', 0x9f166c), ('balance_step', 0x9f1630),
        ('positive_limit', 0x9f1698), ('negative_limit', 0x9f1854),
    )}
    assert constants == dict(initial_balance=0x3f4ccccd, balance_step=0x3f000000,
                             positive_limit=0x3f800000, negative_limit=0xbf800000)
    if tree:
        shared = modules['SharedBase.dll']
        sphere_constants = {key: WORD.unpack_from(shared.d, shared.off(rva))[0] for key, rva in (
            ('invalid_sphere', 0xcc02c), ('invalid_sphere_comparison', 0xd5410),
            ('merge_one', 0xd5354), ('merge_half', 0xd5338),
        )}
        assert sphere_constants == dict(invalid_sphere=0xff7fffff, invalid_sphere_comparison=0xff7fffff,
                                        merge_one=0x3f800000, merge_half=0x3f000000)
        constants.update(sphere_constants)
    return dict(modules=module_digests, spans=spans, imports=imports, constants=constants)


class SharedMath:
    def __init__(self, binary):
        self.kernel = c.WinDLL('kernel32', use_last_error=True)
        self.kernel.GetModuleHandleW.argtypes = [c.c_wchar_p]
        self.kernel.GetModuleHandleW.restype = c.c_void_p
        self.check_engine_absent()
        self.version = c.WinDLL(str(Path(os.environ['WINDIR']) / 'System32/version.dll'))
        library = c.WinDLL(str(binary / 'SharedBase.dll'), winmode=0x1100)
        self.library = library
        self.epsilon = c.c_float.in_dll(library, 'g_fEpsilon').value
        assert bits([self.epsilon]) == [0x3727c5ac]
        self.classify = self.bind('?ClassifyPoint@bCPlane@@QEBAMAEBVbCVector@@@Z', c.c_float, [c.c_void_p] * 2)
        self.subtract = self.bind('?GetInvTranslated@bCVector@@QEBA?AV1@AEBV1@@Z', c.c_void_p, [c.c_void_p] * 3)
        self.scale = self.bind('?GetScaled@bCVector@@QEBA?AV1@M@Z', c.c_void_p, [c.c_void_p, c.c_void_p, c.c_float])
        self.add = self.bind('?GetTranslated@bCVector@@QEBA?AV1@AEBV1@@Z', c.c_void_p, [c.c_void_p] * 3)
        self.merge_point = self.bind('?Merge@bCSphere@@QEAAXAEBVbCVector@@@Z', None, [c.c_void_p] * 2)
        self.merge_sphere = self.bind('?Merge@bCSphere@@QEAAXAEBV1@@Z', None, [c.c_void_p] * 2)

    def bind(self, name, result, arguments):
        fn = getattr(self.library, name)
        fn.restype, fn.argtypes = result, arguments
        return fn

    def check_engine_absent(self):
        assert not self.kernel.GetModuleHandleW('Engine.dll')

    def intersection(self, start, end, parameter):
        vertex = c.c_float * 3
        delta, scaled, result = vertex(), vertex(), vertex()
        self.subtract(end, delta, start)
        self.scale(delta, scaled, parameter)
        self.add(start, result, scaled)
        return result


def normal_dot(plane, point):
    nx, ny, nz, _ = plane
    x, y, z = point
    xy = f32(f32(ny * y) + f32(nx * x))
    return f32(xy + f32(nz * z))


def partition(math, plane, polygon):
    source, points = polygon
    dots = [normal_dot(plane, point) for point in points]
    distances = [math.classify(plane, point) for point in points]
    assert bits(distances) == bits([f32(value + plane[3]) for value in dots])
    negative, positive = min(distances) < -1., max(distances) > 1.
    if not negative and not positive:
        negative = normal_dot(plane, source[:3]) <= f32(math.epsilon - 1.)
    if not negative or not positive:
        return (points, []) if negative else ([], points)
    left, right = [], []
    low, high = f32(-plane[3] - 1.), f32(1. - plane[3])
    for index, start in enumerate(points):
        following = (index + 1) % len(points)
        a, b = dots[index], dots[following]
        end = points[following]
        if (a > high and b < low) or (a < low and b > high):
            parameter = f32(f32(plane[3] + a) / f32(a - b))
            point = math.intersection(start, end, parameter)
            left.append(point)
            right.append(point)
        if b <= high:
            left.append(end)
        if b >= low:
            right.append(end)
    return (left if len(left) >= 3 else [], right if len(right) >= 3 else [])


def mesh_polygons(mesh):
    positions = [(c.c_float * 3)(*map(read_float, row)) for row in mesh['world_positions_bits']]
    planes = [(c.c_float * 4)(*map(read_float, row)) for row in mesh['planes_bits']]
    return planes, [(index, [positions[i] for i in reversed(triangle)])
                    for index, triangle in enumerate(mesh['triangles'])]


def choose_splitter(math, planes, polygons):
    candidates = []
    for index, (source, _) in enumerate(polygons):
        children = [partition(math, planes[source], (planes[other_source], points)) if other != index else ([], [])
                    for other, (other_source, points) in enumerate(polygons)]
        counts = [sum(bool(sides[side]) for sides in children) for side in (0, 1)]
        if counts[0] != 0:
            balance = f32(f32(min(counts)) / f32(max(counts)))
            cost = sum(bool(left and right) for left, right in children)
            candidates.append((index, children, balance, cost))
    choice = None
    threshold = f32(0.8)
    while candidates and choice is None:
        cost_limit, best_balance = 1_000_000, 0.
        for index, children, balance, cost in candidates:
            if balance < threshold:
                continue
            if cost < cost_limit:
                cost_limit = cost
            elif cost_limit > 0 and balance > best_balance:
                cost_limit = 1
            else:
                continue
            best_balance, choice = balance, (index, children)
        threshold = threshold * 0.5
        if threshold < math.epsilon:
            threshold = 0.
    return choice


def compare_room(math, mesh, actual):
    planes, polygons = mesh_polygons(mesh)
    choice = choose_splitter(math, planes, polygons)
    if choice is None:
        assert actual['splitter_triangle'] is None and not actual['negative'] and not actual['positive']
    else:
        index, children = choice
        assert actual['splitter_triangle'] == index, (actual['splitter_triangle'], index)
        for side, name in enumerate(('negative', 'positive')):
            expected = [[i, [bits(point) for point in children[i][side]]]
                        for i in reversed(range(len(children))) if children[i][side]]
            assert actual[name] == expected, (name, actual[name], expected)

    stored = actual['stored']
    stored_children = {}
    geometry = {}
    if stored is None:
        comparison = 'absent'
    elif stored['leaf'] and choice is None:
        original = [[i, [bits(point) for point in points]] for i, points in polygons]
        expected = serialized_polygons(planes, original)
        comparison = 'leaf_bits' if stored['polygons'] == expected else 'leaf_different'
        geometry['root'] = polygon_differences(expected, stored['polygons'])
    elif not stored['leaf'] and choice is not None and bits(planes[choice[0]]) == stored['plane_bits']:
        index = choice[0]
        splitter = [[index, [bits(point) for point in polygons[index][1]]]]
        expected = serialized_polygons(planes, splitter)
        comparison = 'splitter_bits' if stored['polygons'] == expected else 'plane_only'
        geometry['root'] = polygon_differences(expected, stored['polygons'])
        for name in ('negative', 'positive'):
            child = stored[name]
            if child is None:
                stored_children[name] = 'absent' if not actual[name] else 'different'
            elif child['leaf']:
                want = serialized_polygons(planes, actual[name])
                stored_children[name] = 'fragment_bits' if child['polygons'] == want else 'different'
                geometry[name] = polygon_differences(want, child['polygons'])
            else:
                stored_children[name] = 'internal'
    else:
        comparison = 'different'
    return dict(triangles=len(polygons), splitter=actual['splitter_triangle'],
                negative=len(actual['negative']), positive=len(actual['positive']),
                stored_comparison=comparison, stored_children=stored_children, geometry_differences=geometry)


def native_tree(math, planes, polygons):
    invalid = read_float(0xff7fffff)
    sphere = (c.c_float * 4)(invalid, 0., 0., 0.)
    choice = choose_splitter(math, planes, polygons)
    source = None
    negative = positive = None
    retained = polygons
    if choice is None:
        for _, vertices in polygons:
            for point in vertices:
                math.merge_point(sphere, point)
    else:
        index, fragments = choice
        retained = [polygons[index]]
        source = polygons[index][0]
        children = []
        for side in (0, 1):
            pending = [(polygons[i][0], fragments[i][side])
                       for i in reversed(range(len(fragments))) if fragments[i][side]]
            if pending:
                child, child_sphere = native_tree(math, planes, pending)
                math.merge_sphere(sphere, child_sphere)
                children.append(child)
            else:
                children.append(None)
        negative, positive = children
    serialized = serialized_polygons(planes, [(index, [bits(point) for point in points]) for index, points in retained])
    return dict(sphere_bits=None if sphere[0] == invalid else bits(sphere), polygons=serialized,
                splitter_triangle=source, negative=negative, positive=positive), sphere


def compare_stored_tree(preview, stored):
    if preview is None or stored is None:
        return dict(preview_present=preview is not None, stored_present=stored is not None)
    leaf = preview['splitter_triangle'] is None
    want, have = preview['sphere_bits'], stored['sphere_bits']
    differences = [abs(read_float(a) - read_float(b)) for a, b in zip(want or (), have) if a != b]
    return dict(
        preview_leaf=leaf, stored_leaf=stored['leaf'],
        splitter_bits_match=None if leaf else preview['polygons'][0]['plane_bits'] == stored['plane_bits'],
        sphere_bits_match=want == have, differing_sphere_components=None if want is None else len(differences),
        max_sphere_delta=max(differences, default=0.),
        polygons=polygon_differences(preview['polygons'], stored['polygons']),
        negative=compare_stored_tree(preview['negative'], stored['negative']),
        positive=compare_stored_tree(preview['positive'], stored['positive']),
    )


def compare_tree(math, mesh, actual):
    planes, polygons = mesh_polygons(mesh)
    expected, _ = native_tree(math, planes, polygons)
    assert actual['preview'] == expected, (actual['preview'], expected)
    return compare_stored_tree(expected, actual['stored'])


def serialized_polygons(planes, pairs):
    return [{'plane_bits': bits(planes[index]), 'vertices': vertices} for index, vertices in pairs]


def polygon_differences(expected, stored):
    result = dict(expected_polygons=len(expected), stored_polygons=len(stored))
    if [len(p['vertices']) for p in expected] != [len(p['vertices']) for p in stored]:
        return result
    planes, vertices = [], []
    for source, stock in zip(expected, stored, strict=True):
        planes.extend(abs(read_float(a) - read_float(b))
                      for a, b in zip(source['plane_bits'], stock['plane_bits'], strict=True) if a != b)
        for source_point, stock_point in zip(source['vertices'], stock['vertices'], strict=True):
            vertices.extend(abs(read_float(a) - read_float(b))
                            for a, b in zip(source_point, stock_point, strict=True) if a != b)
    return dict(result, same_point_counts=True, differing_plane_components=len(planes),
                differing_vertex_components=len(vertices), max_plane_delta=max(planes, default=0.),
                max_vertex_delta=max(vertices, default=0.))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--survey', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    game = args.game.resolve()
    survey = json.loads(args.survey.read_bytes())
    tree = 'room_trees' in survey
    report = check_code(game, tree)
    inputs, rooms = survey['room_inputs'], survey['room_trees' if tree else 'room_splits']
    assert set(inputs) == set(rooms) and len(rooms) == 9
    math = SharedMath(game / 'bin')
    compare = compare_tree if tree else compare_room
    report['rooms'] = {key: compare(math, inputs[key], rooms[key]) for key in rooms}
    math.check_engine_absent()
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2, sort_keys=True) + '\n', encoding='utf-8')
    print('PortalRoom', 'tree' if tree else 'root', 'previews:', len(rooms), 'rooms.')


if __name__ == '__main__':
    main()
