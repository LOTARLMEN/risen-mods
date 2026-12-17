"""Read-only Rev.2045 entity bounds union and empty-contribution fallback evidence."""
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
    hashes={'Engine.dll':cat['module_sha256']['Engine.dll'],
        'Game.dll':cat['module_sha256']['Game.dll'],
        'SharedBase.dll':'d7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'}
    modules={m:PE(str(args.game/'bin'/m)) for m in hashes}
    for m,pe in modules.items():assert hashlib.sha256(pe.d).hexdigest()==hashes[m],m
    sites=[]
    def check(m,at,code,meaning):
        pe=modules[m];expected=bytes.fromhex(code)
        assert pe.d[pe.off(at):pe.off(at)+len(expected)]==expected,(m,hex(at),meaning)
        sites.append(dict(module=m,rva=hex(at),bytes=code,meaning=meaning))
    def imported(at,fragment,meaning,module='Engine.dll'):
        check(module,at,'ff15',meaning)
        pe=modules[module];target=at+6+struct.unpack_from('<i',pe.d,pe.off(at+2))[0]
        assert fragment in pe.iat[target],(hex(at),pe.iat[target])
        sites[-1]['import']=pe.iat[target]
    for at,code,meaning in [
        (0x69e0d0,'ff9040020000','Dynamic OnUpdateBoundary calls each PS GetBoundary +0x240'),
        (0x69e0fd,'751a','Valid merged PS box bypasses empty fallback'),
        (0x69e107,'488d9770010000','Fallback center is entity +0x170: local matrix translation'),
        (0x9f1698,'0000803f','Empty-contribution radius literal is 1.0, not inspection default50'),
        (0x69f764,'488d8e40010000','Dynamic OnRead local matrix destination +0x140'),
        (0x69ef60,'488d8140010000c3','GetLocalMatrix returns +0x140; translation is +0x170'),
        (0x69e1d3,'488d81a8010000','UpdateChildBoundaries starts with local-node box +0x1a8'),
        (0x69e21a,'488d8780010000','Compare recalculated world-node box at +0x180'),
        (0x69e2e0,'488d93a0000000','UpdateChildBoundaries merges each child tree box +0xa0'),
        (0x69e37a,'488d8780010000','UpdateParentBoundaries starts from own world-node box'),
        (0x69e3a0,'488d93a0000000','UpdateParentBoundaries merges child tree boxes'),
        (0x69e49d,'ff9048020000','UpdateParentBoundaries sets recalculated tree box'),
        (0x69e4b5,'ff9030010000','Boundary changes can propagate to parent'),
        (0x69e4df,'488d4b24','Root/context path writes ContextBox +0x24'),
        (0x6a5e8c,'ff90c0010000','Entity UpdateBoundary dispatches OnUpdateBoundary'),
        (0x6b03f0,'488bca','Base PS GetBoundary forwards output box to Invalidate'),
        (0x6a5d05,'ff9028010000','HasVisual calls native PS slot +0x128, not a class-name list'),
        (0x652b43,'0f851f010000','Visual owners take only explicitly overriding collider shapes'),
        (0x652c79,'807a5201','Visual collider path tests OverrideEntityAABB'),
        (0x652bcb,'f30f58f1','Nonvisual collider path computes first world-basis squared magnitude'),
        (0x5c5ba3,'488b54c640','Mesh boundary reads resource slots starting at +0x40'),
        (0x5c5bc2,'83fb04','Mesh boundary iterates four possible resource slots'),
        (0x5c5d0e,'0f843b010000','Only matching L01 stem takes the native multi-LOD loading branch'),
        (0x5c5e07,'4885c07431','Multi-LOD loading stops at the first unavailable resource'),
        (0x5c5e23,'488907','A valid LOD resource is stored into the next mesh resource slot'),
        (0x5c5e33,'4883fe04','At most four LOD resources are loaded'),
    ]:check('Engine.dll',at,code,meaning)
    for at,fragment,meaning in [
        (0x69e087,'Invalidate@bCBox','Initialize aggregate PS contribution as invalid'),
        (0x69e092,'Invalidate@bCBox','Initialize per-PS scratch box as invalid'),
        (0x69e0e0,'Merge@bCBox','Merge PS contributions'),
        (0x69e0f0,'IsValid@bCBox','Check whether any valid PS contribution remains'),
        (0x69e113,'SetBox@bCBox','Apply radius1 fallback around local translation'),
        (0x69e200,'bCBox','Transform local-node bounds by owner world matrix'),
        (0x69e2fc,'Merge@bCBox','Merge child tree box into aggregate'),
        (0x69e3ac,'Merge@bCBox','Parent boundary rebuild merges children'),
        (0x69e447,'Contains@bCBox','Parent growth/shrink propagation has containment fast path'),
    ]:imported(at,fragment,meaning)
    imported(0x652c60,'Scale@bCBox','Nonvisual collider output applies owner-dependent scale')
    imported(0x5c5bba,'Merge@bCBox','Mesh boundary merges each available LOD resource box')
    engine=modules['Engine.dll']
    assert engine.string_at(0x86a424)=='"L01"'
    assert engine.string_at(0x8d70f8)=='"%sL%02u%s"'
    check('Engine.dll',0x86a424,'4c303100','Native LOD suffix literal')
    check('Engine.dll',0x8d70f8,'25734c25303275257300','Native LOD sibling-name formatting')
    for at,code,meaning in [
        (0x926275,'0f8591000000','HasVisual suppresses the whole circle boundary'),
        (0x92628b,'397b40','Circle iteration is bounded by Offset array count at +0x40'),
        (0x9262a7,'f3410f101428','Circle radius comes from Radius storage at +0x50'),
        (0x9262b5,'488d1488','Circle center comes from Offset storage at +0x38'),
        (0x9262d6,'f30f11442424','Circle min Y overwritten with center Y'),
        (0x9262e2,'f30f114c2430','Circle max Y overwritten with center Y'),
    ]:check('Game.dll',at,code,meaning)
    for at,fragment,meaning in [
        (0x92626d,'HasVisual@eCEntity','Circle asks native owner HasVisual'),
        (0x926283,'Clear@bCBox','Nonvisual circle boundary starts at the origin'),
        (0x9262be,'SetBox@bCBox','Circle makes center/radius box before flattening Y'),
        (0x9262e8,'Merge@bCBox','Merge each flattened circle box'),
    ]:imported(at,fragment,meaning,'Game.dll')
    check('SharedBase.dll',0x2f2f8,'f30f5cda','SetBox(center,radius): min.x=center.x-radius')
    check('SharedBase.dll',0x2f32a,'f30f58c2','SetBox(center,radius): max.x=center.x+radius')
    engine=modules['Engine.dll']
    vt=next(r for r,n in engine.exports.items() if n=='??_7eCDynamicEntity@@6B@')
    slots={0x130:0x69e350,0x1c0:0x69e070,0x248:0x69eaf0,
        0x250:0x69ef60,0x258:0x69eed0,0x260:0x69eec0,0x2e0:0x69e1a0}
    for slot,target in slots.items():
        assert struct.unpack_from('<Q',engine.d,engine.off(vt+slot))[0]-engine.base==target
    result=dict(module_sha256=hashes,sites=sites,
        dynamic_vtable={hex(k):hex(v) for k,v in slots.items()},
        scope='Native fallback and union update paths only. Does not prove that every retained '
              'class has no bounds contribution, explain historical extents, authorize cached '
              'bounds normalization or extend Collider/RigidBody profiles. No runtime execution.')
    args.out.parent.mkdir(parents=True,exist_ok=True)
    args.out.write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')
    print('Property-set bounds native sites:',len(sites))


if __name__=='__main__':main()
