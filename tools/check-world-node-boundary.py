"""Check the attached dynamic world-node preview against Rev.2045 SharedBase."""
import argparse
from collections import Counter
import ctypes as c
import hashlib
import json
import math
from pathlib import Path
import runpy
import struct


HERE = Path(__file__).parent
SPANS = {
    'Engine.dll': (
        (0x69e1a0, 0x69e343, 'c5998effb39f0660c2654d64db13642fd4981f4aca19589e046630a63c7192f1'),
        (0x69e9e0, 0x69eae4, 'dd6c064a45f698609d654a7325a982c23978ce34d7c5eab873d3b9f1f5541731'),
        (0x69eaf0, 0x69ec1a, 'c393edef5a142dfe673f4bf72dea7b96c28c5c2e6b75826689498b5f58e7d9c7'),
        (0x6a89b0, 0x6a8bb3, 'fc78aa22407f0384a37174bd5aba37893c83b626cdfb2d22e2965261231e91d5'),
        (0x6a8bc0, 0x6a8c56, '6bb81bbae76ca44f742ec0c2c401f2af37f4ea22f7dc3541d20f50808affa199'),
    ),
    'SharedBase.dll': (
        (0x30e70, 0x30e87, '16d7afa825f676c4b9de4577dbec8c9bbf09152f6d34435026c14476d1f6ebfb'),
        (0x2f960, 0x2fdde, 'd575b239ef58c80ec84304027f74308460ef097331e157c7b71f3cdc787d7b64'),
        (0x9a810, 0x9a8d9, '238d7a61ffaed9249621ca73fe1ba969ce3b6b9a80c7a3315a2f5af123d4d189'),
        (0x9a9c0, 0x9ac2f, 'aa45c1d074e062e5251b135f5316d6cdff046b3741507265fb7c66ce9219d953'),
        (0x2fff0, 0x30042, 'b33e3d4f59e375622f9714c0febc8add8bb3e5aaf23a7266bde123f4a47f5f9d'),
        (0x303d0, 0x3042e, 'f7bd17a5cda878bc0b52702f9a6c54bdceb638d395b8a8069d2b646d74b57341'),
        (0x23a40, 0x23a67, '3b3ee02c07af74331d1cbb62dae8495a53a1a93f02f0f2133d814e96082e0406'),
    ),
}
FIXTURES = {
    'same_box': 'retain', 'changed_validity': 'write', 'empty_update': 'write',
    'empty_retain': 'retain', 'affine_shear': 'write', 'projective': 'write',
    'corner_signed_zero': 'retain', 'divisor_threshold': 'write',
    'below_divisor_threshold': 'write', 'invalid_matrix': 'refuse', 'sphere_overflow': 'refuse',
}


