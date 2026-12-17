"""Verify repeated copy-wrapper pins and isolated native callback observations."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--evidence', type=Path, required=True)
    directory = parser.parse_args().evidence
    raw = (directory / 'native.json').read_bytes()
    assert raw == (directory / 'native-repeat.json').read_bytes()
    report = json.loads(raw.decode('utf-8-sig'))
    assert len(report['sites']) == 37 and len(report['vtables']) == 18 and len(report['footprints']) == 7
    assert len(report['cases']) == 22
    assert Counter(c['operation'] for c in report['cases']) == {
        'object_copy': 8, 'base_stub_copy': 2, 'object_clone': 2, 'object_clone_failure': 2,
        'accessor_clone': 2, 'empty_accessor_clone': 3, 'accessor_rebind': 2, 'empty_accessor_rebind': 1,
    }
    for case in report['cases']:
        operation = case['operation']
        if operation == 'object_copy':
            expected = [] if case['type_flags'] else ([2, 3, 4] if case['patch_only'] else list(range(6)))
            assert case['properties'] == expected and case['result'] == 1
            assert case['values'] == [10+i if i in expected else 0 for i in range(6)]
            assert case['events'][-1] == ['patch' if case['patch_only'] else 'full', 'destination', 'source']
        elif operation == 'object_clone':
            assert case['result'] == ('destination' if case['type_flags'] == 0 else None)
        elif operation == 'accessor_clone':
            assert case['callback_return'] is False
            assert case['properties'] == ([] if case['type_flags'] else list(range(6)))
            assert case['events'][0] == ['factory']
            assert case['events'][-1] == ['release', 'destination']
        elif operation == 'accessor_rebind':
            assert case['events'] == [['addref', 'source'], ['release', 'source' if case['self_copy'] else 'old']]
        elif operation == 'empty_accessor_rebind':
            assert case['events'] == [['release', 'old']]
    result = dict(reports={'native': dict(bytes=len(raw), sha256=hashlib.sha256(raw).hexdigest())},
                  native_sites=37, vtable_slots=18, code_spans=7, isolated_native_cases=22,
                  scope='Static generic copying and synthetic SharedBase protocol only. '
                  'No Rust format/schema/writer or structural policy changes; no corpus round trip '
                  'or runtime result claimed. Engine and real class factories/callbacks/setters '
                  'were not executed. Existing collider full-copy append observations do not '
                  'describe the patch-only class callback. Individual descriptor side effects, '
                  'construction, loading, resource/adaptation state and composed-save rules remain open.')
    (directory / 'verification.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
