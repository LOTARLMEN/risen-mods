"""Verify strict read-only navigation corpus, native and refusal evidence."""
import argparse
import hashlib
import json
from pathlib import Path


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--evidence', type=Path, required=True)
    args = p.parse_args()
    base = args.evidence
    checks = {}
    for name in ['survey', 'native']:
        a = (base/f'{name}.json').read_bytes()
        b = (base/f'{name}-repeat.json').read_bytes()
        assert a == b, f'repeat differs: {name}'
        checks[name] = dict(bytes=len(a), sha256=hashlib.sha256(a).hexdigest())
    survey = json.loads((base/'survey.json').read_text(encoding='utf-8-sig'))
    assert survey['files'] == 3092 and survey['typed_noops'] == 197802
    assert len(survey['classes']) == 14
    assert sum(c['sets'] for c in survey['classes'].values()) == 27509
    assert all(c['valid_schemas'] == c['sets'] for c in survey['classes'].values())
    assert sum(len(c['schema_frames']) for c in survey['classes'].values()) == 18
    native = json.loads((base/'native.json').read_text(encoding='utf-8-sig'))
    assert len(native['classes']) == 14
    assert sum(len(c['accessors']) for c in native['classes'].values()) == 79
    assert len(native['reader_sites']) == 21
    assert native['save_encodings'] == {'gCNavigation_PS':'Native','gCArena_PS':'Object','others':'None'}
    tests = (base/'tests.txt').read_text(encoding='utf-8-sig')
    assert 'Navigation malformed frame refusals: 316' in tests
    assert '2 passed; 0 failed;' in tests
    result = dict(reports=checks, files=3092, sets=27509, typed_noops=197802,
                  classes=14, schemas=18, registered_accessors=79, reader_sites=21,
                  malformed_refusals=316, editable_navigation_profiles=0,
                  scope='Strict read-only schema review; donor/geometry/graph/cache/actor policies remain open.')
    (base/'verification.json').write_text(json.dumps(result, indent=2)+'\n', encoding='utf-8')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
