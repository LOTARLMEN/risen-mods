"""Check the repeated offline Rev.2045 LOD header/transaction checkpoint."""
import argparse
from collections import Counter
import hashlib
import json
import math
from pathlib import Path
import re


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--evidence', type=Path, required=True)
    directory = parser.parse_args().evidence
    reports, decoded = {}, {}
    for name in ('native', 'names', 'survey'):
        data = (directory / f'{name}.json').read_bytes()
        assert data == (directory / f'{name}-repeat.json').read_bytes(), f'{name}: repeat differs'
        reports[name] = dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())
        decoded[name] = json.loads(data.decode('utf-8-sig'))
    native, names, survey = (decoded[key] for key in ('native', 'names', 'survey'))
    assert len(native['sites']) == 25
    assert native['module_sha256'] == {
        'Engine.dll': '89ff6dcc07053e876948b02faa3a098fc66b9443d7e0c7e5525ecaa7a7b07c76',
        'SharedBase.dll': 'd7b84c4e4e9d8df2e31f4601eb8f4af42ddcb88b9ad308c81de0b03157f20088'}
    assert names['module_sha256'] == {
        'SharedBase.dll': native['module_sha256']['SharedBase.dll'],
        'FFC.dll': '1d3ddd2420b271f560237816fa33687ae0288d845e1d15c0e2bdb4a85e1a98d5',
        'FileSystem2.dll': 'd0e4aad4c6f424e83c6dbe9e91a9f0f82ccd1f338a6a2e3606279ddf193f895a'}
    assert len(names['cases']) == 9
    for case in names['cases']:
        assert case['lod'] == case['stem'].endswith('L01')
    assert (survey['files'], survey['owners'], survey['resource_eligible_owners']) == (3092, 1819, 1819)
    assert survey['readonly'] == {}
    chains = survey['chains']
    assert len(chains) == 389 and sum(c['owners'] for c in chains.values()) == 1819
    assert Counter(len(c['sources']) for c in chains.values()) == {1: 47, 2: 335, 3: 7}
    assert sum(c['expands_primary'] for c in chains.values()) == 149
    assert sum(c['owners'] for c in chains.values() if c['expands_primary']) == 153
    for key, chain in chains.items():
        box, primary = chain['local_box'], chain['primary']
        assert len(box) == len(primary) == 6
        assert all(math.isfinite(v) for v in box + primary)
        assert all(box[i] <= primary[i] <= primary[i + 3] <= box[i + 3] for i in range(3))
        assert chain['expands_primary'] == (box != primary)
        assert chain['sources'][0].endswith('/' + key)
        assert len(set(chain['sources'])) == len(chain['sources'])
    assert survey['staged_restores'] == {'layer': 1}
    assert survey['staged_policy_refusals'] == {
        'bounds change with native collider AABB adaptation is unsupported': 2}
    assert survey['staged_selection_excluded'] == 6
    assert not (directory / 'stage/staged-layer.lrent').exists()
    assert not (directory / 'stage/staged-template.tple').exists()
    tests = (directory / 'tests.txt').read_text(encoding='utf-8-sig')
    assert re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;', tests) == [
        ('151', '0', '1'), ('10', '0', '0'), ('7', '0', '0'), ('118', '0', '0'), ('10', '0', '0')]
    for name in (
        'lod_chains_stop_at_first_gap_cap_at_four_and_keep_source_bytes',
        'lod_cache_file_disagreement_ambiguity_and_malformed_headers_refuse',
        'checked_lod_layer_and_template_saves_read_back_and_restore',
        'lod_final_save_rechecks_every_level_absence_cache_and_mounts_before_any_write',
        'checked_lod_guards_survive_unrelated_composition_and_ignore_fifth_file',
        'merged_lod_plans_validate_each_chain_with_one_source_game'):
        assert f'{name} ... ok' in tests, name
    clippy = (directory / 'clippy.txt').read_text(encoding='utf-8-sig')
    assert 'Finished `dev`' in clippy and 'error:' not in clippy
    assert re.findall(r'`risen-formats` \(lib\) generated (\d+) warnings', clippy) == ['27']
    assert '(example "mesh_lod_survey") generated' not in clippy
    result = dict(reports=reports, tests=dict(passed=296, failed=0, ignored=1),
        clippy_library_warnings=27, native_sites=25, native_path_cases=9,
        files=3092, resource_eligible_owners=1819, chains=389,
        expanded_chains=149, expanded_owners=153, fixture_atomic_late_refusals=30,
        staged_restores=survey['staged_restores'],
        scope='Offline L01 resource-boundary checkpoint. Resource eligibility is not owner edit '
              'eligibility. One stock layer staged cycle succeeds; stock templates retain the '
              'collider-adaptation refusal. Fixtures cover layer/template installed/staged '
              'transactions, first gap and four-level cap. No runtime/rendering claim; remaining '
              'custom handlers, owner scale context and last-source policy stay open.')
    (directory / 'verification.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
