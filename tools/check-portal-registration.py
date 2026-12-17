"""Check Rev.2045 portal registration sites and replay explicit dispatch inputs."""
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
        (0x671ae0, 0x71, 'e21f16483a4a53994c95b07be8c5359c0849b06aac199dfd87b8a678743b773a'),
        (0x671b60, 0x61, 'bdbe44e9d936c26fccd99d69ec80ff8372c09685af34a27e7cf18c1f1f5fbae6'),
        (0x671bd0, 0x141, '5570585379e155d8e64e7b20f9dae61187e12fd0f69849602947f41a6f99adbf'),
        (0x671d20, 0xd3, 'e92c7e3858b323533d0adc729189097f94fafc83eb3bab40341a986731dec9d8'),
        (0x671f10, 0x3d2, '092fc6954956cb8fe08335142b64fb1535c3c4b08554e28bde636c6a83561811'),
        (0x6722f0, 0x45, '1f6f4cef18e935d37a0afc65aa53d4f4b74f8b2ff2e3fba1e920f7369f0732cf'),
        (0x672580, 0x81, '5a34efaa1ea8e17b2195be01fdd9944cd1705d3e1f6bacf91a064bd294cc3bda'),
        (0x6781e0, 0x8e, '4d8de4b539bcd417719e7bdff7ff801252b454c2f5201113b718124e962c22ca'),
        (0x678440, 0x19a, 'ed85693eddde83dedcd2b0245433a1e061c844410a54f08b2ec963f057118e1c'),
        (0x6785f0, 0x197, '8486afbf09c01b3bc3b3c568ca31d9919dc23c8f7146b618cde491bdd3ff2bd9'),
        (0x678940, 0x49, 'a5f6da9037f8a7ab82fc7556423e2748707c2d5d516b1b7e1e26e2e40746b0d4'),
        (0x679590, 0x68, 'cfa00d58cf18e3335de51d0d68337c813276f46ddbd3f04e6eba0da1b1b65fdf'),
        (0x67a380, 0x10e, '15a6a3d40a2a841adfab35d7e18b984d306728f99c78e80c5e7524acf8bde6d3'),
        (0x67a4a0, 0x105, '43bbad5c1e3a5c8491930bf47e3228cdfa55c505df5dfdbf84e1cec635e1e972'),
        (0x67a5b0, 0xf5, '56b7924bba875b25ca0f10f2f80a524d394209b132c4d2a4400cf8af79b1227f'),
        (0x67aba0, 0x49, '5dba7148f0e3e37d7601f862b5040d1d00199c544d54a769fd113846445d7d22'),
    ),
    'Importer.dll': (
        (0x63240, 0xdf, 'e4e0464be8edd2acc66af0fb11d8471f61235f346e80c457964a2a4e6df1e287'),
    ),
}


def direct_calls(module, sites):
    calls = {}
    for site, target in sites:
        offset = module.off(site)
        assert module.d[offset] == 0xe8
        assert site + 5 + struct.unpack_from('<i', module.d, offset + 1)[0] == target
        calls[hex(site)] = hex(target)
    return calls


def check_code(game, importer_checks):
    report = importer_checks['check_code'](game)
    PE = runpy.run_path(str(HERE / 'pe_disasm.py'))['PE']
    modules = {name: PE(str(game / 'bin' / name)) for name in SPANS}
    for name, spans in SPANS.items():
        module = modules[name]
        for address, size, digest in spans:
            offset = module.off(address)
            assert hashlib.sha256(module.d[offset:offset + size]).hexdigest() == digest
            report['spans'].append(dict(module=name, rva=hex(address), size=size, sha256=digest))
    engine, importer = modules['Engine.dll'], modules['Importer.dll']
    report['engine_registration_calls'] = direct_calls(engine, (
        (0x671af0, 0x671f10), (0x671be0, 0x671f10),
        (0x671b81, 0x9bcd0), (0x671b9f, 0x9bcd0),
        (0x671d47, 0x9bcd0), (0x671d66, 0x9bcd0), (0x67230c, 0x9bcd0),
        (0x671b38, 0x48fe90), (0x671c2f, 0x48fe90), (0x6722b1, 0x48fe90),
        (0x671fa7, 0x6718e0), (0x672127, 0x6718e0), (0x6795c6, 0x6718e0),
        (0x678269, 0x671ae0), (0x6785d1, 0x671b60), (0x678774, 0x671b60),
        (0x678968, 0x6785f0), (0x67a405, 0x671bd0), (0x67a58f, 0x671d20),
        (0x67a692, 0x671d20), (0x67abc8, 0x67a5b0),
    ))
    report['importer_registration_calls'] = direct_calls(importer, ((0x5edc3, 0x63240),))
    for site, export in (
        (0x6327e, '??0eCPortalRoom_PS@@QEAA@XZ'),
        (0x5edae, '?GetEntityByName@eCSceneAdmin@@QEAAPEAVeCEntity@@AEBVbCString@@@Z'),
        (0x5edd0, '?GetPropertySet@eCEntity@@QEBAPEBVeCEntityPropertySet@@W4eEPropertySetType@@@Z'),
        (0x5edf8, '?ClearPortals@eCPortalCell_PS@@QEAAXXZ'),
        (0x5ee1b, '?SetMeshFileName@eCPortalRoom_PS@@QEAAXAEBVbCString@@@Z'),
    ):
        offset = importer.off(site)
        assert importer.d[offset:offset + 2] == b'\xff\x15'
        slot = site + 6 + struct.unpack_from('<i', importer.d, offset + 2)[0]
        assert importer.iat[slot] == 'Engine.dll!' + export
        report['imports'][hex(site)] = export
    for site, relative in ((0x672330, 0x48), (0x672470, 0x30), (0x672480, 0x18)):
        offset = engine.off(site)
        assert engine.d[offset:offset + 5] == bytes((0x48, 0x8d, 0x41, relative, 0xc3))
    report['cleanup_vtables'] = {}
    for name in ('eCPortalCell_PS', 'eCPortalRoom_PS', 'eCOccluder_PS'):
        address = next(a for a, n in engine.exports.items() if n == f'??_7{name}@@6B@')
        target, = struct.unpack_from('<Q', engine.d, engine.off(address + 0x2c0))
        target -= engine.base
        assert target == 0x679590, (name, hex(target))
        report['cleanup_vtables'][name] = hex(target)
    return report


