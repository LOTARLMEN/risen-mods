"""Pin native Rev.2045 L01 naming, resource lookup/cache and boundary-union dependencies."""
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
    hashes={'Engine.dll':json.loads((root/'rust/risen-formats/data/property-set-types-rev2045.json').read_text())['module_sha256']['Engine.dll'],
            'SharedBase.dll':'d7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'}
    modules={m:PE(str(args.game/'bin'/m)) for m in hashes}
    for m,pe in modules.items():assert hashlib.sha256(pe.d).hexdigest()==hashes[m],m
    sites=[]
    def check(m,at,code,meaning):
        pe=modules[m];expected=bytes.fromhex(code)
        assert pe.d[pe.off(at):pe.off(at)+len(expected)]==expected,(m,hex(at),meaning)
        sites.append(dict(module=m,rva=hex(at),bytes=code,meaning=meaning))
    def imported(at,fragment,meaning):
        check('Engine.dll',at,'ff15',meaning)
        pe=modules['Engine.dll'];target=at+6+struct.unpack_from('<i',pe.d,pe.off(at+2))[0]
        assert fragment in pe.iat[target],(hex(at),pe.iat[target])
        sites[-1]['import']=pe.iat[target]
    for at,code,meaning in [
        (0x5c5c38,'33c0488d7d40488907','SetMeshFileName clears old mesh resource slots'),
        (0x86a424,'4c303100','Exact case-sensitive L01 suffix literal'),
        (0x8d70f8,'25734c25303275257300','LOD names use prefix + L + two-digit level + forced compiled extension'),
        (0x5c5d0e,'0f843b010000','Non-L01 stem bypasses LOD-name enumeration'),
        (0x5c5e02,'e879bb0b00','LOD enumeration resolves eCResourceModule2 GetResource'),
        (0x5c5e1d,'44397838','Unavailable resource state ends LOD enumeration'),
        (0x5c5e23,'488907','Each accepted resource populates the next mesh slot'),
        (0x5c5e33,'4883fe04','Native chain is capped at four resources'),
        (0x5c5ba3,'488b54c640','GetBoundary reads the four resource slots'),
        (0x5c5bc2,'83fb04','GetBoundary iterates all four slots'),
        (0x681a01,'e86a2b0000','GetResource asks the resource cache first'),
        (0x681a0c,'754e','Existing cached resource returns without inline-file loading'),
        (0x681a45,'e8b63c0000','A newly spawned resource takes the inline loading path'),
        (0x686942,'c7433801000000','Cached headers are registered in resource state 1'),
        (0x4a5818,'8d41bf','Default resource hash detects ASCII uppercase letters'),
        (0x4a5820,'83c120','Default resource hash folds ASCII uppercase to lowercase'),
    ]:check('Engine.dll',at,code,meaning)
    for at,fragment,meaning in [
        (0x5c5ce8,'Right@bCString','Take final three characters of the filename stem'),
        (0x5c5cf8,'??8bCString','Compare suffix with the L01 literal'),
        (0x5c5d42,'Delete@bCString','Remove L01 before formatting sibling names'),
        (0x5c5bba,'Merge@bCBox','Union each accepted resource boundary'),
        (0x6845f7,'CompareNoCaseFast@bCString','Cache resource identity compares names without case'),
        (0x6868f4,'bCIStream','Read cached resource name'),
        (0x686902,'bCIStream','Read resource flags separately from the cached object'),
    ]:imported(at,fragment,meaning)
    check('SharedBase.dll',0xae868,'3a0c10','bCString suffix comparison compares original bytes without case folding')
    check('SharedBase.dll',0xae872,'75f1','bCString suffix comparison loops until NUL or unequal byte')
    result=dict(module_sha256=hashes,sites=sites,
        scope='Static naming/lookup/cache/boundary evidence. The authoring profile requires both '
              'cache and inline resources with exact matching boundary bits. Cache-only, inline-only '
              'and disagreeing inputs remain explicit refusals rather than inferred load state. '
              'Does not execute the engine or establish rendering/old-save compatibility.')
    args.out.parent.mkdir(parents=True,exist_ok=True)
    args.out.write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')
    print('Mesh LOD native sites:',len(sites))


if __name__=='__main__':main()
