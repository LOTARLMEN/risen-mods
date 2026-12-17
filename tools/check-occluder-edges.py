"""Check Rev.2045 edge construction and replay it from mesh and stored triangles."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import runpy
import struct


HERE = Path(__file__).parent


def check_code(game):
    pe = runpy.run_path(str(HERE / 'pe_disasm.py'))['PE'](str(game / 'bin' / 'Engine.dll'))
    digest = hashlib.sha256(pe.d).hexdigest()
    assert digest == '89ff6dcc07053e876948b02faa3a098fc66b9443d7e0c7e5525ecaa7a7b07c76'
    spans = {}
    for start, size, expected in (
        (0x677320, 0x3d4, 'f7c2672f1f38f2680a819cfad385fed36bf9ed58c47c87581d043041fd89adaf'),
        (0x677a60, 0x190, 'e11beb1e9f5706905f508202b20836f7add58e5286b704c39136b951130192b1'),
        (0x674be0, 0x1c0, '38ae658a4583e160c86a3aea4a583c2658dc4516546cfdcabb0a969e77609074'),
    ):
        offset = pe.off(start)
        assert hashlib.sha256(pe.d[offset:offset + size]).hexdigest() == expected
        spans[hex(start)] = dict(size=size, sha256=expected)
    calls = {}
    for start, target in ((0x6771e7, 0x677320), (0x677b7e, 0x677320),
                          (0x67740a, 0x9bdd0), (0x6774b2, 0x9bdd0), (0x67755a, 0x9bdd0),
                          (0x6775ef, 0x9d7e0)):
        offset = pe.off(start)
        assert pe.d[offset] == 0xe8
        assert start + 5 + struct.unpack_from('<i', pe.d, offset + 1)[0] == target
        calls[hex(start)] = hex(target)
    assert pe.cstr(pe.off(0x9189a8)) == '%s - mesh: %s is not closed!'
    return dict(engine_sha256=digest, spans=spans, direct_calls=calls)


def replay(triangles, positions):
    """Scan the growing edge array in its original linear order."""
    edges, triangle_edges = [], []
    for triangle, row in enumerate(triangles):
        a, b, c = row['vertices']
        assert all(0 <= vertex < positions for vertex in (a, b, c))
        group = row['submesh_or_shape']
        indices = []
        for start, end in ((a, b), (b, c), (c, a)):
            for index, edge in enumerate(edges):
                if edge[3] is None and edge[4] == group and edge[:2] == [end, start]:
                    edge[3] = triangle
                    break
            else:
                index = len(edges)
                edges.append([start, end, triangle, None, group])
            indices.append(index)
        triangle_edges.append(indices)
    assert all(edge[3] is not None for edge in edges), 'open edge'
    return edges, triangle_edges


def check_item(item, key):
    comparison = item['edges']
    preview, preview_indices = replay(item['preview_triangles'], len(item['preview_positions']))
    assert preview == comparison['preview'], (key, 'preview edges')
    assert preview_indices == comparison['preview_triangle_edges'], (key, 'preview indices')

    stored, stored_indices = replay(item['stored_triangles'], len(item['stored_positions']))
    assert len(stored) == item['stored_edge_count'], (key, 'stored edge count')
    assert stored == comparison['stored'], (key, 'stored edges')
    assert stored_indices == comparison['stored_triangle_edges'], (key, 'stored indices')
    stored_topology = Counter(tuple(sorted(edge[:2])) for edge in stored)
    preview_topology = Counter(tuple(sorted(edge[:2])) for edge in preview)
    return dict(preview_edges=len(preview), stored_edges=len(stored),
                preview_triangles=len(preview_indices), stored_triangles=len(stored_indices),
                same_endpoint_pairs=stored_topology == preview_topology,
                exact_preview_order=stored == preview and stored_indices == preview_indices)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', required=True, type=Path)
    parser.add_argument('--survey', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    report = check_code(args.game)
    survey = json.loads(args.survey.read_bytes())
    inputs = survey['occluder_inputs']
    assert len(inputs) == 39
    report.update(exact_documents=survey['files'],
                  occluders={key: check_item(item, key) for key, item in inputs.items()})
    args.out.write_text(json.dumps(report, sort_keys=True, indent=2) + '\n', encoding='utf-8')
    print('Occluder edge sets checked:', len(inputs))


if __name__ == '__main__':
    main()
