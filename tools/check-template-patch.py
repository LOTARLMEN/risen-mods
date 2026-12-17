"""Pin Rev.2045 template transfer/overlay and dynamic-owner boundary dependencies."""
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
    pe = PE(str(args.game / 'bin/Engine.dll'))
    digest = '89ff6dcc07053e876948b02faa3a098fc66b9443d7e0c7e5525ecaa7a7b07c76'
    assert hashlib.sha256(pe.d).hexdigest() == digest
    sites, vtables, footprints = [], [], []

    def check(at, code, meaning):
        expected = bytes.fromhex(code)
        actual = pe.d[pe.off(at):pe.off(at) + len(expected)]
        assert actual == expected, (hex(at), meaning, actual.hex())
        sites.append(dict(rva=hex(at), bytes=code, meaning=meaning))

    def direct(at, target, meaning, jump=False):
        check(at, 'e9' if jump else 'e8', meaning)
        assert at + 5 + struct.unpack_from('<i', pe.d, pe.off(at + 1))[0] == target
        sites[-1]['target'] = hex(target)

    def imported(at, name, meaning):
        check(at, 'ff15', meaning)
        target = at + 6 + struct.unpack_from('<i', pe.d, pe.off(at + 2))[0]
        assert pe.iat[target] == 'SharedBase.dll!' + name, (hex(at), pe.iat[target])
        sites[-1]['import'] = pe.iat[target]

    for cls, slot, target in [
        ('eCEntityPropertySet', 0x110, 0x6b02b0), ('eCEntityPropertySet', 0x120, 0x6b0670),
        ('eCEntityPropertySet', 0x188, 0x6b06d0), ('eCCollisionShape_PS', 0x110, 0x651040),
        ('eCCollisionShape_PS', 0x120, 0x6b0670), ('eCCollisionShape_PS', 0x188, 0x6b06d0),
        ('eCRigidBody_PS', 0x110, 0x6b02b0), ('eCRigidBody_PS', 0x120, 0x6b0670),
        ('eCRigidBody_PS', 0x188, 0x6b06d0), ('eCDynamicEntity', 0x168, 0x69f370),
        ('eCDynamicEntity', 0x1b0, 0x69f930), ('eCDynamicEntity', 0x1b8, 0x6a56b0),
        ('eCDynamicEntity', 0x1c0, 0x69e070), ('eCDynamicEntity', 0x130, 0x69e350),
        ('eCDynamicEntity', 0x240, 0x69eee0),
    ]:
        vt = next(r for r, n in pe.exports.items() if n == f'??_7{cls}@@6B@')
        assert struct.unpack_from('<Q', pe.d, pe.off(vt + slot))[0] - pe.base == target
        vtables.append(dict(class_name=cls, rva=hex(vt), slot=hex(slot), target=hex(target)))
    for at, size, sha in [
        (0x6af050, 1244, '5e3f861a8d0133df58fd79afd761028522188db84d5da0f90055981b45686f34'),
        (0x6a4770, 292, '4ab3425125bb247dc066856ec3f10457fc02aa737601b226540521eb7d1da62c'),
        (0x6a8820, 386, 'a8c88496098711c0d6cfe48383fd80160b4f7a779820fc09d508b73bc9966ae1'),
        (0x69f930, 530, '5f9ca2005c7707767d90efc0e73430b21bb900e363591d8bc648b275171879bd'),
    ]:
        assert hashlib.sha256(pe.d[pe.off(at):pe.off(at) + size]).hexdigest() == sha
        footprints.append(dict(rva=hex(at), size=size, sha256=sha))
    for at, code, meaning in [
        (0x6af0a7, '498b7e60', 'Early reference pointer check'),
        (0x6af0b4, '41837e4800', 'Only an empty local PS list takes early delegation'),
        (0x6af1e7, 'ff90e8000000', 'Transfer asks each source native type'),
        (0x6af1fd, '83f804', 'Type0 and type4 use separate class-name/accessor path'),
        (0x6af213, '4c8b8198010000', 'Other types lookup existing destination PS by native type'),
        (0x6af2c4, 'ff9010010000', 'Source IsReferencedByTemplate selects clone/replace branch'),
        (0x6af2ce, '4180fc01', 'Explicit mode also selects clone/replace branch'),
        (0x6af2d4, '4885f6', 'Unreferenced source checks existing destination'),
        (0x6af2df, 'ff9020010000', 'Absent destination requires source IsCopyable'),
        (0x6af2f2, 'ff9088010000', 'Missing unreferenced destination clones source'),
        (0x6af304, '41ff9080010000', 'Missing unreferenced clone added to owner'),
        (0x6af319, 'ff5068', 'Existing unreferenced destination invokes CopyFrom with flag1'),
        (0x6af327, 'ff9088010000', 'Referenced/mode-selected source clones before replacement'),
        (0x6af3b4, '4c8b8098010000', 'Second pass tests destination types against source'),
        (0x6af42b, 'ff90b0010000', 'Copy private owner data after transfer/removal passes'),
        (0x6af46e, '498b7e60', 'Late reference overlay check after owner copy'),
        (0x6af4b2, '4533c94533c0', 'Late overlay resets both patch modes to false'),
        (0x6af4ce, 'ff9068010000', 'No late overlay: assign creator through owner virtual'),
        (0x6af4da, 'ff90c0010000', 'After creator/overlay path, dispatch owner boundary rebuild'),
        (0x6af4e0, '48837b1000', 'Parent boundary propagation depends on attached parent'),
        (0x6af4ed, 'ff9030010000', 'Attached owner propagates parent bounds'),
        (0x6b02b0, 'b001c3', 'Base IsReferencedByTemplate returns true'),
        (0x651040, '807943000f94c0c3', 'Collider IsReferencedByTemplate is inverse IsUnique at+0x43'),
        (0x86350, '488d4143c3', 'Registered collider IsUnique accessor returns+0x43'),
        (0x6b0670, 'b001c3', 'Base IsCopyable returns true'),
        (0x69f370, '4881c1d0010000', 'Dynamic creator assignment uses entity proxy at+0x1d0'),
        (0x6a4820, '4180f801', 'Base private-copy mode gates extra owner flags'),
        (0x6a886a, '4080fe01', 'Geometry private-copy mode gates matrix/bounds transfer'),
        (0x69f97a, '4084f6', 'Dynamic-to-dynamic geometry/name copy gated by mode'),
        (0x69fa73, '4084f6', 'Template transform/name copy gated by mode'),
        (0x69fa7c, '488d9080000000', 'Template transform starts from authored position'),
        (0x69fa8e, '488d978c000000', 'Template quaternion modifies temporary translation matrix'),
        (0x69faab, 'ff9040020000', 'Template transform is applied through SetLocalMatrix'),
    ]:
        check(at, code, meaning)
    for at, target, meaning in [
        (0x6af114, 0x6af050, 'Empty alias delegates before transfer'),
        (0x6af336, 0x6a2790, 'Clone replaces destination property set'),
        (0x6af40d, 0x6a26d0, 'Remove destination type absent from source'),
        (0x6af4be, 0x6af050, 'Late overlay delegates after source transfer'),
        (0x6a8839, 0x6a4770, 'Geometry copy chains to base owner flags'),
    ]:
        direct(at, target, meaning)
    direct(0x69fb33, 0x6a8820, 'Dynamic copy chains to geometry/base copy', True)
    direct(0x69f377, 0x6b19f0, 'SetCreator stores through native entity proxy', True)
    for at, name, meaning in [
        (0x6b06ee, '?Clone@bCAccessorPropertyObject@@QEBA?AV1@XZ', 'PS Clone delegates to accessor clone'),
        (0x69f991, '??4bCMatrix@@QEAAAEAV0@AEBV0@@Z', 'Dynamic-copy local matrix'),
        (0x69f9a5, '?SetBox@bCBox@@QEAAXAEBV1@@Z', 'Dynamic-copy local node bounds'),
        (0x69f9b9, '?SetBox@bCBox@@QEAAXAEBV1@@Z', 'Dynamic-copy world node bounds'),
        (0x69fa88, '?SetToTranslation@bCMatrix@@QEAAXAEBVbCVector@@@Z', 'Template translation matrix construction'),
        (0x69fa9a, '?ModifyRotation@bCMatrix@@QEAAXAEBVbCQuaternion@@@Z', 'Template quaternion applies after translation'),
    ]:
        imported(at, name, meaning)
    result = dict(module_sha256={'Engine.dll': digest}, sites=sites, vtables=vtables,
                  footprints=footprints, scope='Static transfer/overlay/owner-copy and boundary-dispatch '
                  'review. Complete byte spans do not imply complete indirect-callee/runtime CFG review. '
                  'Accessor clone internals, class-specific CopyFrom/resource/cooking callbacks, '
                  'native template loading/selection and reconstruction remain unproven. '
                  'No Engine execution, patch simulation or new structural permission.')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print('Template patch:', len(sites), 'sites;', len(vtables), 'vtable slots;', len(footprints), 'code spans')


if __name__ == '__main__':
    main()
