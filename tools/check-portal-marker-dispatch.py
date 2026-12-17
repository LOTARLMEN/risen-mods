"""Check combined portal marker dispatch with pinned Rev.2045 code and SharedBase."""
import argparse
from collections import Counter
import ctypes as c
import json
from pathlib import Path
import runpy


HERE = Path(__file__).parent
FIXTURE_ORDERS = [[3], [0], [1], [2], [0, 1], [1, 0], [1, 1], [0, 2], [1, 0, 1]]


def check_cases(cases, markers, cells, arithmetic, link_targets, area):
    math = arithmetic.frustum
    read, bits = arithmetic.read_float, arithmetic.bits
    bind = math.shared.bind
    valid = bind('?IsValid@bCBox@@QEBA_NXZ', c.c_bool, [c.c_void_p])
    intersects_box = bind('?Intersects@bCFrustum@@QEBA_NAEBVbCBox@@@Z', c.c_bool, [c.c_void_p] * 2)
    intersects_triangle = bind('?Intersects@bCFrustum@@QEBA_NAEBVbCTriangle@@@Z', c.c_bool, [c.c_void_p] * 2)
    invert = bind('?GetInverted@bCVector@@QEBA?AV1@XZ', c.c_void_p, [c.c_void_p] * 2)
    counts = Counter()
    for case in cases:
        positions, normals = markers[case['marker']]
        volume = arithmetic.build(positions, normals, tuple(map(read, case['pose'])))
        counts['cases'] += 1
        if volume is None:
            assert case['output'] is None
            counts['skipped'] += 1
            continue
        frustum, corners, _ = volume
        hits = []
        room_clips = {}
        for index in case['order']:
            counts['queries'] += 1
            kind, geometry = cells[index]
            if kind == 'room':
                if geometry is None:
                    continue
                tree, planes = geometry
                polygons = []
                math.collect(tree, planes, frustum, corners, polygons)
                if polygons:
                    room_clips[index] = (polygons, planes)
                    hits.append(index)
                    counts['room_hits'] += 1
            else:
                owner, triangles = geometry
                if valid(owner) and intersects_box(frustum, owner) and any(
                        intersects_triangle(frustum, tri) for tri in triangles):
                    hits.append(index)
                    counts['occluder_hits'] += 1
        counts[('no_hits', 'outdoor', 'reciprocal', 'too_many')[min(len(hits), 3)]] += 1
        requests = link_targets(hits)
        outputs = []
        for source, target in requests:
            kind, _ = cells[source]
            clips = room_clips.get(source if kind == 'room' else target)
            opening = math.opening(*clips, frustum) if clips is not None else None
            geometry = None
            if opening is not None:
                points = [math.point(*map(read, point)) for point in opening['corners']]
                size = area(*points)
                assert size is not None
                if kind == 'occluder':
                    normal = math.point()
                    invert(math.point(*map(read, opening['normal'])), normal)
                    opening = dict(opening, normal=bits(normal), corners=opening['corners'][::-1])
                geometry = dict(opening=opening, area=size)
                counts[f'{kind}_openings'] += 1
            else:
                counts[f'{kind}_without_opening'] += 1
            outputs.append(geometry)
        expected = dict(requests=[list(request) for request in requests],
                        diagnostic=hits if len(hits) > 2 else [], openings=outputs)
        assert case['output'] == expected, (case, expected)
    return dict(counts)


