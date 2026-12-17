"""Verify Rev.2045 AnchorType selection and authored routine-point dependencies."""

import argparse
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import runpy


SCRIPT_GAME = "scripts/Script_Game.dll"
SPANS = {
    "Game.dll": (
        (0x4AF873, "488d15b671a000488bf9ff90b00000008b4308488d15a371a000894728",
         "Notify before writing AnchorType at +0x28"),
        (0x4AF893, "488b07488bcf488b5c24304883c4205f48ffa0b80000",
         "Send the post-write property notification"),
        (0x8BF160, "4881c19801000048ff252abc1f00", "Resolve the live Interaction Anchor proxy at +0x198"),
        (0x935670, "4863415c488bd13b41687313486bc8384883c12848034a6048ff250957180033c0c3",
         "Resolve the current sleeping-point proxy with a bounds check"),
        (0x9356A0, "4863415c488bd13b41687313486bc8384883c10848034a6048ff25d956180033c0c3",
         "Resolve the current working-point proxy with a bounds check"),
        (0x9356D0, "4863415c488bd13b41687313486bc8384883c11848034a6048ff25a956180033c0c3",
         "Resolve the current relaxing-point proxy with a bounds check"),
    ),
    "Script.dll": (
        (0x21799F, "ba41000000ff90980100004885c074088b40284883c428c333c04883c428c3",
         "Read type 65 and field +0x28 or return zero"),
        (0x22206B, "ba28000000ff90980100004885c0744b", "Require an Interaction set"),
        (0x2220AF, "ff15038e0700488903", "Return the Interaction's live Anchor"),
        (0x2220C6, "488b052b3b1f00488903", "Return None when Interaction is missing"),
        (0x229782, "85ed752d", "Use the sleeping branch for routine time zero"),
        (0x2297AB, "ff154f200700eb2983fd027529",
         "Resolve the sleeping point or test for relaxing time two"),
        (0x2297D6, "ff152c2007004885c07522", "Resolve the relaxing point and test for null"),
        (0x2297FD, "ff150d200700488907eb05", "Use the working point as the default and fallback"),
        (0x20D8CA, "ff1500d20800488b4008488b0c06837928017571",
         "Scan the registered Anchor list for Roam type one"),
        (0x20D90A, "ff15f8ea080084c0743b", "Reject a nonmatching name"),
        (0x20D928, "ff90f8000000418b56104533c0ffc2498bce488bf8e86ec3fdff49635610498b4e0848897cd1f8",
         "Append the owner of each exact-name Roam match"),
        (0x20D6B9, "488b4008488b0c07837928027579", "Accept only Patrol matches in the patrol helper"),
    ),
    SCRIPT_GAME: (
        (0x196D99, "448bc0488d55d7488d4d97ff154ed90600", "Get the point for the current routine time"),
        (0x196E38, "ff1542dc0600488d55bf488d4de7ff1514cc0600488d559f488d4dd7ff1506cc0600",
         "Resolve the current and requested destinations through their Interaction Anchors"),
        (0x196E77, "ff1543dd060084c0742c488d4d9fff1585d80600ffc883f801761be972060000",
         "For the same Anchor, continue selection only for Roam or Patrol"),
        (0x196EE5, "ff1525d80600488d4d9f83f8010f850f030000488d556fff15b6dc0600488bd0488d4dffff1509d80600",
         "For Roam, get registered points by the requested Anchor name"),
        (0x196F5E, "ff155cdc0600488d4db784c00f85c2000000",
         "Omit the current Anchor from the Roam candidates"),
        (0x196F70, "ff15b2d70600488d4db78bd8ff159ed706002bc3488d4db783f8010f8ca1000000",
         "Require a free slot on a Roam candidate"),
        (0x197055, "4585ed0f8e48010000418bcdff1599d90600",
         "Choose a random candidate if the filtered list is nonempty"),
        (0x197207, "ff1503d5060083f8020f85b6000000", "Enter patrol advance only for type two"),
        (0x197266, "ff1564dd060084c07404b301eb0232db", "Compare the current and requested Anchor names"),
        (0x197299, "84db7425488d55bf488d4d6fff158dd40600488bd0488d4d9fff15e8d60600",
         "Replace the requested Anchor with the next Patrol point on a same-name match"),
        (0x1972CC, "488d4d9fff1552d40600488d4d9f8bd8ff153ed406002bc383f8010f8cc10000004533c0488d55c7488d4d9fff1532d40600",
         "Check capacity and get the chosen Anchor's Interaction points"),
        (0x1973FC, "ff15ced50600488d55d7488bcbff1591d50600",
         "Use the original requested point when no Interaction Anchor exists"),
        (0x19790B, "ff15e7cd0600488d4dc0ff15c5d0060084c00f8483000000488d55e8488d4dc0ff1517ce0600",
         "Human task selection reads Interaction RoutineTask on the routine point"),
    ),
}


