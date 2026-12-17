"""Resolve actual bridge exports and independently check the native spawn ABI/ownership."""
import pathlib
import re
import runpy
import struct

root = pathlib.Path(__file__).resolve().parent.parent
PE = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
modules = {n: PE(str(root.parent / 'bin' / f'{f}.dll')) for n, f in
           [('script', 'Script'), ('engine', 'Engine'), ('game', 'Game'), ('base', 'SharedBase')]}
source = (root / 'mods/live-verbs/main.cpp').read_text(encoding='utf-8')
def named_exports(pe):
    # Keep aliases: PE.exports maps by RVA and omits other names sharing the same implementation.
    off = pe.off(pe.dirs[0][0])
    _, _, count, _, names, ordinals = struct.unpack_from('<IIIIII', pe.d, off + 16)
    funcs = struct.unpack_from('<I', pe.d, off + 28)[0]
    result = {}
    for i in range(count):
        name_rva = struct.unpack_from('<I', pe.d, pe.off(names) + 4*i)[0]
        ordinal = struct.unpack_from('<H', pe.d, pe.off(ordinals) + 2*i)[0]
        result[pe.cstr(pe.off(name_rva))] = struct.unpack_from('<I', pe.d, pe.off(funcs) + 4*ordinal)[0]
    return result
names = {module: named_exports(pe) for module, pe in modules.items()}
count = 0
for module, symbol in re.findall(r'(?:(?:SPAWN|CLIMB|PHYSICS|RIGID)_)?API\(\w+,(\w+),"([^"]+)"\)', source):
    assert symbol in names[module], f'Missing {module}!{symbol}'
    count += 1

def function(module, prefix):
    pe = modules[module]
    hits = [r for n, r in names[module].items() if n.startswith(prefix)]
    assert len(hits) == 1, (prefix, hits)
    return pe, hits[0]

def code(pe, rva, size):
    off = pe.off(rva)
    assert off is not None
    return pe.d[off:off + size]

def call_import(pe, rva, symbol):
    assert code(pe, rva, 2) == b'\xff\x15'
    slot = rva + 6 + struct.unpack('<i', code(pe, rva + 2, 4))[0]
    assert pe.iat[slot].endswith('!' + symbol), pe.iat[slot]

pe, spawn = function('script', '?Spawn@Entity@@SA?AV1@VTemplate@@AEBVbCMatrix@@_N@Z')
assert code(pe, spawn + 0x19, 10) == bytes.fromhex('48 8b f9 45 0f b6 f9 48 8b ca')
for offset in (0x7e, 0xef):
    call_import(pe, spawn + offset, '??1eCTemplateEntityProxy@@QEAA@XZ')
call_import(pe, spawn + 0x94, '?CreateDynamicEntity@gCWorld@@QEAAPEAVeCDynamicEntity@@XZ')
call_import(pe, spawn + 0xa3, '?CreateFromTemplate@eCEntity@@QEAA_NAEBVeCTemplateEntity@@@Z')
pe, ctor = function('engine', '??0eCTemplateEntityProxy@@QEAA@XZ')
assert code(pe, ctor, 11) == bytes.fromhex('48 c7 01 00 00 00 00 48 8b c1 c3')
pe, dynamic = function('game', '?CreateDynamicEntity@gCWorld@@QEAAPEAVeCDynamicEntity@@XZ')
assert code(pe, dynamic + 0x1e, 4) == bytes.fromhex('80 7b 71 01')
pe, context = function('game', '?GetEntityContext@gCDynamicLayer@@QEBAAEBVeCEntityDynamicContext@@XZ')
assert code(pe, context, 5) == bytes.fromhex('48 8b 41 30 c3')
print(f'{count} live API exports found; native spawn argument ownership, proxy layout and world guard verified')

