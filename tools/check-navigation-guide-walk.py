"""Verify Rev.2045 guide movement and the authored and saved Navigation census."""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import runpy


SCRIPT_GAME = "scripts/Script_Game.dll"
SPANS = {
    "Game.dll": (
        (0x4A90D0, "488d81e8000000c3", "Return the Navigation mode container at +0xe8"),
        (0x4A90E0, "48895c2408574883ec20488b01488bda4533c0488d1566d0a000488bf9ff90b00000008b4308488d1553d0a0008987f00000004533c0488b07488bcf488b5c24304883c4205f48ffa0b80000",
         "Write the Navigation mode at +0xf0 between property notifications"),
        (0x4B2263, "8b4308488d15f33ea000898790000000", "The separate Quest setter stores its mode at +0x90"),
        (0x931BD4, "488986e80000008b05836395008986f0000000", "Initialize the container and default mode in the copy constructor"),
        (0x931E3A, "488987e80000008b051d6195008987f0000000", "Initialize the container and default mode in the ordinary constructor"),
        (0x9332F8, "488d1511ff4c00488d4d38ff1557b21800488d5538c7054d4c950002000000",
         "Set the constructor default to the registered Run code 2"),
        (0x96F32F, "ba05000000488bc84c8b0041ff9098010000488987b00000004885c07439488d4f10ff15a1ba1400ba15000000488bc84c8b0041ff9098010000488b8fb0000000488987b80000004885c07519",
         "Resolve the actor's Navigation and CharacterMovement sets before starting"),
        (0x96FC60, "488379080074aee884f6ffff84c074d4", "Begin the extended goto with sAIGotoStart"),
        (0x96F9E5, "418b4e24bb0400000085c9741683e901740a83f90275118d5903eb0cbb03000000eb05bb02000000488b8fb80000008bd3e88541f8ff488b87b000000033d28998b8020000",
         "Convert Sneak, Walk, Run and Sprint to movement modes 2, 3, 4 and 5; set the actual and wished modes"),
        (0x92C0D9, "e8d2420000837b6800", "Call GameReset after reading saved Navigation"),
    ),
    "Script.dll": (
        (0x229880, "488b094885c97433488b01ba05000000ff90980100004885c07420488d0dce481a0048894c2420488d5424208b0f894c2428488bc8ff15c51f0700",
         "Resolve Navigation and forward the script assignment to the native setter"),
        (0x2298D0, "4883ec28488b094885c9741e488b01ba05000000ff90980100004885c0740b8b80f00000004883c428c333c04883c428c3",
         "Read the stored Navigation enum or return zero for a missing actor or set"),
    ),
    SCRIPT_GAME: (
        (0x83C04, "488d15b51b1e00488d4c2430ff1532141800488d542430488d0dceb72400ff1510e41700",
         "Construct the SetCurrentDestinationPoint script proxy"),
        (0xE588C, "488bf9498be9", "Preserve the fourth argument of StartGuidePlayer"),
        (0xE5922, "488d0dc79a1e00488bd04c8bc3ff15fbc61100488d542448896c2448488d4c2450ff15ffdf1100488d542448c744244806000000488d4c2450ff158fd91100",
         "Set the destination, assign the argument as GuideWalkMode, and set PartyMemberType to PlayerGuide"),
        (0xE5A21, "488d4c2450ff15a4d4110083f806740f488d4c2428ff1554ef110033dbeb2633db488d542448488d4c2450895c2448ff159ad81100",
         "StopGuidePlayer clears the PlayerGuide party type"),
        (0xC32DF, "b201488d4c2468ff1594fe1300488d542478488d4c2468ff15f4181400488d15edcc1500488d4c2420ff153a1d1400488bd0488d4c2468ff158cf91300",
         "The guide callback can stop the goto and switch to the waiting state"),
        (0xC33DE, "488d4c2470488d94248000000048897c2440ff158a161400", "Get the guide's current destination"),
        (0xC345C, "488d4c2470ff1529fd1300488d942480000000", "Read the guide's mode in ZS_GuidePlayer_Loop"),
        (0xC3492, "448bcfc744242001000000488bd04c8bc3488bcee845edffff4c8bcd48897424204d8bc6488d15fbe12000488bcdff15baf01300",
         "Supply the mode and destination as arguments to the registered AI function"),
        (0xC2212, "418bf94d8bf0ff15fafd1300498b16488d4b30ff15edfd13008b442450488bce89431c897b18",
         "Store the goto argument's entity proxies and mode at +0x18"),
        (0xC3617, "488d1582ca1500488d8c2488000000ff151c1a1400488d942488000000488d0d7de02000ff1537ef1300",
         "Bind the guide loop's function proxy to _AI_Goto_Ext"),
        (0xA7A9F, "448b67184585e47517", "Read the mode from the _AI_Goto_Ext argument"),
        (0xA7AEE, "448965dc897de0c745e400000000ff15aeaa1500", "Pass the mode to the native goto instruction at argument +0x24"),
        (0xC3035, "f30f5835efc41b0033d20f2fc60f97c283c202ff153a011400",
         "The separate follower loop derives a mode from distance before calling the updater"),
    ),
}
SAVE_FUNCTIONS = {
    "write_v40": (0x92C170, 0x255, "d6b00648d27e86d0ac5d1edd5659d5144000bafcff5de80aafcd5799c0845dca"),
    "read": (0x92C3D0, 0x47D, "444d37a59d1704d45186b51b0a78cc26f93cc51b5a9924774caad88e034eb8bd"),
}
REGISTRATIONS = {
    "Script": {"SetCurrentDestinationPoint", "StartGuidePlayer", "StopGuidePlayer"},
    "AIState": {"ZS_GuidePlayer", "ZS_GuidePlayer_Loop", "ZS_GuidePlayer_Wait"},
    "AICallback": {"OnGuidePlayer"},
    "AIFunction": {"_AI_Goto_Ext"},
}


