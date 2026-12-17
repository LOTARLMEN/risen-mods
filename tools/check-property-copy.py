"""Pin Rev.2045 accessor/object copying; probe SharedBase with synthetic callbacks only."""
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
    root = Path(__file__).resolve().parents[1]
    PE = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    binary = args.game.resolve() / 'bin'
    hashes = {'Engine.dll': '89ff6dcc07053e876948b02faa3a098fc66b9443d7e0c7e5525ecaa7a7b07c76',
              'SharedBase.dll': 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'}
    modules = {name: PE(str(binary / name)) for name in hashes}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[name], name
    sites, footprints, vtables = [], [], []

    def check(module, at, code, meaning):
        pe, expected = modules[module], bytes.fromhex(code)
        assert pe.d[pe.off(at):pe.off(at) + len(expected)] == expected, (module, hex(at), meaning)
        sites.append(dict(module=module, rva=hex(at), bytes=code, meaning=meaning))

    def imported(at, name, meaning, jump=False):
        check('Engine.dll', at, 'ff25' if jump else 'ff15', meaning)
        pe = modules['Engine.dll']
        target = at + 6 + struct.unpack_from('<i', pe.d, pe.off(at + 2))[0]
        assert pe.iat[target] == name, (hex(at), pe.iat[target])
        sites[-1]['import'] = name

    for module, at, size, digest in [
        ('SharedBase.dll', 0x394c0, 261, '48d376ffc1d27b3b515bc84309a406db3aefd28e0cf0137303fed8a7f9f33674'),
        ('SharedBase.dll', 0x393c0, 116, '0446620ab036f819e42a85c6e86d5cfff79151d52c9228e313da0459708253e2'),
        ('SharedBase.dll', 0x7cf80, 482, '5d48abe469404ab20871ab37c9f06d4dd16edf94e74446537071904197222077'),
        ('SharedBase.dll', 0x7c2a0, 111, '270f4d2dbdf207755c6b18c02a57d7769a40be6e84bf741053987b6592513c0c'),
        ('SharedBase.dll', 0xa32c0, 238, 'b3da6670da356842096220ac5b991274c6deda42e28a10201d7175a1428cfc3f'),
        ('Engine.dll', 0x6b06d0, 123, 'b6385f16ec5dc3eb686b32d4128f5be82541a641005aa9919fb3b8d1a028a927'),
        ('Engine.dll', 0x651f70, 535, 'ad5e721092baa004f37d02aca226ff0cd088c5aed2105c4dbe07c96225c35b25'),
    ]:
        pe = modules[module]
        assert hashlib.sha256(pe.d[pe.off(at):pe.off(at) + size]).hexdigest() == digest
        footprints.append(dict(module=module, rva=hex(at), size=size, sha256=digest))
    for at, code, meaning in [
        (0x394d9, '4885c0', 'Accessor Clone requires a type descriptor'),
        (0x394e6, '4885d2', 'Accessor Clone requires an object pointer'),
        (0x394ef, '488b4840', 'Accessor Clone takes factory from type+0x40'),
        (0x39504, 'ffd1', 'Accessor Clone invokes the factory'),
        (0x39512, '488b074533c0488bcfff5068', 'Factory result immediately used for CopyFrom(false), without a null-result guard'),
        (0x395a8, '33f6488bc348893348897308', 'Absent type/object returns empty accessor'),
        (0x393e4, 'ff9080000000', 'Accessor CopyFrom retains source object'),
        (0x393f6, 'ff9088000000', 'Accessor CopyFrom releases previous object'),
        (0x3941a, '48895f08488b06', 'Accessor CopyFrom binds the source object pointer'),
        (0x3942b, '488907', 'Accessor CopyFrom binds the source type pointer'),
        (0x7cf9b, '440fb6486841f6d141f6c101', 'Type flag bit0 disables descriptor copy loop only'),
        (0x7d041, '400fb6c5340175080fb64124d0e824013c017516', 'Full copies all descriptors; patch-only copies flag bit1 descriptors'),
        (0x7d055, '488b014c8bc6488bd7ff5058', 'Copy descriptor virtual+0x58 with destination/source'),
        (0x7d11a, '4084ed', 'Class callback selected after descriptor copying'),
        (0x7d124, '4c8b4070', 'Full mode selects OnCopyFrom+0x70'),
        (0x7d131, '4c8b4078', 'Patch-only mode selects OnCopyPatchableOnly+0x78'),
        (0x7d13c, '4c3bc0750c', 'Exact base stubs skip virtual call; imported thunks need not compare equal'),
        (0x7d14d, '488bd6488bcf41ffd0b801000000', 'Class callback result ignored; wrapper returns enum1'),
        (0x7c2ae, '0fb65068f6d2f6c201', 'Object Clone checks type flag bit0 before factory'),
        (0x7c2ce, '488b48404885c97428ffd1', 'Object Clone handles absent factory'),
        (0x7c2dc, '4885c074204c8b084533c0488bd7488bc841ff5168', 'Object Clone handles null factory result and copies with false'),
        (0xa7fe0, '0fb64124d0e82401c3', 'Exported IsPatchable reads property flag bit1'),
        (0x7d170, 'b001c3', 'Base full callback is a true-return stub'),
        (0x7d180, 'b001c3', 'Base patch-only callback is a true-return stub'),
        (0xa32e0, '8b5710ffc2895710488b073b5010', 'Property iteration walks local indices'),
        (0xa3310, '488b074885c07406488b4018eb03488bc6', 'Property iteration follows parent descriptor+0x18'),
    ]:
        check('SharedBase.dll', at, code, meaning)
    for at, code, meaning in [
        (0x6af310, '41b001488bd7488bceff5068', 'PatchEntity existing unreferenced set uses CopyFrom(true)'),
        (0x6b06ff, '3c017527', 'PS Clone tests returned accessor presence'),
        (0x6b0714, 'ff9280000000', 'PS Clone retains object before temporary accessor destruction'),
        (0x6b04d0, 'b001c3', 'Inherited body full callback has no raw-state copy'),
        (0x5d0270, '488b0148ff6070', 'Mover patch-only callback delegates to full callback'),
        (0x651ff1, '488998a8000000', 'Full collider callback binds cloned shapes to destination'),
        (0x6520e4, '896b50', 'Full collider callback appends at destination count; generic wrapper does not reset it'),
    ]:
        check('Engine.dll', at, code, meaning)
    for at, name, meaning, jump in [
        (0x6b06ee, 'SharedBase.dll!?Clone@bCAccessorPropertyObject@@QEBA?AV1@XZ', 'PS Clone calls accessor Clone', False),
        (0x651fdd, 'SharedBase.dll!?Clone@bCAccessorPropertyObject@@QEBA?AV1@XZ', 'Full collider copy clones nested accessors', False),
        (0x2a8ace, 'SharedBase.dll!?CopyFrom@bCObjectBase@@UEAA?AW4bEDoNotOverwriteMethod@@AEBV1@_N@Z', 'Inherited CopyFrom thunk', True),
        (0x2a8b3a, 'SharedBase.dll!?OnCopyPatchableOnly@bCObjectBase@@MEAA_NAEBV1@@Z', 'Inherited patch-only no-op thunk', True),
    ]:
        imported(at, name, meaning, jump)
    pe = modules['Engine.dll']
    for cls, full, patch in [
        ('eCEntityPropertySet', 0x6b04d0, 0x2a8b3a),
        ('eCCollisionShape_PS', 0x651f70, 0x2a8b3a),
        ('eCCollisionShape', 0x5ee940, 0x2a8b3a),
        ('eCRigidBody_PS', 0x6b04d0, 0x2a8b3a),
        ('eCMover_PS', 0x5d0280, 0x5d0270),
    ]:
        vt = next(r for r, n in pe.exports.items() if n == f'??_7{cls}@@6B@')
        for slot, target in [(0x68, 0x2a8ace), (0x70, full), (0x78, patch)]:
            assert struct.unpack_from('<Q', pe.d, pe.off(vt + slot))[0] - pe.base == target
            vtables.append(dict(class_name=cls, rva=hex(vt), slot=hex(slot), target=hex(target)))
        if cls in ('eCEntityPropertySet', 'eCCollisionShape_PS', 'eCRigidBody_PS'):
            assert struct.unpack_from('<Q', pe.d, pe.off(vt + 0x188))[0] - pe.base == 0x6b06d0
            vtables.append(dict(class_name=cls, rva=hex(vt), slot='0x188', target='0x6b06d0'))
    cases = runpy.run_path(str(root / 'tools/probe-property-copy.py'))['probe'](binary)
    for name in modules:
        assert hashlib.sha256((binary / name).read_bytes()).hexdigest() == hashes[name]
    result = dict(module_sha256=hashes, sites=sites, footprints=footprints, vtables=vtables,
                  cases=cases, scope='Static generic accessor/object wrappers and bounded collider/body '
                  'dispatch. Isolated SharedBase calls use synthetic descriptors, objects, factories '
                  'and callbacks; property writes/reference counting are fixtures. No Engine load, '
                  'real class factory, registered setter, collider copy/adaptation/cooking/resource '
                  'execution, native loading reconstruction or new structural/save permission. '
                  'Accessor null-factory dereference is static evidence and never executed. '
                  'Descriptor callback internals and complete indirect CFG remain unreviewed.')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print('Property copy:', len(sites), 'pins;', len(vtables), 'slots;',
          len(footprints), 'code spans;', len(cases), 'isolated SharedBase cases')


if __name__ == '__main__':
    main()
