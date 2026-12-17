"""Verify Rev.2045 Navigation position updates, NPC recovery and the mounted census."""

import argparse
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import runpy
import struct


GAME_SPANS = (
    (0x9337B0, "488d81a0000000c3", "Return the last usable position at +0xa0"),
    (0x4A8D53, "488d157ed3a000488bf9ff90b00000008b03488d156cd3a0008987a00000004533c08b4304488bcf8987a40000008b43088987a8000000488b07488b5c24304883c4205f48ffa0b80000",
     "The reflected setter copies the vector between property notifications"),
    (0x92B940, "488bcbff1557f21800488bc8ff152ef41800488bd0488bcbe8e3d3b7ff",
     "The attachment callback seeds the vector from the owner without writing a new area in this call"),
    (0x8FBDB7, "e8b4560000488d4d87ff15da1b1c00488bcf84c07428ff15cded1b00488bc8ff15a4ef1b00440fb64d674c8d4587488bd0488bcbe890910300",
     "Advanced navigation can record the current position and valid area"),
    (0x8FBE5F, "e84c5a0000837daf00488b75a74c8b75df0f8e7e000000488bceff15211b1c0084c07471450fb60e488d55ef4c8bc6488bcbe8ea900300",
     "The alternate advanced query can record its returned position and area"),
    (0x911A88, "e8e3f9feff488d4dc7ff1509bf1a0084c07415440fb64d7f4c8d45c7488d5597488bcbe8d0340200",
     "Standard travel records position and area on a valid map result"),
    (0x96E104, "ff1596f8140084c07419440fb64d674c8d451f488b8fb0000000488d577ce8596efcff",
     "The first script goto branch checks the ID before recording position and area"),
    (0x96E4B1, "e8ba2ff9ff488d4c2440ff15dff4140084c0741e440fb68c24900000004c8d442440488b8fb0000000488d577ce89d6afcff",
     "The second script goto branch also requires a valid map result"),
    (0x933810, "8991fc020000c3", "SetWantedNetIndex writes the transient network index"),
    (0x930230, "8b81fc020000c3", "GetWantedNetIndex reads the same transient index"),
    (0x933C6C, "e82f26b8ff4885c00f840a030000e82126b8ff0fb6801001000084c00f84f6020000",
     "NPC recovery requires a running session"),
    (0x933C8E, "488d8f80000000ff155d7118004885c00f85e0020000", "Skip recovery if the current area resolves"),
    (0x933CA4, "f30f1087a0000000f30f108fa4000000448b87fc020000f30f11442430f30f1087a8000000f30f11442438f30f114c2434",
     "Start with the last usable vector and read the wanted network index"),
    (0x933CDD, "4585c0784f8b97d000000033c985d27e43488b87c8000000443900740cffc14883c0103bca7cf1eb2bf30f104004f30f11442430f30f104808f30f114c2434f30f10400cf30f11442438c787fc020000ffffffff",
     "A matching visited entry supplies the candidate and clears the wanted index"),
    (0x933D31, "488b0d500d95004883c148ff15567018004c8d0d1f0b7e00c744242000000000488bc84c8d05ed0a7e0033d2e866120700488b17488bcf488bd8ff92f8000000483bc30f84f7010000488d8fb0000000ff15717018004885c00f84e1010000",
     "Exclude the player and require the last area proxy to resolve even when history supplied the vector"),
    (0x933D93, "ff15076e1800488bc8ff15de6f18004c8bc0488d542440488d4c2430ff1543981800ba01000000488d4c2440ff15439a1800f30f100d0bf562000f2fc8724c0f29b42490000000488bcff30f10742434ff15b76d1800488bc8ff158e6f1800f30f5c70040f5ac60f28b424900000000f540537f76200660f5ac8f30f10051bf562000f2fc10f8753010000",
     "Continue for a horizontal distance greater than 10 cm or a vertical difference of at least 100 cm"),
    (0x933E1E, "488b87780200004885c0752e488b07488bcfff90f8000000ba15000000488bc84c8b0041ff9098010000488987780200004885c00f841901000083b8780100000e0f8d0c010000488bc8e893fffaff3c010f84fc00000083bf30010000000f85ef00000080bf5c020000010f84e2000000488bcfff15086d1800488bd84885c00f84cd000000",
     "Require a movement set with mode below 14, an unfixed floor, clear internal gates and an attached owner"),
    (0x933EA4, "488d4c2450ff15e9951800488d542430488d4c2450ff1581991800488d542450488bcbff15937518004c8b03ba0d000000488bcb41ff90980100004885c074124c8b00488d542450488bc841ff90d0020000",
     "Set the owner and optional rigid body to a translation matrix at the candidate"),
    (0x933EF6, "488b03ba15000000488bcbff90980100004885c0740ab201488bc8e8aa0cfcff41b101488bcf450fb6c1410fb6d1e8e71d0000",
     "Stop movement and reset Navigation with all flags enabled"),
    (0x92CCBB, "483bc3488b5c2440740dbaffffffff488bcfe84e6f0000", "Leaving the processing range can try recovery for an NPC"),
    (0x92CE7B, "483bc3488b5c2440741d80bffa02000000750dbaffffffff488bcfe8856d0000c687fa02000000",
     "Entering the range skips recovery once if the save-read marker is set"),
    (0x919A7C, "488d0dcdcb4c00e878c0b8ffbaffffffff488bcee88ba10100", "A goto status correction can also try recovery"),
    (0x92C832, "c686fa02000001", "ReadSaveGame sets the one-shot range-entry marker"),
    (0x92FEAF, "83bfe0000000000f8561010000488d4d98ff15dada18003c010f854f010000",
     "An empty BackTrail uses the last usable position only if the last area ID passes IsValid"),
    (0x92FFAB, "f30f1087a8000000488d542460488b8778020000f30f1097a0000000f30f108fa4000000f30f1145b8f30f1155b0f30f114db48b887801000083b8d005000000f30f114424680f1045bc0f4dcec6458000f30f11542460894c247c488d8fd8000000f30f114c24640f1144246ce83316daff",
     "Append the last usable vector as the BackTrail seed"),
    (0x9306A2, "c787fc020000ffffffff", "The post-read reset clears the wanted network index"),
)


