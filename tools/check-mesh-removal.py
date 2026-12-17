"""Pin Rev.2045 mesh removal dispatch and compare the mounted replay."""

import argparse
from collections import Counter
import ctypes as c
import hashlib
import json
from pathlib import Path
import runpy
import struct


HERE = Path(__file__).parent
SPANS = (
    ('EmptyMeshName', 0x69fd20, 0x69fd72, 'a896a1794971f74e291e52e115d7490c50a1188757cd5260cc940085bd9013ff'),
    ('MeshClassName', 0x1757d0, 0x17585a, 'ca84cf70a0cf96fb0173f256047b80e70deaa39bc07056b4a4418eab068a7b91'),
    ('RemoveByClass', 0x6a5160, 0x6a520b, '3be34d0761abfb40066cad8d341342b94ac6d632cf7958d4672abb5aac86ed8d'),
    ('RemoveByType', 0x6a26d0, 0x6a2788, '1c5063b04ea31a3389219e886571f82e47bbd82f1d9d4eb6ece5613adfe91258'),
    ('RemoveAt', 0x6a2500, 0x6a26c0, '36e4679b1132de9d387d4f12eb46ccdf8527f5fa22fc4c0aded7d9675e89a3f4'),
    ('AddPropertySet', 0x6a4ee0, 0x6a5157, 'd79e83c694b9a4bb28a0dc529f7ddabb868746796aed36b4069057e3be837bd3'),
    ('SetEntity', 0x6b0760, 0x6b07c8, '16c1e27bc04fd58301ac353d3b05fb3554db2029097c1d0eac0e52c910cfe684'),
    ('GeometryCacheOut', 0x6a97b0, 0x6a9843, 'f5c6611b0f1f3fccc25dced71dc3e35d47aa0be5bafa57b7d6cf9c596756fbdc'),
    ('GeometryCacheIn', 0x6a9720, 0x6a97a3, '2fdef21c7f4ddf2fc59c83af9bdcef7f0c1aa335e890d02b4e14d3eeaf25d048'),
    ('TemplatePatchRemoveAndRefresh', 0x6af364, 0x6af504, 'bf636549530164db58a758adc3b7181b9b3956b8d245c794d166547b5e863114'),
    ('IlluminatedListener', 0x595c20, 0x595cc2, '5d298696948f14671dab72659bc9397a0c5bff2d7a6763b18524724c90ff94ad'),
    ('ColliderListener', 0x652190, 0x652299, '351ed5c603d4f723fcabd2d0030344ae5738709786940bf5072866ed82a27a26'),
    ('RigidBodyListener', 0x6588a0, 0x658961, '5a77b24ab894f111461774dd3283b84b63bc3a04a92518198922dd44dcd3e83a'),
    ('MeshListener', 0x6b02e0, 0x6b02e3, '01cb47d078b4841b8408ec4fe278efa83115c6f6e101972987507d2b2b57dcf0'),
    ('MeshCacheIn', 0x5c5990, 0x5c5993, 'b6cbececf1b07e74f37d57710c68c31f0b92cb08d51093252b321b07542e177b'),
    ('MeshCacheOut', 0x5c59a0, 0x5c59a3, 'b6cbececf1b07e74f37d57710c68c31f0b92cb08d51093252b321b07542e177b'),
)
MESH = 'eCMesh_PS'
LIGHT = 'eCIlluminated_PS'
BODY = 'eCRigidBody_PS'


