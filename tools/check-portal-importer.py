"""Trace the Rev.2045 importer and replay portal markers with explicit transforms."""
import argparse
from collections import Counter
import ctypes as c
import hashlib
import json
import math
from pathlib import Path
import runpy
import struct
import subprocess
import tempfile


HERE = Path(__file__).parent
IDENTITY = (1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.)


def check_code(game):
    PE = runpy.run_path(str(HERE / 'pe_disasm.py'))['PE']
    digests = {
        'Importer.dll': '30a91473dd3573abba7a0ff8342bf2a096a37b635a42ee55ef9056e4cd94a5d8',
        'Engine.dll': '89ff6dcc07053e876948b02faa3a098fc66b9443d7e0c7e5525ecaa7a7b07c76',
        'SharedBase.dll': 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088',
    }
    modules = {name: PE(str(game / 'bin' / name)) for name in digests}
    for name, module in modules.items():
        assert hashlib.sha256(module.d).hexdigest() == digests[name], name
    spans = []
    for name, start, size, digest in (
        ('Importer.dll', 0x5e8d0, 0x2ae, 'df8173fa4b3a0569e4955b8e660c9bf0a794ffd932a7110ea5d71f1d39c3e14e'),
        ('Importer.dll', 0x5eca7, 0x633, 'c9956b490929d759ade3061805b920f75c3b448cc23b233dda032d28257544dd'),
        ('Importer.dll', 0x628e0, 0x111, '57d7e775731988ce6e95d8ff1c9720e6cfac714fce406507e7682487c83306ff'),
        ('Importer.dll', 0x73182, 0x18a, '865fab9c7039aab76d0f9dc3ededab6593165c5167992206d454c5171c75ac8e'),
        ('Engine.dll', 0x679f60, 0x6f, '7079f216a2fb69dfe9aa471fa3782006c11977553170950db2addc83bcd69229'),
        ('Engine.dll', 0x6763c0, 0x166, '19fa40eb7ea31aeb723614cb00a3c0a536ffe4fa40af72d35feed343db57d6fb'),
        ('SharedBase.dll', 0x82300, 0x86, '84e64abd77edb777a8c43fb5ac6518d69b96a7faae51fe04023779ad4e81231e'),
        ('SharedBase.dll', 0x819a0, 0x68, '1cade413a31d5aa3bc09ef161ac815459578188b946cd3917f764612634fae4e'),
        ('SharedBase.dll', 0x949d0, 0x46, '0ff8b7f67c88cc162683d8d81259bb2d86ebc664de167becce377b48ac01e2b6'),
    ):
        module = modules[name]
        offset = module.off(start)
        assert hashlib.sha256(module.d[offset:offset + size]).hexdigest() == digest
        spans.append(dict(module=name, rva=hex(start), size=size, sha256=digest))

    importer = modules['Importer.dll']
    imports = {}
    for source, name in (
        (0x5e8e3, 'Engine.dll!?GetInstance@eCPortalAdmin@@SAAEAV1@XZ'),
        (0x5e8ec, 'Engine.dll!?GetPortalCells@eCPortalAdmin@@QEBAAEBV?$bTValArray@PEAVeCPortalCell_PS@@@@XZ'),
        (0x5eccc, 'SharedBase.dll!?ToLower@bCString@@QEAAXXZ'),
        (0x5ece0, 'SharedBase.dll!?Contains@bCString@@QEBA_NPEBDH@Z'),
        (0x5eef8, 'SharedBase.dll!?Contains@bCString@@QEBA_NPEBDH@Z'),
        (0x5ef2f, 'Engine.dll!?LoadMesh@eCResource2@@SAPEAVeCMeshResource2@@AEBVbCString@@W4eEResourceLoadMode@@@Z'),
        (0x5ef88, 'Engine.dll!?GetPositionData@eCMeshResource2@@QEBA?AV?$eTVertexBufferArray@VbCVector@@@@_N@Z'),
        (0x5efae, 'Engine.dll!?GetNormalData@eCMeshResource2@@QEBA?AV?$eTVertexBufferArray@VbCVector@@@@_N@Z'),
        (0x5f0e6, 'SharedBase.dll!?SetIdentity@bCMatrix@@QEAAXXZ'),
        (0x5f100, 'SharedBase.dll!?LookAt@bCMatrix@@QEAAXAEBVbCVector@@0@Z'),
        (0x5f131, 'SharedBase.dll!?Invalidate@bCBox@@QEAAXXZ'),
        (0x5f13f, 'SharedBase.dll!?GetInverted@bCMatrix@@QEBA?AV1@XZ'),
        (0x5f15f, 'SharedBase.dll!??DbCVector@@QEBA?AV0@AEBVbCMatrix@@@Z'),
        (0x5f18d, 'SharedBase.dll!??XbCVector@@QEAAAEAV0@AEBVbCMatrix@@@Z'),
        (0x5f19c, 'SharedBase.dll!?Merge@bCBox@@QEAAXAEBVbCVector@@@Z'),
        (0x5f262, 'SharedBase.dll!?SetFrustum@bCFrustum@@QEAAXAEBVbCBox@@@Z'),
        (0x5f26f, 'SharedBase.dll!?Transform@bCFrustum@@QEAAXAEBVbCMatrix@@@Z'),
        (0x62900, 'Engine.dll!?GetCount@eCVertexBufferArray@@QEBAKXZ'),
        (0x73189, 'SharedBase.dll!?SetIdentity@bCMatrix@@QEAAXXZ'),
        (0x731d8, 'SharedBase.dll!?Find@bCString@@QEBAHPEBDH_N@Z'),
        (0x732cf, 'SharedBase.dll!??DbCMatrix@@QEBA?AV0@AEBV0@@Z'),
        (0x732e3, 'SharedBase.dll!??DbCMatrix@@QEBA?AV0@AEBV0@@Z'),
        (0x732ef, 'SharedBase.dll!??4bCMatrix@@QEAAAEAV0@AEBV0@@Z'),
    ):
        offset = importer.off(source)
        assert importer.d[offset:offset + 2] == b'\xff\x15'
        slot = source + 6 + struct.unpack_from('<i', importer.d, offset + 2)[0]
        assert importer.iat[slot] == name
        imports[hex(source)] = name

    calls = {}
    for source, expected in ((0x5e976, 'ff90b0020000'), (0x5ea69, '41ff91b8020000'),
                             (0x5ea8d, '41ff91b8020000'), (0x5eaa7, '41ff91b8020000')):
        offset = importer.off(source)
        assert importer.d[offset:offset + len(expected) // 2].hex() == expected
        calls[hex(source)] = expected
    engine = modules['Engine.dll']
    vtables = {}
    for name, expected in (
        ('eCPortalCell_PS', (0x6789b0, 0x6789a0)),
        ('eCPortalRoom_PS', (0x679f60, 0x679fe0)),
        ('eCOccluder_PS', (0x6763c0, 0x676530)),
    ):
        base = next(address for address, export in engine.exports.items() if export == f'??_7{name}@@6B@')
        targets = tuple(address - engine.base for address in struct.unpack_from('<QQ', engine.d, engine.off(base + 0x2b0)))
        assert targets == expected
        vtables[name] = dict(intersects=hex(targets[0]), add_portal_to=hex(targets[1]))
    for address, marker in ((0xd7278, '_portalhull'), (0xd4b04, 'portal')):
        assert importer.cstr(importer.off(address)) == marker
    for row in range(4):
        assert importer.cstr(importer.off(0xd8ab0 + 16 * row)) == f'*TM_ROW{row} '
    for address in (0x5f151, 0x73252):
        displacement, = struct.unpack_from('<i', importer.d, importer.off(address) + 3)
        assert address + 7 + displacement == 0x1251c0
    threshold, = struct.unpack_from('<I', importer.d, importer.off(0xec8d0))
    assert threshold == 0x3a83126f
    return dict(modules=digests, spans=spans, imports=imports, calls=calls, vtables=vtables,
                normal_tolerance_bits=threshold)


def vertex_streams(data):
    # MS02 payload contains the D3D declaration and inline primary vertex buffer.
    assert data.startswith(b'GR01MS02')
    payload, length = struct.unpack_from('<II', data, 16)
    assert payload + length == len(data) and payload >= 40 and length >= 204
    offsets = {}
    for stream, offset, type_, method, usage, index in struct.iter_unpack('<HHBBBB', data[payload:payload + 128]):
        if type_ == 17:
            break
        if (stream, type_, method, index) == (0, 2, 0, 0) and usage in (0, 3):
            assert usage not in offsets
            offsets[usage] = offset
    header = payload + 128
    size, stride = (struct.unpack_from('<I', data, header + at)[0] for at in (0, 16))
    start = header + 76
    assert set(offsets) == {0, 3} and stride and size and size % stride == 0
    assert max(offsets.values()) + 12 <= stride and start + size <= len(data)
    arrays = [[struct.unpack_from('<3f', data, position + offsets[usage])
               for position in range(start, start + size, stride)] for usage in (0, 3)]
    assert all(math.isfinite(component) for array in arrays for point in array for component in point)
    return arrays


def cli_json(cli, game, *args):
    output = subprocess.run([str(cli), *args, '--game', str(game), '--json'],
                            check=True, capture_output=True).stdout
    return json.loads(output)


def mounted_markers(cli, game, directory):
    for entry in cli_json(cli, game, 'vfs', 'portal'):
        name = Path(entry['path']).name.casefold()
        if not (name.endswith('._xmsh') and 'portal' in name and '_portalhull' not in name):
            continue
        source = Path(entry['source'])
        if source.is_file():
            data = source.read_bytes()
        else:
            archive, member = entry['source'].rsplit(':', 1)
            output = directory / name
            subprocess.run([str(cli), 'pak-extract', archive, member, str(output), '--game', str(game)],
                           check=True, capture_output=True)
            data = output.read_bytes()
        assert len(data) == entry['size'], entry['path']
        yield entry['path'], data


class MarkerMath:
    matrix = c.c_float * 16

    def __init__(self, game, threshold_bits):
        helpers = runpy.run_path(str(HERE / 'check-portal-bsp-split.py'))
        self.frustum = runpy.run_path(str(HERE / 'check-portal-frustum.py'))['FrustumMath'](helpers, game)
        self.bits, self.read_float = (helpers[key] for key in ('bits', 'read_float'))
        self.threshold = self.read_float(threshold_bits)
        bind = self.frustum.shared.bind
        self.identity = bind('?SetIdentity@bCMatrix@@QEAAXXZ', None, [c.c_void_p])
        self.look_at = bind('?LookAt@bCMatrix@@QEAAXAEBVbCVector@@0@Z', None, [c.c_void_p] * 3)
        self.inverse = bind('?GetInverted@bCMatrix@@QEBA?AV1@XZ', c.c_void_p, [c.c_void_p] * 2)
        self.world_point = bind('??DbCVector@@QEBA?AV0@AEBVbCMatrix@@@Z', c.c_void_p, [c.c_void_p] * 3)
        self.local_point = bind('??XbCVector@@QEAAAEAV0@AEBVbCMatrix@@@Z', c.c_void_p, [c.c_void_p] * 2)
        self.invalidate = bind('?Invalidate@bCBox@@QEAAXXZ', None, [c.c_void_p])
        self.merge = bind('?Merge@bCBox@@QEAAXAEBVbCVector@@@Z', None, [c.c_void_p] * 2)
        self.set_frustum = bind('?SetFrustum@bCFrustum@@QEAAXAEBVbCBox@@@Z', None, [c.c_void_p] * 2)
        self.transform = bind('?Transform@bCFrustum@@QEAAXAEBVbCMatrix@@@Z', None, [c.c_void_p] * 2)

    def build(self, positions, normals, pose):
        first = next((i for i in range(1, len(normals))
                      if abs(normals[i][1]) < self.threshold), 0)
        second = next((i for i, n in enumerate(normals)
                       if abs(self.frustum.normal_dot((*normals[first], 0.), n)) < self.threshold), None)
        if second is None:
            return None
        point, plane = self.frustum.point, self.frustum.plane
        transform, axes, inverse = self.matrix(*pose), self.matrix(), self.matrix()
        self.identity(axes)
        self.look_at(axes, point(*normals[first]), point(*normals[second]))
        axes[12:15] = transform[12:15]
        box = (c.c_float * 6)()
        self.invalidate(box)
        self.inverse(axes, inverse)
        for position in positions:
            result = point()
            self.world_point(point(*position), result, transform)
            self.local_point(result, inverse)
            self.merge(box, result)
        frustum = (plane * 6)()
        self.set_frustum(frustum, box)
        self.transform(frustum, axes)
        corners = self.frustum.corners(frustum)
        assert all(math.isfinite(value) for row in [*frustum, *corners] for value in row)
        return frustum, corners, dict(normals=[first, second], axes_bits=self.bits(axes),
                                      local_box_bits=self.bits(box),
                                      planes=[self.bits(side) for side in frustum],
                                      corners=[self.bits(corner) for corner in corners])

    def probes(self):
        points = [(-2., -3., -5.), (2., 3., 5.)]
        normals = [(0., 1., 0.), (-1., 0., 0.)]
        turn = (0., 0., 1., 0., 0., 1., 0., 0., -1., 0., 0., 0., 10., 20., 30., 1.)
        results = {}
        for name, pose, expected in (
            ('identity', IDENTITY, [(-2., 2.), (-3., 3.), (-5., 5.)]),
            ('rotated_translated', turn, [(5., 15.), (17., 23.), (28., 32.)]),
        ):
            _, corners, report = self.build(points, normals, pose)
            extents = [(min(p[i] for p in corners), max(p[i] for p in corners)) for i in range(3)]
            assert extents == expected and report['normals'] == [1, 0]
            results[name] = report
        assert self.build(points, [(1., 0., 0.)] * 2, IDENTITY) is None
        return results


def stored_tree(node, planes, arithmetic):
    polygons = []
    for polygon in node['polygons']:
        polygons.append((len(planes), [arithmetic.frustum.point(*map(arithmetic.read_float, vertex))
                                       for vertex in polygon['vertices']]))
        planes.append(arithmetic.frustum.plane(*map(arithmetic.read_float, polygon['plane_bits'])))
    if not node['leaf']:
        # The stored splitter plane and the source polygon plane agree on the reviewed room tree.
        assert arithmetic.bits(planes[polygons[0][0]]) == node['plane_bits']
    children = [stored_tree(node[side], planes, arithmetic) if node[side] is not None else None
                for side in ('negative', 'positive')]
    return polygons, *children


def link_targets(hits):
    if len(hits) == 1:
        return [(hits[0], None)]
    if len(hits) == 2:
        first, second = hits
        return [(first, second), (second, first)]
    return []


def check_preview(arithmetic, preview, streams, trees):
    poses = {name: tuple(map(arithmetic.read_float, bits))
             for name, bits in preview['poses'].items()}
    assert poses['identity'] == IDENTITY and len(poses) == 3
    assert set(preview['markers']) == set(streams)
    counts = Counter()
    for samples, mounted in ((preview['markers'], True), (preview['fixtures'], False)):
        for name, sample in samples.items():
            if mounted:
                positions, normals = streams[name]
                assert sample['positions'] == [arithmetic.bits(p) for p in positions], name
                assert sample['normals'] == [arithmetic.bits(n) for n in normals], name
            else:
                positions, normals = ([tuple(map(arithmetic.read_float, bits)) for bits in sample[key]]
                                      for key in ('positions', 'normals'))
            assert set(sample['volumes']) == set(poses)
            for pose, matrix in poses.items():
                result = arithmetic.build(positions, normals, matrix)
                rust = sample['volumes'][pose]
                if result is None:
                    assert rust is None, (name, pose)
                    counts['skipped_volumes'] += 1
                    continue
                sides, corners, geometry = result
                assert rust is not None, (name, pose)
                for key, value in geometry.items():
                    assert rust['geometry'][key] == value, (name, pose, key, rust['geometry'][key], value)
                counts['mounted_volumes' if mounted else 'fixture_volumes'] += 1
                room_inputs = trees if mounted else {}
                assert set(rust['rooms']) == set(map(str, room_inputs))
                for entity, (tree, planes) in room_inputs.items():
                    fragments = []
                    arithmetic.frustum.collect(tree, planes, sides, corners, fragments)
                    opening = arithmetic.frustum.opening(fragments, planes, sides)
                    expected = [[index, [arithmetic.bits(point) for point in vertices]]
                                for index, vertices in fragments]
                    got = rust['rooms'][str(entity)]
                    assert got['fragments'] == expected, (name, pose, entity, 'fragments')
                    assert got['opening'] == opening, (name, pose, entity, 'opening')
                    counts['room_queries'] += 1
                    counts['clipped_fragments'] += len(fragments)
                    counts['openings'] += opening is not None
    return dict(counts)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', required=True, type=Path)
    parser.add_argument('--cli', required=True, type=Path)
    parser.add_argument('--rooms', required=True, type=Path)
    parser.add_argument('--links', required=True, type=Path)
    parser.add_argument('--preview', action='store_true',
                        help='compare the Rust marker_preview in the room survey')
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    game = args.game.resolve()
    cli = args.cli.resolve()
    report = check_code(game)
    arithmetic = MarkerMath(game, report['normal_tolerance_bits'])
    rooms = json.loads(args.rooms.read_bytes())
    links = json.loads(args.links.read_bytes())
    assert rooms['files'] == links['exact_documents'] == 3092
    stored_links = [link for cell in links['cells'] for link in cell['links']]
    testlevel = {cell['entity']: cell for cell in links['cells']
                 if '/Testlevel/' in cell['path'] and cell['class'] == 'eCPortalRoom_PS'}
    trees = {}
    for key, room in rooms['room_trees'].items():
        if '/Testlevel/' in key and room['stored'] is not None:
            entity = int(key.rsplit('#', 1)[1].split('/', 1)[0])
            planes = []
            trees[entity] = (stored_tree(room['stored'], planes, arithmetic), planes)
    assert len(trees) == 9 and set(trees) == set(testlevel)
    markers, intersections, streams = {}, Counter(), {}
    with tempfile.TemporaryDirectory(dir=args.out.resolve().parent) as directory:
        for name, data in mounted_markers(cli, game, Path(directory)):
            positions, normals = vertex_streams(data)
            if args.preview:
                streams[name] = (positions, normals)
            volume = arithmetic.build(positions, normals, IDENTITY)
            if volume is None:
                markers[name] = dict(vertices=len(positions), no_orthogonal_normal=True)
                continue
            sides, corners, geometry = volume
            hits = {}
            for entity, (tree, planes) in trees.items():
                fragments = []
                arithmetic.frustum.collect(tree, planes, sides, corners, fragments)
                if fragments:
                    opening = arithmetic.frustum.opening(fragments, planes, sides)
                    hits[entity] = dict(fragments=len(fragments), opening=opening)
            intersections[len(hits)] += 1
            appends = 0
            identical = 0
            for entity, other in link_targets(list(hits)):
                opening = hits[entity]['opening']
                if opening is None:
                    continue
                target = testlevel[other]['guid'] if other is not None else None
                appends += 1
                identical += sum(link['target_guid'] == target and link['points'] == opening['corners']
                                 and link['normal'] == opening['normal'] for link in testlevel[entity]['links'])
            markers[name] = dict(vertices=len(positions), sha256=hashlib.sha256(data).hexdigest(),
                                 identity_volume=geometry, room_hits=hits, appends=appends, exact_stored_links=identical)
    assert len(markers) == 13
    cases = [link_targets(list(range(count))) for count in range(4)]
    assert cases == [[], [(0, None)], [(0, 1), (1, 0)], []]
    scene_entities = cli_json(cli, game, 'entities', 'Testlevel/_Level/Levelmesh_Testlevel_01_PortalOccluder.lrent')
    placement_names = cli_json(cli, game, 'find', 'Testlevel_Portal_')
    source_files = cli_json(cli, game, 'vfs', '.ase')
    report.update(exact_documents=rooms['files'], probes=arithmetic.probes(), markers=markers,
                  identity_hit_counts=intersections, stored_links=len(stored_links),
                  testlevel_links=sum(len(cell['links']) for cell in testlevel.values()),
                  cell_dispatch_probes=cases, marker_layer_entities=scene_entities,
                  named_marker_placements=placement_names, mounted_ase_paths=[file['path'] for file in source_files],
                  scope='Identity is an explicit test transform. Original marker placements are separate importer inputs.')
    if args.preview:
        report['marker_preview'] = check_preview(arithmetic, rooms['marker_preview'], streams, trees)
    arithmetic.frustum.shared.check_engine_absent()
    args.out.write_text(json.dumps(report, sort_keys=True, indent=2) + '\n', encoding='utf-8')
    print('Portal markers checked:', len(markers))


if __name__ == '__main__':
    main()
