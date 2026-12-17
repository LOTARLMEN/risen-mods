"""Validate the completed offline gravity-profile census, fixture and repeat evidence."""
import argparse
import hashlib
import json
from pathlib import Path
import re


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--evidence', type=Path, required=True)
    args = p.parse_args()
    base = args.evidence
    reports = {}
    for name in ['3a/values', '3d/operations']:
        a = (base/f'{name}.json').read_bytes()
        b = (base/f'{name}-repeat.json').read_bytes()
        assert a == b, f'report repeat differs: {name}'
        obj = json.loads(a.decode('utf-8-sig'))
        assert (obj['files'], obj['owners']) == (3092, 4)
        values = name.startswith('3a/')
        expected = {'accepted_value': 12, 'value_noop': 4}
        refused = {'bad_gravity': 24, 'frozen_default': 36, 'horizontal_gravity': 16}
        if not values:
            expected.update(plan_noop=4, plan_value_restore=12)
            refused.update(add=4, remove=4, mixed=4, unbound=4, wrapper=4, template=1, missing_scene_add=1)
        assert obj['operations'] == expected, obj
        assert obj['refusals'] == refused, obj
        assert obj['staged_restores'] == (0 if values else 4)
        reports[name] = dict(bytes=len(a), sha256=hashlib.sha256(a).hexdigest())
    final = (base/'3d/operations-final.json').read_bytes()
    assert final == (base/'3d/operations.json').read_bytes(), 'final-source operation report differs'
    reports['3d/operations-final'] = dict(bytes=len(final), sha256=hashlib.sha256(final).hexdigest())
    fixtures = (base/'fixtures.txt').read_text(encoding='utf-8-sig')
    for marker in ['initial save/restore cycles: 4', 'positive composed save/restore cycles: 6',
                   'atomic late owner refusals: 68', 'atomic registry/VFS refusals: 27']:
        assert marker in fixtures, marker
    tests = (base/'targeted-tests.txt').read_text(encoding='utf-8-sig')
    rows = re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;', tests)
    assert len(rows) == 4
    totals = [sum(int(row[i]) for row in rows) for i in range(3)]
    assert totals[0] >= 408 and totals[1:] == [0, 1], totals
    clippy = (base/'clippy.txt').read_text(encoding='utf-8-sig')
    assert 'generated 29 warnings' in clippy and 'Finished' in clippy
    assert clippy.count('\nwarning:') == 30
    for name in ['stage', 'stage-repeat', 'stage-final']:
        assert not list((base/'3d'/name).glob('*.lrent')), f'unrestored staged output: {name}'
    result = dict(reports=reports, tests=dict(passed=totals[0], failed=0, ignored=1),
                  clippy_library_warnings=29, fixture_atomic_refusals=95, fixture_restore_cycles=10,
                  staged_corpus_restores_per_run=4,
                  scope='Accepted R1-R7 gravity-only offline profile; no runtime or old-save claim.')
    (base/'verification.json').write_text(json.dumps(result, indent=2)+'\n', encoding='utf-8')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
