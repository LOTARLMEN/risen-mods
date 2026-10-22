"""Read-only native provenance of saved reference wire profiles for Rev.2045."""
import argparse
import hashlib
import json
from pathlib import Path
import runpy
import struct


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    pe_type = runpy.run_path(str(Path(__file__).with_name('pe_disasm.py')))['PE']
    expected = json.loads((root/'rust/risen-formats/data/savegame-sets-rev2045.json').read_text())['module_sha256']
    expected['SharedBase.dll'] = 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'
    images = {name:pe_type(str(args.game/'bin'/name)) for name in expected}
    for name, image in images.items():
        assert hashlib.sha256(image.d).hexdigest() == expected[name], name
    functions = {
        'Game.dll': {
            0x92c170:'?WriteSaveGame@gCNavigation_PS@@', 0x92c3d0:'?ReadSaveGame@gCNavigation_PS@@',
            0x949db0:'?WriteSaveGame@gCNPC_PS@@', 0x94a010:'?ReadSaveGame@gCNPC_PS@@',
            0x965a00:'?WriteSaveGame@gCScriptRoutine_PS@@', 0x965af0:'?ReadSaveGame@gCScriptRoutine_PS@@',
            0x8b9370:'?WriteSaveGame@gCInteraction_PS@@', 0x8b9430:'?ReadSaveGame@gCInteraction_PS@@',
            0x8c14d0:'?OnWrite@gCInventory_PS@@', 0x8c1460:'?OnRead@gCInventory_PS@@',
            0x9503a0:'?OnWrite@gCParty_PS@@', 0x950460:'?OnRead@gCParty_PS@@',
            0x981ae0:'?WriteSaveGame@gCStateGraph_PS@@', 0x8cd340:'?OnWrite@gCInventorySlot@@',
            0x8c5800:'?OnWrite@gCItem_PS@@',
        },
        'Engine.dll': {0x6b1240:'?Write@eCEntityProxy@@',0x6b4070:'?Write@eCTemplateEntityProxy@@',
                       0x6b5340:'?Write@eCScriptProxy@@',0x6b1c70:'?Write@eCEntityStringProxy@@'},
        'SharedBase.dll': {0x7ccb0:'?Write@bCObjectBase@@',0x7b940:'?WriteData@bCObjectBase@@',
                           0x7b8e0:'?OnWrite@bCObjectBase@@',0xa5850:'??6@YAAEAVbCOStream@@AEAV0@AEBVbCPropertyID@@'},
    }
    rows = []
    for module, entries in functions.items():
        image = images[module]
        for rva, symbol in entries.items():
            assert image.exports[rva].startswith(symbol), (module,hex(rva),symbol)
            rows.append(dict(module=module,rva=hex(rva),symbol=symbol))
    wrappers = [0xf45370,0xf456a8,0xf27b40,0xf456c8,0xf27b60,0xf0c3e0,0xf45688,0xf36230,
                0xeccf60,0xf4ecf0,0xf4ecb0,0xf2b5a8,0xf2b5c8]
    game=images['Game.dll']
    for vtable in wrappers:
        assert struct.unpack_from('<Q',game.d,game.off(vtable+16))[0]==game.base+0x49d820,hex(vtable)
    at=game.off(0x49d833)
    assert game.d[at:at+5] == bytes.fromhex('bac9000000') # enum wrapper version 201
    # All nested bCObjectBase objects in the reviewed inventory/interaction arrays
    # inherit the size-framed base writer; OnWrite tails are version-only.
    nested = []
    for vtable, expected_onwrite in [(0xec3c80,0x8cd340),(0xec3d70,0x8cd340),(0xeb59d0,0x782765)]:
        writer=struct.unpack_from('<Q',game.d,game.off(vtable+0x30))[0]-game.base
        onwrite=struct.unpack_from('<Q',game.d,game.off(vtable+0x50))[0]-game.base
        assert writer==0x78274d,hex(vtable)
        assert onwrite==expected_onwrite,hex(vtable)
        nested.append(dict(vtable=hex(vtable),writer=hex(writer),onwrite=hex(onwrite)))
    for image,rva,value in [(game,0x8cd347,'ba01000000'),(images['SharedBase.dll'],0x7b8e4,'b8c9000000'),
                            *[(images['Engine.dll'],rva,value) for rva,value in
                              [(0x6b1253,'ba01000000'),(0x6b4083,'ba02000000'),
                               (0x6b5353,'ba01000000'),(0x6b1c83,'ba01000000')]]]:
        at=image.off(rva)
        assert image.d[at:at+5]==bytes.fromhex(value),hex(rva)
    evidence=dict(module_sha256=expected,functions=rows,enum_writer='Game+0x49d820',
                  enum_vtables=[hex(v) for v in wrappers],nested_objects=nested,
                  native_scope='reference extraction only; no runtime resolution or save writer')
    args.out.write_text(json.dumps(evidence,indent=2)+'\n',encoding='utf-8')
    print(f"{len(rows)} exports / {len(wrappers)} enum dispatch slots / 3 nested object writers / 3 module SHA256 verified")
    print(json.dumps(nested))


if __name__=='__main__':
    main()
