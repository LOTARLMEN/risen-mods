"""Check cached FreePoint and NavOffset results against native code and both XNAV archives."""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import runpy
import struct


HERE = Path(__file__).resolve().parent
SPANS = {
    'Game.dll': (
        (0x90ae07, 0x90af46, 'e27c60a8efcc0552021e20f91add5d13ac6eff8671c9b9c850da9fb4b5679a5f'),
        (0x90af8a, 0x90b097, '709d896bf1114bbeddb89cf12a892b23f1764753fbe2938b8d373c167c35c64b'),
        (0x90cf33, 0x90d025, '5546cfb31310905e20dfdcd96b0b0587b5614455d4d69d74c4f248533f18630f'),
        (0x90d072, 0x90d155, '659b9040f9db60fb42648cb4e7dab7aa1f955e2e8c4a9d464ab2e9d01e481006'),
        (0x4bbdf0, 0x4bbe3a, '04a6e96517915d06fccd289b2087fb38596ef97874367e16849654b79967e764'),
        (0x4aeef0, 0x4aef3a, 'db9bcfc06e768ae5231d196f3423bb64c1d45a46cd124a19a306038b9dfff22c'),
        (0x91da51, 0x91dbc3, 'c375ae7e822fdda1daae5a89000fa01fe05e9928eb2202cbdd04d53c1d335467'),
    ),
    'Engine.dll': (
        (0x6b32f0, 0x6b339c, '00dc70e1431353b174bd935d5ef794a0eb2eb9b130fa2fe19496b06c964dbd8f'),
        (0x6b33b0, 0x6b3482, 'bc2e4ea25936360b534941d03b524392e5c1fc61bc7725c82d7884b24c994426'),
    ),
}
EXPECTED = {
    'Testlevel': (4839, {'0': 52, '12': 1, '15': 3}, {'0': 90, '16': 5}),
    'World': (365745, {'0': 1067, '12': 6, '14': 33}, {'0': 1066, '16': 86}),
}
EXPECTED_CHANGES = {
    'Testlevel': ({'0 -> 15': 3}, {'16 -> 0': 26}),
    'World': ({'0 -> 14': 32, '12 -> 0': 7, '12 -> 14': 1}, {'0 -> 16': 2, '16 -> 0': 101}),
}


def inspect_archive(data, remaining_after_interactions):
    assert data.startswith(b'GENOMFLE')
    body_end, = struct.unpack_from('<I', data, 10)
    offset = body_end

    def take(fmt):
        nonlocal offset
        values = struct.unpack_from('<' + fmt, data, offset)
        offset += struct.calcsize('<' + fmt)
        return values

    magic, version, string_count = take('IBI')
    assert (magic, version) == (0xdeadbeef, 1)
    strings = []
    for _ in range(string_count):
        length, = take('H')
        strings.append(take(f'{length}s')[0])
    assert offset == len(data)

    offset = start = body_end - remaining_after_interactions

    def records(expected_class):
        marker, count = take('Bi')
        assert marker == 1 and 0 <= count <= (body_end - offset) // 32
        ids = set()
        results = Counter()
        for _ in range(count):
            version, present, class_index = take('HBH')
            assert (version, present) == (1, 1) and strings[class_index] == expected_class
            version, present, guid, _extra, result = take('HB16sII')
            assert (version, present) == (1, 1)
            ids.add(guid)
            results[str(result)] += 1
        return dict(rows=count, distinct_ids=len(ids), cached_results=results)

    free_points = records(b'gCAIHelper_FreePoint_PS')
    nav_offsets = records(b'gCNavOffset_PS')
    return dict(inspected_bytes_after_interaction_bindings=offset - start,
                remaining_graph_bytes=body_end - offset,
                free_points=free_points, nav_offsets=nav_offsets)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--evidence', type=Path, required=True)
    args = parser.parse_args()
    folder = args.evidence
    raw = (folder / 'owners-helper-test-results.json').read_bytes()
    assert raw == (folder / 'owners-helper-test-results-repeat.json').read_bytes()
    report = json.loads(raw)
    assert report['files'] == 3092 and report['reference_gaps'] == report['registry_gaps'] == 0
    runpy.run_path(str(HERE / 'check-navigation-grid.py'))['check_caches'](report)
    check_paths = runpy.run_path(str(HERE / 'check-navigation-path-topology.py'))['inspect_archive']
    interaction_check = runpy.run_path(str(HERE / 'check-navigation-interaction-bindings.py'))
    worlds = {}
    for cache in report['caches']:
        world = cache['path'].rsplit('_', 1)[1].removesuffix('.xnav')
        data = (folder / f'{world}.xnav').read_bytes()
        path_tail = check_paths(data, cache)['remaining_graph_bytes']
        interaction_tail = interaction_check['inspect_archive'](data, path_tail)['remaining_graph_bytes']
        assert interaction_tail == cache['interaction_bindings']['remaining_graph_bytes']
        summary = inspect_archive(data, interaction_tail)
        results = cache['helper_test_results']
        tail, free_points, nav_offsets = EXPECTED[world]
        assert summary['remaining_graph_bytes'] == tail
        for key in ('inspected_bytes_after_interaction_bindings', 'remaining_graph_bytes'):
            assert results[key] == summary[key]
        expected_results = zip(('free_points', 'nav_offsets'), (free_points, nav_offsets),
                               EXPECTED_CHANGES[world])
        for key, expected, changes in expected_results:
            observed = results[key]
            assert all(observed[k] == v for k, v in summary[key].items())
            assert observed['cached_results'] == expected
            rows = sum(expected.values())
            assert summary[key]['rows'] == summary[key]['distinct_ids'] == rows
            assert observed['owner_resolutions'] == {'selected world owner': rows}
            assert not observed['selected_owners_outside_cache']
            authored = Counter(expected)
            for transition, count in changes.items():
                source, target = transition.split(' -> ')
                authored[source] += count
                authored[target] -= count
            assert observed['authored_results'] == +authored
            assert observed['result_changes'] == changes
            assert len(observed['changed_owners']) == sum(changes.values())
        worlds[world] = dict(sha256=hashlib.sha256(data).hexdigest(), **results)
    assert worlds.keys() == EXPECTED.keys()
    result = dict(spans=interaction_check['check_native'](args.game, SPANS),
                  report_sha256=hashlib.sha256(raw).hexdigest(), caches=worlds)
    (folder / 'verification.json').write_text(json.dumps(result, indent=2, sort_keys=True) + '\n', encoding='utf-8')
    print('Verified 1162 FreePoint and 1247 NavOffset test-result records across both XNAV caches')


if __name__ == '__main__':
    main()
