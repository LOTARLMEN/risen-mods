"""Validate the repeated strict authored navigation boundary callback checkpoint."""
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
        data = (directory/f'{name}.json').read_bytes()
        assert data == (directory/f'{name}-repeat.json').read_bytes(), name
        decoded[name] = json.loads(data.decode('utf-8-sig'))
        reports[name] = dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())
    native, survey = decoded['native'], decoded['survey']
    assert len(native['sites']) == 27 and len(native['vtables']) == 5
    assert len(native['cases']) == 12 and native['cases'] == survey['cases']
    expected = {'gCNavOffset_PS': 1359, 'gCNavPath_PS': 1209, 'gCNavZone_PS': 1117,
                'gCNegZone_PS': 116, 'gCPrefPath_PS': 81}
    assert survey['files'] == 3092 and survey['accepted'] == expected
    assert len(survey['owners']) == 10 and sum(survey['owners'].values()) == 3882
    assert len(survey['schema_frames']) == 6 and sum(survey['schema_frames'].values()) == 3882
    assert survey['schema_frames']['gCNavPath_PS/outer1/wire42'] == 18
    assert survey['schema_frames']['gCNavPath_PS/outer1/wire43'] == 1191
    for cls, count in expected.items():
        assert sum(n for key, n in survey['point_counts'].items() if key.startswith(cls+'/')) == count
    assert survey['stored_comparison'] == {
        'gCNavOffset_PS/different_other_sources_or_authored_state': 1219, 'gCNavOffset_PS/same_bits': 35,
        'gCNavPath_PS/same_bits': 1205,
        'gCNavZone_PS/different_other_sources_or_authored_state': 12, 'gCNavZone_PS/same_bits': 1103,
        'gCNegZone_PS/different_other_sources_or_authored_state': 1, 'gCNegZone_PS/same_bits': 114,
        'gCPrefPath_PS/same_bits': 80}
    assert survey['origin_only'] == {} and survey['errors'] == {}
    tests = (directory/'tests.txt').read_text(encoding='utf-8-sig')
    assert re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;', tests) == [
        ('152', '0', '1'), ('10', '0', '0'), ('139', '0', '0')]
    for name in ('nav_offset_uses_motion_positions_and_origin_ignoring_rotation_circle_and_directions',
                 'nav_zone_and_neg_zone_merge_points_without_radius_or_tolerance_expansion',
                 'nav_paths_merge_full_3d_radius_boxes_including_historical_frame_and_keep_raw_dates',
                 'nav_empty_and_signed_zero_geometry_keeps_native_origin_bits',
                 'nav_malformed_or_incomplete_geometry_cannot_be_masked_by_effect_origin',
                 'nav_boundary_inspection_does_not_enable_structural_navigation_peers'):
        assert f'{name} ... ok' in tests, name
    clippy = (directory/'clippy.txt').read_text(encoding='utf-8-sig')
    assert 'Finished `dev`' in clippy and 'error:' not in clippy
    assert re.findall(r'`risen-formats` \(lib\) generated (\d+) warnings', clippy) == ['27']
    assert '(example "navigation_boundary_survey") generated' not in clippy
    result = dict(reports=reports, tests=dict(passed=301, ignored=1), native_sites=27,
                  bit_identical_arithmetic_probes=12, files=3092, authored_callbacks=3882,
                  layer_stored_matches=2537, unrepaired_layer_differences=1232,
                  clippy_library_warnings=27,
                  scope='Strict authored navigation callback model only. Empty/signed-zero and '
                        'malformed geometries are fixtures. No native Game callbacks, XNAV loading, '
                        'polygon/path legality or runtime traversal proof. All five navigation '
                        'classes still refuse retained structural peers in changed visual plans.')
    (directory/'verification.json').write_text(json.dumps(result, indent=2)+'\n', encoding='utf-8')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
