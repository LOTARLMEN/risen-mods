"""Bounded Rev.2045 PhysicsScene consumers/lifecycle; not exhaustive CFG or edit authority."""
import argparse
import ctypes as c
import hashlib
import json
import os
from pathlib import Path
import runpy
import struct


def probe_scene_dispatch(binary, defaults):
    # Load the system version library before the game DLLs in this private process.
    system_version = c.WinDLL(str(Path(os.environ['WINDIR'])/'System32/version.dll'))
    shared = c.WinDLL(str(binary/'SharedBase.dll'), winmode=0x1100)
    engine = c.WinDLL(str(binary/'Engine.dll'), winmode=0x1100)
    ptr = c.c_void_p
    create = engine['?CreateObject@eCPhysicsScene_PS@@SAPEAVbCObjectBase@@XZ']
    create.restype, create.argtypes = ptr, []
    release = shared['?ReleaseReference@bCObjectRefBase@@UEAAKXZ']
    release.restype, release.argtypes = c.c_uint32, [ptr]
    post_read = engine['?PostRead@eCEntity@@QEAAX_N@Z']
    update_all = engine['?UpdateAll@eCEntity@@QEAAX_N@Z']
    for callback in (post_read, update_all):
        callback.restype, callback.argtypes = None, [ptr, c.c_bool]

    calls = []
    callback = c.WINFUNCTYPE(None, ptr)

    @callback
    def observe_post_read(_):
        calls.append('scene_post_read')

    @callback
    def ignore_entity_event(_):
        pass

    scene = create()
    assert scene
    original_vtable = ptr.from_address(scene).value
    assert original_vtable == engine._handle + 0x9c51b8
    try:
        enabled = c.c_uint8.from_address(scene+0x20).value
        fields = {off: f'{c.c_uint32.from_address(scene+int(off, 16)).value:08x}' for off in defaults}
        counts = [c.c_uint32.from_address(scene+off).value for off in (0x58, 0x68)]
        assert enabled == 1 and fields == defaults and counts == [21, 20]

        scene_slots = ptr * (0x278//8)
        fixture_table = scene_slots(*scene_slots.from_address(original_vtable))
        fixture_table[0x250//8] = c.cast(observe_post_read, ptr).value
        ptr.from_address(scene).value = c.addressof(fixture_table)

        owner_table = (ptr * (0x1c8//8))()
        for offset in (0x110, 0x138, 0x1c0):
            owner_table[offset//8] = c.cast(ignore_entity_event, ptr).value
        owner = (c.c_uint64 * (0x50//8))()
        ptr.from_buffer(owner).value = c.addressof(owner_table)
        scene_list = (ptr * 1)(scene)
        ptr.from_buffer(owner, 0x40).value = c.addressof(scene_list)
        count = c.c_int32.from_buffer(owner, 0x48)

        # Compare an owner containing the scene at PostRead with one receiving it later.
        outcomes = {}
        for label, initially_present in [('authored', 1), ('attached_after_post_read', 0)]:
            calls.clear()
            count.value = initially_present
            post_read(owner, False)
            after_post_read = len(calls)
            count.value = 1
            update_all(owner, False)
            outcomes[label] = dict(after_post_read=after_post_read, after_update_all=len(calls))
        assert outcomes == {
            'authored': dict(after_post_read=1, after_update_all=1),
            'attached_after_post_read': dict(after_post_read=0, after_update_all=0),
        }
    finally:
        ptr.from_address(scene).value = original_vtable
        assert release(scene) == 0
    return dict(default_field_bits=fields, is_physics_enabled=enabled,
                constructor_rows=dict(collision=counts[0], notification=counts[1]),
                callbacks=outcomes)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--game', type=Path, required=True)
    p.add_argument('--out', type=Path, required=True)
    p.add_argument('--presence-schema', type=Path, help='verify default construction and post-read dispatch in a private process')
    args = p.parse_args()
    root = Path(__file__).resolve().parents[1]
    PE = runpy.run_path(str(root/'tools/pe_disasm.py'))['PE']
    helper = runpy.run_path(str(root/'tools/check-gameplay-damage-door-consumers.py'))
    cat = json.loads((root/'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    hashes = {m: cat['module_sha256'][m] for m in ['Engine.dll', 'Game.dll']}
    hashes.update({'Script.dll': '40b5a9334d136b2e87231afefce211838c5dfe7d063f0edc55834bb6ef5a4549',
                   'scripts/Script_Game.dll': 'f38f333910b7f171f8eb9a99936b5386c78dd758c3283e93a2b6a3f32e1d2383'})
    modules = {m: PE(str(args.game/'bin'/m)) for m in hashes}
    for m, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[m], m
    scans = {m: dict(lookups=helper['lookups'](pe, 63, 128, 256),
                     imported_calls=helper['imported_calls'](pe, ['eCPhysicsScene_PS']))
             for m, pe in modules.items()}
    assert {m: len(s['lookups']) for m, s in scans.items()} == {
        'Engine.dll': 0, 'Game.dll': 1, 'Script.dll': 1, 'scripts/Script_Game.dll': 0}
    assert scans['Game.dll']['lookups'][0]['end'] == '0x99843d'
    assert scans['Game.dll']['lookups'][0]['post_test_offset'] == 0
    scans['Game.dll']['lookups'][0]['review'] = 'CreateWorldMCP checks type63; constructs/attaches defaults if missing'
    assert scans['Script.dll']['lookups'][0]['end'] == '0x22f8ef'
    script = modules['Script.dll']
    assert script.d[script.off(0x22f8cc):script.off(0x22f8cc)+5] == bytes.fromhex('bf01000000')
    assert script.d[script.off(0x22f8e6):script.off(0x22f8e6)+3] == bytes.fromhex('8d573f')
    scans['Script.dll']['lookups'][0]['review'] = 'False type63 candidate: EDI=1, LEA EDX,[RDI+63] requests Party type64'
    imports = {}
    for m, scan in scans.items():
        imp = scan['imported_calls']
        imports[m] = dict(imports=len(imp['imports']), callers=len(imp['calls']),
                          sites=sum(len(v) for c in imp['calls'].values() for v in c.values()))
    assert [(imports[m]['imports'], imports[m]['callers'], imports[m]['sites']) for m in modules] == [
        (0, 0, 0), (15, 3, 15), (0, 0, 0), (0, 0, 0)]
    game = modules['Game.dll']
    def game_check(at, code):
        assert game.d[game.off(at):game.off(at)+len(bytes.fromhex(code))] == bytes.fromhex(code), hex(at)
    game_check(0x99843d, '4885c00f8585000000')
    game_check(0x998476, 'ff1594451200')
    game_check(0x9984bb, 'ff9080010000')
    game_check(0x998017, 'ff15d32d1200')
    game_check(0x99803f, '48894348')
    game_slots = {}
    for off, expected in [(0x48, 0x78252b), (0x50, 0x782531), (0x248, 0x782561), (0x250, 0x782567)]:
        target = struct.unpack_from('<Q', game.d, game.off(0xf5dae8+off))[0]-game.base
        assert target == expected, (hex(off), hex(target))
        game_slots[hex(off)] = hex(target)
    pe = modules['Engine.dll']
    sites = []

    def raw(rva, n):
        off = pe.off(rva)
        assert off is not None
        return pe.d[off:off+n]

    def check(rva, code, meaning):
        assert raw(rva, len(bytes.fromhex(code))) == bytes.fromhex(code), (hex(rva), meaning)
        sites.append(dict(rva=hex(rva), bytes=code, meaning=meaning))

    def direct(rva, target, meaning):
        check(rva, 'e8'+struct.pack('<i', target-rva-5).hex(), meaning)

    for rva, code, meaning in [
        (0x65f75e, '80781800', 'OnPostRead gates on scene IsPhysicsEnabled'),
        (0x65f785, '837e6814', 'Notification groups expanded to 20 if short'),
        (0x65f8d2, '837e5815', 'Collision groups expanded to 21 if short'),
        (0x65fa2b, '84c0750a', 'ReadFile failure creates default INI'),
        (0x65fb2a, '0fb64e20', 'Read authored IsPhysicsEnabled'),
        (0x65fb3b, '884b18', 'Assign singleton scene enable flag'),
        (0x65fb4d, 'f30f104e4c', 'Read authored SimulationFPS'),
        (0x65fb5f, 'f30f105634', 'SDK sleep linear threshold parameter 2'),
        (0x65fb7e, 'f30f105638', 'SDK sleep angular threshold parameter 3'),
        (0x65fb91, 'f30f105640', 'SDK dynamic friction scaling parameter 5'),
        (0x65fba4, 'f30f105644', 'SDK static friction scaling parameter 6'),
        (0x65fbb7, 'f30f105648', 'SDK maximum angular velocity parameter 7'),
        (0x65fbcf, '488d4e24', 'Read authored gravity'),
        (0x65fbf6, 'ff5328', 'Apply gravity to active NxScene'),
        (0x65f683, '4180f801', 'Notification skip gate for incoming flag'),
        (0x65f68d, 'f6411810', 'Notification skip gate for PS state bit'),
        (0x65f697, '4883791000', 'Notification requires attached owner'),
        (0x65f6b5, '488d150c002b00', 'Only GravityVector name has special update'),
        (0x65f70c, 'ff5328', 'Notified gravity updates active NxScene'),
        (0x661500, 'c20000', 'OnProcess is no-op'),
    ]:
        check(rva, code, meaning)
    for rva, target, meaning in [
        (0x65fa23, 0x72bd70, 'OnPostRead loads physics INI'),
        (0x65fa2f, 0x65c730, 'Missing INI creates defaults'),
        (0x65fa43, 0x65efc0, 'Existing INI reads collision config'),
        (0x65fa88, 0x5e7840, 'Apply shape-group collision matrix'),
        (0x65fb55, 0x5e7590, 'Apply authored simulation FPS'),
    ]:
        direct(rva, target, meaning)
    check(0x9f156c, struct.pack('<f', 0.01).hex(), 'Gravity conversion cm to metres')
    lifecycle = {}
    for off, expected in [(0x110, 0x6b02b0), (0x130, 0x6b0680), (0x138, 0x6b0690),
                          (0x248, 0x661500), (0x250, 0x65f750), (0x160, 0x6b0350),
                          (0x168, 0x6b0380), (0x170, 0x6b03b0)]:
        target = struct.unpack('<Q', raw(0x9c51b8+off, 8))[0]-pe.base
        assert target == expected, hex(off)
        lifecycle[hex(off)] = dict(target=hex(target), symbol=pe.exports.get(target, 'unexported'))
    report = dict(module_sha256=hashes, scans=scans, import_counts=imports,
                  lifecycle=lifecycle, world_mcp_scene_vtable=game_slots, sites=sites,
                  cross_module_sites={
                      'Game.dll': {'0x998017': 'World_MCP name lookup', '0x99803f': 'world caches owner at +0x48',
                                   '0x99843d': 'existing scene result check', '0x998476': 'construct missing scene',
                                   '0x9984bb': 'attach created scene'},
                      'Script.dll': {'0x22f8cc': 'EDI=1', '0x22f8e6': 'LEA EDX,[RDI+63] is Party type64'}},
                  actual_type63_lookups={'Engine.dll': 0, 'Game.dll': 1, 'Script.dll': 0, 'scripts/Script_Game.dll': 0},
                  scope='Constant type63 lookups gap128/256 and PhysicsScene_PS IAT calls. '
                        'Nearest-export labels can name unrelated methods for unexported wrappers. '
                        'Does not cover arbitrary register/dataflow, implicit world discovery or all CFG paths.')
    if args.presence_schema:
        binary = (args.game/'bin').resolve()
        shared = PE(str(binary/'SharedBase.dll'))
        shared_hash = hashlib.sha256(shared.d).hexdigest()
        assert shared_hash == 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'
        for at, target in [(0x994d14, 0x991dd0), (0x994d93, 0x997fe0)]:
            game_check(at, 'e8'+struct.pack('<i', target-at-5).hex())
        game_check(0x998491, 'ff9098000000')  # BindPOType
        game_check(0x9984aa, 'ff9088000000')  # ReleaseReference after SetInstance
        game_check(0x9986b1, '33d2')          # UpdateAll(false)
        game_check(0x9986b3, 'ff15')
        update = 0x9986b9+struct.unpack_from('<i', game.d, game.off(0x9986b5))[0]
        assert game.iat[update] == 'Engine.dll!?UpdateAll@eCEntity@@QEAAX_N@Z'
        for offset, target, symbol in [
            (0x98, 0x7826e7, 'SharedBase.dll!?BindPOType@bCObjectBase@@UEAA?AW4bEResult@@XZ'),
            (0xa0, 0x782549, 'Engine.dll!?PostInitializeProperties@eCPhysicsScene_PS@@UEAA?AW4bEResult@@XZ'),
            (0x270, 0x7820d5, 'Engine.dll!?OnUpdateInternals@eCEntityPropertySet@@MEAAXXZ'),
        ]:
            assert struct.unpack_from('<Q', game.d, game.off(0xf5dae8+offset))[0]-game.base == target
            game_check(target, 'ff25')
            imported = target+6+struct.unpack_from('<i', game.d, game.off(target+2))[0]
            assert game.iat[imported] == symbol, game.iat[imported]
        check(0x69b63b, 'ff9050020000', 'Dynamic layer context reader dispatches PostRead for existing sets')
        check(0x6a58ce, 'ff9050020000', 'PostRead dispatches slot +0x250')
        check(0x6a5be5, 'ff9070020000', 'UpdateAll dispatches slot +0x270')
        check(0x6b0410, 'c20000', 'PhysicsScene inherits the OnUpdateInternals stub')
        schema = json.loads(args.presence_schema.read_text(encoding='utf-8-sig'))
        assert schema['module_sha256']['Engine.dll'] == hashes['Engine.dll']
        presence = probe_scene_dispatch(binary, schema['default_bits'])
        presence['shared_base_sha256'] = shared_hash
        presence['startup_order'] = dict(enable_sector='Game.dll+0x994d14',
                                         context_post_read='Engine.dll+0x69b63b',
                                         find_or_create_scene='Game.dll+0x994d93',
                                         update_owner='Game.dll+0x9986b3')
        presence['scope'] = ('Native factory and entity dispatch on private records. '
                             'The post-read callback is observed before configuration or singleton access.')
        report['presence_dispatch'] = presence
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2)+'\n', encoding='utf-8')
    print('PhysicsScene lookups:', {m: len(s['lookups']) for m, s in scans.items()})
    print('Lifecycle:', lifecycle)


if __name__ == '__main__':
    main()
