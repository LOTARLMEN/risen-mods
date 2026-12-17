"""Verify collision-circle type registration and exact area associations in Rev.2045."""

import argparse
import hashlib
import json
from pathlib import Path
import runpy
import struct


HERE = Path(__file__).resolve().parent
ZONE = 'gCNavZone_PS'
PATH = 'gCNavPath_PS'
SPANS = (
    (0x4aea60, 0x4aeaa9, 'e288b24d9885b6f38eb1183717d088092384e2b53ecca0fcfaee6670f70a3aeb',
     'Type setter writes the authored enum and dispatches the property notification'),
    (0x4aeab0, 0x4aeaff, 'ddb6fffb7d7724cdb7b46e9f260962fd41ae9ee6ccc95dcf8204b283e0287fd5',
     'ZoneEntityProxies setter copies the array and dispatches the property notification'),
    (0x92751b, 0x927658, '390776228bd81fee1006d014d0167f96166bf8de84a665fe50eed5821f56feae',
     'Register Obstacle as code 0 and Climbable as code 1'),
    (0x927a65, 0x927bab, '367b91f0421298cb5b2e45e2b89a5aa60e9b559c745ee152d882f7161d1162d3',
     'CreatePSObject copies the type and the IDs from authored proxies'),
    (0x9200e0, 0x9200f5, 'ca72ee39bcda38401b6cc4ccbb5dd5317811a07f681cbca6bf10f925d738e1de',
     'Runtime type and area ID accessors use separate fields at +0x58 and +0x60'),
    (0x903bb0, 0x903ccf, 'f6798bb9a3bfd6185b01400a3cc7cdb327ce3cea8dd216b2d8f8d280801782a5',
     'Query areas for one transformed offset with the reduced radius and replace the authored proxies'),
    (0x903d61, 0x903d8b, '022a128e32de28a0562fe85e97104662083d8c6014598fa6a0f06199b76ee150',
     'Copy single-circle area results into the object ID array'),
    (0x903e36, 0x903f50, 'c97dc16941674fafa2fb7dd9e812515a1ead18e51d3dfa1a378f2b4aec55ec58',
     'Query areas with two offsets and both reduced radii and replace the authored proxies'),
    (0x903fe1, 0x90400d, '4462f7b30149da0e26aafed270627122548804a38c4b505f04671ebb673d898b',
     'Copy paired-circle area results into the object ID array'),
    (0x904010, 0x9040a8, '196ca5803f714192cf8e6d83a6b54cb63e228929f0f64f60f637fe8e66d4afb4',
     'With no offsets, clear the property proxies and the runtime ID array'),
    (0x909969, 0x9099b2, '2de6c55641b6e3c685c31a4f3824d2c21b5af7de28c1ce8c1a02d15e3dddfc7b',
     'WriteLists stores the type and an ordered array of 20-byte area IDs'),
    (0x90bcb9, 0x90bcc0, 'a30b0c0ca655a5a4901d5f6c508e08ee611f071686efb5569f048bba287d5af8',
     'ReadLists copies the cached type to the new runtime circle object'),
    (0x90bd45, 0x90bd85, '5a49a65d8036d0d78bf4bab075fd1281a84ac276a4caa00452bc927bf5549ce2',
     'ReadLists reconstructs the runtime area ID array from cached records'),
    (0x90df60, 0x90df7c, '7c7da16100452866ed7fbe857a3124403e95d999a1be81f7d34568ece76e203c',
     'BuildLists runs cluster construction once per registered zone'),
    (0x93fa20, 0x93fbb9, '45176d8e644da95f046ff1a0362526d2bc374887bd53b4d6c1beb6b1c37baf11',
     'Zone clustering tests enabled circles and adds both directions for intersecting pairs'),
    (0x940de0, 0x940efd, 'bf8b5cad9ca1fbff62dd36510835ef1d6e85ad3b90923d5242997cf29e73a051',
     'Zone point query uses enabled and NPC flags and reports owners with Interaction'),
    (0x93f630, 0x93f6cc, '17ff47d7fe3d9a5cba103c8cc3126a947c980abd8fa1d6875ab4e750e1f40927',
     'Zone stretch query uses enabled and NPC flags and tests intersection'),
    (0x91ede0, 0x91ef77, '4080eea1d3f7900a8ac900a0029cd376913e12ae246b98e9f600b32b5a955f88',
     'Point intersection branches on one or two geometric cylinders'),
    (0x91f6a0, 0x91fb50, '590d67f510c9cab3bf20bf562434aa9e418bf3f31df91eff60cf8bc337bd8ddf',
     'Stretch intersection uses circle geometry and query flags'),
)


