"""Read-only Rev.2045 Party admin semantics and consumers; bounded static scans, not an edit authorization."""
import argparse
import bisect
import collections
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct


# Constant type 64 in EDX (no later EDX load), then imported eCEntity::GetPropertySet or a
# call/tail jump through entity vtable+0x198 (PSParty::operator-> uses the jump).
def lookup_pattern(gap):
    return re.compile(rb'\xba\x40\x00\x00\x00(?:(?!\xba).){0,' + str(gap).encode() +
                      rb'}?(\xff\x15(.{4})|\x41?\xff[\x90-\x97\xa0-\xa7]\x98\x01\x00\x00)', re.S)


def text_sections(pe):
    return [(va, pe.d[ro:ro + rs]) for name, _, va, rs, ro in pe.secs if name.startswith(b'.text')]


def export_at(pe, rva):
    keys = sorted(pe.exports)
    index = bisect.bisect_right(keys, rva) - 1
    assert index >= 0, hex(rva)
    return pe.exports[keys[index]]


def lookups(pe):
    def scan(gap):
        result = {}
        for va, data in text_sections(pe):
            for m in lookup_pattern(gap).finditer(data):
                if m[2] is not None:
                    target = va + m.start(1) + 6 + struct.unpack('<i', m[2])[0]
                    if '!?GetPropertySet@eCEntity@@' not in pe.iat.get(target, ''):
                        continue
                result[va + m.start()] = export_at(pe, va + m.start())
        return result
    found = scan(16)
    assert found.keys() == scan(128).keys(), 'wider scan found additional sites: review required'
    return {hex(rva): symbol for rva, symbol in sorted(found.items())}


