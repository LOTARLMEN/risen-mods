"""Validate repeated collision header/catalogue/cooked observations and native dependency pins."""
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
        decoded[name] = json.loads(data.decode('utf-8-sig'))
        reports[name] = dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())
    n, s = decoded['native'], decoded['survey']
    assert len(n['sites']) == 44 and len(n['footprints']) == 5
    assert s['files'] == 3092 and s['resources'] == s['catalogue_entries'] == 641
    assert s['shapes'] == 21387 and s['mesh_requests'] == 4591
    assert s['catalogue_comparison'] == {'same_bits': 641}
    assert s['headers'] == {'IsConvex/false': 639, 'IsConvex/true': 2,
        'aggregate/invalid_or_nonfinite': 637, 'aggregate/valid': 4,
        'sub_count/0': 85, 'sub_count/1': 302, 'sub_count/2': 175, 'sub_count/3': 23,
        'sub_count/4': 37, 'sub_count/5': 18, 'sub_count/6': 1}
    assert s['indexed_vs_cooked'] == {'absent': 128, 'different': 261,
        'invalid_or_nonfinite': 586, 'same_bits': 118}
    assert s['requests'] == {'resolved_cooked_kind_index': 4590,
        'unresolved/obj_dec_crate_01._xcom: not found under data/common/physics': 1}
    assert s['request_indexed_validity'] == {'absent': 3474, 'invalid_or_nonfinite': 660, 'valid': 456}
    assert len(s['catalogue_keys']) == len(set(s['catalogue_keys'])) == len(s['observations']) == 641
    meshes = 0
    for path, row in s['observations'].items():
        assert row['catalogue_key'] in s['catalogue_keys']
        assert path.rsplit('/', 1)[1].lower() == row['catalogue_key'] + '._xcom'
        assert row['inline'] == row['catalogue']
        meshes += len(row['meshes'])
    assert meshes == 1093
    tests = (directory / 'tests.txt').read_text(encoding='utf-8-sig')
    assert re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;', tests) == [
        ('152', '0', '1'), ('10', '0', '0'), ('8', '0', '0'), ('181', '0', '0'), ('5', '0', '0')]
    for name in ('collision_resource_headers_keep_indexed_boxes_separate_from_aggregate_and_payload',
                 'collision_resource_header_preserves_invalid_and_nonfinite_raw_box_bits',
                 'collision_resource_header_refuses_malformed_late_fields_frames_and_cache_ambiguity'):
        assert f'{name} ... ok' in tests, name
    clippy = (directory / 'clippy.txt').read_text(encoding='utf-8-sig')
    assert 'Finished `dev`' in clippy and 'error:' not in clippy
    assert re.findall(r'`risen-formats` \(lib\) generated (\d+) warnings', clippy) == ['27']
    assert '(example "collider_resource_survey") generated' not in clippy
    result = dict(reports=reports, native_sites=44, code_spans=5, documents=3092,
                  unchanged_resources=641, matched_inline_catalogue_headers=641, cooked_meshes=1093,
                  indexed_header_vs_cooked=s['indexed_vs_cooked'], mesh_shape_requests=4591,
                  unresolved_shape_resources=1, tests=dict(passed=356, ignored=1, including_geometry=8, including_xcom=5),
                  clippy_library_warnings=27,
                  scope='Strict read-only CM00 header inspection with preserved invalid/nonfinite raw '
                  'box bits; exact document/catalogue round trips and reread resource baselines. '
                  'Extensionless catalogue comparison keys remain explicit. Indexed/cooked differences '
                  'and missing resource stay unrepaired. Native factory/load/shape/cooking and '
                  'generation/SaveAs fallback are not executed; no structural policy expansion.')
    (directory / 'verification.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
