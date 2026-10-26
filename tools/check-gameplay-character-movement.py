"""Read-only Rev.2045 CharacterMovement wire, registration and lifecycle checks."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct

# Native registration order, verified against the constructor and exported field accessors.
OFFSETS = {
    'DoHeightCorrection': 0x20, 'FallVelocity': 0x24, 'IsQuadruped': 0x28,
    'QuadrupedSlopeInertia': 0x2c, 'StepHeight': 0x30, 'FallDownMinGroundDist': 0x34,
    'ForwardSpeedMax': 0x38, 'StrafeSpeedMax': 0x3c, 'BackwardSpeedMax': 0x40,
    'TurnSpeedMax': 0x44, 'TurnSpeedModifier': 0x48, 'MoveAcceleration': 0x4c,
    'MoveDecceleration': 0x50, 'TurnAcceleration': 0x54, 'TurnDecceleration': 0x58,
    'SlowModifier': 0x5c, 'FastModifier': 0x60, 'SneakModifier': 0x64,
    'LevitationModifier': 0x68, 'SteepGroundAngleMin': 0x6c, 'SteepGroundAngleMax': 0x70,
    'WalkDownSpeedScale': 0x74, 'SensorAdvanceDuration': 0x80,
    'SensorAffectsDirection': 0x78, 'SensorMinSlideAngle': 0x7c, 'SensorInertia': 0x84,
    'GroundSlopeTransInertia': 0x88, 'ForceGroundAlignment': 0x8c,
    'FallSteerScaleFactor': 0x90, 'FallXZDecceleration': 0x94,
    'FallXZDeccelerationWarmUpTime': 0x98, 'DontStopFallAngleMin': 0x9c,
    'WaterWadeDepth': 0xa0, 'WaterDeathDepth': 0xa4, 'CanBePushedWhileIdle': 0xa8,
    'LastFallVelocity': 0xac, 'TreatWaterAsSolid': 0xb0, 'ClimbHeightMin': 0xb4,
    'ClimbHeightLow': 0xb8, 'ClimbHeightMid': 0xbc, 'ClimbHeightHigh': 0xc0,
    'ClimbFrontDepth1': 0xc4, 'ClimbFrontDepth2': 0xc8, 'ClimbFrontDepth3': 0xcc,
    'ClimbTargetGroundAngleMax': 0xd0, 'ClimbFlightGravity': 0xd4,
    'ClimbFlightForwardTime': 0xd8, 'JumpHeight': 0xdc, 'JumpFrontSpeedFactor': 0xe0,
    'JumpFlightGravity': 0xe4, 'JumpTranslationCtrlFactor': 0xe8,
    'JumpRotationCtrlFactor': 0xec, 'SlideSpeed': 0xf0, 'LevitationFallVelo': 0xf4,
    'LevitationUpVelo': 0xf8, 'LevitationMaxUpwardMove': 0xfc,
    'DisableTranslation': 0x100, 'DisableRotation': 0x101,
}
BOOLS = {'DoHeightCorrection', 'IsQuadruped', 'SensorAffectsDirection',
         'ForceGroundAlignment', 'CanBePushedWhileIdle', 'TreatWaterAsSolid',
         'DisableTranslation', 'DisableRotation'}
RUNTIME_OFFSETS = {'ApplyGravity': 0x21, 'LastClimbTestReport': 0x308}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    PE = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    catalog = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    saved = json.loads((root / 'rust/risen-formats/data/savegame-sets-rev2045.json').read_text())
    hashes = {name: catalog['module_sha256'][name] for name in ('Game.dll', 'Engine.dll')}
    hashes['SharedBase.dll'] = 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'
    modules = {name: PE(str(args.game / 'bin' / name)) for name in hashes}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[name], name
    game, engine, shared = [modules[name] for name in hashes]

    def raw(pe, rva, n):
        return pe.d[pe.off(rva):pe.off(rva) + n]

    def check(pe, rva, code):
        assert raw(pe, rva, len(bytes.fromhex(code))) == bytes.fromhex(code), hex(rva)

    def imported(pe, rva, opcode, symbol):
        check(pe, rva, opcode)
        target = rva + 6 + struct.unpack('<i', raw(pe, rva + 2, 4))[0]
        assert pe.iat[target] == symbol, pe.iat[target]

    # Complete u16-only wire readers/writers; OnRead does not interpret the wire version.
    for rva, prefix, symbol in [
        (0x8db150, '4883ec28488bcaba4f000000', 'SharedBase.dll!??6bCOStream@@QEAAAEAV0@G@Z'),
        (0x8db170, '4883ec28488bca488d542440', 'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEAG@Z'),
    ]:
        check(game, rva, prefix)
        imported(game, rva + 12, 'ff15', symbol)
        check(game, rva + 18, 'b0014883c428c3')
    check(game, 0x8db190, 'b815000000c3')
    check(game, 0x8db1b0, 'b84f000000c3')
    assert game.exports[0xf347b8] == '??_7gCCharacterMovement_PS@@6B@'
    slots = {8: 0x8db1b0, 0x48: 0x8db170, 0x50: 0x8db150, 0xe8: 0x8db190,
             0xa8: 0x78279b, 0x160: 0x782021, 0x168: 0x782027, 0x170: 0x78202d,
             0x1f0: 0x8e61e0, 0x278: 0x8e6070}
    for slot, target in slots.items():
        assert struct.unpack('<Q', raw(game, 0xf347b8 + slot, 8))[0] == game.base + target
    for rva, symbol in [
        (0x78279b, 'SharedBase.dll!?HandleDeprecatedProperty@bCObjectBase@@UEAA_NAEBVbCString@@0AEAVbCIStream@@@Z'),
        (0x782021, 'Engine.dll!?ReadSaveGame@eCEntityPropertySet@@UEAA?AW4bEResult@@AEAVbCIStream@@@Z'),
        (0x782027, 'Engine.dll!?WriteSaveGame@eCEntityPropertySet@@UEAA?AW4bEResult@@AEAVbCOStream@@@Z'),
        (0x78202d, 'Engine.dll!?GetSaveGameRelevance@eCEntityPropertySet@@UEBA?AW4eEPSSaveGameRelevance@1@XZ'),
    ]:
        imported(game, rva, 'ff25', symbol)
    check(engine, 0x6b03b0, '33c0c3')
    check(shared, 0x7d290, '32c0c3')
    assert not any(p['class_name'] == 'gCCharacterMovement_PS' for p in saved['profiles'])
    assert not any(b'AniVelocityInertia\0' in pe.d for pe in modules.values())
    # OnPostRead delegates to the base and then resets runtime state, not authored fields.
    check(game, 0x8e6270, '40534883ec20488bd9')
    imported(game, 0x8e6279, 'ff15', 'Engine.dll!?OnPostRead@eCEntityPropertySet@@UEAAXXZ')
    check(game, 0x8e627f, '488bcb4883c4205be9')
    assert 0x8e628c + struct.unpack('<i', raw(game, 0x8e6288, 4))[0] == 0x8db4f0
    cached_peers = {0x8e9cdc: 'ba0d000000', 0x8e9cee: '488983e0010000',
                    0x8e9d0b: 'ba0e000000', 0x8e9d1d: '488983e8010000',
                    0x8e9d3a: 'ba1e000000', 0x8e9d4c: '488983f0010000'}
    for rva, code in cached_peers.items():
        check(game, rva, code)
    types = {c['class_name']: c['type_id'] for c in catalog['classes']}
    assert [types[n] for n in ('eCRigidBody_PS', 'eCCollisionShape_PS', 'gCNPC_PS', 'gCCharacterMovement_PS', 'gCScriptRoutine_PS')] == [13,14,30,21,36]

    exports = (root / 'notes/exports/Game.txt').read_text(encoding='utf-8-sig')
    rows = re.findall(r'^([0-9a-f]+)\t(\?Access([^@]+)@gCCharacterMovement_PS@@[^\t]+)\t', exports, re.M)
    assert {name for _, _, name in rows} == set(OFFSETS) | set(RUNTIME_OFFSETS) | {'SensorPosition'}
    accessors = []
    for address, symbol, name in rows:
        rva = int(address, 16)
        assert symbol.encode() + b'\0' in game.d
        if name == 'SensorPosition':
            check(game, rva, '40534883ec20')
            continue  # Complex runtime accessor, not a serialized field or a reviewed pure offset.
        offset = OFFSETS.get(name, RUNTIME_OFFSETS.get(name))
        code = b'\x48\x8d\x41' + bytes([offset]) if offset < 128 else b'\x48\x8d\x81' + struct.pack('<I', offset)
        assert raw(game, rva, len(code) + 1) == code + b'\xc3', name
        if name in OFFSETS:
            assert ('AEA_N' in symbol) == (name in BOOLS), name
        accessors.append(dict(field=name, rva=hex(rva), offset=hex(offset), serialized=name in OFFSETS))

    # Main constructor: 39 inline registrations and 19 registrations through typed helpers.
    begin, end = 0x8f0390, 0x8f2eef
    code = raw(game, begin, end - begin)
    names = []
    for match in re.finditer(rb'\x48\x8d\x15(.{4})', code, re.S):
        rva = begin + match.start()
        target = rva + 7 + struct.unpack('<i', match[1])[0]
        offset = game.off(target)
        if offset is not None:
            name = game.cstr(offset)
            if name in OFFSETS:
                names.append((rva, name, target))
    assert [name for _, name, _ in names] == list(OFFSETS)
    registrations = []
    for i, (rva, name, string_rva) in enumerate(names):
        block_end = names[i + 1][0] if i + 1 < len(names) else end
        block = raw(game, rva, block_end - rva)
        stores = list(re.finditer(rb'\xc7\x05(.{4})(.{4})', block, re.S))
        ty = 'bool' if name in BOOLS else 'float'
        if stores:
            assert len(stores) == 1, name
            m = stores[0]
            store = rva + m.start()
            assert struct.unpack('<I', m[2])[0] == OFFSETS[name], name
            metadata = store + 10 + struct.unpack('<i', m[1])[0] - 0x38
            vtable = 0xf344e8 if name in BOOLS else 0xf345a8
            assert b'\x48\x8d\x86' + struct.pack('<I', vtable) in block, name
            method = 'inline'
        else:
            matches = list(re.finditer(rb'\xba(.{4})\x48\x8d\x0d(.{4})\xe8(.{4})', block, re.S))
            assert len(matches) == 1, name
            m = matches[0]
            store = rva + m.start()
            assert struct.unpack('<I', m[1])[0] == OFFSETS[name], name
            metadata = store + 12 + struct.unpack('<i', m[2])[0]
            target = store + 17 + struct.unpack('<i', m[3])[0]
            assert target == (0x6b4e40 if name in BOOLS else 0x6b5750), name
            method = hex(target)
        registrations.append(dict(field=name, type=ty, offset=hex(OFFSETS[name]),
                                  name_rva=hex(string_rva), site=hex(store), metadata=hex(metadata), method=method))
    assert sum(r['method'] == 'inline' for r in registrations) == 39
    for store, call1, call2 in [(0x6b57c8, 0x6b57bb, 0x6b57e9), (0x6b4eb8, 0x6b4eab, 0x6b4ed9)]:
        check(game, store, '897338')  # Helper writes its input field offset to property metadata.
        for call in (call1, call2):
            imported(game, call, 'ff15', 'SharedBase.dll!?RegisterPropertyTemplate@bCPropertyObjectTypeBase@@QEAA_NPEBVbCPropertyTypeBase@@@Z')

    # Correct the old NPC note: IsDown/IsDead ask for ScriptRoutine, not CharacterMovement.
    check(game, 0x966590, 'b824000000c3')
    check(game, 0x94ac75, 'ba24000000')
    check(game, 0x94f845, 'ba24000000')
    report = dict(module_sha256=hashes, class_version=79, type_id=21, save_relevance=0,
                  slots={hex(k): hex(v) for k, v in slots.items()}, accessors=accessors,
                  registrations=registrations,
                  cached_peers={'0x1e0': 'eCRigidBody_PS/type13', '0x1e8': 'eCCollisionShape_PS/type14', '0x1f0': 'gCNPC_PS/type30'},
                  runtime_only=['ApplyGravity', 'SensorPosition', 'LastClimbTestReport'],
                  legacy='AniVelocityInertia absent from reviewed native modules; base deprecated handler returns false',
                  npc_is_down_dead='type0x24 is ScriptRoutine; CharacterMovement is type0x15',
                  summary='CharacterMovement v79/type21/relevance0/u16-only; 58 registrations, 60 simple accessors, 10 vtable slots')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n')
    print(report['summary'])


if __name__ == '__main__':
    main()
