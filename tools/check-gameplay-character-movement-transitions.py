"""Read-only Movement construction/default evidence; does not enable transitions."""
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
    root = Path(__file__).resolve().parent.parent
    PE = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    catalog = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    hashes = {name: catalog['module_sha256'][name] for name in ('Game.dll', 'Engine.dll')}
    hashes['SharedBase.dll'] = 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'
    modules = {name: PE(str(args.game / 'bin' / name)) for name in hashes}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[name], name

    checked = {}

    def raw(name, rva, n):
        pe = modules[name]
        return pe.d[pe.off(rva):pe.off(rva) + n]

    def check(name, rva, code):
        assert raw(name, rva, len(bytes.fromhex(code))) == bytes.fromhex(code), f'{name}+{rva:x}'
        checked.setdefault(name, {})[hex(rva)] = code

    def direct(name, rva, target):
        check(name, rva, 'e8')
        assert rva + 5 + struct.unpack('<i', raw(name, rva + 1, 4))[0] == target

    def imported(name, rva, opcode, symbol):
        check(name, rva, opcode)
        iat = rva + 6 + struct.unpack('<i', raw(name, rva + 2, 4))[0]
        assert modules[name].iat[iat] == symbol

    game = modules['Game.dll']
    slots = {0x28: 0x782747, 0x98: 0x7826e7, 0xa0: 0x8db220, 0xa8: 0x78279b}
    for slot, target in slots.items():
        assert struct.unpack('<Q', raw('Game.dll', 0xf347b8 + slot, 8))[0] == game.base + target
    for rva, symbol in [
        (0x782747, '?Read@bCObjectBase@@UEAA?AW4bEDoNotOverwriteMethod@@AEAVbCIStream@@@Z'),
        (0x7826e7, '?BindPOType@bCObjectBase@@UEAA?AW4bEResult@@XZ'),
        (0x78279b, '?HandleDeprecatedProperty@bCObjectBase@@UEAA_NAEBVbCString@@0AEAVbCIStream@@@Z'),
    ]:
        imported('Game.dll', rva, 'ff25', 'SharedBase.dll!' + symbol)
    check('SharedBase.dll', 0x7d290, '32c0c3')
    # New-object reader invokes the registered factory, then the object's Read slot.
    check('SharedBase.dll', 0xa714c, '488b43404885c07405ffd0488bf8488b07488bd6488bcfff5028')
    direct('Game.dll', 0x8f3369, 0x8dbe70)
    check('Game.dll', 0x8f3375, '488b03488bcbff9098000000')
    # BindPOType dispatches the concrete PostInitializeProperties after binding fields.
    check('SharedBase.dll', 0x7d232, '488b03488b90a0000000')
    check('SharedBase.dll', 0x7d243, '483bd0751e')
    check('SharedBase.dll', 0x7d266, '488bcbffd2ebdb')
    # Exact defaults for all three fields omitted by the observed historical lists.
    defaults = {}
    for name, rva, offset, bits in [
        ('LevitationModifier', 0x8db28e, 0x68, 0x3f400000),
        ('FallXZDecceleration', 0x8db30f, 0x94, 0xc4fa0000),
        ('FallXZDeccelerationWarmUpTime', 0x8db319, 0x98, 0x3e4ccccd),
    ]:
        instruction = (b'\xc7\x41' + bytes([offset]) if offset < 128 else
                       b'\xc7\x81' + struct.pack('<I', offset)) + struct.pack('<I', bits)
        check('Game.dll', rva, instruction.hex())
        defaults[name] = dict(type='float', raw_le=struct.pack('<I', bits).hex(),
                              value=struct.unpack('<f', struct.pack('<I', bits))[0], site=hex(rva))
    # Unregistered names (historical AniVelocityInertia): after a sequential-name miss,
    # ReadData resolves by name; a null property logs "Invalid property" and skips it.
    # Later properties keep resolving by name, so the skip shifts no other field.
    check('SharedBase.dll', 0x7bf77, '488b5d484584e4756b')
    direct('SharedBase.dll', 0x7bfab, 0xa3070)  # bCAccessorProperty::ResolveProperty
    check('SharedBase.dll', 0x7bfeb, '4885ff0f8484000000')  # null -> 0x7c078
    direct('SharedBase.dll', 0x7c0d8, 0xa8000)  # bCPropertyTypeBase::PropertyReadSkip
    # PropertyReadSkip: u16 version, u32 size; Movement's slot 0xa8 thunk reaches the base
    # handler (false), then exactly `size` payload bytes are read into a buffer and freed.
    check('SharedBase.dll', 0xa801d, '41b802000000')
    check('SharedBase.dll', 0xa8039, '41b804000000')
    check('SharedBase.dll', 0xa804d, '837c2440000f84c4000000')
    check('SharedBase.dll', 0xa8058, '488b074c8b90a8000000488d052752fdff4c3bd00f85bf000000')
    check('SharedBase.dll', 0xa80cc, '4c8b0b488bd0448b442440488bcb488bf841ff5108')
    check('SharedBase.dll', 0xa813d, '41ffd284c075d8e929ffffff')  # false -> 0xa8072 discard
    # Despite the name, CreateDependantPSets consists of three nullable cache lookups,
    # not construction. Pin the entire routine, including every branch and return.
    check('Game.dll', 0x8e9cc0,
          '40534883ec204883b9e001000000488bd97522488b01ff90f8000000ba0d000000488bc8'
          '4c8b0041ff9098010000488983e00100004883bbe8010000007525488b03488bcb'
          'ff90f8000000ba0e000000488bc84c8b0041ff9098010000488983e8010000'
          '4883bbf0010000007525488b03488bcbff90f8000000ba1e000000488bc84c8b00'
          '41ff9098010000488983f00100004883c4205bc3')
    report = dict(module_sha256=hashes, slots={hex(k): hex(v) for k, v in slots.items()},
                  missing_field_defaults=defaults, checked_bytes=checked,
                  construction='Factory -> constructor -> BindPOType -> concrete PostInitializeProperties, before ReadNewObject dispatches Read. These are initialized values, not new edit domains.',
                  presence='CreateDependantPSets only resolves existing RigidBody/CollisionShape/NPC through virtual GetPropertySet. Presence transitions still need actor lifecycle and composed-owner checks; see consumers report.',
                  historical='AniVelocityInertia is not a current registration or alias: ReadData resolves it to no property and PropertyReadSkip discards exactly its payload through the base deprecated handler. Load state equals the same list without it plus the native defaults; an explicit upgrade may drop it, no alias or value transfer.',
                  summary='Movement transitions: native factory/binding/default dispatch and three omitted-field defaults pinned; dependent peers are looked up, not constructed.')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n')
    print(report['summary'])


if __name__ == '__main__':
    main()
