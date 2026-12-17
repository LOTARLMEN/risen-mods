"""Replay Rev.2045 mesh resource snapshots with checked native arithmetic."""

import argparse
from collections import Counter
import ctypes as c
import hashlib
import json
from math import isfinite
from pathlib import Path
import runpy
import struct


TOOLS = Path(__file__).parent


def f32(value):
    return c.c_float(value).value


SPANS = {
    'Engine.dll': (
        ('LoadMesh', 0x5c56e0, 0x5c572f, '15018fbba2ca665e5fdd173c7ba9eb5538dc0295b77ff57a039f53704a3e89c0'),
        ('GetLoDRange', 0x5c5b50, 0x5c5b76, '6ce0199f9586b8c6298859dc422398c7fa10092f644d8ed5d5c087553e37dc12'),
        ('SetMeshFileName', 0x5c5c20, 0x5c5ea1, '840a8637970648996a8cc2e2ad9a1f95e4593d1ec087fbd3bc3aad33d9d2c613'),
        ('LoadResourcesHeaderState', 0x686940, 0x68694e, 'd438145c1e9eecab0ea8e4d1606b122e7a0788ff2b04042b41c2be579040fbcf'),
        ('MeshConstructor', 0x5c5fa0, 0x5c5ff4, '48af496c8acde97063cf5b0853e6e1a734d67b224d581dd5708fe02726b35f74'),
        ('GetLevelOfDetailRange0', 0xc6880, 0xc6886, 'eb0f742c52b83017d76a58a689bbba5a601872efc4072d72676cb26996ec05a4'),
        ('GetLevelOfDetailRange1', 0xc68a0, 0xc68a6, '134ed106ecb4c0731a1b02877c0095f5a89ec4479ba77f00e81279cb7c06d2d8'),
        ('GetLevelOfDetailRange2', 0xc68c0, 0xc68c6, 'b1167c1d0f07d5238f9c804756df125eeeaaea8f1caacf3bf085a2bceecca99a'),
    ),
    'SharedBase.dll': (
        ('InverseTranslation', 0x24140, 0x2417f, 'd3765e5623b9d05ba45312e4fb3159120acd40c339489a554f935d08bc5ba485'),
        ('InvalidateBox', 0x2f360, 0x2f38a, '34c7f41c7ab402298415a3d0e216c3cf92cda01acbef8381ed0a771f752115c1'),
        ('MergeBox', 0x2f450, 0x2f4ba, 'd45d6bcd5fb0d0bab552fc4313815a14d4ec26a3b8ac4b4e973d9a451c01c411'),
    ),
}


