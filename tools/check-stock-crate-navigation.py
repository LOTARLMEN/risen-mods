"""Verify the stock crate circle copy and movement paths against Rev.2045."""

import argparse
import hashlib
import json
from pathlib import Path
import runpy
import struct


def check_native(game):
    root = Path(__file__).resolve().parents[1]
    open_pe = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    modules = {
        name: open_pe(str(game / 'bin' / f'{name}.dll'))
        for name in ('Game', 'Engine', 'SharedBase')
    }
    catalogue = json.loads(
        (root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text(encoding='utf-8')
    )
    hashes = {
        'Game': catalogue['module_sha256']['Game.dll'],
        'Engine': catalogue['module_sha256']['Engine.dll'],
        'SharedBase': 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088',
    }
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[name], name
    sites, slots = [], []

    def raw(module, rva, size):
        pe = modules[module]
        start = pe.off(rva)
        assert start is not None, (module, hex(rva))
        return pe.d[start:start + size]

    def check(module, rva, code, role):
        expected = bytes.fromhex(code)
        assert raw(module, rva, len(expected)) == expected, (module, hex(rva), role)
        sites.append(dict(module=module, rva=hex(rva), bytes=code, role=role))

    def slot(module, name, offset, target):
        pe = modules[module]
        table, = (rva for rva, symbol in pe.exports.items() if symbol == f'??_7{name}@@6B@')
        assert struct.unpack('<Q', raw(module, table + offset, 8))[0] - pe.base == target
        slots.append(dict(module=module, class_name=name, offset=hex(offset), target=hex(target)))

    def imported(module, rva, opcode, symbol):
        assert raw(module, rva, 2).hex() == opcode
        displacement, = struct.unpack('<i', raw(module, rva + 2, 4))
        actual = modules[module].iat[rva + 6 + displacement]
        assert symbol in actual, (hex(rva), actual)
        sites.append(dict(module=module, rva=hex(rva), import_symbol=actual))

    for module, name, offset, target in [
        ('Game', 'gCCollisionCircle_PS', 0x68, 0x782777),
        ('Game', 'gCCollisionCircle_PS', 0x78, 0x782783),
        ('Game', 'gCCollisionCircle_PS', 0x110, 0x926460),
        ('Game', 'gCCollisionCircle_PS', 0x278, 0x7820db),
        ('Engine', 'eCEntityPropertySet', 0x278, 0x6b0420),
    ]:
        slot(module, name, offset, target)
    for rva, opcode, symbol in [
        (0x782777, 'ff25', 'SharedBase.dll!?CopyFrom@bCObjectBase'),
        (0x782783, 'ff25', 'SharedBase.dll!?OnCopyPatchableOnly@bCObjectBase'),
        (0x7820db, 'ff25', 'Engine.dll!?OnUpdatedWorldMatrix@eCEntityPropertySet'),
        (0x926cd7, 'ff15', 'SharedBase.dll!??0bCPropertyTypeBase'),
        (0x9278d8, 'ff15', 'Engine.dll!?GetWorldMatrix@eCGeometryEntity'),
        (0x9278e9, 'ff15', 'SharedBase.dll!?GetTransformed@bCVector'),
    ]:
        imported('Game', rva, opcode, symbol)
    for module, rva, code, role in [
        ('Engine', 0x69e8e4, 'e987a40000', 'Dynamic owner sends its matrix update to the geometry owner'),
        ('Engine', 0x6a8deb, 'ff9078020000', 'Geometry owner dispatches the property set matrix slot'),
        ('Engine', 0x6b0420, 'c20000', 'Inherited property set matrix callback returns immediately'),
        ('Game', 0x920160, '488b4330', 'One-circle area query reads stored world offsets'),
        ('Game', 0x92021f, '488b4130', 'Two-circle area query reads stored world offsets'),
        ('Game', 0x900a46, 'e8e5f60100', 'Navigation map calls the stored circle area query'),
        ('Game', 0x90bc86, '42890481', 'Compiled navigation loader stores the cached circle X component'),
        ('Game', 0x90bc8f, '4289448104', 'Compiled navigation loader stores the cached circle Y component'),
        ('Game', 0x90bc99, '4289448108', 'Compiled navigation loader stores the cached circle Z component'),
        ('Game', 0x926460, '32c0c3', 'Circle selects the unreferenced template copy branch'),
        ('Game', 0x926c6b, '33ff', 'Circle registration clears the flag argument register'),
        ('Game', 0x926ca7, '488d159a394d00', 'Registration names EnabledAsObstacle'),
        ('Game', 0x926cbc, '897c2428', 'EnabledAsObstacle has zero descriptor flags'),
        ('SharedBase', 0xa7dff, '0fb6442458884624', 'Property registration stores the flag byte in the descriptor'),
        ('Engine', 0x6af310, '41b001488bd7488bceff5068', 'Existing circle receives the patch-only copy mode'),
        ('SharedBase', 0x7d049, '0fb64124d0e82401', 'Patch mode selects descriptor flag bit 1'),
        ('SharedBase', 0x7d180, 'b001c3', 'Circle inherits an empty patch-only callback'),
    ]:
        check(module, rva, code, role)
    assert raw('Game', 0xdfa648, 18) == b'EnabledAsObstacle\0'
    return dict(module_hashes=hashes, slots=slots, sites=sites)


def check_owners(report):
    assert report['reference_gaps'] == report['registry_gaps'] == 0
    assert len(report['cache_paths']) == 2
    assert report['creator_circle_enabled'] is True
    owners = report['owners']
    selected = [owner for owner in owners if len(owner['worlds'] or ()) == 1]
    enabled = [owner for owner in selected if owner['circle_enabled']]
    disabled = [owner for owner in selected if owner['circle_enabled'] is False]
    assert len(enabled) + len(disabled) == len(selected)
    assert all(len(owner['cache']) == 1 for owner in enabled)
    assert all(not owner['cache'] for owner in disabled)
    assert all(owner['direct_creator'] and owner['same_creator_date'] for owner in selected)
    assert all(owner['classes'] == report['creator_classes'] for owner in selected)
    assert all(owner['collider']['matches_creator'] for owner in selected)
    assert all(owner['collider']['group'] == 1
               and owner['collider']['groups'] == [1]
               and owner['collider']['kinds'] == [3] for owner in selected)
    assert all(owner['parent'] == 0 and owner['subtree_count'] == 1 for owner in selected)
    assert all(owner['incoming_guids'] == owner['incoming_names'] == 0 for owner in selected)
    candidates = [owner for owner in disabled if owner['rigid_world_pose']]
    game_start = [owner for owner in candidates if owner['path'].endswith('/game_start_dyn.lrent')]
    return dict(documents=report['exact_documents'], placements=len(owners),
                active=len(selected), active_enabled=len(enabled), active_disabled=len(disabled),
                active_cached_area=sum(owner['cache'][0]['areas'] > 0 for owner in enabled),
                disabled_rigid_candidates=len(candidates),
                game_start_candidates=[dict(index=owner['index'], id=owner['id']) for owner in game_start])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--evidence', type=Path, required=True)
    args = parser.parse_args()
    before = (args.evidence / 'run-1.json').read_bytes()
    assert (args.evidence / 'run-2.json').read_bytes() == before
    report = dict(corpus_sha256=hashlib.sha256(before).hexdigest(),
                  owners=check_owners(json.loads(before)), native=check_native(args.game))
    print(json.dumps(report, indent=2))


if __name__ == '__main__':
    main()
