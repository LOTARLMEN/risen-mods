"""Read-only Rev.2045 Dialog/embedded skill-range wire and accessor evidence."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct

OFFSETS = {
    'EndDialogTimestamp': 0x20, 'SaleModifier': 0x24, 'PurchaseModifier': 0x28,
    'TradeEnabled': 0x2c, 'TeachEnabled': 0x2d, 'TeachSkills': 0x30,
    'TalkedToPlayer': 0x40, 'PartyEnabled': 0x41, 'MobEnabled': 0x42,
    'SlaveryEnabled': 0x43, 'PickedPocket': 0x44,
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    pe_type = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    catalogue = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    saved = json.loads((root / 'rust/risen-formats/data/savegame-sets-rev2045.json').read_text())
    hashes = {'Game.dll': catalogue['module_sha256']['Game.dll'],
              'SharedBase.dll': 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'}
    assert saved['module_sha256']['Game.dll'] == hashes['Game.dll']
    profiles = [p for p in saved['profiles'] if p['class_name'] == 'gCDialog_PS']
    assert profiles == [dict(type_id=55, class_name='gCDialog_PS', encoding='Object',
                             module='Game.dll', vtable_rva=0xf33e50,
                             type_getter_rva=0x8d45c0, relevance_getter_rva=0x8d4570)]
    modules = {name: pe_type(str(args.game / 'bin' / name)) for name in hashes}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[name], name
    game, shared = modules['Game.dll'], modules['SharedBase.dll']

    def check(pe, rva, code):
        raw = bytes.fromhex(code)
        assert pe.d[pe.off(rva):pe.off(rva) + len(raw)] == raw, hex(rva)

    def thunk(pe, rva, symbol):
        check(pe, rva, 'ff25')
        iat = rva + 6 + struct.unpack_from('<i', pe.d, pe.off(rva + 2))[0]
        assert pe.iat[iat] == symbol, pe.iat[iat]

    for rva, prefix, symbol in [
        (0x8d45a0, '4883ec28488bca488d542440', 'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEAG@Z'),
        (0x8d4580, '4883ec28488bcaba01000000', 'SharedBase.dll!??6bCOStream@@QEAAAEAV0@G@Z'),
    ]:
        check(game, rva, prefix)
        check(game, rva + 12, 'ff15')
        iat = rva + 18 + struct.unpack_from('<i', game.d, game.off(rva + 14))[0]
        assert game.iat[iat] == symbol
        check(game, rva + 18, 'b0014883c428c3')
    for rva, code in {0x8d45d0: 'b801000000c3', 0x8d45c0: 'b837000000c3',
                      0x8d4570: 'b802000000c3'}.items():
        check(game, rva, code)
    defaults = {0x8d45f1: 'c7432000000000', 0x8d45fc: 'c743240000803f',
                0x8d4603: 'c743280000803f', 0x8d460a: '66c7432c0000',
                0x8d4614: 'c7434000000000', 0x8d461b: 'c6434400'}
    for rva, code in defaults.items():
        check(game, rva, code)
    slots = {0x08: 0x8d45d0, 0x48: 0x8d45a0, 0x50: 0x8d4580,
             0x160: 0x782021, 0x168: 0x782027, 0x170: 0x8d4570, 0xa8: 0x78279b}
    assert game.exports[0xf33e50] == '??_7gCDialog_PS@@6B@'
    for slot, target in slots.items():
        assert struct.unpack_from('<Q', game.d, game.off(0xf33e50 + slot))[0] == game.base + target
    # No Dialog-specific save codec or legacy migration: both are inherited methods.
    thunk(game, 0x782021, 'Engine.dll!?ReadSaveGame@eCEntityPropertySet@@UEAA?AW4bEResult@@AEAVbCIStream@@@Z')
    thunk(game, 0x782027, 'Engine.dll!?WriteSaveGame@eCEntityPropertySet@@UEAA?AW4bEResult@@AEAVbCOStream@@@Z')
    thunk(game, 0x78279b, 'SharedBase.dll!?HandleDeprecatedProperty@bCObjectBase@@UEAA_NAEBVbCString@@0AEAVbCIStream@@@Z')
    check(shared, 0x7d290, '32c0c3')
    for pe in modules.values():
        assert not re.search(rb'(?<![A-Za-z0-9_])gETradeCategory(?![A-Za-z0-9_])', pe.d)

    exports = (root / 'notes/exports/Game.txt').read_text(encoding='utf-8-sig')
    rows = re.findall(r'^([0-9a-f]+)\t(\?Access([^@]+)@gCDialog_PS@@[^\t]+)\t', exports, re.M)
    assert {name for _, _, name in rows} == set(OFFSETS)
    accessors = []
    for text, symbol, name in rows:
        rva = int(text, 16)
        assert symbol.encode() + b'\0' in game.d
        check(game, rva, '488d41' + f'{OFFSETS[name]:02x}' + 'c3')
        accessors.append(dict(field=name, rva=hex(rva), offset=hex(OFFSETS[name])))

    # gCSkillRange inherits bCObjectBase's u16 201 class-data reader/writer. Its min/max
    # members and the inherited Skill enum are registered at +0x18/+0x1c/+0x08.
    assert game.exports[0xeb5138] == '??_7gCSkillRange@@6B@'
    for slot, target, symbol in [
        (0x48, 0x78275f, 'SharedBase.dll!?OnRead@bCObjectBase@@MEAA_NAEAVbCIStream@@@Z'),
        (0x50, 0x782765, 'SharedBase.dll!?OnWrite@bCObjectBase@@MEAA_NAEAVbCOStream@@@Z'),
    ]:
        assert struct.unpack_from('<Q', game.d, game.off(0xeb5138 + slot))[0] == game.base + target
        thunk(game, target, symbol)
    check(shared, 0x7b8e0, '4883ec28b8c9000000488bca668944243841b802000000488b02488d542438ff5008b0014883c428c3')
    check(shared, 0x7b910, '4883ec2833c0488bca668944243841b802000000488b02488d542438ff5008b0014883c428c3')
    for rva, code in {0x499c70: '488d4118c3', 0x4a6350: '488d411cc3',
                      0x499a90: '488d4108c3',
                      0x975291: 'c705cd37930018000000',
                      0x975385: 'c705193793001c000000',
                      0x975b40: 'c7052e2e930008000000'}.items():
        check(game, rva, code)

    report = dict(module_sha256=hashes, class_version=1, type_id=55, save_relevance=2,
                  post_initialize_defaults={hex(k): v for k, v in defaults.items()},
                  slots={hex(k): hex(v) for k, v in slots.items()}, accessors=accessors,
                  legacy_trade_category='absent native enum; base deprecated handler returns false',
                  skill_range='base OnRead/OnWrite u16 201; min/max +0x18/+0x1c; Skill +0x08',
                  summary='Dialog v1/type55/u16-only; 7 slots, 11 accessors, embedded gCSkillRange base codec checked')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(report['summary'])


if __name__ == '__main__':
    main()
