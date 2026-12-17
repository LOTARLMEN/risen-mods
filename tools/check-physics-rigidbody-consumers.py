"""Bounded Rev.2045 RigidBody consumers/lifecycle; no exhaustive CFG or edit authorization."""
import argparse
import hashlib
import json
from pathlib import Path
import runpy
import struct

NONLOCAL = {
    'Engine.dll': {
        0x5e5e7e: 'saved R14; optional body descriptor guarded at 0x5e613b',
        0x5ef320: 'saved RBP; SetActor guarded at 0x5ef3a1',
        0x5efaf8: 'saved RBX; clearing actor pointer guarded at 0x5efb37',
        0x5f0205: 'saved at [RBP-0x58]; descriptor guarded at 0x5f1340',
    },
    'Game.dll': {
        0x8e1c40: 'cached at +0x1e0; following local test checks collider, not body',
        0x8e9cee: 'caches existing body at +0x1e0; no construction/result check here',
    },
}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--game', type=Path, required=True)
    p.add_argument('--out', type=Path, required=True)
    p.add_argument('--presence', action='store_true', help='also pin layer-read and collider lifetime branches')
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
    scans = {m: dict(lookups=helper['lookups'](pe, 13, 128, 256),
                     imported_calls=helper['imported_calls'](pe, ['eCRigidBody_PS', 'eCRigidBodyBase_PS', 'PSRigidBody']))
             for m, pe in modules.items()}
    counts = {m: len(s['lookups']) for m, s in scans.items()}
    assert counts == {'Engine.dll': 11, 'Game.dll': 18, 'Script.dll': 47, 'scripts/Script_Game.dll': 0}
    for m, exceptions in NONLOCAL.items():
        assert {int(s['end'], 16) for s in scans[m]['lookups'] if s['post_test_offset'] is None} == set(exceptions)
        for s in scans[m]['lookups']:
            s['review'] = exceptions.get(int(s['end'], 16), 'local RAX result test; not exhaustive CFG')
    entity_wrappers = {0x209da1: 0x209d83, 0x209e31: 0x209e13, 0x20d0c1: 0x20d0a3}
    first = {}
    for s in scans['Script.dll']['lookups']:
        first.setdefault(s['nearest_export_rva'], s)
        end = int(s['end'], 16)
        if end in entity_wrappers:
            s['review'] = 'preceding HasPropertySet(type13) guard; no second result test'
        elif s['post_test_offset'] is not None:
            s['review'] = 'local RAX result test'
        else:
            assert first[s['nearest_export_rva']]['post_test_offset'] is not None, s
            s['review'] = 'repeated lookup after earlier wrapper test; pdata segmentation is not full-method proof'
    imports = {}
    for m, scan in scans.items():
        imp = scan['imported_calls']
        imports[m] = dict(imports=len(imp['imports']), callers=len(imp['calls']),
                          sites=sum(len(v) for c in imp['calls'].values() for v in c.values()),
                          tail_jumps=sum(s['tail_jump'] for c in imp['calls'].values() for v in c.values() for s in v))
    assert [(imports[m]['imports'], imports[m]['callers'], imports[m]['sites']) for m in modules] == [
        (0, 0, 0), (4, 7, 8), (5, 7, 8), (15, 21, 41)]
    assert imports['Script.dll']['tail_jumps'] == 2 and imports['scripts/Script_Game.dll']['tail_jumps'] == 0
    sites = []
    def raw(m, rva, n):
        pe = modules[m]
        off = pe.off(rva)
        assert off is not None
        return pe.d[off:off+n]
    def check(m, rva, code, meaning):
        assert raw(m, rva, len(bytes.fromhex(code))) == bytes.fromhex(code), (m, hex(rva), meaning)
        sites.append(dict(module=m, rva=hex(rva), bytes=code, meaning=meaning))
    def direct(m, rva, target, meaning):
        check(m, rva, 'e8'+struct.pack('<i', target-rva-5).hex(), meaning)
    def imported(m, rva, fragment):
        check(m, rva, 'ff15', fragment)
        target = rva+6+struct.unpack('<i', raw(m, rva+2, 4))[0]
        symbol = modules[m].iat[target]
        assert fragment in symbol, (m, hex(rva), symbol)
        sites[-1]['import'] = symbol
    for rva, code, meaning in [
        (0x5e613b, '4d85f67462', 'Default actor body descriptor is optional'),
        (0x5e6140, 'f3410f104628', 'Default actor reads TotalMass'),
        (0x5e618a, '418b86900000000d7e010000', 'Default actor ORs authored BodyFlag with 0x17e'),
        (0x5ef3a1, '4885ed740c', 'OnActorChanged checks saved body before SetActor'),
        (0x5efb37, '4885db7407', 'Destroy checks saved body before clearing actor pointer'),
        (0x5f1340, '4885db0f8431010000', 'Create checks saved body before descriptor values'),
        (0x5f1352, 'f30f104328', 'Create body descriptor reads TotalMass'),
        (0x5f1367, 'f30f104b64', 'Create body descriptor reads AngularDamping'),
        (0x5f1377, 'f30f104360', 'Create body descriptor reads LinearDamping'),
        (0x5f1429, '8b8390000000', 'Create body descriptor reads authored BodyFlag'),
        (0x6587a0, '4885c9745d', 'Enter processing checks physical actor'),
        (0x6587e0, '440fb68b99000000440fb6839a0000000fb69398000000', 'Enter reapplies three raw AI flags'),
        (0x6589ed, '0f2f47287633', 'TotalMass notification checks negative authored mass'),
        (0x658a23, '895f28', 'Negative notified mass is clamped to zero'),
        (0x658a7b, 'baffffffff8b9f90000000488bcf', 'BodyFlag notification removes/reapplies native flags'),
        (0x658a97, 'ff90f0030000', 'BodyFlag notification invokes AddBodyFlag'),
        (0x658bff, '889198000000', 'EnableMovementControlByAI stores +0x98'),
        (0x658c0f, '4488819a000000', 'EnableMovementControlByAI stores +0x9a'),
        (0x658c19, '44888999000000', 'EnableMovementControlByAI stores +0x99'),
        (0x658c91, 'ba7e000000', 'AI enable path adds frozen-axis mask 0x7e'),
        (0x6584f3, '8b81900000008983b4000000', 'World matrix refresh stores prior translation'),
        (0x658543, '0f1183c0000000', 'World matrix refresh stores prior quaternion'),
        (0x65854a, '8b83b40000008983d0000000', 'World matrix refresh copies translation to current step'),
        (0x658575, '0f1183dc000000', 'World matrix refresh copies quaternion to current step'),
        (0x65bc49, '4881c1b4000000', 'Translation interpolation reads prior step'),
        (0x65bc56, '488d8bd0000000', 'Translation interpolation reads current step'),
        (0x65bcde, '4c8d81dc0000000f28da4881c1c0000000', 'Quaternion SLERP uses current and prior steps'),
        (0x65c031, '8b83d00000008983b4000000', 'SaveStep shifts current translation to prior'),
        (0x65c057, '0f1083dc0000000f1183c0000000', 'SaveStep shifts current quaternion to prior'),
        (0x658bb0, 'f30f1189d4000000f30f1189b8000000', 'Fixed Y updates both interpolation positions'),
        (0x658b70, '8b028981d0000000', 'Fixed translation updates current step'),
        (0x658b8a, '8b028981b4000000', 'Fixed translation updates prior step'),
        (0x6580d0, 'b001c3', 'RigidBody remains physics relevant'),
        (0x658970, 'b001c3', 'RigidBody is an entity listener'),
        (0x65c720, 'c20000', 'Inherited body OnProcess is a no-op'),
        (0x6b08d0, 'c20000', 'Inherited OnPostRead is a no-op'),
        (0x6588a6, '837a0803', 'Listener gates interpolation refresh on event 3'),
        (0x6b02b0, 'b001c3', 'Body inherits IsReferencedByTemplate=true'),
        (0x6af2c4, 'ff90100100003c017450', 'Template patch takes clone branch for template-referenced sets'),
        (0x6af327, 'ff9088010000', 'Template patch clones source property set'),
        (0x6a56f8, '483bd87513', 'Entity patch compares creator timestamps before choosing full patch'),
    ]:
        check('Engine.dll', rva, code, meaning)
    for rva, target, meaning in [(0x658a3f, 0x5f36e0, 'Notified TotalMass updates native buffer mass'),
                                  (0x6587d5, 0x5e58c0, 'Enter adds dynamic entity'),
                                  (0x5ef3ad, 0x65bb70, 'OnActorChanged calls SetActor'),
                                  (0x6af336, 0x6a2790, 'Template patch installs cloned property set'),
                                  (0x6a571e, 0x6af050, 'Entity full patch calls template PatchEntity')]:
        direct('Engine.dll', rva, target, meaning)
    check('Engine.dll', 0x658779, 'e9'+struct.pack('<i', 0x5e5710-0x658779-5).hex(), 'Exit removes dynamic entity')
    for at, fragment in [(0x65bcf4, 'GetSlerp@bCQuaternion'), (0x65bcff, 'Normalize@bCQuaternion')]:
        imported('Engine.dll', at, fragment)
    for rva, code, meaning in [
        (0x8e9cee, '488983e0010000', 'CharacterMovement caches existing body'),
        (0x8e1c40, '49898424e0010000', 'SetShapeByMode caches existing body'),
        (0x8e61a0, '488b8be0010000488d542430488b01ff90d8020000', 'Conditional fixed-floor matrix path uses cached body without separate null test'),
        (0x8edae9, '4885c90f844f030000', 'Movement OnProcess checks cached body on this path'),
    ]:
        check('Game.dll', rva, code, meaning)
    for rva, fragment in [(0x8cc2b4, 'SetBodyFlag@eCRigidBody_PS'), (0x8ceae5, 'SetBodyFlag@eCRigidBody_PS'),
                           (0x8edaf4, 'SetBodyRotationDisabled@eCRigidBody_PS')]:
        imported('Game.dll', rva, fragment)
    for at in entity_wrappers.values():
        imported('Script.dll', at, 'HasPropertySet@eCEntity')
    for rva, code, meaning in [(0x209d89, '3c017527', 'Entity setter gates on HasPropertySet'),
                               (0x209e19, '3c01753a', 'Entity getter gates on HasPropertySet'),
                               (0x20d0a9, '84c0743a', 'Entity velocity getter gates on HasPropertySet'),
                               (0x209e5c, '488bc748891f895f08', 'Missing body velocity fallback is zero'),
                               (0x20d0ec, '488bc748891f895f08', 'Missing body velocity fallback is zero'),
                               (0x2325f9, 'b0014883c4205bc3', 'Missing body reports hover goal reached'),
                               (0x23297a, '33c04883c428c3', 'Missing body flag getter returns zero')]:
        check('Script.dll', rva, code, meaning)
    lifecycle = {}
    for offset, target, fragment in [(0x130, 0x658970, 'IsEntityListener@eCRigidBody_PS'),
        (0x138, 0x6580d0, 'IsPhysicRelevant@eCRigidBody_PS'), (0x1f0, 0x658790, 'OnEnterProcessingRange@eCRigidBody_PS'),
        (0x1f8, 0x658750, 'OnExitProcessingRange@eCRigidBody_PS'), (0x240, 0x658820, 'GetBoundary@eCRigidBody_PS'),
        (0x248, 0x65c720, 'OnProcess@eCRigidBodyBase_PS'), (0x250, 0x6b08d0, 'OnPostRead@eCEntityPropertySet'),
        (0x278, 0x6584c0, 'OnUpdatedWorldMatrix@eCRigidBody_PS')]:
        assert struct.unpack('<Q', raw('Engine.dll', 0x9c3f40+offset, 8))[0]-modules['Engine.dll'].base == target
        assert fragment in modules['Engine.dll'].exports[target]
        lifecycle[hex(offset)] = dict(target=hex(target), symbol=modules['Engine.dll'].exports[target])
    for offset, target, fragment in [(0x110,0x6b02b0,'IsReferencedByTemplate@eCEntityPropertySet'),
                                      (0x188,0x6b06d0,'Clone@eCEntityPropertySet')]:
        assert struct.unpack('<Q',raw('Engine.dll',0x9c3f40+offset,8))[0]-modules['Engine.dll'].base==target
        assert fragment in modules['Engine.dll'].exports[target]
        lifecycle[hex(offset)] = dict(target=hex(target),symbol=modules['Engine.dll'].exports[target])
    report = dict(module_sha256=hashes, lookup_counts=counts, import_counts=imports,
                  scans=scans, lifecycle=lifecycle, sites=sites,
                  limits='Stable bounded gap128/256 candidates, selected reviewed paths and imported calls; nearest exports are labels. Not exhaustive CFG, native actor validation, editing policy or runtime/save-compatibility proof.')
    if args.presence:
        first_presence = len(sites)
        engine = 'Engine.dll'
        for rva, code, meaning in [
            (0x69b63b, 'ff9050020000', 'Layer reader dispatches PostRead before checking the creator'),
            (0x9cebd0, b'/Engine/Scene/TemplateLoading\0'.hex(), 'Native scene option key'),
            (0x219433, '488d1596577b00', 'Bind that key to the scene option'),
            (0x219452, 'c7472801000000', 'TemplateLoading fallback is 1'),
            (0x69b711, '488d0d88ea5e00', 'Use the TemplateLoading entry in scene options'),
            (0x69b71d, '85c00f842b010000', 'A zero option skips the resolved-creator patch'),
            (0x69b728, '41b1014533c0488bd7488bcbff90b8010000', 'Layer patch passes first mode false and second mode true'),
            (0x6a56dc, '4584c0752f', 'First mode can bypass the date check'),
            (0x6a5706, 'ff9068010000', 'Equal date fast path reassigns the creator'),
            (0x6537b8, '83793800488bd97514f6411810750e', 'World-range collider starts the creation path before body inspection'),
            (0x653806, '807828ff410f95c6', 'Item peer comes from type-index byte 39 + 1'),
            (0x65382f, 'ba0d000000ff9098010000', 'Collider post-read fetches body type 13'),
            (0x65383a, '4885c00f8476010000', 'Body absence skips shape repair and triangle warning'),
            (0x6538dd, 'c7472802000000', 'Item with body repairs a static shape to Dynamic'),
            (0x65391e, '44897f38', 'Item with body assigns fallback material'),
            (0x653963, 'c6476000', 'Item with body clears AdaptToAABB'),
            (0x652aad, '837b38027512', 'Collider cache-in checks VisibilityRange'),
            (0x65290d, '483979580f85a4000000', 'Collider cache-out skips destruction when a physics object is present'),
            (0x6529a0, 'e9ab830500', 'Collider cache-out tail calls DestroyPhysicObject after its guards'),
            (0x6aadb6, '4883795800488bd97548', 'CreatePhysicObject skips construction if the physics object already exists'),
            (0x5f00c7, 'ba0e000000ff9098010000', 'Object construction looks up the current collider'),
            (0x5f01fa, 'ba0d000000ff9098010000', 'Object construction looks up the current body'),
        ]:
            check(engine, rva, code, meaning)
        for rva, target, meaning in [
            (0x69b718, 0x945e0, 'Read the configured scene option'),
            (0x6af40d, 0x6a26d0, 'Full patch removes a destination type absent from the source'),
            (0x6537d0, 0x6aadb0, 'Collider post-read requests physics object creation'),
            (0x652ac0, 0x6aadb0, 'Collider cache-in requests physics object creation'),
        ]:
            direct(engine, rva, target, meaning)
        slots = []
        for table, offset, target in [
            (0x9cfcb0, 0x1b8, 0x6a56b0),
            (0x9c2fc8, 0x250, 0x6537b0), (0x9c2fc8, 0x298, 0x652a00),
            (0x9c2fc8, 0x2a0, 0x6528b0),
        ]:
            assert struct.unpack('<Q', raw(engine, table+offset, 8))[0]-modules[engine].base == target
            slots.append(dict(table=hex(table), offset=hex(offset), target=hex(target)))
        report['presence'] = dict(sites=sites[first_presence:], vtables=slots)
        del sites[first_presence:]
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2)+'\n', encoding='utf-8')
    print(f'RigidBody: 76 lookup candidates, {len(sites)} pinned sites, {len(lifecycle)} lifecycle/template slots')


if __name__ == '__main__':
    main()
