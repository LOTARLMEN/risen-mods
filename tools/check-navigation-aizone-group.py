"""Check the Rev.2045 AIZone Group accessors and stock direct script consumers."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct


SCRIPT_GAME = "scripts/Script_Game.dll"
GROUP_IMPORT = re.compile(r"Group@PSAIZone|AIZoneGroup@Entity|Group@gCAIZone_PS")
SPANS = {
    "Game.dll": (
        (0x49A0C0, "488d4130c3", "Access group at +0x30"),
        (0x4A7CB3, "488d158ee1a000488bf9ff90b0000000488d4f30488bd3ff15d8686100",
         "Notify and assign the string at +0x30"),
        (0x4A7CD3, "488d156ee1a0004533c0488bcf488b5c24304883c4205f48ffa0b8000000",
         "Send the post-assignment notification"),
    ),
    "Script.dll": (
        (0x20847C, "ff15962a0900", "Entity setter calls Game SetGroup"),
        (0x2084D6, "ba4a000000ff90980100004885c0741b488d5030488bcbff150d3f0900",
         "Entity getter looks up type 74 and copies +0x30"),
        (0x208501, "488bcbff15ce3e0900", "Entity getter constructs an empty string on failure"),
        (0x217344, "ba4a000000ff90980100004885c07416488d5030488bcbff159f500800",
         "PSAIZone getter looks up type 74 and copies +0x30"),
        (0x21736A, "488bcbff1565500800", "PSAIZone getter constructs an empty string on failure"),
        (0x2173BB, "488bd7488bc8ff15513b0800", "PSAIZone setter calls Game SetGroup"),
    ),
    SCRIPT_GAME: (
        (0xB4A3A, "ff1570e51400", "GetAttitudeToRoomOf resolves the other entity's room"),
        (0xB4A5D, "ff1555e5140084c00f84d6000000", "Require a valid PSAIZone"),
        (0xB4A73, "ff1517e51400", "Read the observing NPC's Group"),
        (0xB4A81, "ff1539e51400", "Read the room's Group"),
        (0xB4A87, "488d152df01500488d4de8ff15f004150084c0746d", "Empty NPC Group uses the guild branch"),
        (0xB4AA4, "ff152605150084c0745bbb01000000eb76",
         "Matching nonempty NPC Group returns attitude 1 (Friendly)"),
        (0xB4B19, "ff15a9e414008bd08bcbe8a8fbffff", "Fallback compares the two guilds"),
        (0xBF69B, "ff150f391400488d55c8488d4d28ff1501391400",
         "PerceivePlayerRoom obtains both room entities"),
        (0xBF6D0, "ff157a53140084c00f84c1000000", "Same room bypasses the Group comparison"),
        (0xBF6E6, "ff151c3a1400488d55d0488bd8488d4dc0ff150b3a1400488bc8488bd3ff15c7581400",
         "Compare the Group strings of two distinct rooms"),
        (0xBF720, "84db742f488d55d8488d4dc0ff15d6391400488bc8488d1543441500ff152e581400",
         "Reject unequal groups and compare the matched group with the empty string"),
        (0xBF74F, "84db744c33db", "Empty group returns false on the distinct-room branch"),
        (0xDBEF2, "488d15dfb81400488d4dc7ff15d5901200488d55bf488d4d77ff15af701200",
         "OnGetEntityDebugLines reads the room Group for R-Group"),
        (0xDBF19, "ff1519911200488d4dbfff1537911200488d55c7488bcfe81b010000",
         "Display the unmodified Group string"),
    ),
    "SharedBase.dll": (
        (0xAB2BA, "440fb6024885c0750f33c9412ac8f6d91bc985c90f95c0c34584c0750bb90100000085c90f95c0c3",
         "C-string inequality handles an empty literal"),
        (0xAE83A, "440fb6024885c0750f33c9412ac8f6d91bc985c90f94c0c34584c0750bb90100000085c90f94c0c3",
         "C-string equality handles an empty literal"),
        (0xAF126, "486341f83942f875f0483bca7507b0014883c428c34c8bc0e88dddf8ff85c00f94c0",
         "String equality checks equal length and calls the byte comparator"),
        (0x3CF00, "8a013a0411750c48ffc149ffc875f1", "Compare bytes without case folding"),
    ),
}


def direct_group_calls(pe, text_sections):
    imports = {at: name for at, name in pe.iat.items() if GROUP_IMPORT.search(name)}
    calls = {}
    for start, data in text_sections(pe):
        for match in re.finditer(rb"\xff[\x15\x25](?=....)", data, re.S):
            at = start + match.start()
            target = at + 6 + struct.unpack_from("<i", data, match.end())[0]
            if target in imports:
                calls[at] = imports[target]
    return calls


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--game", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    pe_type = runpy.run_path(str(root / "tools/pe_disasm.py"))["PE"]
    text_sections = runpy.run_path(str(root / "tools/check-gameplay-damage-door-consumers.py"))["text_sections"]
    catalogue = root / "rust/risen-formats/data/property-set-types-rev2045.json"
    hashes = json.loads(catalogue.read_text())["module_sha256"]
    hashes.update({
        "Script.dll": "40b5a9334d136b2e87231afefce211838c5dfe7d063f0edc55834bb6ef5a4549",
        SCRIPT_GAME: "f38f333910b7f171f8eb9a99936b5386c78dd758c3283e93a2b6a3f32e1d2383",
        "SharedBase.dll": "d7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088",
    })
    expected_calls = {
        "Script.dll": {0x20847C: "SetGroup@gCAIZone_PS", 0x2173C1: "SetGroup@gCAIZone_PS"},
        SCRIPT_GAME: {
            0xB4A81: "PropertyGroup@PSAIZone", 0xDBF0B: "PropertyGroup@PSAIZone",
            0xBF6E6: "GetAIZoneGroup@Entity", 0xBF6F7: "GetAIZoneGroup@Entity",
            0xBF72C: "GetAIZoneGroup@Entity",
        },
    }
    report = {}
    for module, digest in hashes.items():
        pe = pe_type(args.game / "bin" / module)
        assert hashlib.sha256(pe.d).hexdigest() == digest, module
        sites = {}
        for at, encoded, role in SPANS.get(module, ()):
            code = bytes.fromhex(encoded)
            off = pe.off(at)
            assert pe.d[off:off + len(code)] == code, (module, hex(at))
            sites[hex(at)] = {"bytes": encoded, "role": role}
        calls = direct_group_calls(pe, text_sections)
        expected = expected_calls.get(module, {})
        assert calls.keys() == expected.keys(), (module, calls)
        for at, symbol in expected.items():
            assert symbol in calls[at], (module, hex(at), calls[at])
        if module == SCRIPT_GAME:
            for at, literal in ((0x213ABB, ""), (0x213B7F, ""), (0x2277D8, "R-Group")):
                assert pe.cstr(pe.off(at)) == literal, hex(at)
        report[module] = {"sha256": digest, "sites": sites,
                          "direct_import_sites": {hex(at): name for at, name in calls.items()}}
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"AIZone Group: {sum(map(len, SPANS.values()))} instruction spans, "
          f"{sum(map(len, expected_calls.values()))} direct import sites, 3 literals")


if __name__ == "__main__":
    main()
