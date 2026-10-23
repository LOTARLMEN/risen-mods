"""Read-only Rev.2045 proof for non-geometric Book/Letter/Recipe/CastInfo set operations."""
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
    root = Path(__file__).resolve().parent.parent
    pe_type = runpy.run_path(str(Path(__file__).with_name('pe_disasm.py')))['PE']
    expected = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())['module_sha256']
    expected['Script.dll'] = '40b5a9334d136b2e87231afefce211838c5dfe7d063f0edc55834bb6ef5a4549'
    modules = {name: pe_type(str(args.game / 'bin' / name)) for name in expected}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == expected[name], name
    pe = modules['Game.dll']
    rows = []
    for cls, vtable, read in [
        ('gCBook_PS', 0xf5ed78, 0x99d120),
        ('gCLetter_PS', 0xf5f510, 0x99d800),
        ('gCRecipe_PS', 0xf62908, 0x9a0a00),
        ('gCCastInfo_PS', 0xf02c08, 0x8d2b80),
        ('gCDamage_PS', 0xed6e38, None),  # unchanged peer only
    ]:
        assert pe.exports[vtable] == f'??_7{cls}@@6B@'
        if read is not None:
            assert pe.exports[read].startswith(f'?OnRead@{cls}@@')
            off = pe.off(read)
            assert pe.d[off:off + 12] == bytes.fromhex('4883ec28488bca488d542440')
            assert pe.d[off + 12:off + 14] == b'\xff\x15'
            iat = read + 18 + struct.unpack_from('<i', pe.d, off + 14)[0]
            assert pe.iat[iat] == 'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEAG@Z'
            assert pe.d[off + 18:off + 25] == bytes.fromhex('b0014883c428c3')
        slots = []
        for slot, symbol in [
            (0x128, '?IsVisual@eCEntityPropertySet@@'),
            (0x138, '?IsPhysicRelevant@eCEntityPropertySet@@'),
            (0x1f0, '?OnEnterProcessingRange@eCEntityPropertySet@@'),
            (0x240, '?GetBoundary@eCEntityPropertySet@@'),
            (0x278, '?OnUpdatedWorldMatrix@eCEntityPropertySet@@'),
        ]:
            target = struct.unpack_from('<Q', pe.d, pe.off(vtable + slot))[0] - pe.base
            at = pe.off(target)
            assert pe.d[at:at + 2] == b'\xff\x25'
            imported = pe.iat[target + 6 + struct.unpack_from('<i', pe.d, at + 2)[0]]
            assert imported.startswith('Engine.dll!' + symbol)
            slots.append(dict(offset=hex(slot), target=hex(target), imported=imported))
        rows.append(dict(class_name=cls, vtable=hex(vtable), on_read=hex(read) if read is not None else None,
                         retained_peer_only=read is None, slots=slots))
    engine = modules['Engine.dll']
    for rva in [0x6b0330, 0x6b0690]:
        assert engine.d[engine.off(rva):engine.off(rva) + 3] == b'\x32\xc0\xc3'
    for rva in [0x6b03c0, 0x6b0420]:
        assert engine.d[engine.off(rva):engine.off(rva) + 3] == b'\xc2\x00\x00'
    at = engine.off(0x6b03f0)
    assert engine.d[at:at + 6] == bytes.fromhex('488bca48ff25')
    iat = 0x6b03f0 + 10 + struct.unpack_from('<i', engine.d, at + 6)[0]
    assert engine.iat[iat].startswith('SharedBase.dll!?Invalidate@bCBox@@')
    script = modules['Script.dll']
    template_calls = []
    for rva in [0x231d92, 0x232050]:
        at = script.off(rva)
        assert script.d[at:at + 2] == b'\xff\x15'
        iat = rva + 6 + struct.unpack_from('<i', script.d, at + 2)[0]
        imported = script.iat[iat]
        assert imported == 'Engine.dll!?GetEntity@eCTemplateEntityProxy@@QEBAPEBVeCTemplateEntity@@XZ'
        template_calls.append(dict(rva=hex(rva), imported=imported))
    at = script.off(0x231d8e)
    assert script.d[at:at + 4] == bytes.fromhex('488d4850')  # recipe's absolute ResultItem proxy
    report = dict(module_sha256=expected, classes=rows,
                  recipe_absolute_template_calls=template_calls,
                  summary='4 u16-only class payloads + unchanged Damage peer; 25 non-geometric lifecycle slots; 2 absolute recipe template lookups')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(report['summary'])


if __name__ == '__main__':
    main()
