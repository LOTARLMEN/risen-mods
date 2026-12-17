"""Validate the repeated read-only attached collider context checkpoint."""
import argparse
import hashlib
import json
from pathlib import Path
import re


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--evidence', type=Path, required=True)
    directory = parser.parse_args().evidence
    reports, decoded = {}, {}
    for name in ('native', 'survey'):
        data = (directory / f'{name}.json').read_bytes()
        assert data == (directory / f'{name}-repeat.json').read_bytes(), name
        decoded[name] = json.loads(data.decode('utf-8-sig'))
        reports[name] = dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())
    native, survey = decoded['native'], decoded['survey']
    assert len(native['sites']) == 32
    assert native['vtable']['slot'] == '0x240' and native['vtable']['target'] == '0x652b00'
    assert len(native['cases']) == 12 and native['cases'] == survey['cases']
    assert survey['files'] == 3092
    assert survey['owners'] == dict(layer=18936, template=1292)
    assert survey['callbacks'] == {'nonvisual/valid': 189, 'visual/no_contribution': 18388, 'visual/valid': 359}
    assert survey['scales'] == {'3f800000': 189}
    assert survey['scaled_changes'] == 0 and survey['stored_local_comparison'] == {'same_bits': 189}
    assert survey['template_context'] == {'visual=Some(false)': 7, 'visual=Some(true)': 1285}
    assert len(survey['custom_callbacks']) == 32
    assert survey['errors'] == {}
    tests = (directory / 'tests.txt').read_text(encoding='utf-8-sig')
    assert re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;', tests) == [
        ('152', '0', '1'), ('10', '0', '0'), ('121', '0', '0')]
    for name in ('collider_scale_preserves_native_threshold_rounding_and_first_axis_selection',
                 'attached_layer_collider_bounds_use_first_world_axis_without_changing_edit_policy',
                 'attached_collider_scale_applies_to_its_union_only_and_visual_overrides_stay_unscaled',
                 'attached_collider_context_does_not_mask_bad_frames_unknown_visuals_or_overflow'):
        assert f'{name} ... ok' in tests, name
    clippy = (directory / 'clippy.txt').read_text(encoding='utf-8-sig')
    assert 'Finished `dev`' in clippy and 'error:' not in clippy
    assert re.findall(r'`risen-formats` \(lib\) generated (\d+) warnings', clippy) == ['27']
    assert '(example "collider_boundary_survey") generated' not in clippy
    result = dict(reports=reports, tests=dict(passed=283, ignored=1), native_sites=32,
                  bit_identical_arithmetic_cases=12, files=3092, layer_owners=18936,
                  nonvisual_layer_callbacks=189, nonunit_stock_nonvisual_owners=0,
                  clippy_library_warnings=27,
                  scope='Read-only attached-owner raw-box callback model. Nonunit scaling is '
                        'fixture/native arithmetic evidence only; all stock nonvisual owners are '
                        'unit scale. Templates, structural geometry policies, other custom handlers '
                        'and runtime behavior are not enabled or proven by this checkpoint.')
    (directory / 'verification.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
