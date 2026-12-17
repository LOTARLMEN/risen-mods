"""Generate offline particle fixtures using the unmodified Rev.2045 boundary callback."""

import argparse
import ctypes as c
import hashlib
import json
import math
import os
from pathlib import Path
import struct


RECORD_FIELDS = (0x0C, 0x10, 0x14, 0x60, 0x64, 0x68, 0x6C, 0x70, 0x74,
                 0xB8, 0xBC, 0x90, 0xB0, 0xC8)
MODULE_SHA256 = {
    "Engine.dll": "89ff6dcc07053e876948b02faa3a098fc66b9443d7e0c7e5525ecaa7a7b07c76",
    "SharedBase.dll": "d7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088",
}


def setup_function(module, export):
    function = getattr(module, export)
    function.argtypes = [c.c_void_p, c.c_void_p]
    function.restype = None
    return function


def bits(values):
    values = tuple(values)
    return list(struct.unpack(f"<{len(values)}I", struct.pack(f"<{len(values)}f", *values)))


def matrix_at(x, y, z, yaw):
    cosine, sine = math.cos(yaw), math.sin(yaw)
    return (c.c_float * 16)(cosine, 0, -sine, 0, 0, 1, 0, 0, sine, 0, cosine, 0, x, y, z, 1)


def pose_records(coordinates, index):
    position = (420.25, 210, 390) if coordinates == 0 else (12.75, -4, 35)
    first = bits((*position, 2.25, 10, 8.5, 1, 0, 2, 3, 3, 1, 0.5)) + [0]
    second = bits((position[0] + 24 + index, position[1] - 30, position[2] + 9,
                   6, 1, 3, 0, 1, 0, 2, 6, 1, 1)) + [2]

    # Rejected points would substantially widen the result if included.
    rejected = list(first)
    rejected[:3] = bits((5000, -5000, 2000))
    cases = [
        {9: bits([4])[0]},
        {13: 1},
        {11: 0},
        {12: bits([-1])[0]},
        dict.fromkeys((3, 4, 5), 0),
        dict.fromkeys((6, 7, 8), 0),
    ]
    for changes in cases:
        record = rejected.copy()
        for field, value in changes.items():
            record[field] = value
        yield record
    yield first
    yield second


def run_capture(calculate, invert, transform, matrix, coordinates, records, reset):
    # Only the noninstanced callback executes on these synthetic storage objects.
    # It reads the owner matrix in coordinate mode 0 and never dispatches through the owner.
    owner = c.create_string_buffer(0xA0)
    c.memmove(c.addressof(owner) + 0x60, matrix, c.sizeof(matrix))
    particle = c.create_string_buffer(0x420)
    buffer = c.create_string_buffer(0xD0 * len(records))
    for index, record in enumerate(records):
        for field, value in zip(RECORD_FIELDS, record, strict=True):
            struct.pack_into("<I", buffer, index * 0xD0 + field, value)
    struct.pack_into("<Q", particle, 0x10, c.addressof(owner))
    struct.pack_into("<I", particle, 0xB0, coordinates)
    struct.pack_into("<QI", particle, 0x388, c.addressof(buffer), len(records))
    callback = (c.c_float * 6)()
    calculate(particle, callback)
    accepted = struct.unpack_from("<I", particle, 0x414)[0]
    assert accepted == (0 if reset else 2), (coordinates, accepted)
    if reset:
        assert bits(callback) == [0] * 6
    inverse = None
    if coordinates == 0 and accepted:
        inverted = (c.c_float * 16)()
        invert(matrix, inverted)
        inverse = bits(inverted)
    world = (c.c_float * 6)(*callback)
    transform(world, matrix)
    return {
        "ok": True, "reset": reset, "coordinates": coordinates, "entry_count": len(records),
        "accepted": accepted, "callback": bits(callback), "before": [0] * 6, "local": bits(callback),
        "world_node": bits(world), "world_tree": bits(world), "matrix": bits(matrix),
        "inverse": inverse, "records": records,
    }


