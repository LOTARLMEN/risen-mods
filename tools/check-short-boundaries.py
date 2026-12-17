"""Rev.2045 short PS callback/vtable/field evidence and isolated SharedBase arithmetic."""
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
    engine = modules['Engine.dll']
    # Retain all aliases: PE.exports intentionally keeps only one name per address.
    off = engine.off(engine.dirs[0][0])
    _, nf, nn, af, an, ao = struct.unpack_from('<IIIIII', engine.d, off + 16)
    exports = {}
    for i in range(nn):
        name_rva = struct.unpack_from('<I', engine.d, engine.off(an) + 4*i)[0]
        ordinal = struct.unpack_from('<H', engine.d, engine.off(ao) + 2*i)[0]
        exports[engine.cstr(engine.off(name_rva))] = struct.unpack_from('<I', engine.d, engine.off(af) + 4*ordinal)[0]
    sites = []

    def check(module, at, code, meaning):
        pe = modules[module]
        expected = bytes.fromhex(code)
        assert pe.d[pe.off(at):pe.off(at)+len(expected)] == expected, (module, hex(at), meaning)
        sites.append(dict(module=module, rva=hex(at), bytes=code, meaning=meaning))

    callbacks = [
        ('eCArea_StringProperty_PS', 0x4e2b40, '488bc2488d5120488bc848ff25372d3200', 'Copy six AreaBox floats at +0x20'),
        ('eCStaticAmbientLight_PS', 0x59b7e0, 'f30f105144488bc2488d514c488bc848ff25aa8c2600', 'Range +0x44, Offset +0x4c'),
        ('eCStaticPointLight_PS', 0x59dbe0, 'f30f105144488bc2488d514c488bc848ff25aa682600', 'Range +0x44, Offset +0x4c'),
        ('eCPointLight_PS', 0x599240,
         '4883ec38f30f10818c000000488bc2f30f108990000000488d542420f30f109188000000f30f11442420'
         'f30f108194000000488bc8f30f11442428f30f114c2424ff1519b226004883c438c3', 'Range +0x88, local Offset +0x8c; not WorldOffset'),
        ('eCDirectionalLight_PS', 0x592330,
         '4883ec48488b05a52b27004c8d442420488bca488d54242cf30f1000f30f11442420f30f11442424'
         'f30f11442428f30f10080f570d57f94500f30f114c242cf30f114c2430f30f114c2434ff158f2427004883c448c3', 'Origin +/- initial g_fHuge'),
        ('eCHemisphere_PS', 0x593e50,
         '4883ec48488b05851027004c8d442420488bca488d54242cf30f1000f30f11442420f30f11442424'
         'f30f11442428f30f10080f570d37de4500f30f114c242cf30f114c2430f30f114c2434ff156f0927004883c448c3', 'Origin +/- initial g_fHuge'),
        ('eCSkydome_PS', 0x6e46d0,
         '488bc44883ec48488bcac740d8f9021550488d50e4c740dcf90215504c8d40d8c740e0f9021550'
         'c740e4f90215d0c740e8f90215d0c740ecf90215d0ff15fe0012004883c448c3', 'Literal +/- f32 1e10, independently of g_fHuge'),
        ('eCPrecipitation_PS', 0x71b950,
         '488bc44883ec48488bcac740d8f9021550488d50e4c740dcf90215504c8d40d8c740e0f9021550'
         'c740e4f90215d0c740e8f90215d0c740ecf90215d0ff157e8e0e004883c448c3', 'Literal +/- f32 1e10, independently of g_fHuge'),
    ]
    vtables = {}
    for cls, at, code, meaning in callbacks:
        vt = exports[f'??_7{cls}@@6B@']
        assert struct.unpack_from('<Q', engine.d, engine.off(vt + 0x240))[0] - engine.base == at
        check('Engine.dll', at, code, meaning)
        vtables[cls] = dict(rva=hex(vt), slot='0x240', target=hex(at))
    for cls, name, target, code in [
        ('eCArea_StringProperty_PS', 'AreaBox', 0x7f8c0, '488d4120c3'),
        ('eCStaticAmbientLight_PS', 'Range', 0x853e0, '488d4144c3'),
        ('eCStaticPointLight_PS', 'Range', 0x853e0, '488d4144c3'),
        ('eCStaticAmbientLight_PS', 'Offset', 0x14c520, '488d414cc3'),
        ('eCStaticPointLight_PS', 'Offset', 0x14c520, '488d414cc3'),
        ('eCPointLight_PS', 'Range', 0x85730, '488d8188000000c3'),
        ('eCPointLight_PS', 'Offset', 0x93060, '488d818c000000c3'),
    ]:
        assert any(n.startswith(f'?Access{name}@{cls}@@') and r == target for n, r in exports.items())
        check('Engine.dll', target, code, f'{cls} registered {name} accessor offset')

    def imported(at, name, meaning, jump=False):
        prefix = '48ff25' if jump else 'ff15'
        size = 7 if jump else 6
        check('Engine.dll', at, prefix, meaning)
        target = at + size + struct.unpack_from('<i', engine.d, engine.off(at + size - 4))[0]
        assert engine.iat[target] == 'SharedBase.dll!' + name, (hex(at), engine.iat[target])
        sites[-1]['import'] = engine.iat[target]
    for at, name, meaning, jump in [
        (0x4e2b4a, '?SetBox@bCBox@@QEAAXAEBV1@@Z', 'AreaBox copies raw six-float order', True),
        (0x59b7ef, '?SetBox@bCBox@@QEAAXAEBVbCVector@@M@Z', 'Static ambient center/radius', True),
        (0x59dbef, '?SetBox@bCBox@@QEAAXAEBVbCVector@@M@Z', 'Static point center/radius', True),
        (0x599281, '?SetBox@bCBox@@QEAAXAEBVbCVector@@M@Z', 'Point center/radius', False),
        (0x59237b, '?SetBox@bCBox@@QEAAXAEBVbCVector@@0@Z', 'Directional min/max box', False),
        (0x593e9b, '?SetBox@bCBox@@QEAAXAEBVbCVector@@0@Z', 'Hemisphere min/max box', False),
        (0x6e470c, '?SetBox@bCBox@@QEAAXAEBVbCVector@@0@Z', 'Skydome min/max box', False),
        (0x71b98c, '?SetBox@bCBox@@QEAAXAEBVbCVector@@0@Z', 'Precipitation min/max box', False),
        (0x4f1764, '?GetMagnitude@bCVector2@@QEBAMXZ', 'Billboard native vector magnitude', False),
        (0x658876, '?Clear@bCBox@@QEAAXXZ', 'RigidBody fallback contributes origin', False),
    ]:
        imported(at, name, meaning, jump)
    for at in [0x592334, 0x593e54]:
        target = at + 7 + struct.unpack_from('<i', engine.d, engine.off(at + 3))[0]
        assert engine.iat[target] == 'SharedBase.dll!g_fHuge'
    for at, code, meaning in [
        (0x65882a, 'f6411810488bfa488bd97512488b49104885c97409e87cd404003c017434', 'Attached visual suppresses RigidBody boundary'),
        (0x658857, '488b4b104885c97413488b01ba0e000000ff90980100004885c07509488bcfff1564be1a00', 'Type14 collider suppresses RigidBody origin'),
        (0x4f1760, '4883c130ff154e313100f30f5905befe4f00', 'Billboard radius = native magnitude * half'),
        (0x9f1630, '0000003f', 'Half literal'),
        (0x6fe294, '4c63b6e8000000', 'Strip extents read runtime history count'),
        (0x6fefa5, '89bbe8000000', 'Project OnRead resets strip history count to zero'),
        (0x6fee78, '488d535c', 'Empty-history strip boundary starts with OffsetLeft'),
        (0x6fee85, '488d5368', 'Empty-history strip boundary merges OffsetRight'),
    ]:
        check('Engine.dll', at, code, meaning)
    check('SharedBase.dll', 0xcc04c, '6b0b5e5d', 'Initial g_fHuge f32 bits; distinct from infinity and sky literal')
    check('SharedBase.dll', 0x228d0, 'f30f104904f30f1001f30f59c0f30f59c9f30f58c1e9ce6b0900', 'Magnitude squares and adds in f32 before sqrt')
    check('SharedBase.dll', 0x2f2c0, '8b0289018b42048941048b42088941088b420c89410c8b42108941108b4214894114c3', 'Box copy preserves six-float order')
    rbvt = exports['??_7eCRigidBody_PS@@6B@']
    assert struct.unpack_from('<Q', engine.d, engine.off(rbvt + 0x240))[0] - engine.base == 0x658820
    vtables['eCRigidBody_PS'] = dict(rva=hex(rbvt), slot='0x240', target='0x658820')

    system_version = c.WinDLL(str(Path(os.environ['WINDIR']) / 'System32/version.dll'))
    shared = c.WinDLL(str(binary / 'SharedBase.dll'), winmode=0x1100)
    magnitude = getattr(shared, '?GetMagnitude@bCVector2@@QEBAMXZ')
    magnitude.argtypes, magnitude.restype = [c.c_void_p], c.c_float
    bits = lambda v: struct.unpack('<I', struct.pack('<f', v))[0]
    huge = c.c_float.in_dll(shared, 'g_fHuge').value
    assert bits(huge) == 0x5d5e0b6b
    cases = []
    for size in [[6., 8.], [1., 1.], [0., 0.], [-6., 8.], [1e20, 1e20],
                 [struct.unpack('<f', bytes.fromhex('ffff7f7f'))[0], 0.],
                 [struct.unpack('<f', struct.pack('<I', 0x3f800001))[0], 1.], [1e-20, 1e-20]]:
        vector = (c.c_float * 2)(*size)
        radius = c.c_float(magnitude(vector) * 0.5).value
        cases.append(dict(size_bits=list(map(bits, vector)), radius_bits=bits(radius) if math.isfinite(radius) else None))
    box = (c.c_float * 6)()
    center = (c.c_float * 3)(10., 20., 30.)
    set_box = getattr(shared, '?SetBox@bCBox@@QEAAXAEBVbCVector@@M@Z')
    set_box.argtypes, set_box.restype = [c.c_void_p, c.c_void_p, c.c_float], None
    set_box(box, center, 5.)
    assert list(box) == [5., 15., 25., 15., 25., 35.]
    result = dict(module_sha256=hashes, sites=sites, vtables=vtables, cases=cases, radius_box=list(box),
                  scope='Native byte/vtable/field evidence and isolated pure SharedBase arithmetic. '
                        'No Engine callback execution or live history. Strip history is reset only '
                        'for fresh project OnRead; no runtime, structural-profile or old-save claim.')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print('Short boundaries:', len(sites), 'native sites;', len(cases), 'billboard probes')


if __name__ == '__main__':
    main()
