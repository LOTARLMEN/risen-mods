"""Read-only Rev.2045 proof for gCStateGraph_PS consumers: every native StateGraph lookup and the state names scripts use."""
import argparse
import bisect
import collections
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct

# GetPropertySet(0x50) through the entity vtable (+0x198); up to 16 bytes of argument moves in between.
GETPS = re.compile(rb'(?:\xba\x50\x00\x00\x00|\x8d[\x50-\x57]\x50)(?:(?!\xba).){0,16}?\x41?\xff[\x90-\x97]\x98\x01\x00\x00', re.S)
BYTES = {
    0x9836c0: 'b801000000c3',        # GetVersion 1
    0x981ad0: 'b801000000c3',        # GetSaveGameRelevance 1 (current state name only)
    0x97d979: '4885c074',            # TriggerState: target StateGraph null-checked
    0x97d98a: '3b432873',            # TriggerState: unknown state name skipped
    0x982f97: '4885c974',            # IsInState: no current state -> false
    0x982fbe: '3b432872',            # CanGoToState: unknown name -> false
    0x9845de: '3b432872',            # GoToState(name): unknown name -> false
    0x98461e: '3b432873',            # GetStateByName: unknown name -> null
}
METHODS = ('IsInState', 'CanGoToState', 'GoToState', 'ClearPath')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    pe_type = runpy.run_path(str(Path(__file__).with_name('pe_disasm.py')))['PE']
    expected = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())['module_sha256']
    expected['Script.dll'] = '40b5a9334d136b2e87231afefce211838c5dfe7d063f0edc55834bb6ef5a4549'
    expected['scripts/Script_Game.dll'] = 'f38f333910b7f171f8eb9a99936b5386c78dd758c3283e93a2b6a3f32e1d2383'
    modules = {name: pe_type(str(args.game / 'bin' / name)) for name in expected}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == expected[name], name
    game = modules['Game.dll']
    for rva, code in BYTES.items():
        assert game.d[game.off(rva):game.off(rva) + len(code) // 2] == bytes.fromhex(code), hex(rva)

    def lookups(pe):
        exports = sorted(pe.exports.items())
        keys = [k for k, _ in exports]
        out = collections.defaultdict(list)
        for name, _, va, rs, ro in pe.secs:
            if name.startswith(b'.text'):
                for m in GETPS.finditer(pe.d[ro:ro + rs]):
                    symbol = exports[bisect.bisect_right(keys, va + m.start()) - 1][1]
                    out[symbol].append(va + m.end())
        return out

    game_sites = lookups(game)
    # The only Game.dll lookup is the TriggerState action on its target entity (null-checked above).
    assert {s: v for s, v in game_sites.items()} == {
        '?TriggerState@gCStateGraphActionTriggerState@@IEAAXPEAVeCDynamicEntity@@@Z': [0x97d976]}, game_sites
    assert not lookups(modules['Engine.dll'])
    script = modules['Script.dll']
    script_sites = lookups(script)
    assert all('PSStateGraph@@' in s for s in script_sites), script_sites
    # Each accessor tests its first lookup (`test rax,rax; je` short/near, IsValid `setne al`) before calling into Game.dll.
    for symbol, sites in script_sites.items():
        first = script.off(min(sites))
        code = script.d[first:first + 5]
        assert code[:4] == bytes.fromhex('4885c074') or code in (bytes.fromhex('4885c00f84'), bytes.fromhex('4885c00f95')), symbol
    sg = modules['scripts/Script_Game.dll']
    sg_exports = sorted(sg.exports.items())
    sg_keys = [k for k, _ in sg_exports]
    imports = {rva: n for rva, n in sg.iat.items() if 'PSStateGraph' in n}
    ctor = {rva for rva, n in sg.iat.items() if n.endswith('??0bCString@@QEAA@PEBD@Z')}
    assert len(ctor) == 1, ctor
    get_entity = {rva for rva, n in sg.iat.items() if n.endswith('?GetEntity@Entity@@SA?AV1@VbCString@@@Z')}
    assert len(get_entity) == 1, get_entity

    def literal(rva):
        off = sg.off(rva)
        return sg.d[off:sg.d.index(b'\0', off)].decode('ascii')

    def argument(calls, i, rva):
        # A bCString argument built from a literal by the nearest preceding bCString(char const *)
        # call: `lea rdx,[rip+literal]` within 32 bytes before it (the nearest one).
        prior = [r for r, t in calls[:i] if t in ctor and rva - r < 48]
        if prior:
            start = prior[-1]
            window = sg.d[sg.off(start - 32):sg.off(start)]
            for j in range(len(window) - 7, -1, -1):
                if window[j:j + 3] == b'\x48\x8d\x15':
                    return literal(start - 32 + j + 7 + struct.unpack_from('<i', window, j + 3)[0])
        return None

    consumers = collections.defaultdict(lambda: collections.defaultdict(set))
    # Entities the consumers look up by name (Entity::GetEntity(bCString)): quest callbacks
    # address doors, gates and winches this way, invisible to data references.
    entities = collections.defaultdict(set)
    unresolved = []
    for name, _, va, rs, ro in sg.secs:
        if not name.startswith(b'.text'):
            continue
        calls = []
        for m in re.finditer(rb'\xff\x15', sg.d[ro:ro + rs]):
            rva = va + m.start()
            calls.append((rva, rva + 6 + struct.unpack_from('<i', sg.d, ro + m.start() + 2)[0]))
        for i, (rva, target) in enumerate(calls):
            symbol = sg_exports[bisect.bisect_right(sg_keys, rva) - 1][1]
            function = symbol[1:symbol.index('@@')]
            if target in get_entity:
                entities[function].add(argument(calls, i, rva))
                continue
            if target not in imports:
                continue
            method = next(m for m in METHODS if f'?{m}@PSStateGraph' in imports[target])
            if method == 'ClearPath':
                consumers[function][method].add('')
                continue
            text = argument(calls, i, rva)
            if text is None:
                unresolved.append(f'{function}:{method}@{rva:#x}')
            else:
                consumers[function][method].add(text)
    assert len(consumers) == 59, len(consumers)
    assert not unresolved, unresolved
    entities = {f: v for f, v in entities.items() if f in consumers}
    assert all(None not in v for v in entities.values()), entities
    entity_names = sorted(set().union(*entities.values()))
    names = collections.Counter(n for methods in consumers.values() for v in methods.values() for n in v if n)
    interaction = sorted(c for c in consumers if c.split('_')[0] in ('CanInteract', 'Interact', 'PreInteract', 'Telekinesis'))
    report = dict(
        module_sha256=expected,
        bytes={hex(k): v for k, v in BYTES.items()},
        game_dll_lookups={s: [hex(e) for e in v] for s, v in sorted(game_sites.items())},
        script_dll_lookups={s: [hex(e) for e in v] for s, v in sorted(script_sites.items())},
        script_game_consumers={f: {m: sorted(v) for m, v in sorted(ms.items())} for f, ms in sorted(consumers.items())},
        script_game_interaction_consumers=interaction,
        state_names=dict(names.most_common()),
        script_game_entity_lookups={f: sorted(v) for f, v in sorted(entities.items())},
        entity_names=entity_names,
        summary=f'version 1, save relevance 1; 1 Game.dll lookup (TriggerState, null-checked); '
                f'{sum(map(len, script_sites.values()))} Script.dll lookups in {len(script_sites)} PSStateGraph accessors, '
                f'all null-checked; unknown names fail closed; {len(consumers)} Script_Game consumers '
                f'({len(interaction)} interaction/telekinesis scripts), {len(names)} state names, '
                f'{len(entity_names)} entity names looked up by {len(entities)} consumers')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(report['summary'])


if __name__ == '__main__':
    main()
