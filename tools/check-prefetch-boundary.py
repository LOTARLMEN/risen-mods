"""Verify the Rev.2045 prefetch update paths and replay the exported sphere cases."""

import argparse
import ctypes
import hashlib
import json
from pathlib import Path
import runpy
import struct
from math import isfinite


ENGINE_HASH = '89ff6dcc07053e876948b02faa3a098fc66b9443d7e0c7e5525ecaa7a7b07c76'
SPANS = (
    ('BoundarySetAndUpdate', 0x69e2a2, 0x69e2c7, 'f980cfa0da06fa3bb14c5faddeae92ea3a97f153f6b3e09338f73f1497e86407'),
    ('MatrixSetAndUpdate', 0x69e741, 0x69e75b, '49ee889161e844e38ad6a84afc71296d3c03bf68bb94a90f2a958618b792f1b6'),
    ('UpdateEntity', 0x695e10, 0x695ee6, 'a4dcc5fd9bf6c79a3aaebf90c194a1fc12946a90bd38fe9428bc559b4b7e7f00'),
    ('AddEntity', 0x695f40, 0x69603a, '06f3dd029f3b1d197e7c708e11353c4cc697f4fe32d9245c5b08e70401dd4989'),
    ('GetPrefetchSphere', 0x6967e0, 0x69695d, '2a7edc41450361ab44bfe0c15a1f31aa9d3371949d6961e1742d1932dfb1eef1'),
    ('Create', 0x6958c0, 0x695a31, '537fe35483c3fd41aee4b2c3f77861f13afe20c474ead3c3a3aa47d96f221541'),
    ('SetDefaultCacheInRange', 0x695c10, 0x695d30, '4a5ecebdfccae112f39039883b4c78eee9d1383a9ce733f3c3c237f461f54a02'),
    ('WorldNodeSphere', 0x69eeb0, 0x69eeb8, '098efacf116d9d78a1fbd7706530f05b9fa725f1ad18ac0f6de8319fc9ecba24'),
    ('ReadDynamicSphere', 0x69f774, 0x69f7a4, '4f42a0a4d23e1d1fa62563c443825c5bbbb05e797f045dd7e46bdddb425e6c17'),
    ('ReadEntityFlags', 0x6a2f28, 0x6a2ff1, 'cbaa1f464dcdd9e8018ac468554fd36b77069b717f34b0639270a3a8ae49a8c9'),
    ('ReadGeometryRanges', 0x6a8add, 0x6a8b59, 'd567682c4603ace7b928024e032f7925b1f3070ab58af6b64eb6c988f6ffe31a'),
    ('AdminPrefetch', 0x696340, 0x6963ac, '3d8fc79794fb2366269b4196042c174082efa53c7f59486dc80ff65f869a7db6'),
    ('TestPrefetchRange', 0x6965d0, 0x6965e9, '901388191493634160c8471589bb84a014a1573e42e9f87d5da4b414677890e8'),
    ('PrefetchDispatch', 0x6965f0, 0x696615, '42fb5747e314c09ccc5288eee3cf707c77ff7247f705405c7e8fb65f10d0eba4'),
    ('EntityPrefetch', 0x6a5770, 0x6a5827, '6d20c31c59c0f442974d0af279043d6d8deda81d361e1f631c707dafe6b1c402'),
    ('MeshPrefetch', 0x5c58a0, 0x5c5989, 'e1d065ea95bed55b25c0f4097ab0fad1d07a644721640a69728663b3a1a69fa9'),
    ('MeshBoundary', 0x5c5b80, 0x5c5bd7, '92edbcbed424e8c5e702e736eda2eb8cf10897fc11b84a6c3307035ff0f765c4'),
    ('ResourceCachePrefetch', 0x6879d0, 0x687ac6, '258fe0994292ff3ce9e876d1368ebacd3704f990707822d53fc85de9f852bf31'),
)


