"""Pin portal/occluder mesh-refresh dependencies without executing Engine callbacks."""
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
    p.add_argument('--survey', type=Path, required=True)
    args = p.parse_args()
    root = Path(__file__).resolve().parents[1]
    PE = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    pe = PE(str(args.game / 'bin/Engine.dll'))
    digest = '89ff6dcc07053e876948b02faa3a098fc66b9443d7e0c7e5525ecaa7a7b07c76'
    assert hashlib.sha256(pe.d).hexdigest() == digest
    sites, footprints, vtables = [], [], {}

    def check(at, code, meaning):
        data = bytes.fromhex(code)
        assert pe.d[pe.off(at):pe.off(at) + len(data)] == data, (hex(at), meaning)
        sites.append(dict(rva=hex(at), bytes=code, meaning=meaning))

    def imported(at, fragment, meaning):
        check(at, 'ff15', meaning)
        target = at + 6 + struct.unpack_from('<i', pe.d, pe.off(at + 2))[0]
        assert fragment in pe.iat[target], (hex(at), pe.iat[target])
        sites[-1]['import'] = pe.iat[target]

    def direct(at, target, meaning, jump=False):
        check(at, 'e9' if jump else 'e8', meaning)
        assert at + 5 + struct.unpack_from('<i', pe.d, pe.off(at + 1))[0] == target
        sites[-1]['target'] = hex(target)

    # Complete contiguous disassembly footprints, including split-pdata blocks. These
    # are not an exhaustive CFG, indirect-callee or exception-unwind review.
    for at, n, sha in [
        (0x676720, 0xbc3, '62366ff5f4c0fcdf329730e95ab7b49a7282cdecbc496d1b6fc647585fc39a02'),
        (0x6799b0, 0x59c, '020aa80d3aa4ec36ac51103798fd07362dd7dd1c40fc6a680e5d91575c988337'),
        (0x677e20, 0x87, '46b9068764667adfbd40211ec7c9d1b84973672c621b0fe2e8b0c0538488e379'),
        (0x679930, 0x79, '84508d89cd542974d8b4ac7f8e0b7dbb1ad862485a5ec05e5039454980f0964a'),
        (0x677f00, 0xa1, '6125d1572b5a55f2bfd8c3feff6eb35a8e8ec4ad6a7aa056fdd371f685dcc30d'),
        (0x67a160, 0x89, '0004562a36b64c7c22a82f65b5c57774d429dc58c5f740eff1147273e33757f8'),
        (0x67a270, 0x2a, 'f3412c227fa54d5afdb13a6f166eb7ee922589d538b8f13a293f451105313986'),
    ]:
        assert hashlib.sha256(pe.d[pe.off(at):pe.off(at) + n]).hexdigest() == sha
        footprints.append(dict(rva=hex(at), size=n, sha256=sha))
    for cls, matrix, boundary in [('eCOccluder_PS', 0x677e20, 0x677ec0), ('eCPortalRoom_PS', 0x679930, 0x67a230)]:
        vt = next(r for r, n in pe.exports.items() if n == f'??_7{cls}@@6B@')
        slots = {0x240: boundary, 0x278: matrix}
        if cls == 'eCPortalRoom_PS': slots[0x250] = 0x67a270
        for slot, target in slots.items():
            assert struct.unpack_from('<Q', pe.d, pe.off(vt + slot))[0] - pe.base == target
        vtables[cls] = dict(rva=hex(vt), slots={hex(s): hex(t) for s, t in slots.items()})
    check(0x677ef0, 'b803000000c3', 'Current Occluder outer version3')
    check(0x67a260, 'b804000000c3', 'Current PortalRoom outer version4; historical3 remains a corpus frame')
    check(0x677e3c, '488b41104885c07441', 'Occluder matrix refresh requires attached owner')
    imported(0x677e49, 'IsEmpty@bCString', 'Occluder empty mesh name skips rebuilding')
    direct(0x677e56, 0x676720, 'Nonempty attached Occluder matrix update rebuilds mesh')
    check(0x67994c, '488b41104885c07433', 'Room matrix refresh requires attached owner')
    direct(0x679958, 0x6799b0, 'Room attached matrix update rebuilds without the Occluder empty-name gate')
    direct(0x677f45, 0x676720, 'Occluder mesh setter shares nonempty owner rebuild')
    direct(0x67a192, 0x6799b0, 'Room mesh setter rebuilds when attached')
    imported(0x67a27d, 'IsValid@bCBox', 'Room OnPostRead tests stored box only')
    check(0x67a283, '84c0750d', 'A valid stored room box skips mesh regeneration in OnPostRead')
    direct(0x67a28f, 0x6799b0, 'Invalid stored room box tail-calls mesh rebuild', True)
    check(0x6767f3, 'f6461810', 'Occluder owner-world access depends on PS attachment state')
    check(0x67680f, '4883c060', 'Occluder rebuilding reads owner world matrix +0x60')
    check(0x676813, '488d5630b902000000', 'Occluder resolves MeshFileName +0x30 as resource type2')
    direct(0x676820, 0x684050, 'Occluder uses shared resource resolver')
    check(0x67684a, '8b503885d20f845c0a0000', 'Zero resource state refuses Occluder rebuild')
    direct(0x67686f, 0x6843e0, 'Occluder resource state3 uses CacheResource')
    direct(0x67687c, 0x6852d0, 'Occluder resource states1/2 queue data')
    imported(0x67688c, 'SetBox@bCBox', 'Occluder cached box copies resource Boundary +0x70')
    direct(0x67689d, 0xdbcc0, 'Occluder also consumes position geometry')
    imported(0x676d57, 'GetInvTranslated@bCVector', 'Occluder triangle processing derives edge vectors')
    imported(0x676e0e, 'TransformDirection@bCVector', 'Occluder shape processing uses owner matrix')
    direct(0x6771e7, 0x677320, 'Occluder rebuild creates edges, not just a box')
    direct(0x6771ef, 0x677700, 'Occluder rebuild creates shapes')
    check(0x6799ca, '488d5138b902000000', 'Room resolves MeshFileName +0x38 as resource type2')
    direct(0x6799d3, 0x684050, 'Room uses shared resource resolver')
    check(0x6799f9, '8b403885c00f841a050000', 'Zero resource state takes room error path')
    direct(0x679a3e, 0x6843e0, 'Room resource state3 uses CacheResource')
    direct(0x679a4b, 0x6852d0, 'Room resource states1/2 queue data')
    check(0x679a50, '498d5670498d4c2440', 'Room local cached box is resource Boundary, not world-transformed vertices')
    imported(0x679a59, 'SetBox@bCBox', 'Room replaces its callback box before topology construction')
    direct(0x679a72, 0xdbcc0, 'Room also loads mesh positions')
    check(0x679d5f, '498b742410', 'Room fetches attached owner for vertex transformation')
    check(0x679d70, '488d5660', 'Room vertices use owner world matrix +0x60')
    imported(0x679d77, 'AEBVbCMatrix@@', 'Room transforms every loaded position by the owner matrix')
    direct(0x679d8c, 0x202d40, 'Room releases previous BSP before constructing new planes')
    imported(0x679e8b, 'bCPlane', 'Room topology derives planes from transformed triangles')
    imported(0x679ea0, 'Normalize@bCPlane', 'Room normalizes generated planes')
    direct(0x679ebd, 0x672f80, 'Room finishes through BSP construction helper; algorithm not modeled')
    shared_path = args.game.resolve() / 'bin/SharedBase.dll'
    shared_hash = 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'
    assert hashlib.sha256(shared_path.read_bytes()).hexdigest() == shared_hash
    system_version = c.WinDLL(str(Path(os.environ['WINDIR']) / 'System32/version.dll'))
    shared = c.WinDLL(str(shared_path), winmode=0x1100)
    valid = getattr(shared, '?IsValid@bCBox@@QEBA_NXZ')
    valid.argtypes, valid.restype = [c.c_void_p], c.c_bool
    observations = json.loads(args.survey.read_text(encoding='utf-8-sig'))['observations']
    invalid = []
    for name, row in observations.items():
        box_ = (c.c_uint32 * 6)(*row['stored_bits'])
        if not valid(box_): invalid.append(name)
    result = dict(module_sha256={'Engine.dll': digest, 'SharedBase.dll': shared_hash},
                  code_footprints=footprints, vtables=vtables, sites=sites,
                  native_stored_box_validity=dict(tested=len(observations), valid=len(observations)-len(invalid), invalid=invalid),
                  scope='Static refresh triggers/resource-state/world-matrix/topology dependencies only. '
                        'Contiguous disassembly spans include split-pdata blocks but do not establish '
                        'exhaustive indirect CFG or unwind behavior. Isolated SharedBase IsValid '
                        'checks stored corpus boxes only. No Engine callbacks executed, '
                        'BSP/cell reconstruction, accepted edit profile or game writes.')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print(f'Spatial mesh dependencies: {len(sites)} sites, {len(footprints)} code spans, {len(vtables)} vtables')


if __name__ == '__main__': main()
