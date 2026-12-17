"""Verify Rev.2045 Navigation water dispatch and resolve authored callback names."""

import argparse
import hashlib
import json
from pathlib import Path
import runpy


SCRIPT_GAME = "scripts/Script_Game.dll"
HANDLERS = {
    "OnEnterWater_Player": 0x1450B0,
    "OnLeaveWater_Player": 0x145330,
    "OnWater_Player": 0x145570,
    "PlayerInDeepWater": 0x1457D0,
    "PlayerInFlatWater": 0x145B30,
    "CheckAutoLootWater": 0x146220,
}
SPANS = {
    "Game.dll": (
        (0x4A8983, "488d15a6d6a000488bf9ff90b0000000488d4f20488bd3ff15c81a6100",
         "Assign OnEnterWater at +0x20 through the property setter"),
        (0x4A89E3, "488d1556d6a000488bf9ff90b0000000488d4f30488bd3ff15681a6100",
         "Assign OnLeaveWater at +0x30 through the property setter"),
        (0x4A8A53, "488d15f6d5a000488bf9ff90b0000000488d4f40488bd3ff15f8196100",
         "Assign OnWater at +0x40 through the property setter"),
        (0x931DB4, "488d4f20488907ff15cf871800488d4f30ff15c5871800488d4f40ff15bb871800",
         "Default-construct the three proxy objects"),
        (0x932124, "c7050ab0960020000000", "Register the entry property at +0x20"),
        (0x93225D, "c70511af960030000000", "Register the exit property at +0x30"),
        (0x932396, "c70518ae960040000000", "Register the sustained-contact property at +0x40"),
        (0x3D7404, "488d152db6a200488d4c2430ff154a716e00488d542430488d0d8e76e800ff1578316e00",
         "Construct the separate CheckAutoLootWater proxy"),
        (0x92BF88, "410fb686180100000f57c0410f2f86cc010000400f97c74084ff0f849300000084c0755f",
         "Compare depth with zero and branch on previous contact"),
        (0x92BFB8, "498d8eb8010000488bd8ff15d0ed1800f3410f2c8ecc0100004c8bc0488bd3488bf04c63f9488d0dcc2a93004d8bcfff15a3eb1800",
         "On entry, dispatch CheckAutoLootWater with actor, last water entity and signed truncated depth"),
        (0x92BFED, "498d4e20ff1551f0180084c00f84860000004d8bcf498d4e204c8bc6eb71",
         "Dispatch OnEnterWater with the same arguments if its script resolves"),
        (0x92C00B, "498d4e40ff1533f0180084c0746c", "For continued contact, require a valid OnWater script"),
        (0x92C025, "498d8eb8010000488bd8ff1563ed1800498d4e40eb32",
         "Pass the last water entity to the continued-contact callback"),
        (0x92C03B, "84c07446498d4e30ff15ffef180084c07438",
         "For exit, require previous contact and a valid OnLeaveWater script"),
        (0x92C059, "498d8eb8010000488bd8ff152fed1800498d4e30f3410f2c96cc0100004c8bc04c63ca488bd3ff150beb1800",
         "Dispatch the selected callback with actor, last water entity and signed truncated depth"),
        (0x92C08D, "4188be18010000", "Store the newly sampled contact flag after dispatch"),
        (0x8FD08B, "f3450f1186cc010000", "A contact hit stores depth on Navigation"),
        (0x8FD0AE, "498d8eb8010000488d542420ff15c8d41b00",
         "A contact hit stores the water entity on Navigation"),
        (0x8FD0CB, "488d7748488bceff1580e01b0084c07435",
         "The water-zone contact path has its own OnContact proxy"),
        (0x92C2A2, "0fb69618010000488bcbff159e231900", "Save the previous-contact flag"),
        (0x92C501, "488d9618010000488bcfff15171f1900", "Read the previous-contact flag"),
        (0x93067C, "488d8fb801000033d2ff1515a71800", "GameReset clears the last water entity"),
        (0x93069B, "4088af18010000", "GameReset clears the previous-contact flag"),
    ),
    "Engine.dll": (
        (0x6B5A07, "48c7410800000000488901488bc1c3", "A default script proxy has no script record"),
        (0x6B5402, "ff1588e814004c8b03488bcb3c017411488d54242041ff104c8b03488bcb488bf8488b530841ff5008488d4c242048897b08",
         "The script proxy reader queries a present nonempty name and stores the resulting record"),
        (0x6B543C, "488b03488bcb488b5308ff500848897b08", "An absent proxy clears the record"),
        (0x6B58E6, "ff15b4fb1400488d4c2440ff1589fa1400", "The Script table lookup trims both ends"),
        (0x6B5978, "ff15cae3140084c0750b488b5b384885db75e533db",
         "Use an exact name comparison and return no record on a miss"),
        (0x6B5770, "488b41084885c0740a48837818007403b001c332c0c3",
         "IsScriptValid requires both the registered record and its function pointer"),
    ),
    SCRIPT_GAME: (
        (0x1451D8, "ff15aaed0b00", "The player entry script looks up the water effect"),
        (0x145234, "ff1556ed0b00", "The entry script starts the effect"),
        (0x145294, "ff1516ed0b00", "The entry script resets the water emitter"),
        (0x145458, "ff152aeb0b00", "The player exit script looks up the water effect"),
        (0x1454B4, "ff15d6ea0b00", "The exit script starts the effect"),
        (0x145514, "ff1596ea0b00", "The exit script destroys the emitter"),
        (0x14560E, "ff1584e90b00", "For continued contact, get the emitter"),
        (0x14566F, "ff1543e90b00", "Enable the emitter"),
        (0x145692, "ff1510e90b00", "Update the particle rate"),
        (0x1456A0, "ff15fae20b00488d1533ee0f00", "Move the emitter and prepare PlayerInDeepWater"),
        (0x1456DF, "4d8bce4c8bc7488bc8488bd3ff153fc90b00", "Forward the water arguments to PlayerInDeepWater"),
        (0x145708, "4885db757c4981fe6affffff7f67488d15abed0f00",
         "After a zero result, consider PlayerInFlatWater at depth <= -150"),
        (0x14574F, "4d8bce4c8bc7488bc8488bd3ff15cfc80b00", "Forward the water arguments to PlayerInFlatWater"),
        (0x1462B6, "ff1554e90b00488bc8488d5528ff15f7e80b00", "CheckAutoLootWater compares the actor with the player"),
        (0x1462DE, "84db0f85d7000000488d4d28ff1560d20b0084c00f84c5000000488d4d28ff1596e80b0083f80c0f85b2000000",
         "Skip the player and require an actor with ScriptRoutine AI mode 12"),
    ),
}


