"""Verify the Rev.2045 NavOffset target, animation and area-test paths."""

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
        (0x499CE0, "488d4120c3", "OffsetCircle is at +0x20"),
        (0x4AB150, "488d4128c3", "OffsetPose is the array at +0x28"),
        (0x4A8A30, "488d4140c3", "AniDirection is the array at +0x40"),
        (0x936230, "48ff25b94a18", "Forward post-read to the base property set"),
        (0x936310, "b831000000c3", "NavOffset has property-set type 49"),
        (0x9361AB, "48391f7534e82b6ab8ff488bd3488d88b8000000e86ca4fcff", "Deregister this attached set on the removal event"),
        (0x9361D1, "488bcbff15c64918004885c0742648391f740d", "The addition event requires attached geometry and this set"),
        (0x9361F1, "e8ea69b8ff488bd3488d88b8000000e8aba3fcff", "Register the attached set with the map"),
        (0x910D34, "ff15bea01a004885c0745d488d4c2430ff15aea01a00ba31000000488bc84c8b0041ff9098010000488bf84885c07464837838007e5e488d8b68010000e83a7fbaff807f20004c8d4c243040887424204c8bc7488bd3488bcd752fe8ccf8ffff",
         "Resolve the destination's own NavOffset, require a pose and dispatch by OffsetCircle"),
        (0x910DBE, "e8ddf4ffffe997000000", "Dispatch the circular target branch"),
        (0x91085A, "33f6b8ffffffff0f28f7894568413976380f8e890300004863c6498bcd486bd81c49035e30ff1573a51a00488bc8ff1572a51a004c8bc3488d542440488bc8ff15a1d21a00",
         "Walk 28-byte poses in order and transform each position by the destination matrix"),
        (0x9108A4, "41b001488d542440498bcce88c000300eb184d85ff74174533c9488d5424404533c0498bcfe842a2020084c0744b",
         "Test the transformed candidate against the resolved zone or path"),
        (0x9108D2, "488bcfff15c5a21a00488bc8ff159ca41a00488bc84c8d442440488d542450ff1501cd1a00ba01000000488d4c2450ff1579d71a000f2ff077070f2efe7a0c750a8bde0f28f0895d68eb038b5d68ffc6413b76380f8c45ffffff83fbff0f84c5020000",
         "Select by squared horizontal distance and refuse when no candidate qualifies"),
        (0x910945, "ff158dba1a004d8b4630488d5424504983c00c4c63fb496bdf1c488d4d9048c7442440000000004c03c3c744244800000000ff151bd81a004c8d442440488d542450488d4dc0ff15a7d51a00f30f100d17296500488d4dc0ff1505d81a00488d55c0488d4c247cff15fed61a00",
         "Compose the owner's rotation with the selected pose and apply the fixed Y rotation"),
        (0x910A9A, "8b4568413b46507d10498b4648428b0cb8898fa8020000eb3fc787a80200000100000041837e50007e2e498b46488b0883f903750cc787a802000004000000eb178b87a802000083f904ba030000000f44c28987a8020000",
         "Use the selected pose's direction index or fall back to 1 with 3/4 swapped from the first element"),
        (0x910374, "498b7e30498bccff1597aa1a00488bc8ff15f6a91a00498bcc488bd8ff1582aa1a00488bc8ff1561aa1a004c8bc7488d5580488bc8ff1591d71a004c8bc3488d542430488bc8ff1538d21a00488d542450488d4c2430ff1568d21a0041bf01000000",
         "The circular branch derives its vector from the first pose and initializes direction to 1"),
        (0x910411, "498bccff15fea91a00488bc8488d5590ff15b1bf1a004d8b4630488d55804983c00c48c744243000000000488d4d90c744243800000000ff154add1a004c8d442430488d5580488d4da0",
         "The circular branch composes the first pose's rotation with the owner's rotation"),
        (0x9105F4, "41837e50007e07498b4648448b38440fb64560488bd64489bea8020000498bcdc6865d02000001",
         "The circular branch uses the direction at index 0 when present and otherwise retains code 1"),
        (0x90F67B, "c787bc0200000b000000488d9798010000488d8fa8010000ff15efae1a008b87a80200004c8d5c2460498b5b10498b6b20498b73288987c8010000",
         "Arrival copies the chosen next animation direction into the current field"),
        (0x919648, "8b8ea8020000898ec801000089bebc020000e9b4040000", "The NPC navigation continuation also copies next to current"),
        (0x91AA38, "807a2001498be9498bf0488bfa4c8bf1754e488bcaff158d191a00488bc8ff1524031a00f30f1005948964004c8bcdf30f11442430488bd0c6442428014c8bc6498bcec644242000e89b260000488bceff15122f1a003c010f95c0e9ca000000",
         "The area tester queries the circle owner's world position"),
        (0x91AAB3, "488bcfff1524191a00488bc8ff153b031a00488bd0488d4c2470ff15a5291a0033db395f387e68f30f1035168964004863c3488d5424404c6bc01c488d4c24704c034730ff1543301a00f30f117424304c8d442450488bd0c6442428014c8bcdc644242000498bcee800260000488d542450488bceff15ea281a00488bceff15692e1a003c017441ffc33b5f387ca0",
         "The ordinary area tester accepts the first valid transformed pose"),
        (0x91D93B, "e8e0d0ffff0fb6f84885ed740e488d542420488bcdff15c2fa19004885f674070fb64c2460880e33db488d4c24204080ff01b8100000000f44d8",
         "Convert the area test to success 0 or outsider 16"),
        (0x4A92E0, "8b81c8010000c3", "Expose the current animation direction at +0x1c8"),
    ),
    "Script.dll": (
        (0x22890A, "488b01ba05000000ff90980100008b80c80100004883c4205bc3b801000000",
         "PSNavigation returns the current direction from the Navigation set"),
    ),
    SCRIPT_GAME: (
        (0x10E356, "ff1524590f00488b0d15670f00488d55674c8b051a590f00448bcb44886c2450c74424481e00000044896c2440c6442438018944243048894c2428488d4d7744896c2420ff1510670f00",
         "UseLockPick passes the current Navigation direction to GetAni"),
    ),
}


