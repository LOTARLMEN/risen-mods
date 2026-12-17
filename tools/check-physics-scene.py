"""Read-only Rev.2045 PhysicsScene wire, registrations and inherited save relevance."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct

FIELDS = dict(IsPhysicsEnabled=0x20, GravityVector=0x24, DefaultSkinWidth=0x30,
              DefaultSleepLinVeloSquared=0x34, DefaultSleepAngVeloSquared=0x38,
              BounceTreshold=0x3c, DynFrictionScaling=0x40, StatFrictionScaling=0x44,
              MaximumAngularVelocity=0x48, SimulationFPS=0x4c)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--game', type=Path, required=True)
    p.add_argument('--out', type=Path, required=True)
    args = p.parse_args()
    root = Path(__file__).resolve().parents[1]
    PE = runpy.run_path(str(root/'tools/pe_disasm.py'))['PE']
    pe = PE(str(args.game/'bin/Engine.dll'))
    cat = json.loads((root/'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    sha = hashlib.sha256(pe.d).hexdigest()
    assert sha == cat['module_sha256']['Engine.dll']
    rows = [(int(r, 16), s) for r, s in re.findall(
        r'^([0-9a-f]+)\t([^\t]+)\t',
        (root/'notes/exports/Engine.txt').read_text(encoding='utf-8-sig'), re.M)]
    sites = []

    def raw(rva, n):
        off = pe.off(rva)
        assert off is not None, hex(rva)
        return pe.d[off:off+n]

    def export(prefix):
        hits = [r for r, s in rows if s.startswith(prefix)]
        assert len(hits) == 1, (prefix, hits)
        return hits[0]

    def check(rva, code, meaning):
        assert raw(rva, len(bytes.fromhex(code))) == bytes.fromhex(code), (hex(rva), meaning)
        sites.append(dict(rva=hex(rva), bytes=code, meaning=meaning))

    def call(rva, symbol):
        check(rva, 'ff15', symbol)
        target = rva+6+struct.unpack('<i', raw(rva+2, 4))[0]
        assert pe.iat[target] == symbol, (hex(rva), pe.iat[target])

    vt = export('??_7eCPhysicsScene_PS@@6B@')
    assert vt == 0x9c51b8
    slots = {}
    for off, prefix in [(8, '?GetVersion@eCPhysicsScene_PS@@'),
                        (0x48, '?OnRead@eCPhysicsScene_PS@@'),
                        (0x50, '?OnWrite@eCPhysicsScene_PS@@'),
                        (0xe8, '?GetPropertySetType@eCPhysicsScene_PS@@'),
                        (0x160, '?ReadSaveGame@eCEntityPropertySet@@'),
                        (0x168, '?WriteSaveGame@eCEntityPropertySet@@'),
                        (0x170, '?GetSaveGameRelevance@eCEntityPropertySet@@')]:
        target = struct.unpack('<Q', raw(vt+off, 8))[0]-pe.base
        assert target == export(prefix), (hex(off), prefix, hex(target))
        slots[hex(off)] = dict(target=hex(target), symbol=prefix)
    check(export('?GetVersion@eCPhysicsScene_PS@@'), 'b8d3000000c3', 'Version 211')
    check(export('?GetPropertySetType@eCPhysicsScene_PS@@'), 'b83f000000c3', 'Type 63')
    check(export('?GetSaveGameRelevance@eCEntityPropertySet@@'), '33c0c3', 'Inherited relevance 0')
    for name, off in FIELDS.items():
        check(export(f'?Access{name}@eCPhysicsScene_PS@@'), f'488d41{off:02x}c3', f'{name} +{off:#x}')
    literals = []
    begin, end = 0x661510, 0x661ff0
    for m in re.finditer(rb'\x48\x8d\x15(.{4})', raw(begin, end-begin), re.S):
        at = begin+m.start()+7+struct.unpack('<i', m[1])[0]
        name = raw(at, 100).split(b'\0')[0].decode('latin-1')
        if name in FIELDS:
            literals.append(name)
    assert literals == list(FIELDS), literals
    check(0x65fc37, 'bad3000000', 'Writer emits only u16 211')
    call(0x65fc3c, 'SharedBase.dll!??6bCOStream@@QEAAAEAV0@G@Z')
    check(0x65fc42, 'b0014883c428c3', 'Writer returns without additional class data')
    call(0x65fc68, 'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEAG@Z')
    check(0x65fc73, '6683f833', 'Versions <=51 consume obsolete temporary arrays')
    check(0x65fd47, 'b9d3000000663bc17318', 'Versions 52..210 read old member arrays; >=211 skip')
    check(0x65fd51, '488d4f60488bd3', 'Legacy notification array +0x60')
    check(0x65fd5d, '488d4f50488bd3', 'Legacy collision array +0x50')
    defaults = {0x24: 0, 0x28: 0xc4754000, 0x2c: 0, 0x30: 0x3a83126f,
                0x34: 0x3cb851ec, 0x38: 0x3ca0902e, 0x3c: 0xc0000000,
                0x40: 0x3f800000, 0x44: 0x3f800000, 0x48: 0x40e00000, 0x4c: 0x42700000}
    check(0x660ef2, 'c6412001', 'Native default IsPhysicsEnabled=true')
    check(0x660ef6, '894124', 'Default gravity X=0')
    check(0x660ef9, '89412c', 'Default gravity Z=0')
    for at, off in [(0x660f01, 0x28), (0x660f08, 0x30), (0x660f0f, 0x38),
                    (0x660f16, 0x34), (0x660f1d, 0x3c), (0x660f24, 0x40),
                    (0x660f2b, 0x44), (0x660f32, 0x48), (0x660f39, 0x4c)]:
        check(at, 'c741'+bytes([off]).hex()+struct.pack('<I', defaults[off]).hex(),
              f'Native default +{off:#x} bits {defaults[off]:08x}')
    report = dict(module_sha256={'Engine.dll': sha}, type_id=63, version=211,
                  fields=FIELDS, vtable_rva=hex(vt), slots=slots, sites=sites,
                  project_payload='u16 211 only; legacy arrays are not current project data',
                  save_relevance=0, default_bits={hex(k): f'{v:08x}' for k, v in defaults.items()},
                  scope='Read-only schema evidence; no edit policy or runtime/save compatibility claim.')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2)+'\n', encoding='utf-8')
    print(f'PhysicsScene: type 63, v211, 10 registrations, {len(sites)} native sites')


if __name__ == '__main__':
    main()
