"""Read-only Rev.2045 system-owner wire and registrations (OpenSpec 2.2i step 1)."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import struct

CLASSES = {
    'gCClock_PS': dict(type_id=32, version=74, relevance=1, ctor=(0x8d3960, 0x8d4210),
                      fields=dict(SecondsPlayed=0x20, DaysPlayed=0x24, Year=0x28, Day=0x2c,
                                  Hour=0x30, Minute=0x34, Second=0x38, Factor=0x3c),
                      exported_only=dict(TriggerStartHour=0x40, TriggerEndHour=0x44)),
    'gCGameScript_PS': dict(type_id=100, version=1, relevance=1, ctor=(0x964fd0, 0x965780),
                           fields=dict(OnGameInit=0x20, OnGameStart=0x30, OnGameEnd=0x40,
                                       OnGameProcess=0x50, OnGamePauseStart=0x60,
                                       OnGamePauseProcess=0x70, OnGamePauseEnd=0x80)),
    'gCSectorPersistence_PS': dict(type_id=88, version=1, relevance=2,
                                 ctor=(0x99a9a0, 0x99a9a3), fields={}),
}

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--game', type=Path, required=True)
    p.add_argument('--out', type=Path, required=True)
    args = p.parse_args()
    root = Path(__file__).resolve().parents[1]
    PE = runpy.run_path(str(root/'tools/pe_disasm.py'))['PE']
    pe = PE(str(args.game/'bin/Game.dll'))
    catalogue = json.loads((root/'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    sha = hashlib.sha256(pe.d).hexdigest()
    assert sha == catalogue['module_sha256']['Game.dll']
    saved = json.loads((root/'rust/risen-formats/data/savegame-sets-rev2045.json').read_text())
    saved = {c['class_name']: c for c in saved['profiles']}
    exports = (root/'notes/exports/Game.txt').read_text(encoding='utf-8-sig')
    rows = [(int(r,16),s) for r,s in re.findall(r'^([0-9a-f]+)\t([^\t]+)\t', exports, re.M)]
    sites = []
    def raw(rva,n):
        off=pe.off(rva)
        assert off is not None, hex(rva)
        return pe.d[off:off+n]
    def check(rva,code,meaning):
        assert raw(rva,len(bytes.fromhex(code))) == bytes.fromhex(code), (hex(rva),meaning)
        sites.append(dict(rva=hex(rva),bytes=code,meaning=meaning))
    def export(prefix):
        hits=[r for r,s in rows if s.startswith(prefix)]
        assert len(hits)==1, (prefix,hits)
        return hits[0]
    def call(rva,symbol):
        check(rva,'ff15',symbol)
        target=rva+6+struct.unpack('<i',raw(rva+2,4))[0]
        assert pe.iat[target]==symbol, (hex(rva),pe.iat[target])
    report=dict(module_sha256={'Game.dll':sha},classes={})
    for cls,c in CLASSES.items():
        vtable=saved[cls]['vtable_rva']
        for slot,name,value in [(0xe8,'GetPropertySetType',c['type_id']), (8,'GetVersion',c['version']),
                                (0x170,'GetSaveGameRelevance',c['relevance'])]:
            rva=export(f'?{name}@{cls}@@')
            assert struct.unpack('<Q',raw(vtable+slot,8))[0]-pe.base==rva
            check(rva, 'b8'+struct.pack('<I',value).hex()+'c3', f'{cls} {name} = {value}')
        for slot,name in [(0x48,'OnRead'),(0x50,'OnWrite')]:
            assert struct.unpack('<Q',raw(vtable+slot,8))[0]-pe.base == export(f'?{name}@{cls}@@')
        if cls != 'gCSectorPersistence_PS':
            for slot,name in [(0x160,'ReadSaveGame'),(0x168,'WriteSaveGame')]:
                assert struct.unpack('<Q',raw(vtable+slot,8))[0]-pe.base == export(f'?{name}@{cls}@@')
        for name,offset in (c['fields'] | c.get('exported_only',{})).items():
            rva=export(f'?Access{name}@{cls}@@')
            code=f'488d41{offset:02x}c3' if offset<128 else '488d81'+struct.pack('<I',offset).hex()+'c3'
            check(rva,code,f'{cls} {name} +{offset:#x}')
        begin,end=c['ctor']
        literals=[]
        for m in re.finditer(rb'\x48\x8d\x15(.{4})',raw(begin,end-begin),re.S):
            at=begin+m.start()+7+struct.unpack('<i',m[1])[0]
            text=raw(at,96).split(b'\0')[0].decode('latin-1')
            if text in c['fields']: literals.append(text)
        assert literals==list(c['fields']), (cls,literals)
        report['classes'][cls]=dict(type_id=c['type_id'],version=c['version'],relevance=c['relevance'],
                                   registered_fields=c['fields'],exported_only=c.get('exported_only',{}),encoding=saved[cls]['encoding'])
    check(0x8d3257,'ba4a000000','Clock project writes u16 74 only')
    call(0x8d325c,'SharedBase.dll!??6bCOStream@@QEAAAEAV0@G@Z')
    call(0x8d3284,'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEAG@Z')
    check(0x8d328a,'488b034533c033d2488bcbff90c8000000','Clock OnRead invokes virtual +0xc8 after version')
    check(0x964a87,'ba01000000','GameScript project writes u16 1 only')
    call(0x964a8c,'SharedBase.dll!??6bCOStream@@QEAAAEAV0@G@Z')
    call(0x964aac,'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEAG@Z')
    check(0x964a60,'b801000000c3','GameScript Native save writes no payload')
    check(0x964a70,'b801000000c3','GameScript Native save reads no payload')
    # Clock Native save: seven unsigned 32-bit words, then float. Trigger fields are omitted.
    for rva,off in [(0x8d32c0,0x20),(0x8d32cc,0x24),(0x8d32d8,0x28),(0x8d32e4,0x2c),
                    (0x8d32f0,0x30),(0x8d32fc,0x34),(0x8d3308,0x38)]:
        check(rva,('8b51' if off==0x20 else '8b53')+f'{off:02x}',f'Clock save u32 +{off:#x}')
    check(0x8d3314,'f30f104b3c','Clock save float Factor +0x3c')
    for rva in (0x8d3357,0x8d3364,0x8d3371,0x8d337e,0x8d338b,0x8d3398,0x8d33a5):
        call(rva,'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEAK@Z')
    call(0x8d33b2,'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEAM@Z')
    check(0x99a728,'ba01000000','Persistence writes u16 1')
    check(0x99a736,'e895feffff','Persistence OnWrite calls CollectSectors')
    check(0x99a73b,'b201','Persistence array presence 1')
    check(0x99a774,'ba01000000','Persistence entry u16 1')
    call(0x99a78c,'SharedBase.dll!??6bCOStream@@QEAAAEAV0@AEBVbCString@@@Z')
    call(0x99a799,'SharedBase.dll!??6bCOStream@@QEAAAEAV0@_N@Z')
    for rva,symbol in [(0x99a7f1,'G'),(0x99a859,'G')]:
        call(rva,f'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEA{symbol}@Z')
    call(0x99a865,'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEAVbCString@@@Z')
    call(0x99a872,'SharedBase.dll!??5bCIStream@@QEAAAEAV0@AEA_N@Z')
    check(0x99a9a0,'c20000','Persistence has no property registrations')
    report['sites']=sites
    args.out.parent.mkdir(parents=True,exist_ok=True)
    args.out.write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print(f'System owners: 3 classes, 15 native registrations, {len(sites)} pinned sites')

if __name__=='__main__':
    main()
