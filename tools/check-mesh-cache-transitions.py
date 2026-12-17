"""Check Rev.2045 mesh cache decisions and replay the mounted header boxes."""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import runpy
import struct


HERE = Path(__file__).parent
SPANS = (
    ('ResourcePayload', 0x6828f0, 0x682b4e, '6e0fa18393615b4abeb973c0219191ea82e28105cb8fe4253b48cfc9c412ef78'),
    ('FlushResource', 0x684340, 0x6843d7, '8fba603c9697655c4da010bf036618e90046334734449f0f1c41b6378632732e'),
    ('CacheResource', 0x6843e0, 0x68444a, '168f75e012af59d116099a17a01d85b16d758d627e891ee15b39cb8e644c09f0'),
    ('OnAsyncLoad', 0x684630, 0x6846ff, '9654f7c0752880d1ab9bf2a9f2ff4b4bdb516f27dbed92cd1755fbbbfa6c8996'),
    ('AsyncLoadHandler', 0x684710, 0x68477a, '660971f5f9e244637e2aa0897a8be1d0eeab72403de539fa7863ac9ea7be419b'),
    ('UpdatePrefetchData', 0x684780, 0x6848bc, '821711c627200e9a8de8cdd91a93f18cf72ed0b91a7a4477fdcc8c045b5efdbf'),
    ('LoadQueuedData', 0x6848d0, 0x684e86, '7f257a9f975b7b5331111970237e9d8fa919383fe574b2a8b1a2e854fcdddd7a'),
    ('LoadData', 0x684e90, 0x68517a, 'acb7c5b5df3733ad22840c33b9395dd849c4d7d01f43c12d9f31e4c11a1ec21c'),
    ('LoadDirect', 0x685180, 0x6852be, 'dfcc05a079cf62d0066a95c9dee240dcc211a252a749a2928917de036f4cd8ab'),
    ('QueueData', 0x6852d0, 0x685661, 'd214dfaf149ce44b0317d48f650db2d202821771d24be92522bc420375d82dc9'),
    ('Process', 0x6885c0, 0x6885de, '30cf4ac5c17579917c68ab2779427aa26e564a4d4c0cd76538e1ccf5e6834c3b'),
    ('MeshPrefetchData', 0x75dcd0, 0x75dd7a, 'c205dd83a8cc7cb8e65a71ccfbec7b19ac93206bb0476638f9d9aedc14c079e8'),
    ('MeshUnloadData', 0x75dd80, 0x75ddaf, '0ef3306307839345cce835c377199f88ec45f70f827070f30c3fdc08f26a46c5'),
    ('MeshLoadData', 0x75dfd0, 0x75e076, 'c790fa8845c14f9934f5f044daed6719f62e46980e83f5ae833dd18797effeb1'),
    ('MeshLoadDataV2', 0x75e080, 0x75e3e4, '9f44ab282f19fcd7f6b103a2e2ed9be4143c0d9c6e77c9927d6112c98e78425f'),
    ('OwnerCacheIn', 0x5c5990, 0x5c5993, 'b6cbececf1b07e74f37d57710c68c31f0b92cb08d51093252b321b07542e177b'),
    ('OwnerCacheOut', 0x5c59a0, 0x5c59a3, 'b6cbececf1b07e74f37d57710c68c31f0b92cb08d51093252b321b07542e177b'),
)