def check_code(game):
    previous = runpy.run_path(str(HERE / 'check-parent-boundary.py'))['check_native'](game)
    PE = runpy.run_path(str(HERE / 'pe_disasm.py'))['PE']
    modules = {name: PE(str(game / 'bin' / name)) for name in SPANS}

    def data(module, address, size):
        offset = module.off(address)
        return module.d[offset:offset + size]

    spans = []
    for name, reviewed in SPANS.items():
        for start, end, digest in reviewed:
            assert hashlib.sha256(data(modules[name], start, end - start)).hexdigest() == digest, hex(start)
            spans.append(dict(module=name, rva=hex(start), size=end - start, sha256=digest))
    engine, shared = modules['Engine.dll'], modules['SharedBase.dll']
    sites = {}
    for address, code in (
        (0x69e1aa, '4883791000'), (0x69e1b2, '0f840f010000'), (0x69e1d3, '488d81a8010000'),
        (0x69e1f7, '488d5760'), (0x69e21a, '488d8780010000'), (0x69e247, 'b800000100'),
        (0x69e276, 'b800400000'), (0x69e28e, '443ac0750f80f901'), (0x69e2ad, 'ff90c8020000'),
        (0x69e9ed, '4881c180010000'), (0x69ea0d, '0fbaf10f'), (0x69ea74, 'f30f5935b42b3500'),
        (0x69eb03, '4881c1a0000000'), (0x69eb8e, 'f30f59359a2a3500'),
        (0x6a8a16, '488d8ba0000000'), (0x6a8a23, '488d8bb8000000'),
        (0x6a8beb, '488d8fa0000000'), (0x6a8bfb, '488d8fb8000000'),
        (0x9f1630, '0000003f'),
    ):
        assert data(engine, address, len(code) // 2).hex() == code, hex(address)
        sites[hex(address)] = code
    imports = {}
    for address, export in (
        (0x69e1ed, '?IsValid@bCBox@@QEBA_NXZ'),
        (0x69e200, '??XbCBox@@QEAAAEAV0@AEBVbCMatrix@@@Z'),
        (0x69e229, '?IsEqual@bCBox@@QEBA_NAEBV1@@Z'),
        (0x69e9f4, '?SetBox@bCBox@@QEAAXAEBV1@@Z'),
        (0x69ea01, '?IsValid@bCBox@@QEBA_NXZ'),
        (0x69ea5b, '?GetInvTranslated@bCVector@@QEBA?AV1@AEBV1@@Z'),
        (0x69ea66, '?GetMagnitude@bCVector@@QEBAMXZ'),
        (0x69ea83, '?GetCenter@bCBox@@QEBA?AVbCVector@@XZ'),
        (0x69eb0d, '?SetBox@bCBox@@QEAAXAEBV1@@Z'),
        (0x69eb72, '?GetInvTranslated@bCVector@@QEBA?AV1@AEBV1@@Z'),
        (0x69eb7d, '?GetMagnitude@bCVector@@QEBAMXZ'),
        (0x69eb96, '?GetCenter@bCBox@@QEBA?AVbCVector@@XZ'),
        (0x6a8a1d, '??6bCBox@@QEAAAEAVbCIStream@@AEAV1@@Z'),
        (0x6a8a2d, '??6bCSphere@@QEAAAEAVbCIStream@@AEAV1@@Z'),
        (0x6a8bf5, '??5bCBox@@QEBAAEAVbCOStream@@AEAV1@@Z'),
        (0x6a8c05, '??5bCSphere@@QEBAAEAVbCOStream@@AEAV1@@Z'),
    ):
        opcode, distance = struct.unpack('<2si', data(engine, address, 6))
        assert opcode == b'\xff\x15' and engine.iat[address + 6 + distance] == 'SharedBase.dll!' + export
        imports[hex(address)] = export

    def direct(module, address, callee):
        opcode, distance = struct.unpack('<Bi', data(module, address, 5))
        assert opcode == 0xe8 and address + 5 + distance == callee
        return hex(address), hex(callee)

    calls = dict([direct(engine, 0x69e2c2, 0x695e10), direct(shared, 0x30e79, 0x2f960),
                  direct(shared, 0x2fa23, 0x9a9c0), direct(shared, 0x2fb27, 0x9a810),
                  direct(shared, 0x2fcdf, 0x9a9c0)])
    corners = struct.unpack('<8I', data(shared, 0x2fdc0, 32))
    assert corners == (0x2fc39, 0x2fc4a, 0x2fc60, 0x2fc75, 0x2fc85, 0x2fc8c, 0x2fca2, 0x2fcb7)
    table = next(rva for rva, export in engine.exports.items() if export == '??_7eCDynamicEntity@@6B@')
    setter = struct.unpack('<Q', data(engine, table + 0x2c8, 8))[0] - engine.base
    assert setter == 0x69e9e0
    return dict(modules=previous['modules'], spans=spans, sites=sites, imports=imports,
                calls=calls, world_node_setter=hex(setter), corner_targets=list(map(hex, corners)))


def action(row):
    if row['error'] is not None:
        return 'refuse'
    return 'write' if row['replacement_sphere'] is not None else 'retain'


def check_arithmetic(game, rows):
    helpers = runpy.run_path(str(HERE / 'check-portal-bsp-split.py'))
    shared = helpers['SharedMath'](game / 'bin')
    bits, read = helpers['bits'], helpers['read_float']
    box, matrix, point = c.c_float * 6, c.c_float * 16, c.c_float * 3
    bind = shared.bind
    transform = bind('??XbCBox@@QEAAAEAV0@AEBVbCMatrix@@@Z', c.c_void_p, [c.c_void_p] * 2)
    is_valid = bind('?IsValid@bCBox@@QEBA_NXZ', c.c_bool, [c.c_void_p])
    equal = bind('?IsEqual@bCBox@@QEBA_NAEBV1@@Z', c.c_bool, [c.c_void_p] * 2)
    center = bind('?GetCenter@bCBox@@QEBA?AVbCVector@@XZ', c.c_void_p, [c.c_void_p] * 2)
    delta = bind('?GetInvTranslated@bCVector@@QEBA?AV1@AEBV1@@Z', c.c_void_p, [c.c_void_p] * 3)
    magnitude = bind('?GetMagnitude@bCVector@@QEBAMXZ', c.c_float, [c.c_void_p])
    empty = [0x7f7fffff] * 3 + [0xff7fffff] * 3

    def supports(values):
        return bits(values) == empty or (is_valid(values) and all(map(math.isfinite, values))
                                         and all(values[i] <= values[i + 3] for i in range(3)))

    def sphere_for_valid_box(bounds):
        difference, midpoint = point(), point()
        delta(point(*bounds[3:]), difference, point(*bounds[:3]))
        center(bounds, midpoint)
        return [magnitude(difference) * 0.5, *midpoint]

    def verify(row):
        m = matrix(*map(read, row['matrix']))
        bounds = box(*map(read, row['local_box']))
        previous = box(*map(read, row['previous_box']))
        if not supports(bounds) or not supports(previous) or not all(map(math.isfinite, m)):
            assert action(row) == 'refuse', row
            return
        local_valid = is_valid(bounds)
        if local_valid:
            transform(bounds, m)
        if not supports(bounds):
            assert action(row) == 'refuse', row
            return
        sphere = None
        if row.get('matrix_changed', False) or local_valid != row['tree_valid'] or not equal(bounds, previous):
            sphere = [0xff7fffff, 0, 0, 0]
            if is_valid(bounds):
                values = sphere_for_valid_box(bounds)
                if not all(map(math.isfinite, values)):
                    assert action(row) == 'refuse', row
                    return
                sphere = bits(values)
        assert row['error'] is None, row
        assert (row['world_box'], row['replacement_sphere']) == (bits(bounds), sphere), row

    for row in rows:
        verify(row)
    # Match the asymmetric box used by the property-set narrowing regression.
    result = sphere_for_valid_box(box(read(0xc2ca0001), -3, -2, 31, 7, 8))
    assert bits(result)[1] == 0xc20c0001
    shared.check_engine_absent()
    return dict(Counter(action(row) for row in rows))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--survey', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    game = args.game.resolve()
    native = check_code(game)
    survey = json.loads(args.survey.read_bytes())
    assert (survey['files'], survey['layers'], survey['non_root_entities']) == (3092, 412, 50406)
    report = survey['world_node']
    assert report['cases'] == 50406 and report['missing_flag'] == 0
    assert sum(report['matrix_kind'].values()) == sum(report['previous_box'].values()) == report['cases']
    assert sum(report['sphere_update'].values()) == report['cases']
    assert len(report['samples']) == report['cases'] // 97
    assert {row['location']: action(row) for row in report['fixtures']} == FIXTURES
    cases = [*report['samples'], *report['examples'].values(), *report['fixtures']]
    decisions = check_arithmetic(game, cases)
    result = dict(native=native, exact_documents=survey['files'], cases=report['cases'], checked=len(cases),
                  native_decisions=decisions, matrix_kind=report['matrix_kind'],
                  previous_box=report['previous_box'], sphere_update=report['sphere_update'])
    args.out.write_text(json.dumps(result, sort_keys=True, indent=2) + '\n', encoding='utf-8')
    print('World node:', report['previous_box'], report['sphere_update'], len(cases), 'cross-checks')


if __name__ == '__main__':
    main()
