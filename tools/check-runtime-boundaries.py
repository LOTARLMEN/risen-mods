"""Pin Particle runtime/master/curve and SpeedTree resource/cache boundary dependencies."""
import argparse
import ctypes as c
import hashlib
import json
import math
import os
from pathlib import Path
import runpy
import struct


def exported(module, name, result, *args):
    function = getattr(module, name)
    function.restype, function.argtypes = result, args
    return function


def check_tree_cache_states(binary, shared, tree_headers, vtables):
    engine = c.WinDLL(str(binary / 'Engine.dll'), winmode=0x1100)
    assert c.c_uint8.from_address(engine._handle + 0xc62560).value == 0
    ptr = c.c_void_p

    string = exported(shared, '??0bCString@@QEAA@PEBD@Z', ptr, ptr, c.c_char_p)
    text = exported(shared, '??BbCString@@QEBAPEBDXZ', c.c_char_p, ptr)
    destroy_string = exported(shared, '??1bCString@@QEAA@XZ', None, ptr)
    release = exported(shared, '?ReleaseReference@bCObjectRefBase@@UEAAKXZ', c.c_uint32, ptr)
    cache_out = exported(engine, '?OnCacheOut@eCSpeedTree_PS@@MEAAXXZ', None, ptr)
    billboard_name = exported(engine, '?GetMeshFileName@eCSpeedTreeBBMesh_PS@@QEBA?AVbCString@@XZ', ptr, ptr, ptr)
    invalid = [0x7f7fffff] * 3 + [0xff7fffff] * 3
    sample = list(struct.unpack('<6I', struct.pack('<6f', -10., -0., -30., 40., 50., 60.)))
    scenarios = [
        ('eCSpeedTree_PS', 0x20, 0x38, 0x58,
         '?SetResourceFilePath@eCSpeedTree_PS@@QEAAXAEBVbCSpeedTreeResourceString@@@Z', '.spt'),
        ('eCSpeedTreeBBMesh_PS', 0x28, 0x30, 0x70,
         '?SetMeshFileName@eCSpeedTreeBBMesh_PS@@QEAAXAEBVbCString@@@Z', '.xmsh'),
    ]
    reports = {}
    for cls, name_at, resource_at, box_at, setter, extension in scenarios:
        factory = exported(engine, f'?CreateObject@{cls}@@SAPEAVbCObjectBase@@XZ', ptr)
        boundary = exported(engine, f'?GetBoundary@{cls}@@UEAAXAEAVbCBox@@_N@Z', None, ptr, ptr, c.c_bool)
        set_name = exported(engine, setter, None, ptr, ptr)
        obj = factory()
        assert obj and ptr.from_address(obj).value == engine._handle + int(vtables[cls]['rva'], 16), cls
        resource = (c.c_uint64 * 24)()
        address = c.addressof(resource)
        state = c.c_int32.from_address(address + 0x38)
        slot = ptr.from_address(obj + resource_at)
        source_box = (c.c_uint32 * 6).from_address(address + box_at)
        snapshots = []
        cache_out_counts = []

        def observe(event, expected):
            for flag in (False, True):
                output = (c.c_uint32 * 6)()
                boundary(obj, output, flag)
                assert list(output) == expected, (cls, event, flag)
                snapshots.append(dict(event=event, flag=flag, boundary_bits=list(output)))

        def assign(name):
            value = ptr()
            expected = (name + extension).encode('ascii')
            string(c.byref(value), expected)
            try:
                set_name(obj, c.byref(value))
                assert text(obj + name_at) == expected
                if cls == 'eCSpeedTreeBBMesh_PS':
                    name_copy = ptr()
                    returned = billboard_name(obj, c.byref(name_copy))
                    try:
                        assert returned == c.addressof(name_copy) and text(c.byref(name_copy)) == expected
                    finally:
                        destroy_string(c.byref(name_copy))
            finally:
                destroy_string(c.byref(value))

        try:
            assert slot.value is None
            assign('test_initial')
            observe('missing_resource', invalid)
            assert slot.value is None

            slot.value = address
            source_box[:] = sample
            for value in (0, 1, 2, 3, -1):
                state.value = value
                observe(f'state_{value}', sample if value else invalid)
                assert slot.value == address
            source_box[:] = invalid
            observe('bound_empty_box', invalid)
            source_box[:] = sample

            state.value = 3
            assign('test_missing_replacement')
            observe('name_changed_with_bound_resource', sample)
            assert slot.value == address
            state.value = 0
            observe('same_binding_with_state_zero', invalid)
            assert slot.value == address

            if cls == 'eCSpeedTree_PS':
                state.value = 1
                count = c.c_uint32.from_address(address + 0x24)
                count.value = 2
                for expected in (1, 0, 0):
                    cache_out(obj)
                    assert count.value == expected and slot.value == address and state.value == 1
                    cache_out_counts.append(count.value)
                observe('after_cache_out', sample)
                for name, bits in sorted(tree_headers.items()):
                    source_box[:] = bits
                    observe(name, bits)

            slot.value = None
            observe('binding_removed', invalid)
            assert slot.value is None
        finally:
            slot.value = None
            released = release(obj)
            assert released == 0
        reports[cls] = dict(snapshots=snapshots, cache_out_counts=cache_out_counts)
    return reports


