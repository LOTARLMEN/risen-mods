"""Check repeated read-only Navigation step2 dependency evidence (not edit authorization)."""
import argparse
import hashlib
import json
from pathlib import Path


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--evidence',type=Path,required=True)
    args=p.parse_args()
    root=args.evidence
    reports={}
    identities={}
    for stem in ['owners','consumers','lifecycle','pipeline']:
        a=(root/f'{stem}.json').read_bytes()
        b=(root/f'{stem}-repeat.json').read_bytes()
        assert a==b,f'{stem} repeat differs'
        reports[stem]=json.loads(a)
        identities[stem]=dict(bytes=len(a),sha256=hashlib.sha256(a).hexdigest())
    owners,consumers,life=(reports[k] for k in ['owners','consumers','lifecycle'])
    assert owners['files']==3092 and owners['reference_gaps']==owners['registry_gaps']==0
    assert len(owners['classes'])==14
    assert sum(c['sets'] for c in owners['classes'].values())==27509
    assert len(consumers['classes'])==14 and len(life['sites'])==75
    assert len(reports['pipeline']['sites'])==57
    candidates=[s for c in consumers['classes'].values() for m in c['scans'].values() for s in m['candidates']]
    assert len(candidates)==329
    false=[s for s in candidates if s.get('confirmed_false')]
    assert {s['end'] for s in false}=={'0x34a292','0x8e3da4'}
    assert sum(s['constant_form']=='lea_edx_displacement_requires_base_review' for s in candidates)==13
    assert sum(len(c['lifecycle']) for c in consumers['classes'].values())==210
    assert sum(len(s['window_differences']) for c in consumers['classes'].values() for s in c['scans'].values())==1
    # Existing missing-target allowances stay observations; do not silently extend them.
    missing=sum(n for c in owners['classes'].values() for field,n in c['references'].items() if field.endswith('/missing'))
    tolerated=sum(sum(c['missing_runtime_tolerated'].values()) for c in owners['classes'].values())
    assert (missing,tolerated)==(9882,9872),(missing,tolerated)
    assert not any(field.endswith('/ambiguous') for c in owners['classes'].values() for field in c['references'])
    for c in ['gCCollisionCircle_PS','gCNavOffset_PS','gCNavPath_PS','gCNavZone_PS','gCNegZone_PS','gCPrefPath_PS']:
        v=owners['classes'][c]
        assert sum(v['array_shapes'].values())==v['sets']
        assert all('nonpositive_floats0' in key for key in v['array_shapes'])
    assert len(owners['caches'])==2
    world_counts={}
    for cache in owners['caches']:
        assert (cache['archive_version'],cache['table_version'],cache['native_version'],cache['header_word'])==(1,1,6,0)
        assert cache['body_signature']=='GE3-NAV-MAP' and cache['strings']==5
        assert len(cache['date_hex'])==16 and len(cache['list_counts'])==6
        world='testlevel' if cache['path'].endswith('_Testlevel.xnav') else 'world'
        authored=owners['world_set_counts'][f'data/common/projects/{world}/{world}.wrl/selectedtrue']
        observed={c:authored.get(c+'/EnabledAsObstacle',0) if c=='gCCollisionCircle_PS' else authored.get(c,0)
            for c in cache['list_counts']}
        delta={c:observed[c]-n for c,n in cache['list_counts'].items()}
        world_counts[world]=dict(compiled=cache['list_counts'],authored=observed,delta=delta)
    assert set(world_counts)=={'world','testlevel'}
    assert all(n==0 for n in world_counts['testlevel']['delta'].values())
    assert world_counts['world']['delta']=={'gCCollisionCircle_PS':45,'gCInteraction_PS':4,
        'gCNavPath_PS':1,'gCNavZone_PS':0,'gCNegZone_PS':0,'gCPrefPath_PS':0}
    assert life['latest_modification_classes']==['gCNavZone_PS','gCNavPath_PS','gCPrefPath_PS','gCNegZone_PS']
    clippy=(root/'clippy-owners.txt').read_text(encoding='utf-8-sig')
    assert 'Finished `dev`' in clippy and '(lib) generated 29 warnings' in clippy
    assert 'error:' not in clippy and '(example "navigation_owner_survey") generated' not in clippy
    result=dict(reports=identities,files=3092,sets=27509,candidates=329,confirmed_false=2,
        lifecycle_slots=210,native_dependency_sites=75,missing_targets=missing,
        compiler_pipeline_sites=57,
        runtime_tolerated_observations=tolerated,compiled_headers=world_counts,
        scope='Repeated read-only owner/reference/native dependency checkpoint. '
              'Candidate census is bounded, most candidates still require semantic review. '
              'Count deltas do not prove stock corruption or which entities are loaded at runtime. '
              'No complete XNAV graph codec, edit profile, final-save policy or runtime test.')
    (root/'verification.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')
    print('Navigation dependency evidence verified: 3092 files, 27509 sets, 329 candidates (2 false), 75 lifecycle + 57 pipeline sites')


if __name__=='__main__':main()
