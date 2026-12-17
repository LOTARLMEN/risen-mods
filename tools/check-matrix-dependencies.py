"""Verify dynamic matrix notifications and dependency previews for Rev.2045."""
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
        (0x69e530, 0x69e808, '47019ce67b31613e0faa6025ca3172bbaddccd425cbfb8eb9020abc059e62735'),
        (0x69eee0, 0x69ef51, '859085cfa11efb22ee01904bb0937547ee5767864554238b7b6a0b9c683d81e8'),
        (0x69e830, 0x69e890, '5bbdb70a294ec03142447c50328638d0f561433b13d448cf42966edf42f450e7'),
        (0x69e8a0, 0x69e8e9, '929b7eeb4c7165c4f1c99fb376220cf77a2d5c5cecfa3fd822632d10554ebeed'),
        (0x6a8d70, 0x6a8e11, 'eddda4f2bbaac8489580b1bb1e345acd92632d5481085da7ce2dbc0e72ac84ea'),
        (0x6a8e90, 0x6a8ee6, 'a22d2f64ef6230d0cccebff61585c5bb69746123ccf7f96d3a2a1e7b15e430cb'),
    ),
    'SharedBase.dll': (
        (0x2bd80, 0x2bda4, 'bf3bbe24a7fe00dd32fcb1b12071eff3fdbb53581e9162f09edf0c776c2bac08'),
        (0x2d100, 0x2d11d, '070ab69a923ce6f3559d311da2c8a488ef6f5d80fab0d804c5021ba687f55d02'),
        (0x2a070, 0x2a264, '651392e5b0625b92f521af08e8a31c82050764a70224c68c80c2b7f3730ee527'),
    ),
}
FIXTURES = {'matrix_only': (True, True), 'unchanged': (False, False), 'box_only': (False, True),
            'validity_only': (False, True), 'equal_zero_bits': (False, False)}


