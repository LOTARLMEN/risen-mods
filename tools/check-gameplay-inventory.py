"""Read-only Rev.2045 proof for gCInventory_PS: layout/lifecycle bytes and every native Inventory lookup."""
import argparse
import bisect
import collections
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct

# GetPropertySet(0x1f) through the entity vtable (+0x198), both `mov edx,1Fh` and `lea edx,[reg+1Fh]`;
# up to 16 bytes of argument moves / register saves in between.
GETPS = re.compile(rb'(?:\xba\x1f\x00\x00\x00|\x8d[\x50-\x57]\x1f)(?:(?!\xba).){0,16}?\x41?\xff[\x90-\x97]\x98\x01\x00\x00', re.S)
# Game.dll functions that dereference the looked-up Inventory without a null check.
UNCHECKED = {
    0x858943: ('gCInventoryList::FilterStackIndex', '85ff78113b78387d'),  # cmp edi,[rax+38h]
    0x8cbe97: ('gCInventorySlot::DetachItemFromSkeleton', '488bc88bd5'),  # rcx = PS -> GetStackFromSlot
    0x8cc190: ('gCInventorySlot::AttachItemToSekelton', '8b5567488bc8'),
}
BYTES = {
    0x8c147e: 'b8d4000000',          # OnRead: version must be 212
    0x8c0330: 'b8d4000000c3',        # GetVersion 212
    0x8c1670: 'b802000000c3',        # GetSaveGameRelevance 2 (full object in saves)
    0x8c0190: '32c0c3',              # IsReferencedByTemplate false
    0x8c96c3: '8d41ff83f80d77',      # slot v3: keep index 1..14 only
    0x8cac96: '41f74658ffff1f00',    # stack load: drop Amount bits == 0
    0x8cece4: '488161580000e0ff',    # SetAmount: 21-bit Amount field
}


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
    assert sum(map(len, game_sites.values())) == 45, game_sites
    for end, (function, code) in UNCHECKED.items():
        assert any(end in sites and function.split('::')[1] in symbol for symbol, sites in game_sites.items()), function
        assert game.d[game.off(end):game.off(end) + len(code) // 2] == bytes.fromhex(code), function
    assert not lookups(modules['Engine.dll'])
    script_sites = lookups(modules['Script.dll'])
    # Script.dll: PSInventory accessors plus PSCastInfo::Consume, GUI2::OpenLoot and five lookups
    # inside other wrappers (body part, combat pose/mode, player stack/quick slot use). A scan showed
    # a null-checked lookup in every accessor and OpenLoot was reviewed by hand; not proven here.
    # The other wrappers test the result (`test rax,rax`, after an optional `mov reg,rax`).
    outside = sorted(s for s in script_sites if 'PSInventory@@' not in s)
    assert outside == ['?Consume@PSCastInfo@@QEAA_NAEAVEntity@@H@Z', '?GetBodyPart@PSAnimation@@AEAAPEAVeCBodyPart_PS@@W4gESlot@@@Z',
                       '?GetCombatMode@PSCombatSystem@@QEBA?AW4gECombatMode@@HH@Z', '?GetCombatPose@PSCombatSystem@@QEBA?AW4gECombatPose@@HH@Z',
                       '?OpenLoot@GUI2@@QEAA_NXZ', '?PlayerUseQuickSlot@PSInteraction@@QEAA_NH@Z', '?PlayerUseStack@PSInteraction@@QEAA_NH@Z'], outside
    script = modules['Script.dll']
    for symbol in outside[1:4] + outside[5:]:
        for end in script_sites[symbol]:
            code = script.d[script.off(end):script.off(end) + 6]
            assert code[:3] == b'\x48\x85\xc0' or code[3:] == b'\x48\x85\xc0', (symbol, hex(end))
    sg = modules['scripts/Script_Game.dll']
    sg_exports = sorted(sg.exports.items())
    sg_keys = [k for k, _ in sg_exports]

    def callers(pattern):
        imports = {rva for rva, n in sg.iat.items() if pattern in n}
        out = set()
        for name, _, va, rs, ro in sg.secs:
            if not name.startswith(b'.text'):
                continue
            for m in re.finditer(rb'\xff\x15', sg.d[ro:ro + rs]):
                rva = va + m.start()
                if rva + 6 + struct.unpack_from('<i', sg.d, ro + m.start() + 2)[0] in imports:
                    symbol = sg_exports[bisect.bisect_right(sg_keys, rva) - 1][1]
                    out.add(symbol[1:symbol.index('@@')])
        return out

    consumers = callers('PSInventory')
    # GUI2::OpenLoot opens the loot screen on the interaction target's Inventory.
    loot = sorted(callers('OpenLoot@GUI2'))
    assert len(consumers) == 354, len(consumers)
    interaction = sorted(c for c in consumers if c.split('_')[0] in ('CanInteract', 'Interact', 'PreInteract'))
    report = dict(
        module_sha256=expected,
        bytes={hex(k): v for k, v in BYTES.items()},
        game_dll_lookups={s: [hex(e) for e in v] for s, v in sorted(game_sites.items())},
        game_dll_unchecked={hex(k): v[0] for k, v in UNCHECKED.items()},
        script_dll_lookup_functions=len(script_sites),
        script_game_consumers=len(consumers),
        script_game_interaction_consumers=interaction,
        script_game_open_loot=loot,
        summary=f'version 212, save relevance 2; {sum(map(len, game_sites.values()))} Game.dll lookups, '
                f'3 unchecked (FilterStackIndex, Attach/DetachItemFromSkeleton); {len(script_sites)} Script.dll '
                f'lookup functions (PSInventory, PSCastInfo::Consume, GUI2::OpenLoot, 5 other wrappers); {len(consumers)} Script_Game consumers '
                f'({len(interaction)} interaction scripts), {len(loot)} OpenLoot callers')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(report['summary'])


if __name__ == '__main__':
    main()
