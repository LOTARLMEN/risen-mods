"""Verify Rev.2045 collider queue dispatch and optional Testlevel_Plane captures."""

import argparse
import ctypes as c
import hashlib
import json
from pathlib import Path
from runpy import run_path
import struct


ROOT = Path(__file__).resolve().parents[1]
ENGINE_SHA256 = '89ff6dcc07053e876948b02faa3a098fc66b9443d7e0c7e5525ecaa7a7b07c76'
PINS = {
    0x5EA789: '4488afcb000000e82b8fffff',  # mark pending and fetch
    0x5E3769: 'c683cb00000001',  # mark fetched
    0x5E7DB4: '80b9cb00000000751d',  # skip lock check after fetch
    0x5E7DC9: 'ff906004000084c07507',  # test SDK lock availability
    0x5F18A5: '80b8cb00000000755b',  # immediate path after fetch
    0x5F18BA: 'ff906004000084c07545',  # immediate path if SDK lock is available
    0x3019F9: '488b4920e83ed3fdff',  # SDK lock attempt
    0x301A06: '488b4b20e8a1d3fdff',  # release after success
    0x2DED57: 'f00fb17a28741bff158c4d5200488b1339422c740d',  # also accept lock owner
    0x2DEDBF: 'f0440fb14228',  # clear SDK lock flag
    0x5F18D7: '488d8b20010000488d542420e8c8f7bdff488d8ba0020000ba22000000e8c7f6bdff',
    0x5F4E85: '418b872801000085c00f8e',  # skip empty queue
    0x5F4EA0: '498b8f20010000489848c1e005488d51e84803d0488b4c08e0e8d26bffff',  # use last request
    0x5F4F2A: '41ff8f280100',  # decrement request count
    0x5F4F38: '85c00f8f60ffffff',  # repeat until empty
    0x5F528D: '49c747080000000049c7471000000000',  # clear command array
}
CAPSULE_PINS = {
    0x083FB0: '488d4153c3',  # Identify the disabled flag used by the callback.
    0x6512D8: '8b6b4885ed0f84af000000807b53010f84a50000004883bb88000000000f8497000000',
    0x5F1811: '8543287425488b4b584885c9741c',  # Choose the default buffer when detached.
    0x5F1878: '4883b98802000000498bf8488bf2488bd90f84a7000000',  # Require an attached actor.
    0x5F1898: '84c00f8496000000',  # Require a valid box.
    0x5EBBE6: 'ff90d8000000',  # Cast the native capsule.
    0x5EBC2A: 'ff9040010000',  # Set radius before reading it back.
    0x5EBC4C: 'ff9048010000',
    0x5EBC66: '0f2fce7731',  # Clamp the cylinder height.
    0x5EBC87: 'ff9048010000',
    0x5EBCA2: 'ff9050010000',
    0x40F250: '488b4930488b0148ffa080010000',  # Radius getter.
    0x410470: '488b4930488b0148ffa088010000',  # Height getter.
}
SPHERE_PINS = {
    0x5EBB19: 'ba01000000488b01ff90d8000000',
    0x5EBB35: 'ff15ad922100f30f5905a55a4000498bcef30f59c7',
    0x5EBB4D: 'ff9338010000',
    0x5EAB60: '488991a8000000c3',
    0x654874: '83eb017423',
    0x6548BF: 'e86c05a3ff',
}
MESH_PINS = {
    0x5EBB0F: 'ff5340',  # Move the live shape before attempting primitive casts.
    0x5EBB19: 'ba01000000488b01ff90d8000000',
    0x5EBB5F: 'ba02000000488b01ff90d8000000',
    0x5EBBDE: 'ba03000000488b01ff90d8000000',
    0x5EBBEC: '488bd84885c00f84b5000000',  # On a non-primitive, skip every resize.
    0x414140: '488b4930488b0148ffa098020000',  # Fetch the convex mesh.
    0x415280: '488b4930488b0148ffa0b8020000',  # Fetch the triangle mesh.
}
RESOURCE_FIXTURES = {
    1: ('Obj_Dec_Ship_01', 'triangle_mesh', 'Obj_Dec_Ship_01_COL._xcom'),
    6: ('Obj_EVT_Story_Oldmine_01', 'convex_hull', 'Obj_EVT_Story_Oldmine_01_CV._xcom'),
}


