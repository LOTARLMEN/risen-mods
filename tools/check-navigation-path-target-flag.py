"""Verify the reviewed Rev.2045 NavPath target flag and navigation call sites."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct
import subprocess


SITES = (
    (0x4a7f20, "488d4151c3", "Accessor returns the byte at +0x51"),
    (0x4a7f43, "488d157edfa000", "Setter passes the field name to property notification"),
    (0x4a7f53, "0fb603488d156bdfa000884751", "Setter stores the byte at +0x51"),
    (0x4a8679, "0fb64651884751", "Assignment copies the flag"),
    (0x93744e, "6683f82b7304c6435100", "OnPostRead clears the flag for internal versions below 43"),
    (0x9376f9, "6683f82b7304c6435100", "OnRead clears the flag for internal versions below 43"),
    (0x9377c0, "32c0c3", "NavPath IsReferencedByTemplate returns false"),
    (0x937a19, "4584c075454885d27440ff15773118004885c07408488bcbe87a000000"
               "488d4c2420ff159f541800488d542458488d4c2420ff1597541800488d8b70010000"
               "488d542458ff1535681800",
     "The generic property notification can recalculate path heights and stamp the date"),
    (0x915ed3, "ff159f661a00488b8c2438010000488bd8ff158e661a000fb68bf8000000483bc3",
     "Search resolves a live path from a transition proxy and compares it with the destination"),
    (0x915fda, "80bc2450010000007506807b51017438",
     "Search discards the candidate when the bypass is false and the path flag is true"),
    (0x9167b7, "ff15bb5d1a00498bce488bd8ff15af5d1a000fb68bf8000000483bc3",
     "Initial candidates resolve the live property set from the transition proxy"),
    (0x9168da, "80bc2438010000007506807b5101744a",
     "Initial candidates have the same flag check"),
    (0x917458, "ba0a000000488bc84c8b0041ff9098010000",
     "FindAndBuildWayAdvanced requests the live destination property set of type 10"),
    (0x917482, "4180fe01740a807851000f855d030000",
     "FindAndBuildWayAdvanced tests the destination flag unless its bypass is true"),
    (0x919ec9, "ba0a00000041ff9098010000", "CanGoto requests the live destination path"),
    (0x919ee6, "4180ff017406403878517517", "CanGoto tests the destination flag against zero"),
    (0x918d36, "ff15bc201a00483bc775080fb6fbeb06",
     "FindWay compares a resolved indirect target with the session player"),
    (0x9191c3, "4438742452750a44387588750433c0eb02b00188442448",
     "FindWay combines two caller conditions into the advanced-search bypass"),
)

CALLS = {
    0x918cc6: 0x974550,  # FindWay -> Session::GetPlayer
    0x919217: 0x9172d0,  # FindWay -> FindAndBuildWayAdvanced
    0x917548: 0x916d30,  # FindAndBuildWayAdvanced -> lower FindWay
    0x919f67: 0x916d30,  # CanGoto -> lower FindWay
    0x916f8c: 0x9165d0,  # lower FindWay -> InitializeWayList
    0x916fc0: 0x9159f0,  # lower FindWay -> FindTheShortestWay
}


def disassemble(helper, image, path, start, stop):
    return subprocess.run(
        [helper["DUMPBIN"], "/nologo", "/disasm:nobytes",
         f"/range:{image.base + start:#x},{image.base + stop - 1:#x}", str(path)],
        check=True, capture_output=True, encoding="ascii", errors="replace",
    ).stdout


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--game", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    helper = runpy.run_path(str(root / "tools/pe_disasm.py"))
    path = args.game / "bin/Game.dll"
    image = helper["PE"](str(path))
    catalogue = json.loads((root / "rust/risen-formats/data/property-set-types-rev2045.json").read_text())
    digest = hashlib.sha256(image.d).hexdigest()
    assert digest == catalogue["module_sha256"]["Game.dll"]

    def read(at, size):
        offset = image.off(at)
        return image.d[offset:offset + size]

    sites = {}
    for at, expected, role in SITES:
        code = read(at, len(expected) // 2)
        assert code.hex() == expected, hex(at)
        sites[hex(at)] = {"bytes": code.hex(), "role": role}
    for at, target in CALLS.items():
        op, displacement = struct.unpack("<Bi", read(at, 5))
        assert op == 0xe8 and at + 5 + displacement == target, hex(at)

    nav_start, nav_stop = 0x9159f0, 0x91a280
    nav_text = disassemble(helper, image, path, nav_start, nav_stop)
    flag_reads = re.findall(
        r"^\s*([0-9A-F]{16}):\s+cmp\s+byte ptr \[(?:rax|rbx)\+0*51h\]",
        nav_text, re.I | re.M,
    )
    reads = [int(at, 16) - image.base for at in flag_reads]
    assert reads == [0x915fe4, 0x9168e4, 0x917488, 0x919eec], reads

    compiler_start, compiler_stop = 0x902b20, 0x90f080
    compiler_text = disassemble(helper, image, path, compiler_start, compiler_stop)
    field_operands = re.findall(
        r"\[(?!rsp\b|rbp\b)[^]\r\n]+\+0*51h\]|"
        r"\bword ptr \[(?!rsp\b|rbp\b)[^]\r\n]+\+0*50h\]",
        compiler_text, re.I,
    )
    accessor_calls = re.findall(
        rf"\b(?:call|jmp)\s+(?:{image.base + 0x4a7f20:016X}|{image.base + 0x4a7f30:016X})\b",
        compiler_text, re.I,
    )
    assert not field_operands and not accessor_calls, (field_operands, accessor_calls)

    report = {
        "game_sha256": digest,
        "native_sites": sites,
        "direct_calls": {hex(at): hex(target) for at, target in CALLS.items()},
        "navigation_address_window": [hex(nav_start), hex(nav_stop)],
        "reviewed_route_flag_reads": [hex(at) for at in reads],
        "compiler_address_window": [hex(compiler_start), hex(compiler_stop)],
        "direct_compiler_flag_candidates": len(field_operands) + len(accessor_calls),
        "scope": "Rev.2045 pinned instructions and bounded disassembly. The compiler scan "
                 "covers direct member operands and direct calls or jumps to the accessor/setter "
                 "in this address window. It does not execute the compiler or a route search.",
    }
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"NavPath target flag: {len(sites)} spans, {len(CALLS)} calls, {len(reads)} live reads")


if __name__ == "__main__":
    main()
