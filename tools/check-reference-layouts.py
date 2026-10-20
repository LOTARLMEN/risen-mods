"""Verify Rev.2045 native provenance for the reference-only raw layouts (read-only)."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy

FUNCTIONS = {
    'Engine.dll': {
        '?OnRead@eCPortalRoom_PS@@': 0x6796b0,
        '?OnRead@eCPortalCell_PS@@': 0x679170,
        '?Read@eCPortal@@': 0x671600,
        '?OnRead@eCOccluder_PS@@': 0x674db0,
        '?OnRead@eCVegetation_PS@@': 0x705e50,
        '?OnRead@eCVegetation_Grid@@': 0x702a60,
        '?OnRead@eCVegetation_GridNode@@': 0x704b30,
        '?OnRead@eCVegetation_Mesh@@': 0x70db00,
        '?OnRead@eCSpeedTreeBBMesh_PS@@': 0x6ea1a0,
        '?OnRead@eCLightStreaks_PS@@': 0x5c1ce0,
        '?OnRead@eCParticle_PS@@': 0x5d9e10,
        '?Read@eCFloatScale@@': 0x5d2460,
        '?Read@eCVectorScale@@': 0x5d2b80,
        '?Read@eCColorScale@@': 0x5d1c80,
        '?GetID@eCContextBase@@': 0x7f9c0,
        '?SetID@eCContextBase@@': 0x7f9d0,
        '?StaticConstructor@eCContextBase@@': 0x69afb0,
        '??0eCEntityDynamicContext@@QEAA@XZ': 0x69cba0,
    },
    'Game.dll': {'?OnRead@gCSectorPersistence_PS@@': 0x99a7d0},
}

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    expected = json.loads((root/'rust/risen-formats/data/property-set-types-rev2045.json').read_text())['module_sha256']
    pe_type = runpy.run_path(str(Path(__file__).with_name('pe_disasm.py')))['PE']
    evidence = {'modules': {}, 'functions': []}
    for module, functions in FUNCTIONS.items():
        pe = pe_type(str(args.game/'bin'/module))
        digest = hashlib.sha256(pe.d).hexdigest()
        assert digest == expected[module], f'{module}: DLL differs from the reviewed Rev.2045 image'
        evidence['modules'][module] = digest
        exports = (root/'notes/exports'/Path(module).with_suffix('.txt')).read_text(encoding='utf-8-sig')
        for symbol, rva in functions.items():
            found = re.findall(r'^([0-9a-fA-F]+)\t'+re.escape(symbol)+r'[^\t]*\t',exports,re.M)
            assert found and all(int(value,16)==rva for value in found), (module,symbol,found)
            evidence['functions'].append({'module':module,'symbol':symbol,'rva':hex(rva),
                'prefix':pe.d[pe.off(rva):pe.off(rva)+32].hex()})
        if module == 'Engine.dll':
            assert pe.cstr(pe.off(0x86cc04)) == 'ID'
            assert pe.d[pe.off(0x69cbad):pe.off(0x69cbad)+5] == bytes.fromhex('e88ee3ffff')
    args.out.write_text(json.dumps(evidence,indent=2)+'\n',encoding='utf-8')
    print(f"{len(evidence['functions'])} native functions / {len(evidence['modules'])} exact module hashes verified")

if __name__ == '__main__':
    main()