def check_live_billboard(headers, captures):
    stock_name = 'SpeedTreeBillboardMesh_World._xmsh'
    replacement_name = 'Obj_Dec_Crate_01._xmsh'
    missing_name = 'RisenProbe_Billboard_Missing_333CCB25._xmsh'
    expected = {}
    for path, name in zip(headers, (stock_name, replacement_name), strict=True):
        header = json.loads(path.read_text(encoding='utf-8-sig'))
        assert header['path'] == name and header['units'] == 'cm'
        box = header['resource_bounds']
        assert len(box) == 6 and all(math.isfinite(value) for value in box)
        assert all(lo <= hi for lo, hi in zip(box[:3], box[3:], strict=True))
        expected[name] = list(struct.unpack('<6I', struct.pack('<6f', *box)))
    assert expected[stock_name] != expected[replacement_name]
    invalid = [0x7f7fffff] * 3 + [0xff7fffff] * 3
    expected_stages = {
        'empty': ('', None), 'missing_initial': (missing_name, None),
        'stock': (stock_name, stock_name), 'replacement': (replacement_name, replacement_name),
        'missing_replacement': (missing_name, replacement_name), 'restored': (stock_name, stock_name),
    }
    runs = []
    for path in captures:
        capture = json.loads(path.read_text(encoding='utf-8-sig'))
        assert capture['ok'] is True
        assert capture['missing_lookup_state'] in (-1, 0)
        for stage, (assigned, binding) in expected_stages.items():
            sample = capture[stage]
            assert sample['name'] == assigned, stage
            resource = sample['resource']
            if binding is None:
                assert resource is None, stage
                bounds = invalid
            else:
                bounds = expected[binding]
                assert resource is not None and resource['state'] in (1, 2, 3) and resource['box'] == bounds, stage
            assert sample['bounds'] == [bounds, bounds], stage
        runs.append(capture)
    return dict(header_boxes=expected, captures=runs, callback_snapshots=12 * len(runs))


