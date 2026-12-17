"""Validate the repeated read-only weather and cached spatial-boundary checkpoint."""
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
    assert len(native['sites']) == 44 and len(native['vtables']) == 3
    assert len(native['cases']) == 12 and native['cases'] == survey['cases']
    assert survey['files'] == 3092
    assert survey['owners'] == {'eCOccluder_PS/layer': 39, 'eCPortalRoom_PS/layer': 341,
                                'eCWeatherZone_PS/layer': 86, 'eCWeatherZone_PS/template': 2}
    assert len(survey['layouts']) == 4 and sum(survey['layouts'].values()) == 468
    assert survey['weather'] == {'shape0/exact_authored': 2, 'shape2/exact_authored': 5,
                                  'shape3/exact_authored': 81}
    assert survey['shape_payload_versions'] == {'201': 88}
    assert survey['cached'] == {'eCOccluder_PS/v3/approximate': 39,
                                'eCPortalRoom_PS/v3/approximate': 9, 'eCPortalRoom_PS/v4/approximate': 332}
    assert survey['stored_comparison'] == {'eCOccluder_PS/same_bits': 39,
        'eCPortalRoom_PS/different_other_sources_or_authored_state': 124,
        'eCPortalRoom_PS/same_bits': 217, 'eCWeatherZone_PS/same_bits': 86}
    assert survey['mesh_names'] == {'eCOccluder_PS/nonempty': 39, 'eCPortalRoom_PS/nonempty': 341}
    assert survey['errors'] == {}
    tests = (directory / 'tests.txt').read_text(encoding='utf-8-sig')
    assert re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;', tests) == [
        ('152', '0', '1'), ('10', '0', '0'), ('133', '0', '0')]
    for name in ('weather_all_four_native_shapes_use_outer_dimensions_and_huge_2d_height',
                 'weather_invalid_consumed_fields_and_unknown_shapes_stay_incomplete_beside_effect',
                 'weather_zero_subtraction_retains_native_positive_zero_and_only_used_fields_are_required',
                 'spatial_cached_boxes_remain_approximate_and_survive_layer_template_readback',
                 'spatial_cache_refuses_ignored_legacy_boxes_truncated_nested_data_and_bad_extents',
                 'spatial_cache_validates_nested_bsp_and_arrays_without_rewriting_opaque_numbers'):
        assert f'{name} ... ok' in tests, name
    clippy = (directory / 'clippy.txt').read_text(encoding='utf-8-sig')
    assert 'Finished `dev`' in clippy and 'error:' not in clippy
    assert re.findall(r'`risen-formats` \(lib\) generated (\d+) warnings', clippy) == ['27']
    assert '(example "spatial_boundary_survey") generated' not in clippy
    result = dict(reports=reports, tests=dict(passed=295, ignored=1), native_sites=44,
                  bit_identical_weather_probes=12, files=3092, weather_owners=88,
                  stored_cache_diagnostics=380, unrepaired_room_differences=124,
                  stock_2d_rectangles=0, clippy_library_warnings=27,
                  scope='Canonical version 201 weather Shape, selected finite consumed properties '
                        'and raw payload v1. Four branches are fixture/native arithmetic evidence; '
                        'stock has no 2D rectangle. All portal/occluder boxes stay approximate due '
                        'to mesh rebuilding. No structural expansion, game writes or runtime claim.')
    (directory / 'verification.json').write_text(json.dumps(result, indent=2)+'\n', encoding='utf-8')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
