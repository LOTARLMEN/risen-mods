"""Verify the live Door/NavPath accessors and compare the two native area queries."""

import hashlib
from pathlib import Path
import re
import runpy
import struct


ROOT = Path(__file__).resolve().parents[1]
previous = runpy.run_path(str(ROOT / "tools/check-live-nav-target.py"))
read = previous["read"]
modules = previous["MODULES"]
source = (ROOT / "mods/live-verbs/nav_door_probe.h").read_text(encoding="utf-8")
bridge = (ROOT / "mods/live-verbs/main.cpp").read_text(encoding="utf-8")
segment_source = (ROOT / "mods/live-verbs/nav_door_segment.h").read_text(encoding="utf-8")

exports = (
    ("Game.dll", 0x499ce0, "?GetLinkedToEntityProxy@gCNavHelper_PS@@QEBAAEBVeCEntityProxy@@XZ", "firstCode"),
    ("Game.dll", 0x49a0c0, "?GetLinkedToSecondEntityProxy@gCNavHelper_PS@@QEBAAEBVeCEntityProxy@@XZ", "secondCode"),
    ("Game.dll", 0x8d0da0, "?GetNavPathEntityProxy@gCDoor_PS@@QEAAAEAVeCEntityProxy@@XZ", "pathCode"),
    ("Game.dll", 0x937a90, "?GetDoorEntity@gCNavPath_PS@@QEAAPEAVeCEntity@@XZ", "doorCode"),
    ("Engine.dll", 0x6b17f0, "?GetEntityID@eCEntityProxy@@QEBAAEBVbCPropertyID@@XZ", "proxyIdCode"),
    ("Engine.dll", 0x6b1760, "?GetGeometryEntity@eCEntityProxy@@QEBAPEBVeCGeometryEntity@@XZ", "geometryCode"),
    ("Engine.dll", 0x6b02f0, "?GetGeometryEntity@eCEntityPropertySet@@QEBAPEBVeCGeometryEntity@@XZ", "ownerGeometryCode"),
    ("Engine.dll", 0x6b1ac0, "?GetEntity@eCEntityProxy@@QEAAPEAVeCEntity@@XZ", "proxyEntityCode"),
    ("Engine.dll", 0x6aaeb0, "?GetWorldPosition@eCGeometryEntity@@QEBAAEBVbCVector@@XZ", "positionCode"),
    ("Game.dll", 0x993ff0, "?EnumEntities@gCWorld@@QEBAXP6A_NPEAVeCEntity@@PEAX@Z1K@Z", "enumerationCode"),
)
for module, at, symbol, name in exports:
    assert symbol in (bridge if name == "enumerationCode" else source), symbol
    assert previous["export_tables"][module][symbol] == at, symbol
    match = re.search(rf"\b{name}\[\]\s*=\s*\{{([^}}]+)\}}", source)
    assert match, name
    expected = bytes(int(part.strip(), 0) for part in match[1].split(","))
    offset = 0x4d if name == "enumerationCode" else 0
    assert read(module, at + offset, len(expected)) == expected, name

for module, size in (("Game.dll", 0x1417000), ("Engine.dll", 0xd3a000)):
    image = modules[module].d
    nt = struct.unpack_from("<I", image, 0x3c)[0]
    assert struct.unpack_from("<I", image, nt + 80)[0] == size, module
    assert hex(size) in source

types = (("Game.dll", 0x8d0de0, 57), ("Game.dll", 0x92a9f0, 12),
         ("Game.dll", 0x9377a0, 10), ("Engine.dll", 0x4f18d0, 94))
for module, at, type_id in types:
    assert read(module, at, 6) == b"\xb8" + struct.pack("<I", type_id) + b"\xc3"
    assert re.search(rf"nav\.property\(\w+,{type_id}\)", source)

game = modules["Game.dll"]
for at, code in (
    (0x8fae16, "4032ff"),
    (0x8fae8f, "f3440f11442430488d8eb8000000c6442428014c8d8da00000004c8d44246040887c2420"),
    (0x8fb9f3, "0fb6442470f30f1144243088442428c644242000"),
):
    assert read("Game.dll", at, len(bytes.fromhex(code))) == bytes.fromhex(code)
