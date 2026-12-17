"""Verify Rev.2045 Navigation StartPosition and the mounted position census."""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import runpy
import struct


SCRIPT_GAME = "scripts/Script_Game.dll"
SPANS = {
    "Game.dll": (
        (0x499DC0, "488d4150c3", "Return the Navigation StartPosition at +0x50"),
        (0x4A8AB3, "488d159ed5a000488bf9ff90b00000008b03488d158cd5a0008947504533c08b4304488bcf8947548b4308894758488b07488b5c24304883c4205f48ffa0b80000",
         "Copy the three StartPosition components between property notifications"),
        (0x92B860, "8b4a0883e903747783f9010f85ec000000", "Select the entity listener's add/remove branches"),
        (0x92B8DF, "488bcbff15b8f218004885c0747048391f740d", "Require the attached owner and this set for event 3"),
        (0x92B90B, "4c8d0d76778300c744242000000000488bc84c8d05248f7e0033d2e89d9607004885c07510e8ab12b9ff488bc8488bd3e8800cfdff",
         "Register Navigation for a non-template owner"),
        (0x9745E0, "0fb68110010000c3", "IsGameRunning reads the session flag at +0x110"),
        (0x8FC66F, "e82c9cbbff4885c00f8436010000e81e9cbbff0fb680100100003c010f8522010000",
         "Require a running session for position seeding"),
        (0x8FC759, "f30f1047500f57c90f2ec17a377535f30f1047540f2ec17a2b7529f30f1047580f2ec17a1f751d488bcfff1517e41b00488bc8ff15eee51b00488bd0488bcfe803c3baff",
         "Seed StartPosition from the owner's world position only if all three components compare equal to zero"),
        (0x9303D2, "33ed4885c0742a488bcfff15bea71800488bc8ff1595a918008b08898f300200008b4804898f34020000f30f104008eb0a4889af300200000f57c0488d9fe80100004889742430f30f11873802000048896f50896f58",
         "GameReset refreshes the separate +0x230 vector and clears StartPosition to positive zero"),
        (0x930801, "48896f50896f58", "Invalidate also clears StartPosition"),
        (0x931FB3, "e8d8e7ffff", "The default constructor calls Invalidate"),
        (0x931D4D, "e83eeaffff4533c0488bd7488bceff1527b61800", "The copy constructor calls Invalidate before reflected CopyFrom"),
        (0x92B830, "41b10133d2450fb6c1e9d2a40000", "OnPostCopy calls the separate Reset method"),
        (0x935F4C, "488bcfff154b4c1800488b7424484885c0742a488bcfff15384c1800488bc8ff150f4e18008b08898f300200008b4804898f34020000f30f104008eb0a4c89a7300200000f57c0f30f118738020000",
         "Reset refreshes the separate +0x230 vector from the world position"),
        (0x92C0D9, "e8d2420000837b6800", "Save post-read calls GameReset"),
        (0x92C129, "e882420000837b6800", "Project post-read calls GameReset"),
        (0x92C19B, "b8280000000fb7d048897c2440488bcbff15b70f1900488d4e50488bd3ff15621519008b565c488bcbff157e241900",
         "Write v40, StartPosition and the adjacent CurrentRoutine index"),
        (0x92C3EB, "488d5550ff157b0d1900488d4e50488bd7ff1526131900488d565c488bcfff1511201900",
         "Read the version, StartPosition and CurrentRoutine before the post-read hook"),
        (0x974108, "e893c2b4ff488bc8488d5530ff15d66c1400", "The session's start-position command resolves a configured entity name"),
        (0x97427B, "e8f0c7ffff488d4e48ff1586851400488bd84885c07416488bcfff15656b1400488bcb488d5030ff15e8801400",
         "After creating the player, set its world position from the configured entity matrix"),
        (0x87B19C, "e83ff0110033d2488bcde8f58b0f00488bcde8ad8e0f00", "Restart the world, start the session and call its start-position command"),
    ),
    "Script.dll": (
        (0x229AC0, "48895c2408574883ec20488bd9488bfa488b094885c9741f488b01ba05000000ff90980100004885c0740c488bd7488bc8ff15911d0700",
         "The script assignment resolves Navigation and forwards to its setter"),
        (0x229B10, "40534883ec20488b09488bda4885c97424488b01ba05000000ff90980100004885c074118b4850890b8b48548b4058894308894b04488bc34883c4205bc3",
         "The script getter copies the three components when Navigation resolves"),
        (0x20D1DA, "488b0fff1525cf0800eb06ff1505f20800488bd0488d4c2430ff15fff10800f30f10442460488bc3f30f104c2464f30f1103f30f10442468f30f114308f30f114b04",
         "The script GetPosition takes the translation row of the world matrix"),
    ),
    SCRIPT_GAME: (
        (0xDED4B, "488b0d965c1200488d542460488bd8ff15605e1200488d4c245884c07420488d542428ff15cc481200448bc3488d542428488d4c2458ff15b1481200eb0e448bc3488d542460ff15b1481200",
         "StartGotoRoutine uses StartPosition when the current destination entity is none"),
        (0x198AA9, "ff1591ab0600f30f1045bbf30f1055b7f30f104dbff30f59d2f30f59c0f30f59c9f30f58d00f57c0f30f58d10f2ed07a487546488d55a7488d4d67ff151ea20600488bd0488d4d67ff1571bc0600",
         "ZS_Ambient seeds StartPosition from the actor's position when the squared length compares equal to zero"),
        (0x198B62, "f30f1175df498bd7488945cf488d4dc7f30f117de3f3440f1145e7c645c70148c745d700000000895deb48c745ef01000000ff15169a0600",
         "ZS_Ambient passes the selected position to the native goto instruction"),
        (0x198F58, "ff15e2a606000f28de488d55b74c8bc0488d4d67ff15feb70600", "ZS_Ambient_Loop samples a random navigation point around StartPosition"),
        (0x199C38, "ff15029a0600488d15abc70c00488d4d77ff15f9b30600488bd0488d4d67ff15cc940600488d4d67ff1562af060084c00f858d000000",
         "ZS_AmbientObserve reads StartPosition and checks the on-destination flag"),
        (0x199CA1, "f30f1175df498bd7488945cf488d4dc7f30f117de3f3440f1145e7c645c70148c745d700000000c745eb0100000048c745ef01000000ff15d3880600",
         "ZS_AmbientObserve passes StartPosition to the native goto instruction"),
    ),
}
REGISTRATIONS = {
    "Script": {"StartGotoRoutine": 0xDEC70},
    "AIState": {"ZS_Ambient": 0x1987E0, "ZS_Ambient_Loop": 0x198E70, "ZS_AmbientObserve": 0x1999F0},
}