def mounted_summary(owners, scripts):
    assert owners["files"] == 3092 and len(owners["caches"]) == 2
    data = owners["water_callbacks"]
    total = sum(data["frames"].values())
    legacy = sum(n for frame, n in data["frames"].items() if frame.split("/")[1] == "1")
    fields = ("OnEnterWater", "OnLeaveWater", "OnWater")
    assert total == 2696 and legacy == 62 and set(data["fields"]) == set(fields)
    assert set(data["refusals"]) == {f"{field}/{kind}" for field in fields for kind in ("activate", "clear")}
    owners_by_field = {}
    resolved, unresolved = {}, {}
    for field, stats in data["fields"].items():
        assert total == sum(stats.values()) and legacy == stats.get("field absent", 0)
        assert stats == {"field absent": 62, "proxy absent": 2630, "named": 4}, (field, stats)
        names = data["named"].get(field, {})
        assert sum(map(len, names.values())) == stats.get("named", 0)
        resolved[field] = {}
        unresolved[field] = {}
        for name, rows in names.items():
            assert name == name.strip(), repr(name)
            if name in scripts:
                resolved[field][name] = len(rows)
            else:
                unresolved[field][name] = rows
        activation = data["refusals"][f"{field}/activate"]
        assert activation["before"] is None and activation["proposed"] == f"{field}_Player"
        clear = data["refusals"][f"{field}/clear"]
        assert clear["before"] == f"{field}_Player" and clear["proposed"] is None
        assert resolved[field] == {f"{field}_Player": 4} and not unresolved[field]
        rows = names[f"{field}_Player"]
        assert all(row["name"] == "PC_Hero" for row in rows)
        assert sum(row["source"].lower().endswith(".lrent") for row in rows) == 3
        assert sum(row["source"].lower().endswith(".tple") for row in rows) == 1
        owners_by_field[field] = {(row["source"], row["entity"]) for row in rows}
    assert all(owners_by_field[field] == owners_by_field[fields[0]] for field in fields)
    for probe in data["refusals"].values():
        assert probe["reason"].endswith("gCNavigation_PS: structural dependency policy not reviewed")
    return dict(frames=data["frames"], fields=data["fields"], resolved=resolved, unresolved=unresolved,
                refusal_count=len(data["refusals"]))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--game", required=True, type=Path)
    parser.add_argument("--owners", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    pe_type = runpy.run_path(str(root / "tools/pe_disasm.py"))["PE"]
    consumers = runpy.run_path(str(root / "tools/check-gameplay-routine-consumers.py"))
    domain = runpy.run_path(str(root / "tools/check-gameplay-routine-domain.py"))
    catalogue = root / "rust/risen-formats/data/savegame-sets-rev2045.json"
    hashes = json.loads(catalogue.read_text())["module_sha256"]
    hashes[SCRIPT_GAME] = domain["SCRIPT_GAME_SHA"]
    modules = {name: pe_type(args.game / "bin" / name) for name in hashes}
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
    assert game.cstr(game.off(0xE02A38)) == "CheckAutoLootWater"
    script = modules[SCRIPT_GAME]
    tables, count = consumers["registrations"](script, domain["GETTER"])
    scripts = tables["Script"]
    assert len(scripts) == 1238 and sum(map(len, tables.values())) == count == 1867
    handlers = {name: script.exports[at] for name, at in HANDLERS.items()}
    assert {name: scripts.get(name) for name in HANDLERS} == handlers
    authored = mounted_summary(json.loads(args.owners.read_text(encoding="utf-8-sig")), scripts)
    report = dict(module_sha256=hashes, sites=sites, script_table=len(scripts), handlers=handlers,
                  authored=authored)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"Navigation water callbacks: {sum(map(len, sites.values()))} spans, "
          f"{len(handlers)} registered handlers and {authored['refusal_count']} refusals")


if __name__ == "__main__":
    main()