def check_billboard_owners(captures, header_boxes, shared):
    transform = getattr(shared, '??XbCBox@@QEAAAEAV0@AEBVbCMatrix@@@Z')
    transform.restype, transform.argtypes = c.c_void_p, [c.c_void_p, c.c_void_p]
    merge = getattr(shared, '?Merge@bCBox@@QEAAXAEBV1@@Z')
    merge.restype, merge.argtypes = None, [c.c_void_p, c.c_void_p]
    contains = getattr(shared, '?Contains@bCBox@@QEBA_NAEBV1@@Z')
    contains.restype, contains.argtypes = c.c_bool, [c.c_void_p, c.c_void_p]
    stock = 'SpeedTreeBillboardMesh_World._xmsh'
    crate = 'Obj_Dec_Crate_01._xmsh'
    missing = 'RisenProbe_Billboard_Missing_333CCB25._xmsh'
    stages = {
        'initial': (stock, stock, stock),
        'replacement': (crate, crate, stock),
        'refreshed_replacement': (crate, crate, crate),
        'missing': (missing, crate, crate),
        'refreshed_missing': (missing, crate, crate),
        'restored': (stock, stock, crate),
        'refreshed_restoration': (stock, stock, stock),
    }
    matrices = set()
    parent_actions = []
    for capture in captures:
        assert capture['ok'] is True
        matrix_bits = tuple(capture['matrix'])
        assert len(matrix_bits) == 16
        matrices.add(matrix_bits)
        matrix = (c.c_uint32 * 16)(*matrix_bits)
        parent_node = capture['initial']['parent_node']
        parent_tree = (c.c_uint32 * 6)(*parent_node)
        actions = {}
        for stage, (name, bound, refreshed) in stages.items():
            sample = capture[stage]
            property_ = sample['property']
            expected = header_boxes[bound]
            assert property_['name'] == name, stage
            assert property_['resource']['state'] in (1, 2, 3) and property_['resource']['box'] == expected, stage
            assert property_['bounds'] == [expected, expected], stage
            assert sample['local'] == header_boxes[refreshed], stage
            world = (c.c_uint32 * 6)(*sample['local'])
            transform(world, matrix)
            assert sample['world_node'] == sample['world_tree'] == list(world), stage
            assert sample['parent_node'] == parent_node, stage
            if stage == 'initial':
                merge(parent_tree, world)
            elif stage.startswith('refreshed_'):
                # On a world-node write the child's tree is already current by the time
                # UpdateParentBoundaries compares corresponding parent and child faces.
                child_faces = c.cast(world, c.POINTER(c.c_float * 6)).contents
                parent_faces = c.cast(parent_tree, c.POINTER(c.c_float * 6)).contents
                if any(a == b for a, b in zip(child_faces, parent_faces, strict=True)):
                    parent_tree[:] = parent_node
                    merge(parent_tree, world)
                    actions[stage] = 'rebuild'
                elif not contains(parent_tree, world):
                    merge(parent_tree, world)
                    actions[stage] = 'widen'
                else:
                    actions[stage] = 'retain'
            assert sample['parent_tree'] == list(parent_tree), stage
        assert capture['initial']['world_tree'] != capture['refreshed_replacement']['world_tree']
        assert actions == {'refreshed_replacement': 'retain', 'refreshed_missing': 'retain',
                           'refreshed_restoration': 'rebuild'}, actions
        parent_actions.append(actions)
    assert len(matrices) == len(captures)
    return dict(captures=captures, parent_actions=parent_actions, stage_snapshots=len(stages) * len(captures),
                compared_boxes=7 * len(stages) * len(captures))


