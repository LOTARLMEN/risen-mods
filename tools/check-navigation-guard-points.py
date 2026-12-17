"""Check the Rev.2045 NPC GuardPoint consumers and the Hlp_Guard removal preview."""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import runpy
import struct


ROOT = Path(__file__).resolve().parents[1]
SCRIPT_GAME = 'scripts/Script_Game.dll'
FAMILY = 'data/common/templates/navigation/ai_helpers/hlp_guard.tple#1'
CLASS_ORDER = 'gCAIHelper_Label_PS,gCAIHelper_FreePoint_PS'
WORLD = 'data/common/projects/world/world.wrl'

HASHES = {
    'Game.dll': '63d7c9a6df9dc69d9fe3f768dff840adcf8f402d32cd20326b647abf9e239fd3',
    'Engine.dll': '89ff6dcc07053e876948b02faa3a098fc66b9443d7e0c7e5525ecaa7a7b07c76',
    'Script.dll': '40b5a9334d136b2e87231afefce211838c5dfe7d063f0edc55834bb6ef5a4549',
    SCRIPT_GAME: 'f38f333910b7f171f8eb9a99936b5386c78dd758c3283e93a2b6a3f32e1d2383',
}

SPANS = {
    'Game.dll': (
        (0x4b1410, '488d8118010000c3', 'GuardPoint proxy offset +0x118'),
        (0x949d60, 'c20000', 'NPC save post-read returns immediately'),
        (0x949da0, 'b801000000c3', 'NPC save relevance 1'),
        (0x949eb8, '498d9608010000488bceff15c0121700498d8e28010000488bd6488b01ff5010',
         'NPC writer moves from +0x108 proxy to +0x128 guard status'),
        (0x94a112, '488d9308010000498bcfff155e101700488d8b28010000498bd7488b01ff5008',
         'NPC reader moves from +0x108 proxy to +0x128 guard status'),
    ),
    'Engine.dll': (
        (0x6b1550, '488b41084885c07404488b00c3c3', 'Resolve the entity stored by the proxy'),
        (0x6b1b00, '4883ec28488b01488b5008488d053efaffff483bd0751b488b41084885c07408488b00',
         'Use the stored entity for the ordinary proxy resolver'),
    ),
    'Script.dll': (
        (0x22af18, '488b01ba1e000000ff90980100004885c0', 'Require NPC set type 30'),
        (0x22af53, '488b01ba1e000000ff9098010000488d8818010000ff1542f10600488903',
         'Resolve the NPC proxy at +0x118 and return its entity'),
    ),
    SCRIPT_GAME: (
        (0xb922a, '488d5577488d4da7ff15289e1400488b0da9b71400488bd0ff1578b91400',
         'AssessPlayerAtGate compares the first GuardPoint lookup with None'),
        (0xb9255, '84db0f85bd030000488d55bf488d4da7', 'Skip the active branch when the lookup is None'),
        (0xb9265, 'ff15f59d1400', 'Read the target again for the distance checks'),
        (0xb92ab, '488d55bf488d4dafff15579d1400488d55bf0f28f0488d4da7ff15469d14000f2fc6',
         'Compare player and NPC distances from the same target'),
        (0xb96db, 'ff157799140083f8037439488d542420488d4c2448ff156a991400',
         'IsGateGuard skips status 3 and reads GuardPoint'),
        (0xb9700, 'ff15bab41400488d4c24200fb6d8ff157cb2140084db7507bb01000000eb02',
         'IsGateGuard returns true when the result differs from None'),
    ),
}

GET_GUARD_POINT = '?GetGuardPoint@PSNpc@@QEBA?AVEntity@@XZ'
GET_DISTANCE = '?GetDistanceTo@Entity@@QEBAMAEBV1@@Z'
EQUAL = '??8Entity@@QEBA_NAEBV0@@Z'


