"""Verify Rev.2045 Navigation history, save framing and mounted history diagnostics."""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import runpy
import struct


SPANS = (
    (0x4A83C0, "488d81c8000000c3", "VisitedNavClusters is at +0xc8"),
    (0x4A8FB0, "488d81d8000000c3", "BackTrail is at +0xd8"),
    (0x93A970, "8b8128010000c3", "Get the NavPath network index"),
    (0x940780, "8b817c010000c3", "Get the NavZone network index"),
    (0x8F4ED0, "8b8178010000c3", "Get the CharacterMovement mode"),
    (0x935009, "488bc87519ba0a00000041ffd04885c00f84070200008bb028010000eb17ba0800000041ffd04885c00f84ee0100008bb07c01000085f60f88e0010000",
     "Read the path or zone network index and skip a negative index"),
    (0x935046, "418b96d00000004c89ac24b00000004533ed418bc585d27e234d8b86c8000000498bc80f1f80000000003b310f84ba010000ffc04883c1103bc27cee",
     "Search visited entries for the same network index"),
    (0x9351D7, "498b86c8000000498bcf4189aed00000004803c94c896cc808488bac24a00000008934c8f30f1174c8040f28742460f30f117cc8080f287c2450f3440f1144c80c",
     "Append the new index and position"),
    (0x935232, "4863c8418b074803c9418944c804418b4704418944c808418b4708418944c80cebca",
     "Update the position in place when the network index already exists"),
    (0x92FE26, "83bfe000000000741dba01000000488d4c2430ff15c9d918000f2f05aa3463000f86cf020000",
     "For an existing BackTrail require a horizontal displacement greater than the threshold"),
    (0x92FEAF, "83bfe0000000000f8561010000488d4d98ff15dada18003c010f854f010000",
     "When the list is empty, check the last usable area ID before inserting a seed"),
    (0x92FFDE, "8b887801000083b8d005000000f30f114424680f1045bc0f4dcec6458000f30f11542460894c247c488d8fd8000000f30f114c24640f1144246ce83316daff",
     "Tag the initial seed with the movement mode or fallback six, clear its marker and append it"),
    (0x9300E0, "8b887801000083b8d005000000f30f115424600f4dcef30f114c2464894c247c488d8fd80000000f1144246ce83f15daff",
     "Tag and append the sample at the current position"),
    (0x974550, "4883ec384883c148ff153a6814004c8d0d03037a00c744242000000000488bc84c8d05d1027a0033d2e84a0a03004883c438c3",
     "Resolve the player from the session"),
    (0x974670, "488b0511049100c3", "Get the current session pointer"),
    (0x93011B, "488b0d66499500be580200004883c148ff1567ac18004c8d0d30477e00c744242000000000488bc84c8d05fe467e0033d2e8774e0700",
     "Set the default limit to 600 and resolve the session player"),
    (0x930160, "448b87e0000000b9c8000000483bd80f44f1413bf07d0f442bc6488d8fd8000000e8aaa7d9ff",
     "Use a limit of 200 for the player and remove excess entries"),
    (0x6CA94D, "8b53088bc22bc785c07e1a48984c8d04c0488d04ff49c1e002488d1481e861a50b008b5308",
     "Move surviving entries over the oldest entries"),
    (0x6CA98A, "297b08", "Decrease the entry count by the number removed"),
    (0x92BF37, "483bc37420498d8e80000000ff15afee18004885c0740e498d8ed8000000e8b6cec1ffeb08498bcee8ec3d0000",
     "Clear the BackTrail for a non-player with a resolved current area and update it otherwise"),
    (0x548E31, "ff155156570033c048890348894308", "Free the trail array and clear its data, size and capacity"),
    (0x92C2B2, "b201488bcbff15431619008b96d0000000488bcbff1534221900448bfd39aed00000007e4b",
     "Write the visited-network array header and count"),
    (0x92C2E0, "488bbec8000000ba01000000488bcbff15730e1900428b1437488bcbff15fe211900488d4f04488bd34903ceff150e14190041ffc74983c610443bbed00000007cbe",
     "Write each visited-network version, index and position"),
    (0x92C322, "b201488bcbff15d31519008b96e0000000488bcbff15c42119004c8b7c244839aee00000007e59",
     "Write the BackTrail array header and count"),
    (0x92C350, "488bbed8000000ba01000000488bcb4903feff15000e19004c8b0b41b81c000000488bd7488bcb41ff51088b571c488bcbff15792119000fb65720488bcbff15bc221900ffc54983c6243baee00000007cae",
     "Write each BackTrail version, 28-byte pose, tag and marker"),
    (0x92C511, "b828000000663b45500f8702010000488d5540488bcfff15e30f1900488d55d0448975d0488bcfff15d21f19004c6365d0",
     "Read the visited-network count from native save version 40 onward"),
    (0x92C5CF, "4489a6d0000000458bfe4585e47e7066904963df488d555848c1e304488bcf48039ec8000000ff15750b1900488bd3488bcfff15091f1900488d4b04488bd7ff151411190041ffc7443bbed00000007cc0",
     "Set the visited-network count and replace the ordered entries"),
    (0x92C64E, "b827000000488d5540488bcf663b45500f879a000000ff15a60e1900488d55d0448975d0488bcfff15951e19008b55d0488d8ed800000041b8ffffffffe870d5b8ff4439b6e00000000f8e95010000",
     "Resize BackTrail from native save version 39 onward"),
    (0x92C6A0, "488b9ed8000000488d5558488bcf4903dfff15b90a1900488b0741b81c000000488bd3488bcfff5008488d55d4488bcfff153a1e19008b45d4488d5320488bcf89431cff153f1d190041ffc64983c724443bb6e00000007ca7e934010000",
     "Read the ordered pose, tag and marker entries"),
    (0x92C7D0, "f30f1043f8488d8ed8000000f30f104bfc488d55d8f30f1013f30f1145d80f104304448975f4f30f114ddc0f1145e4448875f8f30f1155e0e8434edaff488d5b1cebbd",
     "The legacy native save branch copies poses and supplies zero tags and markers"),
    (0x92C0D9, "e8d2420000837b68007519", "The save post-read hook calls GameReset"),
    (0x92C129, "e882420000837b68007519", "The project post-read hook calls GameReset"),
)


