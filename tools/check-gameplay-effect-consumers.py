"""Read-only Rev.2045 Effect lifecycle/consumers and library keys; bounded scans, not full CFG."""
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
                   'scripts/Script_Game.dll': 'f38f333910b7f171f8eb9a99936b5386c78dd758c3283e93a2b6a3f32e1d2383',
                   'SharedBase.dll': 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'})
    modules = {n: PE(str(args.game / 'bin' / n)) for n in hashes}
    for n, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[n], n
    sites = []

    def raw(module, rva, count):
        pe = modules[module]
        offset = pe.off(rva)
        assert offset is not None, (module, hex(rva))
        return pe.d[offset:offset + count]

    def check(module, rva, code, meaning):
        assert raw(module, rva, len(bytes.fromhex(code))) == bytes.fromhex(code), (module, hex(rva), meaning)
        sites.append(dict(module=module, rva=hex(rva), bytes=code, meaning=meaning))

    def imported(module, rva, symbol, tail=False, rex=False):
        check(module, rva, ('48' if rex else '') + ('ff25' if tail else 'ff15'), symbol)
        target = rva + 6 + int(rex) + struct.unpack('<i', raw(module, rva + 2 + int(rex), 4))[0]
        assert modules[module].iat[target] == symbol, (module, hex(rva), modules[module].iat[target])

    def direct(rva, target, meaning):
        check('Game.dll', rva, 'e8', meaning)
        assert rva + 5 + struct.unpack('<i', raw('Game.dll', rva + 1, 4))[0] == target

    lookups = {n: h['lookups'](p, 76, 128, 256) for n, p in modules.items() if n != 'SharedBase.dll'}
    assert {n: len(v) for n, v in lookups.items()} == {
        'Game.dll': 2, 'Engine.dll': 0, 'Script.dll': 20, 'scripts/Script_Game.dll': 0}
    assert all(s['post_test_offset'] is not None for s in lookups['Game.dll'])
    first = {}
    for s in lookups['Script.dll']:
        first.setdefault(s['runtime_code_range'][0], s)
    assert len(first) == 12 and all(s['post_test_offset'] == 0 for s in first.values())
    repeated = {0x220abb, 0x220b5c, 0x220be9, 0x220c77, 0x220d1b, 0x220dca, 0x220e3a, 0x220f6a}
    assert {int(s['end'], 16) for s in lookups['Script.dll'] if s['post_test_offset'] is None} == repeated
    for s in lookups['Script.dll']:
        s['review'] = ('local result test' if s['post_test_offset'] is not None else
                       'repeated lookup after this wrapper tested its first result; bounded evidence, not full CFG')
    calls = {n: h['imported_calls'](p, ['PSEffect', 'gCEffect_PS']) for n, p in modules.items() if n != 'SharedBase.dll'}
    def call_count(group):
        return sum(len(s) for g in group['calls'].values() for s in g.values())
    assert (len(calls['Script.dll']['imports']), call_count(calls['Script.dll'])) == (8, 16)
    assert (len(calls['scripts/Script_Game.dll']['imports']), len(calls['scripts/Script_Game.dll']['calls']),
            call_count(calls['scripts/Script_Game.dll'])) == (5, 21, 57)

    # Main effect: Enabled/processing flags, quality fallback, target and local translation.
    check('Game.dll', 0x82adf6, '4883b9d800000000', 'main runtime handle must be empty')
    check('Game.dll', 0x82ae07, 'f641180e', 'CreateEffect processing flags gate')
    check('Game.dll', 0x82ae11, '80794500', 'CreateEffect Enabled gate')
    direct(0x82ae44, 0x82b7a0, 'CreateEffect uses effective quality name')
    check('Game.dll', 0x82b7c1, '85ff', 'quality0 selects Effect')
    check('Game.dll', 0x82b7cf, '488d4e30', 'quality2 tries EffectHigh')
    check('Game.dll', 0x82b7e3, '488d4e28', 'quality1/fallback tries EffectMedium')
    check('Game.dll', 0x82b7f7, '488d4e20', 'final fallback tries Effect')
    check('Game.dll', 0x82ae5f, '8b4b50', 'TargetMode enum value')
    imported('Game.dll', 0x82ae7c, 'Engine.dll!?IsScriptValid@eCScriptProxy@@QEBA_NXZ')
    check('Game.dll', 0x82ae86, '4533c9488d4b584533c033d2', 'target script is called with zero args')
    imported('Game.dll', 0x82ae92, 'Engine.dll!??ReCScriptProxyScript@@QEBA_JPEAVeCEntity@@0_J@Z')
    imported('Game.dll', 0x82aea9, 'Engine.dll!?GetParent@eCNode@@QEAAPEAV1@XZ')
    imported('Game.dll', 0x82aeb5, 'Engine.dll!?IsRoot@eCNode@@QEBA_NXZ')
    check('Game.dll', 0x82aece, '4885ff', 'null target falls back to owner')
    check('Game.dll', 0x82aef6, 'f30f104338', 'Offset.x translation')
    check('Game.dll', 0x82af13, '4533c9', 'main effect secondary entity argument is null')
    check('Game.dll', 0x82af45, '488983d8000000', 'main handle kept at +0xd8')

    # StopMode affects the owner itself; range endpoints are interpolated without sorting.
    check('Game.dll', 0x82b216, '80794400', 'OnProcess skips Static effects')
    check('Game.dll', 0x82b223, '80794500', 'OnProcess skips disabled effects')
    check('Game.dll', 0x82b273, '8b4b70', 'LoopMode value')
    imported('Game.dll', 0x82b2f5, 'SharedBase.dll!?GetRandom@bCRange1@@QEBAMXZ')
    imported('Game.dll', 0x82b30a, 'SharedBase.dll!?GetRandom@bCRange1@@QEBAMXZ')
    check('SharedBase.dll', 0x99629, 'f30f1031', 'first endpoint a')
    check('SharedBase.dll', 0x99632, 'f30f107904', 'second endpoint b')
    check('SharedBase.dll', 0x99660, 'f30f5cfe', 'difference b-a, without endpoint sorting')
    check('SharedBase.dll', 0x99675, 'f30f59c7', 'random factor times b-a')
    check('SharedBase.dll', 0x9967e, 'f30f58c6', 'random value a + u*(b-a)')
    check('SharedBase.dll', 0x99700, 'f30f1109f30f115104c3', 'SetMinMax stores endpoints verbatim')
    check('Game.dll', 0x82b46f, '8b8b90000000', 'StopMode value')
    imported('Game.dll', 0x82b4d1, 'Engine.dll!?Kill@eCEntity@@QEAAXXZ')
    check('Game.dll', 0x82b515, 'c6434500', 'StopMode1 disables Enabled')
    check('Game.dll', 0x82b569, 'ff92a0010000', 'StopMode0 calls owner Decay')
    check('Game.dll', 0x82b000, 'b001c3', 'IsAutoKillEnabled returns true')
    check('Game.dll', 0x82b1f0, '80794400', 'static effect creation on entering processing range')
    direct(0x82b34d, 0x82adf0, 'non-static effect creation from OnProcess')
    check('Game.dll', 0x82b8b6, 'c6414501', 'Start enables the main effect')
    check('Game.dll', 0x82b892, 'c6434500', 'Stop disables the main effect')
    imported('Game.dll', 0x82b593, 'SharedBase.dll!?Clear@bCBox@@QEAAXXZ', tail=True, rex=True)
    # Runtime effects use a separate named map; neither Enabled nor TargetMode is read here.
    check('Game.dll', 0x82ac45, '498dbfe0000000', 'runtime effect map at +0xe0')
    check('Game.dll', 0x82ac79, '4885db', 'runtime offset is optional caller input')
    check('Game.dll', 0x82acb7, '4533c9', 'runtime secondary entity null')

    # Native library envelope, file-title key and case handling.
    for rva, text in [(0xc0a8e8, 'compiled_effects'), (0xc0a978, '#G3:/data/compiled/library/'),
                      (0xbec488, '.xeff')]:
        assert raw('Game.dll', rva, len(text) + 1) == text.encode() + b'\0'
    direct(0x82a507, 0x57dc30, 'StartEffect library lookup')
    imported('Game.dll', 0x57dc55, 'SharedBase.dll!?MakeLower@bCString@@QEAAAEAV1@XZ')
    check('Engine.dll', 0x725c62, '817d6f56303031', 'eCDocArchive V001 marker')
    imported('Engine.dll', 0x725c9b, 'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEAE@Z')
    imported('Engine.dll', 0x725d03, 'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEAVbCString@@@Z')
    imported('Engine.dll', 0x725d5e, 'FFC.dll!?PathGetFileTitle@CFXVirtualFileSystem@@QEBA_NAEBVbCString@@AEAV2@@Z')
    imported('Engine.dll', 0x72713d, 'SharedBase.dll!?MakeLower@bCString@@QEAAAEAV1@XZ')
    imported('Game.dll', 0x781b47, 'Engine.dll!?GetFileKey@eCDocObject@@UEBA?AVbCString@@XZ', tail=True)
    check('Game.dll', 0x82b6bf, '498d5620', 'native GetDependencies passes only Effect, not quality names')

    report = dict(module_sha256=hashes, type_id=76,
                  lookup_counts={n: len(v) for n, v in lookups.items()}, lookups=lookups,
                  imported_calls=calls, guarded_script_functions=len(first), sites=sites,
                  scope='Constant BA/LEA type76 -> vtable+0x198 or imported GetPropertySet; gap128/256 agree. IAT PSEffect/gCEffect_PS calls. Not exhaustive dataflow/CFG; sequence commands and transitive dependencies remain opaque.',
                  summary=f'Effect: 2 Game/20 Script lookups, 57 Script_Game calls in 21 labels; {len(sites)} pinned lifecycle/library/range sites; lowercase quality names, owner StopMode termination, separate runtime effects')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n')
    print(report['summary'])


if __name__ == '__main__':
    main()