def check_isolated_billboard_owners(binary, shared, header_boxes, vtables):
    engine = c.WinDLL(str(binary / 'Engine.dll'), winmode=0x1100)
    assert c.c_uint8.from_address(engine._handle + 0xc62560).value == 0
    ptr = c.c_void_p
    box = c.c_uint32 * 6
    matrix = c.c_float * 16
    node = c.c_uint64 * (0x1e8 // 8)
    set_node = exported(engine, '?SetWorldNodeBoundary@eCDynamicEntity@@UEAAXAEBVbCBox@@@Z', None, ptr, ptr)
    set_tree = exported(engine, '?SetWorldTreeBoundary@eCDynamicEntity@@UEAAXAEBVbCBox@@@Z', None, ptr, ptr)
    refresh = exported(engine, '?UpdateBoundary@eCEntity@@QEAAXXZ', None, ptr)
    cls = 'eCSpeedTreeBBMesh_PS'
    create = exported(engine, f'?CreateObject@{cls}@@SAPEAVbCObjectBase@@XZ', ptr)
    boundary = exported(engine, f'?GetBoundary@{cls}@@UEAAXAEAVbCBox@@_N@Z', None, ptr, ptr, c.c_bool)
    assign = exported(engine, f'?SetMeshFileName@{cls}@@QEAAXAEBVbCString@@@Z', None, ptr, ptr)
    make_string = exported(shared, '??0bCString@@QEAA@PEBD@Z', ptr, ptr, c.c_char_p)
    string_text = exported(shared, '??BbCString@@QEBAPEBDXZ', c.c_char_p, ptr)
    destroy_string = exported(shared, '??1bCString@@QEAA@XZ', None, ptr)
    release = exported(shared, '?ReleaseReference@bCObjectRefBase@@UEAAKXZ', c.c_uint32, ptr)
    table = c.addressof(ptr.in_dll(engine, '??_7eCDynamicEntity@@6B@'))
    assert table == engine._handle + 0x9cfcb0
    stock, crate = header_boxes
    missing = 'RisenProbe_Billboard_Missing_333CCB25._xmsh'
    poses = [(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 173, 21, -39, 1),
             (0, 0, 1, 0, 0, 1, 0, 0, -1, 0, 0, 0, -259, 48, 331, 1)]
    stages = [('initial', stock, True), ('replacement', crate, False),
              ('refreshed_replacement', None, True), ('missing', missing, False),
              ('refreshed_missing', None, True), ('restored', stock, False),
              ('refreshed_restoration', None, True)]
    resources = {}
    for name, bits in header_boxes.items():
        resource = (c.c_uint64 * 24)()
        c.c_int32.from_buffer(resource, 0x38).value = 1
        box.from_buffer(resource, 0x70)[:] = bits
        resources[name] = resource

    parent_box = box.from_buffer_copy((c.c_float * 6)(-1, -1, -1, 1, 1, 1))
    invalid = box(*([0x7f7fffff] * 3 + [0xff7fffff] * 3))
    captures = []
    for pose in poses:
        # Supply the disabled, unregistered node fields used by UpdateBoundary.
        # The missing prefetch handle and disabled flag prevent scene registration.
        parent, child = node(), node()
        parent[0] = child[0] = table
        ptr.from_buffer(parent, 0x20).value = c.addressof(child)
        ptr.from_buffer(child, 0x10).value = c.addressof(parent)
        prefetch_handle = c.c_int64.from_buffer(child, 0x118)
        prefetch_handle.value = -1
        matrix.from_buffer(child, 0x60)[:] = pose
        matrix.from_buffer(child, 0x140)[:] = pose
        set_node(parent, parent_box)
        set_tree(parent, parent_box)
        set_node(child, invalid)
        set_tree(child, invalid)

        fixture = create()
        assert fixture and ptr.from_address(fixture).value == engine._handle + int(vtables[cls]['rva'], 16)
        property_array = (ptr * 1)(fixture)
        ptr.from_buffer(child, 0x40).value = c.addressof(property_array)
        c.c_uint32.from_buffer(child, 0x48).value = 1
        c.c_uint32.from_buffer(child, 0x4c).value = 1
        owner = ptr.from_address(fixture + 0x10)
        binding = ptr.from_address(fixture + 0x30)
        owner.value = c.addressof(child)
        sample = dict(ok=True, matrix=list((c.c_uint32 * 16).from_buffer(child, 0x60)))
        try:
            for stage, name, should_refresh in stages:
                if name is not None:
                    text = ptr()
                    make_string(c.byref(text), name.encode('ascii'))
                    try:
                        previous = binding.value
                        assign(fixture, c.byref(text))
                        assert binding.value == previous, stage
                    finally:
                        destroy_string(c.byref(text))
                    if name in resources:
                        binding.value = c.addressof(resources[name])
                if should_refresh:
                    refresh(child)
                assert prefetch_handle.value == -1 and not c.c_uint32.from_buffer(child, 0x28).value & 4
                lower, upper = box(), box()
                boundary(fixture, lower, False)
                boundary(fixture, upper, True)
                resource = dict(state=c.c_int32.from_address(binding.value + 0x38).value,
                                box=list(box.from_address(binding.value + 0x70)))
                sample[stage] = dict(property=dict(name=string_text(fixture + 0x28).decode('ascii'),
                                                   resource=resource, bounds=[list(lower), list(upper)]),
                                     local=list(box.from_buffer(child, 0x1a8)),
                                     world_node=list(box.from_buffer(child, 0x180)),
                                     world_tree=list(box.from_buffer(child, 0xa0)),
                                     parent_node=list(box.from_buffer(parent, 0x180)),
                                     parent_tree=list(box.from_buffer(parent, 0xa0)))
        finally:
            owner.value = None
            binding.value = None
            assert release(fixture) == 0
        captures.append(sample)
    result = check_billboard_owners(captures, header_boxes, shared)
    result['scope'] = ('Native setters and UpdateBoundary in a private process. The fixture supplies '
                       'successful resource bindings and disabled, unregistered node records.')
    return result


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--game', type=Path, required=True)
    p.add_argument('--out', type=Path, required=True)
    p.add_argument('--tree-survey', type=Path, help='also check native tree cache states against a mounted survey')
    p.add_argument('--billboard-headers', type=Path, nargs=2, metavar=('STOCK', 'CRATE'),
                   help='check mounted mesh boundary reports from risen geometry --json')
    p.add_argument('--billboard-live', type=Path, nargs='+', default=[], metavar='CAPTURE',
                   help='compare live billboard replacement captures against the mounted headers')
    p.add_argument('--billboard-owner-live', type=Path, nargs=2, metavar=('FIRST', 'SECOND'),
                   help='compare two live owner poses before and after explicit boundary refresh')
    p.add_argument('--billboard-owner-isolated', action='store_true',
                   help='run native owner and parent refreshes on two private, unregistered node pairs')
    args = p.parse_args()
    if (args.billboard_live or args.billboard_owner_live or args.billboard_owner_isolated) and not args.billboard_headers:
        p.error('billboard checks require --billboard-headers')
    root = Path(__file__).resolve().parents[1]
    PE = runpy.run_path(str(root/'tools/pe_disasm.py'))['PE']
    binary = args.game.resolve()/'bin'
    hashes = {'Engine.dll': '89ff6dcc07053e876948b02faa3a098fc66b9443d7e0c7e5525ecaa7a7b07c76',
              'SharedBase.dll': 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'}
    modules = {name: PE(str(binary/name)) for name in hashes}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[name], name
    engine = modules['Engine.dll']
    sites, functions, vtables = [], [], {}

    def check(at, code, meaning):
        expected = bytes.fromhex(code)
        assert engine.d[engine.off(at):engine.off(at)+len(expected)] == expected, (hex(at), meaning)
        sites.append(dict(rva=hex(at), bytes=code, meaning=meaning))

    def imported(at, fragment, meaning, jump=False):
        check(at, '48ff25' if jump else 'ff15', meaning)
        size = 7 if jump else 6
        target = at+size+struct.unpack_from('<i', engine.d, engine.off(at+size-4))[0]
        assert fragment in engine.iat[target], (hex(at), engine.iat[target])
        sites[-1]['import'] = engine.iat[target]

    def direct(at, target, meaning, jump=False):
        check(at, 'e9' if jump else 'e8', meaning)
        assert at+5+struct.unpack_from('<i', engine.d, engine.off(at+1))[0] == target
        sites[-1]['target'] = hex(target)

    # Full reviewed byte ranges include split unwind fragments, through each final return/jump.
    for at, size, digest in [
        (0x5d8410, 0x263, '41adb62d0ee46821484ac8ade88202fb6c9152ca0440a1d4c94f11c60c0df7c0'),
        (0x5d9e10, 0x1ba, '8cfc570038958e444a345dee253857220342e856cac8ce2400194f9d7a53f450'),
        (0x5d7ab0, 0xbb, '94abab805137d0d9213bc322661725dbb3ae32ce20bf6c9ab6b64efbc66ab667'),
        (0x5d2460, 0x1b2, 'a4eaeff25139201fa9dfc88e72858c66107fee88cff5457f65887e9b51ad6c85'),
        (0x5d2b80, 0x1af, 'f11d4c5891d196cc3bf0f5c233ceef460f3b39d4ccabcbde8394962fa9c92269'),
        (0x5d1c80, 0x11b, 'f65669eb2c0379e8a92081f83bf9310c8f9e60e110649f146251bdc0f867b75c'),
        (0x6e9390, 0xd5, 'f58ee14a043f854fcd73212293a424343149f3019594138632fb56dc7d2ca439'),
        (0x6e94e0, 0x49, '496e59491c56829d7f0baa908f49023e19385c443ba0c7dd85255abf6ffad20e'),
        (0x6e9530, 0x36, '930e9c83f99b5c0f2fc921309f64b1a98966db32fb358ab026903a9bbc3fee9a'),
        (0x694af0, 0x122, '3718657106fddaf9b5e54cd274a746e64707b38c94b421b441db9d0a78bcef86'),
        (0x694c20, 0xed, '8b64859338a7f71f1adc55b1724d51cc5c68724739f131ba3ecb12b8060d268b'),
        (0x6ec340, 0x40, '644a324a82e6712fb24620dd3e00e3874341e2dab265b53867b5adfd41b698b1'),
    ]:
        assert hashlib.sha256(engine.d[engine.off(at):engine.off(at)+size]).hexdigest() == digest
        functions.append(dict(rva=hex(at), size=size, sha256=digest))
    for cls, at in [('eCParticle_PS', 0x5d9720), ('eCSpeedTree_PS', 0x6e9390), ('eCSpeedTreeBBMesh_PS', 0x6ec340)]:
        vt = next(r for r, name in engine.exports.items() if name == f'??_7{cls}@@6B@')
        assert struct.unpack_from('<Q', engine.d, engine.off(vt+0x240))[0]-engine.base == at
        vtables[cls] = dict(rva=hex(vt), slot='0x240', target=hex(at))
    direct(0x5d9720, 0x5d8410, 'Particle GetBoundary forwards to CalcExtents', jump=True)
    check(0x1a9dc0, '488d819d020000c3', 'Instanced accessor maps to +0x29d')
    check(0x5d841d, '80b99d02000001', 'Instanced selects the runtime master branch')
    direct(0x5d8437, 0x5d1290, 'Runtime ParticleModule master lookup')
    check(0x5d8456, 'ff9058020000', 'Master owner virtual +0x258 supplies its boundary')
    check(0x5d848e, '4863ae90030000', 'CalcExtents reads live particle count +0x390')
    check(0x5d84d0, '488b8e88030000', 'Live particles are in buffer +0x388')
    imported(0x5d8599, 'Merge@bCBox', 'Accepted live particle position minus extent contributes')
    imported(0x5d85ba, 'Merge@bCBox', 'Accepted live particle position plus extent contributes')
    imported(0x5d85f2, 'IsValid@bCBox', 'Tests whether any live particle contributed')
    imported(0x5d8623, '?SetBox@bCBox@@QEAAXAEBVbCVector@@0@Z', 'Empty result falls back to origin point')
    imported(0x5d8652, 'GetInverted@bCMatrix', 'World-coordinate particles require inverse owner matrix')
    imported(0x5d8660, 'Transform@bCBox', 'Transforms a valid world-coordinate result to local')
    direct(0x5d9fbc, 0x5d7ab0, 'Particle OnRead resets runtime state after reading curves')
    check(0x5d7b0d, '89bb90030000', 'Reset sets the live count to zero')
    for at, meaning in [(0x5d249f, 'FloatScale version1 array versus legacy bytes'),
                        (0x5d2bbf, 'VectorScale version1 array versus legacy bytes'),
                        (0x5d1cbf, 'ColorScale version1 array versus legacy bytes')]:
        check(at, '837c244001', meaning)
    check(0x5d23dd, 'ba01000000', 'Current FloatScale writer emits version1')
    check(0x5d23e5, '8d34fd00000000', 'FloatScale byte count equals key count times8')
    check(0x5d9da3, 'ba03000000', 'Current Particle writer emits raw version3')
    check(0x7f8c0, '488d4120c3', 'Tree resource name accessor maps to +0x20')
    check(0x6e939a, '4883793800', 'Tree caches a resource pointer at +0x38')
    check(0x6e93ba, 'b906000000', 'Tree requests resource type6')
    direct(0x6e93bf, 0x684050, 'Tree resolves through Resource2 GetResource')
    check(0x6e9428, '837a3800', 'Only nonzero resource state supplies a box')
    check(0x6e942e, '4883c258', 'Tree boundary is the resource box +0x58')
    imported(0x6e943f, 'SetBox@bCBox', 'Tree copies the resource boundary without growth', jump=True)
    imported(0x6e9453, 'Invalidate@bCBox', 'Missing/unavailable tree resource yields invalid contribution', jump=True)
    check(0x694fd6, 'c705', 'Boundary registration stores field offset +0x58')
    field = 0x694fe0+struct.unpack_from('<i', engine.d, engine.off(0x694fd8))[0]
    assert field == 0xc8a158 and struct.unpack_from('<I', engine.d, engine.off(0x694fdc))[0] == 0x58
    direct(0x694c98, 0x2ae390, 'Tree import obtains the wrapper box at resource +0x58')
    direct(0x694b93, 0x6f9000, 'Tree load consumes the SPT bytes through its native wrapper')
    check(0x1e60b9, '488d15', 'Tree compiled-extension literal')
    literal = 0x1e60c0+struct.unpack_from('<i', engine.d, engine.off(0x1e60bc))[0]
    assert engine.cstr(engine.off(literal)) == '._xspt'
    direct(0x681a01, 0x684570, 'ResourceModule checks its catalogue/cache before inline loading')
    direct(0x681a45, 0x685700, 'A new resource takes the inline path')
    check(0x686942, 'c7433801000000', 'Catalogue-loaded resource headers have state1')
    imported(0x6ec36f, 'Merge@bCBox', 'SpeedTree billboard mesh merges a separate mesh resource box')
    if args.tree_survey:
        check(0x6e93a5, '7578', 'A bound SpeedTree resource bypasses name lookup')
        check(0x1e5e33, '488d4f20488bd3', 'SpeedTree setter assigns the path field')
        imported(0x1e5e3a, '??4bCString@@', 'SpeedTree path setter writes the new string')
        check(0x1e5e5a, '48ffa0b80000', 'SpeedTree path setter dispatches the exit notification')
        check(0x6e8fcb, '4084f6488b742458741e', 'Only recognized LOD fields update the tree instance')
        check(0x6e9140, '488b51384885d2740c8b422485c07405ffc8894224c3',
              'Tree cache-out decrements a nonzero reference count and retains the pointer')
        check(0x6ec359, '488b53304885d27413837a3800740d4883c270',
              'Billboard callback gates its mesh box on a pointer and nonzero state')
        imported(0x6ec3e1, '??4bCString@@', 'Billboard setter writes the new string before resolving it')
        direct(0x6ec3f0, 0x684050, 'Billboard setter requests the assigned mesh')
        check(0x6ec3f5, '4885c0741b', 'Missing resource skips the pointer assignment')
        check(0x6ec406, '4885c0740a83783800740448894730',
              'Failed mesh dispatch and state zero skip the pointer assignment')
        check(0x68405a, '803dffe45d0001', 'The private process bypasses resource lookup without an application')
    if args.billboard_headers:
        check(0x6ec956, '8d4a68', 'The billboard class factory allocates 104 bytes')
        check(0x6ec330, '488b4130c3', 'The billboard mesh getter returns the bound pointer')
        check(0x6ec439, '488d5128488bcb', 'The filename getter uses the result-buffer convention')
        imported(0x6ec440, '??0bCString@@', 'The filename getter copies the stored name into the result buffer')
        direct(0x6ec3f0, 0x684050, 'The setter calls the resource manager')
        check(0x6ec3f5, '4885c0741b', 'Missing resource preserves the existing binding')
        check(0x6ec406, '4885c0740a83783800740448894730', 'Successful mesh dispatch with nonzero state replaces the binding')
        setter = engine.d[engine.off(0x6ec3d0):engine.off(0x6ec3d0) + 0x50]
        assert hashlib.sha256(setter).hexdigest() == '68d23531593b2bfcc1cd73baf3e8c6f7da8addc367b33ddb7fbd46215ecf4dee'
        check(0x6ec41f, 'c3', 'The setter returns after resource binding without refreshing the owner')
        check(0x6ec3c0, 'b869000000c3', 'The billboard has native property-set type 105')
        check(0x6b0470, '488b4110c3', 'The billboard owner getter returns the attached entity')
        check(0x69c966, 'b9e8010000', 'The private dynamic context allocates complete dynamic entities')
        check(0x69d46b, 'ff9080000000', 'AttachChild retains the child')
        check(0x21cae4, 'ff9088000000', 'DetachChild releases the child')
        check(0x6a5e8c, 'ff90c0010000', 'Explicit boundary update dispatches the entity refresh')
        check(0x6a5ea4, '48ffa030010000', 'Explicit boundary update also dispatches parent refresh')
        check(0x69e0cd, '4533c0ff9040020000', 'Dynamic refresh reads the attached property callback')
        imported(0x69e200, '??XbCBox@@', 'Dynamic child refresh transforms the local box into world space')

    system_version = c.WinDLL(str(Path(os.environ['WINDIR'])/'System32/version.dll'))
    shared = c.WinDLL(str(binary/'SharedBase.dll'), winmode=0x1100)
    fallback = getattr(shared, '?SetBox@bCBox@@QEAAXAEBVbCVector@@0@Z')
    fallback.restype = None; fallback.argtypes = [c.c_void_p, c.c_void_p, c.c_void_p]
    zero = (c.c_float*3)(0.,0.,0.); b = (c.c_float*6)(); fallback(b, zero, zero)
    bits = [struct.unpack('<I', struct.pack('<f', x))[0] for x in b]
    assert bits == [0]*6
    result = dict(module_sha256=hashes, functions=functions, vtables=vtables, sites=sites,
                  fresh_noninstanced_empty_particle_bits=bits,
                  scope='Byte-checked native callback/read/reset/cache dependencies and isolated SharedBase '
                        'empty-particle arithmetic. No Engine callback, live master/buffer simulation or '
                        'loaded resource state is executed or inferred. General diagnostics remain partial.')
    if args.tree_survey:
        survey = json.loads(args.tree_survey.read_text(encoding='utf-8-sig'))
        tree_headers = survey['tree_headers']
        assert len(tree_headers) == survey['tree_resources'] == survey['matching_cache_headers'] > 0
        result['tree_cache_states'] = check_tree_cache_states(binary, shared, tree_headers, vtables)
        result['scope'] = ('Isolated Engine boundary callbacks and name setters on private objects. '
                           'Bound resources are explicit snapshots. Missing lookups use the uninitialized host. '
                           'General diagnostics retain loaded-state incompleteness.')
        count = sum(len(report['snapshots']) for report in result['tree_cache_states'].values())
        print('Tree cache states:', count, 'callback snapshots;', len(tree_headers), 'mounted headers')
    if args.billboard_headers:
        billboard = check_live_billboard(args.billboard_headers, args.billboard_live)
        result['live_billboard_replacement'] = billboard
        if args.billboard_live:
            result['scope'] = ('Live billboard setter and boundary snapshots on a detached fixture. '
                               'Reference boxes come from the mounted compiled mesh headers.')
        print('Tree billboard replacement:', billboard['callback_snapshots'], 'live snapshots;',
              len(billboard['header_boxes']), 'mounted mesh headers')
        if args.billboard_owner_isolated:
            owners = check_isolated_billboard_owners(binary, shared, billboard['header_boxes'], vtables)
            result['isolated_billboard_owners'] = owners
            print('Isolated tree billboard owner refresh:', owners['stage_snapshots'], 'stages;',
                  owners['compared_boxes'], 'boxes')
        if args.billboard_owner_live:
            captures = [json.loads(path.read_text(encoding='utf-8-sig')) for path in args.billboard_owner_live]
            owners = check_billboard_owners(captures, billboard['header_boxes'], shared)
            result['live_billboard_owners'] = owners
            result['scope'] += ' Attached property sets use temporary parent and child entities outside the world layers.'
            print('Tree billboard owner refresh:', owners['stage_snapshots'], 'stages;', owners['compared_boxes'], 'boxes')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(result, indent=2)+'\n', encoding='utf-8')
    print('Runtime boundaries:', len(sites), 'native sites;', len(functions), 'full function ranges;', len(vtables), 'vtables')


if __name__ == '__main__':
    main()