def check_dispatch(binary, capsule, sphere, mesh=False):
    pe = run_path(str(ROOT / 'tools/pe_disasm.py'))['PE'](str(binary / 'Engine.dll'))
    assert hashlib.sha256(pe.d).hexdigest() == ENGINE_SHA256
    pins = PINS | CAPSULE_PINS if capsule else PINS
    if sphere:
        pins = pins | SPHERE_PINS
    if mesh:
        pins = pins | MESH_PINS
    for address, expected in pins.items():
        offset = pe.off(address)
        assert pe.d[offset:offset + len(expected) // 2].hex() == expected, hex(address)
    table = {0x288: 0x2FFD50, 0x460: 0x3019F0, 0x468: 0x308D10, 0x478: 0x2FE510}
    for slot, target in table.items():
        assert struct.unpack_from('<Q', pe.d, pe.off(0x836918 + slot))[0] == pe.base + target
    assert struct.unpack_from('<I', pe.d, pe.off(0x5F52BC + 0x22 * 4))[0] == 0x5F4E85
    report = dict(pins=len(pins), sdk_slots=len(table), opcode=34, handler='0x5f4e85', order='last-to-first')
    if capsule:
        getters = {0x58: 0x40A840, 0x148: 0x40F250, 0x158: 0x410470}
        for slot, target in getters.items():
            assert struct.unpack_from('<Q', pe.d, pe.off(0x8535D8 + slot))[0] == pe.base + target
        report['capsule_getters'] = len(getters)
    if sphere:
        slots = {0x58: 0x40A840, 0xD8: 0x40A960, 0x138: 0x4100B0, 0x140: 0x40F250}
        for slot, target in slots.items():
            assert struct.unpack_from('<Q', pe.d, pe.off(0x853070 + slot))[0] == pe.base + target
        report['sphere_slots'] = len(slots)
    if mesh:
        for vtable, get_mesh in ((0x854328, 0x414140), (0x854878, 0x415280)):
            slots = {0x58: 0x40A840, 0xD8: 0x40A960, 0x140: get_mesh}
            for slot, target in slots.items():
                assert struct.unpack_from('<Q', pe.d, pe.off(vtable + slot))[0] == pe.base + target
        report['mesh_slots'] = 6
    return report


def load(path):
    return json.loads(path.read_text(encoding='utf-8-sig'))


def check_samples(binary, run, replay, kind=3):
    helpers = run_path(str(ROOT / 'tools/check-portal-bsp-split.py'))
    shared = helpers['SharedMath'](binary)
    read, bits = helpers['read_float'], helpers['bits']
    box, matrix, vector = c.c_float * 6, c.c_float * 16, c.c_float * 3
    pair = [c.c_void_p, c.c_void_p]
    invert = shared.bind('?GetInverted@bCMatrix@@QEBA?AV1@XZ', c.c_void_p, pair)
    transform = shared.bind('?Transform@bCBox@@QEAAXAEBVbCMatrix@@@Z', None, pair)
    scale = shared.bind('?Scale@bCBox@@QEAAXM@Z', None, [c.c_void_p, c.c_float])
    center = shared.bind('?GetCenter@bCBox@@QEBAXAEAVbCVector@@@Z', None, pair)
    scaled = shared.bind('?GetScaled@bCVector@@QEBA?AV1@M@Z', c.c_void_p, pair + [c.c_float])
    f32 = lambda value: c.c_float(value).value
    cm = f32(0.01)

    cleanup = load(run / 'cleanup.json')
    assert cleanup['game_closed'] and cleanup['settings_restored']
    assert load(run / 'world.json')['world'] == 'Testlevel_Plane'
    log = ''
    if not replay:
        log = (run / 'RisenMods.log').read_text(encoding='utf-8-sig')
        versions = ('0.9.35', '0.9.36', '0.9.37', '0.9.38', '0.9.39', '0.9.40')
        if kind == 3:
            versions += ('0.9.34',)
        assert 'Risen Test Start 0.2 (dev)' in log
        assert any(f'verbs {version} loaded' in log for version in versions)
    samples = load(run / 'samples.json')
    orders = [(), ('local',), ('tree', 'local'), ('local', 'tree'), ('tree', 'local'), ()]
    tall_replay = kind == 4 and any(
        f'verbs {version} loaded' in log for version in ('0.9.37', '0.9.38', '0.9.39', '0.9.40')
    )
    if tall_replay:
        orders.extend([('tall',), ()])
    mesh = kind in RESOURCE_FIXTURES
    if mesh:
        expected_name, expected_kind, expected_resource = RESOURCE_FIXTURES[kind]
        assert load(run / 'spawn.json')['name'] == expected_name
        template = load(run / 'template.json')
        assert template['name'] == expected_name
        render, = template['resources']
        assert render['kind'] == 'static_render_mesh'
        shape_set, = template['collision_sets']
        shape, = shape_set['shapes']
        assert shape['kind'] == expected_kind and shape['resource_index'] == 0 and shape['adapt_mode'] == 0
        assert shape['resource']['path'].endswith('/' + expected_resource)
        assert shape['resource']['selected_mesh']['resource_index'] == 0
        local_header = render['resource_bounds']
        orders.extend([('local',), ('tree',), ()])
    assert len(samples) == len(orders)
    if kind == 5:
        setup = load(run / 'sphere.json')
        assert setup['ok'] and setup['kind'] == 5 and setup['shapes'] == 2
        assert setup['initial'] == samples[0]['value']['live_before']
        assert setup['initial'][3:] == bits([f32(12.0 * cm), 0.0, 0.0])
        max_extend = shared.bind('?GetMaxExtend@bCBox@@QEBAMXZ', c.c_float, [c.c_void_p])

        def sphere_radius(bounds):
            return f32(f32(max_extend(bounds) * 0.25) * cm)

    after, center_deltas = [], []
    mesh_centers = []
    immediate = 0
    clamped = 0
    tall_height = None
    callback_threads = set()
    for row, order in zip(samples, orders):
        sample = row['value']
        assert sample.get('kind', 3) == kind
        assert sample['ok'] and sample['outer_before'] == sample['outer_after']
        if mesh:
            assert sample['mesh_retained'] is True
            constructed = box(*local_header)
            assert bits(constructed) == sample['local']
            transform(constructed, matrix(*map(read, sample['matrix'])))
            assert bits(constructed) == sample['tree']
        if not order:
            assert row['mode'] == 'off' and sample['queue_before'] == 0
            assert sample['mode_restored'] and sample['scale_restored']
            assert sample['live_before'] == sample['live_after']
            continue
        if mesh and row['mode'] in ('local', 'tree'):
            source, = order
            assert row['mode'] == source and sample['mode'] == (1 if source == 'local' else 2)
            assert sample['queue_before'] == 0 and sample['queued'] is None
            assert sample['mode_restored'] and sample['scale_restored']
            immediate += 1
            live_after = sample['live_after']
        else:
            live_after = sample['after']
            use_fixture = order == ('tall',)
            active_replay = replay or use_fixture
            active_prefix = 'replay' if active_replay else 'queued'
            assert row['mode'] == active_prefix + '-' + '-'.join(order) == sample['order']
            assert sample['replay'] == active_replay and sample['restored'] and sample['remaining'] == 0
            if not active_replay:
                assert sample['locked'] and sample['fetched']
                assert sample['lock_owner'] > 0 and sample['callback_thread'] > 0
                assert sample['lock_owner'] != sample['callback_thread']
                callback_threads.add(sample['callback_thread'])
            assert sample['before'] == sample['before_execute']
            assert sample['opcodes'] == [34] * len(order) and sample['queued_count'] == len(order)
        selected = []
        for source in order:
            if source == 'tall':
                tall = [-20.0, 0.0, -15.0, 20.0, 200.0, 15.0]
                assert sample['fixture_box'] == bits(tall)
                bounds = box(*tall)
            else:
                bounds = box(*map(read, sample[source]))
            if source == 'tree':
                inverse = matrix()
                invert(matrix(*map(read, sample['matrix'])), inverse)
                transform(bounds, inverse)
            scale(bounds, 0.5 if source == 'tree' else 1.5)
            selected.append(bounds)
        if 'queued_count' in sample:
            assert sample['queued'] == [bits(value) for value in selected] + [None] * (2 - len(order))

        first = selected[0]
        center_cm, center_m = vector(), vector()
        center(first, center_cm)
        scaled(center_cm, center_m, cm)
        dimensions = [f32(f32(f32(first[i + 3] - first[i]) * 0.25) * cm) for i in range(3)]
        if kind == 4:
            radius = max(dimensions[0], dimensions[2])
            radius_readback = read(sample['after'][3])
            assert sample['after'][3] == bits([radius])[0]
            cylinder = f32(dimensions[1] - f32(radius_readback * 2.0))
            minimum = f32(0.001)
            clamped += cylinder < minimum
            expected_geometry = [radius, max(minimum, cylinder), 0.0]
            if use_fixture:
                assert cylinder > minimum
                tall_height = read(sample['after'][4])
            if len(selected) == 2:
                other = selected[1]
                other_radius = max(f32(f32(f32(other[i + 3] - other[i]) * 0.25) * cm)
                                   for i in (0, 2))
                assert radius != other_radius
        elif kind == 5:
            radius = sphere_radius(first)
            expected_geometry = [radius, 0.0, 0.0]
            if len(selected) == 2:
                assert radius != sphere_radius(selected[1])
        elif mesh:
            expected_geometry = [0.0] * 3
            mesh_centers.append(live_after[:3])
        else:
            expected_geometry = dimensions
        assert live_after[3:] == bits(expected_geometry)
        center_deltas.append(max(abs(a - b) for a, b in zip(center_m, map(read, live_after[:3]))))
        after.append(live_after[3:])
    if kind in (3, 5):
        assert after[0] == after[2] != after[1] == after[3]
    if mesh:
        local, tree, pair_local, pair_tree, now_local, now_tree = mesh_centers
        assert local == pair_local == now_local and tree == pair_tree == now_tree and local != tree
    assert max(center_deltas) <= 2e-6
    if not replay:
        assert len(callback_threads) == 1
    shared.check_engine_absent()
    report = dict(run=run.name, active_cases=len(after), mode_zero_cases=orders.count(()),
                  max_center_delta_metres=max(center_deltas))
    if not replay:
        report['callback_requests'] = sum(map(len, orders)) - int(tall_replay) - immediate
    if kind == 4:
        report['fixture'] = load(run / 'spawn.json')['name']
        report['capsule_radius_and_height_reads'] = len(after)
        report['clamped_heights'] = clamped
        if tall_replay:
            report['tall_replay_height_metres'] = tall_height
    if kind == 5:
        report['sphere_radius_reads'] = len(after)
    if kind == 3 and not replay and any(f'verbs {v} loaded' in log for v in ('0.9.39', '0.9.40')):
        checks = ('disabled', 'missing_shape', 'without_flag', 'without_object', 'invalid_box')
        attachment = load(run / 'attachment.json')
        assert attachment == dict.fromkeys(('ok', *checks), True)
        report['attachment_holds'] = len(checks)
    if mesh:
        report.update(fixture=expected_name, mesh_identity_reads=len(samples), immediate_cases=immediate,
                      constructed_owner_box_matches=2 * len(samples))
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    parser.add_argument('--replay', nargs='*', type=Path, default=[])
    parser.add_argument('--queued', nargs='*', type=Path, default=[])
    parser.add_argument('--capsule', nargs='*', type=Path, default=[])
    parser.add_argument('--sphere', nargs='*', type=Path, default=[])
    parser.add_argument('--sphere-dispatch', action='store_true')
    parser.add_argument('--mesh-dispatch', action='store_true')
    parser.add_argument('--triangle', nargs='*', type=Path, default=[])
    parser.add_argument('--convex', nargs='*', type=Path, default=[])
    args = parser.parse_args()
    binary = args.game.resolve() / 'bin'
    report = dict(dispatch=check_dispatch(binary, capsule=bool(args.capsule), sphere=bool(args.sphere) or args.sphere_dispatch,
                                          mesh=bool(args.triangle or args.convex or args.mesh_dispatch)),
                  replays=[check_samples(binary, run, replay=True) for run in args.replay])
    if args.queued:
        report['queued'] = [check_samples(binary, run, replay=False) for run in args.queued]
    if args.capsule:
        report['capsules'] = [check_samples(binary, run, replay=False, kind=4) for run in args.capsule]
    if args.sphere:
        report['spheres'] = [check_samples(binary, run, replay=False, kind=5) for run in args.sphere]
    if args.triangle:
        report['triangles'] = [check_samples(binary, run, replay=False, kind=1) for run in args.triangle]
    if args.convex:
        report['convexes'] = [check_samples(binary, run, replay=False, kind=6) for run in args.convex]
    args.out.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(f"Collider queue: {report['dispatch']['pins']} native sites, {len(args.replay)} replays, "
          f"{len(args.queued)} box, {len(args.capsule)} capsule, {len(args.sphere)} sphere, "
          f"{len(args.triangle)} triangle and {len(args.convex)} convex contention runs")


if __name__ == '__main__':
    main()
