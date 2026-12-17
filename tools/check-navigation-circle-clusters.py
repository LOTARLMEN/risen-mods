"""Verify XNAV circle clusters against native code and independent cache readers."""

import argparse
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import runpy
import struct
import uuid


HERE = Path(__file__).resolve().parent
SPANS = {
    'Game.dll': (
        (0x90a4b0, 0x90a7e7, 'acac78f32cfc609ffa398adf1c0829ed192848ada82fdce3ca7501dbbf06e101'),
        (0x90c7bb, 0x90caa3, 'e3774278253b2a5141c5a6b500862069f0aaefeea0899144cfd2b13ff0d9c555'),
        (0x6bafc0, 0x6bb013, 'dd64c5bfd7c42f0e9b40edbf1929a31d39ebc4eeb766b7be4b04924d53393218'),
        (0x93fa20, 0x93fbb9, '45176d8e644da95f046ff1a0362526d2bc374887bd53b4d6c1beb6b1c37baf11'),
        (0x91f5c0, 0x91f648, '6eb5906c8b08c5728fbe1647d5eaf51f5ea142e09038fda526dcbdc28e8b7cf4'),
        (0x91f660, 0x91f668, '3edb4244833dae8e8cd09ef3165b980c8ba537458517f6914b52176d82b13121'),
        (0x911dd0, 0x911f10, '2ec9f61cdfe432e7480a5bded3763608f7556b200843f7559dab77e7a71b775d'),
    ),
    'SharedBase.dll': (
        (0x210f0, 0x21114, 'a0091bd3c9125a500507413a4dfbeaeff5be12eaeba766518849acb6b9ce1a2d'),
    ),
}


def check_native(game, hashes):
    pe = runpy.run_path(str(HERE / 'pe_disasm.py'))['PE']
    spans = []
    for name, sites in SPANS.items():
        module = pe(str(game / 'bin' / name))
        assert hashlib.sha256(module.d).hexdigest() == hashes[name]
        for start, end, expected in sites:
            offset = module.off(start)
            assert hashlib.sha256(module.d[offset:offset + end - start]).hexdigest() == expected
            spans.append(dict(module=name, rva=hex(start), size=end - start, sha256=expected))
        if name == 'Game.dll':
            for site, target in [(0x90a7c6, 0x6bafc0), (0x90c893, 0x6badf0), (0x93faac, 0x91ef80),
                                 (0x93fadf, 0x91dcc0), (0x93fb37, 0x91dcc0), (0x911ec1, 0x911dd0)]:
                opcode, rel = struct.unpack_from('<Bi', module.d, module.off(site))
                assert opcode == 0xe8 and site + 5 + rel == target
    return spans


def inspect_clusters(data, remaining, circle_areas, owners, zone_ids, zone_links):
    end, = struct.unpack_from('<I', data, 10)
    offset = start = end - remaining
    body = memoryview(data)[:end]

    def take(fmt):
        nonlocal offset
        value, = struct.unpack_from('<' + fmt, body, offset)
        offset += struct.calcsize('<' + fmt)
        return value

    def array(item):
        assert take('B') == 1
        count = take('i')
        assert 0 <= count <= end - offset
        return [item() for _ in range(count)]

    rows = array(lambda: (take('i'), array(lambda: (take('20s'), array(lambda: take('i'))))))
    assert [source for source, _ in rows] == list(range(len(circle_areas)))
    for _, groups in rows:
        for _, peers in groups:
            assert all(0 <= neighbor < len(circle_areas) for neighbor in peers)
    missing_barrel = uuid.UUID('1691c51d-db42-4716-9ff7-8195132e667a').bytes_le
    associations = [({key[:16] for key in keys}, owner[:16] == missing_barrel)
                    for keys, owner in zip(circle_areas, owners, strict=True)]
    groups = [(source, area[:16], peers) for source, area_groups in rows for area, peers in area_groups]
    links = Counter((area, source, peer) for source, area, peers in groups for peer in peers)
    summary = dict(
        inspected_bytes_after_zone_topology=offset - start,
        remaining_graph_bytes=end - offset,
        circle_records=len(rows), distinct_circle_indices=len(rows), records_out_of_index_order=0,
        populated_records=sum(bool(group_list) for _, group_list in rows), groups=len(groups),
        distinct_areas=len({area for _, area, _ in groups}),
        groups_with_nonzero_area_metadata=sum(area[16:] != bytes(4) for _, group_list in rows for area, _ in group_list),
        empty_groups=sum(not peers for _, _, peers in groups),
        repeated_groups=len(groups) - len({(source, area) for source, area, _ in groups}),
        groups_missing_source_area=sum(area not in associations[source][0] for source, area, _ in groups),
        groups_outside_zone_topology=sum(area not in zone_ids for _, area, _ in groups),
        groups_missing_source_in_zone=sum(area in zone_ids and (area, source) not in zone_links for source, area, _ in groups),
        groups_with_unresolved_source_owner=sum(associations[source][1] for source, _, _ in groups),
        links=links.total(),
        links_missing_neighbor_area=sum(n for (area, _, peer), n in links.items() if area not in associations[peer][0]),
        links_missing_neighbor_in_zone=sum(n for (area, _, peer), n in links.items() if area in zone_ids and (area, peer) not in zone_links),
        links_with_unresolved_neighbor_owner=sum(n for (_, _, peer), n in links.items() if associations[peer][1]),
        self_links=sum(n for (_, source, peer), n in links.items() if source == peer),
        repeated_links=links.total() - len(links),
        links_without_reciprocal=sum(max(0, n - links[area, peer, source]) for (area, source, peer), n in links.items()),
    )
    return summary, links


