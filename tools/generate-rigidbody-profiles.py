"""Reproduce accepted ordinary-item RigidBody peer signatures from reviewed owner evidence."""
import argparse
import hashlib
import json
from pathlib import Path

BLOCKED = {'gCNPC_PS','gCCharacterMovement_PS','gCNavigation_PS','eCAnimation_PS',
           'gCProjectile2_PS','eCMover_PS','gCStateGraph_PS'}

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--owners',type=Path,required=True)
    p.add_argument('--out',type=Path,required=True)
    a=p.parse_args()
    raw=a.owners.read_bytes()
    digest=hashlib.sha256(raw).hexdigest()
    assert digest=='d5df8514a179e082a7b1ca7cc18fd9170e893805045f7df2f1796211d8a2ab50'
    d=json.loads(raw.decode('utf-8-sig'))
    assert d['files']==3092 and d['sets']==5917 and len(d['signatures'])==30
    signatures=[]
    for signature in d['signatures']:
        names=set(signature.split(','))
        if {'gCItem_PS','eCCollisionShape_PS','eCRigidBody_PS'}<=names and not names&BLOCKED:
            signatures.append(','.join(sorted(names-{'eCRigidBody_PS'})))
    assert signatures and len(signatures)==len(set(signatures))
    data=dict(version=1,source_sha256=digest,blocked_classes=sorted(BLOCKED),signatures=sorted(signatures))
    a.out.parent.mkdir(parents=True,exist_ok=True)
    a.out.write_text(json.dumps(data,indent=2)+'\n',encoding='utf-8')
    print(f'RigidBody: {len(signatures)} ordinary-item peer signatures')

if __name__=='__main__': main()
