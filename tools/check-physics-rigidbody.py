"""Read-only Rev.2045 RigidBody project wire, inherited properties and save relevance."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct

FIELDS = dict(TotalMass=0x28, MassSpaceInertia=0x6c, StartVelocity=0x2c,
              StartAngularVelocity=0x38, StartForce=0x44, StartTorque=0x50,
              WakeUpCounter=0x5c, LinearDamping=0x60, AngularDamping=0x64,
              MaxAngularVelocity=0x68, CenterOfMass=0x78, CCDMotionTreshold=0x84,
              BodyFlag=0x88)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--game', type=Path, required=True)
    p.add_argument('--out', type=Path, required=True)
    args = p.parse_args()
    root = Path(__file__).resolve().parents[1]
    PE = runpy.run_path(str(root/'tools/pe_disasm.py'))['PE']
    pe = PE(str(args.game/'bin/Engine.dll'))
    catalogue = json.loads((root/'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    sha = hashlib.sha256(pe.d).hexdigest()
    assert sha == catalogue['module_sha256']['Engine.dll']
    rows = [(int(r, 16), s) for r, s in re.findall(
        r'^([0-9a-f]+)\t([^\t]+)\t',
        (root/'notes/exports/Engine.txt').read_text(encoding='utf-8-sig'), re.M)]
    sites = []
    def raw(rva, n):
        off = pe.off(rva)
        assert off is not None, hex(rva)
        return pe.d[off:off+n]
    def export(prefix):
        hits = [r for r, s in rows if s.startswith(prefix)]
        assert len(hits) == 1, (prefix, hits)
        return hits[0]
    def check(rva, code, meaning):
        assert raw(rva, len(bytes.fromhex(code))) == bytes.fromhex(code), (hex(rva), meaning)
        sites.append(dict(rva=hex(rva), bytes=code, meaning=meaning))
    def call(rva, symbol):
        check(rva, 'ff15', symbol)
        target = rva + 6 + struct.unpack('<i', raw(rva+2, 4))[0]
        assert pe.iat[target] == symbol, (hex(rva), pe.iat[target])
    vt = export('??_7eCRigidBody_PS@@6B@')
    assert vt == 0x9c3f40
    def slot(offset):
        return struct.unpack('<Q', raw(vt+offset, 8))[0] - pe.base
    for off, prefix in [(8, '?GetVersion@eCRigidBody_PS@@'),
                        (0x48, '?OnRead@eCRigidBody_PS@@'),
                        (0x50, '?OnWrite@eCRigidBody_PS@@'),
                        (0xe8, '?GetPropertySetType@eCRigidBodyBase_PS@@'),
                        (0x160, '?ReadSaveGame@eCEntityPropertySet@@'),
                        (0x168, '?WriteSaveGame@eCEntityPropertySet@@'),
                        (0x170, '?GetSaveGameRelevance@eCEntityPropertySet@@')]:
        assert slot(off) == export(prefix), (hex(off), prefix)
    check(slot(8), 'b841000000c3', 'RigidBody version 65')
    check(slot(0xe8), 'b80d000000c3', 'Inherited type 13')
    check(slot(0x170), '33c0c3', 'Inherited save relevance 0; no separate saved body payload')
    for name, off in FIELDS.items():
        code = f'488d41{off:02x}c3' if off < 128 else '488d81'+struct.pack('<I', off).hex()+'c3'
        check(export(f'?Access{name}@eCRigidBody_PS@@'), code, f'{name} +{off:#x}')
    check(export('?AccessPhysicsEnabled@eCRigidBodyBase_PS@@'), '488d4120c3', 'Inherited PhysicsEnabled +0x20')
    literals = []
    begin, end = 0x65aac0, 0x65bb1a
    for m in re.finditer(rb'\x48\x8d\x15(.{4})', raw(begin, end-begin), re.S):
        at = begin+m.start()+7+struct.unpack('<i', m[1])[0]
        text = raw(at, 100).split(b'\0')[0].decode('latin-1')
        if text in FIELDS:
            literals.append(text)
    assert literals == list(FIELDS), literals
    check(0x65c4e7, '488d15ea182b00', 'Base StaticConstructor names PhysicsEnabled')
    assert raw(0x90ddd8, 15) == b'PhysicsEnabled\0'
    for rva, code, meaning in [
        (0x657ed8, 'ba41000000', 'Project writer emits u16 65'),
        (0x657ee3, '0fb69798000000', 'Write bool +0x98'),
        (0x657ef3, '0fb6979a000000', 'Write bool +0x9a'),
        (0x657f03, '0fb6979b000000', 'Write bool +0x9b'),
        (0x657f13, '488d8f9c000000', 'Write vector +0x9c'),
        (0x657f23, '488d8fa8000000', 'Write vector +0xa8'),
        (0x657f3d, '488d97d000000041b81c000000', 'Write 28 raw bytes +0xd0'),
        (0x657f61, '488d97b400000041b81c000000', 'Write 28 raw bytes +0xb4'),
        (0x657f82, '0fb69799000000', 'Write final bool +0x99'),
        (0x657fe3, '6683f828', 'Read flags +0x98/+0x9a since version 40'),
        (0x65800e, '6683f829', 'Read flag +0x9b since version 41'),
        (0x658029, '6683f833', 'Read both vectors since version 51'),
        (0x658054, '6683f837', 'Read two 28-byte blocks since version 55'),
        (0x65805d, '488d97d000000041b81c000000', 'Read first raw block +0xd0'),
        (0x658073, '488d97b400000041b81c000000', 'Read second raw block +0xb4'),
        (0x65808b, '6683f841', 'Read final flag +0x99 since version 65'),
        (0x658bff, '889198000000', 'AI control bool is +0x98'),
        (0x658bd0, '0fb68199000000c3', 'UpdateEntityIfControlledByAI is +0x99'),
    ]:
        check(rva, code, meaning)
    for rva in [0x657eed, 0x657efd, 0x657f0d, 0x657f8c]:
        call(rva, 'SharedBase.dll!??6bCOStream@@QEAAAEAV0@_N@Z')
    for rva in [0x657ff3, 0x658003, 0x65801e, 0x65809b]:
        call(rva, 'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEA_N@Z')
    call(0x657edd, 'SharedBase.dll!??6bCOStream@@QEAAAEAV0@G@Z')
    call(0x657fd8, 'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEAG@Z')
    for rva in [0x657f1d, 0x657f2d]:
        call(rva, 'SharedBase.dll!??5bCVector@@QEBAAEAVbCOStream@@AEAV1@@Z')
    for rva in [0x658039, 0x658049]:
        call(rva, 'SharedBase.dll!??6bCVector@@QEAAAEAVbCIStream@@AEAV1@@Z')
    report = dict(module_sha256={'Engine.dll': sha}, type_id=13, version=65,
                  vtable_rva=vt, own_fields=FIELDS, inherited_fields={'PhysicsEnabled': 0x20},
                  project_payload='u16 65; bool +98/+9a/+9b; vector +9c/+a8; raw28 +d0/+b4; bool +99 = 86 bytes',
                  save_relevance=0, sites=sites,
                  scope='Read-only wire evidence. No edit domain, actor construction or runtime/save compatibility claim.')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2)+'\n', encoding='utf-8')
    print(f'RigidBody: type 13, v65, 13+1 registrations, {len(sites)} native sites')


if __name__ == '__main__':
    main()
