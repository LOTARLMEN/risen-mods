"""Check Rev.2045 Navigation routine selection and save restoration in the stock code."""

import argparse
import hashlib
import json
from pathlib import Path
import runpy
import struct


SCRIPT_GAME = "scripts/Script_Game.dll"
SPANS = {
    "Game.dll": (
        (0x4A8B23, "488d153ed5a000488bf9ff90b00000008b03488d152cd5a00089475c",
         "The reflected CurrentRoutine setter writes the supplied index"),
        (0x935B46, "4863415c488bd93b4168730e486bc038480341604883c4205bc3",
         "GetRoutine uses an unsigned index bounds check before looking up the name"),
        (0x935BD2, "488d05ef7896004883c4205bc3", "Return the static empty name for an invalid index"),
        (0x935BFF, "33db488bf2488bf93959687e230f1f40004863c3488bd6486bc83848034f60ff159c75180084c07570ffc33b5f687ce1",
         "SetRoutine compares exact names from the first entry and exits at the first match"),
        (0x935C86, "32c0488b5c2430488b7424384883c4205fc3488b742438b001895f5c488b5c24304883c4205fc3",
         "A miss returns false; a match stores the index and returns true"),
        (0x898660, "e8dbd40900488bd0488bcdff151f50220084c0746e",
         "The dialogue command compares the current and requested names"),
        (0x8986C5, "4c8b0f488d15c9ce62004533c0c687f000000001",
         "On a different name the command can mark ScriptRoutine RoutineChanged"),
        (0x8986E3, "488bd5488bcee802d50900488b6c244084c0752b",
         "The dialogue command then calls Navigation SetRoutine and tests its result"),
        (0x92C0D9, "e8d2420000837b68007519488d4b60e8b3e6d9ff488d15407b4b00488bc8ff155b231900",
         "The save post-read hook resets transient state and appends Start for an empty list"),
        (0x92C129, "e882420000837b68007519488d4b60e863e6d9ff488d15407d4b00488bc8ff150b231900",
         "The project post-read hook uses the same reset and empty-list rule"),
        (0x930280, "b801000000c3", "Navigation uses save relevance one"),
        (0x92C19B, "b8280000000fb7d048897c2440488bcbff15b70f1900488d4e50488bd3ff15621519008b565c488bcbff157e241900b201488bcbff152b1719008b5668488bcbff151f231900",
         "Write v40, a position, the signed index, an array marker and the routine count"),
        (0x92C1F0, "4963c6ba01000000486bf838488bcb48037e60ff155f0f1900488bd7488bcbff15e3221900488d5708488bcbff1566ef1800488d5718488bcbff1559ef1800488d5728488bcbff154cef180041ffc6443b76687cab",
         "Write each v1 routine, its inline name and all three point proxies in order"),
        (0x92C402, "488d565c488bcfff1511201900488d5540488bcfff15f41019004533f6488d55d0488bcf448975d0ff15e02019008b55d0458d46ff488d4e60e8c0d5b8ff458bfe443976687e5b",
         "Read the saved index and resize the routine array to the saved count"),
        (0x92C450, "4963c7488d5558486bd838488bcf48035e60ff15080d1900488bd3488bcfff1594201900488d5308488bcfff15ffec1800488d5318488bcfff15f2ec1800488d5328488bcfff15e5ec180041ffc7443b7e687cac",
         "Read the saved entries in order, including all three point proxies"),
        (0x935670, "4863415c488bd13b41687313", "Check the index before looking up the sleeping point"),
        (0x9356A0, "4863415c488bd13b41687313", "Check the index before looking up the working point"),
        (0x9356D0, "4863415c488bd13b41687313", "Check the index before looking up the relaxing point"),
    ),
    "Engine.dll": (
        (0x6A0D98, "0fb6540f0180faff740d498b47400fb6ca4c8b34c8eb034c8bf3",
         "Find the current property set by the saved type ID"),
        (0x6A0DC2, "4d85f60f8420020000498b06498bceff907001000083f8020f8554010000",
         "Skip a missing property set and otherwise ask the existing set for relevance"),
        (0x6A0F34, "83f8010f85fa000000498b06498bd4498bceff9060010000",
         "Call ReadSaveGame on the existing object for relevance one"),
        (0x6A108B, "488d3d2ef600000fb7c3498b0cc6488b01488b9078010000483bd70f858b000000",
         "Find the property set's save post-read override"),
        (0x6A1137, "ffd2e96effffff", "Call the post-read override before continuing the loop"),
    ),
    "Script.dll": (
        (0x22913B, "ba05000000ff90980100004885c07445", "Require a Navigation set on the entity"),
        (0x229164, "48ff25c5260700", "Forward to Game SetRoutine"),
        (0x229189, "48ff25a0260700", "Forward to Game SetRoutine on the resolved set"),
    ),
}

VTABLE = 0xF3AB50
SLOTS = {0x160: 0x92C3D0, 0x168: 0x92C170, 0x170: 0x930280, 0x178: 0x92C0D0}
RESET = (0x9303B0, 830, "23c5440b7fccec2346b588bfded4238401e8b7d47bec728381a92e11bccd4382")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--game", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    pe_type = runpy.run_path(str(root / "tools/pe_disasm.py"))["PE"]
    consumer = runpy.run_path(str(root / "tools/check-gameplay-routine-consumers.py"))
    domain = runpy.run_path(str(root / "tools/check-gameplay-routine-domain.py"))
    catalogue = root / "rust/risen-formats/data/savegame-sets-rev2045.json"
    hashes = json.loads(catalogue.read_text())["module_sha256"]
    hashes.update({"Script.dll": "40b5a9334d136b2e87231afefce211838c5dfe7d063f0edc55834bb6ef5a4549",
                   SCRIPT_GAME: domain["SCRIPT_GAME_SHA"]})
    modules = {name: pe_type(args.game / "bin" / name) for name in hashes}
    report = {}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[name], name
        sites = {}
        for at, encoded, role in SPANS.get(name, ()):
            code = bytes.fromhex(encoded)
            off = pe.off(at)
            assert pe.d[off:off + len(code)] == code, (name, hex(at))
            sites[hex(at)] = dict(bytes=encoded, role=role)
        report[name] = dict(sha256=hashes[name], sites=sites)

    game = modules["Game.dll"]
    for slot, target in SLOTS.items():
        actual, = struct.unpack_from("<Q", game.d, game.off(VTABLE + slot))
        assert actual == game.base + target, (hex(slot), hex(actual))
    at, size, digest = RESET
    off = game.off(at)
    assert hashlib.sha256(game.d[off:off + size]).hexdigest() == digest
    for literal in (0xDE3C34, 0xDE3E84):
        assert game.cstr(game.off(literal)) == "Start"
    calls = consumer["imported_calls"](modules[SCRIPT_GAME], "SetRoutine@PSNavigation")
    assert len(calls) == 1 and len(next(iter(calls.values()))) == 52
    assert all(site.startswith("call ") for sites in calls.values() for site in sites)
    report[SCRIPT_GAME]["direct_import_sites"] = calls
    report["Game.dll"].update(
        vtable={hex(slot): hex(target) for slot, target in SLOTS.items()},
        game_reset=dict(rva=hex(at), bytes=size, sha256=digest),
    )
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"Navigation routines: {sum(map(len, SPANS.values()))} spans, "
          f"{len(SLOTS)} virtual slots and 52 stock script calls")


if __name__ == "__main__":
    main()
