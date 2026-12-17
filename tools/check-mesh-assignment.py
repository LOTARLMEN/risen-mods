"""Check mesh assignment and dynamic local boundary dispatch in Rev.2045."""

import argparse
from collections import Counter
import ctypes as c
import hashlib
import json
from pathlib import Path, PureWindowsPath
import runpy
import struct


HERE = Path(__file__).parent
SPANS = {
    'Engine.dll': (
        ('SetMeshVisual', 0x69fd20, 0x6a0155, 'f2ee0aefc6ce9138a866b561ed8bd8754bb86b8c6b97eefd989c9a0752385f04'),
        ('EditorSetup', 0x6af7d0, 0x6afb75, '229b51df36808c6cb82f16e2b6f79b20cdac92c93050cef67e583fca0f497cda'),
        ('AddPropertySet', 0x6a4ee0, 0x6a5157, 'd79e83c694b9a4bb28a0dc529f7ddabb868746796aed36b4069057e3be837bd3'),
        ('ComparePropertySets', 0x6a4590, 0x6a45c4, 'ec07a236da2ec68bfc09cd377fb29531b54b4ac95a0e48b28446c011b1b26c5d'),
        ('UpdateAll', 0x6a59b0, 0x6a5cb7, '114cafde192d58ac9bbb3f56977f3f36cd77d591d0f9cb61fca5b5709e08e00b'),
        ('DynamicBoundary', 0x69e070, 0x69e18d, '2423bd4ef2b85c1b813aefa9174a9d170bd8c311d967958918c36bc51c8c2c68'),
        ('SetMeshFileName', 0x5c5c20, 0x5c5ea1, '840a8637970648996a8cc2e2ad9a1f95e4593d1ec087fbd3bc3aad33d9d2c613'),
        ('MeshInternals', 0x5c59d0, 0x5c59ea, 'e0564c6d205c4fc69bc3f8b8e094169bbec6ecf5bd63dd3754a5313826d1a60a'),
        ('MeshBoundary', 0x5c5b80, 0x5c5bd7, '92edbcbed424e8c5e702e736eda2eb8cf10897fc11b84a6c3307035ff0f765c4'),
        ('BaseOwnerBoundary', 0x6a2330, 0x6a2332, '486daed13adcd9b8e8ae5ea6429e5adfb8712fbfc35ad7ae3ec76e7320efb592'),
        ('GeometryBoundary', 0x6a6d70, 0x6a6d73, 'b6cbececf1b07e74f37d57710c68c31f0b92cb08d51093252b321b07542e177b'),
        ('TemplateCalculateLocalNode', 0x6af560, 0x6af611, '48e30a8c81f91ddde7a250026c26bd4ba292b5f71cd6256dbafcfd0ad7093117'),
        ('BaseSetBoundary', 0x6b03f0, 0x6b0410, '3d6ffb8db0030a6babb8c3276be1716f0163022b00f4a643d5c1fb4461fd6918'),
    ),
    'SharedBase.dll': (
        ('BoxFromCenter', 0x2f2f0, 0x2f357, 'dee71465bd733feb8eb8c517e6650e9971907aa789bd215ec28942099885edd7'),
        ('BoxMerge', 0x2f450, 0x2f49f, '16d0347f1c18b2999cd8aca3c77241e26f2031f00731d61d94bb232014b7966c'),
        ('BoxValid', 0x30050, 0x300ad, '894d4e20b96db72fc8ed783f8981a2ff193a25bdb7bbd98d7ea348c4c4ea84bb'),
    ),
}