def checked_function(pe, frame):
    start, size, digest = frame
    off = pe.off(start)
    assert hashlib.sha256(pe.d[off:off + size]).hexdigest() == digest
    return dict(rva=hex(start), size=size, sha256=digest)


def mounted_summary(owners):
    assert owners["files"] == 3092 and len(owners["caches"]) == 2
    guide = owners["guide_walk"]
    authored = Counter()
    for frame, counts in guide["authored_frames"].items():
        kind = frame.split("/")[0]
        assert set(counts) == {"2"}, (frame, counts)
        authored[kind] += counts["2"]
    assert authored == {"layer": 2253, "template": 443}
    assert guide["absent_peers"] == {"layer": {}, "template": {"gCCharacterMovement_PS": 1}}
    assert set(guide["refusals"]) == {"2 -> 0", "2 -> 1", "2 -> 3"}
    assert all(reason.endswith("gCNavigation_PS: structural dependency policy not reviewed")
               for reason in guide["refusals"].values())
    assert len(guide["saves"]) == 8
    saved, bindings = Counter(), Counter()
    for row in guide["saves"].values():
        assert row["checked_v40_records"] == sum(row["owners"].values())
        assert row["matched_authored_modes"] == {"2": row["owners"].get("matched owners", 0)}
        saved[row["world"]] += row["checked_v40_records"]
        bindings.update(row["owners"])
    assert saved == {"World": 10980, "EditorPlay01": 1}
    assert bindings == {"matched owners": 10977, "missing owner": 4}
    return dict(authored=authored, absent_peers=guide["absent_peers"], checked_v40_records=saved,
                owner_bindings=bindings, refusals=len(guide["refusals"]))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--game", type=Path, required=True)
    parser.add_argument("--owners", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    pe_type = runpy.run_path(str(root / "tools/pe_disasm.py"))["PE"]
    consumers = runpy.run_path(str(root / "tools/check-gameplay-routine-consumers.py"))
    domain = runpy.run_path(str(root / "tools/check-gameplay-routine-domain.py"))
    routines = runpy.run_path(str(root / "tools/check-navigation-routines.py"))
    catalogue = root / "rust/risen-formats/data/savegame-sets-rev2045.json"
    hashes = {
        "Game.dll": json.loads(catalogue.read_text())["module_sha256"]["Game.dll"],
        "Script.dll": "40b5a9334d136b2e87231afefce211838c5dfe7d063f0edc55834bb6ef5a4549",
        SCRIPT_GAME: domain["SCRIPT_GAME_SHA"],
    }
    modules = {name: pe_type(args.game / "bin" / name) for name in SPANS}
    sites = {}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[name], name
        sites[name] = {}
        for at, encoded, role in SPANS[name]:
            code = bytes.fromhex(encoded)
            off = pe.off(at)
            assert pe.d[off:off + len(code)] == code, (name, hex(at))
            sites[name][hex(at)] = dict(bytes=encoded, role=role)

    game = modules["Game.dll"]
    assert game.cstr(game.off(0xEB6160)) == "GuideWalkMode"
    assert game.cstr(game.off(0xE03210)) == "gEWalkMode_Run"
    script = modules[SCRIPT_GAME]
    assert script.cstr(script.off(0x2200A0)) == "_AI_Goto_Ext"
    assert script.cstr(script.off(0x2657C0)) == "SetCurrentDestinationPoint"
    tables, table_count = consumers["registrations"](script, domain["GETTER"])
    assert sum(map(len, tables.values())) == table_count == 1867
    registrations = {table: {name: tables[table][name] for name in sorted(names)}
                     for table, names in REGISTRATIONS.items()}
    assert registrations["AICallback"]["OnGuidePlayer"] == "0xc3210"
    expected_exports = {
        "SetCurrentDestinationPoint": 0x197570,
        "StartGuidePlayer": 0xE5880,
        "StopGuidePlayer": 0xE5990,
        "ZS_GuidePlayer": 0xC30F0,
        "ZS_GuidePlayer_Loop": 0xC3350,
        "ZS_GuidePlayer_Wait": 0xC3670,
        "_AI_Goto_Ext": 0xA76E0,
    }
    for table in ("Script", "AIState", "AIFunction"):
        assert registrations[table] == {name: script.exports[expected_exports[name]]
                                        for name in registrations[table]}
    guide_access = consumers["imported_calls"](script, "GuideWalkMode")
    assert sorted(guide_access.values()) == [["call 0xc3461"], ["call 0xe5943"]]
    goto_updates = consumers["imported_calls"](script, "UpdateGotoMovementMode")
    assert list(goto_updates.values()) == [["call 0xc3048"]]
    save_frames = {name: checked_function(game, frame) for name, frame in SAVE_FUNCTIONS.items()}
    save_frames["game_reset"] = checked_function(game, routines["RESET"])
    mounted = mounted_summary(json.loads(args.owners.read_text(encoding="utf-8-sig")))
    report = dict(module_sha256=hashes, sites=sites, registrations=registrations,
                  guide_access=guide_access, goto_updates=goto_updates, save_frames=save_frames,
                  mounted=mounted)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"Navigation guide movement: {sum(map(len, sites.values()))} spans, "
          f"{sum(mounted['authored'].values())} authored sets and "
          f"{sum(mounted['checked_v40_records'].values())} saved records")


if __name__ == "__main__":
    main()
