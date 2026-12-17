"""Verify the Rev.2045 dynamic-circle radius, actor bindings and save relevance."""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import runpy
import struct


HERE = Path(__file__).resolve().parent
CLASS = 'gCDynamicCollisionCircle_PS'
SPANS = {
    'Game.dll': (
        (0x4ad5d0, 0x4ad618, '13ed550c525651d820b88412c83350cb9d312126cd2073e534e21267f1113b71',
         'SetRadius writes the reflected radius and dispatches notifications'),
        (0x927c30, 0x927cf9, '4621a77fa76c6b87504558e213f0306614c96faca3d2849be1b0dbd692921e78',
         'Processing entry refreshes the pose from the geometry owner'),
        (0x927d00, 0x927dbd, '8ddd158c1ac12ba1262d3105d9f4cb79600604c5632df87df2165cb4e16def87',
         'Project post-read initializes pose state and clears corrected poses'),
        (0x927eb0, 0x927eb9, 'c285eaf090f427d18c1ff9278c1f25c15015f53a87fdb1931d3407fbe21f6f5e',
         'Boundary callback clears the box'),
        (0x928990, 0x92899f, '795d2138aa44022420ceaec11bc155786407a8400e7b84a0014f9b427535a305',
         'SetEnabled stores the separate flag and destroys the object when disabled'),
        (0x9289e0, 0x9289e7, '88fa0398970483dc37b5d39abf1af1beffd7fea7fd802c894706790d0524c131',
         'SetDCCEnabled writes the radius and creation gate flag'),
        (0x928b30, 0x928ba1, 'c85088ecd75ec03bc2d8c76f003a30f429182f7d593703dbe26c05a6004b02ce',
         'Creation requires the enabled gate, radius above 30, a new zone and Navigation'),
        (0x928cfd, 0x928d9d, '6c996e4d719c1b0523ec963a789221011385ccb1d7540e17aa385eff149610d8',
         'Store min(Radius + 40, 80) * 1.1 in the zone circle and set type 0'),
        (0x928dad, 0x928e21, '37a0afa0e06607ba8066874c499a43472edb5bfa1fcb1838bee3931c321da6c5',
         'Copy the current area ID and attach the enabled NPC circle to the zone'),
        (0x9292a0, 0x929365, '745891cef8c45f131624739baf89c1f87c98e52fde4ab1e8144eda1b99081807',
         'Detach and clear the transient circle'),
        (0x92a3c0, 0x92a3d8, '7f465edcf27452e8f1a48315f25cc99789baa19f71f75ba3488ec4bf79b9da0b',
         'GetCurrentRadius returns Radius if the DCC gate is enabled and 0.01 otherwise'),
        (0x92a471, 0x92a4f2, 'aa9ca8ea4a4aa5007eee3dcdcdbb48d3df791072fa3465a165e899cc33f4d595',
         'Wanted-pose update checks CharacterMovement mode and current zone before creation'),
        (0x935770, 0x935818, 'ffd1bbd1595fb60343234f372fd162d55e9d9c980ee7deba19ea6ba74a681b7c',
         'Navigation resolves its CharacterMovement and the type-6 set and binds both'),
        (0x92baa4, 0x92bad5, '706c8ee67cd88c4997f0575ba1a7f180fdf6ebcd418f08932582209362bc8504',
         'Register the dynamic property set with the current zone'),
        (0x92bcce, 0x92bd10, '89dbaf51fd51743d37c5d600b2cc6f35de35036f69c5f84d5c068e0e65396316',
         'Register the dynamic property set with the current path'),
        (0x940f79, 0x941000, '99d1e87041d1a595940e07b778c492cdfd0a115de5ac7f59ce3e130ad9b8f381',
         'Zone point query tests both authored actor radii when gates allow'),
        (0x93b049, 0x93b0d0, 'c38d3c13932419849e7b36e1511fc25137b20e94081d1da16d012e2c3423e8cc',
         'Path point query tests both authored actor radii when gates allow'),
        (0x8f9600, 0x8f9630, 'fa5658c5c7469d822eae9a2bba5aabd66be493d9178f76955d243a5c54e5b82f',
         'First actor-pair branch uses current radius semantics for both actors'),
        (0x8f969a, 0x8f96cb, '818886843baedfdb5a279443bfeefda0f866332b6c6564ddc0d4400ee3da178e',
         'Second actor-pair branch uses the same enabled gate and fallback'),
    ),
    'Engine.dll': (
        (0x6b03b0, 0x6b03b3, '4bc724f3b1d0caf4fe369c18cba3102e6c4ea057f63fe1587e3973134a7f755e',
         'Inherited property-set save relevance is zero'),
        (0x6a0641, 0x6a0657, '97ccf60628670059c2b94de481228399d40403f295aae8fb26736c07cdc7022f',
         'Save writer counts nonzero relevant sets'),
        (0x6a06b2, 0x6a06dc, '543c3cb34ea9d900a5ec6f1002129c21ebdbc698cc355515836e38abcf4bac4a',
         'Save writer skips relevance zero before emitting a type record'),
        (0x6a0dc2, 0x6a0de0, '62058e2853319d80924d4b0bcde619deb5ed11c1ad237c1f31c74f6057bee16a',
         'Reader asks the attached set for relevance before the object replacement branch'),
        (0x6a0f34, 0x6a0f4f, 'd236044c3d598b185c93079d24652f57318da6d4ddf32d38b105849d27444eb6',
         'Reader invokes the native set reader only for relevance one'),
    ),
}


