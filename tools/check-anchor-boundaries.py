"""Check Rev.2045 Anchor seed, runtime pointer-list dependencies and native seed arithmetic."""
import argparse
import ctypes as c
import hashlib
import json
import os
from pathlib import Path
import runpy
import struct


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--game', type=Path, required=True)
    p.add_argument('--out', type=Path, required=True)
    args = p.parse_args()
    root = Path(__file__).resolve().parents[1]
    PE = runpy.run_path(str(root/'tools/pe_disasm.py'))['PE']
    binary = args.game.resolve()/'bin'
    hashes = {'Game.dll': '63d7c9a6df9dc69d9fe3f768dff840adcf8f402d32cd20326b647abf9e239fd3',
              'SharedBase.dll': 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'}
    modules = {name: PE(str(binary/name)) for name in hashes}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[name], name
    game = modules['Game.dll']
    sites, functions = [], []

    def check(at, code, meaning):
        expected = bytes.fromhex(code)
        assert game.d[game.off(at):game.off(at)+len(expected)] == expected, (hex(at), meaning)
        sites.append(dict(rva=hex(at), bytes=code, meaning=meaning))

    def imported(at, name, meaning):
        check(at, 'ff15', meaning)
        target = at+6+struct.unpack_from('<i', game.d, game.off(at+2))[0]
        assert game.iat[target] == name, (hex(at), game.iat[target])
        sites[-1]['import'] = name

    def direct(at, target, meaning):
        check(at, 'e8', meaning)
        assert at+5+struct.unpack_from('<i', game.d, game.off(at+1))[0] == target
        sites[-1]['target'] = hex(target)

    # Complete reviewed function ranges pin branches as well as individual semantics below.
    for at, size, digest in [
        (0x7a66f0, 0xb3, '567130c2810e5cadce69f16f64b288a8499dd77186dc2bff461f8ab2abb6f966'),
        (0x7a6370, 0x19, 'bed77f394a4f9f6ec222d61bb29cad51807d65acff1452ae5797f17225e725c1'),
        (0x7a6390, 0xf1, 'f6e8face94da39bab198ff932a030e46d1f2af46338c90c6b2b86ccdb0448aa5'),
        (0x7a6570, 0x163, 'a32fbef2b1b900a9be276b62f19e66ce2bbd813b46675f25db5c69dcaa4416c2'),
        (0x7a67b0, 0x65, '6f7766f0c79bbdd2566139ae93994737821e53a350a336d25d34955ad6d91983'),
        (0x8bf640, 0x9e, 'ea8bf829c4e4690ef1ee968f65f0649934fa35f8ef1b6077bdce9167c3d31d25'),
        (0x7a68f0, 0x60, 'ce6b03313cba7c06b9b671da740abcb355776ebd323ba00f4e628819bfe76598'),
        (0x7a6960, 0x58, '763e635faa08a756e92487205034711be8c3df504457653f51c92518f20892da'),
    ]:
        assert hashlib.sha256(game.d[game.off(at):game.off(at)+size]).hexdigest() == digest
        functions.append(dict(rva=hex(at), size=size, sha256=digest))
    vt = next(at for at, name in game.exports.items() if name == '??_7gCAnchor_PS@@6B@')
    slots = {'0x240': '0x7a66f0', '0x128': '0x7a67b0'}
    for slot, target in slots.items():
        assert struct.unpack_from('<Q', game.d, game.off(vt+int(slot, 16)))[0]-game.base == int(target, 16)
    check(0x7a66ff, 'f30f1015', 'GetBoundary loads scalar seed radius')
    literal = 0x7a6707+struct.unpack_from('<i', game.d, game.off(0x7a6703))[0]
    assert literal == 0xf63360 and struct.unpack_from('<f', game.d, game.off(literal))[0] == 300.
    check(0x7a670d, '48c744242000000000', 'Seed center xy is zero')
    check(0x7a6719, 'c744242800000000', 'Seed center z is zero')
    imported(0x7a6726, 'SharedBase.dll!?SetBox@bCBox@@QEAAXAEBVbCVector@@M@Z', 'Seed is origin +/-300')
    imported(0x7a6745, 'SharedBase.dll!?Merge@bCBox@@QEAAXAEBVbCVector@@@Z', 'Explicit origin merge follows seed')
    check(0x7a674d, '395e48', 'Runtime Interaction pointer-array count at +0x48')
    check(0x7a6760, '488b4e40488b0c0f', 'Pointer array at +0x40, pointer stride8')
    imported(0x7a6768, 'Engine.dll!?GetGeometryEntity@eCEntityPropertySet@@QEAAPEAVeCGeometryEntity@@XZ', 'Linked Interaction geometry owner')
    imported(0x7a6771, 'Engine.dll!?GetWorldPosition@eCGeometryEntity@@QEBAAEBVbCVector@@XZ', 'Merges world positions directly, no local inverse')
    imported(0x7a677d, 'SharedBase.dll!?Merge@bCBox@@QEAAXAEBVbCVector@@@Z', 'World position expands the seed')
    check(0x7a6377, 'ba02000000', 'OnWrite emits version2 only; runtime array omitted')
    check(0x7a63a7, 'b801000000663b442478', 'Only historical version1 has extra discarded input')
    check(0x7a68d0, '488d4138c3', 'GetInteractPoints exposes runtime array at +0x38')
    check(0x7a6944, '8d41ff894348', 'RemoveInteractPoint decrements the runtime count')
    check(0x7a6994, '488d5938', 'AddInteractPoint grows the same runtime array')
    direct(0x8bf684, 0x7a68f0, 'SetAnchorPoint detaches old Interaction membership')
    direct(0x8bf6b9, 0x7a6960, 'SetAnchorPoint attaches new Interaction membership')
    direct(0x7a6631, 0x8fd130, 'Anchor listener registers with NavigationAdmin')
    direct(0x7a65c5, 0x8fd1a0, 'Anchor listener deregisters with NavigationAdmin')
    direct(0x7a66c1, 0x8bf640, 'Listener updates associated Interaction membership')
    imported(0x7a67b4, 'Engine.dll!?GetInstance@eCApplication@@SAAEAV1@XZ', 'IsVisual depends on application state')
    check(0x7a67c0, 'ff9208050000', 'IsVisual calls application virtual +0x508')
    check(0x7a67f5, '0fb68010010000', 'GameApp path reads runtime debug state at +0x110')

    system_version = c.WinDLL(str(Path(os.environ['WINDIR'])/'System32/version.dll'))
    shared = c.WinDLL(str(binary/'SharedBase.dll'), winmode=0x1100)
    set_box = getattr(shared, '?SetBox@bCBox@@QEAAXAEBVbCVector@@M@Z')
    set_box.restype = None; set_box.argtypes = [c.c_void_p, c.c_void_p, c.c_float]
    merge = getattr(shared, '?Merge@bCBox@@QEAAXAEBVbCVector@@@Z')
    merge.restype = None; merge.argtypes = [c.c_void_p, c.c_void_p]
    seed = (c.c_float*6)(); origin = (c.c_float*3)(0., 0., 0.)
    set_box(seed, origin, 300.); merge(seed, origin)
    bits = [struct.unpack('<I', struct.pack('<f', x))[0] for x in seed]
    result = dict(module_sha256=hashes, functions=functions, vtable=hex(vt), slots=slots,
                  sites=sites, seed_bits=bits,
                  scope='Native byte-checked Anchor dependencies and isolated SharedBase seed arithmetic only. '
                        'No native Game callback, Interaction list reconstruction or runtime execution.')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(result, indent=2)+'\n', encoding='utf-8')
    print('Anchor boundaries:', len(sites), 'sites;', len(functions), 'complete functions; native seed', list(seed))


if __name__ == '__main__':
    main()
