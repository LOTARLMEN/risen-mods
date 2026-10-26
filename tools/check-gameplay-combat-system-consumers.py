"""Read-only Rev.2045 gCCombatSystem_PS consumers and name resolution; bounded, not full CFG."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct

# Game lookups without a RAX test in the first sixteen bytes; each result is tested later.
NONLOCAL = {
    0x7d5c40: 'HitTargets saves the result in RBX and tests it at 0x7d5c67 before GetSpecies',
    0x7f6fc3: 'CanCounterCurrentTarget passes the result to null-safe __RTDynamicCast, tested at 0x7f6fe3',
    0x96e8e7: 'sAICombatMoveStart caches the result at +0xc8 and tests it at 0x96e918',
}
SPECIES = 0x7f8cb0
FIGHT_AI = 0x7f8870
RT_DYNAMIC_CAST = 0x9a4fc8
# Direct GetSpecies calls without a local RAX test: the result is either discarded (RAX is
# overwritten before any read) or dereferenced/passed as `this` without a local null test.
DISCARDED = {  # call -> following bytes: tests of other registers, or RAX/args overwritten
    0x7cb44c: '4885ff0f84', 0x7cc428: '4d85f60f84', 0x7cc7c1: '4d85f60f84',
    0x7ce853: '4d85ed0f84', 0x7ceb14: '4885ff0f84',
    0x7d6444: '4c8bc3488bd6498bcee8',  # mov r8,rbx; mov rdx,rsi; mov rcx,r14; call GetHitRange
    0x7d8293: '488b03', 0x7e22a3: '488b03',  # mov rax,[rbx]
}
UNCHECKED = {
    0x7d2b1e: 'ComboSwitch::Start passes it as this to gCCombatSpecies::GetMoveIndex',
    0x7d36a7: 'Finishing::Update reads species+0xc0 (move count)',
    0x7d6466: 'StartHitEffect reads species+0x18 (HitSufferRadius)',
    0x7d6ad2: 'IsHitTarget reads species+0x18',
    0x7d6b4f: 'IsHitTarget reads species+0x1c (MeleeDistanceRadius)',
    0x7e0871: 'Melee::Update reads own species+0x18',
    0x7e087d: 'Melee::Update reads the other combatant species+0x1c',
    0x7e0b09: 'Melee::Update reads species+0xc0',
    0x7e71d9: 'Shoot::Update passes it as this to gCCombatSpecies::GetMove',
    0x8d7494: 'style lookup passes it as this to GetStyleIndex, then reads +0xb0',
}
BYTES = {
    'Game.dll': {
        0x7d5c67: '4885db743b', 0x7f6fe3: '4885c07429', 0x96e918: '4885c97471',
        0x9a4fed: '4885c9751c',  # __RTDynamicCast returns null for a null source.
        # Unchecked dereferences after the calls above.
        0x7d36b2: '8b88c0000000', 0x7d646e: 'f30f107018', 0x7d6ae5: 'f3440f104018',
        0x7d6b66: 'f30f58401c', 0x7e0882: 'f30f104318', 0x7e0892: 'f30f58401c',
        0x7e0b11: '8b88c0000000', 0x7d2b31: '488bc8', 0x7e71de: '488bc8', 0x8d749c: '488bc8',
        # GetCurrentFightAI: FightAIMode value 0 picks ActiveFightAI (+0x28), else Passive (+0x30);
        # empty -> current style default (+0x58/+0x60); CompareNoCase over species +0xc8/+0xd0.
        0x7f8885: '4885c0750b', 0x7f88ac: '837b4000488d4c2438488d53287404488d5330',
        0x7f88e1: '837b4000488d4c2438488d50587404488d5060',
        0x7f8930: '488b87c8000000488d542438488b0c304883c110',
        0x7f895e: 'bbffffffff',
        # GetEffectMaterial: unchecked NPC (type 30) lookup, returns NPC+0x188.
        0x7f85a0: 'ba1e000000', 0x7f85ab: '4805880100',
        # gCCombatSpecies::OnRead appends FightAIs to +0xc8/+0xd0 (third object list).
        0x7eecc2: '48638bd0000000',
    },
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
    game, engine = modules['Game.dll'], modules['Engine.dll']

    def check(pe, rva, code):
        expected = bytes.fromhex(code)
        assert pe.d[pe.off(rva):pe.off(rva) + len(expected)] == expected, hex(rva)

    def imported(pe, rva):
        target = rva + 6 + struct.unpack_from('<i', pe.d, pe.off(rva + 2))[0]
        return pe.iat[target]

    for name, points in BYTES.items():
        for rva, code in points.items():
            check(modules[name], rva, code)

    lookups = {name: helpers['lookups'](pe, 96, 128, 256) for name, pe in modules.items()}
    assert {name: len(v) for name, v in lookups.items()} == {
        'Game.dll': 25, 'Engine.dll': 0, 'Script.dll': 104, 'scripts/Script_Game.dll': 0}
    narrow = {name: helpers['lookups'](pe, 96, 16, 16) for name, pe in modules.items()}
    extras = {name: [s['end'] for s in sites if s['end'] not in {n['end'] for n in narrow[name]}]
              for name, sites in lookups.items()}
    # Both wider-gap sites are in IsHitTarget and test RAX right after the result move.
    assert extras == {'Game.dll': ['0x7d6a99', '0x7d6f1e'], 'Engine.dll': [], 'Script.dll': [],
                      'scripts/Script_Game.dll': []}, extras
    assert {int(s['end'], 16) for s in lookups['Game.dll'] if s['post_test_offset'] is None} == set(NONLOCAL)
    for s in lookups['Game.dll']:
        s['review'] = NONLOCAL.get(int(s['end'], 16), 'RAX result test in first sixteen bytes; not a full path proof')

    first = {}
    for s in lookups['Script.dll']:
        first.setdefault(s['nearest_export_rva'], s)
    assert len(first) == 53 and all(s['post_test_offset'] == 0 for s in first.values())
    for s in lookups['Script.dll']:
        if s['post_test_offset'] is not None:
            s['review'] = 'local RAX result test'
        else:
            s['review'] = 'repeated lookup in exported-code group with earlier result test; segmented pdata is not a whole-method guard proof'

    imports = {name: helpers['imported_calls'](pe, ['PSCombatSystem', 'gCCombatSystem_PS'])
               for name, pe in modules.items()}
    counts = {name: dict(imports=len(v['imports']), export_groups=len(v['calls']),
                         call_sites=sum(len(s) for group in v['calls'].values() for s in group.values()),
                         tail_jumps=sum(s['tail_jump'] for group in v['calls'].values()
                                        for sites in group.values() for s in sites))
              for name, v in imports.items()}
    assert [(counts[n]['imports'], counts[n]['export_groups'], counts[n]['call_sites'])
            for n in ('Game.dll', 'Script.dll', 'scripts/Script_Game.dll')] == [(0, 0, 0), (38, 48, 78), (39, 147, 256)]
    effect_material = sum(len(sites) for group in imports['scripts/Script_Game.dll']['calls'].values()
                          for symbol, sites in group.items() if 'GetEffectMaterialName@PSCombatSystem' in symbol)

    # Direct callers of the species/FightAI getters in Game.dll.
    def direct_calls(target):
        sites = []
        for va, data in helpers['text_sections'](game):
            for m in re.finditer(rb'\xe8', data):
                if m.start() + 5 <= len(data) and va + m.start() + 5 + struct.unpack_from('<i', data, m.start() + 1)[0] == target:
                    rva = va + m.start()
                    after = game.d[game.off(rva + 5):game.off(rva + 5) + 24]
                    test = re.search(rb'\x48\x85\xc0(?:[\x74\x75]|\x0f[\x84\x85\x94\x95])', after[:16])
                    sites.append(dict(call=hex(rva), caller=helpers['export_at'](game, rva)[1],
                                      post_test_offset=test.start() if test else None))
        return sites

    species_calls = direct_calls(SPECIES)
    assert len(species_calls) == 35
    untested = {int(s['call'], 16) for s in species_calls if s['post_test_offset'] is None}
    assert untested == set(DISCARDED) | set(UNCHECKED), sorted(map(hex, untested))
    for s in species_calls:
        rva = int(s['call'], 16)
        s['review'] = ('result discarded' if rva in DISCARDED else UNCHECKED.get(rva, 'local RAX result test'))
    for rva, code in DISCARDED.items():
        check(game, rva + 5, code)
    ai_calls = direct_calls(FIGHT_AI)
    assert len(ai_calls) == 9
    for s in ai_calls:
        if s['post_test_offset'] is not None:
            s['review'] = 'local RAX result test'
            continue
        rva = int(s['call'], 16)
        window = game.d[game.off(rva + 5):game.off(rva + 5) + 40]
        cast = [m.start() for m in re.finditer(rb'\xe8', window)
                if rva + 5 + m.start() + 5 + struct.unpack_from('<i', window, m.start() + 1)[0] == RT_DYNAMIC_CAST]
        assert cast and b'\x48\x8b\xc8' in window[:cast[0]], s
        s['review'] = 'result passed to null-safe __RTDynamicCast'
    assert sum(s['post_test_offset'] is not None for s in ai_calls) == 5

    # Species map key: lower-cased eCDocObject file key/title (GetFileKey -> MakeLower);
    # AddSpecies and gCCombatAdmin::GetSpecies lower-case their argument as well.
    species_vt = next(k for k, v in game.exports.items() if v == '??_7gCCombatSpecies@@6B@')
    key_thunk = struct.unpack_from('<Q', game.d, game.off(species_vt + 0xf8))[0] - game.base
    assert imported(game, key_thunk) == 'Engine.dll!?GetFileKey@eCDocObject@@UEBA?AVbCString@@XZ'
    assert imported(engine, 0x72713d) == 'SharedBase.dll!?MakeLower@bCString@@QEAAAEAV1@XZ'
    for rva in (0x7ca280, 0x7ca3d4):
        assert imported(game, rva) == 'SharedBase.dll!?MakeLower@bCString@@QEAAAEAV1@XZ'
    assert imported(game, 0x7f8944).startswith('SharedBase.dll!?CompareNoCase@bCString@@')

    report = dict(
        module_sha256=hashes, type_id=96,
        lookup_counts={k: len(v) for k, v in lookups.items()}, lookups=lookups,
        narrow_scan_counts={k: len(v) for k, v in narrow.items()}, expanded_sites=extras,
        script_export_groups=len(first), imported_call_counts=counts, imported_calls=imports,
        script_game_effect_material_calls=effect_material,
        species_calls=species_calls, fight_ai_calls=ai_calls,
        checked_bytes={name: {hex(k): v for k, v in points.items()} for name, points in BYTES.items()},
        scope='Constant EDX/LEA type96 -> vtable+0x198 or imported eCEntity::GetPropertySet (gaps 16 vs 128/256), IAT PSCombatSystem/gCCombatSystem_PS calls, direct E8 callers of GetSpecies/GetCurrentFightAI. Cached/inlined accesses and caller CFG are outside this scan; export labels are not function boundaries.',
        summary='CombatSystem: 25 Game/104 Script lookups (all guarded, 3 delayed), 78 Script IAT sites, 256 Script_Game sites/147 labels; GetSpecies 35 callers: 17 tested, 8 discarded, 10 unchecked; GetCurrentFightAI 9 callers null-safe; GetEffectMaterial needs NPC')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n')
    print(report['summary'])


if __name__ == '__main__':
    main()
