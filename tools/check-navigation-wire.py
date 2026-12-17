"""Read-only Rev.2045 navigation registration/accessor and project framing evidence."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct

CLASSES = {
    'gCCollisionCircle_PS': (7, 1, 40), 'gCDynamicCollisionCircle_PS': (6, 1, 37),
    'gCNavigation_PS': (5, 40, 40), 'gCNavZone_PS': (8, 1, 43),
    'gCNegZone_PS': (9, 1, 39), 'gCNavPath_PS': (10, 1, 43),
    'gCPrefPath_PS': (11, 1, 39), 'gCNavHelper_PS': (12, 1, 38),
    'gCNavOffset_PS': (49, 1, 1), 'gCAnchor_PS': (65, 2, 2),
    'gCAIHelper_FreePoint_PS': (27, 1, 1), 'gCAIHelper_Label_PS': (26, 1, 1),
    'gCAIZone_PS': (74, 1, 1), 'gCArena_PS': (50, 1, 1),
}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--game', type=Path, required=True)
    p.add_argument('--survey', type=Path, required=True)
    p.add_argument('--out', type=Path, required=True)
    args = p.parse_args()
    root = Path(__file__).resolve().parents[1]
    PE = runpy.run_path(str(root/'tools/pe_disasm.py'))['PE']
    cat = json.loads((root/'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    pe = PE(str(args.game/'bin/Game.dll'))
    engine = PE(str(args.game/'bin/Engine.dll'))
    shared = PE(str(args.game/'bin/SharedBase.dll'))
    sha = hashlib.sha256(pe.d).hexdigest()
    assert sha == cat['module_sha256']['Game.dll']
    assert hashlib.sha256(engine.d).hexdigest() == cat['module_sha256']['Engine.dll']
    shared_sha = hashlib.sha256(shared.d).hexdigest()
    assert shared_sha == 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'
    rows = [(int(r, 16), s) for r, s in re.findall(r'^([0-9a-f]+)\t([^\t]+)\t',
        (root/'notes/exports/Game.txt').read_text(encoding='utf-8-sig'), re.M)]
    starts = sorted(set(r for r, _ in rows))
    survey = json.loads(args.survey.read_text(encoding='utf-8-sig'))['classes']
    classes = {}

    def raw(rva, n):
        at = pe.off(rva)
        assert at is not None, hex(rva)
        return pe.d[at:at+n]

    def export(prefix):
        hits = [r for r, s in rows if s.startswith(prefix)]
        assert len(hits) == 1, (prefix, hits)
        return hits[0]

    for cls, (type_id, version, wire) in CLASSES.items():
        getter = export(f'?GetVersion@{cls}@@')
        assert raw(getter, 6) == b'\xb8'+struct.pack('<I', version)+b'\xc3', cls
        native = next(c for c in cat['classes'] if c['class_name'] == cls)
        assert native['type_id'] == type_id
        assert raw(native['rva'], 6).hex() == native['expected_bytes']
        fields = set()
        for layout in survey[cls]['layouts']:
            fields.update(f.split(':', 1)[0] for f in layout.split(',') if f)
        ctor = export(f'?StaticConstructor@{cls}@@')
        end = next(r for r in starts if r > ctor)
        names = []
        for m in re.finditer(rb'\x48\x8d\x15(.{4})', raw(ctor, end-ctor), re.S):
            at = ctor+m.start()+7+struct.unpack('<i', m[1])[0]
            name = raw(at, 100).split(b'\0')[0].decode('latin-1')
            if name in fields:
                names.append(name)
        assert len(names) == len(set(names)), (cls, names)
        missing = fields-set(names)
        assert missing == ({'Trail'} if cls == 'gCNavigation_PS' else set()), (cls, missing)
        accessors = {}
        for name in names:
            rva = export(f'?Access{name}@{cls}@@')
            code = raw(rva, 8)
            if code[:3] == bytes.fromhex('488d41') and code[4] == 0xc3:
                offset = code[3]
            elif code[:3] == bytes.fromhex('488d81') and code[7] == 0xc3:
                offset = struct.unpack('<I', code[3:7])[0]
            else:
                raise AssertionError((cls, name, hex(rva), code.hex()))
            accessors[name] = dict(rva=hex(rva), offset=hex(offset), bytes=code[:5 if offset<128 else 8].hex())
        vt = export(f'??_7{cls}@@6B@')
        slots = {}
        for off in [8, 0x48, 0x50, 0xa8, 0xe8, 0x160, 0x168, 0x170]:
            target = struct.unpack('<Q', raw(vt+off, 8))[0]-pe.base
            slots[hex(off)] = dict(target=hex(target), symbol=pe.exports.get(target, 'unexported'), bytes=raw(target, 12).hex())
        writer = export(f'?OnWrite@{cls}@@')
        writer_end = next(r for r in starts if r > writer)
        code = raw(writer, writer_end-writer)
        calls = []
        for m in re.finditer(rb'\xff\x15(.{4})', code, re.S):
            call = writer+m.start()
            target = call+6+struct.unpack('<i', m[1])[0]
            if target in pe.iat:
                calls.append(dict(rva=hex(call), symbol=pe.iat[target]))
        streams = [c['symbol'] for c in calls if '??6bCOStream@@' in c['symbol']]
        expected = ['SharedBase.dll!??6bCOStream@@QEAAAEAV0@G@Z']
        if cls in {'gCCollisionCircle_PS', 'gCNavZone_PS', 'gCNavPath_PS', 'gCNegZone_PS', 'gCPrefPath_PS'}:
            expected.append('SharedBase.dll!??6bCOStream@@QEAAAEAV0@AEBVbCDateTime@@@Z')
        assert streams == expected, (cls, streams)
        assert any(op+struct.pack('<I', wire) in code for op in [b'\xba', b'\xb8']), (cls, wire)
        classes[cls] = dict(type_id=type_id, class_version=version, current_wire_version=wire,
            static_constructor=[hex(ctor),hex(end)], native_registration_order=names,
            accessors=accessors, vtable=hex(vt), slots=slots,
            writer=dict(rva=hex(writer), prefix_bytes=raw(writer, 80).hex(), calls=calls),
            historical_fields_preserved_without_aliases=sorted(missing))
    sites = []
    def check(at, code, meaning):
        assert raw(at,len(bytes.fromhex(code))) == bytes.fromhex(code), (hex(at), meaning)
        sites.append(dict(rva=hex(at),bytes=code,meaning=meaning))
    for at, code, meaning in [
        (0x926394,'6683f825','Circle pre37 reads legacy geometry arrays'),
        (0x9263be,'6683f826','Circle date since38'),
        (0x93b34c,'6683f825','NavZone pre37 reads legacy points'),
        (0x93b365,'6683f828','NavZone pre40 initializes tolerance/link fields'),
        (0x93b383,'6683f829','NavZone pre41 initializes bottom tolerance'),
        (0x93b390,'6683f82b','NavZone pre43 initializes CostFactor'),
        (0x93b3a4,'6683f82a','NavZone date since42'),
        (0x9376bf,'6683f826','NavPath pre38 initializes tolerance/link fields'),
        (0x9376e9,'6683f82a','NavPath pre42 initializes CostFactor'),
        (0x9376f9,'6683f82b','NavPath pre43 initializes OnlyPlayerAsTarget'),
        (0x9376ff,'c6435100','Older NavPath OnlyPlayerAsTarget=false; not added to project bytes'),
        (0x93770a,'6683f828','NavPath date since40'),
        (0x92c8c6,'6683f801','Navigation raw version1 returns after u16'),
        (0x92c8f7,'6683f825','Navigation pre37 legacy arrays'),
        (0x92ca97,'6683f826','Navigation pre38 reconstructs old routine bindings'),
        (0x94153e,'6683f826','NegZone date since38'),
        (0x9438ed,'6683f826','PrefPath date since38'),
        (0x930280,'b801000000c3','Navigation save relevance1/native encoding'),
        (0x8d2c40,'b802000000c3','Arena save relevance2/object encoding'),
        (0x9256e0,'33c0c3','AIZone save relevance0'),
        (0x7a6360,'33c0c3','Anchor save relevance0'),
    ]:
        check(at,code,meaning)
    # Remaining relevance getters forward to the inherited Engine relevance0 stub.
    assert pe.iat[0x78202d+6+struct.unpack('<i',raw(0x78202f,4))[0]] == 'Engine.dll!?GetSaveGameRelevance@eCEntityPropertySet@@UEBA?AW4eEPSSaveGameRelevance@1@XZ'
    assert engine.d[engine.off(0x6b03b0):engine.off(0x6b03b0)+3] == bytes.fromhex('33c0c3')
    for at in [0x67f20,0x1fc50]:
        actual = shared.d[shared.off(at):shared.off(at)+15]
        assert actual == bytes.fromhex('40534883ec20488b0141b808000000'), (hex(at),actual.hex())
    report = dict(module_sha256={'Game.dll': sha}, classes=classes, reader_sites=sites,
        supporting_module_sha256={'Engine.dll':cat['module_sha256']['Engine.dll'],'SharedBase.dll':shared_sha},
        datetime='SharedBase writer/read operator copies exactly eight bytes without conversion',
        save_encodings={'gCNavigation_PS':'Native','gCArena_PS':'Object','others':'None'},
        scope='Read-only native registrations/accessors and framing collection. Current wire versions '
              'require reader/writer branch review; no schema/edit or runtime authorization from observations alone.')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2)+'\n', encoding='utf-8')
    print('Navigation classes:', len(classes), 'registered accessors:', sum(len(c['accessors']) for c in classes.values()))


if __name__ == '__main__':
    main()
