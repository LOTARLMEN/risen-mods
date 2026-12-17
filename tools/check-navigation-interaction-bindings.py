"""Check XNAV Interaction bindings against native code and the extracted archives."""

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
        (0x90abf0, 0x90ae07, 'ab48b4ed3315d7951c819186be3da2b5656e9d880adde2dc743dec50b6b4535c'),
        (0x90ce3a, 0x90cf33, 'f59d2c3d1b64f1234515ea88f1e94cf0716bdfc88c1c8b4db280d1c4daed0356'),
        (0x8bac90, 0x8bace0, 'c48e7eea5aad6b4fffd2ff3f901b12ca780d423bc97e80429a76bd5f80409e15'),
        (0x8bae00, 0x8bae17, '70b806b44f3efa4a0457120ddde139e3a28703e195945a12516aa15c1971b60b'),
    ),
    'Engine.dll': (
        (0x6b32f0, 0x6b339c, '00dc70e1431353b174bd935d5ef794a0eb2eb9b130fa2fe19496b06c964dbd8f'),
        (0x6b33b0, 0x6b3482, 'bc2e4ea25936360b534941d03b524392e5c1fc61bc7725c82d7884b24c994426'),
        (0x6b19f0, 0x6b1a16, '57572a8c3b29e71bdad5a562210d2d5a5553ce3214bd991fe5c7803f078755d0'),
        (0x6b3d50, 0x6b3da2, '03130ffebe9dc9537234ab1a4be6de59f9590867e26edfbea43e3504ce7eee0e'),
    ),
}


def check_native(game, spans_by_module=SPANS):
    pe = runpy.run_path(str(HERE / 'pe_disasm.py'))['PE']
    catalog = HERE.parent / 'rust/risen-formats/data/property-set-types-rev2045.json'
    hashes = json.loads(catalog.read_text())['module_sha256']
    verified = []
    for dll, spans in spans_by_module.items():
        module = pe(str(game / 'bin' / dll))
        assert hashlib.sha256(module.d).hexdigest() == hashes[dll]
        for start, end, expected in spans:
            offset = module.off(start)
            assert hashlib.sha256(module.d[offset:offset + end - start]).hexdigest() == expected
            verified.append(dict(module=dll, rva=hex(start), size=end - start, sha256=expected))
    return verified