def native_evidence(game):
    root = Path(__file__).resolve().parents[1]
    pe_type = runpy.run_path(str(root / "tools/pe_disasm.py"))["PE"]
    find_calls = runpy.run_path(str(root / "tools/check-gameplay-routine-consumers.py"))["imported_calls"]
    catalogue = root / "rust/risen-formats/data/property-set-types-rev2045.json"
    hashes = {
        "Game.dll": json.loads(catalogue.read_text())["module_sha256"]["Game.dll"],
        "Script.dll": "40b5a9334d136b2e87231afefce211838c5dfe7d063f0edc55834bb6ef5a4549",
        SCRIPT_GAME: "f38f333910b7f171f8eb9a99936b5386c78dd758c3283e93a2b6a3f32e1d2383",
    }
    expected = {
        "Script.dll": {"AnchorType": ["call 0x217975"]},
        SCRIPT_GAME: {
            "AnchorType": ["call 0x196e85", "call 0x196ee5", "call 0x197207"],
            "GetRoamingPointsByName": ["call 0x196f09"],
            "GetNextPatrolPoint": ["call 0x1972a5"],
            "GetRoutinePoint": ["call 0x196da4", "call 0x19790b"],
        },
    }
    report = {}
    for module, digest in hashes.items():
        pe = pe_type(game / "bin" / module)
        assert hashlib.sha256(pe.d).hexdigest() == digest, module
        sites = {}
        for at, encoded, role in SPANS[module]:
            code = bytes.fromhex(encoded)
            off = pe.off(at)
            assert pe.d[off:off + len(code)] == code, (module, hex(at))
            sites[hex(at)] = {"bytes": encoded, "role": role}
        calls = {}
        for symbol, addresses in expected.get(module, {}).items():
            found = find_calls(pe, symbol)
            assert len(found) == 1 and next(iter(found.values())) == addresses, (module, found)
            calls.update(found)
        report[module] = dict(sha256=digest, sites=sites, direct_import_sites=calls)
    return report


def mounted_summary(report):
    assert report["files"] == 3092 and len(report["caches"]) == 2
    anchor = report["anchor_membership"]
    assert len(anchor["owners"]) == 238
    types = anchor["anchor_type"]
    refusals = types["refusals"]
    assert set(refusals) == {"0", "1", "2", "3"}
    for code, sample in refusals.items():
        assert sample["field"] == "AnchorType" and sample["before"] == int(code)
        assert sample["before"] != sample["proposed"]
        assert sample["reason"].endswith("gCAnchor_PS: structural dependency policy not reviewed")
    counts = defaultdict(Counter)
    groups = defaultdict(list)
    owners = {}
    for owner in anchor["owners"]:
        location = f"{owner['source']}#{owner['entity']}"
        assert location not in owners
        owners[location] = owner
        code = owner["anchor_type"]
        if owner["source"].lower().endswith(".tple"):
            counts["templates"][code] += 1
        else:
            counts["layers"][code] += 1
        for world in owner["selected_worlds"]:
            counts[world][code] += 1
            if code in (1, 2):
                groups[world, code, owner["name"]].append(location)
    points = types["routine_points"]
    assert Counter(p["anchor_type"] for p in points) == {0: 428, 1: 47, 2: 41}
    hits = Counter()
    for point in points:
        owner = owners[point["anchor"]]
        assert point["anchor_type"] == owner["anchor_type"]
        assert point["anchor_worlds"] == owner["selected_worlds"]
        direct = point["target"] == owner["entity"]
        if not direct:
            member, = (m for m in owner["interactions"] if m["entity"] == point["target"])
            assert member["depth"] == 1 and member["guid"] == point["target_guid"]
            assert point["target_is_interaction"] and member["metadata"] == point["target_metadata"]
        position = "anchor" if direct else "child"
        world = "shared world" if set(point["source_worlds"]) & set(point["anchor_worlds"]) else "no shared world"
        assert position == "child" and world == "shared world", point
        assert point["resolution"] == "unique" and point["target_metadata"] == point["proxy_metadata"], point
        field = point["source"]["field"].rsplit("/", 1)[1]
        assert field in ("working_point", "relaxing_point", "sleeping_point"), field
        hits[f"{point['anchor_type']}/{position}/{field}/{world}/{point['resolution']}"] += 1
    ordered_groups = [dict(world=world, anchor_type=code, name=name, owners=locations)
                      for (world, code, name), locations in sorted(groups.items())]
    return dict(types=counts, groups=ordered_groups, routine_reference_counts=dict(sorted(hits.items())),
                routine_points=points, refusals=refusals)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--game", type=Path, required=True)
    parser.add_argument("--owners", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    native = native_evidence(args.game)
    mounted = mounted_summary(json.loads(args.owners.read_text(encoding="utf-8-sig")))
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(dict(native=native, mounted=mounted), indent=2) + "\n", encoding="utf-8")
    print(f"AnchorType: {sum(len(module['sites']) for module in native.values())} native spans, "
          f"{len(mounted['groups'])} groups and {len(mounted['routine_points'])} authored routine references")


if __name__ == "__main__":
    main()