def mounted_summary(report):
    assert report["files"] == 3092 and len(report["caches"]) == 2
    data = report["last_usable_position"]
    layer, template = (data["authored"][kind] for kind in ("layer", "template"))
    assert layer["census"]["position_by_area_role"] == {
        "flag zone/absent": {"finite nonzero": 112},
        "flag zone/missing": {"finite nonzero": 2135, "positive zero": 6},
    }
    assert template["census"]["position_by_area_role"] == {
        "flag zone/missing": {"finite nonzero": 1, "positive zero": 442},
    }
    assert layer["compared_to_owner_position"] == {"same bits": 2250, "different values": 3}
    assert template["compared_to_owner_position"] == {"same bits": 443}
    assert set(data["refusals"]) == {"clear the position", "offset the owner position"}
    assert all(reason.endswith("gCNavigation_PS: structural dependency policy not reviewed")
               for reason in data["refusals"].values())
    assert len(data["saves"]) == 8
    states, against_authored = defaultdict(Counter), defaultdict(Counter)
    worlds, bindings, against_world = Counter(), Counter(), Counter()
    for row in data["saves"].values():
        count = 0
        for key, counts in row["census"]["position_by_area_role"].items():
            states[key].update(counts)
            count += sum(counts.values())
        assert sum(row["owners"].values()) == count
        for key, counts in row["compared_to_authored_by_area_role"].items():
            against_authored[key].update(counts)
        assert sum(row["compared_to_mounted_world_position"].values()) == row["owners"]["matched owners"]
        worlds[row["world"]] += count
        bindings.update(row["owners"])
        against_world.update(row["compared_to_mounted_world_position"])
    assert worlds == {"World": 10980, "EditorPlay01": 1}
    assert bindings == {"matched owners": 10977, "missing owner": 4}
    assert states == {
        "flag path/path": {"finite nonzero": 26},
        "flag zone/absent": {"finite nonzero": 189},
        "flag zone/zone": {"finite nonzero": 10766},
    }
    assert against_authored == {
        "flag path/path": {"different values": 14, "same bits": 12},
        "flag zone/absent": {"same bits": 189},
        "flag zone/zone": {"different values": 1391, "same bits": 9371},
    }
    assert against_world == {"different values": 1395, "same bits": 9582}
    return dict(authored=data["authored"], saves_by_world=worlds, saved_by_area_role=states,
                owners=bindings, compared_to_authored_by_area_role=against_authored,
                compared_to_mounted_world_position=against_world, refusals=data["refusals"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--game", required=True, type=Path)
    parser.add_argument("--owners", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    pe_type = runpy.run_path(str(root / "tools/pe_disasm.py"))["PE"]
    proxies = runpy.run_path(str(root / "tools/check-navigation-state-proxies.py"))["SPANS"]
    game_spans = GAME_SPANS + tuple(span for span in proxies["Game.dll"] if span[0] in {
        0x92C245, 0x92C4A4, 0x92C0D9, 0x935921, 0x93594C, 0x934F99, 0x934FD1, 0x934FE1,
    })
    spans = {
        "Game.dll": game_spans,
        "Engine.dll": tuple(span for span in proxies["Engine.dll"] if span[0] == 0x6B06C0),
        "SharedBase.dll": (
            (0x23A70, "83fa01751df30f104108f30f1009f30f59c9f30f59c0f30f58c80f28c1e9265a0900",
             "GetMagnitude2D with axis 1 uses the X and Z components"),
        ),
    }
    catalogue = root / "rust/risen-formats/data/savegame-sets-rev2045.json"
    hashes = json.loads(catalogue.read_text())["module_sha256"]
    hashes["SharedBase.dll"] = "d7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088"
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
    assert game.cstr(game.off(0xEB60D8)) == "LastUseableNavigationPosition"
    thresholds = {axis: struct.unpack_from("<f", game.d, game.off(at))[0]
                  for axis, at in (("horizontal_cm", 0xF632D8), ("vertical_cm", 0xF63330))}
    assert thresholds == {"horizontal_cm": 10.0, "vertical_cm": 100.0}
    engine = modules["Engine.dll"]
    body_set_pose, = struct.unpack_from("<Q", engine.d, engine.off(0x9C3F40 + 0x2D0))
    assert body_set_pose == engine.base + 0x65A550
    frame = runpy.run_path(str(root / "tools/check-navigation-routines.py"))["RESET"]
    check_function = runpy.run_path(str(root / "tools/check-navigation-guide-walk.py"))["checked_function"]
    mounted = mounted_summary(json.loads(args.owners.read_text(encoding="utf-8-sig")))
    report = dict(module_sha256=hashes, sites=sites, recovery_thresholds=thresholds,
                  rigid_body_set_pose=hex(body_set_pose - engine.base),
                  game_reset=check_function(game, frame), mounted=mounted)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"Navigation last usable position: {sum(map(len, sites.values()))} spans, "
          f"{sum(mounted['saves_by_world'].values())} saved records and {len(mounted['refusals'])} refusals")


if __name__ == "__main__":
    main()
