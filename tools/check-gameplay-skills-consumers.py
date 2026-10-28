"""Read-only Rev.2045 Skills consumers, runtime coupling and save semantics; bounded, not full CFG."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct


NONLOCAL = {
    0x7f77a9: 'GetStyle: null-safe RTTI cast, but nullable result goes to GetValidWeaponConfig and may be dereferenced there',
    0x887598: 'BoostAttribs passes saved R12 to ModifySkillValue without a local null test',
    0x89e3bb: 'Teach passes saved RSI to ModifySkillValue without a local null test',
    0x8b5c35: 'PrepareExecute reads player LP base at +0x30 without a local null test; earlier checks are branch-dependent',
    0x971b2a: 'StopControlNPC keeps R14 for SetSkillBaseValue without a local null test',
    0x971b54: 'StopControlNPC reads saved RBX+0x20 immediately, then divides by effective max HP',
}
BYTES = {
    'Game.dll': {
        0x84086e: '33ed', 0x88e266: '33db', 0x8a1695: '33ff',  # LEA argument bases are zero.
        0x7f77b2: '488bc8', 0x7f77cc: '4c8bf8', 0x7f783c: '4d8bc7',
        0x7eface: '4d8be0', 0x7efb1c: '418b8cb4a8000000', 0x7efb26: '41034cb420',
        0x88759b: '4c8be0', 0x887a36: '498bcc', 0x89e3c8: '488bf0', 0x89e405: '488bce',
        0x8b5c35: '448b4030ba04000000',
        0x971b2a: '4c8bf0', 0x971b54: '488bd8', 0x971b57: '660f6e7320', 0x971b86: '498bce',
        # Base/modifier setter effects are separate from raw project OnRead.
        0x977c3d: '42897cb620', 0x977c42: '488b05e7cc8100', 0x977c49: '4885c07407',
        0x977c82: '83fd05753e', 0x977cc5: '83fd06753e',
        0x977cb4: '3bd77550412bf833ed4533f6e9cbfeffff',
        0x977cf7: '3bd7750d412bf8bd01000000e980feffff',
        0x977437: '448984b1a8000000', 0x977486: '83fe057535', 0x9774c0: '83fe067544',
        0x977d48: '83fe210f87ca010000',  # ModifySkillValue refuses indices outside unsigned 0..33.
        0x97808c: '8b849fa800000003449f20',
        0x9780d4: '85d2750eba050000004883c428e98affffff',
        0x9780e6: '83fa01750eba060000004883c428e977ffffff',
        0x9780f9: '83fa037541ba02000000e868ffffff',
        # Save version >2 overwrites both arrays; versions <=2 read neither.
        0x976bd5: '66837c2440027629',
        0x976be0: '488d572041b888000000488bcbff5008',
        0x976bf3: '488d97a800000041b888000000488bcbff5008',
    },
    'Script.dll': {
        0x1e7960: '488b094885c9750333c0c3488b01ba5600000048ffa098010000',
        0x235162: 'b8ffffffff', 0x2346a2: 'b8ffffffff',
        0x2343e8: 'f30f5ef0f30f2cc6',  # percentage getter divides, no local denominator test.
    },
    'scripts/Script_Game.dll': {
        0xd8138: '2bf8', 0xd81aa: '85c00f48f3',  # negative protection cancels computed damage.
        0xb2290: '4183fe030f8503010000',  # XP event branch of OnSkillChangedCallback.
        0x1b7982: '6bdf1e',  # SetSkillsToLevel sets max/current HP to level*30.
    },
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    h = runpy.run_path(str(root / 'tools/check-gameplay-damage-door-consumers.py'))
    PE = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    catalog = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    hashes = {n: catalog['module_sha256'][n] for n in ('Game.dll', 'Engine.dll')}
    hashes.update({'Script.dll': '40b5a9334d136b2e87231afefce211838c5dfe7d063f0edc55834bb6ef5a4549',
                   'scripts/Script_Game.dll': 'f38f333910b7f171f8eb9a99936b5386c78dd758c3283e93a2b6a3f32e1d2383'})
    modules = {n: PE(str(args.game / 'bin' / n)) for n in hashes}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[name], name

    def raw(name, rva, length):
        pe = modules[name]
        return pe.d[pe.off(rva):pe.off(rva) + length]

    def check(name, rva, code):
        assert raw(name, rva, len(bytes.fromhex(code))) == bytes.fromhex(code), (name, hex(rva))

    def direct(rva, target):
        check('Game.dll', rva, 'e8')
        assert rva + 5 + struct.unpack('<i', raw('Game.dll', rva + 1, 4))[0] == target

    imported_sites = {}

    def imported(name, rva, fragment):
        check(name, rva, 'ff15')
        target = rva + 6 + struct.unpack('<i', raw(name, rva + 2, 4))[0]
        symbol = modules[name].iat[target]
        assert fragment in symbol, (name, hex(rva), symbol)
        imported_sites[f'{name}+{rva:x}'] = symbol

    for name, sites in BYTES.items():
        for rva, code in sites.items():
            check(name, rva, code)
    lookups = {n: h['lookups'](pe, 86, 128, 256) for n, pe in modules.items()}
    narrow = {n: h['lookups'](pe, 86, 16, 16) for n, pe in modules.items()}
    assert {n: len(s) for n, s in lookups.items()} == {
        'Game.dll': 30, 'Engine.dll': 0, 'Script.dll': 35, 'scripts/Script_Game.dll': 0}
    extras = {n: [s['end'] for s in sites if s['end'] not in {q['end'] for q in narrow[n]}]
              for n, sites in lookups.items()}
    assert extras == {'Game.dll': ['0x7f77a9'], 'Engine.dll': [], 'Script.dll': [], 'scripts/Script_Game.dll': []}
    assert {int(s['end'], 16) for s in lookups['Game.dll'] if s['post_test_offset'] is None} == set(NONLOCAL)
    lea = {int(s['start'], 16) for n, sites in lookups.items() for s in sites
           if raw(n, int(s['start'], 16), 1) != b'\xba'}
    assert lea == {0x8408d8, 0x88e290, 0x8a16bf}
    for s in lookups['Game.dll']:
        s['review'] = NONLOCAL.get(int(s['end'], 16), 'local RAX result test; not a complete caller-path proof')
    first = {}
    for s in lookups['Script.dll']:
        first.setdefault(s['nearest_export_rva'], s)
    assert len(first) == 17 and all(s['post_test_offset'] == 0 for s in first.values())
    for s in lookups['Script.dll']:
        s['review'] = ('local RAX result test' if s['post_test_offset'] is not None else
                       'repeated lookup in an export-labelled group whose first lookup was tested; not a whole-CFG proof')

    imports = {n: h['imported_calls'](pe, ['PSSkills', 'gCSkills_PS']) for n, pe in modules.items()}
    counts = {n: dict(imports=len(v['imports']), export_groups=len(v['calls']),
                     sites=sum(len(s) for g in v['calls'].values() for s in g.values()),
                     tail_jumps=sum(s['tail_jump'] for g in v['calls'].values() for sites in g.values() for s in sites))
              for n, v in imports.items()}
    assert [(counts[n]['imports'], counts[n]['export_groups'], counts[n]['sites'], counts[n]['tail_jumps'])
            for n in ('Script.dll', 'scripts/Script_Game.dll')] == [(7, 15, 21, 6), (18, 102, 221, 0)]
    # All 34 named thin getters/setters use reviewed fixed indices and delegate to the generic
    # wrapper's presence checks. A generic caller's arbitrary index is outside this proof.
    indices = [0, 5, 1, 6, 2, 3, 4, *range(7, 34)]
    for i, index in enumerate(indices):
        for start, prefix, target in [(0x1e7980, b'', 0x2350f0),
                                      (0x1e7ba0, bytes.fromhex('458bc8448bc2'), 0x235180)]:
            rva = start + i * 16
            argument = b'\x33\xd2' if index == 0 else b'\xba' + struct.pack('<I', index)
            assert raw('Script.dll', rva, len(prefix + argument)) == prefix + argument
            jump = rva + len(prefix + argument)
            check('Script.dll', jump, 'e9')
            assert jump + 5 + struct.unpack('<i', raw('Script.dll', jump + 1, 4))[0] == target

    for site, target in {0x7f77c2: 0x9a4fc8, 0x7f7846: 0x7efab0, 0x7efb17: 0x9780d0,
                         0x887a39: 0x977d30, 0x89e410: 0x977d30, 0x8b5c44: 0x977b60,
                         0x971b99: 0x977b60}.items():
        direct(site, target)
    check('Game.dll', 0x9a4fed, '4885c9751c')  # RTTI itself is null-safe, downstream config isn't.
    inherited = {0xc8: 'SharedBase.dll!?OnNotifyPropertyValueChangedExitEx@bCObjectBase@@',
                 0x1f0: 'Engine.dll!?OnEnterProcessingRange@eCEntityPropertySet@@',
                 0x1f8: 'Engine.dll!?OnExitProcessingRange@eCEntityPropertySet@@',
                 0x248: 'Engine.dll!?OnProcess@eCEntityPropertySet@@',
                 0x250: 'Engine.dll!?OnPostRead@eCEntityPropertySet@@',
                 0x278: 'Engine.dll!?OnUpdatedWorldMatrix@eCEntityPropertySet@@'}
    pe = modules['Game.dll']
    for slot, symbol in inherited.items():
        target = struct.unpack('<Q', raw('Game.dll', 0xf50ff0 + slot, 8))[0] - pe.base
        check('Game.dll', target, 'ff25')
        iat = target + 6 + struct.unpack('<i', raw('Game.dll', target + 2, 4))[0]
        assert pe.iat[iat].startswith(symbol)
    # Named PC_Hero base-change script hook and its achievement consumer are distinct from
    # the optional native callback pointer. Do not infer how that pointer is registered.
    for site, text in [(0x4786d4, 'OnPlayer_Change_SkillBase'), (0x977bbe, 'PC_Hero')]:
        check('Game.dll', site, '488d15')
        target = site + 7 + struct.unpack('<i', raw('Game.dll', site + 3, 4))[0]
        assert pe.cstr(pe.off(target)) == text
    for site in (0x4786eb, 0x977c30):
        check('Game.dll', site, '488d0d')
        assert site + 7 + struct.unpack('<i', raw('Game.dll', site + 3, 4))[0] == 0x127f8a0
    imported('Game.dll', 0x4786f2, '??0eCScriptProxyScript@@')
    imported('Game.dll', 0x977c37, '??ReCScriptProxyScript@@')
    imported('scripts/Script_Game.dll', 0xdeb07, '?OnHandleSkillBaseChange@Achievement@@')
    for site, symbol in {0xd8132: '?GetProtection@PSSkills@@', 0xd819e: '?GetProtection@PSSkills@@',
                         0xb22de: '?SetLevel@PSSkills@@', 0xb22ef: '?SetLearnPoints@PSSkills@@',
                         0xb2300: '?SetHitPointsMax@PSSkills@@', 0xb2311: '?SetHitPoints@PSSkills@@',
                         0x1b797c: '?SetLevel@PSSkills@@', 0x1b7991: '?SetHitPointsMax@PSSkills@@',
                         0x1b79a3: '?SetHitPoints@PSSkills@@', 0xdcf8e: '?GetTotal@PSSkills@@',
                         0xdcfa0: '?SetHitPoints@PSSkills@@'}.items():
        imported('scripts/Script_Game.dll', site, symbol)
    report = dict(module_sha256=hashes, type_id=86, lookup_counts={n: len(v) for n, v in lookups.items()},
                  narrow_counts={n: len(v) for n, v in narrow.items()}, expanded_sites=extras, lookups=lookups,
                  guarded_script_groups=len(first), fixed_index_wrapper_pairs=len(indices),
                  imported_call_counts=counts, imported_calls=imports, pinned_imports=imported_sites,
                  inherited_slots={hex(k): v for k, v in inherited.items()},
                  checked_bytes={n: {hex(k): v for k, v in sites.items()} for n, sites in BYTES.items()},
                  runtime_semantics=dict(missing_total_and_base=-1, negative_protection='DoDamage cancels computed damage',
                      setters='native callbacks, PC_Hero script/achievement event and max HP/MP coupling; raw OnRead does not call setters',
                      save='Native save version >2 restores both arrays, overwriting current base/modifiers; <=2 reads neither'),
                  scope='Constant EDX/zero-based LEA type86 -> vtable+0x198 CALL or imported GetPropertySet, gaps128/256 agree, gap16 misses GetStyle. IAT PSSkills/gCSkills_PS includes static FindNextSkill. Nullable tail accessor and 34 fixed-index getter/setter pairs pinned separately. Cached/inlined/computed-ID accesses, arbitrary generic indices, runtime reachability and complete caller CFG remain outside this proof; export labels/pdata fragments are not function boundaries. No edit authorization.',
                  summary='Skills: 30 Game/35 Script lookups; six Game results used without local test (one via nullable RTTI); 17 guarded Script groups, 34 fixed-index wrapper pairs; 21 Script IAT sites and 221 Script_Game sites/102 labels. Missing GetTotal=-1; negative protection cancels damage; native setters and saves have distinct effects.')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n')
    print(report['summary'])


if __name__ == '__main__':
    main()