def mounted_summary(owners):
    assert owners["files"] == 3092 and len(owners["caches"]) == 2
    data = owners["start_position"]
    assert data["authored"] == {
        "layer": {"states": {"positive zero": 2253},
                  "compared_to_owner_position": {"different values": 2248, "same bits": 5}},
        "template": {"states": {"positive zero": 443},
                     "compared_to_owner_position": {"different values": 1, "same bits": 442}},
    }
    assert len(data["saves"]) == 8
    assert set(data["refusals"]) == {"use mounted world position", "use another finite position"}
    assert all(reason.endswith("gCNavigation_PS: structural dependency policy not reviewed")
               for reason in data["refusals"].values())
    saved, states, bindings, against_authored, against_world = (Counter() for _ in range(5))
    for row in data["saves"].values():
        count = sum(row["states"].values())
        assert count == sum(row["owners"].values())
        for key in ("compared_to_authored", "compared_to_mounted_world_position"):
            assert sum(row[key].values()) == row["owners"]["matched owners"]
        saved[row["world"]] += count
        states.update(row["states"])
        bindings.update(row["owners"])
        against_authored.update(row["compared_to_authored"])
        against_world.update(row["compared_to_mounted_world_position"])
    assert saved == {"World": 10980, "EditorPlay01": 1}
    assert bindings == {"matched owners": 10977, "missing owner": 4}
    assert states == {"finite nonzero": 3228, "positive zero": 7753}
    assert against_authored == {"different values": 3227, "same bits": 7750}
    assert against_world == {"different values": 7840, "same bits": 3137}
    return dict(authored=data["authored"], saved_by_world=saved, saved_states=states,
                compared_to_authored=against_authored, compared_to_mounted_world_position=against_world,
                owner_bindings=bindings, refusals=data["refusals"])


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
    guide = runpy.run_path(str(root / "tools/check-navigation-guide-walk.py"))
    catalogue = root / "rust/risen-formats/data/savegame-sets-rev2045.json"
    hashes = json.loads(catalogue.read_text())["module_sha256"]
    hashes.update({"Script.dll": "40b5a9334d136b2e87231afefce211838c5dfe7d063f0edc55834bb6ef5a4549",
                   SCRIPT_GAME: domain["SCRIPT_GAME_SHA"]})
    spans = {**SPANS, "Engine.dll": routines["SPANS"]["Engine.dll"]}
    modules = {name: pe_type(args.game / "bin" / name) for name in spans}
    sites = {}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[name], name
        sites[name] = {}
        for at, encoded, role in spans[name]:
            code = bytes.fromhex(encoded)
            off = pe.off(at)
            assert pe.d[off:off + len(code)] == code, (name, hex(at))
            sites[name][hex(at)] = dict(bytes=encoded, role=role)

    game = modules["Game.dll"]
    assert game.cstr(game.off(0xEB6058)) == "StartPosition"
    assert game.cstr(game.off(0x1163088) + 16) == ".?AVeCTemplateEntity@@"
    assert game.cstr(game.off(0x1113BB8) + 16) == ".?AVgCSession@@"
    for slot, target in routines["SLOTS"].items():
        actual, = struct.unpack_from("<Q", game.d, game.off(routines["VTABLE"] + slot))
        assert actual == game.base + target, (hex(slot), hex(actual))
    script = modules[SCRIPT_GAME]
    tables, count = consumers["registrations"](script, domain["GETTER"])
    assert sum(map(len, tables.values())) == count == 1867
    registrations = {table: {name: script.exports[at] for name, at in names.items()}
                     for table, names in REGISTRATIONS.items()}
    for table, names in registrations.items():
        assert {name: tables[table][name] for name in names} == names
    accesses = consumers["imported_calls"](script, "PropertyStartPosition@PSNavigation")
    assert sorted(accesses.values()) == [
        ["call 0x198af1"], ["call 0xded6e", "call 0x198aa9", "call 0x198f58", "call 0x199c38"],
    ]
    frames = {**guide["SAVE_FUNCTIONS"], "game_reset": routines["RESET"]}
    save_functions = {name: guide["checked_function"](game, frame) for name, frame in frames.items()}
    mounted = mounted_summary(json.loads(args.owners.read_text(encoding="utf-8-sig")))
    report = dict(module_sha256=hashes, sites=sites, registrations=registrations,
                  script_accesses=accesses, save_functions=save_functions, mounted=mounted)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"Navigation StartPosition: {sum(map(len, sites.values()))} spans, "
          f"{sum(mounted['saved_by_world'].values())} saved records and {len(mounted['refusals'])} refusals")


if __name__ == "__main__":
    main()
