"""Read-only Rev.2045 proof for gCLock_PS edits: lifecycle slots and every native Lock consumer."""
import argparse
import bisect
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct

GETPS = re.compile(rb'\xba\x38\x00\x00\x00(?:\x48\x8b[\xc8-\xcf])?\x41?\xff[\x90-\x97]\x98\x01\x00\x00')
# Script_Game.dll functions importing PSLock (all read the Lock of an entity passed to them).
CONSUMERS = {
    'CanInteract_Magic_Lock', 'CanInteract_Player_Keyhole', 'CanOpenLock', 'Interact_Magic_Lock',
    'Interact_Player_Keyhole', 'Interact_Player_SwingDoor', 'LockPickLoop',
    'OnGetMagicOpenFocusPriority', 'PreInteract_Player_Chest', 'Unlock', 'UseLockPick',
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
    vtable = 0xf319e0
    assert game.exports[vtable] == '??_7gCLock_PS@@6B@'
    slots = []
    for slot, symbol in [
        (0x128, '?IsVisual@eCEntityPropertySet@@'),
        (0x138, '?IsPhysicRelevant@eCEntityPropertySet@@'),
        (0x1f0, '?OnEnterProcessingRange@eCEntityPropertySet@@'),
        (0x240, '?GetBoundary@eCEntityPropertySet@@'),
        (0x278, '?OnUpdatedWorldMatrix@eCEntityPropertySet@@'),
    ]:
        target = struct.unpack_from('<Q', game.d, game.off(vtable + slot))[0] - game.base
        at = game.off(target)
        assert game.d[at:at + 2] == b'\xff\x25'
        imported = game.iat[target + 6 + struct.unpack_from('<i', game.d, at + 2)[0]]
        assert imported.startswith('Engine.dll!' + symbol)
        slots.append(dict(offset=hex(slot), target=hex(target), imported=imported))
    for rva, code in [(0x8d1420, 'b838000000c3'), (0x8d1330, 'b801000000c3')]:  # type 0x38, save-relevant
        assert game.d[game.off(rva):game.off(rva) + 6] == bytes.fromhex(code), hex(rva)

    def getps_sites(pe):
        out = []
        for name, _, va, rs, ro in pe.secs:
            if name.startswith(b'.text'):
                out += [(va + m.start(), va + m.end()) for m in GETPS.finditer(pe.d[ro:ro + rs])]
        return out

    # Game.dll: one GetPropertySet(Lock) outside gCLock_PS - the lockpick GUI reads Difficulty
    # (+0x38) of its target entity after a null check.
    assert getps_sites(game) == [(0x86e281, 0x86e290)]
    at = game.off(0x86e290)
    assert game.d[at:at + 3] == bytes.fromhex('4885c0') and game.d[at + 9:at + 12] == bytes.fromhex('8b4038')
    script = modules['Script.dll']
    exports = sorted(script.exports.items())
    keys = [k for k, _ in exports]
    accessors = {}
    for site, call_end in getps_sites(script):
        name = exports[bisect.bisect_right(keys, site) - 1][1]
        assert 'PSLock@@' in name, name
        # Every PSLock accessor null-checks its first lookup (absent Lock reads 0); a second
        # lookup of the same set only runs after that check succeeded.
        after = script.d[script.off(call_end):script.off(call_end) + 5]
        assert name in accessors or after[:3] == bytes.fromhex('4885c0') and after[3] in (0x74, 0x0f), (name, after.hex())
        accessors.setdefault(name, 0)
        accessors[name] += 1
    assert len(accessors) == 10, accessors
    sg = modules['scripts/Script_Game.dll']
    lock_imports = {rva for rva, n in sg.iat.items() if 'PSLock' in n}
    sg_exports = sorted(sg.exports.items())
    sg_keys = [k for k, _ in sg_exports]
    consumers = set()
    for name, _, va, rs, ro in sg.secs:
        if not name.startswith(b'.text'):
            continue
        for m in re.finditer(rb'\xff\x15', sg.d[ro:ro + rs]):
            rva = va + m.start()
            if rva + 6 + struct.unpack_from('<i', sg.d, ro + m.start() + 2)[0] in lock_imports:
                symbol = sg_exports[bisect.bisect_right(sg_keys, rva) - 1][1]
                consumers.add(symbol[1:symbol.index('@@')])
    assert consumers == CONSUMERS, consumers ^ CONSUMERS
    # Interact_Player_SwingDoor: Status 0 (Locked, also returned for a missing Lock) takes the
    # locked branch, so a door without Lock can never be opened.
    at = sg.off(0x114b7d)
    assert sg.d[at:at + 2] == b'\xff\x15'
    assert 'PropertyStatus@PSLock' in sg.iat[0x114b83 + struct.unpack_from('<i', sg.d, at + 2)[0]]
    assert sg.d[sg.off(0x114b87):sg.off(0x114b87) + 4] == bytes.fromhex('85c0753f')
    report = dict(module_sha256=expected, vtable=hex(vtable), slots=slots,
                  game_dll_lock_lookups=['0x86e281 lockpick GUI, Difficulty only, null-checked'],
                  script_dll_accessors=accessors, script_game_consumers=sorted(consumers),
                  swing_door_missing_lock='0x114b87: Status 0 / missing Lock -> locked branch',
                  summary='5 inherited lifecycle slots; type 0x38, save-relevant; 1 Game.dll + 10 null-safe '
                          'Script.dll accessors; 11 Script_Game consumers; missing Lock reads as Locked')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(report['summary'])


if __name__ == '__main__':
    main()
