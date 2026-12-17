"""Check the Rev.2045 NavHelper properties and the native door/path compiler."""

import argparse
import hashlib
import json
from pathlib import Path
import runpy
import struct


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--game", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    pe = runpy.run_path(str(root / "tools/pe_disasm.py"))["PE"]
    game = pe(args.game / "bin/Game.dll")
    catalogue = json.loads((root / "rust/risen-formats/data/property-set-types-rev2045.json").read_text())
    digest = hashlib.sha256(game.d).hexdigest()
    assert digest == catalogue["module_sha256"]["Game.dll"]

    def read(at, size):
        off = game.off(at)
        return game.d[off:off + size]

    sites = {}

    def span(at, code, role):
        assert read(at, len(bytes.fromhex(code))).hex() == code, hex(at)
        sites[hex(at)] = {"bytes": code, "role": role}

    def import_call(at, function):
        code = read(at, 6)
        assert code[:2] == b"\xff\x15", hex(at)
        iat = at + 6 + struct.unpack_from("<i", code, 2)[0]
        assert function in game.iat[iat], (hex(at), game.iat[iat])
        span(at, code.hex(), game.iat[iat])

    def local_call(at, target, function):
        code = read(at, 5)
        assert code[0] == 0xe8 and at + 5 + struct.unpack_from("<i", code, 1)[0] == target
        assert function in game.exports[target]
        span(at, code.hex(), game.exports[target])

    for at, code, role in (
        (0x499ce0, "488d4120c3", "First NavHelper accessor returns +0x20"),
        (0x49a0c0, "488d4130c3", "Second NavHelper accessor returns +0x30"),
        (0x6ba5b3, "488d4f20", "First setter targets +0x20"),
        (0x6ba613, "488d4f30", "Second setter targets +0x30"),
        (0x92a9aa, "66837c2440267322488d4b20", "OnRead skips legacy migration on v38 or later"),
        (0x92a9c3, "488d4b30", "Legacy migration also addresses the second proxy"),
        (0x92aa10, "32c0c3", "IsReferencedByTemplate returns false"),
        (0x8fcba6, "8b4160488bfa85c074104c8b4158", "RegisterDoorPS uses the +0x58 Door list"),
        (0x8fadd0, "488b4e584a8b0c29", "CompileNavigationScene iterates that Door list"),
        (0x8fae54, "ba0c000000488bc84c8b0041ff9098010000", "Look up type 12 on the Door owner"),
        (0x8fae66, "4885c07479488d5820488bcb", "Use the first proxy if NavHelper exists"),
        (0x8fae78, "4885c07467", "Skip marker lookup when the proxy cannot resolve"),
        (0x8faee4, "488d4c2460ff15b12a1c0084c074094084ff", "Check area validity and whether it is a path"),
        (0x8faf22, "ba31000000488bc8ff1560ff1b003c017570ba28000000", "Fallback checks parent NavOffset (49) and Interaction (40)"),
        (0x8fb09d, "488b4658488d5424504a8b0c284883c130", "Write the resolved path to Door +0x30"),
        (0x8fb0d3, "ba0a000000488bc84c8b0041ff9098010000", "Resolve the path property set by type 10"),
        (0x8fb24b, "4a8b0c284883c130", "Bounds-based fallback also writes Door +0x30"),
        (0x8fb2aa, "488d8b00010000", "Fallback writes the reciprocal NavPath door proxy"),
        (0x8fb303, "33d2488d4c2450", "Build an empty proxy when the fallback finds no path"),
        (0x8fb314, "488d5424504a8b0c284883c130", "Clear the Door path proxy on that branch"),
        (0x8d0da0, "488d4130c3", "Door::GetNavPathEntityProxy confirms that distinct field"),
        (0x93aa9b, "4881c100010000", "NavPath::SetDoorEntity stores the Door at +0x100"),
    ):
        span(at, code, role)

    for at, function in (
        (0x6ba5ba, "??4eCEntityProxy"),
        (0x6ba61a, "??4eCEntityProxy"),
        (0x92a9bd, "SetEntity@eCEntityProxy"),
        (0x92a9ce, "SetEntity@eCEntityProxy"),
        (0x8fae72, "GetGeometryEntity@eCEntityProxy"),
        (0x8fae80, "GetGeometryEntity@eCEntityProxy"),
        (0x8fae89, "GetWorldPosition@eCGeometryEntity"),
        (0x8fb0ae, "??4eCEntityProxy"),
        (0x8fb2b1, "SetEntity@eCEntityProxy"),
    ):
        import_call(at, function)
    local_call(0x8faed8, 0x901470, "GetZone@gCNavigationMap")
    local_call(0x8fb10d, 0x93aa80, "SetDoorEntity@gCNavPath_PS")
    local_call(0x93aabc, 0x93ab10, "Test3DPointOnPath@gCNavPath_PS")
    local_call(0x973e2a, 0x8faca0, "CompileNavigationScene@gCNavigationAdmin")

    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps({"game_sha256": digest, "sites": sites}, indent=2) + "\n",
                        encoding="utf-8")
    print(f"NavHelper links: {len(sites)} native checks")


if __name__ == "__main__":
    main()