def check_code(game):
    code = runpy.run_path(str(HERE / 'check-prefetch-boundary.py'))
    engine_hash = code['ENGINE_HASH']
    PE = runpy.run_path(str(HERE / 'pe_disasm.py'))['PE']
    engine = PE(str(game / 'bin/Engine.dll'))
    assert hashlib.sha256(engine.d).hexdigest() == engine_hash

    def read(address, size):
        offset = engine.off(address)
        return engine.d[offset:offset + size]

    mesh_spans = tuple(span for span in code['SPANS'] if span[0] in {
        'MeshPrefetch', 'MeshBoundary', 'ResourceCachePrefetch',
    })
    assert len(mesh_spans) == 3
    spans = []
    for name, begin, end, digest in (*SPANS, *mesh_spans):
        assert hashlib.sha256(read(begin, end - begin)).hexdigest() == digest, name
        spans.append(dict(name=name, rva=hex(begin), size=end - begin, sha256=digest))

    calls = {}
    for site, opcode, target in (
        (0x5c5979, 0xe8, 0x6879d0), (0x687a0a, 0xe8, 0x6843e0),
        (0x687a16, 0xe8, 0x6852d0), (0x68564d, 0xe8, 0x685180),
        (0x68472f, 0xe9, 0x684630), (0x684cbf, 0xe8, 0x684e90),
        (0x68528e, 0xe8, 0x684e90), (0x685001, 0xe8, 0x6828f0),
        (0x6850b9, 0xe8, 0x6843e0), (0x684ff3, 0xe9, 0x685168),
        (0x6885cc, 0xe8, 0x6848d0), (0x6885d9, 0xe9, 0x684780),
        (0x684876, 0xe8, 0x6879d0), (0x75e05d, 0xe9, 0x75e080),
        (0x75dd14, 0xe8, 0x6879d0), (0x75dd55, 0xe8, 0x6879d0),
    ):
        op, relative = struct.unpack('<Bi', read(site, 5))
        assert op == opcode and site + 5 + relative == target, hex(site)
        calls[hex(site)] = hex(target)

    sites = {}
    for address, expected in (
        (0x685358, '80787001440f44ff'), (0x68538b, '3bc1763a'), (0x68547b, '897e38'),
        (0x68548a, 'c7463802000000'), (0x68555f, '897e3841294634'),
        (0x6850af, 'c7473803000000'), (0x685161, 'c7473800000000'),
        (0x684d3f, 'c7403800000000'), (0x684dbe, '837838027409'), (0x684371, 'c7433801000000'),
        (0x687a1b, '418b6e38'), (0x687a36, '41ff9058010000'), (0x684849, 'c7863004000000000000'),
        (0x75dd9e, '48c7838800000000000000'), (0x684ff8, '4533c0'), (0x68299a, '84db7430'),
        (0x5c5bad, '837a3800740d4883c270'),
    ):
        assert read(address, len(expected) // 2).hex() == expected, hex(address)
        sites[hex(address)] = expected

    slots = {0x148: 0x75dfd0, 0x158: 0x75dcd0, 0x160: 0x75dd80}
    table = next(rva for rva, export in engine.exports.items() if export == '??_7eCMeshResource2@@6B@')
    for slot, target in slots.items():
        assert struct.unpack('<Q', read(table + slot, 8))[0] == engine.base + target, hex(slot)
    return dict(engine_sha256=engine_hash, spans=spans, calls=calls, sites=sites,
                slots={hex(key): hex(value) for key, value in slots.items()})


def check_cycles(game, survey):
    math = runpy.run_path(str(HERE / 'check-mesh-resource-state.py'))['NativeMath'](game)
    cases = {row['location']: row for row in survey['mounted']}
    cycles = survey['cache_cycles']
    assert survey['exact_documents'] == 3092
    assert len(cycles) == len({row['location'] for row in cycles}) == survey['mounted_owners'] == 1819
    expected = (
        ('hard_limit', 1, 'defer'), ('open', 2, 'defer'), ('soft_limit', 2, 'none'),
        ('replay_pending', 2, 'defer'), ('load', 3, 'none'), ('replay_loaded', 3, 'dispatch'),
        ('evict', 1, 'none'), ('open', 2, 'defer'), ('load_failure', 0, 'none'),
        ('replay_failed', 0, 'none'),
    )
    counts = Counter()
    changes = Counter()
    for cycle in cycles:
        case = cases[cycle['location']]
        slots = case['slots']
        assert all(slot is None or slot['state'] == 1 for slot in slots)
        count = sum(slot is not None for slot in slots)
        assert count and cycle['slot'] == count - 1
        last = slots[count - 1]
        assert last['has_cache']
        baseline = math.boundary(slots)['Ok']
        assert case['bounds']['Ok'] == baseline
        for step, (event, state, prefetch) in zip(cycle['steps'], expected, strict=True):
            assert (step['event'], step['state'], step['prefetch']) == (event, state, prefetch)
            slots[count - 1] = dict(last, state=state)
            assert step['bounds'] == math.boundary(slots)['Ok'], cycle['location']
            if step['bounds'] != baseline:
                assert state == 0, cycle['location']
                if event == 'load_failure':
                    changes['single_slot' if count == 1 else 'multi_slot'] += 1
            counts[event] += 1
    assert changes['multi_slot'] == survey['farthest_state_zero_changes_bounds']
    math.shared.check_engine_absent()
    return dict(exact_documents=survey['exact_documents'], cycles=len(cycles),
                transitions=sum(counts.values()), events=counts, changed_on_failure=changes)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--survey', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    game = args.game.resolve()
    native = check_code(game)
    summary = check_cycles(game, json.loads(args.survey.read_bytes()))
    args.out.write_text(json.dumps(dict(native=native, archive=summary), indent=2, sort_keys=True)
                        + '\n', encoding='utf-8')
    print('Mesh cache transitions:', summary)


if __name__ == '__main__':
    main()
