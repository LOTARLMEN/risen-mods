"""Validate repeatable non-corpus editor callback review and refusal regressions."""
import argparse
import hashlib
import json
from pathlib import Path
import re


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--evidence', type=Path, required=True)
    directory = p.parse_args().evidence
    decoded, reports = {}, {}
    for name in ('native', 'survey'):
        data = (directory / f'{name}.json').read_bytes()
        assert data == (directory / f'{name}-repeat.json').read_bytes(), name
        decoded[name] = json.loads(data.decode('utf-8-sig'))
        reports[name] = dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())
    native, survey = decoded['native'], decoded['survey']
    assert len(native['sites']) == 40 and len(native['functions']) == 6 and len(native['vtables']) == 6
    assert native['editor_fallback_box'] == [-100, -100, -100, 100, 100, 100]
    assert survey['files'] == 3092 and survey['owners'] == 53073 and survey['sets'] == 188762
    assert len(survey['classes']) == 6 and set(survey['classes']) == set(native['vtables'])
    assert all(n == 0 for n in survey['classes'].values())
    assert sum(survey['all_owner_classes'].values()) == survey['sets']
    tests = (directory / 'tests.txt').read_text(encoding='utf-8-sig')
    assert re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;', tests) == [('3', '0', '0')]
    for name in ('editor_callbacks_cannot_turn_unreviewed_inputs_into_complete_or_fallback_contributions',
                 'unresolved_editor_only_bounds_keep_diagnostic_cube_distinct_from_native_fallback',
                 'retained_editor_callbacks_refuse_structural_layer_and_template_changes_without_mutation'):
        assert f'{name} ... ok' in tests, name
    clippy = (directory / 'clippy.txt').read_text(encoding='utf-8-sig')
    assert 'Finished `dev`' in clippy and 'error:' not in clippy
    assert re.findall(r'`risen-formats` \(lib\) generated (\d+) warnings', clippy) == ['27']
    assert '(example "editor_boundary_survey") generated' not in clippy
    result = dict(reports=reports, native_sites=40, full_native_function_ranges=6, vtables=6,
                  files=3092, owners=53073, sets=188762, non_corpus_classes=6,
                  tests=dict(passed=3, failed=0), clippy_library_warnings=27,
                  scope='Static review plus exact mounted absence census and synthetic '
                        'layer/template preservation/refusal fixtures only. No accepted complete '
                        'schemas or contribution models, runtime result, structural expansion '
                        'or game writes. Editor caller initialization/owner layout and full '
                        'brush framing remain unresolved.')
    (directory / 'verification.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
