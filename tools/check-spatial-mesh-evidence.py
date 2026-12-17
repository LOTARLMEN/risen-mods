"""Validate repeated spatial mesh dependencies, native validity and preservation checks."""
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
    assert len(native['sites']) == 40 and len(native['code_footprints']) == 7 and len(native['vtables']) == 2
    assert native['native_stored_box_validity'] == dict(tested=380, valid=380, invalid=[])
    assert survey['files'] == 3092 and survey['errors'] == {}
    assert survey['owners'] == {'eCOccluder_PS/layer': 39, 'eCPortalRoom_PS/layer': 341}
    assert survey['schemas'] == {'eCOccluder_PS/v3': 39, 'eCPortalRoom_PS/v3': 9, 'eCPortalRoom_PS/v4': 332}
    assert survey['dependencies'] == {'eCOccluder_PS/inline_present': 39,
        'eCPortalRoom_PS/inline_missing': 332, 'eCPortalRoom_PS/inline_present': 9}
    assert survey['mesh_comparison'] == survey['cache_comparison'] == {
        'eCOccluder_PS/same_bits': 39, 'eCPortalRoom_PS/missing': 332, 'eCPortalRoom_PS/same_bits': 9}
    assert survey['partial'] == {'eCOccluder_PS': 39, 'eCPortalRoom_PS': 341}
    assert survey['typed_noops'] == 739 and survey['cache_entries'] == 1670
    assert survey['resource_files'] == 48 and len(survey['names']) == len(survey['observations']) == 380
    missing = matching = 0
    for row in survey['observations'].values():
        if row['inline_bits'] is None:
            assert row['cache_bits'] is None and row['resource'] is None
            missing += 1
        else:
            assert row['inline_bits'] == row['cache_bits'] == row['stored_bits']
            assert row['resource'] is not None
            matching += 1
    assert (missing, matching) == (332, 48)
    tests = (directory / 'tests.txt').read_text(encoding='utf-8-sig')
    assert re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;', tests) == [
        ('152', '0', '1'), ('10', '0', '0'), ('8', '0', '0'), ('167', '0', '0')]
    for name in ('spatial_mesh_frames_preserve_historical_fields_and_keep_candidate_boxes_separate',
                 'spatial_mesh_dependency_refuses_unreviewed_frames_names_and_outer_payload_mismatches',
                 'spatial_mesh_header_checks_the_whole_property_list_and_unique_finite_boundary',
                 'spatial_mesh_diagnostics_do_not_enable_retained_peer_structural_edits'):
        assert f'{name} ... ok' in tests, name
    clippy = (directory / 'clippy.txt').read_text(encoding='utf-8-sig')
    assert 'Finished `dev`' in clippy and 'error:' not in clippy
    assert re.findall(r'`risen-formats` \(lib\) generated (\d+) warnings', clippy) == ['27']
    assert '(example "spatial_mesh_survey") generated' not in clippy
    result = dict(reports=reports, native_sites=40, native_code_footprints=7, vtables=2,
                  native_stored_boxes_valid=380, files=3092, sets=380, exact_typed_noops=739,
                  matched_inline_cache_and_stored_boxes=48, absent_inline_and_cache_dependencies=332,
                  tests=dict(passed=337, ignored=1, including_geometry=8), clippy_library_warnings=27,
                  scope='Authored dependency inspection, separate stored/file/cache header observations '
                        'and isolated SharedBase validity only. Missing inline/cache names do not '
                        'prove native loading failure. All contributions remain approximate; BSP/'
                        'portal/shape rebuilding, owner lifecycle, structural policies and live behavior '
                        'remain unresolved. No source repair, game writes or Engine execution.')
    (directory / 'verification.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print(json.dumps(result, indent=2))


if __name__ == '__main__': main()
