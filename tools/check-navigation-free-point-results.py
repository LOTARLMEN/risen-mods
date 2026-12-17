"""Verify FreePoint test results and same-owner Interaction bindings in Rev.2045."""

import argparse
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import runpy
import struct


HERE = Path(__file__).resolve().parent
CLASS = 'gCAIHelper_FreePoint_PS'
SPANS = {
    'Game.dll': (
        (0x7a52b0, 0x7a5342, '3a2aeb9d8158c8541e87504ccf947cc6771e8e1ad6da39b622259987e9d622bd'),
        (0x9004a0, 0x900512, 'b9e55f6220e72bb174f2f5116b50ca816bb52623a7e8bb740bf0a7c6ddcd3020'),
        (0x900520, 0x90059d, '3a10a00719b2059e92344bc582b0a5c9abca0f682b314587db2cc90305439313'),
        (0x91d9a0, 0x91dbfb, '98a3a33aacef7425ece6ab4de063850782ce3270ad14ace2c35cfd7cbba5ed8a'),
        (0x902bf2, 0x902d15, 'e16acad99dc1b84a9faa7243609d33493d74b5cd62226443ffbc663c26a410f1'),
        (0x811d03, 0x811db2, '9102559f2cace8a9219978afbce20422e6ca1ffa4343d05329f293596cd08df1'),
        (0x9023c0, 0x90250f, 'ea8f00d730a91e5054bcc58d39e7cb45fa974da136dd53c7e7730402793f3d94'),
        (0x90f860, 0x90fb5f, 'f783ea69756a5fd05a1f7e1c5db00a22f91cab16faaa76f38806d3a04ddbd148'),
        (0x910e47, 0x910e61, 'fc2585a36348afc9434d867160b3db78c01a772a5cac290fbd642873a504f7b8'),
        (0x90cf33, 0x90d025, '5546cfb31310905e20dfdcd96b0b0587b5614455d4d69d74c4f248533f18630f'),
        (0x90ae07, 0x90af46, 'e27c60a8efcc0552021e20f91add5d13ac6eff8671c9b9c850da9fb4b5679a5f'),
        (0x4bbdf0, 0x4bbe3a, '04a6e96517915d06fccd289b2087fb38596ef97874367e16849654b79967e764'),
    ),
}


def cache_bindings(data, path_tail):
    end, = struct.unpack_from('<I', data, 10)
    offset = end

    def take(fmt):
        nonlocal offset
        values = struct.unpack_from('<' + fmt, data, offset)
        offset += struct.calcsize('<' + fmt)
        return values

    def proxy():
        version, present = take('HB')
        assert version == 1 and present in (0, 1)
        cls = strings[take('H')[0]] if present else None
        version, present = take('HB')
        assert version == 1 and present in (0, 1)
        return cls, take('16sI') if present else None

    magic, version, count = take('IBI')
    assert (magic, version) == (0xdeadbeef, 1)
    strings = []
    for _ in range(count):
        length, = take('H')
        strings.append(take(f'{length}s')[0].decode('latin-1'))
    assert offset == len(data)

    offset = end - path_tail
    marker, count = take('Bi')
    assert marker == 1 and 0 <= count <= (end - offset) // 12
    areas = {}
    rows = Counter()
    for _ in range(count):
        cls, owner = proxy()
        area_class, area = proxy()
        if owner is not None:
            assert cls == 'gCInteraction_PS'
            rows[owner] += 1
            areas[owner] = 'empty area' if area is None else {
                'gCNavPath_PS': 'path', 'gCNavZone_PS': 'zone',
            }[area_class]

    marker, count = take('Bi')
    assert marker == 1 and 0 <= count <= (end - offset) // 32
    points = set()
    results = defaultdict(Counter)
    for _ in range(count):
        cls, owner = proxy()
        result, = take('I')
        assert cls == CLASS and owner is not None and owner not in points
        points.add(owner)
        results[str(result)][areas.get(owner, 'no cached Interaction')] += 1
    return dict(result_and_area=results, interaction_rows=sum(rows[point] for point in points))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--evidence', type=Path, required=True)
    args = parser.parse_args()
    folder = args.evidence
    raw = (folder / 'owners-1.json').read_bytes()
    assert raw == (folder / 'owners-2.json').read_bytes()
    report = json.loads(raw)
    assert report['files'] == 3092 and report['reference_gaps'] == report['registry_gaps'] == 0
    free_points = report['free_points']
    kinds = {kind: sum(counts.values()) for kind, counts in free_points['authored_results'].items()}
    assert kinds == report['classes'][CLASS]['kinds'] == {'layer': 1163, 'template': 35}
    expected_refusals = {
        f'{kind}/{peer}/{change}'
        for kind in kinds
        for peer in ('Interaction', 'no Interaction')
        for change in ('replace result', 'remove set')
    } | {f'{kind}/Interaction/add set' for kind in kinds}
    assert set(free_points['refusals']) == expected_refusals
    assert all(sample.endswith(f'{CLASS}: structural dependency policy not reviewed')
               for sample in free_points['refusals'].values())

    read_paths = runpy.run_path(str(HERE / 'check-navigation-path-topology.py'))['inspect_archive']
    helpers = runpy.run_path(str(HERE / 'check-navigation-helper-test-results.py'))
    worlds = {}
    for cache in report['caches']:
        path = cache['path']
        world = path.rsplit('_', 1)[1].removesuffix('.xnav')
        data = (folder / f'{world}.xnav').read_bytes()
        path_tail = read_paths(data, cache)['remaining_graph_bytes']
        stored = free_points['caches'][path]
        common = cache['helper_test_results']['free_points']
        assert common['result_changes'] == stored['result_changes'] == helpers['EXPECTED_CHANGES'][world][0]
        assert common['owner_resolutions'] == {'selected world owner': common['rows']}
        assert not common['selected_owners_outside_cache']
        assert {code: sum(areas.values()) for code, areas in stored['result_and_area'].items()} == (
            common['cached_results']
        )
        independent = cache_bindings(data, path_tail)
        assert independent['interaction_rows'] == stored['interaction_rows']
        for code, areas in stored['result_and_area'].items():
            collapsed = Counter(areas)
            without_rows = collapsed.pop('no Interaction', 0) + collapsed.pop('Interaction has no rows', 0)
            if without_rows:
                collapsed['no cached Interaction'] = without_rows
            assert collapsed == independent['result_and_area'][code], (world, code)
        worlds[world] = dict(sha256=hashlib.sha256(data).hexdigest(), **stored)
    assert worlds.keys() == {'Testlevel', 'World'}

    check_native = runpy.run_path(str(HERE / 'check-navigation-interaction-bindings.py'))['check_native']
    result = dict(native=check_native(args.game, SPANS), archives=worlds,
                  report_sha256=hashlib.sha256(raw).hexdigest(), refusals=free_points['refusals'])
    (folder / 'verification.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print(f'FreePoint: {sum(len(spans) for spans in SPANS.values())} native spans, '
          f'{len(worlds)} caches, {len(expected_refusals)} planner refusals')


if __name__ == '__main__':
    main()
