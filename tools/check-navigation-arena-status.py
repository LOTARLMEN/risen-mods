"""Verify Rev.2045 Arena defaults, runtime consumers and relevance-2 save dispatch."""

import argparse
import hashlib
import json
from pathlib import Path
import runpy
import struct


SCRIPT_GAME = "scripts/Script_Game.dll"
SPANS = {
    "Game.dll": (
        (0x8D2E00, "33ffa801", "Initialize the default enum value to zero"),
        (0x8D2F2B, "893dfb559b00", "Store None as the class default"),
        (0x8D2DD4, "8b0552579b00894328", "Copy the class default to Status +0x28"),
        (0x8D2D84, "8b05a2579b00894728", "The copy constructor initializes the same field before copying"),
        (0x8D2F14, "488d155d204f00", "Register the None enum label"),
        (0x8D2FB0, "488d1581204f00", "Register the Running enum label"),
        (0x8D2FE1, "c744242801000000", "Register Running with value 1"),
        (0x8D2C40, "b802000000c3", "Arena returns save relevance 2"),
        (0x8D2C50, "4883ec28488bcaba01000000ff1506a51e00b0014883c428c3",
         "The class-specific writer emits version 1 only"),
        (0x8D2C70, "4883ec28488bca488d542440ff15eea41e00b0014883c428c3",
         "The class-specific reader consumes a version word without assigning Status"),
        (0x8D2CB0, "b832000000c3", "Arena property-set type is 50"),
        (0x4AF7E3, "8b4308488d153772a000894728", "Status setter copies the enum into +0x28"),
        (0x957827, "83782801751b", "Quest OnLeave compares Status with Running"),
        (0x957922, "83782801755d", "The delivery branch in Quest OnLeave also checks Running"),
        (0x95EB19, "ba32000000ff9098010000488bd84885c0", "Quest SetStatus resolves Arena by type 50"),
        (0x95EB86, "83bec800000001488d15907e5500488b00488bcb410f94c64533c0",
         "Compute arena Running from quest status equal to 1"),
        (0x95EBA7, "44897328", "Write the calculated arena status at +0x28"),
    ),
    "Script.dll": (
        (0x2190FB, "ba32000000ff90980100004885c07420", "The PSArena setter resolves type 50"),
        (0x219125, "ff152d1e0800", "Call the Game Status setter"),
        (0x21914F, "ba32000000ff90980100004885c074088b40284883c428c3",
         "The PSArena getter reads Status at +0x28"),
        (0x219167, "33c04883c428c3", "The PSArena getter returns zero when Arena is missing"),
    ),
    "Engine.dll": (
        (0x6B0660, "b001c3", "Arena's inherited IsPersistable returns true"),
        (0x6B08D0, "c20000", "Arena's inherited OnPostRead leaves Status alone"),
        (0x6A06B8, "ff9070010000488b16488bce8bd8ff92180100003c01",
         "Read relevance and require a persistable set"),
        (0x6A0709, "83fb020f8552010000488bd6488d4c2430", "Relevance 2 constructs an object accessor"),
        (0x6A07B9, "488d542430498bcdff1589401600", "Write a full object through the accessor"),
        (0x6A0864, "83fb010f8543010000", "Relevance 1 takes the separate class save branch"),
        (0x6A090F, "41ff9068010000", "Invoke the class WriteSaveGame slot for relevance 1"),
        (0x6A0D7C, "4c8b80980100000f85c6030000", "Read the current set through the type lookup"),
        (0x6A0DC2, "4d85f60f8420020000498b06498bceff907001000083f8020f8554010000",
         "Skip a missing current set and route a relevance-2 match to object restore"),
        (0x6A0E2A, "498b07488d55cf498bcfff9090010000488d55cf488d4ddfff15c8451600488d55df498bccff15eb391600",
         "Remove the current class and read the incoming full object"),
        (0x6A0E62, "488bd0498bcfff9780010000", "Attach the deserialized set"),
        (0x6A0F34, "83f8010f85fa000000498b06498bd4498bceff9060010000",
         "Invoke the class ReadSaveGame slot for relevance 1"),
        (0x6A1021, "41ff5108", "Consume the saved payload when the current set is missing"),
        (0x6A1060, "0fb7c7498b0cc6488b01ff9050020000", "Call OnPostRead on restored objects"),
    ),
    SCRIPT_GAME: (
        (0xC4DE9, "ff15e9e3130083f8017423488d4d28ff1522fe1300488d4d28ff1510fe1300",
         "An attack-state branch stops and resumes the routine when the arena is idle"),
        (0x196D19, "ff15b9c4060083f80175078bf0e906080000",
         "SelectRoutineDestination takes an early success path for a running arena"),
        (0x198197, "ff153bb006003bc67558488d15e0da0c00",
         "SelectRoutineTask selects ZS_Arena when the arena is running"),
    ),
}

