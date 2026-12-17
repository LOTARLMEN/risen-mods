"""Verify the Rev.2045 Label probe and compare the two retail loads."""
import argparse
import json
from pathlib import Path
import re
import runpy
import struct
import subprocess


ROOT = Path(__file__).resolve().parents[1]


def check_native():
    pe = runpy.run_path(str(ROOT / 'tools/pe_disasm.py'))['PE']
    modules = {name: pe(str(ROOT.parent / 'bin' / name))
               for name in ('Engine.dll', 'Game.dll', 'Script.dll', 'SharedBase.dll')}
    sites = (
        ('Engine.dll', 0x69a690, '4883ec284883c138e8e300b8ff', 'GetEntityByName@eCSceneAdmin'),
        ('Game.dll', 0x499ce0, '488d4120c3', None),
        ('Game.dll', 0x4bbe13, '8b4308', None),
        ('Game.dll', 0x4bbe1d, '894728', None),
        ('Game.dll', 0x91d9a0, '48895c241048896c2420565741564881ec80000000', 'TestFreePoint@'),
        ('Script.dll', 0x1e91f0, '4883ec38ff153e0e0b003c01752f', None),
        ('Script.dll', 0x20c908, 'e8e3c8fdff488bc8488bd7ff152fd80800', None),
        ('SharedBase.dll', 0xaf8c0, '4889742410574883ec20', '??0bCString@@QEAA@PEBD@Z'),
    )
    for name, address, signature, symbol in sites:
        module = modules[name]
        offset = module.off(address)
        assert module.d[offset:offset + len(signature) // 2].hex() == signature, (name, hex(address))
        if symbol:
            assert symbol in module.exports[address], (name, symbol)
    script = modules['Script.dll']
    call = 0x20c913
    import_slot = call + 6 + struct.unpack_from('<i', script.d, script.off(call) + 2)[0]
    assert script.iat[import_slot] == 'Engine.dll!' + modules['Engine.dll'].exports[0x69a690]
    print(f'Label probe: {len(sites)} matching native code spans and the Teleport name-lookup import')


def check_loaded(stage, folder, variant):
    expected = json.loads((stage / 'expected.json').read_bytes())
    cli = ROOT / 'rust/target/release/risen.exe'
    for fixture in expected.get('owners', [expected]):
        name = fixture.get('name', 'SP_Monastery')
        args = [str(cli), 'live', 'nav-label']
        filename = 'nav-label.json'
        if name != 'SP_Monastery':
            assert re.fullmatch(r'SP_[A-Za-z0-9_]+', name), name
            args.append(name)
            filename = f'{name}.json'
        reads = [json.loads(subprocess.check_output(args, cwd=ROOT, encoding='utf-8', timeout=25))
                 for _ in range(2)]
        actual = reads[0]
        assert actual == reads[1], reads
        assert actual['ok'] and actual['compiled'] and actual['name'] == name, actual
        assert actual['owner'] == {'guid': fixture['guid'], 'metadata': fixture['metadata']}, actual
        assert actual['label'] == (variant == 'stock'), actual
        assert actual['pose'] == fixture['pose'] and actual['stored'] == fixture['stored'], actual
        if name == 'SP_Monastery':
            assert actual['area'] is not None, actual
        if variant == 'edited':
            stock = json.loads((folder / 'stock' / filename).read_bytes())
            assert actual == dict(stock, label=False), (stock, actual)
        (folder / variant / filename).write_text(json.dumps(actual, indent=2) + '\n', encoding='utf-8')
        area = actual['area']['guid'] if actual['area'] is not None else 'none'
        print(f'{variant} {name}: two matching reads, FreePoint result {actual["test"]}, area {area}')


def check_start_point_native():
    pe = runpy.run_path(str(ROOT / 'tools/pe_disasm.py'))['PE']
    bin_dir = ROOT.parent / 'bin'
    modules = {name: pe(str(bin_dir / name)) for name in
               ('scripts/Script_Game.dll', 'Game.dll', 'Engine.dll', 'Script.dll', 'SharedBase.dll')}
    spans = {
        'scripts/Script_Game.dll': (
            (0x176029, '488d1518620e00', 'SP_EnterHarbour'),
            (0x17603e, 'ff1564e40800', 'GetEntitiesByName'),
            (0x1760ce, '488d1563610e00', 'SP_EnterBeach'),
            (0x1760e3, 'ff15bfe30800', 'GetEntitiesByName'),
            (0x17626c, '0f2ffe7614', None),
            (0x1762a4, 'ff1566d90800', 'Teleport'),
        ),
        'Game.dll': (
            (0x974114, 'ff15d66c1400', 'GetEntityByName'),
            (0x97421e, 'ff15dc6b1400', 'GetWorldMatrix'),
        ),
        'Engine.dll': (
            (0x697a52, 'e8f9feffff83f8ff7435', None),
            (0x697a73, '488d5008488bcbe87103a0ff', None),
        ),
        'Script.dll': (
            (0x20f3d0, '48895c240848896c24104889742418574883ec40', None),
            (0x20f412, 'ff15a8ac0800', 'GetEntitiesByName'),
            (0x20f432, 'e869a2fdff', None),
            (0x20f491, 'ff15b1cf0800', '~bCString'),
            (0x1e96be, '448b7210', None),
            (0x1e9750, '488b56084863c3', None),
        ),
        'SharedBase.dll': (
            (0x72370, '40534883ec20', None),
            (0x723d0, 'e97beaffff', None),
        ),
    }
    for name, entries in spans.items():
        module = modules[name]
        for rva, signature, target in entries:
            offset = module.off(rva)
            code = bytes.fromhex(signature)
            assert module.d[offset:offset + len(code)] == code, (name, hex(rva))
            if code.startswith(bytes.fromhex('ff15')):
                slot = rva + 6 + struct.unpack_from('<i', code, 2)[0]
                symbol = module.iat[slot]
                if target == '~bCString':
                    assert '??1bCString' in symbol, symbol
                else:
                    assert target in symbol, (target, symbol)
            elif target:
                literal = rva + 7 + struct.unpack_from('<i', code, 3)[0]
                assert module.cstr(module.off(literal)) == target
    print(f'SP_Start: {sum(map(len, spans.values()))} matching lookup and array code spans')


def check_start_points_loaded(stage, folder, variant, world):
    expected = json.loads((stage / f'expected-{world}.json').read_bytes())
    assert expected['world'] == world
    cli = ROOT / 'rust/target/release/risen.exe'
    target = folder / variant / world

    def read(*args):
        results = [json.loads(subprocess.check_output([str(cli), 'live', *args],
                               cwd=ROOT, encoding='utf-8', timeout=25)) for _ in range(2)]
        assert results[0] == results[1] and results[0]['ok'], results
        return results[0]

    def compare(name, result):
        (target / name).write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
        if variant == 'edited':
            stock = json.loads((folder / 'stock' / world / name).read_bytes())
            if 'label' in result:
                stock['label'] = False
            assert result == stock, (stock, result)

    def sorted_ids(ids):
        return sorted((item['guid'], item['metadata']) for item in ids)

    for name, ids in expected['name_groups'].items():
        result = read('nav-label-names', name)
        assert result['name'] == name and result['world'].lower() == world.lower(), result
        assert sorted_ids(result['owners']) == sorted_ids(ids), result
        if len(ids) == 1:
            assert result['first'] == ids[0], result
        elif not ids:
            assert result['first'] is None, result
        else:
            assert result['first'] is None or result['first'] in ids, result
        compare(f'list-{name}.json', result)
    for owner in expected['owners']:
        name = owner['name']
        extra = [owner['owner']['guid']] if name == 'SP_EnterBeach' else []
        result = read('nav-label', name, *extra)
        assert result['compiled'] and result['name'] == name, result
        assert result['owner'] == owner['owner'] and result['pose'] == owner['pose'], result
        assert result['stored'] == owner['stored'] and result['label'] == (variant == 'stock'), result
        identifier = owner['owner']['guid'][1:-1]
        compare(f'{name}-{identifier}.json', result)
    print(f'{variant} {world}: two matching reads of {len(expected["owners"])} owners and three ordered name lists')


def check_guard_points_loaded(stage, folder, variant, world):
    expected = json.loads((stage / 'expected.json').read_bytes())
    cli = ROOT / 'rust/target/release/risen.exe'
    output = folder / variant / world / 'guard-label.json'
    observations = {'owners': {}, 'guard_points': {}}

    def read(verb, identifier):
        args = [str(cli), 'live', verb, identifier]
        results = [
            json.loads(subprocess.check_output(args, cwd=ROOT, encoding='utf-8', timeout=25))
            for _ in range(2)
        ]
        assert results[0] == results[1] and results[0]['ok'], (verb, identifier, results)
        return results[0]

    for owner in expected['owners'][world]:
        identifier = owner['guid']
        result = read('nav-label-guid', identifier)
        assert result['owner'] == {'guid': identifier, 'metadata': owner['metadata']}, result
        assert result['name'] == owner['name'] and result['pose'] == owner['pose'], (owner, result)
        assert result['compiled'] and result['label'] == (variant == 'stock'), result
        assert result['stored'] == owner['stored'], (owner, result)
        observations['owners'][identifier] = result
    if world == 'World':
        for source, link in expected['guard_points'].items():
            result = read('nav-guard-point', link['npc_guid'])
            target = {'guid': link['target_guid'], 'metadata': link['target_metadata']}
            assert result['npc'] == {'guid': link['npc_guid'], 'metadata': link['npc_metadata']}, result
            assert result['proxy'] == target and result['target'] == target, (source, link, result)
            assert observations['owners'][target['guid']]['pose'] == link['target_pose']
            observations['guard_points'][source] = result

    output.write_text(json.dumps(observations, indent=2) + '\n', encoding='utf-8')
    if variant == 'edited':
        stock = json.loads((folder / 'stock' / world / output.name).read_bytes())
        for result in stock['owners'].values():
            result['label'] = False
        assert observations == stock, (world, 'guard or FreePoint observations changed')
    print(f"{variant} {world}: equal repeated reads of {len(observations['owners'])} FreePoints "
          f"and {len(observations['guard_points'])} NPC GuardPoint proxies")


def check_story_native():
    pe_type = runpy.run_path(str(ROOT / 'tools/pe_disasm.py'))['PE']
    game = pe_type(str(ROOT.parent / 'bin/Game.dll'))
    engine = pe_type(str(ROOT.parent / 'bin/Engine.dll'))
    spans = (
        (game, 0x99f096, 'b980000000ff151fbb1100'),
        (game, 0x99e740, '40534883ec20488bd9ff1501c61100'),
        (game, 0x99f540, '40534883ec20488d0583695500488bd9'),
        (game, 0x5c5dfc, '894758'),
        (game, 0x5c5e4c, '894760'),
        (game, 0x99f7f0, '40555341544156488bec4883ec78'),
        (game, 0x99fcc0, '8b4128c3'),
        (game, 0x99fcd0, '40534883ec20498bd8488bc1'),
        (game, 0x99fe00, '48895c240848896c24104889742418'),
        (game, 0x499ce0, '488d4120c3'),
        (game, 0x4ab150, '488d4128c3'),
        (game, 0x4a8a30, '488d4140c3'),
        (engine, 0x52f270, '48895c24184889742420574883ec20488bda488b11'),
        (engine, 0x8e060, '40534883ec20488bda4883c108'),
    )
    for pe, rva, signature in spans:
        raw = bytes.fromhex(signature)
        offset = pe.off(rva)
        assert pe.d[offset:offset + len(raw)] == raw, (hex(rva), signature)
    print(f'Quest marker probe: {len(spans)} native ranges including the map size, constructor and destructor')


def check_story_loaded(stage, folder, variant, world):
    expected = json.loads((stage / 'expected.json').read_bytes())
    cli = ROOT / 'rust/target/release/risen.exe'
    output = folder / variant / world / 'story-label.json'
    observations = {'owners': {}, 'quests': {}}
    marker_fields = ('map_image', 'tool_tip', 'calc_rotation')

    def read(verb, identifier):
        args = [str(cli), 'live', verb, identifier]
        results = [json.loads(subprocess.check_output(args, cwd=ROOT, encoding='utf-8', timeout=25))
                   for _ in range(2)]
        assert results[0] == results[1] and results[0]['ok'], (verb, identifier, results)
        return results[0]

    def full_id(owner):
        return {key: owner[key] for key in ('guid', 'metadata')}

    def map_projection(pose):
        def to_float(bits):
            return struct.unpack('<f', struct.pack('<I', bits))[0]

        def to_bits(number):
            return struct.unpack('<I', struct.pack('<f', number))[0]

        x, z = to_float(pose[12]), to_float(pose[14])
        return [to_bits((x + 131072.0) / 262144.0), to_bits((z - 131072.0) / -262144.0), 0]

    for owner in expected['owners'][world]:
        marker = expected['map_markers'][owner['location']]
        actual = read('nav-story-point', owner['guid'])
        assert actual['owner'] == full_id(owner) and actual['name'] == owner['name'], (owner, actual)
        assert actual['compiled'] and actual['label'] == (variant == 'stock'), actual
        assert actual['pose'] == owner['pose'] and actual['stored'] == owner['stored'], (owner, actual)
        assert actual['map_info'] == {key: marker[key] for key in marker_fields}, (marker, actual)
        observations['owners'][owner['guid']] = actual

    marker_reads = 0
    if world == 'World':
        duplicate = 'Hlp_Story_RupertParty_04a'
        name_matches = read('nav-label-names', duplicate)
        names = [full_id(owner) for owner in expected['owners'][world] if owner['name'] == duplicate]
        assert len(names) == len(name_matches['owners']) == 5, name_matches
        assert all(identifier in name_matches['owners'] for identifier in names), name_matches
        assert name_matches['first'] in names, name_matches
        observations['duplicate_name'] = name_matches
        by_name = {owner['name']: owner for owner in expected['owners'][world] if owner['name'] != duplicate}
        for quest, actors in expected['story_quests']['story_actors'].items():
            actual = read('nav-story-quest', quest)
            assert actual['quest'] == quest, actual
            for name in {actor['name'] for actor in actors}:
                owner = by_name[name]
                matches = [marker for marker in actual['markers'] if marker['name'] == name]
                assert len(matches) == sum(actor['name'] == name for actor in actors), (quest, name, actual)
                for marker in matches:
                    assert marker['owner'] == full_id(owner) and marker['projected'], (quest, marker)
                    assert marker['projection'] == map_projection(owner['pose']), (quest, marker, owner)
                marker_reads += len(matches) * 2
            observations['quests'][quest] = actual

    output.write_text(json.dumps(observations, indent=2) + '\n', encoding='utf-8')
    if variant == 'edited':
        stock = json.loads((folder / 'stock' / world / output.name).read_bytes())
        for actual in stock['owners'].values():
            actual['label'] = False
        assert observations == stock, (world, 'quest marker or FreePoint observations changed')
    print(f"{variant} {world}: {2 * len(observations['owners'])} matching point reads, "
          f"{marker_reads} matching Hlp_Story quest marker reads")


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--loaded', choices=('stock', 'edited'))
    parser.add_argument('--stage', type=Path)
    parser.add_argument('--evidence', type=Path)
    parser.add_argument('--start-points', action='store_true')
    parser.add_argument('--guard-points', action='store_true')
    parser.add_argument('--story-points', action='store_true')
    parser.add_argument('--world', choices=('World', 'Testlevel'))
    args = parser.parse_args()
    check_native()
    if args.start_points:
        check_start_point_native()
    if args.story_points:
        check_story_native()
    if args.loaded:
        if args.stage is None or args.evidence is None:
            parser.error('--loaded requires --stage and --evidence')
        if args.story_points:
            if args.world is None:
                parser.error('--story-points --loaded requires --world')
            check_story_loaded(args.stage, args.evidence, args.loaded, args.world)
        elif args.guard_points:
            if args.world is None:
                parser.error('--guard-points --loaded requires --world')
            check_guard_points_loaded(args.stage, args.evidence, args.loaded, args.world)
        elif args.start_points:
            if args.world is None:
                parser.error('--start-points --loaded requires --world')
            check_start_points_loaded(args.stage, args.evidence, args.loaded, args.world)
        else:
            check_loaded(args.stage, args.evidence, args.loaded)
