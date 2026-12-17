"""Verify Rev.2045 Label lifecycle and creator-patch branches."""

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
    catalogue = json.loads((root / "rust/risen-formats/data/property-set-types-rev2045.json").read_text())
    game, engine = (pe(str(args.game / "bin" / name)) for name in ("Game.dll", "Engine.dll"))
    hashes = {name: hashlib.sha256(module.d).hexdigest()
              for name, module in (("Game.dll", game), ("Engine.dll", engine))}
    for name, digest in hashes.items():
        assert digest == catalogue["module_sha256"][name], name

    def read(module, at, size):
        off = module.off(at)
        return module.d[off:off + size]

    slots = {}
    for slot, name, target, code in (
        (0x130, "IsEntityListener", 0x6b0680, "32c0c3"),
        (0x170, "GetSaveGameRelevance", 0x6b03b0, "33c0c3"),
        (0x1f0, "OnEnterProcessingRange", 0x6b03c0, "c20000"),
        (0x1f8, "OnExitProcessingRange", 0x6b03d0, "c20000"),
        (0x248, "OnProcess", 0x6b08c0, "c20000"),
        (0x250, "OnPostRead", 0x6b08d0, "c20000"),
        (0x290, "OnListenEntityEvent", 0x6b02e0, "32c0c3"),
    ):
        thunk = struct.unpack("<Q", read(game, 0xeb78e0 + slot, 8))[0] - game.base
        opcode, displacement = struct.unpack("<Hi", read(game, thunk, 6))
        assert opcode == 0x25ff
        imported = game.iat[thunk + 6 + displacement]
        assert imported == "Engine.dll!" + engine.exports[target]
        assert f"?{name}@eCEntityPropertySet@@" in imported
        assert read(engine, target, len(code) // 2).hex() == code
        slots[name] = {"slot": hex(slot), "target": hex(target), "bytes": code}

    for slot, target in ((0xe8, 0x7a61e0), (0x110, 0x7a6340), (0x240, 0x7a6150)):
        assert struct.unpack("<Q", read(game, 0xeb78e0 + slot, 8))[0] - game.base == target

    sites = {}
    for module, name, at, code, role in (
        (game, "Game.dll", 0x7a61e0, "b81a000000c3", "Label native type 26"),
        (game, "Game.dll", 0x7a6340, "b001c3", "Label returns true for template referencing"),
        (game, "Game.dll", 0xf63308, "00004842", "Both boundary callbacks load radius 50"),
        (engine, "Engine.dll", 0x6af2c4, "ff90100100003c017450", "Referenced sets take the clone branch"),
        (engine, "Engine.dll", 0x6af327, "ff9088010000488bd0488bcb488bf8e85534ffff", "Clone and pass the set to SetPropertySet"),
        (engine, "Engine.dll", 0x6a287b, "4d85ff0f84c0000000", "SetPropertySet takes the append branch if the type is absent"),
        (engine, "Engine.dll", 0x6a29af, "896b48488bce488b43404a8934f8", "Append updates the count and stores the source pointer"),
        (engine, "Engine.dll", 0x6af40d, "e8be32ffff", "Patch removes destination types absent from the source"),
    ):
        assert read(module, at, len(code) // 2).hex() == code, (name, hex(at))
        sites[hex(at)] = {"module": name, "bytes": code, "role": role}

    bounds = {}
    for name, at in (("Label", 0x7a6150), ("FreePoint", 0x7a5360)):
        code = read(game, at, 48)
        assert code[:8].hex() == "4883ec38f30f1015"
        assert at + 12 + struct.unpack_from("<i", code, 8)[0] == 0xf63308
        assert code[12:39].hex() == "488bca488d54242048c744242000000000c744242800000000ff15"
        target = at + 43 + struct.unpack_from("<i", code, 39)[0]
        assert "SetBox@bCBox" in game.iat[target]
        assert code[43:].hex() == "4883c438c3"
        bounds[name] = {"rva": hex(at), "center": [0, 0, 0], "extent": 50}

    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps({
        "module_sha256": hashes,
        "inherited_slots": slots,
        "sites": sites,
        "boundary_callbacks": bounds,
    }, indent=2) + "\n", encoding="utf-8")
    print(f"Label presence: {len(slots)} inherited slots, {len(sites)} spans, {len(bounds)} boundary callbacks")


if __name__ == "__main__":
    main()