def mounted_summary(report):
    assert report["files"] == 3092 and len(report["caches"]) == 2
    data = report["offset_pairs"]
    assert set(data["authored"]) == {"layer", "template"}
    shapes = Counter()
    for kind, row in data["authored"].items():
        owners = sum(row["shapes"].values())
        assert sum(row["interaction_roles"].values()) == owners == sum(row["result_codes"].values()), kind
        poses = 0
        for shape, count in row["shapes"].items():
            _, pose, direction = shape.split("/")
            n, m = [int(part.split()[0]) for part in (pose, direction)]
            assert n == m
            poses += n * count
        assert sum(sum(counts.values()) for counts in row["directions_by_pose_index"].values()) == poses
        shapes.update(row["shapes"])
    assert sum(shapes.values()) == 1359
    assert sum(n for shape, n in shapes.items() if "/1 poses/" in shape) == 1039
    assert sum(n for shape, n in shapes.items() if "/2 poses/" in shape) == 320
    assert {shape: count for shape, count in shapes.items() if shape.startswith("circle true/")} == {
        "circle true/1 poses/1 directions": 140,
    }
    assert data["authored"]["layer"]["interaction_roles"] == {
        "same owner": 1219, "same owner and parent": 3, "no same or parent Interaction": 32,
    }
    assert data["authored"]["template"]["interaction_roles"] == {
        "same owner": 102, "no same-owner Interaction": 3,
    }
    assert set(data["refusals"]) == {f"{kind}/{field}" for kind in ("layer", "template")
                                      for field in ("circle", "pose", "direction", "mismatched counts")}
    assert all(reason.endswith("gCNavOffset_PS: structural dependency policy not reviewed")
               for reason in data["refusals"].values())
    expected = {"world": (1152, 103, 1123), "testlevel": (95, 26, 92)}
    for path, row in data["caches"].items():
        world = Path(path).stem.lower().removeprefix("compiled_navigation_")
        rows, changes, bound = expected.pop(world)
        assert row["rows"] == sum(row["shapes"].values()) == sum(row["interaction_bindings"].values()) == rows
        assert sum(row["result_changes"].values()) == changes
        assert row["interaction_bindings"] == {
            "matched Interaction rows": bound, "no same or parent Interaction": rows - bound,
        }
    assert not expected
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--game", type=Path, required=True)
    parser.add_argument("--owners", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    pe_type = runpy.run_path(str(root / "tools/pe_disasm.py"))["PE"]
    domain = runpy.run_path(str(root / "tools/check-gameplay-routine-domain.py"))
    guide = runpy.run_path(str(root / "tools/check-navigation-guide-walk.py"))
    tester = runpy.run_path(str(root / "tools/check-navigation-helper-test-results.py"))
    catalogue = root / "rust/risen-formats/data/savegame-sets-rev2045.json"
    hashes = json.loads(catalogue.read_text())["module_sha256"]
    hashes.update({"Script.dll": "40b5a9334d136b2e87231afefce211838c5dfe7d063f0edc55834bb6ef5a4549",
                   SCRIPT_GAME: domain["SCRIPT_GAME_SHA"]})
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
    assert game.d[game.off(0xF632B0):game.off(0xF632B0) + 4] == struct.pack("<f", 3.14)
    cache_frames = {hex(start): guide["checked_function"](game, (start, end - start, digest))
                    for start, end, digest in tester["SPANS"]["Game.dll"] if start in (0x90AF8A, 0x90D072)}
    mounted = mounted_summary(json.loads(args.owners.read_text(encoding="utf-8-sig")))
    report = dict(module_sha256={name: hashes[name] for name in modules}, sites=sites,
                  fixed_y_rotation_radians=3.14, cache_frames=cache_frames, mounted=mounted)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"NavOffset pairing: {sum(map(len, sites.values()))} spans, "
          f"{sum(row['rows'] for row in mounted['caches'].values())} cached helpers and "
          f"{len(mounted['refusals'])} refusals")


if __name__ == "__main__":
    main()