def check_native(game):
    pe_type = runpy.run_path(str(HERE / 'pe_disasm.py'))['PE']
    topology = runpy.run_path(str(HERE / 'check-navigation-zone-topology.py'))
    catalogue = HERE.parent / 'rust/risen-formats/data/property-set-types-rev2045.json'
    expected = json.loads(catalogue.read_bytes())['module_sha256']['Game.dll']
    pe = pe_type(str(game / 'bin/Game.dll'))
    assert hashlib.sha256(pe.d).hexdigest() == expected
    spans = []
    for start, end, digest, role in SPANS:
        off = pe.off(start)
        assert off is not None
        assert hashlib.sha256(pe.d[off:off + end - start]).hexdigest() == digest
        spans.append(dict(rva=hex(start), size=end - start, sha256=digest, role=role))
    for at, name in ((0xdfa228, 'Obstacle'), (0xdfa248, 'Climbable')):
        assert pe.cstr(pe.off(at)) == f'gENavObstacleType_{name}'
    assert struct.unpack_from('<I', pe.d, pe.off(0xf63224))[0] == 0x3f6e147b
    calls = {}
    for site, target in [(0x903c40, 0x9018b0), (0x903ebd, 0x8fe6c0), (0x905a91, 0x903b30),
                         (0x905b88, 0x93fa20), (0x93faac, 0x91ef80), (0x940e4d, 0x91ede0),
                         (0x93f694, 0x91f6a0)]:
        op, rel = struct.unpack_from('<Bi', pe.d, pe.off(site))
        assert op == 0xe8 and site + 5 + rel == target
        calls[hex(site)] = hex(target)
    return dict(spans=spans, direct_calls=calls, area_radius_factor=0.93,
                zone_topology=topology['check_native'](game))


def check_report(report):
    flags = runpy.run_path(str(HERE / 'check-navigation-circle-obstacles.py'))
    data = flags['check_report'](report)
    areas = data['areas']
    assert areas['authored_types'] == areas['authored_array_lengths'] == {
        'layer': {'0': 15096}, 'template': {'0': 241},
    }
    assert not areas['authored_proxies']
    assert set(areas['refusals']) == {
        f'{kind}/{edit}' for kind in ('layer', 'template')
        for edit in ('climbable', 'empty proxy', 'zone proxy', 'path proxy', 'climbable and zone')
    }
    assert all(reason.endswith('gCCollisionCircle_PS: structural dependency policy not reviewed')
               for reason in areas['refusals'].values())

    caches = {}
    for path, row in data['caches'].items():
        world = Path(path).stem.lower().removeprefix('compiled_navigation_')
        cache = row['areas']
        caches[world] = cache
        circles = sum(row['rows_by_owner'].values())
        assert cache['types'] == {'0': circles}
        assert cache['mounted_types'].get('0/0') == row['rows_by_owner']['enabled']
        assert sum(cache['mounted_types'].values()) == circles
        assert sum(cache['area_counts'].values()) == circles
        assert sum(int(count) * n for count, n in cache['area_counts'].items()) == sum(
            cache['geometry_area_roles'].values())
        assert cache['geometry_area_roles'] == cache['mounted_area_roles']
        assert cache['zone_links'] == cache['geometry_area_roles'][ZONE]
        assert cache['geometry_only_zone_links'] == cache['topology_only_zone_links'] == 0
        assert cache['cluster_groups'] == sum(row['cluster_groups_by_owner'].values())
        assert cache['cluster_neighbor_links'] == sum(row['cluster_neighbor_links_by_owner'].values())
        assert cache['cluster_ends_without_exact_area'] == 0
    assert caches.keys() == {'world', 'testlevel'}
    assert caches['testlevel']['geometry_area_roles'] == {ZONE: 73}
    assert caches['world']['geometry_area_roles'] == {ZONE: 4503, PATH: 55}
    return dict(authored=areas, caches=caches)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', required=True, type=Path)
    parser.add_argument('--evidence', required=True, type=Path)
    args = parser.parse_args()
    raw = (args.evidence / 'owners-1.json').read_bytes()
    assert raw == (args.evidence / 'owners-2.json').read_bytes()
    mounted = check_report(json.loads(raw))
    native = check_native(args.game)
    report = dict(native=native, report_sha256=hashlib.sha256(raw).hexdigest(), mounted=mounted)
    (args.evidence / 'verification.json').write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(f'Circle areas: {len(native["spans"])} focused native spans, '
          f'{len(mounted["authored"]["refusals"])} planner refusals')


if __name__ == '__main__':
    main()
