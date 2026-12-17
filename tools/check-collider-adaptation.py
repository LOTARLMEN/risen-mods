"""Pin collider copy/adaptation gates and probe isolated SharedBase AABB arithmetic."""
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
    binary = args.game.resolve() / 'bin'
    hashes = {'Engine.dll': '89ff6dcc07053e876948b02faa3a098fc66b9443d7e0c7e5525ecaa7a7b07c76',
              'SharedBase.dll': 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'}
    modules = {name: PE(str(binary / name)) for name in hashes}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[name], name
    engine = modules['Engine.dll']
    sites, footprints, vtables = [], [], []

    def check(at, code, meaning, module='Engine.dll'):
        pe = modules[module]
        expected = bytes.fromhex(code)
        actual = pe.d[pe.off(at):pe.off(at) + len(expected)]
        assert actual == expected, (hex(at), meaning, actual.hex())
        sites.append(dict(module=module, rva=hex(at), bytes=code, meaning=meaning))

    def direct(at, target, meaning):
        check(at, 'e8', meaning)
        assert at + 5 + struct.unpack_from('<i', engine.d, engine.off(at + 1))[0] == target
        sites[-1]['target'] = hex(target)

    def imported(at, fragment, meaning):
        check(at, 'ff15', meaning)
        target = at + 6 + struct.unpack_from('<i', engine.d, engine.off(at + 2))[0]
        assert fragment in engine.iat[target], (hex(at), engine.iat[target])
        sites[-1]['import'] = engine.iat[target]

    for at, size, sha in [
        (0x651f70, 535, 'ad5e721092baa004f37d02aca226ff0cd088c5aed2105c4dbe07c96225c35b25'),
        (0x5ee940, 500, 'a0e9e364925c2b014e0b897fb2a9fe08df5a672683ead679e4dde89ea07ada06'),
        (0x651290, 322, '44750239d7e77ffbc5113f76ff7efb608e0bad4b55f3d93e9133c8bd6549c1fa'),
        (0x5eba90, 575, 'fd94425719d85e5d9d5edf9f8035899963abf3a451fb93ade21b3aaa462750bd'),
        (0x5f1860, 230, '48bf3f5e7b6b53c011ae02dd2b6b3ac4d41fca5fca3d1c54d46065f81eaf69e0'),
    ]:
        assert hashlib.sha256(engine.d[engine.off(at):engine.off(at) + size]).hexdigest() == sha
        footprints.append(dict(rva=hex(at), size=size, sha256=sha))
    for cls, slot, target in [('eCCollisionShape_PS', 0x70, 0x651f70),
                              ('eCCollisionShape', 0x70, 0x5ee940),
                              ('eCDynamicEntity', 0x258, 0x69eed0)]:
        vt = next(r for r, n in engine.exports.items() if n == f'??_7{cls}@@6B@')
        assert struct.unpack_from('<Q', engine.d, engine.off(vt + slot))[0] - engine.base == target
        vtables.append(dict(class_name=cls, rva=hex(vt), slot=hex(slot), target=hex(target)))
    for at, code, meaning in [
        (0x651ff1, '488998a8000000', 'PS copy binds each cloned nested shape back to destination PS'),
        (0x6520e4, '896b50', 'PS callback appends cloned shapes using destination count'),
        (0x5eeafd, '0fb7476a6689436a', 'Mesh shape copy retains resource index'),
        (0x5eeb13, '48c783a800000000000000', 'Nested copy clears source-PS backpointer'),
        (0x5eeb20, 'c6436800', 'Nested copy clears cache-in flag'),
        (0x6512d8, '8b6b4885ed', 'Tree-boundary adaptation tests authored mode'),
        (0x6512e3, '807b5301', 'Disabled shape bypasses boundary adaptation'),
        (0x6512ed, '4883bb8800000000', 'Live proprietary shape required'),
        (0x651303, '83fd01', 'Mode1 uses owner local-node box; other nonzero modes use tree box'),
        (0x65130e, 'ff9258020000', 'Local-node box virtual dispatch'),
        (0x651324, '488d90a0000000', 'Other-mode source is world tree box'),
        (0x65135b, 'f30f104b64', 'Runtime AdaptScale is an explicit input, not a serialized default'),
        (0x5f1878, '4883b98802000000', 'State buffer requires native object'),
        (0x5f18a5, '80b8cb00000000', 'Application state selects queued versus locked immediate update'),
        (0x5f18e8, '488d8ba0020000', 'Queue marks pending buffered work'),
        (0x5ebaa2, '488bfa', 'SetByLocalAABB consumes caller-supplied box'),
        (0x5eba9a, '4883b98800000000', 'Setter needs a live shape pointer'),
        (0x5ebb21, 'ff90d8000000', 'First native shape-type probe uses type1'),
        (0x5ebb35, 'ff15ad922100', 'Sphere path calls GetMaxExtend before quarter scaling'),
        (0x5ebb3b, 'f30f5905a55a4000', 'Sphere max-extend multiplied by quarter'),
        (0x5ebb4d, 'ff9338010000', 'Sphere radius setter argument'),
        (0x5ebb67, 'ff90d8000000', 'Second native type probe uses type2'),
        (0x5ebb98, 'f30f59c2f30f59caf30f59c7f30f59cf', 'Box X/Z separate quarter and cm-to-metre multiplications'),
        (0x5ebbcc, 'ff9038010000', 'Box dimensions setter argument'),
        (0x5ebbe6, 'ff90d8000000', 'Third native type probe uses type3'),
        (0x5ebc10, '0f2fc87703', 'Capsule radius chooses Z only when strictly greater than X'),
        (0x5ebc2a, 'ff9040010000', 'Capsule radius setter precedes height calculation'),
        (0x5ebc4c, 'ff9048010000', 'First live capsule radius readback'),
        (0x5ebc66, '0f2fce7731', 'Capsule cylinder height clamps to minimum0.001 metres'),
        (0x5ebc87, 'ff9048010000', 'Nonclamped height repeats live radius readback'),
        (0x5ebca2, 'ff9050010000', 'Capsule height setter argument'),
        (0x9f156c, '0ad7233c', 'Centimetres-to-metres float literal'),
        (0x9f15e8, '0000803e', 'Native quarter multiplier, not one half'),
        (0x9f16f8, '00000040', 'Twice live capsule radius'),
        (0x9f1554, '6f12833a', 'Minimum capsule height float literal'),
    ]:
        check(at, code, meaning)
    for at, target, meaning in [
        (0x5ee959, 0x5eac60, 'Nested copy destroys destination runtime shape state'),
        (0x65138d, 0x5f1860, 'Tree-boundary callback submits buffer adaptation'),
        (0x5f1926, 0x5eba90, 'Locked immediate update calls live setter'),
    ]:
        direct(at, target, meaning)
    for at, fragment, meaning in [
        (0x651fdd, 'Clone@bCAccessorPropertyObject', 'PS copy clones each nested shape accessor'),
        (0x5eeaf7, 'bCString', 'Mesh copy copies resource name, without proving load success'),
        (0x5eeb0d, 'SetBox@bCBox', 'Nested copy retains stored outer box'),
        (0x651347, 'GetInverted@bCMatrix', 'Tree source transformed by inverse owner world matrix'),
        (0x651355, 'Transform@bCBox', 'World tree box converted to local box'),
        (0x65136c, 'Scale@bCBox', 'Optional AdaptScale scales all coordinates about origin'),
        (0x5f1892, 'IsValid@bCBox', 'Buffered adaptation checks input validity'),
        (0x5ebad1, 'GetCenter@bCBox', 'Live center computed max+min then half'),
        (0x5ebaea, 'GetScaled@bCVector', 'Center converted to metres'),
        (0x5ebb35, 'GetMaxExtend@bCBox', 'Sphere max axis uses native half extent'),
    ]:
        imported(at, fragment, meaning)
    check(0xd5338, '0000003f', 'SharedBase half literal for GetCenter/GetMaxExtend', 'SharedBase.dll')
    check(0xd52f0, 'acc52737', 'GetMaxExtend fixed minimum1e-5 extent literal', 'SharedBase.dll')

    # Isolated pure SharedBase calls only; no Engine load, NxShape or game process calls.
    system_version = c.WinDLL(str(Path(os.environ['WINDIR']) / 'System32/version.dll'))
    shared = c.WinDLL(str(binary / 'SharedBase.dll'), winmode=0x1100)
    center = getattr(shared, '?GetCenter@bCBox@@QEBAXAEAVbCVector@@@Z')
    center.argtypes, center.restype = [c.c_void_p, c.c_void_p], None
    scaled = getattr(shared, '?GetScaled@bCVector@@QEBA?AV1@M@Z')
    scaled.argtypes, scaled.restype = [c.c_void_p, c.c_void_p, c.c_float], c.c_void_p
    max_extend = getattr(shared, '?GetMaxExtend@bCBox@@QEBAMXZ')
    max_extend.argtypes, max_extend.restype = [c.c_void_p], c.c_float
    f32 = lambda x: c.c_float(x).value
    bits = lambda x: struct.unpack('<I', struct.pack('<f', x))[0]
    cm = f32(0.01)
    boxes = [[10.,20.,30.,110.,420.,230.], [0.]*6, [-0.]*6,
             [-17.25,-250.125,0.125,23.75,1000.875,0.5],
             [-1e-20,-2e-20,-3e-20,1e-20,2e-20,3e-20],
             [1e10,2e10,-3e10,1e10+4096.,2e10+8192.,-3e10+16384.]]
    maximum = struct.unpack('<f', bytes.fromhex('ffff7f7f'))[0]
    boxes += [[maximum]*6, [-maximum,0.,0.,maximum,1.,1.]]
    cases = []
    for at, raw in enumerate(boxes):
        b = (c.c_float * 6)(*raw)
        center_cm, center_m = (c.c_float * 3)(), (c.c_float * 3)()
        center(b, center_cm)
        scaled(center_cm, center_m, cm)
        ext = [f32(b[k+3]-b[k]) for k in range(3)]
        q = lambda v: f32(f32(v * 0.25) * cm)
        options = [(3,None),(5,None),(4,None),(4,0.),(4,0.1),(4,0.5)] if at < 6 else [(3,None)]
        for kind, readback in options:
            readback = None if readback is None else f32(readback)
            finite = all(map(math.isfinite, [*center_m, *ext]))
            params = None
            if finite:
                if kind == 3:
                    params = list(map(q, ext))
                elif kind == 5:
                    params = [q(max_extend(b))]
                else:
                    params = [q(ext[2] if ext[2] > ext[0] else ext[0])]
                    if readback is not None:
                        params.append(max(f32(0.001), f32(q(ext[1]) - f32(readback * 2.))))
            cases.append(dict(box_bits=list(map(bits,b)),kind=kind,
                              readback_bits=None if readback is None else bits(readback),
                              center_bits=list(map(bits,center_m)) if finite else None,
                              parameter_bits=list(map(bits,params)) if params is not None else None))
    result = dict(module_sha256=hashes, sites=sites, footprints=footprints, vtables=vtables,
                  cases=cases, scope='Static copy/backpointer/cache-reset and runtime AABB/buffer gates, '
                  'with isolated pure SharedBase center/scale/max-extend calls. Engine scalar operations '
                  'are explicit f32 reference arithmetic; capsule getter values are supplied hypotheses. '
                  'No live setter, actor/resource/cooking execution, stored-box repair or structural policy.')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print('Collider adaptation:', len(sites), 'native sites;', len(cases), 'arithmetic cases')


if __name__ == '__main__':
    main()
