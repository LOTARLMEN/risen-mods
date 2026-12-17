"""Validate the repeated direct-template attachment and serialized creator checkpoint."""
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
    assert len(native['sites']) == 38 and len(native['vtables']) == 7 and len(native['footprints']) == 4
    assert survey['files'] == 3092 and survey['errors'] == {}
    assert survey['template_entities'] == {'nonroot/direct': 2667, 'nonroot/referenced': 89, 'root/direct': 2680}
    assert survey['template_guid_cardinalities'] == {'1': 5436}
    assert survey['collider_callbacks'] == {'no_contribution': 1275, 'overriding_box': 17}
    assert survey['collider_visual_predicates'] == {'Some(false)': 7, 'Some(true)': 1285}
    assert survey['collider_generic_difference'] == {'different_or_absent': 1275, 'same_box_still_different_context': 17}
    assert survey['body_callbacks'] == {'collider_suppressed': 998}
    assert survey['body_layer_rule_difference'] == 0
    assert survey['creators'] == {'absent': 856, 'missing': 91, 'unique_direct': 49459}
    assert sum(survey['creators'].values()) == 50406
    assert survey['creator_dates'] == {'different': 979, 'same': 48480}
    assert sum(survey['physical_creator_roles'].values()) == 18936
    assert survey['physical_creator_roles'] == {
        'instance/collidertrue/bodyfalse/absent/unresolved': 614,
        'instance/collidertrue/bodyfalse/missing/unresolved': 5,
        'instance/collidertrue/bodyfalse/unique_direct/collidertrue/bodyfalse': 13393,
        'instance/collidertrue/bodyfalse/unique_direct/collidertrue/bodytrue': 5,
        'instance/collidertrue/bodytrue/missing/unresolved': 53,
        'instance/collidertrue/bodytrue/unique_direct/collidertrue/bodytrue': 4866,
    }
    tests = (directory / 'tests.txt').read_text(encoding='utf-8-sig')
    assert re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;', tests) == [
        ('152', '0', '1'), ('10', '0', '0'), ('8', '0', '0'), ('170', '0', '0')]
    for name in ('direct_template_collider_attachment_differs_from_instance_and_generic_context',
                 'template_collider_overrides_are_unscaled_and_malformed_frames_stay_incomplete',
                 'direct_template_body_skips_visual_suppression_but_keeps_collider_lookup'):
        assert f'{name} ... ok' in tests, name
    clippy = (directory / 'clippy.txt').read_text(encoding='utf-8-sig')
    assert 'Finished `dev`' in clippy and 'error:' not in clippy
    assert re.findall(r'`risen-formats` \(lib\) generated (\d+) warnings', clippy) == ['27']
    assert '(example "template_boundary_survey") generated' not in clippy
    result = dict(reports=reports, native_sites=38, vtable_slots=7, function_spans=4,
                  files=3092, template_collider_callbacks=1292, template_body_callbacks=998,
                  serialized_template_guid_candidates=5436, nonroot_layer_owners=50406,
                  serialized_missing_creators=91, serialized_creator_date_differences=979,
                  tests=dict(passed=340, ignored=1, including_geometry=8), clippy_library_warnings=27,
                  scope='Direct-template raw callback diagnostics, complete mounted document round trips '
                  'and bounded static attachment/creation dependencies. Serialized GUID/date equality '
                  'does not prove native load/patch/creator resolution. Recursive aliases, constructed '
                  'instance resources/runtime state, last-source policy and general structural rules '
                  'remain open. No game data changes or Engine callback execution.')
    (directory / 'verification.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
