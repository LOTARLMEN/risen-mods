"""Pin Rev.2045 attached collider boundary scaling and probe its pure SharedBase arithmetic."""
import argparse
import ctypes as c
import hashlib
import json
import os
from pathlib import Path
import runpy
import struct


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    binary = args.game.resolve() / 'bin'
    root = Path(__file__).resolve().parents[1]
    PE = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    hashes = {
        'Engine.dll': '89ff6dcc07053e876948b02faa3a098fc66b9443d7e0c7e5525ecaa7a7b07c76',
        'SharedBase.dll': 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'}
    modules = {name: PE(str(binary / name)) for name in hashes}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[name], name
    sites = []
    engine = modules['Engine.dll']
    vt = next(r for r, name in engine.exports.items() if name == '??_7eCCollisionShape_PS@@6B@')
    assert struct.unpack_from('<Q', engine.d, engine.off(vt + 0x240))[0] - engine.base == 0x652b00

    def check(module, at, code, meaning):
        pe = modules[module]
        expected = bytes.fromhex(code)
        assert pe.d[pe.off(at):pe.off(at) + len(expected)] == expected, (module, hex(at), meaning)
        sites.append(dict(module=module, rva=hex(at), bytes=code, meaning=meaning))

    def imported(at, name, meaning):
        pe = modules['Engine.dll']
        check('Engine.dll', at, 'ff15', meaning)
        target = at + 6 + struct.unpack_from('<i', pe.d, pe.off(at + 2))[0]
        assert pe.iat[target] == 'SharedBase.dll!' + name, (hex(at), pe.iat[target], name)
        sites[-1]['import'] = pe.iat[target]

    for at, code, meaning in [
        (0x652b15, 'f6411810', 'Template attachment flag takes overriding-only branch'),
        (0x6b0190, '0fb64118c0e8042401c3', 'IsTemplateEntityAttached identifies flag +0x18 bit 0x10'),
        (0x652b2f, '488b49104885c9', 'Nonvisual branch requires an attached owner'),
        (0x652b3c, 'e87f31050084c00f851f010000', 'HasVisual true takes overriding-only branch'),
        (0x652b7b, '4883c26c', 'All nonvisual shapes contribute stored outer box at +0x6c'),
        (0x652b8b, '3b6b507ce0', 'Merge primary shape array up to count at +0x50'),
        (0x652ba4, 'f30f104064f30f107060f30f104868', 'Read first owner world-basis row at +0x60/+0x64/+0x68'),
        (0x652bbb, 'f30f59c0f30f59f6f30f59c9f30f58f0f30f58f1', 'Separate f32 squares followed by (x2+y2)+z2'),
        (0x652bcf, '0f28c6f30f5cc7', 'Subtract one from squared length before fabs'),
        (0x652be7, '0f2fc80f87a7000000', 'Strict epsilon greater-than bypasses all scaling'),
        (0x652bf9, '0f2ec77a060f8493000000', 'Unordered sqrt is not the unit-length skip'),
        (0x652c0e, 'f30f104764f30f107760f30f104f68', 'Re-read the same first world-basis row'),
        (0x652c1d, 'f30f59c0f30f59f6f30f59c9f30f58f0f30f58f1', 'Second scale calculation keeps the same rounding order'),
        (0x652c49, '0f2fc8770c', 'Second squared-length epsilon check is strict'),
        (0x652c57, '0f28f80f28cf498bce', 'Pass sqrt magnitude in xmm1 and output box in rcx'),
        (0x652c79, '807a5201750d4883c26c', 'Visual branch merges only OverrideEntityAABB exactly one'),
        (0x6aaff0, '488d4160c3', 'GetWorldMatrix returns entity +0x60'),
        (0x6a8a06, '488d4b60488bd6', 'Geometry OnRead reads the serialized world matrix into +0x60'),
    ]:
        check('Engine.dll', at, code, meaning)
    for at, name, meaning in [
        (0x652b51, '?Invalidate@bCBox@@QEAAXXZ', 'Nonvisual output begins invalid'),
        (0x652b7f, '?Merge@bCBox@@QEAAXAEBV1@@Z', 'Merge stored primary-shape bounds'),
        (0x652bd6, 'g_fabsf', 'Native absolute squared-length delta'),
        (0x652bf3, 'g_sqrtf', 'Native first sqrt check'),
        (0x652c38, 'g_fabsf', 'Native repeated absolute delta'),
        (0x652c51, 'g_sqrtf', 'Native final magnitude'),
        (0x652c60, '?Scale@bCBox@@QEAAXM@Z', 'Scale the merged box about origin, before entity transform'),
        (0x652c86, '?Merge@bCBox@@QEAAXAEBV1@@Z', 'Visual overrides merge without scaling'),
        (0x6a8a0d, '??6bCMatrix@@QEAAAEAVbCIStream@@AEAV1@@Z', 'Serialized world matrix reader'),
    ]:
        imported(at, name, meaning)
    check('Engine.dll', 0x9f1698, '0000803f', 'Unit squared-length literal')
    pe = modules['Engine.dll']
    for at, code in ((0x652bdc, '488b059d1a1b00'), (0x652c3e, '488b053b1a1b00')):
        target = at + 7 + struct.unpack_from('<i', pe.d, pe.off(at + 3))[0]
        assert pe.iat[target] == 'SharedBase.dll!g_fEpsilon'
        check('Engine.dll', at, code, 'Load shared epsilon via checked import')
    check('SharedBase.dll', 0xcc06c, 'acc52737', 'Initial g_fEpsilon = f32 1e-5')
    check('SharedBase.dll', 0x2dc60,
          '0f28c10f28d9f30f59010f28d1f30f595104f30f11010f28c1f30f594108f30f115104'
          'f30f1141080f28c3f30f594110f30f59490cf30f595914f30f114110f30f11490cf30f115914c3',
          'Scale(float) multiplies all six coordinates directly without recentering')

    # Pure arithmetic in a separate Python process, with the game mod-loader proxy excluded.
    system_version = c.WinDLL(str(Path(os.environ['WINDIR']) / 'System32/version.dll'))
    shared = c.WinDLL(str(binary / 'SharedBase.dll'), winmode=0x1100)
    epsilon = c.c_float.in_dll(shared, 'g_fEpsilon').value
    assert struct.pack('<f', epsilon).hex() == 'acc52737'
    sqrt = shared.g_sqrtf
    sqrt.restype, sqrt.argtypes = c.c_float, [c.c_float]
    absolute = shared.g_fabsf
    absolute.restype, absolute.argtypes = c.c_float, [c.c_float]
    scale_box = getattr(shared, '?Scale@bCBox@@QEAAXM@Z')
    scale_box.restype, scale_box.argtypes = None, [c.c_void_p, c.c_float]
    f32 = lambda v: c.c_float(v).value
    bits = lambda v: struct.unpack('<I', struct.pack('<f', v))[0]
    axes = [[1., 0., 0.], [3., 4., 0.], [-3., -4., 0.], [0.5, 0., 0.], [0., 0., 0.],
            [0., 1., 0.], [1., 1., 1.], [1e-20, 0., 0.]]
    axes += [[struct.unpack('<f', struct.pack('<I', b))[0], 0., 0.]
             for b in (0x3f800029, 0x3f80002a, 0x3f7fffad, 0x3f7fffac)]
    cases = []
    for axis in axes:
        x, y, z = map(f32, axis)
        squared = f32(f32(f32(x*x) + f32(y*y)) + f32(z*z))
        factor = 1. if absolute(f32(squared - 1.)) < epsilon else sqrt(squared)
        box = (c.c_float * 6)(-9., -8., -7., 5., 6., 7.)
        scale_box(box, factor)
        cases.append(dict(axis_bits=list(map(bits, (x, y, z))), scale_bits=bits(factor),
                          box_bits=list(map(bits, box))))
    result = dict(module_sha256=hashes, vtable=dict(rva=hex(vt), slot='0x240', target='0x652b00'),
                  sites=sites, cases=cases,
                  scope='Attached-owner callback byte evidence and isolated pure SharedBase arithmetic. '
                        'No native Engine callback invocation, live game, cooking, template-context '
                        'assumption, file changes or structural operation authorization.')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print('Collider context:', len(sites), 'native sites;', len(cases), 'arithmetic cases')


if __name__ == '__main__':
    main()