def check_code(game):
    setup = runpy.run_path(str(HERE / 'check-template-loading.py'))
    PE = runpy.run_path(str(HERE / 'pe_disasm.py'))['PE']
    hashes = {'Engine.dll': setup['ENGINE_HASH'], 'SharedBase.dll': setup['SHARED_HASH']}
    spans = []
    for filename, expected_hash in hashes.items():
        module = PE(str(game / 'bin' / filename))
        assert hashlib.sha256(module.d).hexdigest() == expected_hash, filename
        for name, start, end, digest in SPANS[filename]:
            offset = module.off(start)
            assert hashlib.sha256(module.d[offset:offset + end - start]).hexdigest() == digest, name
            spans.append(dict(name=name, module=filename, rva=hex(start), size=end - start, sha256=digest))

    engine = PE(str(game / 'bin/Engine.dll'))

    def read(at, count):
        offset = engine.off(at)
        return engine.d[offset:offset + count]

    calls = {}
    for at, target in (
        (0x69fdd4, 0x5c5fa0), (0x69feaf, 0x595e80), (0x69ffa5, 0x5c5c20),
        (0x6a011f, 0x6a59b0), (0x6afb09, 0x5c5c20), (0x6afb22, 0x6a59b0),
        (0x6a4f4d, 0x6a4db0), (0x6a5062, 0x4a4aa0),
        (0x5c5e02, 0x681980), (0x5c5e58, 0x684050),
    ):
        opcode, rel = struct.unpack('<Bi', read(at, 5))
        assert opcode == 0xe8 and at + 5 + rel == target, hex(at)
        calls[hex(at)] = hex(target)

    sites = {}
    for at, expected in (
        (0x69fd58, '41ff90900100'), (0x69fe44, '41ff90800100'), (0x69ff1f, '41ff9080010000'),
        (0x6a0109, '84db7407bb0a000000eb154180ff01750a33d2488bcf'),
        (0x6afb0e, 'f6431810488b6c24687504488b731033d2488bce'),
        (0x6a4fc5, 'ff9090010000'), (0x6a5040, '4a8934e8488b06ff9080000000'),
        (0x6a59f7, '80fa010f853a010000'), (0x6a5be5, 'ff9070020000'),
        (0x6a5bfc, 'ff90c0010000'), (0x6a5c16, 'ff9038010000'), (0x6a5c44, 'ff9030010000'),
        (0x69e0a9, 'ffce48ffcb'), (0x69e0cd, '4533c0ff9040020000'),
        (0x69e107, '488d9770010000'), (0x69e15d, 'ff90e0020000'),
        (0x5c59dc, '41b001ff9040020000'), (0x5c5d48, '44887d6c'),
        (0x5c5e29, 'fe456c'), (0x5c5e7c, 'c6456c01'),
    ):
        assert read(at, len(expected) // 2).hex() == expected, hex(at)
        sites[hex(at)] = expected

    slots = {}
    for name, expected in (
        ('eCDynamicEntity', {0x130: 0x69e350, 0x138: 0x69e530, 0x180: 0x6a4ee0,
                             0x190: 0x6a5160, 0x1c0: 0x69e070, 0x2e0: 0x69e1a0}),
        ('eCGeometryEntity', {0x1c0: 0x6a6d70}),
        ('eCTemplateEntity', {0x1c0: 0x6a2330}),
        ('eCMesh_PS', {0x240: 0x5c5b80, 0x270: 0x5c59d0}),
        ('eCIlluminated_PS', {0x240: 0x6b03f0, 0x270: 0x6b0410}),
    ):
        table = next(rva for rva, export in engine.exports.items() if export == f'??_7{name}@@6B@')
        for slot, target in expected.items():
            assert struct.unpack('<Q', read(table + slot, 8))[0] == engine.base + target, (name, slot)
        slots[name] = {hex(slot): hex(target) for slot, target in expected.items()}

    assert read(0x9f1698, 4) == struct.pack('<f', 1.0)
    opcode, rel = struct.unpack('<2si', read(0x69e113, 6))
    assert opcode == b'\xff\x15'
    assert engine.iat[0x69e119 + rel] == 'SharedBase.dll!?SetBox@bCBox@@QEAAXAEBVbCVector@@M@Z'
    return dict(modules=hashes, spans=spans, calls=calls, sites=sites, slots=slots, fallback_half_extent=1)


def check_replay(game, survey):
    math = runpy.run_path(str(HERE / 'check-mesh-resource-state.py'))['NativeMath'](game)
    set_box = math.shared.bind('?SetBox@bCBox@@QEAAXAEBVbCVector@@M@Z', None,
                               [c.c_void_p, c.c_void_p, c.c_float])
    is_valid = math.shared.bind('?IsValid@bCBox@@QEBA_NXZ', c.c_bool, [c.c_void_p])
    empty = math.boundary([None] * 4)['Ok']
    counts = Counter()

    def assignment(file, resource_results):
        multiple = PureWindowsPath(file).name.rsplit('.', 1)[0].endswith('L01')
        accepted = []
        for slot in resource_results[:4 if multiple else 1]:
            if slot is None or slot['state'] == 0:
                break
            accepted.append(slot)
        slots = (accepted + [None] * 4)[:4]
        return dict(level_count=len(accepted) if multiple else 1, slots=slots,
                    mesh_box=math.boundary(slots)['Ok'])

    def local_box(contributions, translation):
        box = math.box()
        math.invalidate(box)
        for part in reversed(contributions):
            math.merge(box, math.box(*map(math.read, part)))
        if not is_valid(box):
            set_box(box, math.vector(*map(math.read, translation)), 1.0)
        return math.bits(box)

    mounted = {row['location']: row for row in survey['mounted'] if not row['location'].endswith('/state_zero')}
    replay = survey['assignments']
    assert survey['exact_documents'] == 3092
    assert len(mounted) == survey['mounted_owners'] == len(replay['mounted']) == 1819
    assert set(mounted) == {row['location'] for row in replay['mounted']}
    for row in replay['mounted']:
        baseline = mounted[row['location']]
        ready = baseline['slots']
        last = max(i for i, slot in enumerate(ready) if slot is not None)
        failed = ready.copy()
        failed[last] = dict(ready[last], state=0)
        missing = [None, *failed[1:]]
        assert row['full']['mesh_box'] == baseline['bounds']['Ok'], row['location']
        for key, resolved in (('full', ready), ('missing_primary', missing), ('failed_last', failed)):
            assert row[key] == assignment(row['file'], resolved), (row['location'], key)
            counts['mounted_assignments'] += 1
            owner = row['owner']
            if owner is None:
                continue
            parts = [row[key]['mesh_box'] if name == 'eCMesh_PS' else empty for name in owner['classes']]
            assert owner[key] == local_box(parts, owner['translation']), (row['location'], key)
            counts['mounted_owner_comparisons'] += 1
            if key == 'full':
                counts['mounted_owner_boxes_matching_archive'] += owner[key] == owner['stored']
            else:
                counts[f'{key}_owner_boxes_changed'] += owner[key] != owner['full']

    for row in replay['slot_fixtures']:
        assert row['output'] == assignment(row['file'], row['resolved']), row['file']
        counts['slot_fixtures'] += 1
    for row in replay['owner_fixtures']:
        assert row['output'] == local_box(row['contributions'], row['translation']), row
        counts['owner_fixtures'] += 1
    math.shared.check_engine_absent()
    return dict(exact_documents=survey['exact_documents'], mounted_owners=len(mounted), **counts)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--survey', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    game = args.game.resolve()
    native = check_code(game)
    replay = check_replay(game, json.loads(args.survey.read_bytes()))
    args.out.write_text(json.dumps(dict(native=native, archive=replay), indent=2, sort_keys=True)
                        + '\n', encoding='utf-8')
    print('Mesh assignment:', replay)


if __name__ == '__main__':
    main()
