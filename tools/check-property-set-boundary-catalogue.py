"""Check Rev.2045 PS inheritance, constant boundaries and native IsVisual dispatch."""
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
    source=json.loads((root/'rust/risen-formats/data/property-set-types-rev2045.json').read_text())
    hashes=source['module_sha256']
    modules={m:PE(str(args.game/'bin'/m)) for m in hashes}
    for m,pe in modules.items():assert hashlib.sha256(pe.d).hexdigest()==hashes[m],m
    rows=[]
    counts={}
    def rtti_bases(pe, vt):
        locator=struct.unpack_from('<Q',pe.d,pe.off(vt-8))[0]-pe.base
        signature,offset,_,_,hierarchy,self_rva=struct.unpack_from('<6I',pe.d,pe.off(locator))
        assert signature==1 and self_rva==locator and offset==0
        _,_,count,array=struct.unpack_from('<4I',pe.d,pe.off(hierarchy))
        assert 1<=count<=32
        result=[]
        for descriptor in struct.unpack_from(f'<{count}I',pe.d,pe.off(array)):
            type_rva=struct.unpack_from('<I',pe.d,pe.off(descriptor))[0]
            result.append(pe.cstr(pe.off(type_rva)+16))
        return result
    def visual(pe, vt):
        at=struct.unpack_from('<Q',pe.d,pe.off(vt+0x128))[0]-pe.base
        code=pe.d[pe.off(at):pe.off(at)+16]
        result=dict(slot='0x128',target=hex(at),bytes=code.hex(),classification='runtime_dependent')
        if code[:2]==bytes.fromhex('ff25'):
            imported=pe.iat.get(at+6+struct.unpack_from('<i',code,2)[0])
            result['forwarded_import']=imported
            if imported=='Engine.dll!?IsVisual@eCEntityPropertySet@@UEBA_NXZ':
                engine=modules['Engine.dll']
                assert engine.d[engine.off(0x6b0330):engine.off(0x6b0330)+3]==bytes.fromhex('32c0c3')
                result['classification']='false'
        elif code[:3]==bytes.fromhex('32c0c3'):
            result['classification']='false'
        elif code[:3]==bytes.fromhex('b001c3'):
            result['classification']='true'
        elif code[:11]==bytes.fromhex('80b994000000000f94c0c3'):
            assert pe is modules['Engine.dll'] and at==0x4f19c0
            assert pe.d[pe.off(0xc5fb0):pe.off(0xc5fb0)+8]==bytes.fromhex('488d8194000000c3')
            result['classification']='not_editor_billboard'
        return result
    for cls in source['classes']:
        m=cls['module'];pe=modules[m];name=cls['class_name']
        vt=[r for r,s in pe.exports.items() if s==f'??_7{name}@@6B@']
        row=dict(class_name=name,module=m,type_id=cls['type_id'])
        if not vt:
            row['classification']='no_exported_vtable'
        else:
            assert len(vt)==1,(name,vt)
            bases=rtti_bases(pe,vt[0])
            row['rtti_bases']=bases
            if '.?AVeCEntityPropertySet@@' not in bases:
                row.update(vtable=hex(vt[0]),classification='not_entity_property_set')
                assert name.startswith('gCDummyCollector'),name
                counts[row['classification']]=counts.get(row['classification'],0)+1
                rows.append(row)
                continue
            row['visual']=visual(pe,vt[0])
            at=struct.unpack_from('<Q',pe.d,pe.off(vt[0]+0x240))[0]-pe.base
            row.update(vtable=hex(vt[0]),slot='0x240',target=hex(at))
            row['classification']='unreviewed_boundary_implementation'
            if pe.off(at) is not None:
                code=pe.d[pe.off(at):pe.off(at)+24]
                row.update(symbol=pe.exports.get(at,'unexported'),bytes=code.hex())
                if m=='Engine.dll' and at==0x6b03f0:
                    assert code[:6]==bytes.fromhex('488bca48ff25')
                    row['classification']='base_invalid_box'
                jump=0 if code[:2]==bytes.fromhex('ff25') else 3 if code[:3]==bytes.fromhex('488bca') and code[3:6]==bytes.fromhex('48ff25') else 3 if code[:5]==bytes.fromhex('488bcaff25') else None
                if jump is not None:
                    # REX.W can prefix an imported jump; length then grows by one.
                    size=7 if code[jump:jump+3]==bytes.fromhex('48ff25') else 6
                    disp_at=jump+size-4
                    iat=at+jump+size+struct.unpack_from('<i',code,disp_at)[0]
                    target=pe.iat.get(iat)
                    row['forwarded_import']=target
                    if target and 'GetBoundary@eCEntityPropertySet@@' in target:
                        row['classification']='base_invalid_box'
                    elif jump==3 and target and 'Invalidate@bCBox@@' in target:
                        row['classification']='base_invalid_box'
                    elif jump==3 and target and 'Clear@bCBox@@' in target:
                        row['classification']='zero_point_box'
                if m=='Game.dll' and name=='gCArena_PS':
                    assert code[:14]==bytes.fromhex('33c04889024889420848894210c3') or code[:14]==bytes.fromhex('31c04889024889420848894210c3')
                    row['classification']='zero_point_box'
                if m=='Game.dll' and name in ('gCAIHelper_FreePoint_PS','gCAIHelper_Label_PS'):
                    literal=0xf63308
                    literal_site=0x7a5364 if name=='gCAIHelper_FreePoint_PS' else 0x7a6154
                    assert pe.d[pe.off(literal_site):pe.off(literal_site)+4]==bytes.fromhex('f30f1015')
                    assert literal_site+8+struct.unpack_from('<i',pe.d,pe.off(literal_site+4))[0]==literal
                    assert struct.unpack_from('<f',pe.d,pe.off(literal))[0]==50.
                    row.update(classification='constant_box',constant_box=[-50.,-50.,-50.,50.,50.,50.])
                if m=='Game.dll' and name=='gCWaterZone_PS':
                    expected={0x94526c:'ff15d6891700',0x945277:'c74424200000803f',
                              0x94529d:'c7442420000080bf'}
                    for site,hex_bytes in expected.items():
                        expected_bytes=bytes.fromhex(hex_bytes)
                        assert pe.d[pe.off(site):pe.off(site)+len(expected_bytes)]==expected_bytes
                    row.update(classification='constant_box',constant_box=[-1.,-1.,-1.,1.,1.,1.])
        counts[row['classification']]=counts.get(row['classification'],0)+1
        rows.append(row)
    assert next(r for r in rows if r['class_name']=='eCIlluminated_PS')['classification']=='base_invalid_box'
    assert next(r for r in rows if r['class_name']=='gCEffect_PS')['classification']=='zero_point_box'
    result=dict(module_sha256=hashes,classes=rows,counts=counts,
        scope='RTTI checks exclude non-PS collector vtables. Native IsVisual may depend on '
              'EditorBillboard or runtime application state. Only checked constant boundaries '
              'are classified as such; custom/resource/creator/hierarchy dependencies remain '
              'separate. This catalogue does not authorize structural edits or runtime claims.')
    args.out.parent.mkdir(parents=True,exist_ok=True)
    args.out.write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')
    print('Boundary catalogue:',len(rows),counts)


if __name__=='__main__':main()
