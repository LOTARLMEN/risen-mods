"""Pin direct template attachment and bounded instance-creation dependencies, Rev.2045."""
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
        data = bytes.fromhex(code)
        assert pe.d[pe.off(at):pe.off(at) + len(data)] == data, (hex(at), meaning)
        sites.append(dict(rva=hex(at), bytes=code, meaning=meaning))

    def direct(at, target, meaning):
        check(at, 'e8', meaning)
        assert at + 5 + struct.unpack_from('<i', pe.d, pe.off(at + 1))[0] == target
        sites[-1]['target'] = hex(target)

    def imported(at, name, meaning):
        check(at, 'ff15', meaning)
        target = at + 6 + struct.unpack_from('<i', pe.d, pe.off(at + 2))[0]
        assert pe.iat[target] == name, (hex(at), pe.iat[target])
        sites[-1]['import'] = name

    for cls, slot, target in [
        ('eCTemplateEntity', 0x188, 0x6a53a0), ('eCTemplateEntity', 0x198, 0x6a5220),
        ('eCEntityPropertySet', 0x190, 0x6b0760), ('eCCollisionShape_PS', 0x190, 0x6b0760),
        ('eCRigidBody_PS', 0x190, 0x6b0760), ('eCCollisionShape_PS', 0x240, 0x652b00),
        ('eCRigidBody_PS', 0x240, 0x658820),
    ]:
        vt = next(r for r, n in pe.exports.items() if n == f'??_7{cls}@@6B@')
        assert struct.unpack_from('<Q', pe.d, pe.off(vt + slot))[0] - pe.base == target
        vtables.append(dict(class_name=cls, rva=hex(vt), slot=hex(slot), target=hex(target)))
    for at, name in [(0xc04350, '.?AVeCTemplateEntity@@'), (0xc01450, '.?AVeCEntity@@')]:
        assert pe.cstr(pe.off(at + 16)) == name
        check(at + 16, (name.encode() + b'\0').hex(), 'SetEntity dynamic-cast type descriptor')
    for at, size, sha in [
        (0x6b0760, 104, '16c1e27bc04fd58301ac353d3b05fb3554db2029097c1d0eac0e52c910cfe684'),
        (0x652b00, 439, '70a98944e568f9d7addf728bc62c8dace5d8b193013ee9df571fd8359be0e630'),
        (0x658820, 120, 'ac13a57a6945dc4b26c3634cb23b50ecd2b244a74a130ca3bb86364808a2637a'),
        (0x6a48a0, 427, 'bfebb44aa92833213c94c991d959cd300a37da8c5167c173057490c355c5faa3'),
    ]:
        assert hashlib.sha256(pe.d[pe.off(at):pe.off(at) + size]).hexdigest() == sha
        footprints.append(dict(rva=hex(at), size=size, sha256=sha))
    for at, code, meaning in [
        (0x6b0778, '4c8d0dd13b5500', 'Cast destination eCTemplateEntity'),
        (0x6b0782, '4c8d05c70c5500', 'Cast source eCEntity'),
        (0x6b079a, '4180c8104488431848897b10', 'Template cast sets flag0x10 and attaches owner pointer'),
        (0x6b07b1, '4180e0ef4488431848897b10', 'Ordinary/null attachment clears template flag'),
        (0x6b0170, 'f64118107405488b4110c333c0c3', 'GetTemplateEntity uses only attachment flag/pointer'),
        (0x652b15, 'f6411810', 'Collider tests template flag before owner/HasVisual/scale'),
        (0x652b29, '0f8539010000', 'Template collider jumps directly to overrides-only loop'),
        (0x652c68, '33ff397b507e28', 'Overrides loop retains caller output when empty'),
        (0x652c79, '807a5201750d4883c26c', 'Only OverrideEntityAABB exactly1 merges outer box'),
        (0x65882a, 'f6411810', 'RigidBody tests direct template attachment'),
        (0x658834, '7512', 'Template body bypasses only HasVisual suppression'),
        (0x658848, '488b03488d0deeb63600', 'Exact ordinary body vtable branch'),
        (0x658857, '488b4b104885c97413', 'Body still uses attached template pointer'),
        (0x658863, 'ba0e000000ff9098010000', 'Template type14 lookup suppresses body origin'),
        (0x6a5242, '0fb64c0f0180f9ff', 'GetPropertySet uses type-index map with absent sentinel'),
        (0x6acc50, '49837d6000', 'ReadContent guards referenced-template pointer'),
        (0x6ad101, 'ff9088010000', 'Direct content installs sets through template SetPropertySets'),
        (0x6a5581, '4c8b8090010000', 'SetPropertySets resolves each PS SetEntity virtual slot'),
        (0x6a55ba, '80c910884f1848895f10', 'Inlined template attachment sets same flag/owner pointer'),
        (0x6a55c6, '80e1ef884f1848895f10', 'Inlined ordinary attachment clears same flag'),
        (0x6a48cd, 'ff90b8010000', 'CreateFromTemplate first dispatches patch with two true/false mode flags'),
        (0x6a48d3, '488b5b20', 'Creation separately visits template child list'),
        (0x6a56dc, '4584c0', 'OnPatch mode can bypass date equality'),
        (0x6a56f8, '483bd8', 'OnPatch compares instance/template native dates'),
        (0x6af0a7, '498b7e604885ff', 'PatchEntity tests reference-template pointer'),
        (0x6af0b4, '41837e4800', 'Reference-template delegation additionally needs empty local PS list'),
        (0x6af0f5, '4885c0', 'Resolved referenced template must exist'),
        (0x6af0fe, '4c3bf0', 'Native reference branch rejects immediate self-reference'),
    ]:
        check(at, code, meaning)
    for at, target, meaning in [
        (0x6b078b, 0x7d69a0, 'SetEntity dynamic cast'),
        (0x6a55ac, 0x7d69a0, 'SetPropertySets inlined dynamic cast'),
        (0x6a49e4, 0x69d3e0, 'Created child attaches separately'),
        (0x6a49fb, 0x6a48a0, 'Recursive child creation'),
        (0x6a571e, 0x6af050, 'Changed-date/mode dispatches native PatchEntity'),
        (0x6af0d0, 0x697b80, 'Reference-template lookup uses native template namespace2'),
        (0x6af114, 0x6af050, 'Referenced template patch delegates recursively'),
    ]:
        direct(at, target, meaning)
    imported(0x658876, 'SharedBase.dll!?Clear@bCBox@@QEAAXXZ', 'Unsuppressed body clears box to origin')
    result = dict(module_sha256={'Engine.dll': digest}, sites=sites, vtables=vtables,
                  footprints=footprints, scope='Static direct attachment/callback review with bounded '
                  'ReadContent/SetPropertySets/patch/creator dependency pins. No native callback, '
                  'load, patch or construction execution, exhaustive CFG/indirect-callee claim, '
                  'recursive graph reconstruction or structural authorization.')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print('Template context:', len(sites), 'sites;', len(vtables), 'vtable slots;', len(footprints), 'function spans')


if __name__ == '__main__':
    main()
