"""Validate the repeated Particle/SpeedTree native and mounted boundary review checkpoint."""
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
        data = (directory/f'{name}.json').read_bytes()
        assert data == (directory/f'{name}-repeat.json').read_bytes(), name
        decoded[name] = json.loads(data.decode('utf-8-sig'))
        reports[name] = dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())
    native, survey = decoded['native'], decoded['survey']
    assert len(native['sites']) == 37 and len(native['functions']) == 12 and len(native['vtables']) == 3
    assert native['fresh_noninstanced_empty_particle_bits'] == [0]*6
    assert survey['files'] == 3092 and survey['owners'] == {
        'eCParticle_PS/layer':3346, 'eCParticle_PS/template':798,
        'eCSpeedTreeBBMesh_PS/layer':1, 'eCSpeedTree_PS/layer':5674, 'eCSpeedTree_PS/template':39}
    assert survey['particles_instanced'] == {
        'eCParticle_PS/outer2/wire2/Bool(false)':1,
        'eCParticle_PS/outer3/wire3/Bool(false)':4136, 'eCParticle_PS/outer3/wire3/Bool(true)':7}
    assert survey['tree_cache_entries'] == survey['tree_resources'] == survey['matching_cache_headers'] == 41
    assert len(survey['tree_headers']) == 41 and len(survey['resources']) == 39
    assert sum(survey['resources'].values()) == 5713
    assert survey['layouts_accepted'] == {'eCParticle_PS':4143, 'eCSpeedTree_PS':5713}
    assert survey['layouts_refused'] == {
        'eCParticle_PS/outer2/wire2/[ClassDataParse("eCParticle_PS", "need 45 bytes, 38 left")]':1}
    assert survey['partial_diagnostics'] == {'eCParticle_PS':4144, 'eCSpeedTree_PS':5713}
    assert survey['typed_noops'] == {'eCParticle_PS':393285, 'eCSpeedTreeBBMesh_PS':2, 'eCSpeedTree_PS':31509}
    assert survey['tree_stored_comparison'] == {
        'different_other_sources_or_authored_state':1058, 'same_bits':4616}
    assert sum(survey['schemas'].values()) == sum(survey['payloads'].values()) == 9858
    tests = (directory/'tests.txt').read_text(encoding='utf-8-sig')
    assert re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;', tests) == [
        ('152','0','1'), ('10','0','0'), ('147','0','0')]
    for name in ('tree_headers_and_caches_preserve_boxes_and_reject_malformed_frames',
                 'tree_header_diagnostics_remain_partial_in_layers_and_templates',
                 'tree_malformed_paths_frames_and_values_do_not_supply_header_contributions',
                 'particle_curves_keep_legacy_blobs_and_refuse_inconsistent_byte_counts',
                 'runtime_particle_and_tree_peers_still_refuse_structural_visual_edits',
                 'only_the_exact_reviewed_stock_particle_short_tail_is_reference_complete'):
        assert f'{name} ... ok' in tests, name
    clippy = (directory/'clippy.txt').read_text(encoding='utf-8-sig')
    assert 'Finished `dev`' in clippy and 'error:' not in clippy
    assert re.findall(r'`risen-formats` \(lib\) generated (\d+) warnings', clippy) == ['27']
    assert '(example "runtime_boundary_survey") generated' not in clippy
    result = dict(reports=reports, native_sites=37, full_native_function_ranges=12,
                  files=3092, tree_resources_matching_cache=41, tree_sets=5713, particle_sets=4144,
                  typed_noops=424796, partial_diagnostics=9857, retained_short_tail_refusal=1,
                  tree_stored_matches=4616, unrepaired_tree_differences=1058,
                  tests=dict(passed=309, ignored=1), clippy_library_warnings=27,
                  scope='Read-only tree header diagnostics and Particle native state dependencies. '
                        'Curve byte-count/legacy parser fix preserves source bytes and retains the '
                        'exact stock truncated-tail copying refusal. All general runtime bounds stay '
                        'incomplete. No structural class expansion, game write or runtime result.')
    (directory/'verification.json').write_text(json.dumps(result, indent=2)+'\n', encoding='utf-8')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
