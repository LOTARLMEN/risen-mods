"""Bounded Rev.2045 navigation lookup/import/lifecycle candidates; requires semantic review."""
import argparse
import hashlib
import json
from pathlib import Path
import runpy
import struct

WRAPPERS={'gCNavigation_PS':'PSNavigation','gCAnchor_PS':'PSAnchor',
          'gCAIZone_PS':'PSAIZone','gCArena_PS':'PSArena'}
EXPECTED={
    'gCAIHelper_FreePoint_PS':(3,0,0), 'gCAIHelper_Label_PS':(0,0,0),
    'gCAIZone_PS':(0,0,21), 'gCAnchor_PS':(6,0,17), 'gCArena_PS':(5,0,3),
    'gCCollisionCircle_PS':(5,0,0), 'gCDynamicCollisionCircle_PS':(13,0,4),
    'gCNavHelper_PS':(1,0,0), 'gCNavOffset_PS':(9,0,1),
    'gCNavPath_PS':(28,0,1), 'gCNavZone_PS':(36,1,1),
    'gCNavigation_PS':(43,0,129), 'gCNegZone_PS':(2,0,0), 'gCPrefPath_PS':(0,0,0),
}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--game', type=Path, required=True)
    p.add_argument('--out', type=Path, required=True)
    args = p.parse_args()
    root = Path(__file__).resolve().parents[1]
    PE = runpy.run_path(str(root/'tools/pe_disasm.py'))['PE']
    helper = runpy.run_path(str(root/'tools/check-gameplay-damage-door-consumers.py'))
    schemas = json.loads((root/'rust/risen-formats/data/navigation-schemas-rev2045.json').read_text())
    cat = json.loads((root/'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    hashes = {m:cat['module_sha256'][m] for m in ['Engine.dll','Game.dll']}
    hashes.update({'Script.dll':'40b5a9334d136b2e87231afefce211838c5dfe7d063f0edc55834bb6ef5a4549',
        'scripts/Script_Game.dll':'f38f333910b7f171f8eb9a99936b5386c78dd758c3283e93a2b6a3f32e1d2383'})
    modules = {m:PE(str(args.game/'bin'/m)) for m in hashes}
    for m,pe in modules.items():
        assert hashlib.sha256(pe.d).hexdigest() == hashes[m], m
    game = modules['Game.dll']
    classes = {}
    for cls, schema in schemas['classes'].items():
        print(f'Scanning {cls}',flush=True)
        scans = {}
        for m,pe in modules.items():
            # Keep disagreements as evidence requiring review, not an implicit acceptance
            # or a reason to truncate the wider candidate set. Other checkers retain their
            # strict stable-window assertions; this broad initial survey is diagnostic.
            narrow = helper['lookups'](pe,schema['type_id'],128,128)
            lookup = helper['lookups'](pe,schema['type_id'],256,256)
            small = {s['end']:s['start'] for s in narrow}
            wide = {s['end']:s['start'] for s in lookup}
            difference = {k:dict(narrow=small.get(k),wide=wide.get(k)) for k in sorted(small.keys()|wide.keys())
                if small.get(k)!=wide.get(k)}
            if difference:
                print(f'Window disagreement: {cls} {m}: {len(difference)}',flush=True)
            imp = helper['imported_calls'](pe,[cls]+([WRAPPERS[cls]] if cls in WRAPPERS else []))
            for candidate in lookup:
                at,end=int(candidate['start'],16),int(candidate['end'],16)
                code=pe.d[pe.off(at):pe.off(end)]
                candidate['lookup_span_bytes']=code.hex()
                candidate['constant_form']='mov_edx_immediate' if code[0]==0xba else 'lea_edx_displacement_requires_base_review'
                if int(candidate['end'],16)>int(candidate['runtime_code_range'][1],16):
                    candidate['review']='Crosses pdata range; may be a split method or unrelated function, requires review'
                else:
                    candidate['review']='Unreviewed bounded candidate; LEA bases and intervening register changes need analysis'
            if cls=='gCNavZone_PS' and m=='Engine.dll':
                assert difference=={'0x34a292':{'narrow':None,'wide':'0x34a1eb'}}
                assert len(lookup)==1
                assert pe.d[pe.off(0x34a1eb):pe.off(0x34a1eb)+5]==bytes.fromhex('ba08000000')
                assert int(lookup[0]['runtime_code_range'][1],16)==0x34a21e
                assert 0x34a292>0x34a21e
                lookup[0]['review']='False NavZone candidate: constant8 belongs to prior PhysX function ending0x34a21e; call0x34a28c is in next function'
                lookup[0]['confirmed_false']=True
            if cls=='gCAnchor_PS' and m=='Game.dll':
                candidate=next(s for s in lookup if s['end']=='0x8e3da4')
                for at,code in [(0x8e3d4d,'4183fe0b'),(0x8e3d96,'418d5641')]:
                    assert pe.d[pe.off(at):pe.off(at)+len(bytes.fromhex(code))]==bytes.fromhex(code)
                candidate['review']='False Anchor candidate: branch requires r14d=11 and LEA edx,[r14+65] requests type76 Effect, not type65 Anchor'
                candidate['confirmed_false']=True
            if cls=='gCNavigation_PS' and m=='Script.dll':
                candidate=next(s for s in lookup if s['end']=='0x208a15')
                for at,code in [(0x2089dc,'33ff'),(0x2089ff,'8d5705'),(0x208a18,'4885c0')]:
                    assert pe.d[pe.off(at):pe.off(at)+len(bytes.fromhex(code))]==bytes.fromhex(code)
                candidate['review']='Reviewed genuine type5 lookup: Entity::CanGoto keeps zero EDI across split pdata ranges, checks saved RBX result locally'
            scans[m] = dict(candidates=lookup, narrow_candidates=narrow, window_differences=difference,
                imported_calls=imp,
                imports=len(imp['imports']), import_sites=sum(len(v) for c in imp['calls'].values() for v in c.values()))
        vtables = [r for r,s in game.exports.items() if s == f'??_7{cls}@@6B@']
        assert len(vtables)==1,(cls,vtables)
        vt = vtables[0]
        slots = {}
        for off in [0xa8,0xc8,0x110,0x130,0x138,0x160,0x168,0x170,0x1f0,0x1f8,0x240,0x248,0x250,0x278,0x290]:
            target = struct.unpack_from('<Q',game.d,game.off(vt+off))[0]-game.base
            code=game.d[game.off(target):game.off(target)+16]
            forwarded=None
            if code[:2]==bytes.fromhex('ff25'):
                forwarded=game.iat.get(target+6+struct.unpack('<i',code[2:6])[0])
            slots[hex(off)] = dict(target=hex(target),symbol=game.exports.get(target,'unexported'),
                bytes=code.hex(),forwarded_import=forwarded)
        classes[cls] = dict(type_id=schema['type_id'],scans=scans,lifecycle=slots)
        assert tuple(len(scans[m]['candidates']) for m in ['Game.dll','Engine.dll','Script.dll'])==EXPECTED[cls],cls
        assert not scans['scripts/Script_Game.dll']['candidates'],cls
    report = dict(module_sha256=hashes,classes=classes,
        scope='Type-immediate/LEA displacement candidates at gap128/256 and direct IAT call/jump sites. '
              'LEA bases may be nonzero, nearest exports can label unrelated wrappers, pdata ranges '
              'are not full methods. Candidates require semantic review before treating them as uses. '
              'No exhaustive dataflow/CFG, edit policy or runtime compatibility claim.')
    args.out.parent.mkdir(parents=True,exist_ok=True)
    args.out.write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print('Navigation candidate report complete:',len(classes),flush=True)


if __name__=='__main__':
    main()
