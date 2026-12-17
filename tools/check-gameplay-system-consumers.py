"""Read-only Rev.2045 system-owner consumers/lifecycle; bounded scans, not exhaustive CFG.

Known false matches (LEA from nonzero registers, GUI vtable, and a cross-return match) are
kept separately with their reviewed reasons, rather than counted as entity type lookups.
"""
import argparse
import hashlib
import json
from pathlib import Path
import runpy
import struct

CLASSES = {'gCClock_PS': 32, 'gCGameScript_PS': 100, 'gCSectorPersistence_PS': 88}
EXCLUDED = {
    ('gCClock_PS', 'Game.dll'): {
        '0x4ef64a': 'Crosses return 0x4ef664 into another function; no local GetPropertySet call.',
        '0x85c033': 'EBX=-1 at 0x85c017: LEA EDX,[RBX+0x20] is Inventory type 31.',
        '0x85ee33': 'EBX=-1 at 0x85ee17: LEA EDX,[RBX+0x20] is Inventory type 31.',
    },
    ('gCClock_PS', 'Engine.dll'): {
        '0x563ed0': 'eCGuiWindow2 CreateWindowExW GUI virtual slot; not entity GetPropertySet.',
    },
    ('gCGameScript_PS', 'Game.dll'): {
        '0x8cbfbf': 'ECX=1 after branch at 0x8cbfb3: LEA EDX,[RCX+0x64] is BodyPart type 101.',
    },
    ('gCSectorPersistence_PS', 'Game.dll'): {
        '0x8e3a1c': 'LEA EDX,[RDI+0x58] is WaterZone type 91 in the reviewed water-contact path.',
    },
}

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--game', type=Path, required=True)
    p.add_argument('--out', type=Path, required=True)
    p.add_argument('--owners', type=Path, required=True, help='current system_owner_survey report')
    p.add_argument('--registry', type=Path, required=True, help='current sector_persistence_check report')
    args = p.parse_args()
    root = Path(__file__).resolve().parents[1]
    PE = runpy.run_path(str(root/'tools/pe_disasm.py'))['PE']
    h = runpy.run_path(str(root/'tools/check-gameplay-damage-door-consumers.py'))
    routine = runpy.run_path(str(root/'tools/check-gameplay-routine-consumers.py'))
    hashes = json.loads((root/'rust/risen-formats/data/property-set-types-rev2045.json').read_text())['module_sha256']
    hashes = {n:hashes[n] for n in ['Game.dll','Engine.dll']}
    hashes.update({'Script.dll':'40b5a9334d136b2e87231afefce211838c5dfe7d063f0edc55834bb6ef5a4549',
                   'scripts/Script_Game.dll':'f38f333910b7f171f8eb9a99936b5386c78dd758c3283e93a2b6a3f32e1d2383'})
    mods = {n:PE(str(args.game/'bin'/n)) for n in hashes}
    for n,pe in mods.items(): assert hashlib.sha256(pe.d).hexdigest()==hashes[n], n
    sites=[]
    def raw(n,rva,size):
        pe=mods[n]; off=pe.off(rva); assert off is not None
        return pe.d[off:off+size]
    def check(n,rva,code,meaning):
        assert raw(n,rva,len(bytes.fromhex(code)))==bytes.fromhex(code),(n,hex(rva),meaning)
        sites.append(dict(module=n,rva=hex(rva),bytes=code,meaning=meaning))
    def imported(n,rva,symbol,meaning,tail=False):
        check(n,rva,'48ff25' if tail else 'ff15',meaning)
        size=7 if tail else 6
        target=rva+size+struct.unpack('<i',raw(n,rva+size-4,4))[0]
        assert mods[n].iat[target]==symbol,(n,hex(rva),mods[n].iat[target])
    def call(rva,target,meaning):
        check('Game.dll',rva,'e8',meaning)
        assert rva+5+struct.unpack('<i',raw('Game.dll',rva+1,4))[0]==target
    game='Game.dll'; shared='SharedBase.dll!'; engine='Engine.dll!'
    script_call=engine+'??ReCScriptProxyScript@@QEBA_JPEAVeCEntity@@0_J@Z'
    # World_MCP binding and construction of missing system sets.
    imported(game,0x998017,engine+'?GetEntityByName@eCSceneAdmin@@QEAAPEAVeCEntity@@AEBVbCString@@@Z','World_MCP name lookup')
    check(game,0x99803f,'48894348','World binds MCP at +0x48')
    for rva,code,meaning in [(0x998117,'ba20000000','CreateWorldMCP checks Clock type32'),
                             (0x998578,'ba64000000','CreateWorldMCP checks GameScript type100'),
                             (0x99860e,'ba58000000','CreateWorldMCP checks Persistence type88')]:
        check(game,rva,code,meaning)
    call(0x998154,0x8d3850,'Construct missing Clock')
    call(0x9985b5,0x964ee0,'Construct missing GameScript')
    # Clock project/save OnRead callback is the implementation below, not a passive setter.
    assert struct.unpack('<Q',raw(game,0xf331d0+0xc8,8))[0]-mods[game].base==0x8d35d0
    check(game,0x8d35e9,'4584c0','Clock notification rebuilds clocks when flag is false')
    imported(game,0x8d3630,shared+'?Set@bCClock@@QEAAXAEBUbSTimeAndDate@@@Z','Set game clock from authored date/time')
    check(game,0x8d3636,'f30f10473c','Factor read from +0x3c')
    imported(game,0x8d365d,shared+'?Adjust@bCClock@@QEAAXAEBUbSClockAdjustment@@@Z','Adjust game clock from Factor/date units')
    imported(game,0x8d36aa,shared+'?Set@bCClock@@QEAAXAEBUbSTimeAndDate@@@Z','Set real played-time clock')
    imported(game,0x8d36c5,shared+'?SetPause@bCClock@@QEAAX_N@Z','Unpause played-time clock')
    check(game,0x8d3448,'f30f5e413c','Timestamp divides internal game seconds by Factor')
    check(game,0x949d12,'f30f5e403c','NPC status-effect time divides by Factor')
    check(game,0x95f62b,'488d15','Missing world clock in quest overtime is a fatal error')
    imported(game,0x95f632,shared+'?CallFatalError@bCErrorAdmin@@QEAAXPEBD0H@Z','Quest overtime missing-clock fatal error')
    imported(game,0x8d310c,shared+'?GetTimeAndDate@bCClock@@QEAAXAEAUbSTimeAndDate@@@Z','Process reads real played time')
    imported(game,0x8d3131,shared+'?GetTimeAndDate@bCClock@@QEAAXAEAUbSTimeAndDate@@@Z','Process reads game date/time')
    check(game,0x8d319b,'483bc3','Only the current MCP clock drives weather')
    imported(game,0x8d31f6,engine+'?SetCurrentDayTime@eCWeatherAdmin@@QEAAXM@Z','Set weather day time')
    for rva,symbol,meaning in [
        (0x604ce5,'?Register@eCProcessor@@QEAAXPEAVeCProcessible@@@Z','Clock enters processor'),
        (0x604d21,'?Unregister@eCProcessor@@QEAAXPEAVeCProcessible@@@Z','Clock exits processor'),
        (0x6051c4,'?Register@eCProcessor@@QEAAXPEAVeCProcessible@@@Z','GameScript enters processor'),
        (0x605207,'?Unregister@eCProcessor@@QEAAXPEAVeCProcessible@@@Z','GameScript exits processor')]:
        imported(game,rva,engine+symbol,meaning)
    # Seven native wrappers dispatch with null self/other and parameter 0.
    wrappers={'OnGameInit':(0x965870,0x20),'OnGameStart':(0x965890,0x30),
              'OnGameEnd':(0x964d30,0x40),'OnGameProcess':(0x964d10,0x50),
              'OnGamePauseStart':(0x964cf0,0x60),'OnGamePauseProcess':(0x964cd0,0x70),
              'OnGamePauseEnd':(0x964cb0,0x80)}
    for field,(rva,off) in wrappers.items():
        code=f'4883c1{off:02x}' if off<128 else '4883e980'
        check(game,rva,code,field+' proxy offset')
        start=rva+len(bytes.fromhex(code))
        check(game,start,'4533c94533c033d2',field+' null arguments')
        imported(game,start+8,script_call,field+' wrapper dispatch',tail=True)
    # Actual native lifecycle callers inline those wrappers.
    for rva,field in [(0x87aa8d,'OnGameInit'),(0x87aaa5,'OnGameStart'),(0x974432,'OnGameEnd'),
                       (0x971814,'OnGamePauseEnd'),(0x964a10,'OnGameProcess'),(0x971a2d,'OnGamePauseStart')]:
        imported(game,rva,script_call,'Lifecycle dispatch '+field,tail=rva in (0x964a10,0x971a2d))
    check(game,0x87aa93,'837f2800','OnGameStart conditional on load mode +0x28 == 0')
    check(game,0x9649fb,'3c01','OnGameProcess only in session mode 1')
    imported(game,0x9717e9,shared+'?SetPause@bCClock@@QEAAX_N@Z','Resume unpauses game clock')
    imported(game,0x9719fc,shared+'?SetPause@bCClock@@QEAAX_N@Z','Pause pauses game clock')
    # Source-register facts for reviewed LEA false matches; retain all exclusions in the report.
    check(game,0x85c017,'bbffffffff','Inventory candidate base is -1')
    check(game,0x85ee17,'bbffffffff','Inventory candidate base is -1')
    check(game,0x4ef664,'c3','Clock false candidate returns before the matched lookup')
    check(game,0x8cbfb3,'83f901','BodyPart candidate requires ECX 1')
    # Registered callbacks and their native implementations. ICF aliases do not rename scripts.
    sg=mods['scripts/Script_Game.dll']
    tables,_=routine['registrations'](sg,0xa46d0)
    domains={}
    for field in wrappers:
        symbol=tables['Script'][field]
        target=next(rva for rva,name in sg.exports.items() if name==symbol)
        expected= {'OnGameInit':0xe0ac0,'OnGameStart':0xe0d50,'OnGameProcess':0xe0c10}.get(field,0xbf4f0)
        assert target==expected,(field,hex(target))
        domains[field]=dict(table='Script',rva=hex(target),nearest_export=symbol)
    for rva,symbol,meaning in [
        (0xe0ba9,'?Init@GUI2@@QEAAXXZ','OnGameInit initializes GUI'),
        (0xe0bb6,'?GameReset@Input@@QEAAXXZ','OnGameInit resets input'),
        (0xe0e30,'?SetCurrentChapter@Entity@@SAXK@Z','OnGameStart initializes chapter'),
        (0xe0c9f,'?GetLastFrameTimeInSeconds@eCTimer@@QEBAMXZ','OnGameProcess consumes frame delta')]:
        imported('scripts/Script_Game.dll',rva,('Engine.dll!' if 'eCTimer' in symbol else 'Script.dll!')+symbol,meaning)
    owners=json.loads(args.owners.read_text(encoding='utf-8-sig'))
    assert owners['files']>0 and len(owners['owners'])==15
    assert all(o['name']=='World_MCP' and o['path'].endswith('.lrent') for o in owners['owners'])
    signatures=sorted({','.join(sorted(o['peers'])) for o in owners['owners']})
    for o in owners['owners']:
        assert set(CLASSES).issubset(o['peers'])
        if o['class']=='gCGameScript_PS':
            for name,ty,version,value in o['properties']:
                assert value==f'StringProxy(Some("{name}"))' and name in domains
    registry=json.loads(args.registry.read_text(encoding='utf-8-sig'))
    assert registry['coverage_gaps']==0 and registry['persistence_entries']==349
    bindings={}
    for o in owners['owners']:
        path=o['path'].lower()
        worlds=[w['world'] for w in registry['worlds'] if path in [s.lower() for s in w['layers']]]
        assert len(worlds)==1,(path,worlds)
        bindings[path]=worlds[0]
    assert len(bindings)==5 and len(set(bindings.values()))==5
    scans={}
    counts={}
    for cls,type_id in CLASSES.items():
        scans[cls]={}; counts[cls]={}
        for name,pe in mods.items():
            candidates=h['lookups'](pe,type_id,gap=128,comparison_gap=256)
            excluded=EXCLUDED.get((cls,name),{})
            assert set(excluded).issubset(s['start'] for s in candidates)
            reviewed=[s for s in candidates if s['start'] not in excluded]
            scans[cls][name]=dict(reviewed_lookups=reviewed,excluded=excluded,
                                  imports=h['imported_calls'](pe,[cls,'PSClock'] if type_id==32 else [cls]))
            counts[cls][name]=len(reviewed)
    assert counts=={
        'gCClock_PS':{'Game.dll':14,'Engine.dll':0,'Script.dll':41,'scripts/Script_Game.dll':0},
        'gCGameScript_PS':{'Game.dll':5,'Engine.dll':0,'Script.dll':0,'scripts/Script_Game.dll':0},
        'gCSectorPersistence_PS':{'Game.dll':6,'Engine.dll':0,'Script.dll':0,'scripts/Script_Game.dll':0}}
    report=dict(module_sha256=hashes,sites=sites,lookups=counts,scans=scans,callbacks=domains,
                script_registration_count=len(tables['Script']),owner_signatures=signatures,
                owner_worlds=bindings,registry_evidence_sha256=hashlib.sha256(args.registry.read_bytes()).hexdigest(),
                owner_evidence_sha256=hashlib.sha256(args.owners.read_bytes()).hexdigest(),
                limits='Bounded 128/256-byte scans; reviewed exclusions, not exhaustive control-flow or transitive script analysis.')
    args.out.parent.mkdir(parents=True,exist_ok=True)
    args.out.write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print(f'System consumers: {len(sites)} pinned sites; lookup counts {counts}; 7 registered stock callbacks')

if __name__=='__main__': main()