def mounted_summary(report):
    assert report["files"] == 3092 and len(report["caches"]) == 2
    history = report["trail_state"]
    assert set(history["refusal_samples"]) == {"Trail", "BackTrail", "VisitedNavClusters"}
    assert all(reason.endswith("gCNavigation_PS: structural dependency policy not reviewed")
               for reason in history["refusal_samples"].values())
    assert {key: value["sets"] for key, value in history["authored"].items()} == {"layer": 2253, "template": 443}
    assert set(history["networks"]) == {"testlevel", "world"}
    assert len(history["saves"]) == 8
    authored_arrays = {field: Counter() for field in ("Trail", "BackTrail", "VisitedNavClusters")}
    for row in history["authored"].values():
        for field, counts in row["arrays"].items():
            authored_arrays[field].update(counts)
    for field, present in (("Trail", 63), ("BackTrail", 2633), ("VisitedNavClusters", 2575)):
        assert authored_arrays[field] == {"count 0": present, "field absent": 2696 - present}
    sets, owners, coverage, modes, markers = Counter(), Counter(), Counter(), Counter(), Counter()
    for row in history["saves"].values():
        state = row["state"]
        for counts in state["arrays"].values():
            assert sum(counts.values()) == state["sets"]
        sets[row["world"]] += state["sets"]
        owners.update(row["owners"])
        coverage.update(row["visited_cache_coverage"])
        modes.update(state["trail_modes"])
        markers.update(state["trail_markers"])
        assert state["duplicate_visited_indices"] == 0
        assert sum(row["visited_cache_coverage"].values()) == sum(state["visited_indices"].values())
        assert sum(state["trail_modes"].values()) == sum(state["trail_markers"].values())
    assert owners == {"matched owners": 10977, "missing owner": 4}
    assert sets == {"World": 10980, "EditorPlay01": 1}
    assert coverage == {"index present in cache": 10795, "no effective cache": 1}
    assert markers == {"0": 2756}
    return dict(sets_by_world=sets, owners=owners, visited_cache_coverage=coverage,
                trail_modes=modes, trail_markers=markers)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--game", required=True, type=Path)
    parser.add_argument("--owners", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    pe_type = runpy.run_path(str(root / "tools/pe_disasm.py"))["PE"]
    catalogue = root / "rust/risen-formats/data/savegame-sets-rev2045.json"
    digest = json.loads(catalogue.read_text())["module_sha256"]["Game.dll"]
    game = pe_type(args.game / "bin/Game.dll")
    assert hashlib.sha256(game.d).hexdigest() == digest
    sites = {}
    for at, encoded, role in SPANS:
        code = bytes.fromhex(encoded)
        off = game.off(at)
        assert game.d[off:off + len(code)] == code, hex(at)
        sites[hex(at)] = dict(bytes=encoded, role=role)
    threshold, = struct.unpack_from("<f", game.d, game.off(0xF632F0))
    assert threshold == 25.0
    at, size, reset_digest = runpy.run_path(str(root / "tools/check-navigation-routines.py"))["RESET"]
    off = game.off(at)
    assert hashlib.sha256(game.d[off:off + size]).hexdigest() == reset_digest
    mounted = mounted_summary(json.loads(args.owners.read_text(encoding="utf-8-sig")))
    result = dict(game_sha256=digest, sites=sites, back_trail_threshold_cm=threshold,
                  game_reset=dict(rva=hex(at), size=size, sha256=reset_digest), mounted=mounted)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print(f"Navigation trail history: {len(sites)} spans, "
          f"{sum(mounted['visited_cache_coverage'].values())} visited records and "
          f"{sum(mounted['trail_markers'].values())} BackTrail entries")


if __name__ == "__main__":
    main()
