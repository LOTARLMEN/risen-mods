"""Verify repeated template patch pins, immutable chain diagnostics and exact corpus inputs."""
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
    assert len(native['sites']) == 46 and len(native['vtables']) == 15 and len(native['footprints']) == 4
    assert survey['files'] == 3092
    assert survey['owners'] == {'layer': 50818, 'template': 5436}
    assert survey['endings'] == {'layer/direct': 49459, 'layer/missing': 91,
                                 'layer/no_creator': 1268, 'template/direct': 5436}
    assert survey['lengths'] == {'layer/0': 1268, 'layer/1': 49550, 'template/0': 5347, 'template/1': 89}
    assert survey['edge_metadata'] == {'layer/00000000': 49550, 'template/00000000': 89}
    assert survey['direct_roles'] == {'layer/nonroot': 49459, 'template/nonroot': 2756, 'template/root': 2680}
    assert len(survey['referenced_templates']) == 89
    for location, chain in survey['referenced_templates'].items():
        assert len(chain['links']) == 1 and chain['owner']['key']['namespace'] == 'Template', location
        link = chain['links'][0]
        assert link['extra'] == 0 and link['target']['namespace'] == 'Template', location
        assert chain['end']['Direct']['key'] == link['target'], location
    tests = (directory / 'tests.txt').read_text(encoding='utf-8-sig')
    assert re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;', tests) == [
        ('152', '0', '1'), ('10', '0', '0'), ('8', '0', '0'), ('174', '0', '0')]
    for name in ('template_chains_keep_order_metadata_and_template_namespace',
                 'creator_chain_supports_both_wire_forms_and_absent_creators_without_repair',
                 'template_chains_are_iterative_and_keep_snapshot_results_after_source_changes',
                 'template_chains_report_missing_ambiguous_and_cycles_with_closing_edges'):
        assert f'{name} ... ok' in tests, name
    clippy = (directory / 'clippy.txt').read_text(encoding='utf-8-sig')
    assert 'Finished `dev`' in clippy and 'error:' not in clippy
    assert re.findall(r'`risen-formats` \(lib\) generated (\d+) warnings', clippy) == ['27']
    assert '(example "template_chain_survey") generated' not in clippy
    result = dict(reports=reports, native_sites=46, vtable_slots=15, code_spans=4,
                  files=3092, serialized_chain_owners=56254, referenced_template_chains=89,
                  missing_layer_creator_targets=91, tests=dict(passed=344, ignored=1, including_geometry=8),
                  clippy_library_warnings=27,
                  scope='Static template transfer/overlay/copy/boundary dispatch and read-only serialized '
                  'chain diagnostics. All 89 stock aliases are one hop; multihop/cycles/ambiguity and '
                  '1024-node traversal are fixtures. Native loading, late overlays, class-specific clone/'
                  'CopyFrom/resource/cooking effects, constructed bounds and structural/save policies '
                  'remain unproven and unchanged. No Engine execution or input repair.')
    (directory / 'verification.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
