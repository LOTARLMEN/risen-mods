"""Verify repeated concrete-copy pins and isolated binding/notification traces."""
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
    assert (len(report['sites']), len(report['vtables']), len(report['footprints'])) == (152, 70, 83)
    assert len({(s['module'], s['rva']) for s in report['sites']}) == 152
    root = Path(__file__).resolve().parents[1]
    for path, digest in report['tool_sha256'].items():
        assert hashlib.sha256((root/path).read_bytes()).hexdigest() == digest, path
    assert len(report['setters']) == 14 and len(report['factories']) == 3
    assert {cls: len(c['fields']) for cls, c in report['classes'].items()} == {
        'eCCollisionShape_PS': 8, 'eCCollisionShape': 15, 'eCRigidBody_PS': 13, 'eCRigidBodyBase_PS': 1}
    assert {cls: [f['name'] for f in c['fields'] if f['flags'] & 2] for cls, c in report['classes'].items()} == {
        'eCCollisionShape_PS': ['Group', 'Range'], 'eCCollisionShape': [],
        'eCRigidBody_PS': [], 'eCRigidBodyBase_PS': []}
    assert report['body_raw_default_projection']['bytes'] == (
        '4100' + '00'*27 + ('00'*24 + '0000803f')*2 + '00')
    assert len(bytes.fromhex(report['body_raw_default_projection']['bytes'])) == 86
    assert Counter(c['operation'] for c in report['cases']) == {
        'bind': 8, 'notify': 4, 'base_post_stub': 1, 'base_notify_stubs': 1, 'physical_descriptor_fixture': 8}
    for case in report['cases']:
        if case['operation'] == 'bind':
            assert case['result'] == 1
            assert case['events'] == [['bind', f'field{i}'] for i in range(4)] + [['create'], ['post']]
        elif case['operation'] == 'notify':
            assert case['events'] == [['enter', 'Group', case['flag']], ['exit', 'Group', case['flag']]]
        elif case['operation'] == 'physical_descriptor_fixture':
            expected = [f['name'] for f in report['classes'][case['class_name']]['fields']]
            if case['class_name'] == 'eCRigidBody_PS':
                expected += ['PhysicsEnabled']
            if case['patch_only']:
                expected = ['Group', 'Range'] if case['class_name'] == 'eCCollisionShape_PS' else []
            assert case['copied'] == expected and case['result'] == 1 and case['retained_unrelated_bytes']
            assert case['events'] == [e for name in expected for e in (
                ['copy', name], ['enter', name, False], ['exit', name, False])]
    result = dict(reports={'native': dict(bytes=len(raw), sha256=hashlib.sha256(raw).hexdigest())},
                  native_sites=152, vtable_slots=70, code_spans=83, registered_fields=37,
                  notifying_setters=14, factories=3, isolated_sharedbase_cases=22,
                  body_raw_projection_bytes=86,
                  scope='Static descriptor/factory/notification evidence and synthetic SharedBase '
                  'protocol traces only. Collider patchable fields are Group and Range; their '
                  'notifications can affect native physics. Factory/raw-body projection is not '
                  'native allocation/readback, complete instance/creator reconstruction or repair. '
                  'No Engine execution, Rust schema/writer or structural/save policy changes; '
                  'no new corpus or in-game result claimed.')
    (directory / 'verification.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