def check_master_lookup(engine, calculate):
    lookup = getattr(engine, "?GetMasterInstance@eCParticleModule@@QEAAPEAVeCParticle_PS@@PEBV2@@Z")
    lookup.argtypes = [c.c_void_p, c.c_void_p]
    lookup.restype = c.c_void_p
    get_creator = c.WINFUNCTYPE(c.c_void_p, c.c_void_p)
    creator = c.create_string_buffer(16)
    other_creator = c.create_string_buffer(16)
    master = c.create_string_buffer(0x420)
    other_master = c.create_string_buffer(0x420)
    creator_address = c.addressof(creator)
    master_address = c.addressof(master)
    resolved_creator = 0

    @get_creator
    def resolve_creator(_owner):
        return resolved_creator or None

    owner_vtable = (c.c_void_p * (0x170 // c.sizeof(c.c_void_p) + 1))()
    owner_vtable[-1] = c.cast(resolve_creator, c.c_void_p).value
    owner = c.c_void_p(c.addressof(owner_vtable))
    particle = c.create_string_buffer(0x420)
    # The image hash pins the vtable used by the native exact-class fast path.
    struct.pack_into("<Q", particle, 0, engine._handle + 0x9BBBD8)

    # One bucket forces distinct creators to share a chain.
    module = c.create_string_buffer(0x70)
    buckets = (c.c_void_p * 1)()
    struct.pack_into("<QI", module, 0x58, c.addressof(buckets), len(buckets))
    entry = c.create_string_buffer(0x38)
    other_entry = c.create_string_buffer(0x38)
    struct.pack_into("<QQ", entry, 0, creator_address, master_address)
    struct.pack_into("<QQ", other_entry, 0, c.addressof(other_creator), c.addressof(other_master))

    cases = {}

    def check(name, instance, expected):
        before = bytes(module), bytes(buckets), bytes(entry), bytes(other_entry)
        assert lookup(module, instance) == expected, name
        assert (bytes(module), bytes(buckets), bytes(entry), bytes(other_entry)) == before, name
        cases[name] = "cached master" if expected else "no master"

    check("null instance", None, None)
    check("missing owner", particle, None)
    struct.pack_into("<Q", particle, 0x10, c.addressof(owner))
    check("missing creator", particle, None)
    resolved_creator = creator_address
    check("empty bucket", particle, None)
    buckets[0] = c.addressof(other_entry)
    check("other creator in bucket", particle, None)
    struct.pack_into("<Q", other_entry, 0x30, c.addressof(entry))
    check("cached master behind other creator", particle, master_address)

    # Without a creator, the lookup returns before using the module pointer.
    resolved_creator = 0
    particle[0x29D] = b"\x01"
    struct.pack_into("<I", particle, 0xB0, 1)
    sample = bits((12.75, -4, 35, 2.25, 10, 8.5, 1, 0, 2, 3, 3, 1, 0.5)) + [0]
    buffer = c.create_string_buffer(0xD0)
    for field, value in zip(RECORD_FIELDS, sample, strict=True):
        struct.pack_into("<I", buffer, field, value)
    struct.pack_into("<QI", particle, 0x388, c.addressof(buffer), 1)
    output = (c.c_float * 6)()
    calculate(particle, output)
    populated = bits(output)
    assert populated == bits((10.5, -14, 26.5, 15, 6, 43.5))
    assert struct.unpack_from("<I", particle, 0x414) == (1,)
    struct.pack_into("<I", particle, 0x390, 0)
    calculate(particle, output)
    empty = bits(output)
    assert empty == [0] * 6
    assert struct.unpack_from("<I", particle, 0x414) == (0,)
    return {
        "cached_master_lookup": cases,
        "missing_creator_fallback": {"populated_box": populated, "empty_box": empty},
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--game", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--master-lookup", action="store_true", help="also check native master lookup and fallback")
    args = parser.parse_args()
    binary = args.game.resolve() / "bin"
    for name, expected in MODULE_SHA256.items():
        assert hashlib.sha256((binary / name).read_bytes()).hexdigest() == expected, name
    system_version = c.WinDLL(str(Path(os.environ["WINDIR"]) / "System32/version.dll"))
    shared = c.WinDLL(str(binary / "SharedBase.dll"), winmode=0x1100)
    engine = c.WinDLL(str(binary / "Engine.dll"), winmode=0x1100)
    calculate = setup_function(engine, "?CalcExtents@eCParticle_PS@@IEBAXAEAVbCBox@@@Z")
    invert = setup_function(shared, "?GetInverted@bCMatrix@@QEBAXAEAV1@@Z")
    transform = setup_function(shared, "?Transform@bCBox@@QEAAXAEBVbCMatrix@@@Z")
    args.out.mkdir(parents=True, exist_ok=True)
    for coordinates, name in enumerate(("independent", "relative")):
        for index, yaw in enumerate((0, math.pi / 2, math.radians(37), math.radians(-23))):
            reset = index == 3
            matrix = matrix_at(200, 200, 300, yaw)
            records = [] if reset else list(pose_records(coordinates, index))
            capture = run_capture(calculate, invert, transform, matrix, coordinates, records, reset)
            suffix = "reset" if reset else str(index)
            (args.out / f"{name}-{suffix}.json").write_text(json.dumps(capture) + "\n", encoding="utf-8")
    print("Particle callback: six nonempty samples, 48 records, two empty samples")
    if args.master_lookup:
        report = {"module_sha256": MODULE_SHA256, **check_master_lookup(engine, calculate)}
        (args.out / "master-lookup.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        print("Checked six native lookups and two buffer fallbacks")


if __name__ == "__main__":
    main()