def inspect_native(game):
    pe_type = runpy.run_path(str(ROOT / 'tools/pe_disasm.py'))['PE']
    routine = runpy.run_path(str(ROOT / 'tools/check-gameplay-routine-consumers.py'))
    modules = {name: pe_type(str(game / 'bin' / name)) for name in HASHES}
    sites = []
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == HASHES[name], name
        for rva, expected, role in SPANS[name]:
            code = bytes.fromhex(expected)
            offset = pe.off(rva)
            assert pe.d[offset:offset + len(code)] == code, (name, hex(rva), role)
            sites.append(dict(module=name, rva=hex(rva), bytes=expected, role=role))

    def check_import(module, rva, symbol):
        pe = modules[module]
        offset = pe.off(rva)
        assert pe.d[offset:offset + 2] == b'\xff\x15', (module, hex(rva))
        slot = rva + 6 + struct.unpack_from('<i', pe.d, offset + 2)[0]
        assert pe.iat[slot] == symbol, (module, hex(rva), pe.iat[slot])

    check_import('Game.dll', 0x949ec2, 'Engine.dll!??6@YAAEAVbCOStream@@AEAV0@AEBVeCEntityProxy@@@Z')
    check_import('Game.dll', 0x94a11c, 'Engine.dll!??5@YAAEAVbCIStream@@AEAV0@AEAVeCEntityProxy@@@Z')
    check_import('Script.dll', 0x22af68, 'Engine.dll!?GetEntity@eCEntityProxy@@QEBAPEBVeCEntity@@XZ')
    for rva, symbol in (
        (0xb9232, GET_GUARD_POINT), (0xb9265, GET_GUARD_POINT), (0xb96f0, GET_GUARD_POINT),
        (0xb9242, EQUAL), (0xb9700, EQUAL), (0xb92b3, GET_DISTANCE), (0xb92c4, GET_DISTANCE),
    ):
        check_import(SCRIPT_GAME, rva, f'Script.dll!{symbol}')
    consumers = routine['imported_calls'](modules[SCRIPT_GAME], 'GetGuardPoint@PSNpc')
    assert consumers == {GET_GUARD_POINT: ['call 0xb9232', 'call 0xb9265', 'call 0xb96f0']}
    tables, _ = routine['registrations'](modules[SCRIPT_GAME], 0xa46d0)
    registered = {}
    for name, rva in [('AssessPlayerAtGate', 0xb9110), ('IsGateGuard', 0xb9650)]:
        symbol = tables['Script'][name]
        assert modules[SCRIPT_GAME].exports[rva] == symbol, (name, hex(rva))
        registered[name] = hex(rva)
    return dict(module_sha256=HASHES, sites=sites, script_registrations=registered,
                direct_script_calls=consumers[GET_GUARD_POINT])


def inspect_owners(report):
    assert report['files'] == 3092
    assert not report['registry_gaps']
    family = report['label_presence']['removal_families'][FAMILY]
    owners = set(family['owners'][CLASS_ORDER])
    assert FAMILY in owners and len(owners) == family['unchanged_bounds'] == 21
    assert len(family['documents']) == 9
    assert Counter(family['documents'].values()) == {33: 5, 39: 1, 66: 1, 132: 1, 297: 1}
    assert not family['incoming_name_refs'] and not family['unknown_namespace_refs']
    assert not family['template_aliases'] and not family['cache_interactions']
    assert sorted(family['cache_free_points'].values()) == [1, 19]
    assert family['selected_worlds'] == {
        WORLD + '/selectedtrue': 19,
        'data/common/projects/testlevel/testlevel.wrl/selectedtrue': 1,
    }
    guards = family['guard_points']
    assert len(guards) == sum(family['other_guid_refs'].values()) == 9
    assert len({(link['npc_guid'], link['npc_metadata']) for link in guards.values()}) == 9
    assert all(field.endswith(':GuardPoint') for field in family['other_guid_refs'])
    for source, link in guards.items():
        assert source not in owners and link['target'] in owners - {FAMILY}
        assert link['worlds'] == [WORLD] and len(link['target_pose']) == 16
    unique_targets = {(link['target_guid'], link['target_metadata']) for link in guards.values()}
    return dict(layer_instances=len(owners) - 1, edited_documents=len(family['documents']),
                guard_points=len(guards), distinct_guard_targets=len(unique_targets),
                guard_point_bindings=guards, cache_free_points=family['cache_free_points'])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--owners', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()

    native = inspect_native(args.game)
    mounted = inspect_owners(json.loads(args.owners.read_bytes()))
    args.out.write_text(json.dumps(dict(native=native, mounted=mounted), indent=2) + '\n',
                        encoding='utf-8')
    print(f"Hlp_Guard: {len(native['sites'])} native spans, "
          f"{mounted['guard_points']} GuardPoint references, "
          f"{mounted['distinct_guard_targets']} distinct targets")


if __name__ == '__main__':
    main()
