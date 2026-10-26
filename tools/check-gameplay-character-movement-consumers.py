"""Read-only Rev.2045 CharacterMovement consumers/lifecycle; bounded evidence, not full CFG."""
import argparse
import hashlib
import json
from pathlib import Path
import runpy
import struct

# Every Game lookup without a RAX test in the first sixteen result bytes is accounted for.
# These annotations distinguish local evidence from unreviewed caller-path guarantees.
COMBAT = {0x7d3451, 0x7d37cd, 0x7d3cbb, 0x7df99a, 0x7e055f, 0x7e1585, 0x7e40fe,
          0x7e44e3, 0x7e7335, 0x7e7b0e, 0x7e9c82, 0x7e9e8d, 0x7ea3b4}
NONLOCAL = {
    **{r: 'combat runtime pointer use without local result test; earlier actor/caller conditions not a full CFG proof' for r in COMBAT},
    0x7b2be3: 'saved R14 tested at 0x7b2bfc', 0x7b3169: 'saved RDI tested at 0x7b3196',
    0x7cb070: 'first LOS result saved in RBX; tested at 0x7cb095 after second lookup',
    0x7cb085: 'second LOS result tested at 0x7cb0a8',
    0x807bd9: 'sensor flag path reads result+0x84 without a local null test',
    0x807dd9: 'debug lookup result discarded by the next call',
    0x918143: 'cached navigation result passed to SetGoalPose without local result test',
    0x91818d: 'cached navigation result passed to SetMovementMode without local result test',
    0x92d96b: 'free-jump path reads result+0x30 without local result test',
    0x92fe9a: 'cached navigation result tested at 0x92fea6',
    0x9338c4: 'navigation cache populated; later uses depend on caller/path preconditions',
    0x934f60: 'nullable cached getter returns result without dereferencing it',
    0x96e90a: 'SPU caches result; nearby test checks another peer, not this result',
    0x96f369: 'SPU caches result then tests it at 0x96f377',
    0x971c5e: 'session calls StopControlNPC on result without local result test',
    0x971d99: 'session calls StartControlNPC on result without local result test',
}
BYTES = {
    'Game.dll': {
        0x7cb04d: 'ba15000000',
        0x7cb052: '4c89a424c80000004c89ac24d00000004c89b42498000000',
        0x7cb095: '4885db740b', 0x7cb0a8: '4885c07409',
        0x7b2bfc: '4d85f60f8416010000', 0x7b3196: '4885ff0f84e4000000',
        0x7d3cbb: '66c780a00200000000c680a202000000',
        0x7e733f: 'c680a002000001', 0x7e7b13: '4488a0a0020000',
        0x7e9c85: 'c680c802000001', 0x807bf0: '0f57c00f2e86840000007a06',
        0x92d972: 'f30f107030', 0x934f60: '48898378020000',
        0x96f377: '4885c07519', 0x92fea6: '4885c00f846e010000',
        0x971c5e: '488bc8', 0x971d99: '488bc8', 0x807dd9: 'e872a6d3ff',
        # Four zeroed registers and three null-cache fallthroughs make the LEA IDs constant.
        0x7aa664: '33db', 0x7df16e: '33db', 0x807ba7: '33f6', 0x807da6: '33db',
        0x8f909f: '4d85f67530', 0x8fbd35: '4885ff752f', 0x935794: '4885ff7528',
        # Concrete callbacks: body use after world-matrix change vs ordinary process guard.
        0x8e61a0: '488b8be0010000488d542430488b01ff90d8020000',
        0x8edae2: '488b8be0010000', 0x8edae9: '4885c90f844f030000',
        0x8e6215: '4885c07413', 0x8e61d0: '66c781fc030000fefec3',
        0x8dc050: '488d1589ab4f00', 0x8dc06a: '85db488bcf488b5c24307517e835000000',
        0x8e3e24: '4885c97435', 0x8e3e49: '4885c07410',
        0x8e3e4e: '83b8c00000000c0f94c0',
        0x8e2c0c: 'ba0e000000', 0x8e2c21: '4885c00f8414020000',
        0x8e2c65: '83f806740983f80c0f858f010000',
    },
    'Script.dll': {
        0x206a37: 'ba15000000', 0x206a97: '4885c07431', 0x206ab8: '488bc8',
        0x2090aa: '32c04883c428c3', 0x21c14a: '32c04883c428c3',
        0x21a769: '32c0', 0x21c689: '33c0',  # CanJump / GetMovementMode missing-set fallbacks.
        # Nullable operator-> is a tail lookup, separate from the call census.
        0x1e7360: '488b094885c9750333c0c3488b01ba1500000048ffa098010000',
    },
    'scripts/Script_Game.dll': {0xea093: '488bd84885c07417'},
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    helpers = runpy.run_path(str(root / 'tools/check-gameplay-damage-door-consumers.py'))
    PE = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    catalog = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    hashes = {name: catalog['module_sha256'][name] for name in ('Game.dll', 'Engine.dll')}
    hashes.update({'Script.dll': '40b5a9334d136b2e87231afefce211838c5dfe7d063f0edc55834bb6ef5a4549',
                   'scripts/Script_Game.dll': 'f38f333910b7f171f8eb9a99936b5386c78dd758c3283e93a2b6a3f32e1d2383'})
    modules = {name: PE(str(args.game / 'bin' / name)) for name in hashes}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[name], name

    def check(name, rva, code):
        pe = modules[name]
        expected = bytes.fromhex(code)
        assert pe.d[pe.off(rva):pe.off(rva) + len(expected)] == expected, f'{name}+{rva:x}'

    def direct(name, rva, target):
        pe = modules[name]
        check(name, rva, 'e8')
        assert rva + 5 + struct.unpack_from('<i', pe.d, pe.off(rva + 1))[0] == target

    shape_imports = {}
    for rva, symbol in {
        0x8e2c37: 'Engine.dll!?GetShapes@eCCollisionShape_PS@@QEBAAEBV?$bTRefPtrArray@PEAVeCCollisionShape@@@@XZ',
        0x8e2c8f: 'Engine.dll!?SetMaterial@eCCollisionShape@@QEAAXAEBV?$bTPropertyContainer@W4eEShapeMaterial@@@@@Z',
        0x8e307d: 'Engine.dll!?SetGroup@eCCollisionShape@@QEAAXAEBV?$bTPropertyContainer@W4eEShapeGroup@@@@@Z',
        0x8e3098: 'Engine.dll!?SetMaterial@eCCollisionShape@@QEAAXAEBV?$bTPropertyContainer@W4eEShapeMaterial@@@@@Z',
        0x8e2ef1: 'SharedBase.dll!??0bCCapsule@@QEAA@XZ',
    }.items():
        game = modules['Game.dll']
        check('Game.dll', rva, 'ff15')
        iat = rva + 6 + struct.unpack_from('<i', game.d, game.off(rva + 2))[0]
        assert game.iat[iat] == symbol
        shape_imports[hex(rva)] = symbol

    for name, points in BYTES.items():
        for rva, code in points.items():
            check(name, rva, code)
    game = modules['Game.dll']
    assert game.cstr(game.off(0xdd6be0)) == 'ForceGroundAlignment'
    lookups = {name: helpers['lookups'](pe, 21, 128, 256) for name, pe in modules.items()}
    assert {name: len(v) for name, v in lookups.items()} == {
        'Game.dll': 50, 'Engine.dll': 0, 'Script.dll': 210, 'scripts/Script_Game.dll': 1}
    narrow = {name: helpers['lookups'](pe, 21, 16, 16) for name, pe in modules.items()}
    extras = {}
    for name, sites in lookups.items():
        pe = modules[name]
        old = {s['end'] for s in narrow[name]}
        extras[name] = [s['end'] for s in sites if s['end'] not in old]
        for s in sites:
            rva = int(s['start'], 16)
            # Preserve the helper's matched-byte address, but expose a proper instruction
            # boundary when its legacy LEA pattern starts after REX.B (e.g. [r14+0x15]).
            if pe.d[pe.off(rva)] == 0x8d and pe.d[pe.off(rva)-1] == 0x41:
                rva -= 1
            s['argument_instruction'] = hex(rva)
    assert extras == {'Game.dll': ['0x7cb070'], 'Engine.dll': [],
                      'Script.dll': ['0x206a97'], 'scripts/Script_Game.dll': []}
    absent = {int(s['end'], 16) for s in lookups['Game.dll'] if s['post_test_offset'] is None}
    assert absent == set(NONLOCAL)
    for s in lookups['Game.dll']:
        s['review'] = NONLOCAL.get(int(s['end'], 16), 'RAX result test in first sixteen bytes; not a full path proof')

    first = {}
    for s in lookups['Script.dll']:
        first.setdefault(s['nearest_export_rva'], s)
    stubs = {0x2090aa, 0x21c14a}
    assert len(first) == 95
    assert {int(s['end'], 16) for s in first.values() if s['post_test_offset'] is None} == stubs
    for s in lookups['Script.dll']:
        end = int(s['end'], 16)
        if end in stubs:
            s['review'] = 'retail IsSneaking stub discards the result and returns false'
        elif s['post_test_offset'] is not None:
            s['review'] = 'local RAX result test'
        else:
            assert first[s['nearest_export_rva']]['post_test_offset'] is not None
            s['review'] = 'repeated lookup in exported-code group with earlier result test; segmented pdata is not a whole-method guard proof'

    imports = {name: helpers['imported_calls'](pe, ['PSCharacterMovement', 'gCCharacterMovement_PS'])
               for name, pe in modules.items()}
    counts = {name: dict(imports=len(v['imports']), export_groups=len(v['calls']),
                        call_sites=sum(len(s) for group in v['calls'].values() for s in group.values()),
                        tail_jumps=sum(s['tail_jump'] for group in v['calls'].values() for sites in group.values() for s in sites))
              for name, v in imports.items()}
    assert [(counts[name]['imports'], counts[name]['export_groups'], counts[name]['call_sites'])
            for name in ('Script.dll', 'scripts/Script_Game.dll')] == [(67,83,150),(47,79,217)]
    assert counts['scripts/Script_Game.dll']['tail_jumps'] == 0
    assert lookups['scripts/Script_Game.dll'][0]['post_test_offset'] == 3

    for rva, target in [(0x971c61, 0x8e4730), (0x971d9c, 0x8e47c0),
                        (0x918158, 0x8f3e40), (0x918199, 0x8f3ba0),
                        (0x8e60a5, 0x8f4bc0), (0x8e60ad, 0x8e3e00),
                        (0x8edadd, 0x8e9cc0), (0x8dc076, 0x8dc0b0)]:
        direct('Game.dll', rva, target)
    # Preserve the movement-specific lifecycle distinction from the NPC metadata profile.
    vt = 0xf347b8
    lifecycle = {0xa0: 0x8db220, 0xc8: 0x8dc010, 0x1f0: 0x8e61e0,
                 0x1f8: 0x8e61d0, 0x248: 0x8eda30, 0x250: 0x8e6270, 0x278: 0x8e6070}
    for slot, target in lifecycle.items():
        game = modules['Game.dll']
        assert struct.unpack_from('<Q', game.d, game.off(vt + slot))[0] == game.base + target

    report = dict(module_sha256=hashes, type_id=21,
                  lookup_counts={k: len(v) for k, v in lookups.items()}, lookups=lookups,
                  narrow_scan_counts={k: len(v) for k, v in narrow.items()}, expanded_sites=extras,
                  script_export_groups=len(first), first_test_groups=len(first)-len(stubs),
                  imported_call_counts=counts, imported_calls=imports,
                  lifecycle_slots={hex(k): hex(v) for k,v in lifecycle.items()},
                  shape_setup_imports=shape_imports,
                  checked_bytes={name: {hex(k): v for k, v in points.items()} for name, points in BYTES.items()},
                  scope='Constant EDX/zero-based LEA type21 followed by vtable+0x198 CALL or imported eCEntity::GetPropertySet. Gaps128/256 agree; gap16 misses two reviewed register-save sites. The nullable PSCharacterMovement tail accessor is pinned separately. Computed IDs, arbitrary cached/direct/inlined accesses and complete caller CFG are outside this scan; nearest exports/pdata fragments are labels, not proof of function boundaries or safety.',
                  summary='Movement: 50 Game/210 Script/1 Script_Game lookups; 150 native IAT sites in Script; 217 sites under 79 Script_Game export labels. Concrete callbacks and guarded/delayed/unused/local-unchecked cases reviewed; donor policy is checked separately.')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n')
    print(report['summary'])


if __name__ == '__main__':
    main()
