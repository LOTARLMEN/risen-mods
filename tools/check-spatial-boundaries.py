"""Rev.2045 weather arithmetic and portal/occluder serialized-cache/rebuild evidence."""
import argparse
import ctypes as c
import hashlib
import json
import math
import os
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
              'SharedBase.dll': 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'}
    binary = args.game.resolve() / 'bin'
    modules = {name: PE(str(binary / name)) for name in hashes}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[name], name
    pe = modules['Engine.dll']
    sites, vtables = [], {}

    def check(module, at, code, meaning):
        module_pe = modules[module]
        expected = bytes.fromhex(code)
        assert module_pe.d[module_pe.off(at):module_pe.off(at)+len(expected)] == expected, (module, hex(at), meaning)
        sites.append(dict(module=module, rva=hex(at), bytes=code, meaning=meaning))

    for name, target in [('eCWeatherZone_PS', 0x71ea20), ('eCOccluder_PS', 0x677ec0), ('eCPortalRoom_PS', 0x67a230)]:
        vt = next(r for r, symbol in pe.exports.items() if symbol == f'??_7{name}@@6B@')
        assert struct.unpack_from('<Q', pe.d, pe.off(vt+0x240))[0] - pe.base == target
        vtables[name] = dict(rva=hex(vt), slot='0x240', target=hex(target))
    assert struct.unpack_from('<Q', pe.d, pe.off(0x9e9b10+0x68))[0] - pe.base == 0x27d7b0
    assert struct.unpack_from('<Q', pe.d, pe.off(0x9e9fb0+8))[0] - pe.base == 0x943a0
    assert struct.unpack_from('<Q', pe.d, pe.off(0x9e9fb0+16))[0] - pe.base == 0x94330
    for at, code, meaning in [
        (0x677ec0, '488bc2488d5138488bc848ff25b7d91800', 'Occluder GetBoundary copies box +0x38'),
        (0x67a230, '488bc2488d5140488bc848ff2547b61800', 'Portal room GetBoundary copies box +0x40'),
        (0x675018, '498d4e38ff1506f81800', 'Occluder v3 OnRead stores serialized prefix box at +0x38'),
        (0x674e59, '488d4de0ff15c5f91800', 'Occluder v2 instead reads its prefix box into stack temporary'),
        (0x6796ec, '498d4e40ff1532b11800', 'Portal room OnRead stores prefix box at +0x40'),
        (0x679756, '8b45df83f802730d498d4e40ff1530af1800', 'Room versions before2 invalidate stored box; reviewed v3/v4 retain it'),
        (0x6750da, '41c1e005ff5008', 'Occluder v3 first array uses 32-byte stride'),
        (0x675123, '448d044041c1e00241ff51', 'Occluder vertex array uses 12-byte stride'),
        (0x6751d4, '446bc12c488bcfff5008', 'Occluder next array uses 44-byte stride'),
        (0x675229, '448d048041c1e00241ff51', 'Occluder final array uses 20-byte stride'),
        (0x675235, '488bd7498bcee8303f0000', 'Occluder payload includes PortalCell OnRead'),
        (0x6798ec, '488bd7498bcee879f8ffff', 'Room payload includes PortalCell OnRead'),
        (0x677e45, '488d4b30ff1541be180084c07508488bcbe8c5e8ffff', 'Occluder matrix update may rebuild from nonempty mesh filename'),
        (0x679955, '488bcbe853000000', 'Portal room matrix update invokes CreateFromMesh'),
        (0x679a50, '498d5670498d4c2440ff1529be1800', 'Room CreateFromMesh replaces cached box from resource boundary'),
        (0x71ea39, '448b47284585c00f84b00000004183e80174794183e80174444183f8010f85e1000000', 'Weather Shape switch0 circle,1 rect,2 sphere,3 box; unknown leaves invalid'),
        (0x71ea96, 'f30f105734', 'Sphere radius = OuterRadius +0x34'),
        (0x71eaf6, 'f30f105734', '2D circle uses same OuterRadius'),
        (0x71ea7e, '488d5744', '3D box widens by OuterExtends +0x44'),
        (0x71eae7, '488d5744', '2D rect widens by same OuterExtends'),
        (0x71eb1a, '488b05bf630e00f30f10000f570594312d00f30f114304488b05a8630e008b08894b10', '2D branches replace min/max Y with signed initial g_fHuge'),
        (0x71d370, '4883ec28488bca488d542440ff15ce690e00b0014883c428c3', 'Weather project payload reads only u16 version'),
        (0x7f8c0, '488d4120c3', 'Weather Shape accessor at +0x20, enum value at container +8'),
        (0x89950, '488d4134c3', 'Weather OuterRadius accessor +0x34'),
        (0x853e0, '488d4144c3', 'Weather OuterExtends accessor +0x44'),
        (0x71f304, 'c7052af1560020000000', 'Shape property member offset is +0x20'),
        (0x27d829, '48634e38488bd74903ce488b01ff5008', 'Shape PropertyRead dispatches to member container Read +8'),
        (0x94343, 'bac9000000', 'Container writer emits version201 as u16'),
        (0x943a0, '48895c2410574883ec20488bfa488bd9488bcf488d542430ff1592f97600488b07488d5308'
         '41b804000000488bcfff5008488b5c2438b8010000004883c4205fc3', 'Container Read consumes version without checking, then four value bytes at +8'),
    ]:
        check('Engine.dll', at, code, meaning)

    def imported(at, name, meaning, jump=False):
        size = 7 if jump else 6
        check('Engine.dll', at, '48ff25' if jump else 'ff15', meaning)
        target = at+size+struct.unpack_from('<i', pe.d, pe.off(at+size-4))[0]
        assert pe.iat[target] == 'SharedBase.dll!' + name, (hex(at), pe.iat[target])
        sites[-1]['import'] = pe.iat[target]
    for at, name, meaning, jump in [
        (0x674dca, '??5bCIStream@@QEAAAEAV0@AEAK@Z', 'Occluder raw version is u32, not u16', False),
        (0x6796e3, '??5bCIStream@@QEAAAEAV0@AEAK@Z', 'Portal room raw version is u32', False),
        (0x71ea33, '?Invalidate@bCBox@@QEAAXXZ', 'Weather starts invalid before Shape switch', False),
        (0x71ea78, '?SetBox@bCBox@@QEAAXAEBVbCVector@@M@Z', '3D box starts with zero-radius origin box', False),
        (0x71ea8f, '?Widen@bCBox@@QEAAXAEBVbCVector@@@Z', '3D box applies per-axis widening', True),
        (0x71eab4, '?SetBox@bCBox@@QEAAXAEBVbCVector@@M@Z', '3D sphere center origin/radius', False),
        (0x71eaee, '?Widen@bCBox@@QEAAXAEBVbCVector@@@Z', '2D rect widens before replacing Y', False),
        (0x71eb14, '?SetBox@bCBox@@QEAAXAEBVbCVector@@M@Z', '2D circle center origin/radius before replacing Y', False),
        (0x94348, '??6bCOStream@@QEAAAEAV0@G@Z', 'Container version writer uses u16', False),
        (0x943b8, '??5bCIStream@@QEAAAEAV0@AEAG@Z', 'Container reader consumes untested u16 version', False),
    ]:
        imported(at, name, meaning, jump)
    for at in [0x71eb1a, 0x71eb31]:
        target = at+7+struct.unpack_from('<i', pe.d, pe.off(at+3))[0]
        assert pe.iat[target] == 'SharedBase.dll!g_fHuge'
    check('SharedBase.dll', 0xcc04c, '6b0b5e5d', 'Initial g_fHuge bits')
    check('SharedBase.dll', 0x2f630, 'f30f1001f30f5c02', 'Widen subtracts extent from min X')
    check('SharedBase.dll', 0x2f65a, 'f30f10490cf30f580a', 'Widen adds extent to max X')
    check('SharedBase.dll', 0x2f2f8, 'f30f5cda', 'SetBox subtracts radius from center X, retaining signed-zero rules')
    check('SharedBase.dll', 0x2f32a, 'f30f58c2', 'SetBox adds radius to center X')

    system_version = c.WinDLL(str(Path(os.environ['WINDIR']) / 'System32/version.dll'))
    shared = c.WinDLL(str(binary / 'SharedBase.dll'), winmode=0x1100)
    huge = c.c_float.in_dll(shared, 'g_fHuge').value
    bits = lambda v: struct.unpack('<I', struct.pack('<f', v))[0]
    assert bits(huge) == 0x5d5e0b6b
    set_box = getattr(shared, '?SetBox@bCBox@@QEAAXAEBVbCVector@@M@Z')
    set_box.argtypes, set_box.restype = [c.c_void_p, c.c_void_p, c.c_float], None
    widen = getattr(shared, '?Widen@bCBox@@QEAAXAEBVbCVector@@@Z')
    widen.argtypes, widen.restype = [c.c_void_p, c.c_void_p], None
    maximum = struct.unpack('<f', bytes.fromhex('ffff7f7f'))[0]
    cases = []
    for shape, dims in [(0, [5.]*3), (1, [2.,3.,4.]), (2, [5.]*3), (3, [2.,3.,4.]),
                        (0, [0.]*3), (1, [0.]*3), (2, [0.]*3), (3, [0.]*3),
                        (1, [2.,-3.,4.]), (2, [maximum]*3), (3, [-0.]*3), (3, [-2.,3.,4.])]:
        center = (c.c_float*3)(0.,0.,0.)
        dimensions = (c.c_float*3)(*dims)
        box = (c.c_float*6)()
        set_box(box, center, dimensions[0] if shape in (0,2) else 0.)
        if shape in (1,3):
            widen(box, dimensions)
        if shape < 2:
            box[1], box[4] = -huge, huge
        valid = all(math.isfinite(v) for v in box) and all(box[i] <= box[i+3] for i in range(3))
        cases.append(dict(shape=shape, dimension_bits=list(map(bits, dimensions)),
                          box_bits=list(map(bits, box)) if valid else None))
    result = dict(module_sha256=hashes, sites=sites, vtables=vtables, cases=cases,
                  scope='Static native dispatch/reader/rebuild evidence and isolated SharedBase '
                        'SetBox/Widen arithmetic. Stored portal/occluder boxes do not prove loaded '
                        'mesh regeneration. No Engine callback execution, structural authorization, '
                        'native BSP loading, game data writes or runtime behavior claim.')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(result, indent=2)+'\n', encoding='utf-8')
    print('Spatial boundaries:', len(sites), 'native sites;', len(cases), 'weather probes')


if __name__ == '__main__':
    main()
