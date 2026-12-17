"""Validate the repeated offline short-boundary callback checkpoint."""
import argparse
import hashlib
import json
from pathlib import Path
import re


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--evidence', type=Path, required=True)
    directory = parser.parse_args().evidence
    decoded, reports = {}, {}
    for name in ('native', 'survey'):
        data = (directory / f'{name}.json').read_bytes()
        assert data == (directory / f'{name}-repeat.json').read_bytes(), name
        decoded[name] = json.loads(data.decode('utf-8-sig'))
        reports[name] = dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())
    native, survey = decoded['native'], decoded['survey']
    assert len(native['sites']) == 36 and len(native['vtables']) == 9
    assert len(native['cases']) == 8 and native['cases'] == survey['cases']
    assert native['radius_box'] == [5., 15., 25., 15., 25., 35.]
    expected = {'eCArea_StringProperty_PS': 143, 'eCDirectionalLight_PS': 4, 'eCHemisphere_PS': 4,
                'eCPointLight_PS': 7, 'eCPrecipitation_PS': 5, 'eCSkydome_PS': 5,
                'eCStaticAmbientLight_PS': 2535, 'eCStaticPointLight_PS': 59}
    assert survey['files'] == 3092
    assert survey['short_callbacks'] == survey['exact_short_callbacks'] == expected
    assert len(survey['layouts']) == 8 and sum(survey['layouts'].values()) == 2762
    assert survey['rigid_body'] == {'layer/suppressed/visual=Some(true)/collider=true': 4919,
                                   'template/context_unproven': 998}
    assert survey['billboards'] == {'inspected': 7154}
    assert survey['strip_project_payloads'] == {'0100': 215}
    assert survey['errors'] == {}
    tests = (directory / 'tests.txt').read_text(encoding='utf-8-sig')
    assert re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;', tests) == [
        ('152', '0', '1'), ('10', '0', '0'), ('127', '0', '0')]
    for name in ('short_light_and_area_callbacks_use_registered_values_and_preserve_bytes',
                 'sky_and_directional_constants_have_distinct_native_finite_extents',
                 'invalid_short_callback_inputs_cannot_be_hidden_by_an_effect',
                 'attached_rigid_body_contributes_only_without_visual_or_collider',
                 'native_billboard_and_decal_overflow_cannot_mask_incomplete_geometry',
                 'native_billboard_arithmetic_reaches_layer_and_template_plan_readback'):
        assert f'{name} ... ok' in tests, name
    clippy = (directory / 'clippy.txt').read_text(encoding='utf-8-sig')
    assert 'Finished `dev`' in clippy and 'error:' not in clippy
    assert re.findall(r'`risen-formats` \(lib\) generated (\d+) warnings', clippy) == ['27']
    assert '(example "short_boundary_survey") generated' not in clippy
    result = dict(reports=reports, tests=dict(passed=289, ignored=1), native_sites=36,
                  bit_identical_billboard_probes=8, files=3092, short_callbacks=2762,
                  suppressed_layer_rigid_bodies=4919, inspected_billboards=7154,
                  fresh_project_strip_payloads=215, clippy_library_warnings=27,
                  scope='Read-only selected authored fields/constants and attached RigidBody rule. '
                        'All stock layer bodies are suppressed; origin fallback is fixture evidence. '
                        'Billboard/decal overflow refusals and layer/template plan readback are '
                        'fixtures. No runtime histories, structural class expansion or game writes.')
    (directory / 'verification.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
