"""Verify Rev.2045 AIZone security dispatch and resolve mounted callbacks against ScriptInit."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct


SCRIPT_GAME = "scripts/Script_Game.dll"
ROOM_SECURITY = 0xEEBD0
SPANS = {
    "Game.dll": (
        (0x499D50, "488d4138c3", "Callback accessor returns +0x38"),
        (0x4A7D13, "488d1586e1a000488bf9ff90b0000000488d4f38488bd3ff1538276100",
         "Setter notifies and assigns the script proxy at +0x38"),
    ),
    "Script.dll": (
        (0x2083CC, "ff153e2b0900", "Entity setter calls Game SetSecurityLevelFunc"),
        (0x208404, "ba4a000000ff90980100004885c0740d", "Entity getter looks up type 74"),
        (0x20841C, "e9bfef000033c04883c4205bc3", "Delegate to PSAIZone getter or return zero"),
        (0x217424, "488d4838ff151a30080084c07436", "Check the proxy before dispatch"),
        (0x21744B, "488d4f384533c94533c033d2488b5c24304883c4205f48ff25982f0800",
         "Forward the proxy return with null self, other and argument"),
        (0x21746D, "33c04883c4205fc3", "Missing or invalid callback returns zero"),
    ),
    "Engine.dll": (
        (0x6B5770, "488b41084885c0740a48837818007403b001c332c0c3",
         "IsScriptValid requires a script record with a function pointer"),
        (0x6B58BC, "ff15cee314003c01750833c04883c4205bc3", "Empty proxy name has no script"),
        (0x6B58E6, "ff15b4fb1400488d4c2440ff1589fa1400", "Trim both ends before lookup"),
        (0x6B5978, "ff15cae3140084c0750b488b5b384885db75e533db",
         "Compare names exactly and use a null table entry if none matches"),
        (0x92CB0, "e9bb2d6200", "Script proxy operator dispatches to CallScript"),
        (0x6B5B05, "488b014c8bcf488b55084c8bc648895c2420ff90a0010000",
         "Dispatch through the script admin with the resolved record and arguments"),
    ),
    SCRIPT_GAME: (
        (0xEEBF1, "ff1509441100488d1532ec1300", "Read the entity's separate property-name overrides"),
        (0xEEE9A, "83ffff7455", "Fall through to the room when no override matched"),
        (0xEEEC2, "8bf085f6742c", "Fall through to the room when the override returned zero"),
        (0xEEEF4, "488d5540498bceff15af401100488d4d40ff154d4b1100",
         "Get the entity's room and read the room's AIZone security result"),
        (0xBFAD3, "83f8037c65", "AssessPlayerRoom branches on security level >=3"),
        (0xBFB3D, "83f8027545", "AssessPlayerRoom checks the level-2 branch"),
        (0xBFB87, "83f8010f852dffffff", "AssessPlayerRoom checks the level-1 branch"),
        (0xBF591, "b801000000", "SL_Public returns 1"),
        (0xC0471, "b802000000", "SL_Watched returns 2"),
        (0xC03B1, "b803000000", "SL_Forbidden returns 3"),
        (0xC0C8D, "ff15b5231400", "SL_DonTemple checks the CAP game variable"),
        (0xC0CB8, "ff158a231400", "SL_DonTemple checks DonTemple_Public"),
        (0xC0CE3, "ff1527241400", "SL_DonTemple checks the harbour quest result"),
        (0xC0CF7, "84db75184084f675134084ff7407bb01000000eb09bb03000000eb0233db",
         "SL_DonTemple can return 0, 1 or 3 based on current game state"),
    ),
}
ROOM_CALLERS = {
    0xB4AB5: 0xB4980, 0xB877C: 0xB8625, 0xBBDFC: 0xBBD40, 0xBFACE: 0xBF910,
    0xBFE82: 0xBFC10, 0xC18A9: 0xC1740, 0xC4BA1: 0xC4AB7, 0xCFBD4: 0xCF450,
    0xD0437: 0xD03A0, 0xD3F4C: 0xD3F0F, 0xD4975: 0xD487F, 0xDBE83: 0xDBA33,
}


def room_callers(pe, helper):
    imports, calls = [], []
    getter = "Script.dll!?GetAIZoneSecurityLevel@Entity@@QEBA?AW4gESecurityLevel@@XZ"
    for start, data in helper["text_sections"](pe):
        pattern = rb"(?=(\xe8|\xe9|\xff[\x15\x25])(.{4}))"
        for match in re.finditer(pattern, data, re.S):
            at = start + match.start()
            target = at + len(match[1]) + 4 + struct.unpack("<i", match[2])[0]
            if len(match[1]) == 1 and target == ROOM_SECURITY:
                calls.append(at)
            if len(match[1]) == 2 and pe.iat.get(target) == getter:
                imports.append(at)
    assert imports == [0xEEF05], imports
    assert calls == list(ROOM_CALLERS), calls
    functions = dict(helper["functions"](pe))
    for at, start in ROOM_CALLERS.items():
        assert start <= at < functions[start], hex(at)
    return {hex(at): pe.exports.get(start, hex(start)) for at, start in ROOM_CALLERS.items()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--game", required=True, type=Path)
    parser.add_argument("--owners", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    pe_type = runpy.run_path(str(root / "tools/pe_disasm.py"))["PE"]
    helper = runpy.run_path(str(root / "tools/check-gameplay-routine-consumers.py"))
    domain = runpy.run_path(str(root / "tools/check-gameplay-routine-domain.py"))
    catalogue = root / "rust/risen-formats/data/property-set-types-rev2045.json"
    hashes = json.loads(catalogue.read_text())["module_sha256"]
    hashes.update({"Script.dll": "40b5a9334d136b2e87231afefce211838c5dfe7d063f0edc55834bb6ef5a4549",
                   SCRIPT_GAME: domain["SCRIPT_GAME_SHA"]})
    modules = {module: pe_type(args.game / "bin" / module) for module in hashes}
    sites = {}
    for module, digest in hashes.items():
        pe = modules[module]
        assert hashlib.sha256(pe.d).hexdigest() == digest, module
        sites[module] = {}
        for at, code, meaning in SPANS[module]:
            off = pe.off(at)
            assert pe.d[off:off + len(bytes.fromhex(code))].hex() == code, (module, hex(at))
            sites[module][hex(at)] = {"bytes": code, "role": meaning}

    script = modules[SCRIPT_GAME]
    tables, count = helper["registrations"](script, domain["GETTER"])
    scripts = tables["Script"]
    assert len(scripts) == 1238 and sum(map(len, tables.values())) == count == 1867
    callbacks = {name: handler for name, handler in sorted(scripts.items()) if name.startswith("SL_")}
    assert len(callbacks) == 14
    assert script.exports[0xBF4F0] == callbacks["SL_Public"], callbacks["SL_Public"]
    assert "SL_None" not in scripts

    owners = json.loads(args.owners.read_text(encoding="utf-8-sig"))
    observed = owners["aizone_security"]
    present = observed["callbacks"]
    unresolved = {name: rows for name, rows in present.items() if name not in scripts}
    assert owners["files"] == 3092 and len(owners["caches"]) == 2
    assert sum(observed["absent"].values()) == 1125
    assert sum(map(len, present.values())) == 86 and len(present) == 13
    assert list(unresolved) == ["SL_None"] and len(unresolved["SL_None"]) == 3
    assert present.keys() - unresolved.keys() <= callbacks.keys()
    assert len(observed["refusals"]) == 5

    report = dict(module_sha256=hashes, sites=sites, room_security_callers=room_callers(script, helper),
                  script_table=len(scripts), registered_security_scripts=callbacks,
                  unreferenced_security_scripts=sorted(callbacks.keys() - present.keys()),
                  mounted_resolved={name: len(rows) for name, rows in present.items() if name in scripts},
                  mounted_unresolved=unresolved, mounted_absent=sum(observed["absent"].values()))
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"AIZone security: {sum(map(len, sites.values()))} instruction spans, {len(ROOM_CALLERS)} helper calls, "
          "83 resolved callbacks and 3 historical SL_None references")


if __name__ == "__main__":
    main()