def mounted_inputs(survey, replay, arithmetic, importer):
    def vectors(bits):
        return [tuple(map(arithmetic.read_float, point)) for point in bits]

    rooms, occluders = survey['room_trees'], survey['occluder_frusta']
    assert len(rooms) == 9 and len(occluders) == 39
    assert replay['cells'] == sorted([*rooms, *occluders])
    cells = []
    for key in replay['cells']:
        if key in rooms:
            planes = []
            tree = importer['stored_tree'](rooms[key]['stored'], planes, arithmetic)
            cells.append(('room', (tree, planes)))
        else:
            row = occluders[key]
            box = (c.c_float * 6)(*map(arithmetic.read_float, row['owner_box']))
            point = arithmetic.frustum.point
            positions = [point(*p) for p in vectors(row['positions'])]
            triangles = [(point * 3)(*(positions[i] for i in t)) for t in row['triangles']]
            cells.append(('occluder', (box, triangles)))
    preview = survey['marker_preview']
    markers = {key: (vectors(row['positions']), vectors(row['normals']))
               for key, row in preview['markers'].items()}
    assert len(markers) == 13 and len(replay['mounted']) == 117
    full_order = list(range(len(cells)))
    base_cases = [(name, pose, order) for name in sorted(markers) for pose in preview['poses'].values()
                  for order in (full_order, full_order[::-1])]
    actual_base = [(case['marker'], case['pose'], case['order']) for case in replay['mounted']
                   if case['pose'] in preview['poses'].values()]
    assert sorted(actual_base) == sorted(base_cases)
    return markers, cells


def fixtures(arithmetic):
    point, plane = arithmetic.frustum.point, arithmetic.frustum.plane
    flat = [point(-2., -2., 0.), point(2., -2., 0.), point(0., 2., 0.)]
    oblique = [point(0., 0., 0.), point(1., -1., 0.), point(0., 1., -1.)]
    n = arithmetic.read_float(0x3f13cd3a)
    cells = [('room', (([(0, flat)], None, None), [plane(0., -0., 1., 0.)])),
             ('occluder', ((c.c_float * 6)(-2., -2., 0., 2., 2., 0.), [(point * 3)(*flat)])),
             ('room', (([(0, oblique)], None, None), [plane(n, n, n, 0.)])),
             ('room', None)]
    return {'cube': ([(-1.,) * 3, (1.,) * 3], [(0., 1., 0.), (0., 0., 1.)])}, cells


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', required=True, type=Path)
    parser.add_argument('--survey', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    game = args.game.resolve()
    importer = runpy.run_path(str(HERE / 'check-portal-importer.py'))
    registration = runpy.run_path(str(HERE / 'check-portal-registration.py'))
    occluder = runpy.run_path(str(HERE / 'check-occluder-frustum.py'))
    portal = runpy.run_path(str(HERE / 'check-portal-links.py'))
    frustum = runpy.run_path(str(HERE / 'check-portal-frustum.py'))
    bsp = runpy.run_path(str(HERE / 'check-portal-bsp-split.py'))
    registration_code = registration['check_code'](game, importer)
    native = dict(registration=registration_code, occluder=occluder['check_dispatch'](game),
                  portal=portal['check_code'](game), frustum=frustum['check_code'](game, bsp))
    arithmetic = importer['MarkerMath'](game, registration_code['normal_tolerance_bits'])
    shared, _, area = portal['arithmetic'](game)
    survey = json.loads(args.survey.read_bytes())
    replay = survey['marker_dispatch']
    assert survey['files'] == 3092
    mounted = check_cases(replay['mounted'], *mounted_inputs(survey, replay, arithmetic, importer),
                          arithmetic, importer['link_targets'], area)
    assert mounted['occluder_hits'] >= 39 and mounted['room_hits'] > 0, mounted
    assert [case['order'] for case in replay['fixtures']] == FIXTURE_ORDERS
    checked_fixtures = check_cases(replay['fixtures'], *fixtures(arithmetic), arithmetic,
                                   importer['link_targets'], area)
    assert checked_fixtures['occluder_openings'] == 2 and checked_fixtures['too_many'] == 1
    shared.check_engine_absent()
    arithmetic.frustum.shared.check_engine_absent()
    report = dict(exact_documents=survey['files'], native=native, mounted=mounted, fixtures=checked_fixtures)
    args.out.write_text(json.dumps(report, sort_keys=True, indent=2) + '\n', encoding='utf-8')
    print('Portal marker dispatch checks:', mounted, checked_fixtures)


if __name__ == '__main__':
    main()