def check_native(game):
    pe_type = runpy.run_path(str(HERE / 'pe_disasm.py'))['PE']
    catalogue = HERE.parent / 'rust/risen-formats/data/property-set-types-rev2045.json'
    hashes = json.loads(catalogue.read_bytes())['module_sha256']
    modules = {name: pe_type(str(game / 'bin' / name)) for name in SPANS}
    spans = []
    for name, entries in SPANS.items():
        pe = modules[name]
        assert hashlib.sha256(pe.d).hexdigest() == hashes[name]
        for start, end, digest, role in entries:
            offset = pe.off(start)
            assert offset is not None
            assert hashlib.sha256(pe.d[offset:offset + end - start]).hexdigest() == digest
            spans.append(dict(module=name, rva=hex(start), size=end - start, sha256=digest, role=role))
    game, engine = modules['Game.dll'], modules['Engine.dll']
    for at, text in [(0x6b02b0, 'b001c3'), (0x6af2c4, 'ff90100100003c017450'),
                     (0x6af327, 'ff9088010000488bd0488bcb488bf8e85534ffff')]:
        off = engine.off(at)
        assert engine.d[off:off + len(text) // 2].hex() == text
    assert game.d[game.off(0x928e90):game.off(0x928e90) + 6].hex() == 'b806000000c3'
    slots = {}
    for slot, name in [(0x110, 'IsReferencedByTemplate'), (0x160, 'ReadSaveGame'),
                       (0x168, 'WriteSaveGame'), (0x170, 'GetSaveGameRelevance'),
                       (0x178, 'OnSaveGameEntityPostRead')]:
        thunk = struct.unpack_from('<Q', game.d, game.off(0xf38400 + slot))[0] - game.base
        op, rel = struct.unpack_from('<2si', game.d, game.off(thunk))
        assert op == b'\xff\x25'
        target = game.iat[thunk + 6 + rel]
        assert target.startswith(f'Engine.dll!?{name}@eCEntityPropertySet@@')
        slots[hex(slot)] = target
    calls = {}
    for at, target in [(0x928d8e, 0x91ff00), (0x928e1c, 0x93f1a0), (0x9292fa, 0x93f2f0),
                       (0x92a4e3, 0x928b30), (0x92a4ed, 0x9292a0),
                       (0x92bad0, 0x93f110), (0x92bd0b, 0x939f70)]:
        op, rel = struct.unpack_from('<Bi', game.d, game.off(at))
        assert op == 0xe8 and at + 5 + rel == target
        calls[hex(at)] = hex(target)
    constants = {}
    for at, code, name in [(0xf63178, 0x3c23d70a, 'disabled current radius'),
                           (0xf632f4, 0x41f00000, 'creation threshold'),
                           (0xf632fc, 0x42200000, 'zone radius addition'),
                           (0xf63320, 0x42a00000, 'zone radius cap before scaling'),
                           (0xf6323c, 0x3f8ccccd, 'zone radius multiplier')]:
        actual, = struct.unpack_from('<I', game.d, game.off(at))
        assert actual == code, name
        constants[name] = struct.unpack('<f', struct.pack('<I', code))[0]
    return dict(spans=spans, inherited_slots=slots, direct_calls=calls, constants=constants)


def f32(value):
    return struct.unpack('<f', struct.pack('<f', value))[0]


def check_report(report):
    assert report['files'] == 3092 and report['reference_gaps'] == report['registry_gaps'] == 0
    assert len(report['caches']) == 2
    dynamic = report['dynamic_circle']
    catalog = report['classes'][CLASS]
    assert {kind: sum(row['radius_bits'].values()) for kind, row in dynamic['authored'].items()} == catalog['kinds']
    assert catalog['kinds'] == {'layer': 2181, 'template': 367}
    assert {kind: row['radius_bits'] for kind, row in dynamic['authored'].items()} == {
        'layer': {'41200000': 44, '42700000': 2108, '42f00000': 19, '43160000': 10},
        'template': {'41200000': 1, '42700000': 363, '42f00000': 1, '43160000': 2},
    }
    assert dynamic['authored']['layer']['peers'] == {'Navigation and CharacterMovement': 2180, 'neither': 1}
    assert dynamic['authored']['template']['peers'] == {'Navigation and CharacterMovement': 365, 'neither': 2}
    for row in dynamic['authored'].values():
        expected = Counter()
        for bits, count in row['radius_bits'].items():
            authored, = struct.unpack('>f', bytes.fromhex(bits))
            if authored <= 30:
                expected['radius gate prevents creation'] += count
            else:
                zone = min(f32(authored + 40), 80) * f32(1.1)
                expected[struct.pack('>f', zone).hex()] += count
        assert row['zone_radius_bits'] == expected
    assert dynamic['creators'] == {'missing creator': 41, 'resolved with circle': 2140}
    assert sum(dynamic['creator_radius_bits'].values()) == 2140
    assert all(pair.split('/')[0] == pair.split('/')[1] for pair in dynamic['creator_radius_bits'])
    assert set(dynamic['refusals']) == {f'{kind}/{edit}' for kind in ('layer', 'template')
                                      for edit in ('zero', 'threshold', 'above threshold')}
    assert all(error.endswith(f'{CLASS}: structural dependency policy not reviewed')
               for error in dynamic['refusals'].values())

    saves = dynamic['saves']
    assert len(saves) == 8
    for row in saves.values():
        assert row['records'] > row['empty_records']
        assert row['navigation_records'] <= row['property_set_records']
        assert row['mounted_actors_with_navigation'] <= row['navigation_records']
        assert row['mounted_actors_with_navigation'] <= row['mounted_actors_with_payload'] <= row['mounted_actors']
        assert sum(row['mounted_actor_radius_bits'].values()) == row['mounted_actors']
        assert row['type_6_records'] == 0
    assert Counter(row['world'] for row in saves.values()) == {'World': 7, 'EditorPlay01': 1}
    assert tuple(sum(row[key] for row in saves.values()) for key in
                 ('records', 'property_set_records', 'navigation_records', 'mounted_actors')) == (
                     34737, 179696, 10981, 10977)
    return dynamic


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', required=True, type=Path)
    parser.add_argument('--evidence', required=True, type=Path)
    args = parser.parse_args()
    raw = (args.evidence / 'owners-1.json').read_bytes()
    assert raw == (args.evidence / 'owners-2.json').read_bytes()
    mounted = check_report(json.loads(raw))
    native = check_native(args.game)
    result = dict(native=native, report_sha256=hashlib.sha256(raw).hexdigest(), mounted=mounted)
    (args.evidence / 'verification.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print(f'Dynamic circle: {len(native["spans"])} native spans, {len(mounted["saves"])} saves, '
          f'{len(mounted["refusals"])} planner refusals')


if __name__ == '__main__':
    main()
