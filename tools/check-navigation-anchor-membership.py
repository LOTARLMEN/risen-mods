"""Pin Rev.2045 Anchor/Interaction membership producers and compiled area loading."""

import argparse
import hashlib
import json
from pathlib import Path
import runpy
import struct


SPANS = {
    "Engine.dll": (
        (0x6A44E6, "f6412840488bd94889542420c744242801000000", "Attach-child sends event 1 with the child"),
        (0x6A4550, "488d542420488bcfff9090020000", "Dispatch attach to the current parent's property-set listeners"),
        (0x6A4436, "f6412840488bd94889542420c744242802000000", "Detach-child sends event 2 with the child"),
        (0x6A44A0, "488d542420488bcfff9090020000", "Dispatch detach to the current parent's property-set listeners"),
        (0x6A50C8, "488974244033f648894330c744244803000000", "Add-property-set sends event 3 with the added set"),
        (0x6A510F, "488d542440488bcfff9090020000", "Dispatch add after insertion"),
        (0x6A258A, "33f64c897c2420c744242804000000", "Remove-property-set sends event 4 with the removed set"),
        (0x6A25DC, "488d542420488bcfff9090020000", "Dispatch remove before detaching the set"),
        (0x6A25FD, "33d2498bcfff9090010000", "Clear the removed set's entity after the listener dispatch"),
    ),
    "Game.dll": (
        (0x7A6580, "8b4a0883e9010f84f700000083e9010f84ae00000083e901746883f9010f8523010000",
         "Anchor dispatches child events 1/2 and set events 3/4 separately"),
        (0x7A65C5, "e8d66b15008b434883e8014863f80f88ed0000", "Deregister Anchor and start from the last linked Interaction"),
        (0x7A65E0, "488b4b4033d2488b0cf9e8519011004883ef0179eb", "Clear each linked Interaction in reverse order"),
        (0x7A6631, "e8fa6a1500b001488b5c24304883c4205fc3", "Anchor's own add event registers and returns"),
        (0x7A665C, "ba28000000ff90980100004885c0745a33d2488bc8e8ca8f1100",
         "On child detach, clear the child's type-40 Interaction"),
        (0x7A669C, "ba28000000ff9098010000488bf84885c07417488b13488bcbff92f8000000488bd0488bcfe87a8f1100",
         "On child attach, give its type-40 Interaction the Anchor owner"),
        (0x8FD136, "8b4178488bfa85c074104c8b4170ffc8493b3cc0743a", "NavigationAdmin checks its Anchor list for duplicates"),
        (0x8FD15D, "488d5968488bcbe8c7b3bbff488b430848634b10488b5c243048897cc8f8", "Append the pointer to the separate Anchor list"),
        (0x8FD211, "8d41ff894378b801000000", "On deregistration, decrement the Anchor count"),
        (0x8BA175, "8b4a0883e9020f845e01000083e9010f84e500000083e9017455",
         "Interaction dispatches add event 3 and remove event 4"),
        (0x8BA20E, "e8bd68040033d2488bcfe823540000", "Deregister Interaction from the map and clear its Anchor"),
        (0x8BA2A3, "e818640400488b07488bcfff90f8000000488bc8ff153b1220004885c07428488bd0488bcfe873530000",
         "Register Interaction with the navigation map, then use its immediate parent"),
        (0x8BF655, "4881c198010000ff1596b71f00", "Resolve the old Anchor proxy at Interaction +0x198"),
        (0x8BF684, "e86772eeff33d2488d8e98010000ff1508b71f004885db",
         "Remove from the old list and clear the proxy before checking the new target"),
        (0x8BF69D, "488b03ba41000000488bcbff90980100004885c0741b488bd6488bc8e8a272eeff488bd3488d8e98010000ff15d2b61f00",
         "Add to the new list and set the proxy only if the target has type-65 Anchor"),
        (0x7A6974, "ffc8493b3cc0740685c075f4eb05", "Avoid duplicate Interaction pointers"),
        (0x7A6944, "8d41ff894348", "Remove a pointer from the ordered membership list"),
        (0x90CEF3, "498d8ee8010000ff15a0de1a00", "XNAV restores the area at +0x1e8 instead of the Anchor proxy"),
    ),
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--game", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    pe_type = runpy.run_path(str(root / "tools/pe_disasm.py"))["PE"]
    catalogue = root / "rust/risen-formats/data/property-set-types-rev2045.json"
    hashes = json.loads(catalogue.read_text())["module_sha256"]
    modules = {module: pe_type(args.game / "bin" / module) for module in SPANS}
    sites = {}
    for module, rows in SPANS.items():
        pe = modules[module]
        assert hashlib.sha256(pe.d).hexdigest() == hashes[module], module
        sites[module] = {}
        for at, code, role in rows:
            off = pe.off(at)
            assert pe.d[off:off + len(bytes.fromhex(code))].hex() == code, (module, hex(at))
            sites[module][hex(at)] = {"bytes": code, "role": role}

    game = modules["Game.dll"]
    slots = {}
    for cls, table, targets in (
        ("gCAnchor_PS", 0xEB8220, {0x130: 0x7A66E0, 0x290: 0x7A6570}),
        ("gCInteraction_PS", 0xF2B5E8, {0x130: 0x8BA310, 0x290: 0x8BA160}),
    ):
        assert game.exports[table] == f"??_7{cls}@@6B@"
        slots[cls] = {}
        for slot, target in targets.items():
            assert struct.unpack_from("<Q", game.d, game.off(table + slot))[0] - game.base == target
            slots[cls][hex(slot)] = hex(target)

    bindings = runpy.run_path(str(root / "tools/check-navigation-interaction-bindings.py"))
    loader = bindings["SPANS"]["Game.dll"][1]
    ranges = bindings["check_native"](args.game, {"Game.dll": (
        (0x8B9530, 0x8B95BD, "aa56447199d8e7dea727f808d0332849211c3296ece34f134e56ce70eb777138"),
        loader,
    )})

    report = dict(module_sha256=hashes, sites=sites, listener_slots=slots, project_writer_and_cache_loader=ranges)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"Anchor membership: {sum(map(len, sites.values()))} instruction spans, 4 listener slots, 2 code ranges")


if __name__ == "__main__":
    main()
