"""Bounded Rev.2045 collider consumers/lifecycle/scale evidence; not exhaustive control flow."""
import argparse
import hashlib
import json
from pathlib import Path
import runpy
import struct


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    pe_type = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    helper = runpy.run_path(str(root / 'tools/check-gameplay-damage-door-consumers.py'))
    cat = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    hashes = {m: cat['module_sha256'][m] for m in ['Engine.dll', 'Game.dll']}
    hashes.update({'Script.dll': '40b5a9334d136b2e87231afefce211838c5dfe7d063f0edc55834bb6ef5a4549',
        'scripts/Script_Game.dll': 'f38f333910b7f171f8eb9a99936b5386c78dd758c3283e93a2b6a3f32e1d2383'})
    modules = {m: pe_type(str(args.game / 'bin' / m)) for m in hashes}
    for m, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[m], m
    scans = {}
    for m, pe in modules.items():
        scans[m] = dict(lookups=helper['lookups'](pe, 14, gap=128, comparison_gap=256),
                        imported_calls=helper['imported_calls'](pe, ['eCCollisionShape_PS', 'eCCollisionShape', 'PSCollisionShape']))
    counts = {m: len(s['lookups']) for m, s in scans.items()}
    assert counts == {'Engine.dll': 32, 'Game.dll': 11, 'Script.dll': 25, 'scripts/Script_Game.dll': 0}, counts
    sites = []

    def raw(module, rva, n):
        pe = modules[module]
        off = pe.off(rva)
        assert off is not None
        return pe.d[off:off+n]

    def check(module, rva, code, meaning):
        assert raw(module, rva, len(bytes.fromhex(code))) == bytes.fromhex(code), (module, hex(rva), meaning)
        sites.append(dict(module=module, rva=hex(rva), bytes=code, meaning=meaning))

    def direct(rva, target, meaning):
        check('Engine.dll', rva, 'e8'+struct.pack('<i', target-rva-5).hex(), meaning)

    def imported(module, rva, fragment):
        check(module, rva, 'ff15', fragment)
        target = rva+6+struct.unpack('<i', raw(module,rva+2,4))[0]
        symbol = modules[module].iat[target]
        assert fragment in symbol, (hex(rva),symbol)
        sites[-1]['import'] = symbol

    for rva, code, meaning in [
        (0x1c45b0, 'c6406801', 'unexported callback marks collider dirty, not nearest ColorSrcBlend export'),
        (0x651040, '807943000f94c0c3', 'IsReferencedByTemplate = !IsUnique'),
        (0x65100d, '4885c0b0017404', 'IsClimbable returns true for existing owner with no creator'),
        (0x651014, '0fb64344', 'normal IsClimbable reads authored byte'),
        (0x652c79, '807a5201750d', 'visual-owner bounds merge only OverrideEntityAABB shapes'),
        (0x652cdb, '488b01ff9078010000', 'ExitProcessingRange dereferences attached owner before using its name'),
        (0x656b12, '4c397858753b', 'native physics object checked before shape construction'),
        (0x656b4e, 'e95d420500', 'tail creates missing native physics object'),
        (0x656c2d, '0f2f0514a93900410f97c6', 'abs X-basis scale delta compares against 0.0001'),
        (0x65774d, '4584f67454', 'scaled triangle path refuses creation'),
        (0x652799, '837f3802751c', 'Range notification treats visibility range separately'),
        (0x6513f0, '83792806488bf1', 'matrix notification branches on collision group 6'),
        (0x6538dd, 'c7472802000000', 'OnPostRead repairs selected static shape group to Dynamic'),
        (0x653963, 'c6476000', 'OnPostRead with rigid body clears runtime AdaptToAABB'),
        (0x6537b8, '83793800', 'OnPostRead world-range zero can create physics object'),
    ]:
        check('Engine.dll',rva,code,meaning)
    direct(0x652b3c,0x6a5cc0,'GetBoundary tests owner HasVisual')
    direct(0x65264b,0x4d8bf0,'DisableCollision updates skeleton collision')
    direct(0x65266f,0x5f1e00,'DisableCollision updates buffered collision detection')
    direct(0x652677,0x654750,'DisableCollision clears touching shapes')
    direct(0x652743,0x5f1ec0,'Group update changes buffered collision group')
    direct(0x6527cd,0x6aadb0,'Range update can create physics object')
    direct(0x6537d0,0x6aadb0,'OnPostRead can create physics object')
    check('Game.dll',0x8e9d1d,'488983e8010000','CharacterMovement caches collider pointer at +0x1e8')
    imported('Game.dll',0x8e9842,'GetSourceShapePS@eCCollisionShape')
    imported('Game.dll',0x8e985e,'IsClimbable@eCCollisionShape_PS')
    check('Game.dll',0x8e9864,'84c00f843c040000','climb test rejects false IsClimbable')
    imported('Script.dll',0x209ebb,'HasPropertySet@eCEntity')
    check('Script.dll',0x209ec1,'3c017525','GetCollisionGroup first checks property-set presence')
    check('Script.dll',0x209eef,'33c0','GetCollisionGroup missing case returns zero')
    imported('Script.dll',0x209f42,'HasPropertySet@eCEntity')
    pe = modules['Engine.dll']
    lifecycle = {}
    for offset, target, name in [
        (0x138,0x6510b0,'IsPhysicRelevant@eCCollisionShape_PS'),
        (0x1f0,0x6b03c0,'OnEnterProcessingRange@eCEntityPropertySet'),
        (0x1f8,0x652cc0,'OnExitProcessingRange@eCCollisionShape_PS'),
        (0x240,0x652b00,'GetBoundary@eCCollisionShape_PS'),
        (0x248,0x6b08c0,'OnProcess@eCEntityPropertySet'),
        (0x250,0x6537b0,'OnPostRead@eCCollisionShape_PS'),
        (0x278,0x6513e0,'OnUpdatedWorldMatrix@eCCollisionShape_PS'),
    ]:
        assert struct.unpack('<Q',raw('Engine.dll',0x9c2fc8+offset,8))[0]-pe.base == target
        assert name in pe.exports[target]
        lifecycle[hex(offset)] = dict(target=hex(target),symbol=pe.exports[target])
    check('Engine.dll',0x6b03c0,'c20000','inherited OnEnterProcessingRange is a no-op')
    check('Engine.dll',0x6b08c0,'c20000','inherited OnProcess is a no-op')
    check('Engine.dll',0x6510b0,'b001c3','IsPhysicRelevant returns true')
    for vtable, offset, expected in [(0x9cfcb0,0x170,0x21cd10),(0x9cfcb0,0x178,0x21cd50)]:
        assert struct.unpack('<Q',raw('Engine.dll',vtable+offset,8))[0]-pe.base == expected
    assert struct.unpack('<f',raw('Engine.dll',0x9f1548,4))[0] == struct.unpack('<f',struct.pack('<f',0.0001))[0]
    imports = {}
    for m,s in scans.items():
        evidence = s['imported_calls']
        imports[m] = dict(imports=len(evidence['imports']), callers=len(evidence['calls']),
            sites=sum(len(v) for caller in evidence['calls'].values() for v in caller.values()))
    report = dict(module_sha256=hashes, lookup_counts=counts, import_counts=imports, scans=scans, lifecycle=lifecycle,
                  sites=sites, limits='Stable bounded gap128/256 candidates plus selected reviewed control paths; nearest exports are labels, no exhaustive CFG/call graph, collision matrix or runtime claim.')
    args.out.parent.mkdir(parents=True,exist_ok=True)
    args.out.write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print(f'Collider consumers: {counts}; {len(sites)} selected native sites; creator/template, body/cache, bounds and scale dependencies')


if __name__ == '__main__':
    main()
