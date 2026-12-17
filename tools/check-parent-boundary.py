"""Check one dynamic parent bounds update against Rev.2045 and isolated SharedBase."""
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
        (0x69e350, 0x69e527, 'f39734df7d8ee8374d7db5ed9bb0a7f1933e008696524746247021f2708a3722'),
        (0x6a5e80, 0x6a5eb1, '473aa77c5c67497f05d26daf92e6e62cf099f245820d6bfcd2e37b8ee8cd2be2'),
        (0x69eaf0, 0x69ec1a, 'c393edef5a142dfe673f4bf72dea7b96c28c5c2e6b75826689498b5f58e7d9c7'),
        (0x6a8e20, 0x6a8e80, '934ab464c38b9a6412722da327110efa0055ade3ac0f86bd4d37afc0735e549d'),
        (0x69e980, 0x69e9cd, '1bbc34937bed5191c1e02ca4772271aedb59737479dad14a52998b8baf1bb11d'),
    ),
    'SharedBase.dll': (
        (0x30130, 0x30176, '3ba14314d83febb2926dae557a2d4cb52da70c2086a5ce39609127e77bdf7b46'),
        (0x2f450, 0x2f4ba, 'd45d6bcd5fb0d0bab552fc4313815a14d4ec26a3b8ac4b4e973d9a451c01c411'),
    ),
}
FIXTURES = {
    'interior': 'retain', 'interior_growth': 'widen', 'exposed_shrink': 'rebuild',
    'exposed_growth': 'rebuild', 'reverse_zero': 'rebuild', 'root_context': 'set_context_box',
    'detached_empty': 'retain', 'nonfinite': 'refused',
}


