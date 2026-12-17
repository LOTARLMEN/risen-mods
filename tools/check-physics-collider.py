"""Read-only Rev.2045 collider/shape wire, property registrations and save encoding."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct

CLASSES = {
    'eCCollisionShape_PS': dict(vtable=0x9c2fc8, version=63, ctor=(0x655b50, 0x656a80), fields={
        'Group': 0x20, 'Range': 0x30, 'DisableCollision': 0x40, 'DisableResponse': 0x41,
        'IgnoredByTraceRay': 0x42, 'IsUnique': 0x43, 'IsClimbable': 0x44, 'HitByProjectile': 0x45}),
    'eCCollisionShape': dict(vtable=0x976ae0, version=74, ctor=(0x5ebf80, 0x5ee1b0), fields={
        'ShapeType': 0x10, 'Group': 0x20, 'Material': 0x30, 'ShapeAABBAdaptMode': 0x40,
        'IgnoredByTraceRay': 0x50, 'EnableCCD': 0x51, 'OverrideEntityAABB': 0x52,
        'DisableCollision': 0x53, 'DisableResponse': 0x54, 'TriggersOnTouch': 0x55,
        'TriggersOnUntouch': 0x56, 'TriggersOnIntersect': 0x57, 'SkinWidth': 0x58,
        'IsLazyGenerated': 0x5c, 'FileVersion': 0x5e}, exported_only={'AdaptToAABB': 0x60, 'AdaptScale': 0x64}),
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    pe_type = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    cat = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    hashes = {'Engine.dll': cat['module_sha256']['Engine.dll'],
              'SharedBase.dll': 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'}
    modules = {name: pe_type(str(args.game / 'bin' / name)) for name in hashes}
    for name, pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[name], name
    pe = modules['Engine.dll']
    exports = (root / 'notes/exports/Engine.txt').read_text(encoding='utf-8-sig')
    rows = [(int(r, 16), s) for r, s in re.findall(r'^([0-9a-f]+)\t([^\t]+)\t', exports, re.M)]
    sites = []

    def raw(rva, n, module='Engine.dll'):
        image = modules[module]
        off = image.off(rva)
        assert off is not None, hex(rva)
        return image.d[off:off+n]

    def check(rva, code, meaning, module='Engine.dll'):
        assert raw(rva, len(bytes.fromhex(code)), module) == bytes.fromhex(code), (hex(rva), meaning)
        sites.append(dict(module=module, rva=hex(rva), bytes=code, meaning=meaning))

    def export(prefix):
        hits = [r for r, s in rows if s.startswith(prefix)]
        assert len(hits) == 1, prefix
        return hits[0]

    def slot(vtable, offset):
        return struct.unpack('<Q', raw(vtable+offset, 8))[0] - pe.base

    def call(rva, fragment):
        check(rva, 'ff15', fragment)
        target = rva + 6 + struct.unpack('<i', raw(rva+2, 4))[0]
        symbol = pe.iat[target]
        assert fragment in symbol, (hex(rva), symbol, fragment)
        sites[-1]['import'] = symbol

    report = dict(module_sha256=hashes, classes={})
    for cls, c in CLASSES.items():
        assert pe.exports[c['vtable']] == f'??_7{cls}@@6B@'
        for offset, name in [(8, 'GetVersion'), (0x48, 'OnRead'), (0x50, 'OnWrite')]:
            assert slot(c['vtable'], offset) == export(f'?{name}@{cls}@@')
        check(slot(c['vtable'], 8), 'b8'+struct.pack('<I', c['version']).hex()+'c3', f'{cls} version')
        for name, offset in (c['fields'] | c.get('exported_only', {})).items():
            check(export(f'?Access{name}@{cls}@@'), f'488d41{offset:02x}c3', f'{cls}.{name} +{offset:#x}')
        begin, end = c['ctor']
        literals = []
        for m in re.finditer(rb'\x48\x8d\x15(.{4})', raw(begin, end-begin), re.S):
            at = begin+m.start()+7+struct.unpack('<i', m[1])[0]
            literals.append(raw(at, 100).split(b'\0')[0].decode('latin-1'))
        assert [s for s in literals if s in c['fields']] == list(c['fields']), cls
        assert not any(s in literals for s in c.get('exported_only', {}))
        assert 'EnabledAsClimbTarget' not in literals
        deprecated = slot(c['vtable'], 0xa8)
        check(deprecated, 'ff25', f'{cls} inherited deprecated handler')
        target = deprecated+6+struct.unpack('<i', raw(deprecated+2, 4))[0]
        assert pe.iat[target] == 'SharedBase.dll!?HandleDeprecatedProperty@bCObjectBase@@UEAA_NAEBVbCString@@0AEAVbCIStream@@@Z'
        report['classes'][cls] = dict(version=c['version'], fields=c['fields'],
                                      exported_only=c.get('exported_only', {}), deprecated_handler='bCObjectBase')
    c = CLASSES['eCCollisionShape_PS']
    check(slot(c['vtable'], 0xe8), 'b80e000000c3', 'inherited CollisionShapeBase type 14')
    check(slot(c['vtable'], 0x170), 'b801000000c3', 'Native save relevance 1')
    for offset, name in [(0x160, 'ReadSaveGame'), (0x168, 'WriteSaveGame')]:
        assert slot(c['vtable'], offset) == export(f'?{name}@eCCollisionShape_PS@@')
    for rva, code, meaning in [
        (0x64f608, 'ba3f000000', 'PS writes version 63'),
        (0x64f625, '80785c017502', 'PS write count excludes lazy shapes'),
        (0x64f658, '807a5c007522', 'PS write skips lazy shape objects'),
        (0x64f73d, '6641837e5e1e', 'PS read examines native shape version below 30'),
        (0x64f74c, '41807e5c01', 'PS read examines lazy shape flag'),
        (0x64f753, '41837e2807', 'PS read filters old/runtime group 7'),
        (0x64f8e3, '6683f83f7365', 'PS v63 has no legacy secondary array/tail'),
        (0x64f8e9, '6683f8297248', 'PS v41..62 reads a discarded secondary array'),
        (0x64f937, '6683f83e7211', 'legacy v62 then reads a bool'),
        (0x5ee7d3, 'ba4a000000', 'shape writes version 74'),
        (0x5ee48e, '6689435e', 'shape read stores incoming FileVersion'),
        (0x5ee492, '6683f81c7334', 'shape below v28 forces triangle mesh'),
        (0x5ee527, '6683bc24900000001f', 'mesh resource index after v31'),
        (0x5ee561, '6683bc249000000022', 'box below v35 uses old AABB reader'),
        (0x5ee653, '6683bc249000000027', 'capsule below v39 reads two floats'),
        (0x5ee6e9, '6683bc249000000021', 'shape v33+ reads ObjectRefBase'),
        (0x5ee700, '6683bc249000000022', 'shape v34+ reads outer AABB'),
        (0x5ee74a, '6683bc24900000003d', 'shape v61+ reads last-position vector'),
        (0x5ee765, '6683bc24900000004a', 'old box below v74 orthonormalizes in memory'),
        (0x64fa33, 'ba3f000000', 'Native save writes u16 version 63'),
        (0x64fa3e, '0fb75328', 'Native save truncates Group to u16'),
    ]:
        check(rva, code, meaning)
    for rva, fragment in [
        (0x64f6d5, 'AEAG@Z'), (0x64f6e3, 'bCIStream'),
        (0x64f727, 'bCAccessorPropertyObject'), (0x64f66f, 'bCAccessorPropertyObject'),
        (0x5ee579, 'bCOrientedBox'), (0x5ee6b5, 'bCCapsule'), (0x5ee621, 'bCSphere'),
        (0x5ee6fa, 'OnRead@bCObjectRefBase'), (0x5ee86a, 'OnWrite@bCObjectRefBase'),
        (0x5ee785, 'Orthonormalize@bCMatrix3'),
        (0x64fa38, '@G@Z'), (0x64fa45, '@G@Z'),
        (0x64fa52, '@_N@Z'), (0x64fa5f, '@_N@Z'), (0x64fa6c, '@_N@Z'),
        (0x64faad, 'AEAG@Z'), (0x64fabb, 'AEAG@Z'),
        (0x64fafc, 'AEA_N@Z'), (0x64fb09, 'AEA_N@Z'), (0x64fb16, 'AEA_N@Z'),
    ]:
        call(rva, fragment)
    check(0x7d344, 'b801000000', 'ObjectRefBase writes version 1', 'SharedBase.dll')
    check(0x7d351, '41b802000000', 'ObjectRefBase writes exactly two bytes', 'SharedBase.dll')
    check(0x7d37e, '41b802000000', 'ObjectRefBase reads exactly two bytes', 'SharedBase.dll')
    check(0x7d290, '32c0c3', 'base deprecated handler returns false', 'SharedBase.dll')
    report['native_save'] = 'u16 63 + u16 Group + bool DisableCollision/DisableResponse/IgnoredByTraceRay; no shape geometry'
    report['sites'] = sites
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2)+'\n', encoding='utf-8')
    print(f'Collider: type 14, PS v63, shape v74, 23 registrations, {len(sites)} pinned sites')


if __name__ == '__main__':
    main()
