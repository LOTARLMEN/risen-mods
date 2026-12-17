"""Verify repeated collider adaptation evidence and bit-identical pure native probes."""
import argparse
import hashlib
import json
from pathlib import Path
import re


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--evidence', type=Path, required=True)
    directory = p.parse_args().evidence
    reports, decoded = {}, {}
    for name in ('native', 'survey'):
        data = (directory / f'{name}.json').read_bytes()
        assert data == (directory / f'{name}-repeat.json').read_bytes(), name
        reports[name] = dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())
        decoded[name] = json.loads(data.decode('utf-8-sig'))
    native, survey = decoded['native'], decoded['survey']
    assert len(native['sites']) == 50 and len(native['footprints']) == 5 and len(native['vtables']) == 3
    assert len(native['cases']) == 38 and native['cases'] == survey['cases']
    assert sum(c['center_bits'] is None for c in native['cases']) == 2
    assert sum(c['kind'] == 4 and c['readback_bits'] is None and len(c['parameter_bits']) == 1
               for c in native['cases']) == 6
    assert survey['files'] == 3092 and survey['owners'] == {'layer': 18936, 'template': 1292}
    assert survey['shapes'] == {'1': 4588, '3': 10571, '4': 6097, '5': 128, '6': 3}
    assert survey['modes'] == {'layer/modeSome(0)/disabledSome(false)': 19985,
                               'template/modeSome(0)/disabledSome(false)': 1402}
    assert survey['runtime_fields'] == {'AdaptToAABB=None': 21387}
    assert survey['previews'] == {'3/parameters_only': 10570, '3/refused': 1,
                                  '4/partial_capsule_no_readback': 5981, '4/refused': 116,
                                  '5/parameters_only': 128}
    assert survey['layer_mode1_local_box_previews'] == {} and survey['mode2_world_tree_dependencies'] == 0
    tests = (directory / 'tests.txt').read_text(encoding='utf-8-sig')
    assert re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;', tests) == [
        ('152', '0', '1'), ('10', '0', '0'), ('8', '0', '0'), ('178', '0', '0')]
    for name in ('live_aabb_preview_matches_native_quarter_extent_and_sphere_half_extent_order',
                 'capsule_height_requires_explicit_live_readback_and_preserves_native_clamp',
                 'live_aabb_preview_refuses_unproven_kinds_nonfinite_readback_and_native_overflow',
                 'live_aabb_parameter_preview_does_not_relax_missing_runtime_field_structural_refusals'):
        assert f'{name} ... ok' in tests, name
    clippy = (directory / 'clippy.txt').read_text(encoding='utf-8-sig')
    assert 'Finished `dev`' in clippy and 'error:' not in clippy
    assert re.findall(r'`risen-formats` \(lib\) generated (\d+) warnings', clippy) == ['27']
    assert '(example "collider_adaptation_survey") generated' not in clippy
    result = dict(reports=reports, native_sites=50, code_spans=5, vtable_slots=3,
                  bit_identical_arithmetic_cases=38, files=3092, shapes=21387,
                  nonzero_authored_adaptation_modes=0, hypothetical_stored_box_preview_refusals=117,
                  partial_capsule_previews_without_live_readback=5981,
                  tests=dict(passed=348, ignored=1, including_geometry=8), clippy_library_warnings=27,
                  scope='Static collider/nested copying and live AABB/buffer dependencies; pure '
                  'SharedBase center/scale/max-extend probes plus explicit f32 arithmetic. All stock '
                  'adaptation modes are zero, so active adaptation is not a corpus/runtime result. '
                  'Capsule height needs supplied live getter state; 117 stored-box refusals are '
                  'unrepaired diagnostics. Native resource/cooking/setter execution and structural '
                  'policies remain unproven/unchanged. No game data writes.')
    (directory / 'verification.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
