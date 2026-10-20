"""Extract exact constant GetPropertySetType getters from installed Rev.2045 DLLs; read-only.
This is a native type catalogue, separate from the serialized repeated class version.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct


def constant(data):
    if data[:1] == b'\xb8' and data[5:6] == b'\xc3':
        return struct.unpack_from('<I', data, 1)[0], data[:6]
    if data[:3] in (b'\x33\xc0\xc3', b'\x31\xc0\xc3'):
        return 0, data[:3]
    return None


def generate(game, exports):
    pe_type = runpy.run_path(str(Path(__file__).with_name('pe_disasm.py')))['PE']
    classes, modules, unreadable = {}, {}, []
    for module in ('Engine', 'Game'):
        binary = game / 'bin' / f'{module}.dll'
        pe = pe_type(str(binary))
        modules[module + '.dll'] = hashlib.sha256(pe.d).hexdigest()
        for line in (exports / f'{module}.txt').read_text(encoding='utf-8-sig').splitlines():
            if '?AW4eEPropertySetType@@' not in line:
                continue
            match = re.match(r'([0-9a-fA-F]+)\t\?GetPropertySetType@([^@]+)@@', line)
            if not match:
                continue
            rva, name = int(match[1], 16), match[2]
            result = constant(pe.d[pe.off(rva):pe.off(rva)+16])
            if result is None:
                unreadable.append(dict(class_name=name, module=module+'.dll', rva=rva))
                continue
            type_id, expected = result
            if not 0 <= type_id < 65536:
                raise ValueError(f'unsupported type ID {name}: {type_id}')
            if name in classes:
                raise ValueError(f'duplicate class getter {name}')
            classes[name] = dict(class_name=name, type_id=type_id, module=module+'.dll', rva=rva,
                                 expected_bytes=expected.hex())
        # Verified inherited virtual getter: AddPropertySet invokes slot 0xe8 / 8 = 29.
        # Do not infer arbitrary class-name aliases; keep the concrete vtable as evidence.
        if module == 'Engine':
            source = (exports / 'Engine.txt').read_text(encoding='utf-8-sig')
            for name, base in [('eCCollisionShape_PS', 'eCCollisionShapeBase_PS'),
                               ('eCRigidBody_PS', 'eCRigidBodyBase_PS')]:
                match = re.search(rf'^([0-9a-fA-F]+)\t\?\?_7{re.escape(name)}@@6B@', source, re.M)
                if not match:
                    raise ValueError(f'no concrete vtable: {name}')
                vt = int(match[1], 16)
                getter = struct.unpack_from('<Q', pe.d, pe.off(vt) + 29*8)[0] - pe.base
                if getter != classes[base]['rva']:
                    raise ValueError(f'unexpected inherited type getter: {name}')
                classes[name] = dict(classes[base], class_name=name, vtable_rva=vt, vtable_slot=29)
    return json.dumps(dict(version=1, game='Steam Risen x64 Rev.2045', module_sha256=modules,
                           classes=[classes[k] for k in sorted(classes)], unreadable=unreadable), indent=2)+'\n'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--exports', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--check', action='store_true')
    args = parser.parse_args()
    result = generate(args.game, args.exports)
    if args.check:
        if args.out.read_text(encoding='utf-8') != result:
            raise SystemExit('native property-set catalogue differs; inspect DLL/export provenance')
    else:
        args.out.write_text(result, encoding='utf-8', newline='\n')
    snapshot = json.loads(result)
    print(f"{len(snapshot['classes'])} constant getters, {len(snapshot['unreadable'])} unreadable; snapshot {'matches' if args.check else 'written'}")


if __name__ == '__main__':
    main()
