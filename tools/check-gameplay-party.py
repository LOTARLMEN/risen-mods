"""Read-only Rev.2045 Party wire, versions and property registrations; not an edit authorization."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    PE = runpy.run_path(str(root / 'tools/pe_disasm.py'))['PE']
    catalogue = json.loads((root / 'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    pe = PE(str(args.game / 'bin/Game.dll'))
    expected = catalogue['module_sha256']['Game.dll']
    assert hashlib.sha256(pe.d).hexdigest() == expected

    def raw(rva, count):
        offset = pe.off(rva)
        assert offset is not None, hex(rva)
        return pe.d[offset:offset + count]

    sites = []

    def check(rva, code, meaning):
        assert raw(rva, len(bytes.fromhex(code))) == bytes.fromhex(code), (hex(rva), meaning)
        sites.append(dict(rva=hex(rva), bytes=code, meaning=meaning))

    def imported(rva, symbol):
        check(rva, 'ff15', symbol)
        target = rva + 6 + struct.unpack('<i', raw(rva + 2, 4))[0]
        assert pe.iat[target] == symbol, (hex(rva), pe.iat[target])

    def call(rva, target, meaning):
        check(rva, 'e8', meaning)
        assert rva + 5 + struct.unpack('<i', raw(rva + 1, 4))[0] == target, meaning

    vtable = 0xf46508
    assert pe.exports[vtable] == '??_7gCParty_PS@@6B@'
    assert next(c['type_id'] for c in catalogue['classes'] if c['class_name'] == 'gCParty_PS') == 64
    entries = [struct.unpack('<Q', raw(vtable + i * 8, 8))[0] - pe.base for i in range(64)]
    slots = {}
    for name, target in [('OnWrite', 0x9503a0), ('OnRead', 0x950460), ('GetVersion', 0x950710),
                         ('GetPropertySetType', 0x950700), ('GetSaveGameRelevance', 0x950390),
                         ('IsReferencedByTemplate', 0x9505f0), ('SetEntity', 0x950600)]:
        assert entries.count(target) == 1, name
        slots[name] = hex(entries.index(target) * 8)
    check(0x950700, 'b840000000c3', 'type 64')
    check(0x950710, 'b803000000c3', 'current class version 3')
    check(0x950390, 'b802000000c3', 'save relevance 2')
    check(0x9505f0, '32c0c3', 'IsReferencedByTemplate false')
    saved = json.loads((root / 'rust/risen-formats/data/savegame-sets-rev2045.json').read_text())
    assert next(p['encoding'] for p in saved['profiles'] if p['class_name'] == 'gCParty_PS') == 'Object'

    # OnWrite: u16 3, party name, IsLeader, proxy of the owner entity (not the leader).
    check(0x9503b3, 'ba03000000', 'OnWrite version 3')
    imported(0x9503b8, 'SharedBase.dll!??6bCOStream@@QEAAAEAV0@G@Z')
    check(0x9503d4, '488b57404885d2740f4883c208', 'name from the admin party at +0x40 (+8), empty without one')
    imported(0x9503f4, 'SharedBase.dll!??6bCOStream@@QEAAAEAV0@AEBVbCString@@@Z')
    call(0x950408, 0x950ae0, 'IsLeader from GetIsLeader')
    imported(0x950413, 'SharedBase.dll!??6bCOStream@@QEAAAEAV0@_N@Z')
    check(0x950419, '488b07488bcfff90f8000000', 'proxy source is vtable +0xF8')
    slot = struct.unpack('<Q', raw(vtable + 0xf8, 8))[0] - pe.base
    check(slot, 'ff25', 'vtable +0xF8 thunk')
    assert pe.iat[slot + 6 + struct.unpack('<i', raw(slot + 2, 4))[0]] == \
        'Engine.dll!?GetEntity@eCEntityPropertySet@@UEAAPEAVeCEntity@@XZ'
    imported(0x95043b, 'Engine.dll!??6@YAAEAVbCOStream@@AEAV0@AEBVeCEntityProxy@@@Z')

    # OnRead: v1 u8 + u32 count + member proxies (discarded); v>=3 name/bool/proxy; v0/v2 nothing.
    imported(0x950479, 'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEAG@Z')
    check(0x95047f, 'b801000000663b45380f85b5000000', 'v1 branch only for version 1')
    imported(0x9504ae, 'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEAE@Z')
    imported(0x9504be, 'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEAK@Z')
    imported(0x9504ea, 'Engine.dll!??6eCEntityProxy@@QEAAAEAVbCIStream@@AEAV1@@Z')
    imported(0x950522, 'SharedBase.dll!?GetInstance@bCMemoryAdmin@@SAAEAV1@XZ')
    check(0x950543, 'b803000000663b45380f878a000000', 'name/bool/proxy skipped while 3 > version')
    imported(0x950563, 'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEAVbCString@@@Z')
    imported(0x950570, 'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEA_N@Z')
    imported(0x950589, 'Engine.dll!??5@YAAEAVbCIStream@@AEAV0@AEAVeCEntityProxy@@@Z')
    imported(0x950593, 'SharedBase.dll!?IsEmpty@bCString@@QEBA_NXZ')
    call(0x9505ad, 0x94fef0, 'nonempty name joins via gCPartyAdmin::QueryParty(name, proxy)')
    check(0x9505b2, '807d3001', 'IsLeader == 1')
    call(0x9505c3, 0x9508f0, 'SetPartyLeaderEntity(proxy)')

    # StaticConstructor registration order (literal operands of lea rdx, [rip+x]).
    body = raw(0x950e00, 0x951960 - 0x950e00)
    literals = []
    for m in re.finditer(rb'\x48\x8d\x15(.{4})', body, re.S):
        target = 0x950e00 + m.start() + 7 + struct.unpack('<i', m[1])[0]
        text = raw(target, 64).split(b'\0')[0]
        if text.isascii() and text:
            literals.append(text.decode())
    names = [s for s in literals if s in ('PartyName', 'IsLeader', 'PartyMemberType', 'Waiting',
                                          'AutoRejoin', 'PartyArea')]
    assert names == ['PartyName', 'IsLeader', 'PartyMemberType', 'Waiting', 'AutoRejoin', 'PartyArea'], names
    members = [s for s in literals if s.startswith('gEPartyMemberType_')]
    enum = json.loads((root / 'rust/risen-formats/data/enum-catalog-rev2045.json').read_text())
    schema = next(s for s in enum['schemas'] if s['name'] == 'gEPartyMemberType')
    assert members == [m['name'] for m in sorted(schema['members'], key=lambda m: m['value'])], members
    accessors = {}
    for m in re.finditer(rb'\x48\x8d\x05(.{4})', body, re.S):
        target = 0x950e00 + m.start() + 7 + struct.unpack('<i', m[1])[0]
        if target in (0x950c50, 0x950b70, 0x950ae0, 0x950a90):
            accessors[hex(0x950e00 + m.start())] = pe.exports.get(target, hex(target))
    assert sorted(accessors.values()) == sorted(pe.exports[t] for t in (0x950c50, 0x950b70, 0x950ae0, 0x950a90))

    report = dict(module_sha256={'Game.dll': expected}, class_version=3, type_id=64, save_relevance=2,
                  savegame_encoding='Object', is_referenced_by_template=False, slots=slots,
                  project_wire={'1': 'u16 1 + u8 + u32 count + count member proxies (discarded)',
                                '0/2': 'u16 version only',
                                '>=3': 'u16 + party name (string) + bool IsLeader + proxy of the owner entity'},
                  properties=names, accessor_properties=['PartyName', 'IsLeader'],
                  member_types=members, accessors=accessors, sites=sites,
                  summary='Party type64/v3/relevance2: name, IsLeader, owner proxy; v1 member list discarded')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n')
    print(report['summary'])


if __name__ == '__main__':
    main()