for at in (0x8faed8, 0x8fba07):
    code = read("Game.dll", at, 5)
    assert code[0] == 0xe8 and at + 5 + struct.unpack_from("<i", code, 1)[0] == 0x901470
for at in (0x8fad5f, 0x8fb9e4):
    code = read("Game.dll", at, 9 if at == 0x8fad5f else 8)
    assert at + len(code) + struct.unpack("<i", code[-4:])[0] == 0xf633f8
assert struct.unpack("<f", read("Game.dll", 0xf633f8, 4))[0] == -1.0
assert game.iat[0xabadf8] == "Engine.dll!?GetEntity@eCEntityProxy@@QEAAPEAVeCEntity@@XZ"
print(f"Live NavDoor probe: {len(exports)} exports and runtime byte guards, {len(types)} property-set types, matching query arguments")

for module, at, symbol in (
    ("Game.dll", 0x93ab10, "?Test3DPointOnPath@gCNavPath_PS@@QEAA_NAEBVbCVector@@PEAHPEAM@Z"),
    ("Game.dll", 0x93aa80, "?SetDoorEntity@gCNavPath_PS@@QEAAXPEAVeCEntity@@AEBVbCVector@@@Z"),
    ("Engine.dll", 0x4c64e0, "?GetInstance@eCApplication@@SAAEAV1@XZ"),
    ("Engine.dll", 0x4c1a90, "?IsEditorRunning@eCApplication@@UEBA_NXZ"),
):
    assert symbol in segment_source and previous["export_tables"][module][symbol] == at, symbol
for module, at, name in (
    ("Game.dll", 0x93ab10, "projectCode"),
    ("Game.dll", 0x93ab4f, "editorBranchCode"),
    ("Game.dll", 0x93aaa8, "segmentSlotsCode"),
    ("Game.dll", 0x93aae3, "currentFactorCode"),
    ("Engine.dll", 0x4c64e0, "applicationCode"),
    ("Engine.dll", 0x4c1a90, "editorCode"),
):
    match = re.search(rf"\b{name}\[\]\s*=\s*\{{([^}}]+)\}}", segment_source)
    assert match, name
    expected = bytes(int(part.strip(), 0) for part in match[1].split(","))
    assert read(module, at, len(expected)) == expected, name
engine = modules["Engine.dll"]
assert struct.unpack("<Q", read("Engine.dll", 0x972990 + 0x508, 8))[0] - engine.base == 0x4c1a90
assert read("Game.dll", 0x8fb2b7, 0x15).hex() == "4c8d8b14010000488bcb4c8d8310010000488d55a0"
assert read("Game.dll", 0x8fb2f5, 0xc).hex() == "8b8314010000898318010000"
assert read("Game.dll", 0x93a3ce, 6).hex() == "8b8310010000"
assert read("Game.dll", 0x93a440, 8).hex() == "f30f108314010000"
assert read("Game.dll", 0x93a45b, 8).hex() == "f30f108318010000"
pe = previous["PE"](ROOT.parent / "bin" / "Risen.exe")
assert hashlib.sha256(pe.d).hexdigest() == "a0c0e1a69c711d41971696506c80243fc29799b8570b642789e6be0f50122f89"
nt = struct.unpack_from("<I", pe.d, 0x3c)[0]
assert struct.unpack_from("<I", pe.d, nt + 8)[0] == 0x63c9b026
assert struct.unpack_from("<I", pe.d, nt + 80)[0] == 0x105000
off = pe.off(0x2a93)
code = pe.d[off:off + 6]
match = re.search(r"\beditorThunkCode\[\]\s*=\s*\{([^}]+)\}", segment_source)
assert match and code == bytes(int(part.strip(), 0) for part in match[1].split(","))
entry = 0x2a93 + 6 + struct.unpack_from("<i", code, 2)[0]
assert entry == 0x1c060
assert pe.iat[entry] == "Engine.dll!?IsEditorRunning@eCApplication@@UEBA_NXZ"
print("Live NavDoor segment: 4 exports, 7 byte guards, verified editor slot, import thunk and segment consumers")
