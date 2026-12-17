"""Reproduce reviewed collider peer signatures; the input is the step 2 owner evidence."""
import argparse, hashlib, json
from pathlib import Path

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--owners',type=Path,required=True)
    p.add_argument('--out',type=Path,required=True)
    a=p.parse_args()
    raw=a.owners.read_bytes()
    assert hashlib.sha256(raw).hexdigest()=='78f8f81118b0b744a1c549ef5fe60f8458e5306b71b10826176effc40b6cf76f'
    report=json.loads(raw.decode('utf-8-sig'))
    assert report['files']==3092 and report['owners']==20228 and len(report['signatures'])==70
    data=dict(version=1,source_sha256=hashlib.sha256(raw).hexdigest(),signatures=sorted(report['signatures']))
    a.out.parent.mkdir(parents=True,exist_ok=True)
    a.out.write_text(json.dumps(data,indent=2)+'\n',encoding='utf-8')
    print('Collider: 70 reviewed peer signatures')

if __name__=='__main__': main()
