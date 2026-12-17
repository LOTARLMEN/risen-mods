"""Check occluder frustum selection and reciprocal room openings against Rev.2045."""
import argparse
from collections import Counter
import ctypes as c
import hashlib
import json
from pathlib import Path
import runpy
import struct


HERE = Path(__file__).parent
SPANS = {
    'Engine.dll': (
        (0x6763c0, 0x166, '19fa40eb7ea31aeb723614cb00a3c0a536ffe4fa40af72d35feed343db57d6fb'),
        (0x7d69a0, 0x24, 'b4c3f125798dc91154547ea061102474232a042627740a827fea0799bd9b09bf'),
        (0x69eec0, 8, '58dedcc4d426488bd2ad1a5930deb5fb9d26bc628808085b48916ef100ebd381'),
        (0x6a63a0, 8, '529aac76e6fbb78c47117a26af085ff5feb23cc7ad552b85ada512f1b21d96c7'),
    ),
    'SharedBase.dll': (
        (0x80b90, 5, 'd61900956eb74e9f953165981efe2841ccb7563921a92e2c2d6a284822d05f45'),
        (0x81100, 0x10d, '448cf72e87a8c33c97b04c5632026bbb0679dc9780473287e2dd30724f0e8129'),
        (0x82600, 5, '6eef26d8fc74e7c6c9b7b3e5eb1ddbe1eb52c4c9a79ae10e6e20434990007149'),
        (0x82470, 0x17c, '9b4667bde15084c0d2b049cba542489771e4edfbaf19dbf837712bf2d980eee4'),
        (0x30050, 0x5d, '894d4e20b96db72fc8ed783f8981a2ff193a25bdb7bbd98d7ea348c4c4ea84bb'),
        (0x23e40, 0x3a, 'c9ebce4bc1b473409ab4fbfe964fbdded605365f69eb9eafd103c02dc2d45fe0'),
    ),
}


def check_dispatch(game):
    PE = runpy.run_path(str(HERE / 'pe_disasm.py'))['PE']
    modules = {name: PE(str(game / 'bin' / name)) for name in SPANS}
    spans = []
    for name, reviewed in SPANS.items():
        module = modules[name]
        for address, size, digest in reviewed:
            offset = module.off(address)
            assert hashlib.sha256(module.d[offset:offset + size]).hexdigest() == digest
            spans.append(dict(module=name, rva=hex(address), size=size, sha256=digest))
    engine = modules['Engine.dll']
    imports = {}
    for site, export in (
        (0x6763fb, '?IsValid@bCBox@@QEBA_NXZ'),
        (0x67641b, '?Intersects@bCFrustum@@QEBA_NAEBVbCBox@@@Z'),
        (0x6764dd, '?Intersects@bCFrustum@@QEBA_NAEBVbCTriangle@@@Z'),
        (0x676605, '?GetInverted@bCVector@@QEBA?AV1@XZ'),
    ):
        offset = engine.off(site)
        assert engine.d[offset:offset + 2] == b'\xff\x15'
        slot = site + 6 + struct.unpack_from('<i', engine.d, offset + 2)[0]
        assert engine.iat[slot] == 'SharedBase.dll!' + export
        imports[hex(site)] = export
    type_names = {}
    for site, rva, name in (
        (0x67655f, 0xc04690, '.?AVeCPortalRoom_PS@@'),
        (0x676569, 0xc046b8, '.?AVeCPortalCell_PS@@'),
    ):
        offset = engine.off(site)
        assert site + 7 + struct.unpack_from('<i', engine.d, offset + 3)[0] == rva
        assert engine.cstr(engine.off(rva) + 16) == name
        type_names[hex(rva)] = name
    offset = engine.off(0x676575)
    assert engine.d[offset] == 0xe8
    assert 0x67657a + struct.unpack_from('<i', engine.d, offset + 1)[0] == 0x7d69a0
    vtables = {}
    for name, slot, targets in (
        ('eCDynamicEntity', 0x260, (0x69eec0,)),
        ('eCGeometryEntity', 0x260, (0x6a63a0,)),
        ('eCOccluder_PS', 0x2b0, (0x6763c0, 0x676530)),
    ):
        rva = next(address for address, export in engine.exports.items() if export == f'??_7{name}@@6B@')
        actual = struct.unpack_from('<' + 'Q' * len(targets), engine.d, engine.off(rva + slot))
        assert tuple(value - engine.base for value in actual) == targets
        vtables[name] = dict(slot=hex(slot), targets=list(map(hex, targets)))
    return dict(spans=spans, imports=imports, type_names=type_names, vtables=vtables)