def check_code(game):
    setup = runpy.run_path(str(HERE / 'check-template-loading.py'))
    PE = runpy.run_path(str(HERE / 'pe_disasm.py'))['PE']
    engine = PE(str(game / 'bin/Engine.dll'))
    assert hashlib.sha256(engine.d).hexdigest() == setup['ENGINE_HASH']

    def read(at, size):
        offset = engine.off(at)
        return engine.d[offset:offset + size]

    spans = []
    for name, start, end, digest in SPANS:
        assert hashlib.sha256(read(start, end - start)).hexdigest() == digest, name
        spans.append(dict(name=name, rva=hex(start), size=end - start, sha256=digest))

    calls = {}
    for at, target in (
        (0x69fd4a, 0x1757d0), (0x6a5204, 0x6a26d0), (0x6a271d, 0x6a2500),
        (0x6a2682, 0x6b0cc0), (0x6af40d, 0x6a26d0),
    ):
        opcode, rel = struct.unpack('<Bi', read(at, 5))
        assert opcode == 0xe8 and at + 5 + rel == target, hex(at)
        calls[hex(at)] = hex(target)

    sites = {}
    for at, expected in (
        (0x69fd46, '3c017528'), (0x69fd58, '41ff90900100'), (0x69fd5f, 'b803000000'),
        (0x6a51a6, 'ffce48ffcb'), (0x6a2726, '836328bf'), (0x6a274b, 'ff9030010000'),
        (0x6a2572, '448b63284423e0740f'), (0x6a2581, 'ff90d8010000'),
        (0x6a2591, 'c744242804000000'), (0x6a25e4, 'ff9090020000'),
        (0x6a25ea, 'ffc64983c6'), (0x6a25fd, '33d2498bcfff9090010000'),
        (0x6a2691, 'ff9088000000'), (0x6a26b1, 'ff90d0010000'), (0x6a2772, '834b2840'),
        (0x6a50d3, 'c744244803000000'), (0x6a5117, 'ff9090020000'),
        (0x6af42b, 'ff90b0010000'), (0x6af4da, 'ff90c0010000'), (0x6af4ed, 'ff9030010000'),
        (0x6a9765, 'ff9098020000'), (0x6a9815, 'ff90a0020000'),
        (0x5c5c10, 'b802000000c3'), (0x6b0680, '32c0c3'),
        (0x595cd0, 'b001c3'), (0x658970, 'b001c3'),
        (0x6a4410, 'c20000'), (0x6a4420, 'c20000'),
    ):
        assert read(at, len(expected) // 2).hex() == expected, hex(at)
        sites[hex(at)] = expected

    mesh_rtti_name = b'.?AVeCMesh_PS@@\0'
    assert read(0xc0b300, len(mesh_rtti_name)) == mesh_rtti_name
    opcode, rel = struct.unpack('<2si', read(0x6a51d2, 6))
    assert opcode == b'\xff\x15'
    assert engine.iat[0x6a51d8 + rel] == 'SharedBase.dll!??8bCString@@QEBA_NAEBV0@@Z'
    slots = {}
    for name, expected in (
        ('eCDynamicEntity', {0x190: 0x6a5160, 0x1c0: 0x69e070, 0x1d0: 0x6a9720, 0x1d8: 0x6a97b0}),
        ('eCTemplateEntity', {0x190: 0x6a5160, 0x1c0: 0x6a2330, 0x1d0: 0x6a4420, 0x1d8: 0x6a4410}),
        (MESH, {0xe8: 0x5c5c10, 0x130: 0x6b0680, 0x190: 0x6b0760,
                0x290: 0x6b02e0, 0x298: 0x5c5990, 0x2a0: 0x5c59a0}),
        (LIGHT, {0x130: 0x595cd0, 0x240: 0x6b03f0, 0x290: 0x595c20}),
        (BODY, {0x130: 0x658970, 0x290: 0x6588a0}),
        ('eCCollisionShape_PS', {0x130: 0x6522a0, 0x290: 0x652190}),
    ):
        table = next(rva for rva, export in engine.exports.items() if export == f'??_7{name}@@6B@')
        for slot, target in expected.items():
            assert struct.unpack('<Q', read(table + slot, 8))[0] == engine.base + target, (name, slot)
        slots[name] = {hex(slot): hex(target) for slot, target in expected.items()}
    return dict(engine_sha256=setup['ENGINE_HASH'], spans=spans, calls=calls, sites=sites, slots=slots)


def replay(classes, index, cached):
    if MESH not in classes:
        return {'Ok': 'missing_class'}
    if index is None or index >= min(len(classes), 255):
        return {'Ok': 'missing_type_slot'}
    if classes[index] != MESH:
        return {'Err': 'mesh type slot does not refer to the mesh class'}
    remaining = classes[:index] + classes[index + 1:]
    listener = None
    if {LIGHT, BODY}.intersection(remaining):
        listener = True
    elif set(remaining).issubset({MESH}):
        listener = False
    return {'Ok': {'remove': dict(index=index, notification_count=len(classes),
                                  cycle_owner_cache=cached, remaining_has_listener=listener)}}


def check_survey(game, survey):
    assert survey['exact_documents'] == 3092
    groups = survey['groups']
    assert len(groups) == len({(r['source'], tuple(r['classes'])) for r in groups})
    owners = Counter()
    listeners = Counter()
    expected_empty = Counter()
    for row in groups:
        classes = row['classes']
        slot = row['mesh_index']
        count = row['owners']
        source = row['source']
        assert classes.count(MESH) == 1 and classes.index(MESH) == slot
        owners[source] += count
        for key, cached in [('uncached', False), ('cached', True)]:
            assert {'Ok': row[key]} == replay(classes, slot, cached), (source, classes, key)
        listener = row['uncached']['remove']['remaining_has_listener']
        listeners[{True: 'true', False: 'false', None: 'unknown'}[listener]] += count
        if source.startswith('layer_') and set(classes).issubset({MESH, LIGHT}):
            expected_empty[(source, len(classes) - 1)] += count

    for row in survey['fixtures']:
        assert row['result'] == replay(row['classes'], row['mesh_index'], row['cached']), row

    math = runpy.run_path(str(HERE / 'check-mesh-resource-state.py'))['NativeMath'](game)
    set_box = math.shared.bind('?SetBox@bCBox@@QEAAXAEBVbCVector@@M@Z', None,
                               [c.c_void_p, c.c_void_p, c.c_float])
    cases = survey['empty_after_removal']
    assert len(cases) == len({row['location'] for row in cases})
    assert Counter((r['source'], r['retained_sets']) for r in cases) == expected_empty
    changed = Counter()
    for row in cases:
        result = math.box()
        set_box(result, math.vector(*map(math.read, row['translation'])), 1.0)
        assert row['explicit_refresh_box'] == math.bits(result), row['location']
        changed[row['source']] += row['explicit_refresh_box'] != row['stored_box']
    math.shared.check_engine_absent()
    return dict(exact_documents=survey['exact_documents'], class_signatures=len(groups), owners=owners,
                mounted_dispatches=2 * sum(owners.values()), listener_state=listeners,
                fixtures=len(survey['fixtures']), empty_remaining_layer_owners=len(cases),
                explicit_refresh_differs_from_archive=changed)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--survey', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    game = args.game.resolve()
    native = check_code(game)
    archive = check_survey(game, json.loads(args.survey.read_bytes()))
    args.out.write_text(json.dumps(dict(native=native, archive=archive), sort_keys=True, indent=2)
                        + '\n', encoding='utf-8')
    print('Mesh removal:', archive)


if __name__ == '__main__':
    main()