def components_by_area(links):
    all_areas = defaultdict(lambda: defaultdict(set))
    for area, source, neighbor in links:
        all_areas[area][source].add(neighbor)
    sizes = Counter()
    incomplete = 0
    for graph in all_areas.values():
        unseen = set(graph)
        while unseen:
            pending = [unseen.pop()]
            members = []
            while pending:
                circle = pending.pop()
                members.append(circle)
                unseen_neighbors = graph[circle] & unseen
                unseen.difference_update(unseen_neighbors)
                pending.extend(unseen_neighbors)
            sizes[len(members)] += 1
            incomplete += any(len(graph[circle]) != len(members) - 1 for circle in members)
    return dict(sizes=sizes, count=sizes.total(), without_all_pairs=incomplete)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--evidence', type=Path, required=True)
    args = parser.parse_args()
    folder = args.evidence
    raw = (folder / 'owners-circle-clusters.json').read_bytes()
    assert raw == (folder / 'owners-circle-clusters-repeat.json').read_bytes()
    report = json.loads(raw)
    assert report['files'] == 3092 and report['reference_gaps'] == report['registry_gaps'] == 0
    geometry = runpy.run_path(str(HERE / 'check-navigation-geometry.py'))
    topology = runpy.run_path(str(HERE / 'check-navigation-zone-topology.py'))
    runpy.run_path(str(HERE / 'check-navigation-grid.py'))['check_caches'](report)

    expected = {'Testlevel': (76, 31, 2, 56, 1688, 27312, 9, 4),
                'World': (7889, 3121, 407, 6550, 175231, 906958, 941, 338)}
    results = {}
    for cache in report['caches']:
        world = cache['path'].rsplit('_', 1)[1].removesuffix('.xnav')
        data = (folder / f'{world}.xnav').read_bytes()
        _, ids, areas = geometry['scan_geometry'](data, cache)
        zone_summary, _, (zone_ids, zone_links) = topology['inspect_archive'](data, cache, geometry)
        summary, links = inspect_clusters(data, zone_summary['remaining_graph_bytes'], areas['collision_circles'],
                                          ids['gCCollisionCircle_PS'], zone_ids, zone_links)
        assert summary == cache['circle_clusters'], world
        for field in ('groups_missing_source_area', 'links_missing_neighbor_area', 'groups_outside_zone_topology',
                      'groups_missing_source_in_zone', 'links_missing_neighbor_in_zone', 'empty_groups',
                      'repeated_groups', 'repeated_links', 'self_links', 'links_without_reciprocal',
                      'groups_with_unresolved_source_owner', 'links_with_unresolved_neighbor_owner'):
            assert summary[field] == 0, (world, field)
        components = components_by_area(links)
        keys = ('circle_records', 'groups', 'distinct_areas', 'links', 'inspected_bytes_after_zone_topology', 'remaining_graph_bytes')
        assert (*[summary[k] for k in keys], components['count'], components['without_all_pairs']) == expected[world]
        results[world] = dict(sha256=hashlib.sha256(data).hexdigest(), **summary, components=components)
    assert results.keys() == expected.keys()
    evidence = dict(spans=check_native(args.game, geometry['MODULES']), report_sha256=hashlib.sha256(raw).hexdigest(), caches=results)
    (folder / 'verification.json').write_text(json.dumps(evidence, indent=2, sort_keys=True) + '\n', encoding='utf-8')
    print('Verified 7965 circle records, 3152 area groups and 6606 directed links across two XNAV caches')


if __name__ == '__main__':
    main()
