"""Pin non-corpus editor, dummy-visual and vegetation-brush boundary dependencies."""
import argparse
import hashlib
import json
from pathlib import Path
import runpy
import struct


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--game', type=Path, required=True)
    p.add_argument('--out', type=Path, required=True)
    args = p.parse_args()
    root = Path(__file__).resolve().parents[1]
    PE = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    hashes = {'Engine.dll': '89ff6dcc07053e876948b02faa3a098fc66b9443d7e0c7e5525ecaa7a7b07c76',
              'Game.dll': '63d7c9a6df9dc69d9fe3f768dff840adcf8f402d32cd20326b647abf9e239fd3'}
    modules = {m: PE(str(args.game / 'bin' / m)) for m in hashes}
    for m, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[m], m
    sites, functions, vtables = [], [], {}

    def check(at, code, meaning, module='Engine.dll'):
        pe = modules[module]
        data = bytes.fromhex(code)
        assert pe.d[pe.off(at):pe.off(at) + len(data)] == data, (module, hex(at), meaning)
        sites.append(dict(module=module, rva=hex(at), bytes=code, meaning=meaning))

    def imported(at, name, meaning, module='Engine.dll', jump=False):
        pe = modules[module]
        check(at, 'ff25' if jump else 'ff15', meaning, module)
        target = at + 6 + struct.unpack_from('<i', pe.d, pe.off(at + 2))[0]
        assert name in pe.iat[target], (hex(at), pe.iat[target])
        sites[-1]['import'] = pe.iat[target]

    engine = modules['Engine.dll']
    for at, n, digest in [
        (0x6af670, 0x14c, '1b93b04e0431234180071f7621eed57483f24d05afeceffe761e364ae36f5151'),
        (0x70b2c0, 0x5f, '467d1e4fdc8c936faa99506c81a38c237ac824724c0a25f3c303340dd75b7ed4'),
        (0x6afc10, 0x49, '865f58656b410ea08ee012658bc085205368e44da768c44e89f828c22abea578'),
        (0x6afc60, 0x36, 'eba545a58930fc4629b3477fa964b8431156b728c41332ce98b3b3991d976d38'),
        (0x708b30, 0x19, '1db7cac750f525bc1148fdc8278a4dffa89ce47ca27391ccb7ab6d8cf011285f'),
        (0x708b50, 0x19, 'ffda67dcc77ac652dea18591f9892233d16e96a7b9b2d7daa91e429de871cdaa'),
    ]:
        assert hashlib.sha256(engine.d[engine.off(at):engine.off(at) + n]).hexdigest() == digest
        functions.append(dict(module='Engine.dll', rva=hex(at), size=n, sha256=digest))

    classes = {'Engine.dll': ['eCEditorEntityPropertySet', 'eCVegetationBrush_PS'],
               'Game.dll': ['gCDummyVisualBase_PS', 'gCEditorEntityPropertySet',
                            'gCEntityDummyVisual_PS', 'gCPropertyDummyVisual_PS']}
    for module, names in classes.items():
        pe = modules[module]
        for name in names:
            vt = next(r for r, n in pe.exports.items() if n == f'??_7{name}@@6B@')
            slots = {hex(k): struct.unpack_from('<Q', pe.d, pe.off(vt + k))[0] - pe.base
                     for k in (0xf8, 0x128, 0x240)}
            assert slots == ({'0xf8': 0x6b0470, '0x128': 0x6b0330,
                              '0x240': 0x70b2c0 if name == 'eCVegetationBrush_PS' else 0x6af670}
                             if module == 'Engine.dll' else
                             {'0xf8': 0x781fd9, '0x128': 0x7820ff, '0x240': 0x782183})
            vtables[name] = dict(module=module, rva=hex(vt), slots={k: hex(v) for k, v in slots.items()})
    imported(0x781fd9, 'GetEntity@eCEntityPropertySet', 'Derived classes use base attached-owner getter', 'Game.dll', True)
    imported(0x7820ff, 'IsVisual@eCEntityPropertySet', 'All reviewed derived editor visuals inherit false', 'Game.dll', True)
    imported(0x782183, 'GetBoundary@eCEditorEntityPropertySet', 'Dummy and Game editor callbacks forward to Engine', 'Game.dll', True)
    check(0x6b0470, '488b4110c3', 'GetEntity returns attachment pointer +0x10')
    check(0x6b0330, '32c0c3', 'Base IsVisual returns false')
    imported(0x6af685, 'Invalidate@bCBox', 'Editor invalidates temporary box, not output')
    check(0x6af68b, '488b03488d0d03233200483bc10f8510010000', 'Exact base vtable fast path versus virtual owner getter')
    check(0x6af69e, '488b43104885c07420', 'Null owner retains invalid temporary')
    check(0x6af6a7, 'f64318107506', 'Owner access checks PS state flag0x10')
    check(0x6af6b5, '4881c2a0000000', 'Temporary reads attached owner +0xa0')
    check(0x6a6390, '488d81a0000000c3', 'GeometryEntity local-node getter exposes +0xa0; no dynamic layout equivalence inferred')
    imported(0x6af6c1, 'SetBox@bCBox', 'Owner box is copied only into temporary')
    check(0x6af6d1, '83c801c74424200000c842', 'Fallback positive endpoint is literal100')
    check(0x6af703, 'c744242c0000c8c2', 'Fallback negative endpoint is literal-100')
    imported(0x6af71b, 'SetBox@bCBox', 'Fallback cube is +/-100, not diagnostic +/-50')
    imported(0x6af747, 'GetVolume@bCBox', 'Caches fallback volume')
    imported(0x6af75a, 'IsValid@bCBox', 'Invalid temporary selects fallback')
    check(0x6af760, '84c0742f', 'Invalid temporary branches to only output-writing path')
    imported(0x6af769, 'GetVolume@bCBox', 'Tests temporary zero volume')
    check(0x6af772, '0f2ec87a02741a', 'Ordered zero volume selects fallback')
    imported(0x6af77e, 'GetVolume@bCBox', 'Tests volume equality, not endpoint equality')
    check(0x6af78c, '0f2ec87a127510', 'Unequal/unordered volume returns without writing output')
    imported(0x6af79d, 'SetBox@bCBox', 'Only fallback path copies +/-100 to caller output')
    check(0x6af7a3, '488b5c24604883c4505fc3', 'Return path does not copy temporary to output')
    check(0x6af7b1, 'ff90f8000000', 'Derived editor dispatch uses virtual GetEntity')
    check(0x7f8c0, '488d4120c3', 'Brush Mode wrapper is +0x20; enum data at +0x28')
    check(0x80b90, '488d4150c3', 'Brush Size is +0x50')
    check(0x1462c0, '488d8108010000c3', 'Brush RubberRadius is +0x108')
    check(0x70b2c4, '83792801', 'Only Mode numeric1 selects RubberRadius')
    check(0x70b2cd, 'f30f108108010000', 'Mode1 reads RubberRadius without halving')
    check(0x70b2d7, 'f30f104150', 'Other modes read Size without halving')
    check(0x70b2fb, '0f5705be692e00', 'Brush negates radius by sign-bit xor')
    check(0x9f1cc0, '00000080000000800000008000000080', 'Brush xor literal flips signs in all lanes')
    imported(0x70b314, 'SetBox@bCBox', 'Brush always sets symmetric endpoints; no native finite/range validation')
    check(0x6afc23, 'ba01000000', 'Editor writer emits version1')
    check(0x6afc2e, 'ba02000000', 'Editor writer emits base version2')
    check(0x6afc43, '80e201', 'Editor writer emits base enable bit')
    check(0x6afc84, 'e857080000', 'Editor reader consumes version then base payload')
    check(0x708b37, 'ba01000000', 'Brush writer emits version1 only')
    imported(0x708b5c, 'bCIStream', 'Brush reader consumes version word; no own payload')
    result = dict(module_sha256=hashes, functions=functions, vtables=vtables, sites=sites,
                  editor_fallback_box=[-100, -100, -100, 100, 100, 100],
                  scope='Static callback and writer/reader dependencies only. Editor output retention '
                        'is intentional in the checked machine code; no caller initialization, complete '
                        'non-corpus schema, owner layout, runtime state or structural policy inferred. '
                        'No Engine code executed and no game files changed.')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print(f'Editor boundaries: {len(sites)} sites, {len(functions)} full ranges, {len(vtables)} vtables')


if __name__ == '__main__':
    main()
