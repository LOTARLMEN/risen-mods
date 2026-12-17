"""Check the Rev.2045 XNAV spatial grid against native sites and repeated corpus reports."""

import argparse
import hashlib
import json
from pathlib import Path
import runpy
import struct


HERE = Path(__file__).resolve().parent
SPANS = {
    'Game.dll': (
        (0x908c3b, 0x908ed5, '1c4dcefc41a9a84bc3f6b9038eeb8415ed6c6fd248ce23650e42cd0a663c0af3'),
        (0x90b6de, 0x90b818, '74a4855125f8c8326216ab611d6a3124a65effbd2cdb8dacedacadeaa73beff6'),
        (0x6bb270, 0x6bb5bc, '8e719eac54ed1a9929215e80c5a7164b605840401f36a3157bde65695f92dd92'),
        (0x90192d, 0x901a27, 'f4ce90e7c41cf052f8aaf4e036ee0b260a5e261c0cdd9e19785035ece58767ab'),
        (0x904f1f, 0x904f87, '95b9238e7b82c548ee7817cdfd40ff1d3104544a2558012ac174bacba766d20a'),
        (0x905388, 0x9053e2, 'de60c8d234c65564a2bd05197c27745b6aa37ebb42f6b3f98ac96bfe411e20cc'),
        (0x905645, 0x9056a1, '24c2fdab6ae9d1116a26e4ddbef9581f1bfd3ed6ccc3a5aea5c3b062548ef419'),
    ),
    'Engine.dll': ((0x6b11a0, 0x6b1219, 'ee3559cb6548655438a199b7aa8dd7c90e1ca945f316ff37c5242da534c2e1f7'),),
}


def check_native(game):
    pe_class = runpy.run_path(str(HERE / 'pe_disasm.py'))['PE']
    catalog = HERE.parent / 'rust/risen-formats/data/property-set-types-rev2045.json'
    hashes = json.loads(catalog.read_text())['module_sha256']
    modules = {name: pe_class(str(game / 'bin' / name)) for name in SPANS}
    spans = []
    for name, module in modules.items():
        assert hashlib.sha256(module.d).hexdigest() == hashes[name]
        for start, end, expected in SPANS[name]:
            offset = module.off(start)
            assert hashlib.sha256(module.d[offset:offset + end - start]).hexdigest() == expected
            spans.append(dict(module=name, rva=hex(start), size=end - start, sha256=expected))
    game_module = modules['Game.dll']
    reader_call = 0x90b795
    opcode, displacement = struct.unpack_from('<Bi', game_module.d, game_module.off(reader_call))
    assert opcode == 0xe8 and reader_call + 5 + displacement == 0x6bb270
    return spans


def check_caches(report):
    assert report['files'] == 3092
    assert report['reference_gaps'] == report['registry_gaps'] == 0
    expected = {'Testlevel': (2, 2, 23, 17, 37187), 'World': (11, 14, 1654, 1319, 1799428)}
    result = {}
    for cache in report['caches']:
        world = cache['path'].rsplit('_', 1)[1].removesuffix('.xnav')
        x_count, z_count, zones, paths, tail_size = expected[world]
        grid = cache['grid']
        assert grid['columns'] == x_count and grid['rows_per_column'] == [z_count] * x_count
        assert grid['cell_center_checks'] == x_count * z_count
        assert grid['parameters'][4:] == [10000.0, 10000.0]
        assert grid['remaining_graph_bytes'] == tail_size
        prefix_bytes = 51 + 5 + 5 * x_count + 10 * x_count * z_count + 23 * (zones + paths) + 24
        assert grid['inspected_body_bytes'] == prefix_bytes
        for key, class_name, count in [('zones', 'gCNavZone_PS', zones), ('paths', 'gCNavPath_PS', paths)]:
            observed = grid[key]
            assert observed['proxies'] == count
            assert observed['distinct_ids'] == cache['list_counts'][class_name]
            assert observed['within_cell_duplicates'] == 0
            assert observed['resolutions'] == {'selected world owner': count}
            outside = []
            if (world, key) == ('World', 'paths'):
                outside.append('data/common/projects/world/outdoor/game_start/game_start_npc_01.lrent#11 Nav_Path_Low')
            assert observed['selected_owners_outside_grid'] == outside
        result[world] = grid
    assert result.keys() == expected.keys()
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--evidence', type=Path, required=True)
    args = parser.parse_args()
    folder = args.evidence
    report = (folder / 'owners-grid.json').read_bytes()
    assert report == (folder / 'owners-grid-repeat.json').read_bytes()
    caches = check_caches(json.loads(report))
    result = dict(spans=check_native(args.game), report_sha256=hashlib.sha256(report).hexdigest(), caches=caches)
    (folder / 'verification.json').write_text(json.dumps(result, indent=2, sort_keys=True) + '\n', encoding='utf-8')
    print('Verified two grids, 158 cell lookups and 3013 proxy occurrences')


if __name__ == '__main__':
    main()
