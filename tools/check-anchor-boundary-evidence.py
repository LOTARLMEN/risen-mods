"""Validate repeated native and mounted Anchor seed diagnostics, tests and warning baseline."""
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
    assert len(native['sites']) == 23 and len(native['functions']) == 8
    assert native['slots'] == {'0x240': '0x7a66f0', '0x128': '0x7a67b0'}
    assert native['seed_bits'] == survey['seed_bits'] == [3281387520]*3+[1133903872]*3
    assert survey['files'] == 3092 and survey['owners'] == {'layer': 229, 'template': 9}
    assert survey['accepted'] == survey['approximate'] == survey['unknown_visual'] == 238
    assert survey['errors'] == {}
    assert survey['stored_comparison'] == {
        'contains_seed_with_other_or_runtime_state': 228, 'same_bits': 1}
    assert survey['peer_signatures'] == {'eCBillboard_PS+gCAnchor_PS': 4,
        'gCAIZone_PS+gCAnchor_PS+gCArena_PS+gCNavZone_PS': 3, 'gCAnchor_PS': 231}
    assert survey['authored_values']['MaxUsers/Integer(0)'] == 145
    assert sum(survey['authored_values'].values()) == 3*238
    tests = (directory/'tests.txt').read_text(encoding='utf-8-sig')
    assert re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;', tests) == [
        ('152', '0', '1'), ('10', '0', '0'), ('142', '0', '0')]
    for name in ('anchor_seed_is_partial_with_zero_users_in_both_layer_and_template',
                 'anchor_malformed_frames_do_not_supply_a_seed_or_hide_incompleteness',
                 'anchor_seed_expands_visual_union_without_becoming_complete',
                 'nav_boundary_inspection_does_not_enable_structural_navigation_peers'):
        assert f'{name} ... ok' in tests, name
    clippy = (directory/'clippy.txt').read_text(encoding='utf-8-sig')
    assert 'Finished `dev`' in clippy and 'error:' not in clippy
    assert re.findall(r'`risen-formats` \(lib\) generated (\d+) warnings', clippy) == ['27']
    assert '(example "anchor_boundary_survey") generated' not in clippy
    result = dict(reports=reports, native_sites=23, complete_native_functions=8,
                  bit_identical_native_seed=True, files=3092, anchors=238,
                  approximate=238, unrepaired_layer_supersets=228,
                  tests=dict(passed=304, ignored=1), clippy_library_warnings=27,
                  scope='Known Anchor seed diagnostics only, always incomplete. Exact source round trips '
                        'and re-read checks cover all mounted documents. No reconstructed Interaction '
                        'membership, native Game callback, structural policy expansion or runtime result.')
    (directory/'verification.json').write_text(json.dumps(result, indent=2)+'\n', encoding='utf-8')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
