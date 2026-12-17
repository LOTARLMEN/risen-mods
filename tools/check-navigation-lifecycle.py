"""Pin reviewed navigation notification, timestamp, compiled-cache and actor-state dependencies."""
import argparse
import hashlib
import json
from pathlib import Path
import runpy
import struct


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--game',type=Path,required=True)
    p.add_argument('--out',type=Path,required=True)
    args=p.parse_args()
    root=Path(__file__).resolve().parents[1]
    PE=runpy.run_path(str(root/'tools/pe_disasm.py'))['PE']
    cat=json.loads((root/'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    hashes={m:cat['module_sha256'][m] for m in ['Game.dll','Engine.dll']}
    hashes['Script.dll']='40b5a9334d136b2e87231afefce211838c5dfe7d063f0edc55834bb6ef5a4549'
    modules={m:PE(str(args.game/'bin'/m)) for m in hashes}
    for m,pe in modules.items():assert hashlib.sha256(pe.d).hexdigest()==hashes[m],m
    sites=[]
    def raw(m,at,n):
        pe=modules[m];off=pe.off(at);assert off is not None;return pe.d[off:off+n]
    def check(m,at,code,meaning):
        actual=raw(m,at,len(bytes.fromhex(code)))
        assert actual==bytes.fromhex(code),(m,hex(at),meaning,actual.hex())
        sites.append(dict(module=m,rva=hex(at),bytes=code,meaning=meaning))
    def call(at,target,meaning):check('Game.dll',at,'e8'+struct.pack('<i',target-at-5).hex(),meaning)
    def imported(at,fragment,meaning):
        check('Game.dll',at,'ff15',meaning)
        target=at+6+struct.unpack('<i',raw('Game.dll',at+2,4))[0]
        assert fragment in modules['Game.dll'].iat[target],hex(at)
        sites[-1]['import']=modules['Game.dll'].iat[target]
    for at,code,meaning in [
        (0x93c779,'4584c0','NavZone notification skips incoming-flag path'),
        (0x93c77e,'4885d2','NavZone notification requires property name'),
        (0x93c7b1,'488d8bc0010000','NavZone notification updates date +0x1c0'),
        (0x937a51,'488d8b70010000','NavPath notification updates date +0x170'),
        (0x926718,'488d8e88000000','Circle notification updates date +0x88'),
        (0x92615a,'894124','Circle OnPostRead overwrites CircleCount from Offset array length'),
        (0x926161,'c7412800004843','Circle zero DefaultRadius becomes 200 on post-read'),
        (0x927cae,'0f114364','DCC enters processing by copying runtime rotation cache'),
        (0x92c12e,'837b6800','Navigation OnPostRead checks empty Routines'),
        (0x900ac0,'0fb681dc010000c3','Map compiled-data state is +0x1dc'),
        (0x9078a3,'80781801','RecompilationNeeded can skip under VFS +0x18 gate'),
        (0x90793e,'488d1503b44d00','Compiled navigation filename format literal'),
        (0x9079f7,'837dc706','Compiled header version threshold6'),
        (0x907a62,'84c0','RecompilationNeeded tests stored versus latest timestamp difference'),
        (0x907bae,'4881c2c0010000','Latest navigation date includes NavZone +0x1c0'),
        (0x907bce,'4881c2c0010000','Latest date assigns newer NavZone date'),
        (0x907c0b,'4881c270010000','Latest navigation date includes NavPath +0x170'),
        (0x907c6e,'4881c288000000','Latest navigation date includes PrefPath +0x88 (map count +0xc8)'),
        (0x907cd0,'4883c278','Latest navigation date includes NegZone +0x78'),
        (0x900396,'8b81c8000000','RegisterPrefPathPS list count +0xc8; not the collision-circle list'),
        (0x900286,'8b81b0000000','RegisterCollisionCirclePS list count +0xb0'),
        (0x9006c6,'8b8158010000','RegisterInteractionPS list count +0x158'),
        (0x908c68,'ba06000000','XNAV WriteLists header version6'),
        (0x908c78,'33d2','XNAV WriteLists second header word is zero'),
        (0x908c9c,'8b5068','XNAV first count: NavZone map +0x68'),
        (0x908cae,'8b9080000000','XNAV second count: NavPath map +0x80'),
        (0x908cc3,'8b90c8000000','XNAV third count: PrefPath map +0xc8'),
        (0x908cd8,'8b9098000000','XNAV fourth count: NegZone map +0x98'),
        (0x908ced,'8b90b0000000','XNAV fifth count: CollisionCircle map +0xb0'),
        (0x908d02,'8b9058010000','XNAV sixth count: Interaction map +0x158'),
        (0x93b280,'395f30','NavZone boundary iterates Point count +0x30'),
        (0x936296,'486bd01c','NavOffset boundary uses 28-byte motions (position first)'),
        (0x926207,'807b2001','CollisionCircle listener event3 registers only EnabledAsObstacle=true'),
        (0x92babf,'488983d8000000','DCC caches CharacterMovement pointer'),
        (0x92bac9,'4c89b3d0000000','DCC caches Navigation pointer'),
    ]:check('Game.dll',at,code,meaning)
    check('Script.dll',0x20e044,'ba05000000','Entity::IsNPC requests Navigation type5, not NPC type30')
    check('Engine.dll',0x34a1eb,'ba08000000','False type8 scan constant belongs to preceding PhysX function')
    for at,target,meaning in [(0x93c791,0x93c7f0,'Notification recalculates zone heights'),
        (0x937a31,0x937ab0,'Notification recalculates path heights'),
        (0x926775,0x900280,'EnabledAsObstacle registers circle'),
        (0x92677c,0x900300,'Disabled obstacle deregisters circle'),
        (0x92c129,0x9303b0,'Navigation post-read resets runtime state'),
        (0x92bad0,0x93f110,'Navigation attaches dynamic circle to current zone')]:call(at,target,meaning)
    for at,target,meaning in [
        (0x93b1c7,0x900000,'NavZone listener event4 deregisters own set from map'),
        (0x93b208,0x8fff90,'NavZone listener event3 registers own set in map'),
        (0x9374b7,0x9000f0,'NavPath listener event4 deregisters own set from map'),
        (0x9374f8,0x900080,'NavPath listener event3 registers own set in map'),
        (0x9361bf,0x900630,'NavOffset listener event4 deregisters own set from map'),
        (0x936200,0x9005b0,'NavOffset listener event3 registers own set in map'),
        (0x7a52ef,0x900520,'FreePoint listener event4 deregisters own set from map'),
        (0x7a5330,0x9004a0,'FreePoint listener event3 registers own set in map'),
        (0x9261c3,0x900300,'CollisionCircle listener event4 deregisters own set'),
        (0x92621c,0x900280,'CollisionCircle listener event3 registers enabled obstacle'),
        (0x94373f,0x900410,'PrefPath listener event4 deregisters own set'),
        (0x943792,0x900390,'PrefPath listener event3 registers own set'),
        (0x7a65c5,0x8fd1a0,'Anchor event4 deregisters from NavigationAdmin (separate from XNAV map)'),
        (0x7a65ea,0x8bf640,'Anchor removal clears associated Interaction anchor pointers'),
        (0x7a6631,0x8fd130,'Anchor event3 registers in NavigationAdmin'),
        (0x90ef2a,0x907b60,'CompileStaticNavigationScene obtains latest date'),
        (0x90ef47,0x907880,'CompileStaticNavigationScene checks recompilation unless bypass flag'),
        (0x90ef6a,0x90b4e0,'CompileStaticNavigationScene can load existing XNAV lists'),
        (0x90ef76,0x90e020,'CompileStaticNavigationScene creates native PS objects before recompiling'),
        (0x90ef8d,0x905740,'CompileStaticNavigationScene runs compiler when forced/stale/read fails'),
    ]:call(at,target,meaning)
    for at,fragment,meaning in [(0x93c79b,'GetSystemTime','Zone notification reads system time'),
        (0x93c7bd,'SetDateTime@bCDateTime','Zone notification writes date'),
        (0x937a5d,'SetDateTime@bCDateTime','Path notification writes date'),
        (0x926727,'SetDateTime@bCDateTime','Circle notification writes date'),
        (0x907a4f,'bCDateTime','Compiled file stores eight-byte date'),
        (0x907a5c,'bCDateTime','Compare compiled and latest dates')]:imported(at,fragment,meaning)
    imported(0x908c8d,'bCDateTime','XNAV WriteLists eight-byte date precedes six list counts')
    for at,fragment,meaning in [
        (0x93b2a2,'Merge@bCBox','NavZone bounds merge local Point values'),
        (0x9278d8,'GetWorldMatrix','CollisionCircle runtime object uses owner world matrix'),
        (0x9278e9,'GetTransformed@bCVector','CollisionCircle runtime transforms Offset points'),
        (0x944d83,'GetWorldMatrix','PrefPath runtime object uses owner world matrix'),
        (0x944d94,'bCMatrix','PrefPath runtime transforms Point values'),
    ]:imported(at,fragment,meaning)
    report=dict(module_sha256=hashes,sites=sites,
        compiled_header=dict(signature='GE3-NAV-MAP',version=6,word=0,date_bytes=8,
            list_count_offsets={'gCNavZone_PS':0x68,'gCNavPath_PS':0x80,'gCPrefPath_PS':0xc8,
                'gCNegZone_PS':0x98,'gCCollisionCircle_PS':0xb0,'gCInteraction_PS':0x158}),
        latest_modification_classes=['gCNavZone_PS','gCNavPath_PS','gCPrefPath_PS','gCNegZone_PS'],
        scope='Reviewed notification/cache/actor/owner dependency sites and XNAV header only. '
              'No complete graph/image codec, edit invalidation policy, general actor construction '
              'or runtime/old-save compatibility claim. Circle dates are not scanned by '
              'GetLatestModificationTime; a timestamp update alone is not proof of invalidation.')
    args.out.parent.mkdir(parents=True,exist_ok=True)
    args.out.write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print('Navigation lifecycle dependency sites:',len(sites))


if __name__=='__main__':main()
