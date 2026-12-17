"""Verify the parentless boundary dispatch and mounted root census for Rev.2045."""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import runpy
import struct


HERE = Path(__file__).parent
SPANS = {
    'Engine.dll': (
        (0x69b2b0, 0x69b98b, 'dff49c5e1a5cae25f978cf69601027cdf386b427d7c1e09947bdddab417631d5'),
        (0x69ca40, 0x69caaf, 'ddf6d04a18a2f6258761f8eb321e1cf95a443204686491947a030c7890e9aebe'),
        (0x69d2d0, 0x69d300, '61ce23ab1bd20c863c41f9f0a15fe0687582f5642d848cbae57602f19e590a45'),
        (0x69d3e0, 0x69d48d, 'da25d7707cbfedf9574ffa0b8b3f516199818e031428a0d332bbbc13d5adad2f'),
        (0x69e070, 0x69e18d, '2423bd4ef2b85c1b813aefa9174a9d170bd8c311d967958918c36bc51c8c2c68'),
        (0x69e1a0, 0x69e343, 'c5998effb39f0660c2654d64db13642fd4981f4aca19589e046630a63c7192f1'),
        (0x69e530, 0x69e808, '47019ce67b31613e0faa6025ca3172bbaddccd425cbfb8eb9020abc059e62735'),
        (0x69e980, 0x69e9ce, 'ddea1ac2ed39d0ecb97fbd3b0ac0fe51c3e3b1226717fe8bbd6bf1fc3cb88a65'),
        (0x69eaf0, 0x69ec1a, 'c393edef5a142dfe673f4bf72dea7b96c28c5c2e6b75826689498b5f58e7d9c7'),
        (0x6a0480, 0x6a0547, '6891e84fd299ca085c2580e44bda0d8e8d4da6766f1545c10b0dc454062bac10'),
        (0x6a59b0, 0x6a5cb7, '114cafde192d58ac9bbb3f56977f3f36cd77d591d0f9cb61fca5b5709e08e00b'),
        (0x6a5e80, 0x6a5eb1, '473aa77c5c67497f05d26daf92e6e62cf099f245820d6bfcd2e37b8ee8cd2be2'),
    ),
    'SharedBase.dll': (
        (0x2f2c0, 0x2f2e3, '2a6aca16ffe6a9ebc5b9d24efd239ff63de9153540b3f6686bc58cfbfa61b0cd'),
    ),
}


def read(module, rva, size):
    offset = module.off(rva)
    return module.d[offset:offset + size]


def check_native(game):
    setup = runpy.run_path(str(HERE / 'check-template-loading.py'))
    PE = runpy.run_path(str(HERE / 'pe_disasm.py'))['PE']
    hashes = {'Engine.dll': setup['ENGINE_HASH'], 'SharedBase.dll': setup['SHARED_HASH']}
    modules = {name: PE(str(game / 'bin' / name)) for name in hashes}
    checked = []
    for name, spans in SPANS.items():
        module = modules[name]
        assert hashlib.sha256(module.d).hexdigest() == hashes[name], name
        for start, end, expected in spans:
            assert hashlib.sha256(read(module, start, end - start)).hexdigest() == expected, hex(start)
            checked.append(dict(module=name, rva=hex(start), size=end - start, sha256=expected))

    engine = modules['Engine.dll']
    dynamic = next(at for at, name in engine.exports.items() if name == '??_7eCDynamicEntity@@6B@')
    slots = {0x28: 0x2a8b10, 0x48: 0x69f680, 0x138: 0x69e530, 0x1c0: 0x69e070, 0x248: 0x69eaf0,
             0x2c0: 0x69e980, 0x2c8: 0x69e9e0, 0x2e0: 0x69e1a0}
    for slot, target in slots.items():
        assert struct.unpack('<Q', read(engine, dynamic + slot, 8))[0] == engine.base + target, hex(slot)

    # Prologue and branch skip every write to the seed. The first call in the
    # parentless block reads it through SetBox before any child can be merged.
    assert read(engine, 0x69e1a0, 18).hex() == '48895c2410574883ec704883791000488bf9'
    opcode, displacement = struct.unpack('<2si', read(engine, 0x69e1b2, 6))
    assert opcode == b'\x0f\x84' and 0x69e1b8 + displacement == 0x69e2c7
    assert read(engine, 0x69e2c7, 10).hex() == '488d542420488d4c2438'

    # The loader calls UpdateAll(root, true) only below context version 210.
    assert read(engine, 0x69b5ca, 21).hex() == 'b8d200000066398424900000007312488b4f40b201'
    opcode, displacement = struct.unpack('<Bi', read(engine, 0x69b5df, 5))
    assert opcode == 0xe8 and 0x69b5e4 + displacement == 0x6a59b0

    imports = {}
    for site, export in (
        (0x69e2d1, '?SetBox@bCBox@@QEAAXAEBV1@@Z'),
        (0x69e2fc, '?Merge@bCBox@@QEAAXAEBV1@@Z'),
        (0x69e5b8, '?Invalidate@bCBox@@QEAAXXZ'),
    ):
        opcode, displacement = struct.unpack('<2si', read(engine, site, 6))
        assert opcode == b'\xff\x15'
        assert engine.iat[site + 6 + displacement] == 'SharedBase.dll!' + export
        imports[hex(site)] = export

    return dict(modules=hashes, spans=checked, slots={hex(k): hex(v) for k, v in slots.items()},
                imports=imports, root_branch='0x69e1b2 -> 0x69e2c7', seed='uninitialized_stack_box')


def check_survey(survey):
    roots = survey['roots']
    assert survey['exact_documents'] == 3092
    assert len(roots) == len({row['location'] for row in roots}) == 412
    assert all(row['matrix_update_matches_tree'] for row in roots)
    versions = Counter(row['context_version'] for row in roots)
    assert versions == {211: 5, 212: 407}
    assert all(not row['classes'] and not row['has_creator'] for row in roots)
    assert all(row['world_node_empty'] and row['context_matches_tree'] for row in roots)
    legacy = sum(count for version, count in versions.items() if version < 210)
    return dict(
        exact_documents=survey['exact_documents'],
        roots=len(roots),
        context_versions=versions,
        legacy_refresh_roots=legacy,
        roots_without_children=sum(row['direct_children'] == 0 for row in roots),
        roots_with_sets=sum(bool(row['classes']) for row in roots),
        roots_with_creator=sum(row['has_creator'] for row in roots),
        empty_local_nodes=sum(row['local_node_empty'] for row in roots),
        empty_world_nodes=sum(row['world_node_empty'] for row in roots),
        validity_flags=Counter(str(row['validity_flags']) for row in roots),
        context_matches_tree=sum(row['context_matches_tree'] is True for row in roots),
        matrix_update_matches_tree=len(roots),
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--survey', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    native = check_native(args.game.resolve())
    summary = check_survey(json.loads(args.survey.read_bytes()))
    result = dict(native=native, archive=summary)
    args.out.write_text(json.dumps(result, indent=2, sort_keys=True) + '\n', encoding='utf-8')
    print('Direct root boundary:', summary)


if __name__ == '__main__':
    main()
