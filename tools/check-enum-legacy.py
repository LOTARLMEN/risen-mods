"""Read-only Rev.2045 checks for the unresolved packed enum field survey.

This records missing identifiers and native deprecated-property handling. It does not
turn absent strings, renamed fields or observed numbers into selectable enum domains.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--survey', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    pe_type = runpy.run_path(str(Path(__file__).with_name('pe_disasm.py')))['PE']
    expected = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())['module_sha256']
    expected['SharedBase.dll'] = 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'
    modules = {name: pe_type(str(args.game / 'bin' / name)) for name in
               ['Engine.dll', 'Game.dll', 'SharedBase.dll', 'Script.dll', 'scripts/Script_Game.dll']}
    hashes = {name: hashlib.sha256(pe.d).hexdigest() for name, pe in modules.items()}
    for name, digest in expected.items():
        assert hashes[name] == digest, f'{name} differs from reviewed Rev.2045'
    survey = json.loads(args.survey.read_text(encoding='utf-8-sig'))
    assert survey['files'] == 3446
    assert len(survey['unresolved_values']) == 15
    assert sum(sum(v.values()) for v in survey['unresolved_values'].values()) == 719
    fields = []
    for field in survey['fields']:
        assert all(version >= 30 for version in field['properties_versions']), field
        pattern = rb'(?<![A-Za-z0-9_])' + re.escape(field['enum_type'].encode()) + rb'(?![A-Za-z0-9_])'
        found = [name for name, pe in modules.items() if re.search(pattern, pe.d)]
        assert not found, (field['enum_type'], found)
        fields.append(dict(enum_type=field['enum_type'], owner=f"{field['class']}.{field['property']}",
                           exact_identifier_in_modules=found))
    sites = {
        'SharedBase.dll': {
            0x7c063: '84c07411488b07',  # unequal declared type -> skip path
            0x7c0d8: 'e823bf0200',      # calls PropertyReadSkip
            0xa8058: '488b074c8b90a8000000488d052752fdff4c3bd00f85bf000000',
            0xa813d: '41ffd284c075d8',   # deprecated handler returning true consumes payload
            0x7d290: '32c0c3',         # base handler returns false
        },
        'Engine.dll': {
            0x595bd3: '488d15ee523300',  # DirectionalShadowType string
            0x595be7: '488b4730488d4f30488bd3ff5008',  # reads container at this+0x30
            0x83af0: '488d4130c3',     # ShadowCasterType accessor uses the same field
        },
    }
    for name, checks in sites.items():
        pe = modules[name]
        for rva, data in checks.items():
            raw = bytes.fromhex(data)
            assert pe.d[pe.off(rva):pe.off(rva) + len(raw)] == raw, (name, hex(rva))
    # The legacy focus set has neither its class name nor an export in the current native images.
    assert not any(b'gCFocus_PS' in pe.d for pe in modules.values())
    slots = []
    for name, cls, vtable, target in [
        ('Engine.dll', 'eCIlluminated_PS', 0x9a63e8, 0x595bc0),
        ('Engine.dll', 'eCParticle_PS', 0x9bbbd8, 0x2a8b46),
        ('Engine.dll', 'eCSpeedTree_PS', 0x9de920, 0x2a8b46),
        ('Game.dll', 'gCDialog_PS', 0xf33e50, 0x78279b),
        ('Game.dll', 'gCNPC_PS', 0xf453d0, 0x78279b),
        ('Game.dll', 'gCScriptRoutine_PS', 0xf4ed10, 0x78279b),
    ]:
        pe = modules[name]
        assert pe.exports[vtable] == f'??_7{cls}@@6B@'
        assert struct.unpack_from('<Q', pe.d, pe.off(vtable + 0xa8))[0] == pe.base + target
        if cls != 'eCIlluminated_PS':
            offset = pe.off(target)
            assert pe.d[offset:offset + 2] == b'\xff\x25'
            iat = target + 6 + struct.unpack_from('<i', pe.d, offset + 2)[0]
            assert pe.iat[iat] == 'SharedBase.dll!?HandleDeprecatedProperty@bCObjectBase@@UEAA_NAEBVbCString@@0AEAVbCIStream@@@Z'
        slots.append(dict(module=name, owner=cls, vtable=hex(vtable), slot='0xa8', target=hex(target)))
    # PE helper indexes by RVA and drops duplicate-RVA aliases: check exact export names in the image too.
    accessors = []
    for name, cls, prop, enum_type, rva in [
        ('Game.dll', 'gCNPC_PS', 'LastPlayerAR', 'gEReason', 0x4abd90),
        ('Game.dll', 'gCNPC_PS', 'LastPlayerCrime', 'gECrime', 0x4a7aa0),
        ('Game.dll', 'gCNPC_PS', 'LastFightAgainstPlayer', 'gEFight', 0x4a83c0),
        ('Engine.dll', 'eCIlluminated_PS', 'ShadowCasterType', 'eEShadowCasterType', 0x83af0),
    ]:
        symbol = f'?Access{prop}@{cls}@@QEAAAEAV?$bTPropertyContainer@W4{enum_type}@@@@XZ'
        pe = modules[name]
        assert symbol.encode() + b'\0' in pe.d
        exports = (root / 'notes/exports' / name.replace('.dll', '.txt')).read_text(encoding='utf-8-sig')
        assert f'{rva:08x}\t{symbol}\t' in exports
        accessors.append(dict(module=name, owner=f'{cls}.{prop}', enum_type=enum_type, rva=hex(rva)))
    report = dict(module_sha256=hashes, fields=fields, deprecated_handlers=slots,
                  current_accessors=accessors, checked_code_sites=sum(map(len, sites.values())),
                  files=survey['files'], unresolved_types=15, unresolved_values=719,
                  documents=len({p for f in survey['fields'] for p in f['documents']}),
                  conclusion='No complete old enum definitions established; keep raw, no default domains.')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(f"15 identifiers / 719 values / {report['documents']} documents; 6 vtable slots, 4 accessors, {report['checked_code_sites']} code sites checked")


if __name__ == '__main__':
    main()
