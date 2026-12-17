"""Pin Mover host mode and complete LightStreaks/Vegetation cache boundary dependencies."""
import argparse
import ctypes as c
import hashlib
import json
import math
import os
from pathlib import Path
import runpy
import struct


def check_streak_notifications(binary, source, shared, widen):
    engine = c.WinDLL(str(binary / 'Engine.dll'), winmode=0x1100)
    ptr = c.c_void_p

    def exported(name, result, *args):
        function = getattr(engine, name)
        function.restype = result
        function.argtypes = args
        return function

    construct = exported('??0eCLightStreaks_PS@@QEAA@XZ', ptr, ptr)
    destroy = exported('??1eCLightStreaks_PS@@UEAA@XZ', None, ptr)
    read = exported('?OnRead@eCLightStreaks_PS@@UEAA_NAEAVbCIStream@@@Z', c.c_bool, ptr, ptr)
    write = exported('?OnWrite@eCLightStreaks_PS@@UEAA_NAEAVbCOStream@@@Z', c.c_bool, ptr, ptr)
    boundary = exported('?GetBoundary@eCLightStreaks_PS@@UEAAXAEAVbCBox@@_N@Z', None, ptr, ptr, c.c_bool)
    notify = exported('?OnNotifyPropertyValueChangedExitEx@eCLightStreaks_PS@@UEAA_NPEBD_N@Z',
                      c.c_bool, ptr, c.c_char_p, c.c_bool)
    set_max = exported('?SetMaxLenght@eCLightStreaks_PS@@QEAAXAEBM@Z', None, ptr, ptr)
    set_min = exported('?SetMinLenght@eCLightStreaks_PS@@QEAAXAEBM@Z', None, ptr, ptr)
    cache_in = exported('?OnCacheIn@eCLightStreaks_PS@@UEAAXXZ', None, ptr)
    cache_out = exported('?OnCacheOut@eCLightStreaks_PS@@UEAAXXZ', None, ptr)
    world_matrix = exported('?OnUpdatedWorldMatrix@eCLightStreaks_PS@@UEAAXAEBVbCMatrix@@0@Z', None, ptr, ptr, ptr)

    wire = bytes.fromhex(source['wire_hex'])
    version, polygon_count = struct.unpack_from('<HI', wire)
    assert version == 1 and polygon_count == source['polygon_count']
    assert polygon_count <= (len(wire) - 30) // 29
    invalidate = getattr(shared, '?Invalidate@bCBox@@QEAAXXZ')
    invalidate.restype = None
    invalidate.argtypes = [ptr]
    merge = getattr(shared, '?Merge@bCBox@@QEAAXAEBVbCVector@@@Z')
    merge.restype = None
    merge.argtypes = [ptr, ptr]
    polygon_box = (c.c_float * 6)()
    invalidate(polygon_box)
    vertex_count = 0
    offset = 6
    for _ in range(polygon_count):
        flag, count = struct.unpack_from('<BI', wire, offset + 24)
        assert flag == 1 and count <= (len(wire) - offset - 53) // 12
        start = offset + 29
        offset = start + count * 12
        for point in struct.iter_unpack('<3f', wire[start:offset]):
            assert all(math.isfinite(component) for component in point)
            merge(polygon_box, (c.c_float * 3)(*point))
        vertex_count += count
    assert offset + 24 == len(wire)
    assert list(struct.unpack_from('<6I', wire, offset)) == source['cached_bits']
    assert c.c_uint8.from_address(engine._handle + 0xc62560).value == 0

    streak = (c.c_uint64 * 32)()
    render_buffer_slots = slice(0x60 // 8, 0x70 // 8)
    io_callback = c.WINFUNCTYPE(c.c_uint32, ptr, ptr, c.c_uint32)

    def transfer(operation, reading):
        cursor = 0
        written = bytearray()
        overflow = False

        @io_callback
        def access(_stream, data, size):
            nonlocal cursor, overflow
            if cursor + size > len(wire):
                overflow = True
                return 0
            if reading and size:
                c.memmove(data, wire[cursor:cursor + size], size)
            elif size:
                written.extend(c.string_at(data, size))
            cursor += size
            return size

        table = (ptr * 2)(None, c.cast(access, ptr))
        stream = ptr(c.addressof(table))
        assert operation(streak, c.byref(stream)) and cursor == len(wire) and not overflow
        return bytes(written)

    released = []

    @c.WINFUNCTYPE(c.c_uint32, ptr)
    def release(address):
        released.append(address)
        return 0

    buffer_table = (ptr * 18)()
    buffer_table[0x88 // 8] = c.cast(release, ptr)
    buffers = [ptr(c.addressof(buffer_table)), ptr(c.addressof(buffer_table))]
    buffer_addresses = [c.addressof(buffer) for buffer in buffers]
    lengths = struct.unpack('<2f', struct.pack('<2I', *source['length_bits']))
    polygon_bits = list(struct.unpack('<6I', bytes(polygon_box)))
    assert polygon_bits == source['polygon_bits']
    widen(polygon_box, (c.c_float * 3)(*([lengths[0]] * 3)))
    widened_polygon = list(struct.unpack('<6I', bytes(polygon_box)))
    assert widened_polygon == source['widened_polygon_bits'] == source['cached_bits']
    matrices = [(c.c_float * 16)(*(0. if i % 5 else 1. for i in range(16))) for _ in range(2)]
    matrices[1][12] = 200.
    observations = []

    def confirm_cache():
        for flag in (False, True):
            box = (c.c_uint32 * 6)()
            boundary(streak, box, flag)
            assert list(box) == source['cached_bits']
        assert streak[0x50 // 8] & 0xffffffff == polygon_count
        assert transfer(write, reading=False) == wire

    def observe(name, operation, discard):
        released.clear()
        streak[render_buffer_slots] = buffer_addresses
        operation()
        assert released == (buffer_addresses if discard else []), name
        assert streak[render_buffer_slots] == ([0, 0] if discard else buffer_addresses), name
        confirm_cache()
        observations.append(dict(event=name, released_buffers=len(released), boundary_bits=source['cached_bits']))

    construct(streak)
    try:
        transfer(read, reading=True)
        confirm_cache()
        observe('SetMaxLenght', lambda: set_max(streak, c.byref(c.c_float(lengths[1]))), True)
        assert struct.unpack_from('<I', streak, 0x28) == (source['length_bits'][1],)
        observe('SetMinLenght', lambda: set_min(streak, c.byref(c.c_float(11.))), True)
        assert struct.unpack_from('<f', streak, 0x2c) == (11.,)
        observe('Mesh flag true', lambda: notify(streak, b'Mesh', True), True)
        observe('mesh flag false', lambda: notify(streak, b'mesh', False), True)
        for flag in (False, True):
            streak[0x70 // 8] = 1
            observe(f'MaterialResource flag {str(flag).lower()}',
                    lambda: notify(streak, b'MaterialResource', flag), False)
            assert streak[0x70 // 8] == 0
        observe('OnCacheIn', lambda: cache_in(streak), False)
        observe('OnCacheOut', lambda: cache_out(streak), True)
        observe('OnUpdatedWorldMatrix', lambda: world_matrix(streak, *matrices), False)
    finally:
        streak[render_buffer_slots] = [0, 0]
        destroy(streak)

    mesh = struct.unpack('<6f', struct.pack('<6I', *source['mesh_bits']))
    widened = []
    for length, expected in zip(lengths, source['rebuilt_bits'], strict=True):
        box = (c.c_float * 6)(*mesh)
        widen(box, (c.c_float * 3)(length, length, length))
        bits = list(struct.unpack('<6I', bytes(box)))
        assert bits == expected
        widened.append(bits)
    return dict(owner=source['owner'], mesh=source['mesh'], polygon_count=polygon_count,
                vertex_count=vertex_count, polygon_bits=polygon_bits, widened_polygon_bits=widened_polygon,
                wire_bytes=len(wire), wire_sha256=hashlib.sha256(wire).hexdigest(),
                events=observations, widening_cases=widened)


def check_live_streak_rebuild(paths, source, widen):
    snapshots = [json.loads(path.read_text(encoding='utf-8-sig')) for path in paths]
    events = ('initial', 'length_only', 'replacement', 'original_mesh', 'original_length')
    rebuilds = ('initial', 'replacement', 'original_mesh', 'original_length')
    outside_resource = []
    window_point_sets = set()
    for path, capture in zip(paths, snapshots, strict=True):
        assert capture['ok']
        initial, length_only, replacement, original_mesh, original_length = (
            capture[event] for event in events
        )
        assert [capture[event]['length'] for event in events] == [1800, 37, 37, 37, 1800]
        assert all(capture[event]['state'] == 3 for event in events)
        for event in rebuilds:
            sample = capture[event]
            resource = struct.unpack('<6f', struct.pack('<6I', *sample['resource']))
            box = (c.c_float * 6)(*resource)
            length = sample['length']
            widen(box, (c.c_float * 3)(length, length, length))
            assert list(struct.unpack('<6I', bytes(box))) == sample['cached'], event
            assert sample['bytes'] == 30 + 29 * sample['polygons'] + 12 * sample['vertices'], event
            vertices = struct.unpack('<6f', struct.pack('<6I', *sample['vertex_box']))
            if any(vertices[i] < resource[i] - .01 or vertices[i+3] > resource[i+3] + .01
                   for i in range(3)):
                outside_resource.append(dict(run=path.parent.name, event=event, vertex_box=vertices))
            if event != 'replacement':
                window_point_sets.add(sample['polygon_points'])
        assert {key: value for key, value in initial.items() if key not in ('before_state', 'length')} == {
            key: value for key, value in length_only.items() if key not in ('before_state', 'length')
        }
        assert initial['resource'] == original_mesh['resource'] == original_length['resource'] == source['mesh_bits']
        assert initial['cached'] == source['rebuilt_bits'][0] != source['cached_bits']
        assert original_mesh['cached'] == source['rebuilt_bits'][1] != initial['cached']
        assert original_length['cached'] == initial['cached']
        assert replacement['resource'] != initial['resource']
        assert [(capture[event]['polygons'], capture[event]['vertices']) for event in rebuilds] == [
            (16, 300), (63, 415), (16, 300), (16, 300)
        ]
    for event in events:
        for field in ('resource', 'cached', 'polygons', 'vertices', 'bytes'):
            assert snapshots[0][event][field] == snapshots[1][event][field], (event, field)
    return dict(runs=len(snapshots), boundary_snapshots=len(snapshots) * len(events),
                distinct_window_point_sets=len(window_point_sets),
                rebuilds_with_vertices_outside_resource=outside_resource,
                captures=snapshots)


def check_streak_array_growth(binary, shared):
    engine = c.WinDLL(str(binary / 'Engine.dll'), winmode=0x1100)

    class Vertices(c.Structure):
        _fields_ = [('table', c.c_void_p), ('data', c.c_void_p),
                    ('count', c.c_int32), ('capacity', c.c_int32)]

    resize = c.WINFUNCTYPE(None, c.POINTER(Vertices), c.c_int32, c.c_int32)(engine._handle + 0x9bbd0)
    instance = getattr(shared, '?GetInstance@bCMemoryAdmin@@SAAEAV1@XZ')
    instance.restype, instance.argtypes = c.c_void_p, []
    free = getattr(shared, '?Free@bCMemoryAdmin@@QEAAXPEAX@Z')
    free.restype, free.argtypes = None, [c.c_void_p, c.c_void_p]
    points = Vertices()
    neighbor = Vertices()
    records = []
    expected = b''
    try:
        for count in range(1, 129):
            previous_capacity, previous_data = points.capacity, points.data
            resize(c.byref(points), count, 0)
            assert points.count == count and points.data
            if count > previous_capacity:
                assert points.capacity == count + min(1024, max(4, previous_capacity // 8))
                records.append(dict(previous_count=count - 1, capacity=points.capacity,
                                    relocated=bool(previous_data and previous_data != points.data)))
            else:
                assert points.capacity == previous_capacity and points.data == previous_data
            assert c.string_at(points.data, len(expected)) == expected
            marker = struct.pack('<3f', count, -count, count * 2)
            c.memmove(points.data + len(expected), marker, len(marker))
            expected += marker
            resize(c.byref(neighbor), count, 0)
    finally:
        for array in (neighbor, points):
            if array.data:
                free(instance(), array.data)
    assert any(record['relocated'] for record in records)
    return dict(appends=points.count, growths=records)


def check_live_streak_owners(paths, live, source, shared, widen):
    transform = getattr(shared, '??XbCBox@@QEAAAEAV0@AEBVbCMatrix@@@Z')
    transform.restype, transform.argtypes = c.c_void_p, [c.c_void_p, c.c_void_p]
    captures = [json.loads(path.read_text(encoding='utf-8-sig')) for path in paths]
    assert captures[0]['matrix'] != captures[1]['matrix']
    initial = (c.c_float * 6).from_buffer_copy(struct.pack('<6I', *source['mesh_bits']))
    widen(initial, (c.c_float * 3)(200, 200, 200))
    initial_bits = list(struct.unpack('<6I', bytes(initial)))
    for capture in captures:
        assert capture['ok'] and capture['parent'] and capture['state'] == 3
        assert capture['initial_template_mesh'] and capture['initial_length'] == 1800
        entry, length_only, rebuild, explicit = (
            capture[event] for event in ('entry', 'length_only', 'rebuild', 'explicit_refresh')
        )
        assert entry == length_only and rebuild == explicit and entry['world_node'] != rebuild['world_node']
        assert entry['callback'] == initial_bits != source['cached_bits']
        expected = (c.c_float * 6).from_buffer_copy(struct.pack('<6I', *capture['resource']))
        widen(expected, (c.c_float * 3)(37, 37, 37))
        assert rebuild['callback'] == list(struct.unpack('<6I', bytes(expected)))
        matrix = (c.c_float * 16).from_buffer_copy(struct.pack('<16I', *capture['matrix']))
        for stage in (entry, rebuild):
            assert stage['local'] == stage['callback']
            box = (c.c_float * 6).from_buffer_copy(struct.pack('<6I', *stage['local']))
            transform(box, matrix)
            assert stage['world_node'] == stage['world_tree'] == list(struct.unpack('<6I', bytes(box)))

    rebuilds = ('initial', 'replacement', 'original_mesh', 'original_length')
    window, crate = set(), set()
    growths = mismatches = 0
    for capture in live['captures']:
        for event in rebuilds:
            sample = capture[event]
            (crate if event == 'replacement' else window).add(sample['without_tails'])
            assert sample['tail_mismatches'] == sample['growing_tail_mismatches']
            growths += sample['tail_growths']
            mismatches += sample['tail_mismatches']
    assert len(window) == len(crate) == 1 and window != crate
    assert 0 < mismatches <= growths
    return dict(owner_captures=captures, owner_snapshots=len(captures) * 4,
                growing_tail_appends=growths, growing_tail_mismatches=mismatches,
                distinct_payloads_without_tails={'window': len(window), 'crate': len(crate)})


def check_streak_clone_order(binary, source, shared, widen):
    engine = c.WinDLL(str(binary / 'Engine.dll'), winmode=0x1100)
    ptr = c.c_void_p

    def exported(module, name, result, *args):
        function = getattr(module, name)
        function.restype, function.argtypes = result, args
        return function

    factory = exported(engine, '?CreateObject@eCLightStreaks_PS@@SAPEAVbCObjectBase@@XZ', ptr)
    boundary = exported(engine, '?GetBoundary@eCLightStreaks_PS@@UEAAXAEAVbCBox@@_N@Z', None, ptr, ptr, c.c_bool)
    copy = exported(shared, '?CopyFrom@bCObjectBase@@UEAA?AW4bEDoNotOverwriteMethod@@AEBV1@_N@Z',
                    c.c_int, ptr, ptr, c.c_bool)
    release = exported(shared, '?ReleaseReference@bCObjectRefBase@@UEAAKXZ', c.c_uint32, ptr)
    string_construct = exported(shared, '??0bCString@@QEAA@PEBD@Z', ptr, ptr, c.c_char_p)
    string_text = exported(shared, '??BbCString@@QEBAPEBDXZ', c.c_char_p, ptr)
    native_notify = exported(engine, '?OnNotifyPropertyValueChangedExitEx@eCLightStreaks_PS@@UEAA_NPEBD_N@Z',
                             c.c_bool, ptr, c.c_char_p, c.c_bool)
    notify_type = c.WINFUNCTYPE(c.c_bool, ptr, c.c_char_p, c.c_bool)
    mesh_name = 'Obj_Streak_Window_Curch_01.xmsh'
    invalid_box = [0x7f7fffff] * 3 + [0xff7fffff] * 3
    property_order = ['Mesh', 'MaxLenght', 'MinLenght', 'MaterialResource',
                      'InnerConeScale', 'InnerLenghtScale', 'OuterConeScale', 'SupportPointLights']

    def max_length(obj):
        return c.c_float.from_address(obj + 0x28).value

    def box_bits(obj):
        box = (c.c_uint32 * 6)()
        boundary(obj, box, False)
        return list(box)

    def widened_bits(length):
        box = (c.c_float * 6).from_buffer_copy(struct.pack('<6I', *source['mesh_bits']))
        widen(box, (c.c_float * 3)(length, length, length))
        return list(struct.unpack('<6I', bytes(box)))

    cases = []
    donor_lengths = struct.unpack('<2f', struct.pack('<2I', *source['length_bits']))
    for donor_length in donor_lengths:
        donor, destination = factory(), factory()
        assert donor and destination
        try:
            assert string_text(donor + 0x20) in (None, b'')
            string_construct(donor + 0x20, mesh_name.encode('ascii'))
            c.c_float.from_address(donor + 0x28).value = donor_length
            c.memmove(donor + 0x78, struct.pack('<6I', *source['cached_bits']), 24)
            initial_length = max_length(destination)
            assert initial_length == 200.0 and box_bits(destination) == invalid_box
            assert c.c_void_p.from_address(destination + 0x10).value is None
            notifications = []

            @notify_type
            def observe(obj, name, flag):
                notifications.append(dict(name=name.decode('ascii'), flag=flag, max_length=max_length(obj),
                                          mesh=string_text(obj + 0x20).decode('ascii')))
                # The isolated process has no live resource manager. Suppress only the Mesh body.
                return True if name == b'Mesh' else native_notify(obj, name, flag)

            vptr = ptr.from_address(destination)
            original = vptr.value
            assert original == engine._handle + 0x9acab0
            table = (ptr * (0x248 // 8)).from_buffer_copy(c.string_at(original, 0x248))
            table[0xc8 // 8] = c.cast(observe, ptr)
            vptr.value = c.addressof(table)
            try:
                copy_result = copy(destination, donor, False)
            finally:
                vptr.value = original

            assert copy_result == 1
            assert [event['name'] for event in notifications] == property_order
            expected_lengths = [initial_length] + [donor_length] * (len(property_order) - 1)
            assert [event['max_length'] for event in notifications] == expected_lengths
            assert all(not event['flag'] and event['mesh'] == mesh_name for event in notifications)
            assert max_length(destination) == donor_length and box_bits(destination) == invalid_box
            assert box_bits(donor) == source['cached_bits']
            clone_bits = widened_bits(notifications[0]['max_length'])
            assert clone_bits != widened_bits(donor_length) and clone_bits != source['cached_bits']
            cases.append(dict(initial_length=initial_length, donor_length=donor_length,
                              notifications=notifications, destination_without_mesh_rebuild=invalid_box,
                              expected_successful_clone_bits=clone_bits))
        finally:
            release(destination)
            release(donor)
    return cases


def check_vegetation_grid_reader(binary, reinsertion=False):
    engine = c.WinDLL(str(binary / 'Engine.dll'), winmode=0x1100)

    def exported(name, result, *args):
        function = getattr(engine, name)
        function.restype = result
        function.argtypes = args
        return function

    ptr = c.c_void_p
    construct = exported('??0eCVegetation_Grid@@QEAA@XZ', ptr, ptr)
    destroy = exported('??1eCVegetation_Grid@@MEAA@XZ', None, ptr)
    read_grid = exported('?OnRead@eCVegetation_Grid@@UEAA_NAEAVbCIStream@@@Z', c.c_bool, ptr, ptr)
    get_box = exported('?GetBoundingBox@eCVegetation_Grid@@QEBAAEBVbCBox@@XZ', ptr, ptr)
    owner_box = exported('?GetBoundary@eCVegetation_PS@@MEAAXAEAVbCBox@@_N@Z', None, ptr, ptr, c.c_bool)
    get_rect = exported('?GetGridRect@eCVegetation_Grid@@QEBAAEBVbCRect@@XZ', ptr, ptr)
    cell_count = exported('?GetCellCount@eCVegetation_Grid@@QEBAHXZ', c.c_int32, ptr)
    get_node = exported('?GetNodeAt@eCVegetation_Grid@@QEBAPEAVeCVegetation_GridNode@@H@Z', ptr, ptr, c.c_int32)
    node_box = exported('?GetBoundingBox@eCVegetation_GridNode@@QEBAAEBVbCBox@@XZ', ptr, ptr)
    entry_count = exported('?GetEntryCount@eCVegetation_GridNode@@QEBAHXZ', c.c_int32, ptr)
    get_entry = exported('?GetEntry@eCVegetation_GridNode@@QEBAAEBUeSVegetationNodeEntry@@H@Z', ptr, ptr, c.c_int32)
    set_dimension = exported('?SetNodeDimension@eCVegetation_Grid@@QEAAXM@Z', None, ptr, c.c_float)
    update = exported('?UpdateBounds@eCVegetation_Grid@@QEAAX_N@Z', None, ptr, c.c_bool)

    def bits(box):
        return struct.unpack('<6I', struct.pack('<6f', *box))

    def snapshot(grid, owner):
        nodes = []
        for slot in range(cell_count(grid)):
            node = get_node(grid, slot)
            if node:
                entries = [c.string_at(get_entry(node, i), 44).hex() for i in range(entry_count(node))]
                bounds = struct.unpack('<6I', c.string_at(node_box(node), 24))
                nodes.append(dict(slot=slot, boundary_bits=bounds, entries=entries))
        boundary = (c.c_uint32 * 6)()
        owner_box(owner, boundary, False)
        assert tuple(boundary) == struct.unpack('<6I', c.string_at(get_box(grid), 24))
        return dict(rect=struct.unpack('<4i', c.string_at(get_rect(grid), 16)), nodes=nodes,
                    boundary_bits=tuple(boundary))

    def probe(version, rect, nodes, expected, stored=None, *, dimension=None, entries=None):
        entries = entries or {}
        data = struct.pack('<Hf4iI', version, 500., *rect, len(nodes))
        for slot, bounds in nodes:
            node_entries = entries.get(slot, ())
            data += struct.pack('<IH6fI', slot, 1, *bounds, len(node_entries)) + b''.join(node_entries)
        if stored is not None:
            data += struct.pack('<6f', *stored)
        offset = 0
        short_read = False

        @c.WINFUNCTYPE(c.c_uint32, ptr, ptr, c.c_uint32)
        def read(_stream, destination, length):
            nonlocal offset, short_read
            end = offset + length
            if end > len(data):
                short_read = True
                return 0
            if length:
                c.memmove(destination, data[offset:end], length)
            offset = end
            return length

        vtable = (ptr * 2)(None, c.cast(read, ptr))
        stream = ptr(c.addressof(vtable))
        grid = (c.c_uint64 * 32)()
        owner = (c.c_uint64 * 24)()
        # The fixture owner and resources expose only the fields used by the reviewed routines.
        mesh_bounds = [(1., 2., 4., 10., 20., 30.), (-3., -8., -2., 8., 10., 6.)]
        resources = [(c.c_uint64 * 20)() for _ in mesh_bounds]
        meshes = [(c.c_uint64 * 16)() for _ in mesh_bounds]
        for resource, mesh, boundary in zip(resources, meshes, mesh_bounds):
            struct.pack_into('<6f', resource, 0x70, *boundary)
            mesh[0x58 // 8] = c.addressof(resource)
        mesh_slots = (ptr * len(meshes))(*(c.addressof(mesh) for mesh in meshes))
        owner[0x38 // 8] = c.addressof(mesh_slots)
        owner[0x40 // 8] = len(mesh_slots)
        owner[0x90 // 8] = c.addressof(grid)
        construct(grid)
        grid[0x58 // 8] = c.addressof(owner)
        try:
            assert read_grid(grid, c.byref(stream)) and offset == len(data) and not short_read
            actual = struct.unpack('<6I', c.string_at(get_box(grid), 24))
            assert actual == bits(expected), (version, rect, actual)
            if dimension is not None:
                loaded = snapshot(grid, owner)
                set_dimension(grid, dimension)
                resized = snapshot(grid, owner)
                update(grid, False)
                refreshed = snapshot(grid, owner)
                update(grid, True)
                rebuilt = snapshot(grid, owner)
                return dict(version=version, stored_dimension=500., authored_dimension=dimension,
                            loaded=loaded, resized=resized, refreshed=refreshed, rebuilt=rebuilt)
        finally:
            destroy(grid)
        return dict(version=version, rect=rect, nodes=[(slot, bits(box)) for slot, box in nodes],
                    stored_bits=bits(stored) if stored is not None else None, boundary_bits=actual)

    maximum = struct.unpack('<f', bytes.fromhex('ffff7f7f'))[0]
    empty = (maximum,) * 3 + (-maximum,) * 3
    if reinsertion:
        def entry(mesh, position, scales):
            return struct.pack('<I3f4f2fI', mesh << 16, *position, 0., 0., 0., 1., *scales, 0xFFEEDDCC)

        nodes = [(0, (-999.,) * 3 + (999.,) * 3), (1, (-1000., -900., -900., 900., 900., 900.))]
        entries = {0: [entry(1, (-150., 7., -10.), (2., 0.5)), entry(0, (230., 5., 120.), (1., 1.))],
                   1: [entry(1, (-101., -3., -12.), (1., 2.))]}
        rect = (0, 0, 2, 1)
        old_union = (-1000., -999., -999., 999., 999., 999.)
        stored = (-2000.,) * 3 + (2000.,) * 3
        rebuilt_union = (-156., -19., -14., 240., 25., 150.)
        moved = [probe(1, rect, nodes, old_union, dimension=100., entries=entries),
                 probe(2, rect, nodes, stored, stored=stored, dimension=100., entries=entries)]
        for case in moved:
            assert case['resized']['boundary_bits'] == case['loaded']['boundary_bits']
            assert case['resized']['rect'] == (-1, 0, 3, 2)
            assert [(node['slot'], node['boundary_bits']) for node in case['resized']['nodes']] == [
                (0, bits((-156., -19., -14., -93., 17., 2.))),
                (7, bits((231., 7., 124., 240., 25., 150.))),
            ]
            assert sorted(entry for node in case['resized']['nodes'] for entry in node['entries']) == sorted(
                entry.hex() for values in entries.values() for entry in values)
            assert case['refreshed']['boundary_bits'] == bits(rebuilt_union)
            assert case['refreshed'] == case['rebuilt']
        same = probe(2, rect, nodes, stored, stored=stored, dimension=500., entries=entries)
        assert same['resized'] == same['loaded']
        assert same['refreshed']['boundary_bits'] == bits(old_union)
        assert same['rebuilt']['boundary_bits'] == bits(rebuilt_union)
        cleared = probe(1, rect, [], empty, dimension=100.)
        assert cleared['resized']['boundary_bits'] == bits(empty)
        assert cleared['refreshed']['boundary_bits'] == bits((-1.,) * 3 + (1.,) * 3)
        assert cleared['refreshed'] == cleared['rebuilt']
        return [*moved, same, cleared]

    populated = [(4, (0., -4., 3., 0., 2., 12.)), (1, (-100.,) * 6),
                 (1, (-0., -2., -8., -0., 10., 2.)), (5, empty)]
    stored = (10., 20., 30., 40., 50., 60.)
    return [probe(1, (1, 1, 0, 0), [], empty),
            probe(1, (-2, -1, 1, 1), populated, (-0., -4., -8., -0., 10., 12.)),
            probe(2, (0, 0, 3, 2), [(0, (0.,) * 6)], stored, stored=stored)]


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--game',type=Path,required=True)
    p.add_argument('--survey',type=Path,required=True)
    p.add_argument('--out',type=Path,required=True)
    p.add_argument('--grid-v1', action='store_true', help='also run the native grid reader on private data')
    p.add_argument('--grid-reinsertion', action='store_true', help='also check native dimension changes and refreshes')
    p.add_argument('--light-streaks', action='store_true', help='check native LightStreaks notifications using the surveyed payload')
    p.add_argument('--light-streaks-live', nargs=2, type=Path, metavar='CAPTURE',
                   help='compare two live mesh rebuild runs with the surveyed model and SharedBase')
    p.add_argument('--light-streaks-growth', action='store_true',
                   help='check the native polygon array growth on private allocations')
    p.add_argument('--light-streaks-owner', nargs=2, type=Path, metavar='CAPTURE',
                   help='verify attached-owner bounds and tail observations from two live runs')
    p.add_argument('--light-streaks-clone', action='store_true',
                   help='check factory defaults and descriptor notification order on private objects')
    args=p.parse_args();root=Path(__file__).resolve().parents[1]
    if args.light_streaks_owner and not args.light_streaks_live:
        p.error('--light-streaks-owner requires --light-streaks-live')
    PE=runpy.run_path(str(root/'tools/pe_disasm.py'))['PE'];binary=args.game.resolve()/'bin'
    hashes={'Engine.dll':'89ff6dcc07053e876948b02faa3a098fc66b9443d7e0c7e5525ecaa7a7b07c76',
            'Game.dll':'63d7c9a6df9dc69d9fe3f768dff840adcf8f402d32cd20326b647abf9e239fd3',
            'SharedBase.dll':'d7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'}
    modules={m:PE(str(binary/m)) for m in hashes}
    for m,pe in modules.items():assert hashlib.sha256(pe.d).hexdigest()==hashes[m],m
    engine=modules['Engine.dll'];game=modules['Game.dll'];sites=[];functions=[];vtables={}

    def check(at,code,meaning,module='Engine.dll'):
        pe=modules[module];expected=bytes.fromhex(code)
        assert pe.d[pe.off(at):pe.off(at)+len(expected)]==expected,(module,hex(at),meaning)
        sites.append(dict(module=module,rva=hex(at),bytes=code,meaning=meaning))

    def imported(at,fragment,meaning,jump=False):
        size=7 if jump else 6;check(at,'48ff25' if jump else 'ff15',meaning)
        target=at+size+struct.unpack_from('<i',engine.d,engine.off(at+size-4))[0]
        assert fragment in engine.iat[target],(hex(at),engine.iat[target]);sites[-1]['import']=engine.iat[target]

    def direct(at,target,meaning):
        check(at,'e8',meaning)
        assert at+5+struct.unpack_from('<i',engine.d,engine.off(at+1))[0]==target;sites[-1]['target']=hex(target)

    for at,n,digest in [
        (0x5d00a0,0xa6,'a373823461485afd1e8eeb8b9db22d8ceb46c4797fdcdb8b717af7ac5c5605f5'),
        (0x5c1bb0,0x11,'20682332010b491bc57d16887fdee88dfac997a8343272b98e089168e479463d'),
        (0x7077e0,0x18,'73cb47c26d56f708a9f4d1b9278226884075ec643b5bac8653ec53e409d22d74'),
        (0x5c1ce0,0x21a,'3a5418db9dce2552db6bd9ce317c22e68e79c2168f3cfc64cdf011fc7306bddf'),
        (0x702a60,0x11c,'35654208fc7b917e774c7506f7539d9d26507ae88b00789422c973be59135a5b'),
        (0x704680,0x136,'08d553af784c924050d0efc6cdb180a92b0452314d522a8020e3a90c08c0e72d'),
        (0x5c2d60,0x145,'37ec23d999ed584220c23bf755e24d3eec581803a9cb67fcb44980dc99ac97ab'),
        (0x5cf3d0,0x114,'dee6fd5bbd09eb6f15339bdeeab99600352d8d5b0840784b1b8cec645d4fd17b'),
        (0x5c1be0,0xfa,'895a2a8ad964c33a77bbfc641c9902f82f7c3fbe3d3fa0c0d81a2a9231015608'),
        (0x702970,0xea,'b5488ad9b5c7868debabeb1aa25f4ba05d65505878d5c88b8583b79c2aad5b73'),
    ]:
        assert hashlib.sha256(engine.d[engine.off(at):engine.off(at)+n]).hexdigest()==digest
        functions.append(dict(rva=hex(at),size=n,sha256=digest))
    for cls,target in [('eCMover_PS',0x5d00a0),('eCLightStreaks_PS',0x5c1bb0),('eCVegetation_PS',0x7077e0)]:
        vt=next(r for r,n in engine.exports.items() if n==f'??_7{cls}@@6B@')
        assert struct.unpack_from('<Q',engine.d,engine.off(vt+0x240))[0]-engine.base==target
        vtables[cls]=dict(rva=hex(vt),slot='0x240',target=hex(target))
    imported(0x5d00b3,'Invalidate@bCBox','Mover starts with invalid contribution')
    check(0x5d0124,'ff9008050000','Mover requires host virtual IsEditorRunning')
    check(0x5d012a,'3c0175eb','Mover adds animations only for true editor mode')
    check(0x5d00f0,'ff90f0000000','Each animation provides a virtual box, not an entity resource box')
    imported(0x5d00fe,'Merge@bCBox','Editor branch unions animation boxes')
    vt=next(r for r,n in game.exports.items() if n=='??_7gCGameApp@@6B@')
    thunk=struct.unpack_from('<Q',game.d,game.off(vt+0x508))[0]-game.base
    assert thunk==0x781c5b
    check(thunk,'ff25','Stock GameApp editor-mode thunk',module='Game.dll')
    target=thunk+6+struct.unpack_from('<i',game.d,game.off(thunk+2))[0]
    assert game.iat[target]=='Engine.dll!?IsEditorRunning@eCApplication@@UEBA_NXZ'
    check(0x4c1a90,'32c0c3','Stock application IsEditorRunning returns false')
    imported(0x5c1bba,'SetBox@bCBox','LightStreaks callback copies internal box +0x78',jump=True)
    imported(0x5c1ee4,'bCBox','LightStreaks OnRead ends with stored box into +0x78')
    imported(0x5c1cbb,'bCBox','LightStreaks writer preserves cached box after full polygon arrays')
    check(0x5c1aa0,'c20000','LightStreaks world-matrix callback is a stub')
    direct(0x5c1b2a,0x5c2d60,'Mesh property change rebuilds LightStreakPolys and its cache')
    direct(0x5c2db1,0x684050,'Streak rebuilding resolves mesh resource type2')
    imported(0x5c2e36,'SetBox@bCBox','Rebuild starts with resource Boundary +0x70')
    check(0x5c2e47,'f30f104628','MaxLenght at +0x28 selects all-axis widening')
    imported(0x5c2e67,'Widen@bCBox','Streak rebuild widens the resource box by MaxLenght')
    check(0x7077e3,'488b9190000000','Vegetation callback reads its grid pointer')
    check(0x7077ea,'4883c238','Vegetation grid Boundary is at +0x38')
    imported(0x7077f1,'SetBox@bCBox','Vegetation returns grid aggregate without PS-field expansion',jump=True)
    check(0x702b0f,'66837c245001','Grid reader distinguishes version1 node reconstruction')
    imported(0x702b1e,'bCBox','Grid version2 reads the trailing stored aggregate')
    imported(0x702b33,'Invalidate@bCBox','Grid version1 instead clears the aggregate')
    imported(0x702b57,'Merge@bCBox','Grid version1 unions each loaded node box')
    imported(0x702a3c,'bCBox','Current grid writer emits the trailing aggregate')
    check(0x704699,'7a06','SetNodeDimension does not skip rebuild on unordered float comparison')
    direct(0x70472e,0x7036c0,'Node-dimension changes reinsert every vegetation entry')
    direct(0x7062b4,0x704680,'Vegetation OnRead applies authored GridNodeSize after grid reading')
    check(0x5cacd0,'488bca48ff25','Base mover animation has an invalid box')
    check(0x5cde90,'488bca48ff25','Rotation-only mover callback has an invalid box')
    imported(0x5cd551,'Merge@bCBox','Keyframe editor boundary merges sampled Position key values')
    if args.grid_reinsertion:
        direct(0x70379d,0x705770,'Grid insertion updates the selected node')
        direct(0x7057e9,0x704cf0,'The inserted entry updates the node bounds')
        check(0x704d17,'4b8b04c8','Entry selects the mesh by high word')
        check(0x704d9e,'488d4f44','The entry contribution targets the node box')
        imported(0x703168,'Merge@bCBox','Explicit grid refresh merges node boxes into the aggregate')
        imported(0x7031c7,'SetBox@bCBox','Explicit grid refresh supplies the fallback box')
    if args.light_streaks or args.light_streaks_live:
        check(0x5c1ae0, '4584c0', 'Mesh lookup is gated by the notification flag')
        check(0xae865, '0fb608', 'The string comparison tests matching bytes', module='SharedBase.dll')
        direct(0x5c1b6a, 0x684050, 'Material notifications resolve resource type 1')
        direct(0x5c1b8c, 0x5c2400, 'Other notifications discard render buffers')
        check(0x171aac, '894728', 'The MaxLenght setter stores the float before notifying')
        direct(0x5c2da3, 0x5c2cf0, 'Mesh rebuilding clears the previous polygons')
        check(0x5c2df9, '837f3800', 'Final cache state zero skips the box copy and widening')
        direct(0x5c2e42, 0x5c2eb0, 'Polygon generation precedes box widening')
    if args.light_streaks_live:
        direct(0x5c2edb, 0x0dbcc0, 'Polygon generation reads the resource positions')
        direct(0x5c2eea, 0x0dbd80, 'Polygon generation reads the resource normals')
        check(0x5c2dca, '488b4f30', 'The native caller dereferences the result of the mesh dispatch')
        check(0x5c4a96, 'b990000000', 'The native LightStreaks factory allocates 144 bytes')
        mesh_table = next(r for r,n in engine.exports.items() if n == '??_7eCMeshResource2@@6B@')
        assert struct.unpack_from('<Q', engine.d, engine.off(mesh_table+0x108))[0] == engine.base+0x801f0
        check(0x801f0, '488bc1c3', 'The mesh virtual dispatch returns the resource itself')
    if args.light_streaks_growth or args.light_streaks_owner:
        check(0x5c3dad, 'f30f594b0c', 'The polygon computes its mean position separately from its vertices')
        check(0x5c3dce, '488b7b20ffc2', 'Tail insertion saves the current vertex address before incrementing count')
        direct(0x5c3dd4, 0x9bbd0, 'Tail insertion grows the vertex array if its count exceeds capacity')
        check(0x5c3df5, '8b07894491f48b4704894491f88b4708894491fc',
              'The appended vertex reads the first vertex through the address saved before growth')
        check(0x9bbec, '448b7114443bf2', 'The helper compares the old vertex capacity with the new count')
        check(0x9bc11, 'b900040000418bc6c1f8033bc10f4fc1b9040000003bc10f4cc1',
              'The helper adds a bounded fraction of the old capacity to the requested count')
        imported(0x9bc61, 'Realloc@bCMemoryAdmin', 'The helper can relocate the previous vertex allocation')
        check(0x9bc67, '8bcf48894508', 'The helper stores the current vertex address')
    if args.light_streaks_owner:
        check(0x5c1f50, 'b84d000000c3', 'The LightStreaks property set type is 77')
        check(0x5c200b, 'c7432800004843', 'LightStreaks has a 200 cm initialization default')
        check(0x5c2e6d, '488b5e104885db741f488b03488bcbff90c001000048837b1000740c488b03',
              'A completed rebuild refreshes the attached owner and checks for its parent')
        check(0x5c2e8f, 'ff9030010000', 'An owner with a parent dispatches the parent boundary update')
        check(0x69e0cd, '4533c0ff9040020000', 'Dynamic refresh reads the local property-set callback')
        imported(0x69e200, '??XbCBox@@QEAAAEAV0@AEBVbCMatrix@@@Z',
                 'The dynamic child update transforms the local box into the world box')
    if args.light_streaks_clone:
        slots = []
        for table, offsets in [
            (0x9acab0, [(0x70, 0x6b04d0), (0xa0, 0x5c1ff0), (0xc8, 0x5c1ac0), (0x110, 0x6b02b0), (0x188, 0x6b06d0)]),
            (0x9ac9f0, [(0x58, 0x1727b0)]),  # Mesh descriptor
            (0x9ac870, [(0x58, 0x172fe0)]),  # MaxLenght descriptor
        ]:
            for slot, target in offsets:
                assert struct.unpack_from('<Q', engine.d, engine.off(table + slot))[0] == engine.base + target
                slots.append(dict(table=hex(table), slot=hex(slot), target=hex(target)))
        check(0x6af2c4, 'ff9010010000', 'Template transfer checks whether the set is cloned')
        check(0x6b02b0, 'b001c3', 'LightStreaks uses the base referenced-set selection')
        check(0x6af327, 'ff9088010000', 'Template transfer clones before attaching the set')
        direct(0x6af336, 0x6a2790, 'Template transfer attaches the resulting set')
        check(0x6af4da, 'ff90c0010000', 'Template transfer ends with owner boundary dispatch')
        imported(0x6b06ee, '?Clone@bCAccessorPropertyObject', 'Set Clone delegates to the accessor clone')
        check(0x39504, 'ffd1', 'Accessor Clone invokes the class factory', module='SharedBase.dll')
        check(0x39512, '488b074533c0488bcfff5068', 'Accessor Clone copies all descriptors', module='SharedBase.dll')
        direct(0x5c4aa8, 0x5c4130, 'LightStreaks factory constructs the destination')
        check(0x5c4aba, 'ff9098000000', 'Factory binds the native type')
        check(0x7d235, '488b90a0000000', 'BindPOType selects PostInitializeProperties', module='SharedBase.dll')
        check(0x5c200b, 'c7432800004843', 'LightStreaks initializes MaxLenght to 200 cm')
        check(0x7d055, '488b014c8bc6488bd7ff5058', 'CopyFrom invokes each descriptor copier', module='SharedBase.dll')
        direct(0x1727ff, 0x1748e0, 'Mesh descriptor copy calls its notifying setter')
        imported(0x17495c, '??4bCString@@', 'Mesh descriptor stores the new name before notifying')
        check(0x174977, '4533c0488bcf488bd0488b83b8000000', 'Mesh descriptor notifies with flag false')
        check(0x5c2e47, 'f30f104628', 'Rebuild reads the currently assigned length')
        direct(0x17302f, 0x174a70, 'MaxLenght descriptor copy calls its notifying setter')
        check(0x174aea, '890439', 'MaxLenght descriptor stores the new length before notifying')
        check(0x174b02, '4533c0488bcf488bd0488b83b8000000', 'MaxLenght descriptor notifies with flag false')
        check(0x6b04d0, 'b001c3', 'Full copy callback returns without transferring the donor cache')

    system_version=c.WinDLL(str(Path(os.environ['WINDIR'])/'System32/version.dll'))
    shared=c.WinDLL(str(binary/'SharedBase.dll'),winmode=0x1100)
    widen=getattr(shared,'?Widen@bCBox@@QEAAXAEBVbCVector@@@Z');widen.restype=None;widen.argtypes=[c.c_void_p,c.c_void_p]
    cases=[]
    survey = json.loads(args.survey.read_text(encoding='utf-8-sig'))
    for source in survey['cases']:
        values=[struct.unpack('<f',struct.pack('<I',v))[0] for v in source['mesh_bits']]
        length=struct.unpack('<f',struct.pack('<I',source['length_bits']))[0]
        box_=(c.c_float*6)(*values);widen(box_,(c.c_float*3)(length,length,length))
        bits=[struct.unpack('<I',struct.pack('<f',v))[0] for v in box_] if all(math.isfinite(v) for v in box_) else None
        cases.append(dict(mesh_bits=source['mesh_bits'],length_bits=source['length_bits'],widened_bits=bits))
    result=dict(module_sha256=hashes,functions=functions,vtables=vtables,sites=sites,cases=cases,
                stock_gameapp_is_editor_running=False,
                scope='Static callbacks, complete reader/rebuild dependencies and isolated SharedBase '
                      'widening arithmetic only. No Engine callbacks, grid reinsertions, host mode '
                      'selection or cached-resource rebuild executed. Generic Mover and caches remain incomplete.')
    if args.grid_v1:
        result['vegetation_grid_reads'] = check_vegetation_grid_reader(binary)
        result['scope'] = ('Static dependency checks, isolated SharedBase widening and the native grid reader '
                           'on private node boxes with empty entry arrays, before SetNodeDimension.')
    if args.grid_reinsertion:
        result['vegetation_grid_reinsertion'] = check_vegetation_grid_reader(binary, reinsertion=True)
        result['scope'] = ('Static dependency checks, isolated SharedBase widening and native grid loading, '
                           'reinsertion and refresh on private arrays and mesh bounds.')
        print('Vegetation grid: four native fixtures, sixteen owner boundary snapshots')
    if args.light_streaks:
        result['light_streaks'] = check_streak_notifications(binary, survey['light_streaks'], shared, widen)
        result['scope'] = ('Native LightStreaks read/write and notifications on private data. '
                           'SharedBase checks the serialized vertex union and the mounted mesh box.')
        print('LightStreaks: nine native events, one polygon union, two mounted-mesh widening probes')
    if args.light_streaks_live:
        result['live_light_streaks'] = check_live_streak_rebuild(args.light_streaks_live, survey['light_streaks'], widen)
        result['scope'] = ('Live mesh lookup, setter and polygon rebuild on detached test objects. '
                           'Check cache arithmetic and measure changes to serialized polygon geometry.')
        print('LightStreaks: two live runs, ten cache and polygon snapshots')
    if args.light_streaks_growth or args.light_streaks_owner:
        result['light_streaks_array_growth'] = check_streak_array_growth(binary, shared)
        print('LightStreaks: 128 private vertex appends')
    if args.light_streaks_owner:
        result['light_streaks_owner'] = check_live_streak_owners(
            args.light_streaks_owner, result['live_light_streaks'], survey['light_streaks'], shared, widen)
        result['scope'] = ('Live cache and polygon observations on detached objects and native owner refresh '
                           'on temporary scene objects. Private array growth checks relocation without reading old data.')
        print('LightStreaks: eight attached-owner snapshots and two model tail comparisons')
    if args.light_streaks_clone:
        copies = check_streak_clone_order(binary, survey['light_streaks'], shared, widen)
        matched_captures = 0
        if args.light_streaks_owner:
            for capture in result['light_streaks_owner']['owner_captures']:
                observed_copy, = [case for case in copies if case['donor_length'] == capture['initial_length']]
                assert observed_copy['expected_successful_clone_bits'] == capture['entry']['callback']
                matched_captures += 1
        result['light_streaks_clone_order'] = dict(vtable_slots=slots, copies=copies, matched_captures=matched_captures)
        clone_scope = ('Private factory and full CopyFrom checks record native descriptor notifications. '
                       'The private test suppresses the Mesh callback body and checks its expected box '
                       'with SharedBase arithmetic. Owner evidence, when supplied, comes from prior live runs.')
        if args.grid_v1 or args.grid_reinsertion or args.light_streaks or args.light_streaks_live:
            result['scope'] += ' ' + clone_scope
        else:
            result['scope'] = clone_scope
        print('LightStreaks: two native descriptor copies and', matched_captures, 'matching live clone boxes')
    args.out.parent.mkdir(parents=True,exist_ok=True);args.out.write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')
    print('Special boundaries:',len(sites),'sites;',len(functions),'full ranges;',len(cases),'native widening probes')


if __name__=='__main__':main()