SLOTS = (
    ("Game.dll", 0xF32A38, {
        0x118: (0x781FF7, "IsPersistable@eCEntityPropertySet"),
        0x160: (0x782021, "ReadSaveGame@eCEntityPropertySet"),
        0x168: (0x782027, "WriteSaveGame@eCEntityPropertySet"),
        0x170: (0x8D2C40, "GetSaveGameRelevance@gCArena_PS"),
        0x250: (0x7820BD, "OnPostRead@eCEntityPropertySet"),
    }),
    ("Engine.dll", 0x9CFCB0, {
        0x180: (0x6A4EE0, "AddPropertySet@eCEntity"),
        0x190: (0x6A5160, "RemovePropertySet@eCEntity"),
        0x198: (0x6A5220, "GetPropertySet@eCEntity"),
    }),
)


def slot_symbols(modules):
    report = {}
    for module, table, slots in SLOTS:
        pe = modules[module]
        report[module] = {}
        for slot, (expected, name) in slots.items():
            target = struct.unpack_from("<Q", pe.d, pe.off(table + slot))[0] - pe.base
            assert target == expected, (module, hex(slot))
            off = pe.off(target)
            code = pe.d[off:off + 6]
            symbol = pe.iat[target + 6 + struct.unpack_from("<i", code, 2)[0]] if code[:2] == b"\xff\x25" else pe.exports[target]
            assert name in symbol, (module, hex(slot), symbol)
            report[module][hex(slot)] = {"target": hex(target), "symbol": symbol}
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--game", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    pe_type = runpy.run_path(str(root / "tools/pe_disasm.py"))["PE"]
    helper = runpy.run_path(str(root / "tools/check-gameplay-damage-door-consumers.py"))
    domain = runpy.run_path(str(root / "tools/check-gameplay-routine-domain.py"))
    catalogue = root / "rust/risen-formats/data/property-set-types-rev2045.json"
    hashes = json.loads(catalogue.read_text())["module_sha256"]
    hashes.update({"Script.dll": "40b5a9334d136b2e87231afefce211838c5dfe7d063f0edc55834bb6ef5a4549",
                   SCRIPT_GAME: domain["SCRIPT_GAME_SHA"]})
    modules = {name: pe_type(args.game / "bin" / name) for name in hashes}
    sites = {}
    for module, digest in hashes.items():
        pe = modules[module]
        assert hashlib.sha256(pe.d).hexdigest() == digest, module
        sites[module] = {}
        for at, code, meaning in SPANS[module]:
            off = pe.off(at)
            assert pe.d[off:off + len(bytes.fromhex(code))].hex() == code, (module, hex(at))
            sites[module][hex(at)] = {"bytes": code, "role": meaning}

    game = modules["Game.dll"]
    for at, label in ((0xDC4F78, "gEArenaStatus_None"), (0xDC5038, "gEArenaStatus_Running")):
        assert game.cstr(game.off(at)) == label
    script_game = modules[SCRIPT_GAME]
    assert script_game.cstr(script_game.off(0x265C88)) == "ZS_Arena"
    calls = helper["imported_calls"](script_game, ["PSArena"])
    read_sites = sorted(int(site["rva"], 16) for functions in calls["calls"].values()
                        for name, reads in functions.items() if "PropertyStatus@PSArena" in name for site in reads)
    assert read_sites == [0xC4DE9, 0x196D19, 0x198197], read_sites
    assert all("operator=" not in name and not name.startswith("Script.dll!??4")
               for name in calls["imports"].values())

    report = dict(module_sha256=hashes, sites=sites, virtual_slots=slot_symbols(modules), stock_script_imports=calls)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"Arena Status: {sum(map(len, sites.values()))} instruction spans, 8 virtual slots, 3 stock script reads")


if __name__ == "__main__":
    main()
