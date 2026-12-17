"""Reviewed Rev.2045 navigation compiler/load writebacks and cache-selection branches."""
import argparse
import hashlib
import json
from pathlib import Path
import runpy
import struct


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game',type=Path,required=True)
    parser.add_argument('--out',type=Path,required=True)
    args=parser.parse_args()
    root=Path(__file__).resolve().parents[1]
    PE=runpy.run_path(str(root/'tools/pe_disasm.py'))['PE']
    cat=json.loads((root/'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    hashes={m:cat['module_sha256'][m] for m in ['Game.dll','Engine.dll']}
    modules={m:PE(str(args.game/'bin'/m)) for m in hashes}
    for m,pe in modules.items():assert hashlib.sha256(pe.d).hexdigest()==hashes[m],m
    sites=[]
    def raw(m,at,count):
        pe=modules[m]
        off=pe.off(at)
        assert off is not None
        return pe.d[off:off+count]
    def check(m,at,code,meaning):
        expected=bytes.fromhex(code)
        assert raw(m,at,len(expected))==expected,(m,hex(at),meaning)
        sites.append(dict(module=m,rva=hex(at),bytes=code,meaning=meaning))
    def call(at,target,meaning):
        check('Game.dll',at,'e8'+struct.pack('<i',target-at-5).hex(),meaning)
        sites[-1]['target']=hex(target)
        sites[-1]['export']=modules['Game.dll'].exports.get(target,'unexported')
    def imported(at,fragment,meaning):
        check('Game.dll',at,'ff15',meaning)
        iat=at+6+struct.unpack('<i',raw('Game.dll',at+2,4))[0]
        name=modules['Game.dll'].iat[iat]
        assert fragment in name,(hex(at),name)
        sites[-1]['import']=name
    check('Engine.dll',0x282970,'0fb64118c3','VFS +0x18 is IsCompiledProjectFolder; not NoPacked/NoPhysical')
    for at,code,meaning in [
        (0x9078a3,'80781801','RecompilationNeeded skips to false when compiled-project mode is true'),
        (0x8face5,'41b101','NavigationAdmin::CompileNavigationScene passes final bool=true to compiler'),
        (0x90ef34,'4584ff','CompileStaticNavigationScene tests final bool before optional stale check'),
        (0x90575f,'4883791000','Recompile requires a native map tester at compiler +0x10'),
        (0x905833,'897b68','Recompile updates Zone NavTestResult +0x68'),
        (0x9046cc,'837b3002','Path detection requires Point count>=2'),
        (0x9047b6,'89bbd8000000','Path detection updates Path NavTestResult +0xd8'),
        (0x9047de,'4883c158','Path detection writes ZoneAEntityProxy +0x58'),
        (0x904805,'4883c168','Path detection writes ZoneBEntityProxy +0x68'),
        (0x906cda,'83793002','Path-zone intersections skip Point count<2'),
        (0x905d4d,'807d6801','Recompile writes XNAV only when its boolean is true'),
        (0x90b64d,'837d2806','ReadLists accepts header version>=6'),
        (0x90b73c,'c680dc01000001','ReadLists marks map as running with compiled data'),
        (0x90cc0c,'4885c0','ReadLists checks resolved Path set before intersection writeback'),
        (0x90cc38,'898f90000000','ReadLists restores cached ZoneAIntersectionCenter to Path +0x90'),
        (0x90cedd,'4885c0','ReadLists checks resolved Interaction set before zone writeback'),
        (0x90cef3,'498d8ee8010000','ReadLists restores cached Interaction navigation-zone proxy +0x1e8'),
        (0x90c583,'4885c0','ReadLists checks resolved Zone set before runtime topology writeback'),
        (0x90c597,'89887c010000','ReadLists restores Zone runtime graph field +0x17c'),
        (0x94105c,'4183f803','Zone legality tests minimum three Point elements when requested'),
        (0x7a6340,'b001c3','Label is referenced by template; it is not a non-template static zone'),
        (0xf63308,'00004842','Label and FreePoint boundary constant is 50.0'),
    ]:check('Game.dll',at,code,meaning)
    for at,target,meaning in [
        (0x8facef,0x90eea0,'Admin calls static scene compiler'),
        (0x9057ee,0x941030,'Recompile can test zone legality'),
        (0x905804,0x91b4c0,'Recompile can test zone conflicts'),
        (0x905a46,0x904c40,'Recompile: quad detection'),
        (0x905a66,0x904640,'Recompile: path-zone detection'),
        (0x905a89,0x9040c0,'Recompile: negative-zone detection'),
        (0x905a91,0x903b30,'Recompile: collision-circle zone detection'),
        (0x905ab1,0x903530,'Recompile: preferred-path zone detection'),
        (0x905b71,0x906e50,'Recompile: register helpers'),
        (0x905b88,0x93fa20,'Recompile: build Zone cluster lists'),
        (0x905b9f,0x906c90,'Recompile: path/zone intersections'),
        (0x905ba7,0x905fe0,'Recompile: build map'),
        (0x905bc5,0x902b20,'Recompile: interaction-zone detection'),
        (0x905c6f,0x907fa0,'Recompile: diagnostic critical-object output'),
        (0x905d48,0x90d660,'Recompile: detect net indices'),
        (0x905d5d,0x908af0,'Recompile: write compiled lists under boolean gate'),
        (0x90e060,0x9430a0,'CreatePSObjects constructs NegZone runtime geometry'),
        (0x90e0a0,0x927780,'CreatePSObjects constructs Circle runtime geometry'),
        (0x90e0e0,0x944ca0,'CreatePSObjects constructs PrefPath runtime geometry'),
        (0x904702,0x91ccf0,'Path detection derives endpoint IDs/dead ends'),
        (0x90475b,0x91ca70,'Path detection tests blocked paths'),
        (0x906d64,0x90e140,'Calculate intersections for ZoneA'),
        (0x906dcf,0x90e140,'Calculate intersections for ZoneB'),
        (0x90b987,0x924350,'ReadLists constructs a cached NegZone runtime object'),
        (0x90bcb4,0x91ff00,'ReadLists populates cached collision-circle radius'),
    ]:call(at,target,meaning)
    for at,fragment,meaning in [
        (0x9047ef,'SetEntity@eCEntityProxy','Derived Path ZoneA proxy is assigned'),
        (0x904809,'SetEntity@eCEntityProxy','Derived Path ZoneB proxy is assigned'),
        (0x90cc03,'GetPropertySet@eCPropertySetProxy','Load Path from cached set proxy'),
        (0x90ced4,'GetPropertySet@eCPropertySetProxy','Load Interaction from cached set proxy'),
        (0x90cefa,'SetEntity@eCEntityProxy','Cached Interaction zone is restored'),
        (0x90c573,'GetPropertySet@eCPropertySetProxy','Load Zone from cached set proxy'),
        (0x90e194,'GetWorldMatrix','Intersection computation reads owner world transform'),
        (0x7a6175,'SetBox@bCBox','Label boundary is a native fixed box around origin'),
        (0x7a5385,'SetBox@bCBox','FreePoint has the same native fixed box'),
    ]:imported(at,fragment,meaning)
    result=dict(module_sha256=hashes,sites=sites,
        scope='Reviewed compiler/load dependencies and derived-field writebacks. '
              'Compiled-project mode value in a running game is not measured. '
              'No full topology/image codec, native compiler execution or edit authorization. '
              'ReadLists resolved-proxy checks here are not a complete null/bounds audit.')
    args.out.parent.mkdir(parents=True,exist_ok=True)
    args.out.write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')
    print('Navigation compiler/load pipeline sites:',len(sites))


if __name__=='__main__':main()