for module, symbol, offset, expected in (
    ('base', '??0bCString@@QEAA@PEBD@Z', 0, '4889742410574883ec20'),
    ('engine', '?Load@eCTemplateEntity@@SAPEAV1@AEBVbCString@@_N@Z', 0, '4055535657415441564157'),
    ('engine', '?GetID@eCTemplateEntity@@UEBAAEBVbCPropertyID@@XZ', 0x13, '488b81a00000004885c07416488b4010'),
    ('engine', '?SetEntity@eCTemplateEntityProxy@@QEAAXPEAVeCTemplateEntity@@@Z', 0, '48895c2408574883ec20488bda'),
):
    pe, rva = function(module, symbol)
    assert code(pe, rva + offset, len(expected) // 2) == bytes.fromhex(expected), symbol
assert names['engine']['??_7eCTemplateEntity@@6B@'] == 0x9d14d0
call_import(modules['script'], spawn + 0xe3, '?SetTemporary@eCEntity@@QEAAXXZ')
print('Compound fixture loader, root identity, proxy setter and temporary spawn branch verified')
for module, symbol, offset, expected in (
    ('engine', '?GetEntityFlags@eCEntity@@QEBA', 0, '488d4128c3'),
    ('engine', '?SetTemporary@eCEntity@@', 6, '81492800001000'),
    ('engine', '?AttachChild@eCNode@@', 0x22, '48837a1000488bcb7415'),
    ('engine', '?DetachChild@eCNode@@', 0x69, '48c7431000000000'),
    ('engine', '?GetGeometryEntity@eCEntityPropertySet@@QEAA', 0, 'f64118107505488b4110c3'),
    ('engine', '?GetWorldPosition@eCGeometryEntity@@QEBAAEBV', 0, '488d8190000000c3'),
    ('game', '?GetInteractPoints@gCAnchor_PS@@QEBA', 0, '488d4138c3'),
    ('game', '?GetAnchorPoint@gCInteraction_PS@@', 0, '4881c19801000048ff25'),
):
    pe, rva = function(module, symbol)
    assert code(pe, rva + offset, len(expected) // 2) == bytes.fromhex(expected), symbol
pe, callback = function('game', '?GetBoundary@gCAnchor_PS@@')
assert code(pe, callback + 0x5d, 3) == bytes.fromhex('395e48')
assert code(pe, callback + 0x70, 8) == bytes.fromhex('488b4e40488b0c0f')
anchor_vtable = names['game']['??_7gCAnchor_PS@@6B@']
assert struct.unpack('<Q', code(pe, anchor_vtable + 0x240, 8))[0] == pe.base + callback
assert names['game']['??_7gCInteraction_PS@@6B@'] == 0xf2b5e8
print('Anchor fixture hierarchy, temporary flag, membership readback and boundary callback verified')

pe, get_master = function('engine', '?GetMasterInstance@eCParticleModule@@')
_, particle_module = function('engine', '?GetInstance@eCParticleModule@@')
_, calc_extents = function('engine', '?CalcExtents@eCParticle_PS@@')
_, register_instance = function('engine', '?RegisterInstance@eCParticleModule@@')
_, unregister_instance = function('engine', '?UnregisterInstance@eCParticleModule@@')
_, kill = function('engine', '?Kill@eCEntity@@')
_, drain_kills = function('engine', '?KillEntities@eCEntityAdmin@@')
for at, target in [(particle_module, 0x1ac230), (calc_extents + 0x27, get_master),
                   (unregister_instance + 0x13b, kill), (0x4c092d, drain_kills)]:
    assert code(pe, at, 1) in (b'\xe8', b'\xe9')
    assert at + 5 + struct.unpack('<i', code(pe, at + 1, 4))[0] == target
for at, expected in [(get_master + 0x6b, '8b4b6033d2c1e80433edf7f1'),
                     (get_master + 0x90, '4c3b00740c488b40304885c075f2'),
                     (get_master + 0xb5, '488b064c897424604885c0'),
                     (register_instance + 0xb5, '8b4b1885c9741d488b5310'),
                     (calc_extents + 0x46, 'ff9058020000'),
                     (kill + 6, 'f6412808'),
                     (kill + 0x3c, '486397a8000000488b8fa0000000'),
                     (drain_kills + 0x0a, '48637930488bf185ff'),
                     (drain_kills + 0x3f, '895e30')]:
    assert code(pe, at, len(expected) // 2) == bytes.fromhex(expected), hex(at)
for cls, slot, symbol in [('eCDynamicEntity', 0x170, '?GetCreator@eCDynamicEntity@@'),
                          ('eCDynamicEntity', 0x258, '?GetLocalNodeBoundary@eCDynamicEntity@@'),
                          ('eCGeometryEntity', 0x258, '?GetLocalNodeBoundary@eCGeometryEntity@@'),
                          ('eCDynamicEntity', 0x2c0, '?SetLocalNodeBoundary@eCDynamicEntity@@')]:
    _, target = function('engine', symbol)
    vtable = names['engine'][f'??_7{cls}@@6B@']
    assert struct.unpack('<Q', code(pe, vtable + slot, 8))[0] == pe.base + target
print('Particle registry key, cached master dispatch and last-instance removal verified')

pe, setter = function('engine', '?SetIsClimbable@eCCollisionShape_PS@@')
assert code(pe, setter + 0x2d, 3) == bytes.fromhex('88 47 44')
assert code(pe, setter + 0x1d, 6) == bytes.fromhex('ff 90 b0 00 00 00')
assert code(pe, setter + 0x43, 7) == bytes.fromhex('48 ff a0 b8 00 00 00')
pe, getter = function('engine', '?GetIsClimbable@eCCollisionShape_PS@@')
assert code(pe, getter, 5) == bytes.fromhex('48 8d 41 44 c3')
print('Native climbable property getter/setter and before/after notifications verified')
pe, body_flags = function('script', '??4PropertyBodyFlag@PSRigidBody@@QEAAAEAV01@AEBW4eERigidbody_Flag@@@Z')
call_import(pe, body_flags + 0x45, '?SetBodyFlag@eCRigidBody_PS@@QEAAXAEBV?$bTPropertyContainer@W4eERigidbody_Flag@@@@@Z')
print('Script BodyFlag assignment forwards to native property setter/notifications')
for prefix, expected in [
    ('?GetShapes@eCCollisionShape_PS@@', '48 8d 41 48 c3'),
    ('?GetShapeType@eCCollisionShape@@','48 8d 41 10 c3'),
    ('?GetGroup@eCCollisionShape_PS@@','48 8d 41 20 c3')]:
    pe, rva = function('engine',prefix)
    assert code(pe,rva,5)==bytes.fromhex(expected)
pe, setter = function('engine','?SetGroup@eCCollisionShape_PS@@')
assert code(pe,setter+0x23,3)==bytes.fromhex('8b 43 08')
assert code(pe,setter+0x2d,3)==bytes.fromhex('89 47 28')
pe, ctor = function('base','??0bCObjectRefBase@@QEAA@XZ')
assert code(pe,ctor+7,7)==bytes.fromhex('c7 41 08 01 00 00 00')
pe, add = function('engine','?AddPropertySet@eCEntity@@UEAA_NPEAVeCEntityPropertySet@@@Z')
assert code(pe,add+0x167,6)==bytes.fromhex('ff 90 80 00 00 00')
print('Rigid factory reference ownership, shape array and enum-container layouts verified')
pe, copy_shapes = function('engine','?OnCopyFrom@eCCollisionShape_PS@@')
call_import(pe,copy_shapes+0x6d,'?Clone@bCAccessorPropertyObject@@QEBA?AV1@XZ')
assert code(pe,copy_shapes+0x81,7)==bytes.fromhex('48 89 98 a8 00 00 00')
pe, owner = function('engine','?GetSourceShapePS@eCCollisionShape@@')
assert code(pe,owner,8)==bytes.fromhex('48 8b 81 a8 00 00 00 c3')
pe, shape_set = function('engine','?SetShapeGroup@eCCollisionShape_PS@@')
assert code(pe,shape_set+0x64,4)==bytes.fromhex('44 89 7f 28')
print('Collision PS clones instance shapes, assigns owner, and native shape-group setter updates filter')
pe, sweep = function('game','?GetSweepTestGroups@gCCharacterMovement_PS@@')
assert code(pe,sweep+0x201,8)==bytes.fromhex('c7 44 88 fc 06 00 00 00')
assert code(pe,sweep+0x405,8)==bytes.fromhex('c7 44 88 fc 14 00 00 00')
print('Native character sweeps include Movement (6) and Door (20), excluding loose Dynamic items (2)')
pe, add_shape = function('engine','?AddShape@eCCollisionShape_PS@@UEAA?AW4bEResult@@PEAVeCCollisionShape@@@Z')
assert code(pe,add_shape+0x18,7)==bytes.fromhex('48 89 8a a8 00 00 00')
assert code(pe,add_shape+0x129,6)==bytes.fromhex('ff 90 80 00 00 00')
pe, clone = function('base','?Clone@bCObjectBase@@')
assert code(pe,clone+0x37,2)==bytes.fromhex('ff d1')
print('Native Clone calls the object factory; AddShape assigns owner and retains its own reference')
pe, floor_getter = function('script','?GetFloorY@PSCharacterMovement@@')
call_import(pe,floor_getter+0x4a,'?MarkSpatialStateAsUninited@gCCharacterMovement_PS@@QEAAX_N@Z')
assert code(pe,floor_getter+0x77,4)==bytes.fromhex('f3 0f 10 00')
pe, spatial = function('game','?GetSpatialState@gCCharacterMovement_PS@@QEBA')
assert code(pe,spatial,8)==bytes.fromhex('48 8d 81 30 01 00 00 c3')
pe, check_states = function('game','?CheckChangedMovementStates@gCCharacterMovement_PS@@QEAAXXZ')
assert code(pe, check_states, 4)==bytes.fromhex('48 8b c4 55')
pe, setter = function('game','?SetCanBePushedWhileIdle@gCCharacterMovement_PS@@')
assert code(pe,setter+0x2d,6)==bytes.fromhex('88 87 a8 00 00 00')
pe, proxy_entity = function('engine','?GetEntity@eCEntityProxy@@QEAAPEAVeCEntity@@XZ')
assert code(pe, proxy_entity+0x4, 7)==bytes.fromhex('48 8b 01 48 8b 50 08')
print('FloorY is the first native spatial-state float; Script refresh and idle-push setter verified')
pe, movement_mode = function('game','?GetMovementMode@gCCharacterMovement_PS@@')
assert code(pe,movement_mode,7)==bytes.fromhex('8b 81 78 01 00 00 c3')
pe, set_mode = function('game','?SetMovementMode@gCCharacterMovement_PS@@')
assert code(pe,set_mode+0x1d6,6)==bytes.fromhex('89 bb 78 01 00 00')
print('Native movement mode getter/setter verified for the explicit idle wake experiment')
