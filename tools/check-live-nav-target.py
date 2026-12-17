"""Check the native calls and game-thread probe guards for Rev.2045."""

import hashlib
import json
from pathlib import Path
import re
import runpy
import struct


ROOT = Path(__file__).resolve().parents[1]
SOURCE = (ROOT / "mods/live-verbs/nav_target_probe.h").read_text(encoding="utf-8")
PE = runpy.run_path(str(ROOT / "tools/pe_disasm.py"))["PE"]
CATALOGUE = json.loads(
    (ROOT / "rust/risen-formats/data/property-set-types-rev2045.json").read_text()
)
MODULES = {name: PE(str(ROOT.parent / "bin" / name)) for name in ("Game.dll", "Script.dll", "Engine.dll")}
for name, image in MODULES.items():
    expected = CATALOGUE["module_sha256"].get(
        name, "40b5a9334d136b2e87231afefce211838c5dfe7d063f0edc55834bb6ef5a4549"
    )
    assert hashlib.sha256(image.d).hexdigest() == expected, name

EXPORTS = (
    ("Game.dll", 0x4a7f20, "?AccessOnlyPlayerAsTarget@gCNavPath_PS@@QEAAAEA_NXZ", "flagCode"),
    ("Game.dll", 0x8fb9e0, "?GetZone@gCNavigationAdmin@@QEAA?AW4bEResult@@AEBVbCVector@@AEAVbCPropertyID@@AEA_N_N@Z", "zoneCode"),
    ("Engine.dll", 0x21e5a0, "?GetPropertySet@eCEntity@@QEBAPEBVeCEntityPropertySet@@W4eEPropertySetType@@@Z", "propertyCode"),
    ("Script.dll", 0x208920, "?CanGoto@Entity@@QEBA_NAEBVbCVector@@@Z", "pointCode"),
    ("Script.dll", 0x2089d0, "?CanGoto@Entity@@QEBA_NAEBV1@@Z", "entityCode"),
    ("Script.dll", 0x236810, "?NewGame@World@@QEAAXXZ", "startCode"),
    ("Script.dll", 0x210b70, "?SetPageMode@GUI2@@QEAAXAEBW4gEPageMode@@_N@Z", None),
    ("Script.dll", 0x40e9e4, "gui2", None),
    ("Script.dll", 0x4179a8, "world", None),
)


def read(module, at, size):
    image = MODULES[module]
    offset = image.off(at)
    return image.d[offset:offset + size]


def exports(image):
    directory = image.off(image.dirs[0][0])
    _, _, count, functions, names, ordinals = struct.unpack_from("<6I", image.d, directory + 16)
    result = {}
    for index in range(count):
        name = struct.unpack_from("<I", image.d, image.off(names) + 4 * index)[0]
        ordinal = struct.unpack_from("<H", image.d, image.off(ordinals) + 2 * index)[0]
        at = struct.unpack_from("<I", image.d, image.off(functions) + 4 * ordinal)[0]
        result[image.cstr(image.off(name))] = at
    return result


def guard(module, at, name):
    match = re.search(rf"\b{name}\[\]\s*=\s*\{{([^}}]+)\}}", SOURCE)
    assert match, name
    expected = bytes(int(part.strip(), 0) for part in match[1].split(","))
    assert read(module, at, len(expected)) == expected, name


export_tables = {name: exports(image) for name, image in MODULES.items()}
for module, at, symbol, name in EXPORTS:
    assert symbol in SOURCE
    assert export_tables[module][symbol] == at, symbol
    if name:
        guard(module, at, name)
guard("Script.dll", 0x1e9370, "adminCode")
assert read("Script.dll", 0x208974, 5) == bytes.fromhex("e8f709feff")
assert read("Script.dll", 0x208abb, 5) == bytes.fromhex("e8b008feff")
assert read("Script.dll", 0x208a46, 11) == bytes.fromhex("ff15741f0900483bc67463")
assert read("Script.dll", 0x208ac6, 22) == bytes.fromhex("41b10140887c24284c8bc644887c2420ff15ac200900")
assert read("Game.dll", 0x9377a0, 6) == bytes.fromhex("b80a000000c3")
script = MODULES["Script.dll"]
nt = struct.unpack_from("<I", script.d, 0x3c)[0]
assert struct.unpack_from("<I", script.d, nt + 24 + 56)[0] == 0x4d1000
print(f"Live NavPath probe: {len(EXPORTS)} exports, seven runtime byte guards, verified player forwarding")