def check_code(game):
    previous = runpy.run_path(str(TOOLS / 'check-prefetch-boundary.py'))['check_code'](game)
    pe = runpy.run_path(str(TOOLS / 'pe_disasm.py'))['PE']
    modules = {name: pe(str(game / 'bin' / name)) for name in SPANS}
    engine, shared = modules['Engine.dll'], modules['SharedBase.dll']
    shared_hash = hashlib.sha256(shared.d).hexdigest()
    assert shared_hash == 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'

    def read(module, rva, size):
        offset = module.off(rva)
        return module.d[offset:offset + size]

    spans = []
    for name, entries in SPANS.items():
        for label, start, end, digest in entries:
            assert hashlib.sha256(read(modules[name], start, end - start)).hexdigest() == digest, label
            spans.append(dict(module=name, label=label, rva=hex(start), size=end - start, sha256=digest))

    imports = {}
    for site, target in (
        (0x5c58dc, '?GetInvTranslated@bCVector@@QEBA?AV1@AEBV1@@Z'),
        (0x5c5929, 'g_fPosInfinity'),
        (0x5c5b98, '?Invalidate@bCBox@@QEAAXXZ'),
        (0x5c5bba, '?Merge@bCBox@@QEAAXAEBV1@@Z'),
    ):
        opcode = b'\x48\x8b\x05' if target == 'g_fPosInfinity' else b'\xff\x15'
        size = len(opcode) + 4
        instruction = read(engine, site, size)
        assert instruction.startswith(opcode)
        relative, = struct.unpack('<i', instruction[len(opcode):])
        assert engine.iat[site + size + relative] == 'SharedBase.dll!' + target
        imports[hex(site)] = target

    sites = {}
    for address, code in (
        (0x5c58aa, 'f6411810'), (0x5c58ba, '488b4910'), (0x5c590e, '3c01'),
        (0x5c593f, 'f30f59c0'), (0x5c5943, '0f2fc2'), (0x5c5946, '7214'),
        (0x5c594f, '488b54c340'), (0x5c5961, '488b4a30'),
        (0x5c5971, 'c744242001000000'), (0x5c5bad, '837a3800'),
        (0x686942, 'c7433801000000'),
    ):
        assert read(engine, address, len(code) // 2).hex() == code, hex(address)
        sites[hex(address)] = code

    table = next(rva for rva, name in engine.exports.items() if name == '??_7eCMesh_PS@@6B@')
    assert struct.unpack('<Q', read(engine, table + 0x240, 8))[0] - engine.base == 0x5c5b80
    assert shared.exports[0xcc03c] == 'g_fPosInfinity'
    assert read(shared, 0xcc03c, 4) == bytes.fromhex('ffff7f7f')
    return dict(previous=previous, shared_sha256=shared_hash, spans=spans, sites=sites, imports=imports)


class NativeMath:
    def __init__(self, game):
        helper = runpy.run_path(str(TOOLS / 'check-portal-bsp-split.py'))
        self.shared = helper['SharedMath'](game / 'bin')
        self.read = helper['read_float']
        self.bits = helper['bits']
        self.box = c.c_float * 6
        self.vector = c.c_float * 3
        self.invalidate = self.shared.bind('?Invalidate@bCBox@@QEAAXXZ', None, [c.c_void_p])
        self.merge = self.shared.bind('?Merge@bCBox@@QEAAXAEBV1@@Z', None, [c.c_void_p] * 2)

    def boundary(self, slots):
        box = self.box()
        self.invalidate(box)
        empty = self.bits(box)
        for slot in slots:
            if slot is None or slot['state'] == 0:
                continue
            bounds = list(map(self.read, slot['bounds']))
            ordered = all(start <= end for start, end in zip(bounds[:3], bounds[3:]))
            if slot['bounds'] != empty and (not ordered or not all(map(isfinite, bounds))):
                return {'Err': 'invalid mesh resource boundary'}
            self.merge(box, self.box(*bounds))
        return {'Ok': self.bits(box)}

    def selection(self, slots, query):
        if query['suppressed'] or query['center'] is None:
            return {'Ok': None}
        count = query['level_count']
        if count > 4:
            return {'Err': 'mesh prefetch level count exceeds four slots'}
        center = self.vector(*map(self.read, query['center']))
        position = self.vector(*map(self.read, query['position']))
        if not all(map(isfinite, (*center, *position))):
            return {'Err': 'nonfinite mesh prefetch position'}
        delta = self.vector()
        self.shared.subtract(center, delta, position)
        x, y, z = (f32(v * v) for v in delta)
        distance = f32(f32(x + y) + z)
        thresholds = list(map(self.read, query['ranges']))
        slot = max(0, count - 1)
        while slot > 0:
            threshold = thresholds[slot - 1]
            if not isfinite(threshold):
                return {'Err': 'nonfinite mesh prefetch range'}
            if not distance <= f32(threshold * threshold):
                break
            slot -= 1
        resource = slots[slot]
        request = 'missing_resource' if resource is None else 'missing_cache' if not resource['has_cache'] else 'submit'
        return {'Ok': dict(squared_distance=self.bits([distance])[0], slot=slot, request=request)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--survey', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    code = check_code(args.game)
    native = NativeMath(args.game.resolve())
    report = json.loads(args.survey.read_bytes())
    assert (report['exact_documents'], report['mounted_owners'], report['checked_chains']) == (3092, 1819, 389)
    assert sum(report['range_inputs'].values()) == report['mounted_owners']
    decisions = Counter()
    changed = 0
    original = {}
    for row in report['mounted'] + report['fixtures']:
        location, slots = row['location'], row['slots']
        boundary = native.boundary(slots)
        assert boundary == row['bounds'], location
        if location.endswith('/state_zero'):
            changed += boundary != original[location.removesuffix('/state_zero')]
        else:
            original[location] = boundary
        for query in row['queries']:
            result = native.selection(slots, query)
            assert result == query['result'], location
            if 'Err' in result:
                decisions['refused'] += 1
            elif result['Ok'] is None:
                decisions['gated'] += 1
            else:
                decisions[result['Ok']['request']] += 1
    assert changed == report['farthest_state_zero_changes_bounds']
    assert len(report['fixtures']) == 4
    native.shared.check_engine_absent()
    result = dict(native=code, exact_documents=report['exact_documents'],
                  mounted_owners=report['mounted_owners'], checked_chains=report['checked_chains'],
                  range_inputs=report['range_inputs'], changed_bounds=changed, selection_decisions=decisions,
                  boundaries=len(report['mounted']) + len(report['fixtures']), queries=sum(decisions.values()))
    args.out.write_text(json.dumps(result, sort_keys=True, indent=2) + '\n', encoding='utf-8')
    print(f"Mesh resources: {result['boundaries']} boundaries, {result['queries']} queries, {changed} changed bounds")


if __name__ == '__main__':
    main()
