"""Read-only Rev.2045 MapInfo/Map consumers: lookups, script wrappers, marker resolution, bounds and
CanUse; bounded scans, not full CFG."""
import argparse
import hashlib
import json
from pathlib import Path
import runpy
import struct


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    h = runpy.run_path(str(root / 'tools/check-gameplay-damage-door-consumers.py'))
    PE = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    catalogue = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    hashes = {n: catalogue['module_sha256'][n] for n in ('Game.dll', 'Engine.dll')}
    hashes.update({'Script.dll': '40b5a9334d136b2e87231afefce211838c5dfe7d063f0edc55834bb6ef5a4549',
                   'scripts/Script_Game.dll': 'f38f333910b7f171f8eb9a99936b5386c78dd758c3283e93a2b6a3f32e1d2383'})
    modules = {n: PE(str(args.game / 'bin' / n)) for n in hashes}
    for n, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[n], n
    game = modules['Game.dll']
    sites = []

    def raw(rva, count):
        offset = game.off(rva)
        assert offset is not None, hex(rva)
        return game.d[offset:offset + count]

    def check(rva, code, meaning):
        assert raw(rva, len(bytes.fromhex(code))) == bytes.fromhex(code), (hex(rva), meaning)
        sites.append(dict(rva=hex(rva), bytes=code, meaning=meaning))

    def imported(rva, symbol):
        check(rva, 'ff15', symbol)
        target = rva + 6 + struct.unpack('<i', raw(rva + 2, 4))[0]
        assert game.iat[target] == symbol, (hex(rva), game.iat[target])

    # GetPropertySet(type) lookups. Game.dll sites sit in unexported quest-log/map GUI code
    # (PC_Hero / RetroQuestMessageSystem literals nearby) and in gCMap_PS's own helpers.
    lookups = {(n, t): h['lookups'](p, t, 128, 256) for n, p in modules.items() for t in (103, 68)}
    # 0x8e3d2c `lea edx,[r14+44h]` in gCCharacterMovement_PS::SetEffectsByMode runs only for
    # r14 == 8 (swim mode), i.e. type 76 Effect: a pattern false positive, not a Map lookup.
    false_positive = '0x8e3d3a'
    lookups[('Game.dll', 68)] = [s for s in lookups[('Game.dll', 68)] if s['end'] != false_positive]
    check(0x8e3cdf, '4183fe08', 'SetEffectsByMode branch requires mode 8')
    check(0x8e3d2c, '418d5644', 'edx = mode + 0x44 = 76 (Effect)')
    counts = {f'{n} {t}': len(v) for (n, t), v in lookups.items()}
    assert counts == {'Game.dll 103': 7, 'Game.dll 68': 11, 'Engine.dll 103': 0, 'Engine.dll 68': 0,
                      'Script.dll 103': 0, 'Script.dll 68': 25,
                      'scripts/Script_Game.dll 103': 0, 'scripts/Script_Game.dll 68': 0}, counts
    unchecked = sorted(s['end'] for v in lookups.values() for s in v if s['post_test_offset'] is None)
    # 11 Script.dll PSMap wrappers repeat a lookup they already tested. The map GUI uses its Map
    # result without a local null test (GetInfo, Image +0x48): a map item must keep gCMap_PS.
    # Bounded evidence, not a full CFG proof.
    assert len(unchecked) == 14 and sum(r.startswith('0x22') for r in unchecked) == 11, unchecked
    check(0x873ca3, '488bf0', 'map GUI keeps the Map lookup result')
    check(0x873ccb, '488bce', 'passes it unchecked as this')
    check(0x873cd3, 'e8', 'to gCMap_PS::GetInfo')
    assert 0x873cd8 + struct.unpack('<i', raw(0x873cd4, 4))[0] == 0x99ffc0
    check(0x874057, '488bf8488d4f48', 'map GUI reads Map Image (+0x48) without a null test')

    calls = {n: h['imported_calls'](p, ['PSMap', 'gCMap_PS', 'gCMapInfo_PS', 'gCMapEntry'])
             for n, p in modules.items() if n != 'Game.dll'}

    def call_count(group):
        return sum(len(s) for g in group['calls'].values() for s in g.values())
    script_game = calls['scripts/Script_Game.dll']
    assert (len(script_game['imports']), sorted(script_game['calls']), call_count(script_game)) == (
        7, ['?CON_MapEdit@@YA_JPEAVgCScriptProcessingUnit@@PEAX1_J@Z',
            '?LogFilter_Loaction_Don@@YA_JPEAVgCScriptProcessingUnit@@PEAX1_J@Z',
            '?MapFilter_Local_LogInfo@@YA_JPEAVgCScriptProcessingUnit@@PEAX1_J@Z',
            '?MapFilter_Local_Priority@@YA_JPEAVgCScriptProcessingUnit@@PEAX1_J@Z'], 13)
    assert (len(calls['Script.dll']['calls']), call_count(calls['Script.dll'])) == (12, 23)
    assert not calls['Engine.dll']['imports']
    mutators = sorted({s.split('!')[-1].split('@@')[0] for g in script_game['calls'].values() for s in g
                       if 'InsertEntity' in s or 'RemoveEntity' in s})
    assert mutators == ['?InsertEntity@PSMap', '?RemoveEntity@PSMap']

    # Marker entity: bounds-checked index, then resolved by NAME at use time.
    check(0x99fce0, '395128', 'GetMarkerEntity index < Marker count (+0x28)')
    imported(0x99fcf4, 'Engine.dll!?GetEntity@eCEntityStringProxy@@QEBAPEBVeCEntity@@XZ')
    # CalcMarkerData: entity's MapInfo CalcRotation and map bounds without a zero-extent guard.
    check(0x99fe2b, '395128', 'CalcMarkerData index < Marker count')
    imported(0x99fe43, 'Engine.dll!?GetEntity@eCEntityStringProxy@@QEBAPEBVeCEntity@@XZ')
    imported(0x99fe85, 'Engine.dll!?GetPropertySet@eCEntity@@QEBAPEBVeCEntityPropertySet@@W4eEPropertySetType@@@Z')
    check(0x99fe90, '0fb67840', 'reads marker entity MapInfo CalcRotation (+0x40)')
    for rva, code, meaning in [(0x99fea2, 'f30f105b5c', 'TopLeft.y'), (0x99fea7, 'f30f104360', 'BottomRight.x'),
                               (0x99feac, 'f30f106b64', 'BottomRight.y'),
                               (0x99fec2, 'f30f5c5358', 'x - TopLeft.x'),
                               (0x99fec7, 'f30f5c4358', 'BottomRight.x - TopLeft.x'),
                               (0x99fecc, 'f30f5ee5', 'divide by height'), (0x99fed0, 'f30f5ed0', 'divide by width')]:
        check(rva, code, f'CalcMarkerData {meaning}')
    check(0x99e5b0, 'f30f104164f30f5c415c', 'GetWorldSize BottomRight.y - TopLeft.y')
    check(0x99e560, 'f30f104160f30f5c4158', 'GetWorldAspectRatio width')
    check(0x99e578, 'f30f104964f30f5c495c', 'GetWorldAspectRatio height')
    check(0x99e59d, 'f30f5ec4', 'GetWorldAspectRatio division after sign/size compares')
    # CanUse: absent/invalid script proxy => true; otherwise script result > 0.
    check(0x99dd5d, '4883c168', 'CanUse proxy at +0x68')
    imported(0x99dd61, 'Engine.dll!?IsScriptValid@eCScriptProxy@@QEBA_NXZ')
    check(0x99dd69, '742f', 'invalid script goes to the default')
    imported(0x99dd84, 'Engine.dll!??ReCScriptProxyScript@@QEBA_JPEAVeCEntity@@0_J@Z')
    check(0x99dd8a, '85c00f9fc0', 'script result > 0')
    check(0x99dd9a, '488b5c2430b0014883c4205fc3', 'absent script: CanUse true')

    report = dict(module_sha256=hashes, lookup_counts=counts, unchecked_lookups=unchecked,
                  excluded=dict(rva=false_positive, reason='SetEffectsByMode type 8+0x44 = 76 Effect'),
                  lookups={f'{n} {t}': v for (n, t), v in lookups.items() if v},
                  script_calls={n: c['calls'] for n, c in calls.items() if c['calls']}, sites=sites,
                  summary='MapInfo 7 + Map 36 lookups; Script_Game 4 functions/13 calls incl. '
                          'runtime Insert/RemoveEntity; marker names resolved at use; CanUse default true')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2, default=dict) + '\n', encoding='utf-8')
    print(report['summary'])


if __name__ == '__main__':
    main()
