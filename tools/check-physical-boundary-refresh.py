"""Compare retained physical-set boundary refresh against Rev.2045 code and arithmetic."""

import argparse
from collections import Counter
import ctypes as c
import hashlib
import json
from math import isfinite
from pathlib import Path
import runpy
import struct


HERE = Path(__file__).parent
SPANS = (
    ('ColliderBoundary', 0x652b00, 439, '70a98944e568f9d7addf728bc62c8dace5d8b193013ee9df571fd8359be0e630'),
    ('RigidBodyBoundary', 0x658820, 117, '89cae4b033dafe0ec8bec7ade43142f1d153fed549b3caa83957596f9f14a81d'),
    ('HasVisual', 0x6a5cc0, 120, '3ae1ed8ce7dc7566ce1d80fa8ace2faa5874d2598d6ccaa3e1df3cff13c43a87'),
    ('ColliderCopy', 0x651f70, 535, 'ad5e721092baa004f37d02aca226ff0cd088c5aed2105c4dbe07c96225c35b25'),
    ('ShapeCopy', 0x5ee940, 500, 'a0e9e364925c2b014e0b897fb2a9fe08df5a672683ead679e4dde89ea07ada06'),
    ('TemplateLocalNode', 0x6af560, 177, '48e30a8c81f91ddde7a250026c26bd4ba292b5f71cd6256dbafcfd0ad7093117'),
    ('DynamicBoundary', 0x69e070, 285, '2423bd4ef2b85c1b813aefa9174a9d170bd8c311d967958918c36bc51c8c2c68'),
    ('DynamicChildBoundary', 0x69e1a0, 419, 'c5998effb39f0660c2654d64db13642fd4981f4aca19589e046630a63c7192f1'),
    ('DynamicParentBoundary', 0x69e350, 471, 'f39734df7d8ee8374d7db5ed9bb0a7f1933e008696524746247021f2708a3722'),
    ('DynamicWorldNodeSetter', 0x69e9e0, 260, 'dd6c064a45f698609d654a7325a982c23978ce34d7c5eab873d3b9f1f5541731'),
    ('DynamicWorldTreeSetter', 0x69eaf0, 298, 'c393edef5a142dfe673f4bf72dea7b96c28c5c2e6b75826689498b5f58e7d9c7'),
    ('UpdateBoundary', 0x6a5e80, 49, '473aa77c5c67497f05d26daf92e6e62cf099f245820d6bfcd2e37b8ee8cd2be2'),
    ('TemplatePatchRefresh', 0x6af364, 416, 'bf636549530164db58a758adc3b7181b9b3956b8d245c794d166547b5e863114'),
)


