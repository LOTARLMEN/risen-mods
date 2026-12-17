"""Check Rev.2045 Anchor capacity and patrol rules against code and mounted owners."""

import argparse
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import runpy


SCRIPT_GAME = "scripts/Script_Game.dll"
SPANS = {
    "Game.dll": (
        (0x49A0C0, "488d4130c3", "MaxUsers accessor addresses +0x30"),
        (0x4AB260, "488d4134c3", "PatrolIndex accessor addresses +0x34"),
        (0x8B8069, "498b4d604881c1a8010000ff151e2d20004885c07409483bc60f8599000000",
         "Refuse a target interaction occupied by another entity"),
        (0x8B8088, "498b4d604881c198010000ff15ff2c20004885c00f848d000000",
         "Apply anchor capacity if the target has an anchor"),
        (0x8B80C3, "4c8bf0448b7830486348484585ff7503448bf9",
         "Game capacity uses nonzero MaxUsers, or membership count for zero"),
        (0x8B80E1, "498b4640488b0cd84881c1a8010000ff15a22c20004885c07407483bc67402ffc7",
         "Count occupied member slots except slots occupied by the acting entity"),
        (0x8B810F, "8d4701488b6c2450413bc74c8b7c2460760e32c0",
         "Compare other occupied slots plus one with the limit, using an unsigned branch"),
        (0x7A6880, "498b4640488b0cd84881c1a8010000ff15034531004885c07407483bc57402ffc7",
         "GetUserCount skips unoccupied slots and the supplied entity"),
    ),
    "Script.dll": (
        (0x21753D, "ff158d390800488b0e8b5810", "GetMaxUserCount reads membership count"),
        (0x217560, "8b4730488b7c243885c074053bc30f4cd88bc3",
         "Script capacity uses membership count for zero and signed min for a nonzero limit"),
        (0x2175DC, "488bc833d24883c4205b48ff253b390800", "Script GetUserCount passes no excluded entity"),
        (0x2179EF, "8b40344883c428c333c04883c428c3", "Script PatrolIndex getter reads +0x34 or returns zero"),
        (0x20D651, "418d5641ff90980100004885c00f84ed010000", "Require the input entity to have Anchor"),
        (0x20D691, "ff1539d40800443960100f8e71010000", "Iterate the registered Anchor list"),
        (0x20D6B9, "488b4008488b0c07837928027579", "Accept only candidate Anchor type Patrol (2)"),
        (0x20D71C, "488b4500488bcdff9078010000488bd0488d4c2450ff15d1ec080084c07405",
         "Require an exact candidate name match"),
        (0x20D77D, "8b6834eb0233ed488bceff1543d30800488b4008488b0c388d45013b4134751d",
         "Match input PatrolIndex plus one"),
        (0x20D7B7, "498907488bceff150dd30800488b4008488b0c3883793400751d",
         "Save the matched successor and check index zero for fallback"),
        (0x20D7EB, "488bd8488bce41ffc44883c708ff15d2d20800443b60100f8ca8feffff",
         "Replace the fallback on repeated matches and continue scanning after a hit"),
        (0x20D812, "498b07483905dc832000498bc74c8b642420750349891f",
         "Use the last index-zero result only when there is no successor"),
    ),
    SCRIPT_GAME: (
        (0x196F70, "ff15b2d70600488d4db78bd8ff159ed706002bc3488d4db783f8010f8ca1000000",
         "Filter candidate anchors by at least one free slot"),
        (0x1972D0, "ff1552d40600488d4d9f8bd8ff153ed406002bc383f8010f8cc10000004533c0488d55c7488d4d9fff1532d40600",
         "Check free capacity again before requesting interaction points"),
        (0x197207, "ff1503d5060083f8020f85b6000000", "Run patrol advance only in the Patrol branch"),
        (0x197266, "ff1564dd060084c07404", "Compare the current and previous patrol names"),
        (0x197299, "84db7425488d55bf488d4d6fff158dd40600488bd0488d4d9fff15e8d60600",
         "Advance from the previous patrol point on a same-name match"),
    ),
}


def location(owner):
    return f"{owner['source']}#{owner['entity']}"


def mounted_summary(report):
    assert report["files"] == 3092 and len(report["caches"]) == 2
    anchor = report["anchor_membership"]
    assert len(anchor["owners"]) == 238 and len(anchor["value_refusals"]) == 4
    limits = Counter()
    discrepancies = []
    patrols = defaultdict(lambda: defaultdict(list))
    for owner in anchor["owners"]:
        if not owner["source"].lower().endswith(".lrent"):
            continue
        slots = sum(m["depth"] == 1 for m in owner["interactions"])
        maximum = owner["max_users"]
        assert maximum >= 0, location(owner)
        if maximum == 0:
            limits["automatic"] += 1
        elif maximum <= slots:
            limits["explicit below slots" if maximum < slots else "explicit equal to slots"] += 1
        else:
            limits["explicit above slots"] += 1
            discrepancies.append(dict(owner=location(owner), direct_slots=slots,
                                      game_limit=maximum, script_limit=slots))
        if owner["anchor_type"] == 2:
            for world in owner["selected_worlds"]:
                patrols[world, owner["name"]][owner["patrol_index"]].append(location(owner))

    advances = Counter()
    groups = []
    for (world, name), points in sorted(patrols.items()):
        transitions = {}
        for index, owners in sorted(points.items()):
            targets = points.get((index + 1) & 0xFFFFFFFF, [])
            rule = "successor"
            if not targets:
                targets = points.get(0, [])
                rule = "index zero fallback" if targets else "no candidate"
            advances[rule] += len(owners)
            if len(targets) > 1:
                advances["registration order decides"] += len(owners)
            transitions[index] = dict(rule=rule, candidates=targets)
        groups.append(dict(world=world, name=name, points=dict(sorted(points.items())), transitions=transitions))
    return dict(capacity=dict(limits), different_limit_examples=discrepancies,
                patrol_transitions=dict(advances), patrol_groups=groups, value_refusals=anchor["value_refusals"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--game", type=Path, required=True)
    parser.add_argument("--owners", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    pe_type = runpy.run_path(str(root / "tools/pe_disasm.py"))["PE"]
    domain = runpy.run_path(str(root / "tools/check-gameplay-routine-domain.py"))
    catalogue = root / "rust/risen-formats/data/property-set-types-rev2045.json"
    hashes = {"Game.dll": json.loads(catalogue.read_text())["module_sha256"]["Game.dll"],
              "Script.dll": "40b5a9334d136b2e87231afefce211838c5dfe7d063f0edc55834bb6ef5a4549",
              SCRIPT_GAME: domain["SCRIPT_GAME_SHA"]}
    sites = {}
    for module, digest in hashes.items():
        pe = pe_type(args.game / "bin" / module)
        assert hashlib.sha256(pe.d).hexdigest() == digest, module
        sites[module] = {}
        for at, code, role in SPANS[module]:
            off = pe.off(at)
            assert pe.d[off:off + len(bytes.fromhex(code))].hex() == code, (module, hex(at))
            sites[module][hex(at)] = {"bytes": code, "role": role}

    mounted = mounted_summary(json.loads(args.owners.read_text(encoding="utf-8-sig")))
    report = dict(module_sha256=hashes, sites=sites, mounted=mounted)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"Anchor values: {sum(map(len, sites.values()))} instruction spans, "
          f"{len(mounted['different_limit_examples'])} different capacity limits, "
          f"{len(mounted['patrol_groups'])} patrol groups")


if __name__ == "__main__":
    main()
