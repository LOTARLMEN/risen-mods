"""Compare Animation/BodyPart/BB boundaries with native arithmetic and callbacks."""
import argparse
import ctypes as c
import hashlib
import json
import math
import os
from pathlib import Path
import runpy
import struct


def check_pose_snapshots(binary, path):
    engine = c.WinDLL(str(binary/'Engine.dll'), winmode=0x1100)
    boundary = engine['?GetBoundary@eCAnimation_PS@@UEAAXAEAVbCBox@@_N@Z']
    boundary.restype = None
    boundary.argtypes = [c.c_void_p, c.c_void_p, c.c_bool]
    standalone = engine['?GetBoundary@eCEntityPropertySet@@UEAAXAEAVbCBox@@_N@Z']
    standalone.restype = None
    standalone.argtypes = boundary.argtypes
    box = c.c_uint32 * 6

    def private_record(snapshot, fallback_offset, size):
        record = (c.c_uint64 * (size // 8))()
        pose = snapshot['pose_bits']
        if pose is not None:
            # The verified callback tests this field for null and reads the inline pose.
            c.c_void_p.from_buffer(record, 0x38).value = c.addressof(record)
            box.from_buffer(record, 0x50)[:] = pose
        box.from_buffer(record, fallback_offset)[:] = snapshot['fallback_bits']
        return record

    cases = json.loads(path.read_text(encoding='utf-8-sig'))
    reports = []
    for case in cases:
        actor = private_record(case['actor'], 0x108, 0x230)
        parts = [private_record(part, 0x120, 0x138) for part in case['parts']]
        part_ptrs = (c.c_void_p * len(parts))(*(c.addressof(part) for part in parts))
        c.c_void_p.from_buffer(actor, 0x1b0).value = c.addressof(part_ptrs) if parts else None
        c.c_int32.from_buffer(actor, 0x1b8).value = len(parts)
        c.c_int32.from_buffer(actor, 0x1e0).value = case['static_pose_count']
        c.c_uint8.from_buffer(actor, 0x22c).value = case['flags']
        output = box()
        # A false refresh flag keeps the call within the captured state.
        boundary(actor, output, False)
        expected = case['boundary_bits']
        if expected is None:
            assert case['name'] == 'expand_overflow' and output[0] == 0xff800000 and output[3] == 0x7f800000
        else:
            assert list(output) == expected, (case['name'], list(output), expected)
        reports.append(dict(case, native_boundary_bits=list(output)))
    output = box()
    standalone_part = private_record(cases[0]['actor'], 0x120, 0x138)
    standalone(standalone_part, output, False)
    assert list(output) == [0x7f7fffff] * 3 + [0xff7fffff] * 3
    return dict(cases=reports, standalone_body_part_bits=list(output),
                scope='Private records, native Animation dispatch and BodyPart helper. '
                      'The fixtures supply the pose and fallback fields after resource refresh.')


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--game',type=Path,required=True)
    p.add_argument('--survey',type=Path,required=True)
    p.add_argument('--out',type=Path,required=True)
    p.add_argument('--pose-snapshots', type=Path, help='compare explicit actor snapshots with Engine callbacks')
    args=p.parse_args()
    root=Path(__file__).resolve().parents[1]
    PE=runpy.run_path(str(root/'tools/pe_disasm.py'))['PE']
    binary=args.game.resolve()/'bin'
    hashes={'Engine.dll':'89ff6dcc07053e876948b02faa3a098fc66b9443d7e0c7e5525ecaa7a7b07c76',
            'SharedBase.dll':'d7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'}
    modules={m:PE(str(binary/m)) for m in hashes}
    for name,pe in modules.items():assert hashlib.sha256(pe.d).hexdigest()==hashes[name],name
    engine=modules['Engine.dll'];sites=[];functions=[];vtables={}

    def check(at,code,meaning):
        expected=bytes.fromhex(code)
        assert engine.d[engine.off(at):engine.off(at)+len(expected)]==expected,(hex(at),meaning)
        sites.append(dict(rva=hex(at),bytes=code,meaning=meaning))

    def imported(at,fragment,meaning,jump=False):
        code='48ff25' if jump else 'ff15';size=7 if jump else 6
        check(at,code,meaning)
        target=at+size+struct.unpack_from('<i',engine.d,engine.off(at+size-4))[0]
        assert fragment in engine.iat[target],(hex(at),engine.iat[target])
        sites[-1]['import']=engine.iat[target]

    def direct(at,target,meaning,jump=False):
        check(at,'e9' if jump else 'e8',meaning)
        assert at+5+struct.unpack_from('<i',engine.d,engine.off(at+1))[0]==target
        sites[-1]['target']=hex(target)

    for at,n,digest in [
        (0x4d5280,0x123,'71a8300a0127e32497885592ec540554b2f49d33b0031a167c0d8c63b61b9a0a'),
        (0x4db8b0,0x5b,'271f0ea6c355be2c44ef5fdfdf6dd3b1d826761be8d356be89ee96259c89dc4c'),
        (0x4d53b0,0x6f,'84ea54a01a5272a35daeacb1c851481334f75f1cbbde3ef1631c6e04fd0abdeb'),
        (0x4d0eb0,0x8a,'6bb09e5a49182263f8917be9f513ac5495330788e9cdbb107c7997bca4fd5be3'),
        (0x4d72c0,0x81,'34b777084aa8070c1baaf6ca54e81411dd0c25efa6da88f875acee5f581999d0'),
        (0x4d76d0,0x3b,'861e73165608ddb089415275d880b3383dec137170847afad6eb3160c103a419'),
        (0x6ea0b0,0xea,'987891c9a2cfec1f4755a1e9cb79ccc9b24a1f627660cda5ae3265c4fa363f6a'),
        (0x6ea1a0,0x16a,'13c08c7721dde5765f1af9806a790b0af8abb148deb1b09a47433b93ba81df0b'),
        (0x6ec340,0x40,'644a324a82e6712fb24620dd3e00e3874341e2dab265b53867b5adfd41b698b1'),
        (0x6ec3d0,0x50,'68d23531593b2bfcc1cd73baf3e8c6f7da8addc367b33ddb7fbd46215ecf4dee'),
        (0x4d8120,0x16c,'89737859c3ec7cc47778d1cfb17ea891ef1d9cc7660a187ae1d4764fe19e1792'),
    ]:
        assert hashlib.sha256(engine.d[engine.off(at):engine.off(at)+n]).hexdigest()==digest
        functions.append(dict(rva=hex(at),size=n,sha256=digest))
    for cls,target in [('eCAnimation_PS',0x4d5280),('eCBodyPart_PS',0x6b03f0),('eCSpeedTreeBBMesh_PS',0x6ec340)]:
        vt=next(r for r,name in engine.exports.items() if name==f'??_7{cls}@@6B@')
        assert struct.unpack_from('<Q',engine.d,engine.off(vt+0x240))[0]-engine.base==target
        vtables[cls]=dict(rva=hex(vt),slot='0x240',target=hex(target))
        if cls=='eCAnimation_PS':
            assert struct.unpack_from('<Q',engine.d,engine.off(vt+0x270))[0]-engine.base==0x4d53b0
    check(0x4d5290,'4180f801','Boundary bool1 requests OnUpdateInternals')
    check(0x4d5299,'ff9070020000','Virtual slot0x270 refreshes the fallback resource box')
    check(0x4d529f,'48837f3800','Runtime actor pointer gates pose usage')
    direct(0x4d52ae,0x4d0eb0,'Runtime pose uses native sentinel/non-point validation')
    check(0x4d52cc,'f6872c02000004','Runtime flag bit2 selects expanded-pose branch')
    check(0x4d52d5,'83bfe001000000','Nonzero static-pose key count also selects expansion')
    imported(0x4d52ed,'Merge@bCBox','Normal branch merges fallback box at +0x108')
    check(0x4d52f3,'4863afb8010000','Normal branch traverses runtime BodyPart count +0x1b8')
    direct(0x4d530f,0x4db8b0,'Calls BodyPart nonvirtual helper for runtime attachments')
    imported(0x4d533d,'GetInvTranslated@bCVector','Expanded branch computes max-minus-min span')
    check(0x4d5343,'f30f1015','Expansion factor is a separate f32 literal')
    literal=0x4d534b+struct.unpack_from('<i',engine.d,engine.off(0x4d5347))[0]
    assert literal==0x9f15c0 and struct.unpack_from('<I',engine.d,engine.off(literal))[0]==0x3dcccccd
    imported(0x4d5355,'GetScaled@bCVector','Scales full span by0.1 in f32')
    imported(0x4d5363,'??ZbCVector','Subtracts growth from min')
    imported(0x4d5372,'??YbCVector','Adds growth to max')
    imported(0x4d539c,'SetBox@bCBox','Missing/point/sentinel pose falls back to +0x108 only',jump=True)
    check(0x4d53d1,'b904000000','OnUpdateInternals requests MotionActor resource type4')
    direct(0x4d53d6,0x684050,'Fallback uses ResourceModule catalogue/inline resolution')
    imported(0x4d540e,'SetBox@bCBox','Copies resource Boundary +0x58 into actor fallback +0x108')
    imported(0x4d72e1,'SetBox@bCBox','Invalidate initializes fallback around origin')
    radius=0x4d72d7+struct.unpack_from('<i',engine.d,engine.off(0x4d72d3))[0]
    assert radius==0x9f1698 and struct.unpack_from('<f',engine.d,engine.off(radius))[0]==1.
    direct(0x4d7720,0x6b04e0,'Animation raw reader is the base PS reader',jump=True)
    check(0x4d76e3,'ba02000000','Animation writer emits base payload version2')
    imported(0x4db8ea,'Merge@bCBox','BodyPart helper merges its runtime pose if usable')
    imported(0x4db8fa,'Merge@bCBox','BodyPart helper separately merges fallback +0x120')
    check(0x6b03f0,'488bca48ff25','BodyPart virtual callback inherits base invalidation')
    check(0x4d8254,'4489b5b8010000','AddBodyPart updates runtime attachment count')
    direct(0x4d827c,0x4db620,'BodyPart attachment requests resources')
    check(0x6ea0c8,'ba01000000','Billboard raw payload version1')
    check(0x6ea101,'41c1e004','Billboard first array uses stride16')
    check(0x6ea142,'41c1e002','Billboard second array scales a triple count by4')
    direct(0x6ea2fd,0x6b04e0,'Billboard reader finishes with base PS frame')
    check(0x6ec359,'488b5330','BB boundary reads mesh resource pointer +0x30')
    check(0x6ec362,'837a3800','BB boundary requires nonzero resource state')
    imported(0x6ec36f,'Merge@bCBox','BB uses resource box +0x70, not raw record/vector bounds')
    check(0x6ec3eb,'b902000000','SetMeshFileName requests mesh resource type2')
    direct(0x6ec3f0,0x684050,'BB mesh resolves through ResourceModule')
    check(0xa0fb9,'488d15','MotionActor compiled-extension literal')
    extension=0xa0fc0+struct.unpack_from('<i',engine.d,engine.off(0xa0fbc))[0]
    assert engine.cstr(engine.off(extension))=='._xmac'

    system_version=c.WinDLL(str(Path(os.environ['WINDIR'])/'System32/version.dll'))
    shared=c.WinDLL(str(binary/'SharedBase.dll'),winmode=0x1100)
    def fn(name,args):
        f=getattr(shared,name);f.restype=c.c_void_p;f.argtypes=args;return f
    difference=fn('?GetInvTranslated@bCVector@@QEBA?AV1@AEBV1@@Z',[c.c_void_p]*3)
    scale=fn('?GetScaled@bCVector@@QEBA?AV1@M@Z',[c.c_void_p,c.c_void_p,c.c_float])
    subtract=fn('??ZbCVector@@QEAAAEAV0@AEBV0@@Z',[c.c_void_p]*2)
    add=fn('??YbCVector@@QEAAAEAV0@AEBV0@@Z',[c.c_void_p]*2)
    cases=[]
    for case in json.loads(args.survey.read_text(encoding='utf-8-sig'))['cases']:
        # Only source bits are shared with Rust; results come from native vector instructions.
        values=[struct.unpack('<f',struct.pack('<I',v))[0] for v in case['pose_bits']]
        low=(c.c_float*3)(*values[:3]);high=(c.c_float*3)(*values[3:])
        span=(c.c_float*3)();growth=(c.c_float*3)()
        difference(high,span,low);scale(span,growth,c.c_float(.1));subtract(low,growth);add(high,growth)
        result=list(low)+list(high)
        bits=[struct.unpack('<I',struct.pack('<f',x))[0] for x in result] if all(math.isfinite(x) for x in result) else None
        cases.append(dict(pose_bits=case['pose_bits'],expanded_bits=bits))
    result=dict(module_sha256=hashes,functions=functions,vtables=vtables,sites=sites,cases=cases,
                scope='Reviewed callback/read/resource dependencies and isolated SharedBase f32 pose-expansion '
                      'arithmetic on explicit fixtures only. No Engine callbacks, actor poses, attachment '
                      'construction or runtime loaded state are executed or inferred.')
    if args.pose_snapshots:
        result['pose_snapshots'] = check_pose_snapshots(binary, args.pose_snapshots)
        result['scope'] = ('Reviewed callback and resource dependencies, isolated SharedBase arithmetic, '
                           'and Engine callbacks on private records with explicit actor state.')
    args.out.parent.mkdir(parents=True,exist_ok=True)
    args.out.write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')
    print('Animation boundaries:',len(sites),'sites;',len(functions),'full ranges;',len(cases),'native arithmetic probes')
    if args.pose_snapshots:
        print('Animation callback snapshots:', len(result['pose_snapshots']['cases']))


if __name__=='__main__':main()