def check_code(game, previous):
    base = previous['check_code'](game)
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
        (0x69e54c, '488b5110'), (0x69e56d, '488d8140010000'), (0x69e5ad, 'ff9030020000'),
        (0x69e5be, 'e998010000'), (0x69e621, '740432dbeb31'), (0x69e652, 'ff9030020000'),
        (0x69e6a0, '84db7526'), (0x69e723, '3ad0750f80fb01'), (0x69e741, 'ff90c8020000'),
        (0x69e77a, 'ff9038010000'), (0x69e7b4, 'ff9048020000'), (0x69ef04, '753b'),
        (0x69ef1c, 'ff90d0020000'), (0x69ef28, 'ff9038010000'), (0x69ef3b, 'ff9030010000'),
        (0x69e856, 'ffce'), (0x69e875, 'ff9080020000'), (0x69e8af, '668389e001000002'),
        (0x6a8d93, '80b8c800000000'), (0x6a8dc6, 'ffce'), (0x6a8deb, 'ff9078020000'),
        (0x6a8ed0, 'ff9030020000'), (0x69e1b2, '0f840f010000'), (0x69e2c7, '488d542420488d4c2438'),
    ):
        assert data(engine, address, len(code) // 2).hex() == code, hex(address)
        sites[hex(address)] = code
    imports = {}
    for address, export in (
        (0x69e5b8, '?Invalidate@bCBox@@QEAAXXZ'), (0x69e60a, '??XbCMatrix@@QEAAAEAV0@AEBV0@@Z'),
        (0x69e619, '?IsEqual@bCMatrix@@QEBA_NAEBV1@@Z'),
        (0x69e69a, '??XbCBox@@QEAAAEAV0@AEBVbCMatrix@@@Z'),
        (0x69e6bf, '?IsEqual@bCBox@@QEBA_NAEBV1@@Z'), (0x69e79a, '?Merge@bCBox@@QEAAXAEBV1@@Z'),
        (0x69eefc, '?IsEqual@bCMatrix@@QEBA_NAEBV1@@Z'),
    ):
        opcode, distance = struct.unpack('<2si', data(engine, address, 6))
        assert opcode == b'\xff\x15' and engine.iat[address + 6 + distance] == 'SharedBase.dll!' + export
        imports[hex(address)] = export
    calls = {}
    for module, address, target in (
        (engine, 0x69e756, 0x695e10), (engine, 0x69e8c7, 0x670cd0),
        (engine, 0x6a8da8, 0x5ef040), (shared, 0x2d10f, 0x2a070),
    ):
        opcode, distance = struct.unpack('<Bi', data(module, address, 5))
        assert opcode == 0xe8 and address + 5 + distance == target
        calls[hex(address)] = hex(target)
    table = next(rva for rva, export in engine.exports.items() if export == '??_7eCDynamicEntity@@6B@')
    expected = {0x130: 0x69e350, 0x138: 0x69e530, 0x230: 0x69e8a0, 0x240: 0x69eee0,
                0x248: 0x69eaf0, 0x2c8: 0x69e9e0, 0x2d0: 0x69e830, 0x2e0: 0x69e1a0}
    for slot, target in expected.items():
        assert struct.unpack('<Q', data(engine, table + slot, 8))[0] - engine.base == target
    return dict(modules=base['modules'], spans=spans, sites=sites, imports=imports, calls=calls,
                vtable={hex(slot): hex(target) for slot, target in expected.items()})


def compare(game, report, previous):
    helpers = runpy.run_path(str(HERE / 'check-portal-bsp-split.py'))
    shared = helpers['SharedMath'](game / 'bin')
    bits, read = helpers['bits'], helpers['read_float']
    box, matrix = c.c_float * 6, c.c_float * 16
    invalidate = shared.bind('?Invalidate@bCBox@@QEAAXXZ', None, [c.c_void_p])
    merge = shared.bind('?Merge@bCBox@@QEAAXAEBV1@@Z', None, [c.c_void_p] * 2)
    multiply = shared.bind('??XbCMatrix@@QEAAAEAV0@AEBV0@@Z', c.c_void_p, [c.c_void_p] * 2)
    equal = shared.bind('?IsEqual@bCMatrix@@QEBA_NAEBV1@@Z', c.c_bool, [c.c_void_p] * 2)
    roots = [*report['roots'], *report['root_fixtures']]
    for row in roots:
        tree = box()
        invalidate(tree)
        for child in row['children']:
            merge(tree, box(*map(read, child)))
        assert row['world_matrix'] == row['local'] and row['notify'], row['location']
        assert row['world_tree'] == bits(tree), row['location']
    root_counts = Counter('exact' if row['world_tree'] == row['previous_tree'] else 'different'
                          for row in report['roots'])
    assert dict(root_counts) == report['root_archived_tree']
    attached = [*report['samples'], *report['examples'].values(), *report['attached_fixtures']]
    probes = []
    for row in attached:
        candidate = matrix(*map(read, row['parent']))
        multiply(candidate, matrix(*map(read, row['local'])))
        changed = not equal(candidate, matrix(*map(read, row['previous_world'])))
        assert bits(candidate) == row['matrix'] and changed == row['notify'], row['location']
        probes.append(dict(row, matrix_changed=changed, error=None))
    cases = {row['location']: (row['notify'], row['replacement_sphere'] is not None)
             for row in report['attached_fixtures']}
    assert cases == FIXTURES
    node_decisions = previous['check_arithmetic'](game, probes)
    shared.check_engine_absent()
    return dict(roots=len(roots), attached=len(attached), node_decisions=node_decisions)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--survey', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    game = args.game.resolve()
    previous = runpy.run_path(str(HERE / 'check-world-node-boundary.py'))
    native = check_code(game, previous)
    survey = json.loads(args.survey.read_bytes())
    report = survey['matrix_dependencies']
    assert (survey['files'], survey['layers'], survey['non_root_entities']) == (3092, 412, 50406)
    assert len(report['roots']) == 412 and report['attached'] == 50406
    assert sum(report['decisions'].values()) == 50406 and len(report['samples']) == 50406 // 97
    checked = compare(game, report, previous)
    result = dict(native=native, exact_documents=survey['files'], checked=checked,
                  decisions=report['decisions'], root_archived_tree=report['root_archived_tree'])
    args.out.write_text(json.dumps(result, sort_keys=True, indent=2) + '\n', encoding='utf-8')
    print('Matrix dependencies:', report['decisions'], report['root_archived_tree'], checked)


if __name__ == '__main__':
    main()