def inspect_archive(data, remaining_after_paths, *, records=None):
    assert data.startswith(b'GENOMFLE')
    end, = struct.unpack_from('<I', data, 10)
    offset = end

    def take(fmt):
        nonlocal offset
        values = struct.unpack_from('<' + fmt, data, offset)
        offset += struct.calcsize('<' + fmt)
        return values

    def proxy(allowed_classes):
        version, presence = take('HB')
        assert version == 1 and presence in (0, 1)
        cls = strings[take('H')[0]] if presence else 'empty'
        assert cls == 'empty' or cls in allowed_classes
        version, presence = take('HB')
        assert version == 1 and presence in (0, 1)
        return cls, take('16sI') if presence else None

    magic, version, count = take('IBI')
    assert (magic, version) == (0xdeadbeef, 1)
    strings = []
    for _ in range(count):
        length, = take('H')
        strings.append(take(f'{length}s')[0].decode('latin-1'))
    assert offset == len(data)

    offset = start = end - remaining_after_paths
    marker, count = take('Bi')
    assert marker == 1 and 0 <= count <= (end - offset) // 12
    shapes = Counter()
    owner_rows = Counter()
    owners = {}
    changes = 0
    previous = None
    run = longest = last = 0
    for at in range(count):
        interaction = proxy(('gCInteraction_PS',))
        area = proxy(('gCNavZone_PS', 'gCNavPath_PS'))
        row = (interaction, area)
        if records is not None:
            records.append(row)
        run = run + 1 if row == previous else 1
        previous = row
        if run > longest:
            longest, last = run, at
        interaction_class, interaction_id = interaction
        area_class, area_id = area
        shapes[f'{interaction_class}/{area_class}:{str(interaction_id is not None).lower()}-'
               f'{str(area_id is not None).lower()}'] += 1
        if interaction_id is not None:
            guid, _ = interaction_id
            changes += guid in owners and owners[guid] != area
            owners[guid] = area
            owner_rows[guid] += 1
    assert offset <= end
    return dict(
        rows=count, inspected_bytes_after_path_topology=offset - start,
        remaining_graph_bytes=end - offset, row_shapes=shapes,
        distinct_owners=len(owners), row_counts_per_owner=Counter(map(str, owner_rows.values())),
        rows_changing_previous_binding=changes, longest_identical_run=longest,
        longest_run_ending_at_row=last,
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--evidence', type=Path, required=True)
    args = parser.parse_args()
    folder = args.evidence
    raw = (folder / 'owners-interaction-bindings.json').read_bytes()
    assert raw == (folder / 'owners-interaction-bindings-repeat.json').read_bytes()
    report = json.loads(raw)
    assert report['files'] == 3092 and report['reference_gaps'] == report['registry_gaps'] == 0
    runpy.run_path(str(HERE / 'check-navigation-grid.py'))['check_caches'](report)
    check_paths = runpy.run_path(str(HERE / 'check-navigation-path-topology.py'))['inspect_archive']
    expected = {'Testlevel': (290, 171, 15893, 9681), 'World': (6085, 2537, 340633, 438011)}
    expected_owners = {
        'Testlevel': (282, 277, 5, 119, 23, 0),
        'World': (6085, 5920, 159, 3552, 398, 6),
    }
    worlds = {}
    for cache in report['caches']:
        world = cache['path'].rsplit('_', 1)[1].removesuffix('.xnav')
        data = (folder / f'{world}.xnav').read_bytes()
        path_tail = check_paths(data, cache)['remaining_graph_bytes']
        assert path_tail == cache['path_topology']['remaining_graph_bytes']
        summary = inspect_archive(data, path_tail)
        bindings = cache['interaction_bindings']
        assert all(bindings[key] == value for key, value in summary.items()), world
        shape = (summary['rows'], summary['distinct_owners'],
                 summary['inspected_bytes_after_path_topology'], summary['remaining_graph_bytes'])
        assert shape == expected[world]
        assert summary['rows'] == cache['list_counts']['gCInteraction_PS']
        assert summary['rows_changing_previous_binding'] == 0
        owners, zones, paths, excluded, longest, empty_areas = expected_owners[world]
        empty_owners = summary['rows'] - owners
        assert bindings['owner_resolutions'] == {
            'selected world owner': owners,
            **({'empty entity proxy': empty_owners} if empty_owners else {}),
        }
        assert bindings['area_resolutions'] == {
            'selected world owner': zones + paths,
            'empty entity proxy': empty_owners + empty_areas,
        }
        assert bindings['area_grid_membership'] == {
            'gCNavZone_PS/in grid': zones, 'gCNavPath_PS/in grid': paths,
        }
        assert bindings['longest_identical_run'] == longest
        assert len(bindings['final_empty_area_owners']) == empty_areas
        assert bindings['selected_owners_outside_cache'] == {'writer exclusion': excluded}
        assert bindings['resolved_owners_with_writer_exclusions'] == 0
        assert sum(bindings['final_bindings'].values()) == summary['distinct_owners']
        assert bindings['final_bindings'].get('empty area, path flag unset', 0) == empty_areas
        worlds[world] = dict(sha256=hashlib.sha256(data).hexdigest(), **bindings)
    assert worlds.keys() == expected.keys()
    result = dict(spans=check_native(args.game), report_sha256=hashlib.sha256(raw).hexdigest(), caches=worlds)
    (folder / 'verification.json').write_text(json.dumps(result, indent=2, sort_keys=True) + '\n', encoding='utf-8')
    print('Verified 6375 binding rows and 2708 distinct Interaction IDs across two XNAV caches')


if __name__ == '__main__':
    main()