def expected_dispatch(order, selection, link_targets):
    selected = set(selection)
    hits = [cell for cell in order if cell in selected]
    requests = [list(request) for request in link_targets(hits)]
    return dict(visits=len(order), requests=requests, diagnostic=hits if len(hits) > 2 else [])


def check_replay(report, link_targets):
    cells = report['cells']
    by_guid = {cell['guid']: i for i, cell in enumerate(cells)}
    assert len(by_guid) == len(cells) == 380
    expected_inputs = set()
    populated = 0
    for index, cell in enumerate(cells):
        for link in cell['links']:
            target = link['target_guid']
            if target:
                expected_inputs.add(tuple(sorted((index, by_guid[target]))))
                populated += 1
            else:
                expected_inputs.add((index,))
    replay = report['registration']
    assert [tuple(row['inputs']) for row in replay['archive_order_cases']] == sorted(expected_inputs)
    forward = list(range(len(cells)))
    reverse = forward[::-1]
    counts = Counter()
    for case in replay['archive_order_cases']:
        inputs = case['inputs']
        for name, order in (('forward', forward), ('reverse', reverse)):
            assert case[name] == expected_dispatch(order, inputs, link_targets), (name, inputs)
            counts['dispatches'] += 1
        counts['outdoor' if len(inputs) == 1 else 'pairs'] += 1
        counts['order_reversals'] += case['forward']['requests'] != case['reverse']['requests']

    expected_steps = (
        ('register', 3, None, [3]),
        ('register', 1, None, [3, 1]),
        ('register', 3, None, [3, 1, 3]),
        ('register', 2, None, [3, 1, 3, 2]),
        ('unregister', 3, True, [3, 1, 2]),
        ('unregister', 4, False, [3, 1, 2]),
        ('unregister', 1, True, [3, 2]),
        ('register', 1, None, [3, 2, 1]),
        ('register', 3, None, [3, 2, 1, 3]),
    )
    assert replay['lifecycle'] == [dict(action=action, cell=cell, removed=removed, order=order)
                                   for action, cell, removed, order in expected_steps]
    final_order = expected_steps[-1][-1]
    fixtures = replay['fixture_cases']
    assert [row['inputs'] for row in fixtures] == [[], [1], [1, 2], [3], [1, 3], [1, 2, 3]]
    for case in fixtures:
        assert case['output'] == expected_dispatch(final_order, case['inputs'], link_targets)
    return dict(cells=len(cells), classes=dict(Counter(cell['class'] for cell in cells)),
                populated_records=populated, archive=counts, lifecycle_steps=len(expected_steps),
                fixture_dispatches=len(fixtures))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', required=True, type=Path)
    parser.add_argument('--survey', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    importer = runpy.run_path(str(HERE / 'check-portal-importer.py'))
    native = check_code(args.game.resolve(), importer)
    survey = json.loads(args.survey.read_bytes())
    assert survey['exact_documents'] == 3092
    replay = check_replay(survey, importer['link_targets'])
    report = dict(native=native, replay=replay, exact_documents=survey['exact_documents'])
    args.out.write_text(json.dumps(report, sort_keys=True, indent=2) + '\n', encoding='utf-8')
    print('Portal registration checks:', replay)


if __name__ == '__main__':
    main()