def native_evidence(game):
    setup = runpy.run_path(str(HERE / 'check-template-loading.py'))
    PE = runpy.run_path(str(HERE / 'pe_disasm.py'))['PE']
    hashes = {'Engine.dll': setup['ENGINE_HASH'], 'SharedBase.dll': setup['SHARED_HASH']}
    modules = {name: PE(str(game / 'bin' / name)) for name in hashes}
    for name, mod in modules.items():
        assert hashlib.sha256(mod.d).hexdigest() == hashes[name], name
    engine = modules['Engine.dll']

    def read(at, count):
        offset = engine.off(at)
        return engine.d[offset:offset + count]

    spans = []
    for name, start, length, digest in SPANS:
        assert hashlib.sha256(read(start, length)).hexdigest() == digest, name
        spans.append(dict(name=name, rva=hex(start), size=length, sha256=digest))

    sites = {}
    for at, expected in (
        (0x652b15, 'f6411810'), (0x652b3c, 'e87f31050084c00f851f010000'),
        (0x652c79, '807a5201750d4883c26c'), (0x658846, '7434'), (0x658871, '7509'),
        (0x69e0cd, '4533c0ff9040020000'), (0x6af5ca, '41b001ff9040020000'),
        (0x6af4da, 'ff90c0010000'), (0x6af4ed, 'ff9030010000'),
        (0x595200, 'b83d000000c3'), (0x65c710, 'b80d000000c3'), (0x657e80, 'b80e000000c3'),
        (0x5c5be0, 'b001c3'), (0x6b0330, '32c0c3'),
        (0x69e15d, 'ff90e0020000'), (0x69e2ad, 'ff90c8020000'), (0x69e316, 'ff9048020000'),
        (0x69e3dc, '0f2e87a0000000'), (0x6a5e8c, 'ff90c0010000'), (0x6a5ea4, '48ffa0300100'),
    ):
        assert read(at, len(expected) // 2).hex() == expected, hex(at)
        sites[hex(at)] = expected

    imports = {}
    for at, op, name in (
        (0x652b51, b'\xff\x15', '?Invalidate@bCBox@@QEAAXXZ'),
        (0x652c86, b'\xff\x15', '?Merge@bCBox@@QEAAXAEBV1@@Z'),
        (0x652c60, b'\xff\x15', '?Scale@bCBox@@QEAAXM@Z'),
        (0x658876, b'\xff\x15', '?Clear@bCBox@@QEAAXXZ'),
        (0x6b03f4, b'\xff\x25', '?Invalidate@bCBox@@QEAAXXZ'),
        (0x5eeb0d, b'\xff\x15', '?SetBox@bCBox@@QEAAXAEBV1@@Z'),
    ):
        code, rel = struct.unpack('<2si', read(at, 6))
        assert code == op and engine.iat[at + 6 + rel] == 'SharedBase.dll!' + name, hex(at)
        imports[hex(at)] = name

    slots = {}
    for cls, expected in (
        ('eCMesh_PS', {0x128: 0x5c5be0}),
        ('eCCollisionShape_PS', {0xe8: 0x657e80, 0x128: 0x6b0330, 0x240: 0x652b00}),
        ('eCRigidBody_PS', {0xe8: 0x65c710, 0x128: 0x6b0330, 0x240: 0x658820}),
        ('eCIlluminated_PS', {0xe8: 0x595200, 0x128: 0x6b0330, 0x240: 0x6b03f0}),
        ('eCDynamicEntity', {0x130: 0x69e350, 0x1c0: 0x69e070, 0x248: 0x69eaf0,
                            0x2c8: 0x69e9e0, 0x2e0: 0x69e1a0}),
    ):
        table = next(at for at, export in engine.exports.items() if export == f'??_7{cls}@@6B@')
        for offset, target in expected.items():
            assert struct.unpack('<Q', read(table + offset, 8))[0] == engine.base + target, (cls, offset)
        slots[cls] = {hex(offset): hex(target) for offset, target in expected.items()}
    return dict(modules=hashes, spans=spans, sites=sites, imports=imports, slots=slots)


class Reference:
    def __init__(self, game):
        setup = runpy.run_path(str(HERE / 'check-mesh-resource-state.py'))
        self.math = setup['NativeMath'](game)
        self.f32 = setup['f32']
        bind = self.math.shared.bind
        self.set_box = bind('?SetBox@bCBox@@QEAAXAEBVbCVector@@M@Z', None, [c.c_void_p, c.c_void_p, c.c_float])
        self.scale_box = bind('?Scale@bCBox@@QEAAXM@Z', None, [c.c_void_p, c.c_float])
        self.clear_box = bind('?Clear@bCBox@@QEAAXXZ', None, [c.c_void_p])
        self.valid = bind('?IsValid@bCBox@@QEBA_NXZ', c.c_bool, [c.c_void_p])
        self.absolute = bind('g_fabsf', c.c_float, [c.c_float])
        self.sqrt = bind('g_sqrtf', c.c_float, [c.c_float])
        self.empty = self.math.boundary([None] * 4)['Ok']
        self.overflowed_empty = [0x7f800000] * 3 + [0xff800000] * 3

    def scale(self, axis):
        values = list(map(self.math.read, axis))
        if not all(map(isfinite, values)):
            raise ValueError('nonfinite collider owner basis')
        x, y, z = (self.f32(v * v) for v in values)
        square = self.f32(self.f32(x + y) + z)
        if not isfinite(square):
            raise ValueError('collider owner basis magnitude overflows')
        return self.sqrt(square) if self.absolute(self.f32(square - 1.0)) >= self.math.shared.epsilon else 1.0

    def checked(self, box):
        bits = self.math.bits(box)
        if bits == self.empty:
            return bits
        if (not all(map(isfinite, box)) or any(a > b for a, b in zip(box[:3], box[3:]))
                or self.empty[0] in bits[:3] or self.empty[3] in bits[3:]):
            raise ValueError('unsupported world boundary box')
        return bits

    def replay(self, sets, site, direct):
        math = self.math
        scratch, aggregate = math.box(), math.box()
        math.invalidate(scratch)
        math.invalidate(aggregate)
        has_collider = any(isinstance(entry, dict) for entry in sets)
        results = []
        try:
            for entry in reversed(sets):
                if entry == 'illumination':
                    math.invalidate(scratch)
                elif entry == 'rigid_body':
                    if not has_collider:
                        self.clear_box(scratch)
                else:
                    if not direct:
                        math.invalidate(scratch)
                    for shape in entry['collider']:
                        if direct and not shape['overrides']:
                            continue
                        part = math.box(*map(math.read, shape['bounds']))
                        try:
                            self.checked(part)
                        except ValueError:
                            raise ValueError('unsupported collider outer boundary') from None
                        math.merge(scratch, part)
                    if not direct:
                        scale = self.scale(site['world_axis'])
                        if scale != 1.0:
                            self.scale_box(scratch, scale)
                bits = math.bits(scratch)
                results.append(bits if bits == self.overflowed_empty else self.checked(scratch))
                math.merge(aggregate, scratch)
            if not direct and not self.valid(aggregate):
                self.set_box(aggregate, math.vector(*map(math.read, site['local_translation'])), 1.0)
            return {'Ok': dict(outputs=list(reversed(results)), local_box=self.checked(aggregate))}
        except ValueError as error:
            return {'Err': str(error)}


def check_survey(game, survey):
    assert survey['exact_documents'] == 3092
    ref = Reference(game)
    rows = survey['instances']
    assert len(rows) == len({row['location'] for row in rows}) == survey['instance_selection']['replay']
    counts = Counter()
    errors = Counter()
    template_locations = set()
    refreshes = []
    for row in rows:
        counts['instance_owners_with_empty_shape'] += any(
            shape['bounds'] == ref.empty for entry in row['sets'] if isinstance(entry, dict)
            for shape in entry['collider']
        )
        result = ref.replay(row['sets'], row, direct=False)
        assert result == row['instance'], row['location']
        counts['instance_comparisons'] += 1
        if 'Ok' in result:
            counts['instance_refresh_differs_from_archive'] += result['Ok']['local_box'] != row['stored']
            counts['instance_nonunit_scale'] += ref.scale(row['world_axis']) != 1.0
            if ref.overflowed_empty in result['Ok']['outputs']:
                refresh = row['attached_refresh']
                assert refresh['node']['local_box'] == result['Ok']['local_box']
                refreshes.append((row['location'], refresh))
            else:
                assert 'attached_refresh' not in row
        else:
            errors['instance/' + result['Err']] += 1
        creator = row['creator']
        if 'Err' in creator:
            errors['creator_selection/' + creator['Err']] += 1
            continue
        data = creator['Ok']
        template_locations.add(data['location'])
        counts['creator_replays_with_empty_shape'] += any(
            shape['bounds'] == ref.empty for entry in data['sets'] if isinstance(entry, dict)
            for shape in entry['collider']
        )
        direct = ref.replay(data['sets'], row, direct=True)
        attached = ref.replay(data['sets'], row, direct=False)
        assert direct == data['attached_to_template'], data['location']
        assert attached == data['transferred_to_instance'], row['location']
        counts['creator_attachment_comparisons'] += 2
        if 'Ok' in direct and 'Ok' in attached:
            template_box = direct['Ok']['local_box']
            attached_box = attached['Ok']['local_box']
            counts['creator_attachment_changes'] += template_box != attached_box
            counts['direct_template_empty'] += template_box == ref.empty
            if 'Ok' in result:
                counts['transferred_snapshot_differs_from_retained_instance'] += attached_box != result['Ok']['local_box']
        for key, value in [('direct_template', direct), ('transferred_template', attached)]:
            if 'Err' in value:
                errors[key + '/' + value['Err']] += 1

    refresh_evidence = check_attached_refreshes(game, refreshes)
    ref.math.shared.check_engine_absent()
    return dict(exact_documents=survey['exact_documents'], selection=survey['instance_selection'],
                unique_creators=len(template_locations), comparisons=counts, unresolved=errors,
                attached_refreshes=refresh_evidence)


def check_attached_refreshes(game, refreshes):
    world_node = runpy.run_path(str(HERE / 'check-world-node-boundary.py'))
    parent = runpy.run_path(str(HERE / 'check-parent-boundary.py'))
    assert len(refreshes) == 3
    nodes = []
    parents = []
    summary = []
    for location, row in refreshes:
        node = row['node']
        propagation = row['propagation']
        node_written = node['replacement_sphere'] is not None
        assert propagation['world_node'] == (node['world_box'] if node_written else node['previous_box'])
        expected_tree = propagation['world_tree'] if node_written else row['original_tree']
        assert propagation['previous_tree'] == expected_tree
        nodes.append(node)
        parents.append(propagation)
        summary.append(dict(location=location, parent_index=row['parent_index'], node_written=node_written,
                            action=propagation['action'], old_tree_changed=row['original_tree'] != expected_tree))
    node_counts = world_node['check_arithmetic'](game, nodes)
    parent_counts = parent['check_arithmetic'](game, parents)
    return dict(cases=summary, node_counts=node_counts, parent_counts=parent_counts)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--survey', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    game = args.game.resolve()
    native = native_evidence(game)
    archive = check_survey(game, json.loads(args.survey.read_bytes()))
    args.out.write_text(json.dumps(dict(native=native, archive=archive), sort_keys=True, indent=2)
                        + '\n', encoding='utf-8')
    print('Physical bounds:', archive)


if __name__ == '__main__':
    main()
