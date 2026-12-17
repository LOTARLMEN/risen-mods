"""Pin the Rev.2045 actor getters and verify the crate rebuild and cold-load traces."""

import argparse
import hashlib
import json
from pathlib import Path
import runpy
import struct


def native_checks(game):
    root = Path(__file__).resolve().parents[1]
    pe_type = runpy.run_path(str(root/'tools/pe_disasm.py'))['PE']
    engine = pe_type(str(game/'bin/Engine.dll'))
    catalog = json.loads((root/'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    digest = hashlib.sha256(engine.d).hexdigest()
    assert digest == catalog['module_sha256']['Engine.dll']
    sites = {
        0x86a60: '488b4158c3',                   # owner's physics object
        0x5ef130: '488b4110c3',                  # physics object's actor
        0x5ef346: 'ff9098000000',               # actor shape count
        0x5ef367: 'ff90a0000000',               # actor shape array
        0x65bb76: '48899120010000488bd94885d27452',  # set or clear body binding
        0x65bb8b: 'ff90e8000000',               # native dynamic check
        0x6597df: '488b8920010000488b0148ffa070010000',  # mass getter dispatch
        0x6aadb0: '40534883ec304883795800488bd97548',  # existing object skips creation
        0x5efb33: '4c897f104885db74074c89bb20010000',  # clear actor on a currently attached body
        0x35b7b0: '488d05c13d4e00488bd7488906',  # constructor installs actor table
        0x35e2c0: '48837940000f95c0c3',          # dynamic iff SDK body exists
        0x6a4f89: 'ff90d8010000',               # add dispatches owner cache-out
        0x6a2581: 'ff90d8010000',               # remove dispatches owner cache-out
        0x6a97cc: 'e86fc8feff',                 # owner cache-out calls PrefetchAdmin
        0x6960a3: '85c87412',                   # skip processing exit if outside range
        0x6960b3: 'ff90e8010000',               # PrefetchAdmin dispatches processing exit
        0x69d9a6: 'e9c5b50000',                 # dynamic entity forwards to geometry exit
        0x6a8ff0: '836328ef488b6c24304d85f6740741837e3801753c',  # clear processing bit, test collider range
        0x6a9021: 'e86a69f4ff',                 # geometry exit destroys physics object
        0x6a9039: '48c7435800000000',           # geometry exit clears owner slot
        0x6a8f0d: 'e89e1e0000',                 # processing entry requests physics creation
        0x5f0425: '41397424287513',              # test Static collider group before checking the application
        0x5f15a8: 'ff9010050000403ac60f8588eeffff400fb6cee981',  # app flag selects forced static creation
        0x5f1349: '4084ff0f8528010000',          # skip the body descriptor on the forced static branch
    }
    for rva, encoded in sites.items():
        expected = bytes.fromhex(encoded)
        offset = engine.off(rva)
        assert engine.d[offset:offset+len(expected)] == expected, hex(rva)
    tables = {
        0x83f578: {0x98: 0x35dee0, 0xa0: 0x35e1d0, 0xe8: 0x35e2c0, 0x170: 0x35ddc0},
        0x9cfcb0: {0x1d8: 0x6a97b0, 0x1e8: 0x69d8d0},
    }
    for table, slots in tables.items():
        for slot, rva in slots.items():
            assert struct.unpack_from('<Q', engine.d, engine.off(table+slot))[0] == engine.base+rva
    return dict(engine_sha256=digest, sites=len(sites), vtable_slots=sum(map(len, tables.values())))


def check_capture(path):
    capture = json.loads(path.read_text(encoding='utf-8-sig'))
    assert capture['ok'], capture
    keys = ('step', 'body', 'actor', 'binding', 'same', 'same_box', 'mass', 'processing')
    states = [tuple(row[k] for k in keys) for row in capture['stages']]
    assert states == [
        ('initial', 0, 'static', 0, 0, 1, 0, 1),
        ('create_with_static', 0, 'static', 0, 1, 1, 0, 1),
        ('added', 1, 'none', 0, 0, 0, 0, 0),
        ('create_with_static_group', 1, 'static', 1, 0, 1, 0, 0),
        ('destroyed_with_body', 1, 'none', 0, 0, 0, 0, 0),
        ('create_with_dynamic_group', 1, 'dynamic', 1, 0, 0, 25, 0),
        ('removed', 0, 'dynamic', 1, 1, 0, 25, 0),
        ('create_after_remove', 0, 'dynamic', 0, 1, 0, 25, 0),
        ('destroyed', 0, 'none', 0, 0, 0, 0, 0),
        ('restored', 0, 'static', 0, 0, 1, 0, 0),
    ], states
    assert all(state['cached'] == 1 for state in capture['stages'])
    return capture['stages']


def check_cold_load(path):
    rows = json.loads(path.read_text(encoding='utf-8-sig'))
    keys = ('body', 'group', 'creator_date_matches')
    authored = [(row['case'], *(row['authored'][key] for key in keys)) for row in rows]
    assert authored == [
        ('stock', False, 1, True),
        ('static_with_body', True, 1, True),
        ('dynamic_with_body', True, 2, True),
        ('dynamic_with_stale_creator_date', True, 2, False),
        ('dynamic_without_body', False, 2, True),
    ], authored
    assert len({row['guid'] for row in rows}) == len(rows)
    for row in rows:
        assert row['authored']['guid'] == row['guid']
        live = row['live']
        assert live['ok'] and live['creator'] == '{32996769-CFC3-4447-8103-17E3DDD84DA2}'
        assert live['shape_group'] == 1 and live['cached'] == live['processing'] == 1
    keys = ('body', 'body_mass', 'flags', 'group', 'actor', 'actor_mass', 'binding')
    active = [(row['case'], *(row['live'][key] for key in keys)) for row in rows]
    assert active == [
        ('stock', 0, 0, 0, 1, 'static', 0, 0),
        ('static_with_body', 1, 25, 126, 1, 'static', 0, 1),
        ('dynamic_with_body', 1, 25, 126, 2, 'dynamic', 25, 1),
        ('dynamic_with_stale_creator_date', 0, 0, 0, 1, 'static', 0, 0),
        ('dynamic_without_body', 0, 0, 0, 2, 'static', 0, 0),
    ], active
    return rows


def check_shape_filters(directory):
    def read(name):
        return json.loads((directory / f'{name}.json').read_text(encoding='utf-8-sig'))

    cold = {row['case']: row for row in read('cold')}
    authored = [(row['authored']['group'], row['authored']['shape_groups']) for row in cold.values()]
    assert authored == [(1, [1]), (2, [1]), (2, [2]), (2, [1, 2]), (2, [1, 2])], authored
    keys = ('body', 'flags', 'mass', 'group', 'shapes', 'shape_group', 'physical_shape_group')
    active = {case: [row['physics'][key] for key in keys] for case, row in cold.items()}
    assert active == {
        'stock': [False, 0, 0, 1, 1, 1, 0],
        'static_shape': [True, 126, 25, 2, 1, 1, 0],
        'dynamic_shape': [True, 126, 25, 2, 1, 2, 0],
        'dual_shapes': [True, 126, 25, 2, 2, 1, 2],
        'dual_shapes_with_stale_creator_date': [False, 0, 0, 1, 1, 1, 0],
    }, active
    assert all(row['authored']['guid'] == row['entity']['guid'] == row['guid'] and
               row['physics']['ok'] and row['entity']['processing'] and row['entity']['pos'][1] == 500
               for row in cold.values())
    released = read('released')
    assert [row['case'] for row in released] == ['static_shape', 'dynamic_shape', 'dual_shapes']
    assert all(row['release']['ok'] and row['release']['gravity'] and row['release']['flags'] == 0
               and row['guid'] == row['release']['guid'] == cold[row['case']]['guid'] for row in released)

    def positions(sample):
        rows = read(f'settle-{sample}')
        assert all(row['guid'] == row['entity']['guid'] == cold[row['case']]['guid'] for row in rows)
        return {row['case']: row['entity']['pos'][1] for row in rows}

    first, second = positions(1), positions(2)
    assert second['static_shape'] < first['static_shape'] - 100 and second['static_shape'] < -300
    for case in ('stock', 'dual_shapes_with_stale_creator_date'):
        assert first[case] == second[case] == 500
    supports = {}
    for case in ('dynamic_shape', 'dual_shapes'):
        assert abs(second[case] + 2.1) <= 1 and abs(second[case] - first[case]) <= 0.5
        hero = read(f'hero-{case}')
        assert hero['guid'] == cold[case]['guid'] and hero['teleport']['ok']
        floor = hero['floor']
        assert floor['ok'] and floor['standing'] and floor['current_ground'] == floor['goal_ground']
        assert abs(floor['hero_y'] - floor['floor_y']) <= 1
        assert abs(hero['object_after']['pos'][1] - second[case]) <= 0.5
        supports[case] = floor['current_ground']
        assert abs(floor['floor_y'] - (68.66 if case == 'dual_shapes' else -0.97)) <= 1
    assert supports['dynamic_shape'] == '{7B4519F5-9C0E-44DD-9722-1AD98C6E8550}'
    assert supports['dual_shapes'] == cold['dual_shapes']['guid']
    return dict(cold_physics=active, static_shape_falls_through=True, supported_by=supports)


def check_creator_refresh(directory):
    def read(name):
        return json.loads((directory / f'{name}.json').read_text(encoding='utf-8-sig'))

    cold = {row['case']: row for row in read('cold')}
    authored = {case: [row['authored'][key] for key in ('body_mass', 'shape_groups', 'creator_date_matches')]
                for case, row in cold.items()}
    assert authored == {
        'stock_stale_pair': [35, [1, 2], False],
        'dedicated_equal_without_pair': [None, [1], True],
        'dedicated_stale_without_pair': [None, [1], False],
        'dedicated_equal_pair': [35, [1, 2], True],
        'dedicated_stale_pair': [35, [1, 2], False],
    }, authored
    keys = ('body', 'flags', 'mass', 'group', 'shapes', 'shape_group', 'physical_shape_group')
    active = {case: [row['physics'][key] for key in keys] for case, row in cold.items()}
    assert active == {
        'stock_stale_pair': [False, 0, 0, 1, 1, 1, 0],
        'dedicated_equal_without_pair': [False, 0, 0, 1, 1, 1, 0],
        'dedicated_stale_without_pair': [True, 126, 25, 2, 2, 1, 2],
        'dedicated_equal_pair': [True, 126, 35, 2, 2, 1, 2],
        'dedicated_stale_pair': [True, 126, 25, 2, 2, 1, 2],
    }, active
    stock = '{32996769-CFC3-4447-8103-17E3DDD84DA2}'
    dedicated = cold['dedicated_equal_without_pair']['authored']['creator']
    assert dedicated != stock
    for case, row in cold.items():
        assert row['authored']['guid'] == row['entity']['guid'] == row['guid']
        assert row['entity']['pos'][1] == 500 and row['entity']['ok'] and row['physics']['ok']
        node, = row['template']['nodes']
        assert row['template']['ok'] and node['collider'] and node['set_count'] == 4 + row['physics']['body']
        assert node['creator'] == row['authored']['creator'] == (stock if case == 'stock_stale_pair' else dedicated)

    released = read('released')
    restored = ['dedicated_stale_without_pair', 'dedicated_equal_pair', 'dedicated_stale_pair']
    assert [row['case'] for row in released] == restored
    assert all(row['release']['ok'] and row['release']['gravity'] and row['release']['flags'] == 0
               and row['guid'] == row['release']['guid'] == cold[row['case']]['guid'] for row in released)
    for sample in (1, 2):
        positions = read(f'settle-{sample}')
        assert len(positions) == len(cold)
        for row in positions:
            assert row['guid'] == row['entity']['guid'] == cold[row['case']]['guid']
            assert abs(row['entity']['pos'][1] - (-2.1 if row['case'] in restored else 500)) <= 1
    for case in restored:
        hero = read(f'hero-{case}')
        floor = hero['floor']
        assert hero['teleport']['ok'] and abs(hero['object_after']['pos'][1] + 2.1) <= 1
        assert floor['ok'] and floor['standing'] and abs(floor['hero_y'] - 68.66) <= 1
        assert floor['current_ground'] == floor['goal_ground'] == hero['guid'] == cold[case]['guid']
    return dict(creator=dedicated, cold_physics=active, landed_and_supported_hero=restored)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    parser.add_argument('--capture', action='append', type=Path, default=[])
    parser.add_argument('--cold-load-capture', action='append', type=Path, default=[])
    parser.add_argument('--shape-filter-run', action='append', type=Path, default=[])
    parser.add_argument('--creator-refresh-run', action='append', type=Path, default=[])
    args = parser.parse_args()
    report = native_checks(args.game)
    if args.capture:
        runs = [check_capture(path) for path in args.capture]
        assert all(run == runs[0] for run in runs)
        report.update(captures=len(runs), stages=runs[0])
    if args.cold_load_capture:
        runs = [check_cold_load(path) for path in args.cold_load_capture]
        assert all(run == runs[0] for run in runs)
        report.update(cold_load_captures=len(runs), cold_load_states=runs[0])
    if args.shape_filter_run:
        runs = [check_shape_filters(path) for path in args.shape_filter_run]
        assert all(run == runs[0] for run in runs)
        report.update(shape_filter_runs=len(runs), shape_filters=runs[0])
    if args.creator_refresh_run:
        runs = [check_creator_refresh(path) for path in args.creator_refresh_run]
        assert all(run == runs[0] for run in runs)
        report.update(creator_refresh_runs=len(runs), creator_refresh=runs[0])
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2)+'\n', encoding='utf-8')
    print(f"Body actors: {report['sites']} native sites, {report['vtable_slots']} slots, "
          f"{len(args.capture)} rebuild captures, {len(args.cold_load_capture)} cold-load captures, "
          f"{len(args.shape_filter_run)} shape-filter runs, {len(args.creator_refresh_run)} creator-refresh runs")


if __name__ == '__main__':
    main()