def check_selection(frusta, frustum_math):
    box = c.c_float * 6
    triangle = frustum_math.point * 3
    frustum = frustum_math.plane * 6
    read = frustum_math.read_float
    bind = frustum_math.shared.bind
    valid = bind('?IsValid@bCBox@@QEBA_NXZ', c.c_bool, [c.c_void_p])
    intersects_box = bind('?Intersects@bCFrustum@@QEBA_NAEBVbCBox@@@Z', c.c_bool, [c.c_void_p] * 2)
    intersects_triangle = bind('?Intersects@bCFrustum@@QEBA_NAEBVbCTriangle@@@Z', c.c_bool, [c.c_void_p] * 2)
    counts = Counter()
    for key, cell in frusta.items():
        owner = box(*map(read, cell['owner_box']))
        assert valid(owner), key
        vertices = [frustum_math.point(*map(read, p)) for p in cell['positions']]
        triangles = [triangle(*(vertices[i] for i in indices)) for indices in cell['triangles']]
        assert len(cell['cases']) == 10
        counts.update(vertices=len(vertices), triangles=len(triangles))
        for name, sample in cell['cases'].items():
            volume = frustum(*(frustum_math.plane(*map(read, p)) for p in sample['planes']))
            if not intersects_box(volume, owner):
                expected = None
                counts['outside_owner_box'] += 1
            else:
                expected = next((i for i, tri in enumerate(triangles)
                                 if intersects_triangle(volume, tri)), None)
                counts['triangle_miss' if expected is None else 'triangle_hit'] += 1
            assert sample['triangle'] == expected, (key, name, sample['triangle'], expected)
            counts['queries'] += 1
    cube = frustum((1, 0, 0, 1), (-1, 0, 0, 1), (0, 1, 0, 1), (0, -1, 0, 1),
                   (0, 0, 1, 1), (0, 0, -1, 1))
    # All three points have x+y > 2. The native per-face test still accepts them.
    assert intersects_triangle(cube, triangle((2, 0.5, 0.5), (0.5, 2, 0.5), (2, 2, 0.5)))
    assert intersects_triangle(cube, triangle((1, 0, 0), (1, 0.5, 0), (1, 0, 0.5)))
    assert not intersects_triangle(cube, triangle((2, 0, 0), (2, 1, 0), (2, 0, 1)))
    assert not valid(box(*([read(0x7f7fffff)] * 3 + [read(0xff7fffff)] * 3)))
    return dict(counts)


def check_openings(survey, helpers, oracle, frustum_math, area):
    invert = frustum_math.shared.bind('?GetInverted@bCVector@@QEBA?AV1@XZ',
                                      c.c_void_p, [c.c_void_p] * 2)
    read = frustum_math.read_float
    counts = Counter()
    for key, room in survey['room_trees'].items():
        planes, polygons = helpers['mesh_polygons'](survey['room_inputs'][key])
        tree = oracle['indexed_tree'](helpers, frustum_math.shared, planes, polygons)
        for name, sample in room['frusta'].items():
            frustum_math.check(tree, planes, sample, (key, name))
            opening = sample['opening']
            reciprocal = sample.get('reciprocal')
            counts['queries'] += 1
            if opening is None:
                assert reciprocal is None, (key, name)
                continue
            normal = frustum_math.point(*map(read, opening['normal']))
            inverted = frustum_math.point()
            invert(normal, inverted)
            corners = [frustum_math.point(*map(read, p)) for p in opening['corners']]
            expected = dict(opening=dict(opening, normal=frustum_math.bits(inverted),
                                         corners=opening['corners'][::-1]), area=area(*corners))
            assert reciprocal == expected, (key, name, reciprocal, expected)
            counts['openings'] += 1
            counts['area_differs_after_reversal'] += expected['area'] != area(*reversed(corners))
    return dict(counts)


def check_archive(links):
    cells = {cell['guid']: cell for cell in links['cells']}
    counts = Counter()
    for cell in cells.values():
        if cell['class'] != 'eCOccluder_PS':
            continue
        counts['owners'] += 1
        for link in cell['links']:
            target = cells[link['target_guid']]
            assert target['class'] == 'eCPortalRoom_PS'
            matches = [peer for peer in target['links']
                       if peer['target_guid'] == cell['guid'] and peer['points'][::-1] == link['points']]
            assert matches, cell['guid']
            flipped = [bits ^ 0x80000000 for bits in link['normal']]
            assert any(peer['normal'] == flipped for peer in matches), cell['guid']
            counts['reversed_geometry'] += 1
            counts['same_stored_area'] += any(peer['stored_area'] == link['stored_area'] for peer in matches)
            counts['matches_native_pre_reversal_area'] += link['stored_area'] == link['reversed_point_area']
    return dict(counts)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', required=True, type=Path)
    parser.add_argument('--survey', required=True, type=Path)
    parser.add_argument('--links', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    game = args.game.resolve()
    helpers = runpy.run_path(str(HERE / 'check-portal-bsp-split.py'))
    oracle = runpy.run_path(str(HERE / 'check-portal-frustum.py'))
    portal_links = runpy.run_path(str(HERE / 'check-portal-links.py'))
    code = oracle['check_code'](game, helpers)
    link_code = portal_links['check_code'](game)
    dispatch = check_dispatch(game)
    native = oracle['FrustumMath'](helpers, game)
    shared, _, area = portal_links['arithmetic'](game)
    survey = json.loads(args.survey.read_bytes())
    links = json.loads(args.links.read_bytes())
    assert survey['files'] == links['exact_documents'] == 3092
    assert len(survey['occluder_frusta']) == 39 and len(survey['room_trees']) == 9
    report = dict(exact_documents=survey['files'], dispatch=dispatch, frustum_code=code,
                  link_code=link_code, selection=check_selection(survey['occluder_frusta'], native),
                  openings=check_openings(survey, helpers, oracle, native, area),
                  archive=check_archive(links))
    native.shared.check_engine_absent()
    shared.check_engine_absent()
    args.out.write_text(json.dumps(report, sort_keys=True, indent=2) + '\n', encoding='utf-8')
    print('Occluder checks:', report['selection'], report['openings'], report['archive'])


if __name__ == '__main__':
    main()