def check_code(game):
    pe = runpy.run_path(str(Path(__file__).with_name('pe_disasm.py')))['PE']
    engine = pe(str(game / 'bin/Engine.dll'))
    assert hashlib.sha256(engine.d).hexdigest() == ENGINE_HASH

    def read(address, size):
        offset = engine.off(address)
        return engine.d[offset:offset + size]

    spans = []
    for name, begin, end, digest in SPANS:
        assert hashlib.sha256(read(begin, end - begin)).hexdigest() == digest, name
        spans.append(dict(name=name, rva=hex(begin), size=end - begin, sha256=digest))

    calls = {}
    for site, target in (
        (0x69e2c2, 0x695e10), (0x69e756, 0x695e10),
        (0x695e3b, 0x6967e0), (0x695e50, 0x217ba0), (0x695e85, 0x2182d0),
        (0x695eab, 0x217960), (0x695ed1, 0x695f40), (0x695f64, 0x6967e0),
        (0x69637b, 0x217570), (0x5c5979, 0x6879d0),
        (0x687a0a, 0x6843e0), (0x687a16, 0x6852d0),
    ):
        opcode, relative = struct.unpack('<Bi', read(site, 5))
        assert opcode == 0xe8 and site + 5 + relative == target, hex(site)
        calls[hex(site)] = hex(target)

    slots = {}
    for name, slot, target in (
        ('eCDynamicEntity', 0x1c8, 0x6a5770), ('eCDynamicEntity', 0x268, 0x69eeb0),
        ('eCMesh_PS', 0x2a8, 0x5c58a0),
    ):
        table = next(rva for rva, export in engine.exports.items() if export == f'??_7{name}@@6B@')
        assert struct.unpack('<Q', read(table + slot, 8))[0] - engine.base == target, name
        slots[f'{name}+{slot:#x}'] = hex(target)
    return dict(engine_sha256=ENGINE_HASH, spans=spans, calls=calls, slots=slots)


def number(bits):
    return struct.unpack('<f', struct.pack('<I', bits))[0]


def expected_actions(row):
    if not (row['enabled'] and row['world_node_valid']):
        return [dict(action=action) for action in ('retain', 'remove', 'remove')]

    def refused(error):
        return dict(action='refused', error=error)

    cache, view = map(number, (row['cache_in_range'], row['view_range']))
    if not all(map(isfinite, (cache, view))):
        return [refused('nonfinite prefetch range')] * 3

    radius, *center = row['node']
    if cache > 0:
        prefetch_radius = row['cache_in_range']
    else:
        expansion = view if view > 0 else number(row['default_cache_in_range'])
        rounded = ctypes.c_float(number(radius) + expansion).value
        prefetch_radius = struct.unpack('<I', struct.pack('<f', rounded))[0]
    sphere = [prefetch_radius, *center]
    if not all(isfinite(number(bits)) for bits in sphere):
        return [refused('nonfinite prefetch sphere')] * 3
    fields = dict(sphere=sphere, warn=0 < cache < view)
    scene = (dict(action='refresh', scene=row['node'], **fields) if isfinite(number(radius))
             else refused('nonfinite scene sphere'))
    return [dict(action='add', **fields), dict(action='refresh', scene=None, **fields), scene]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--survey', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    evidence = check_code(args.game)
    report = json.loads(args.survey.read_bytes())
    assert (report['files'], report['layers'], report['entities']) == (3092, 412, 50818)
    assert sum(report['archive_cases'].values()) == report['entities']
    assert set(report['examples']) == set(report['archive_cases']) - {'missing_flag'}
    assert len(report['fixtures']) == 10
    cases = [*report['examples'].values(), *report['samples'], *report['fixtures']]
    for row in cases:
        assert expected_actions(row) == row['actions'], row['location']
    result = dict(native=evidence, exact_documents=report['files'], archive_cases=report['archive_cases'],
                  checked_inputs=len(cases), checked_actions=3 * len(cases))
    args.out.write_text(json.dumps(result, sort_keys=True, indent=2) + '\n', encoding='utf-8')
    print(f"Prefetch: {result['checked_actions']} actions, {report['archive_cases']}")


if __name__ == '__main__':
    main()
