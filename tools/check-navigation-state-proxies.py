"""Verify Rev.2045 Navigation destination and area proxy slots and transitions."""

import argparse
import hashlib
import json
from pathlib import Path
import runpy


SPANS = {
    "Game.dll": (
        (0x4A7AA0, "488d4170c3", "Destination property accessor addresses +0x70"),
        (0x4A8C60, "488d8180000000c3", "Current area property accessor addresses +0x80"),
        (0x4A8140, "488d8190000000c3", "Previous area property accessor addresses +0x90"),
        (0x49CF30, "488d81b0000000c3", "Last usable area property accessor addresses +0xb0"),
        (0x4A8300, "488d81c0000000c3", "The last usable area path flag is at +0xc0"),
        (0x92C245, "488d5670488bcbff1536ef1800488d9680000000488bcbff1526ef1800488d9690000000488bcbff1516ef1800488d8ea0000000488bd3ff159e141900488d96b0000000488bcbff15f6ee18000fb696c0000000488bcbff15ae231900",
         "Write goal, current area, previous area, last usable position, last usable area and path flag"),
        (0x92C4A4, "488d5670488bcfff15cfec1800488d9680000000488bcfff15bfec1800488d9690000000488bcfff15afec1800488d8ea0000000488bd7ff1547121900488d96b0000000488bcfff158fec1800488d96c0000000488bcfff15271f1900",
         "Read the same fields in that order"),
        (0x92C0D9, "e8d2420000837b68007519", "Call GameReset after reading the saved payload"),
        (0x92C0FD, "488bcb4883c4205b48ff252ceb1800", "Forward to the base save post-read hook"),
        (0x92CA97, "6683f8260f832c010000", "Skip the legacy class-tail conversion from project version 38"),
        (0x935921, "c644242000e845bbfcff488d4c2450ff156a80180084c0742b",
         "Query the map at the owner position and check the returned ID"),
        (0x93594C, "440fb68c24900000004c8d442450488bd0488bcfe81bf6ffff",
         "Pass the position, valid area ID and the returned path flag to SetLastUseableNavPosition"),
        (0x935980, "488d8f80000000ff150b541800488d4c2440488bd8ff155d541800483bd8488b9c24800000007474488d9780000000488bcfe81933b7ff",
         "Compare resolved current and new area and retain the old current proxy on a change"),
        (0x9359CD, "488d542440488d8f80000000ff15a94b1800", "Assign the new current area"),
        (0x934F99, "e8a23db7ff488bd3498d8eb0000000ff15f2611800",
         "Update the last usable position and set the area proxy from the returned ID"),
        (0x934FD1, "4188b6c0000000498bceff90b8000000", "Update the last usable area path flag"),
        (0x934FE1, "498d8eb0000000ff150a5e18004885c00f842f0200004180bec000000001488b084c8b8198010000488bc87519ba0a00000041ffd04885c00f84070200008bb028010000eb17ba0800000041ffd04885c00f84ee0100008bb07c010000",
         "Guard a null target and select a NavPath or NavZone set using the flag"),
        (0x9337D0, "4881c1b0000000ff15bb791800488bd0488bcbff152f9c18000fb687c0000000",
         "Return the last usable area ID together with the path flag"),
        (0x935FAB, "b201488bcfe89bf8ffff", "The area-update branch of Reset calls UpdateZoneIDs"),
    ),
    "Script.dll": (
        (0x22954E, "488d4870ff15580b0700", "Resolve the script destination through +0x70"),
        (0x229267, "488d4870ff1507130700b001", "Write the destination through the same proxy"),
        (0x229C31, "488d8880000000ff1572040700", "Resolve the current area through +0x80"),
        (0x228EA1, "488d8890000000ff1502120700", "Resolve the previous area through +0x90"),
    ),
    "Engine.dll": (
        (0x6B06C0, "c20000", "Base save post-read hook returns immediately"),
        (0x6B125E, "48837b0800488bcf0f95c2ff1529321500488b53084885d2740d488b5210488bcfff157b411500",
         "Write the presence marker and the complete property ID if the proxy entry exists"),
        (0x6B12E7, "807c2420017550488d4c2428ff15872c1500488d542428488bcfff15f1401500e8d4449eff488bc8488d542428e8f769feff",
         "Read and register a property ID when the presence byte is one"),
        (0x6B133E, "488b03488bcbff5010", "Take the proxy clearing branch when the presence byte is zero"),
    ),
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--game", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    pe_type = runpy.run_path(str(root / "tools/pe_disasm.py"))["PE"]
    at, size, digest = runpy.run_path(str(root / "tools/check-navigation-routines.py"))["RESET"]
    catalogue = root / "rust/risen-formats/data/savegame-sets-rev2045.json"
    hashes = json.loads(catalogue.read_text())["module_sha256"]
    hashes["Script.dll"] = "40b5a9334d136b2e87231afefce211838c5dfe7d063f0edc55834bb6ef5a4549"
    report = {}
    for name, spans in SPANS.items():
        pe = pe_type(args.game / "bin" / name)
        assert hashlib.sha256(pe.d).hexdigest() == hashes[name], name
        sites = {}
        for rva, encoded, role in spans:
            code = bytes.fromhex(encoded)
            offset = pe.off(rva)
            assert pe.d[offset:offset + len(code)] == code, (name, hex(rva))
            sites[hex(rva)] = dict(bytes=encoded, role=role)
        report[name] = dict(sha256=hashes[name], sites=sites)
        if name == "Game.dll":
            offset = pe.off(at)
            assert hashlib.sha256(pe.d[offset:offset + size]).hexdigest() == digest
            report[name]["game_reset"] = dict(rva=hex(at), byte_count=size, sha256=digest)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"Navigation state proxies: {sum(map(len, SPANS.values()))} instruction spans and GameReset")


if __name__ == "__main__":
    main()
