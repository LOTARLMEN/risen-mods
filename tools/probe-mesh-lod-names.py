"""Probe native filename splitting in an isolated process; never opens the game or mounts data."""
import argparse
import ctypes as c
import hashlib
import json
import os
from pathlib import Path


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--game',type=Path,required=True)
    p.add_argument('--out',type=Path,required=True)
    args=p.parse_args()
    binary=args.game.resolve()/'bin'
    # Same isolation as vfs-native-probe.py: keep the mod-loader proxy out of this process.
    system_version=c.WinDLL(str(Path(os.environ['WINDIR'])/'System32/version.dll'))
    shared=c.WinDLL(str(binary/'SharedBase.dll'),winmode=0x1100)
    ffc=c.WinDLL(str(binary/'FFC.dll'),winmode=0x1100)
    filesystem=c.WinDLL(str(binary/'FileSystem2.dll'),winmode=0x1100)
    ptr=c.c_void_p
    def fn(dll,name,result,*args):
        f=getattr(dll,name);f.restype=result;f.argtypes=args;return f
    ctor=fn(shared,'??0bCString@@QEAA@PEBD@Z',ptr,ptr,c.c_char_p)
    dtor=fn(shared,'??1bCString@@QEAA@XZ',None,ptr)
    get_text=fn(shared,'?GetText@bCString@@QEBAPEBDXZ',c.c_char_p,ptr)
    get=fn(ffc,'?GetInstance@CFXVirtualFileSystem@@SAAEAV1@XZ',ptr)
    create=fn(ffc,'?CreateVolume@CFXVirtualFileSystem@@QEAA_NAEBVbCString@@@Z',c.c_bool,ptr,ptr)
    split=fn(ffc,'?SplitVirtualPath@CFXVirtualFileSystem@@QEBA_NAEBVbCString@@PEAV2@111@Z',c.c_bool,ptr,ptr,ptr,ptr,ptr,ptr)
    def string(text):
        value=c.c_uint64();ctor(c.byref(value),text.encode('ascii'));return value
    vfs=get();volume=string('G3')
    assert create(vfs,c.byref(volume))
    dtor(c.byref(volume))
    rows=[]
    cases=['model_L01.xmsh','model_l01.xmsh','model.detail_L01.xmsh',
        'model.detail_L01','model_L01._xmsh','#G3:/data/raw/model_L01.xmsh',
        r'#G3:\data\raw\model_L01.xmsh','L01.xmsh','model_L01.other']
    for text in cases:
        source=string(text);outputs=[string('') for _ in range(4)]
        assert split(vfs,c.byref(source),*(c.byref(value) for value in outputs))
        values=[(get_text(c.byref(v)) or b'').decode('ascii') for v in outputs]
        rows.append(dict(input=text,volume=values[0],directory=values[1],stem=values[2],extension=values[3],lod=values[2].endswith('L01')))
        dtor(c.byref(source))
        for value in outputs:dtor(c.byref(value))
    assert rows[0]['stem']=='model_L01'
    assert rows[1]['stem']=='model_l01'
    assert rows[2]['stem']=='model.detail_L01'
    assert rows[3]['stem']=='model'
    result=dict(module_sha256={m:hashlib.sha256((binary/m).read_bytes()).hexdigest()
        for m in ['SharedBase.dll','FFC.dll','FileSystem2.dll']},cases=rows,
        scope='Native SplitVirtualPath only, isolated process with an empty in-memory G3 volume. '
              'No mounted game data, engine startup, game process, writes to game files or rendering claim.')
    args.out.parent.mkdir(parents=True,exist_ok=True)
    args.out.write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')
    print('Native mesh name cases:',len(rows))


if __name__=='__main__':main()