def imported_calls(pe, fragment):
    imports = {rva: symbol for rva, symbol in pe.iat.items() if fragment in symbol}
    result = collections.defaultdict(lambda: collections.defaultdict(list))
    for va, data in text_sections(pe):
        for m in re.finditer(rb'\xff[\x15\x25]', data):
            rva = va + m.start()
            target = rva + 6 + struct.unpack_from('<i', data, m.start() + 2)[0]
            if target in imports:
                assert data[m.start() + 1] == 0x15, hex(rva)  # no tail-jump callers reviewed
                result[imports[target]][export_at(pe, rva)].append(hex(rva))
    return imports, result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    pe_type = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    catalogue = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    expected = {'Game.dll': catalogue['module_sha256']['Game.dll'],
                'Script.dll': '40b5a9334d136b2e87231afefce211838c5dfe7d063f0edc55834bb6ef5a4549',
                'scripts/Script_Game.dll': 'f38f333910b7f171f8eb9a99936b5386c78dd758c3283e93a2b6a3f32e1d2383'}
    modules = {name: pe_type(str(args.game / 'bin' / name)) for name in expected}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == expected[name], name
    game = modules['Game.dll']

    def raw(rva, count):
        return game.d[game.off(rva):game.off(rva) + count]

    sites = []

    def check(rva, code, meaning):
        assert raw(rva, len(bytes.fromhex(code))) == bytes.fromhex(code), (hex(rva), meaning)
        sites.append(dict(rva=hex(rva), bytes=code, meaning=meaning))

    def imported(rva, symbol, meaning):
        check(rva, 'ff15', meaning)
        assert game.iat[rva + 6 + struct.unpack('<i', raw(rva + 2, 4))[0]] == symbol, (hex(rva), meaning)

    def call(rva, target, meaning):
        check(rva, 'e8', meaning)
        assert rva + 5 + struct.unpack('<i', raw(rva + 1, 4))[0] == target, (hex(rva), meaning)

    query, release, new_name, set_name = 0x94fef0, 0x94fd90, 0x94fbe0, 0x950b70
    admin_names = [n for n in game.exports.values() if '@gCPartyAdmin@@' in n]
    assert not any(n.startswith(('?OnRead@', '?OnWrite@')) for n in admin_names), 'admin persistence'
    check(0x950330, 'c20000', 'gCPartyAdmin::StaticConstructor registers no properties')
    for rva, meaning in [(0x94f986, 'Invalidate frees only the party pointer array at +0x18'),
                         (0x94f9da, 'Destroy frees only the party pointer array at +0x18')]:
        check(rva, '488d5918', meaning)
    check(0x70727a, 'ff15', 'admin singleton from a module lookup')
    module_lookup = game.iat[0x70727a + 6 + struct.unpack('<i', raw(0x70727a + 2, 4))[0]]
    assert module_lookup.startswith('Engine.dll!?FindModule@eCModuleAdmin@@'), module_lookup

    # GetNewPartyName: "<entity name>_<n>" or "PartyAdmin_<n>", first n not used by any party.
    assert game.string_at(0xe2b8e4) == '"%s_%d"' and game.string_at(0xe30618) == '"PartyAdmin_%d"'
    check(0x94fc4f, '488d15', 'format "%s_%d" from the owner entity name')
    check(0x94fd0b, '488d15', 'format "PartyAdmin_%d" without an entity')
    imported(0x94fca4, 'SharedBase.dll!??8bCString@@QEBA_NAEBV0@@Z', 'name uniqueness test')

    # ReleaseParty: remove the member, delete an empty party; an invalid proxy deletes it outright.
    imported(0x94fdd4, 'SharedBase.dll!??8bCString@@QEBA_NAEBV0@@Z', 'case-sensitive name match')
    check(0x94fe0e, '84c0747c', 'invalid proxy -> delete the party without member checks')
    check(0x94fe5f, '8379180075', 'party deleted only when the member count reaches 0')

    # SetPartyName: same name no-op; release; nonempty name -> QueryParty.
    imported(0x950b90, 'SharedBase.dll!??8bCString@@QEBA_NAEBV0@@Z', 'same name is a no-op')
    call(0x950bd9, release, 'release the current party')
    imported(0x950bf5, 'SharedBase.dll!?IsEmpty@bCString@@QEBA_NXZ', 'empty name only leaves')
    call(0x950c29, query, 'nonempty name joins via QueryParty')

    # AddToParty: generated party for a partyless owner, then the target's Party PS joins by name.
    call(0x9507c5, new_name, 'partyless owner gets a generated party name')
    call(0x9507f9, query, 'owner creates/joins the generated party')
    check(0x950879, 'ba40000000', 'target Party PS lookup (type 64)')
    call(0x9508c2, set_name, 'target joins by name')
    check(0x9508d7, 'b001', 'returns true even without a target Party PS')

    # SetPartyLeaderEntity: non-member leader leads its own party and this PS joins it.
    call(0x950934, new_name, 'partyless owner gets a generated party name')
    call(0x950968, query, 'owner creates/joins the generated party')
    check(0x9509da, '894320', 'member leader -> leader index at party+0x20')
    check(0x9509f9, 'ba40000000', 'leader Party PS lookup (type 64)')
    call(0x950a12, 0x9508f0, 'leader PS becomes leader of its own party')
    call(0x950a61, set_name, 'join the leader party by name / leave on an invalid proxy')

    call(0x950663, query, 'SetEntity re-queries the bound party name with the new owner')
    check(0x9506a6, '837a0804', 'entity event type 4')
    call(0x9506d6, set_name, 'event type 4 for this PS leaves the party')
    check(0x9519f2, '48634820', 'GetPartyLeaderEntity reads the leader index at party+0x20')
    check(0x951a05, '48c1e204', '16-byte member proxy entries')

    found = {name: lookups(pe) for name, pe in modules.items()}
    assert {name: len(s) for name, s in found.items()} == {
        'Game.dll': 12, 'Script.dll': 33, 'scripts/Script_Game.dll': 0}
    game_kinds = collections.Counter(s.split('@')[0] + '@' + s.split('@')[1] for s in found['Game.dll'].values())
    assert game_kinds == {'?AreConditionsFulfilled@gCInfo': 7, '?PrepareExecute@gCRuntimeInfo': 1,
                          '?FindWay@gCNavigationMapNavigator': 1, '?RunFreeNavigation@gCNavigation_PS': 1,
                          '?AddToParty@gCParty_PS': 1, '?SetPartyLeaderEntity@gCParty_PS': 1}, game_kinds
    script_imports, script_calls = imported_calls(modules['Script.dll'], 'Party')
    assert len(script_imports) == 11
    assert sum(len(v) for c in script_calls.values() for v in c.values()) == 17
    party_imports = [s for s in script_imports.values() if '@gCParty_PS@@' in s]
    assert len(party_imports) == 10
    game_imports, game_calls = imported_calls(modules['scripts/Script_Game.dll'], 'Party')
    assert not any('@gCParty_PS@@' in s for s in game_imports.values())
    call_count = sum(len(v) for c in game_calls.values() for v in c.values())
    callers = {caller for c in game_calls.values() for caller in c}
    assert len(game_imports) == 14 and call_count == 99, (len(game_imports), call_count)

    report = dict(
        module_sha256=expected, sites=sites, lookups=found, game_lookup_kinds=dict(game_kinds),
        script_imports=sorted(script_imports.values()),
        script_calls={k: dict(v) for k, v in script_calls.items()},
        script_game_imports=sorted(game_imports.values()),
        script_game_calls={k: dict(v) for k, v in game_calls.items()},
        script_game_callers=len(callers),
        admin=dict(persistent=False, parties='pointer array +0x18 (data +0x20, count +0x28)',
                   party='name +8, member proxies +0x10 (16-byte entries, count +0x18), leader index +0x20'),
        limits=[
            'Only constant EDX type64 + GetPropertySet import or vtable+0x198 call/jmp; gap16 = gap128.',
            'Nearest export is an address label, not a claim of the containing C++ method.',
            'Runtime party behaviour, script control flow and savegame effects are not executed.',
        ],
        summary=f'Party: admin not persistent; Game12 lookups, Script33 lookups/17 calls to 11 imports, '
                f'Script_Game {call_count} calls to 14 PSParty/PSDialog imports from {len(callers)} functions',
    )
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(report['summary'])


if __name__ == '__main__':
    main()