def check_native(game):
    loader = runpy.run_path(str(HERE / 'check-template-loading.py'))
    PE = runpy.run_path(str(HERE / 'pe_disasm.py'))['PE']
    hashes = {'Engine.dll': loader['ENGINE_HASH'], 'SharedBase.dll': loader['SHARED_HASH']}
    modules = {name: PE(str(game / 'bin' / name)) for name in hashes}
    spans = []
    for name, module in modules.items():
        assert hashlib.sha256(module.d).hexdigest() == hashes[name]
        for start, end, digest in SPANS[name]:
            offset = module.off(start)
            assert hashlib.sha256(module.d[offset:offset + end - start]).hexdigest() == digest
            spans.append(dict(module=name, rva=hex(start), size=end - start, sha256=digest))
    engine = modules['Engine.dll']
    sites = {}
    for at, code in (
        (0x6a5e8c, 'ff90c0010000'), (0x6a5e92, '48837b1000'), (0x6a5ea4, '48ffa0300100'),
        (0x69e37a, '488d8780010000'), (0x69e38f, '488b5f20'), (0x69e3a0, '488d93a0000000'),
        (0x69e3b2, '488b5b18'), (0x69e3bb, '488b7710'), (0x69e437, '40b501'), (0x69e44f, '7541'),
        (0x69e47e, 'ff9048020000'), (0x69e49d, 'ff9048020000'), (0x69e4b5, 'ff9030010000'),
        (0x69e486, '4883bf1001000000'), (0x69e4df, '488d4b24'), (0x69e4d9, 'ff90b0000000'),
        (0x69e4fe, 'ff90b8000000'), (0x69e9c7, '48ffa0e00200'), (0x69ebfa, '66838fe001000002'),
        (0x6a8e65, 'ff9088020000'),
    ):
        offset = engine.off(at)
        assert engine.d[offset:offset + len(code) // 2].hex() == code, hex(at)
        sites[hex(at)] = code
    imports = {}
    for at, export in (
        (0x69e389, '?SetBox@bCBox@@QEAAXAEBV1@@Z'),
        (0x69e3ac, '?Merge@bCBox@@QEAAXAEBV1@@Z'),
        (0x69e447, '?Contains@bCBox@@QEBA_NAEBV1@@Z'),
        (0x69e46d, '?Merge@bCBox@@QEAAXAEBV1@@Z'),
        (0x69e4e8, '?SetBox@bCBox@@QEAAXAEBV1@@Z'),
    ):
        offset = engine.off(at)
        assert engine.d[offset:offset + 2] == b'\xff\x15'
        slot = at + 6 + struct.unpack_from('<i', engine.d, offset + 2)[0]
        assert engine.iat[slot] == 'SharedBase.dll!' + export, hex(at)
        imports[hex(at)] = export
    names = ('eCDynamicEntity', 'eCGeometryEntity')
    offsets = (0x130, 0x1c0, 0x238, 0x248, 0x260, 0x2c0, 0x2e0)
    targets = ((0x69e350, 0x69e070, 0x69e810, 0x69eaf0, 0x69eec0, 0x69e980, 0x69e1a0),
               (0x69ce90, 0x6a6d70, 0x6a8e20, 0x6a6170, 0x6a63a0, 0xd76c0, 0xa8d90))
    tables = {}
    for name, expected in zip(names, targets, strict=True):
        table = next(address for address, export in engine.exports.items() if export == f'??_7{name}@@6B@')
        observed = [struct.unpack_from('<Q', engine.d, engine.off(table + offset))[0] - engine.base
                    for offset in offsets]
        assert tuple(observed) == expected
        tables[name] = dict(zip(map(hex, offsets), map(hex, observed), strict=True))
    return dict(modules=hashes, spans=spans, sites=sites, imports=imports, vtables=tables)


def check_arithmetic(game, cases):
    helpers = runpy.run_path(str(HERE / 'check-portal-bsp-split.py'))
    shared = helpers['SharedMath'](game / 'bin')
    bits, read = helpers['bits'], helpers['read_float']
    box = c.c_float * 6
    merge = shared.bind('?Merge@bCBox@@QEAAXAEBV1@@Z', None, [c.c_void_p] * 2)
    contains = shared.bind('?Contains@bCBox@@QEBA_NAEBV1@@Z', c.c_bool, [c.c_void_p] * 2)
    empty = [0x7f7fffff] * 3 + [0xff7fffff] * 3

    def supports(row):
        if row == empty:
            return True
        a = list(map(read, row))
        return (all(map(math.isfinite, a)) and all(a[i] <= a[i + 3] for i in range(3))
                and empty[0] not in row[:3] and empty[3] not in row[3:])

    def native_box(row):
        return box(*map(read, row))

    outcomes = Counter()
    for case in cases:
        parent = case['parent']
        inputs = [case['world_node'], case['previous_tree'], *case['children']]
        if isinstance(parent, dict):
            inputs.append(parent['entity'])
        if not all(map(supports, inputs)):
            assert (case['action'], case['world_tree'], case['widened']) == ('refused', None, None), case
            outcomes['refused'] += 1
            continue
        tree = native_box(case['world_node'])
        for child in case['children']:
            merge(tree, native_box(child))
        widened = None
        if parent == 'context_root':
            action = 'set_context_box'
        elif parent == 'detached':
            action = 'retain'
        else:
            outer, previous = native_box(parent['entity']), native_box(case['previous_tree'])
            if any(a == b for a, b in zip(outer, previous, strict=True)):
                action = 'rebuild'
            elif contains(outer, tree):
                action = 'retain'
            else:
                action = 'widen'
                merge(outer, tree)
                widened = bits(outer)
        assert (case['action'], case['world_tree'], case['widened']) == (action, bits(tree), widened), case
        outcomes[action] += 1
    shared.check_engine_absent()
    return dict(outcomes)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', required=True, type=Path)
    parser.add_argument('--survey', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    game = args.game.resolve()
    static = check_native(game)
    survey = json.loads(args.survey.read_bytes())
    assert (survey['files'], survey['layers'], survey['non_root_entities']) == (3092, 412, 50406)
    parent = survey['parent_boundary']
    assert parent['cases'] == sum(parent['actions'].values()) == sum(parent['stored_tree'].values()) == 50818
    assert len(parent['differing_trees']) == parent['stored_tree']['different']
    assert {row['location']: row['action'] for row in parent['fixtures']} == FIXTURES
    rows = [*parent['samples'].values(), *parent['differing_trees'], *parent['fixtures']]
    outcomes = check_arithmetic(game, rows)
    result = dict(exact_documents=survey['files'], native=static, verified_cases=len(rows),
                  checked_actions=outcomes, census_actions=parent['actions'], stored_tree=parent['stored_tree'])
    args.out.write_text(json.dumps(result, sort_keys=True, indent=2) + '\n', encoding='utf-8')
    print('Parent boundary:', parent['actions'], parent['stored_tree'], len(rows), 'cross-checks')


if __name__ == '__main__':
    main()
