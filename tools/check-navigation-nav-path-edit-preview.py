"""Preview a NavPath endpoint move and verify an in-memory XNAV patch."""

import argparse
from collections import Counter, defaultdict
import ctypes as c
import hashlib
import json
import math
from pathlib import Path
import re
import runpy
import struct


HERE = Path(__file__).resolve().parent
SPANS = {
    'Game.dll': (
        (0x905470, 0x90572b, 'bbc65af84a143eea3ecc27ac8b74b4381f454387cd1c759cb47745ce7b5e59ef'),
        (0x8ff560, 0x8ff821, 'a946a9974a803c880e47def7ffa3f5fef6966a65a0f0b1ca799f97f1da3a25ee'),
        (0x91d120, 0x91d5db, 'f9b55b3860321d069b0e5f3a7e084fe925b771a4b96971d2a0365243299427c8'),
        (0x91ca70, 0x91cce5, '6471dfbcfe3f8456aff92a760ea4914b77835fc0c2ba8d578b3157654684283e'),
    ),
}


class Refusal(ValueError):
    pass


class Preview:
    def __init__(self, archive, cache, zones, graph_inputs, heights, methods, game):
        geometry = runpy.run_path(str(HERE / 'check-navigation-nav-path-geometry.py'))
        crossings = runpy.run_path(str(HERE / 'check-navigation-nav-path-zone-crossings.py'))
        topology = runpy.run_path(str(HERE / 'check-navigation-path-topology.py'))
        graph = runpy.run_path(str(HERE / 'check-navigation-area-graph.py'))
        self.samples = geometry['native_replay'](methods, game)
        compiler = runpy.run_path(str(HERE / 'check-navigation-nav-path-intersections.py'))
        self.compiler = compiler['CompilerMath'](game, methods)
        self.bits, self.number = self.compiler.bits, self.compiler.float
        self.round = self.compiler.round
        zone_math = runpy.run_path(str(HERE / 'check-navigation-nav-zone-geometry.py'))['ZoneMath']
        self.zone_math = zone_math(game, methods)
        self.crossings = crossings['Crossing'](self.zone_math)
        self.negative_crossings = crossings['NegativeCrossing'](self.crossings)
        self.write_point = crossings['write_point']

        self.grid = {}
        geometry['read_grid'](archive, cache, methods, details=self.grid)
        self.scan_paths = topology['inspect_archive']
        self.scan_graph = graph['scan_archive']
        self.graph_bytes = cache['helper_test_results']['remaining_graph_bytes']
        self.path_records, self.path_offsets, self.path_nodes = {}, {}, {}
        self.positions = []
        self.graph_offsets = {'positions': [], 'edges': {}}
        self.scan_paths(archive, cache, records=self.path_records, offsets=self.path_offsets)
        _, self.nodes = self.scan_graph(archive, self.graph_bytes, positions=self.positions,
                                       path_nodes=self.path_nodes, offsets=self.graph_offsets)
        self.archive, self.cache = archive, cache
        self.path_inputs = {tuple(path['nodes']): path for path in graph_inputs['paths']}
        self.height_inputs = heights
        self.edge_inputs = {(edge['source'], edge['target'], edge['through_path']): edge
                            for edge in graph_inputs['edges']}
        assert self.edge_inputs.keys() == self.graph_offsets['edges'].keys()
        for edge, offset in self.graph_offsets['edges'].items():
            assert self.edge_inputs[edge]['stored_cost_bits'] == struct.unpack_from('<I', archive, offset)[0]
        differences = graph_inputs['endpoint_id_differences']
        self.divergent_nodes = {int(re.search(r'\(node (\d+)\):', row)[1]) for row in differences}
        assert len(self.divergent_nodes) == len(differences)
        assert self.divergent_nodes <= set(range(len(self.nodes)))
        assert graph_inputs['endpoint_ids'].get('same property ID', 0) + len(differences) == len(self.nodes)

        all_zones = {crossings['identity'](key): zone for key, zone in zones.items()}
        self.zones = {key: all_zones[key] for column in self.grid['cells'] for cell in column for key in cell[0]}
        assert all(not any(zone['flags']) for zone in self.zones.values())
        self.inverses = {key: self.zone_math.inverse(zone['matrix_bits']) for key, zone in self.zones.items()}
        self.polygons = {key: self.crossings.world_polygon(zone) for key, zone in self.zones.items()}
        circles, exclusions = [], []
        geometry_reader = runpy.run_path(str(HERE / 'check-navigation-geometry.py'))
        _, geometry_ids, areas = geometry_reader['scan_geometry'](
            archive, cache, circle_records=circles, negative_records=exclusions)
        self.circles = sorted((x - radius, x + radius, z - radius, z + radius)
                              for (x, _, z), radius in circles)
        self.exclusions = defaultdict(list)
        for zone_id, cylinder, points in exclusions:
            key = struct.unpack('<16sI', zone_id)
            assert key in self.zones
            polygon = [self.crossings.xz(struct.unpack('<3I', point[0])) for point in points]
            x, z = zip(*polygon, strict=True)
            rectangle = (min(x), max(x), min(z), max(z))
            self.exclusions[key].append(((c.c_uint32 * 4).from_buffer_copy(cylinder), polygon, rectangle))
        self.cached_consumers = self.read_consumers(archive, cache, geometry_reader, geometry_ids, areas)
        self.is_world = cache['path'].endswith('_World.xnav')
        self.path_cells = defaultdict(set)
        for x, column in enumerate(self.grid['cells']):
            for z, (_, paths) in enumerate(column):
                for path in paths:
                    self.path_cells[path].add((x, z))

    def read_consumers(self, archive, cache, geometry_reader, geometry_ids, areas):
        bindings = runpy.run_path(str(HERE / 'check-navigation-interaction-bindings.py'))
        interaction_rows = []
        bindings['inspect_archive'](
            archive, cache['path_topology']['remaining_graph_bytes'], records=interaction_rows)
        circle_keys = {'collision-circle associations': {
            key[:16] for links in areas['collision_circles'] for key in links
        }}
        zone_topology = runpy.run_path(str(HERE / 'check-navigation-zone-topology.py'))
        summary, topology_links, (zone_ids, circle_links) = zone_topology['inspect_archive'](
            archive, cache, geometry_reader)
        negative = topology_links['negative_zones']
        assert not any(negative[field] for field in ('duplicates', 'forward_only', 'reverse_only'))
        assert negative['forward'] == negative['reverse'] == negative['distinct_targets']
        clusters = runpy.run_path(str(HERE / 'check-navigation-circle-clusters.py'))
        summary, links = clusters['inspect_clusters'](
            archive, summary['remaining_graph_bytes'], areas['collision_circles'],
            geometry_ids['gCCollisionCircle_PS'], zone_ids, circle_links)
        assert summary['empty_groups'] == 0
        return {
            'Interaction rows': {area[0] for _, (_, area) in interaction_rows if area is not None},
            **circle_keys,
            'collision-circle groups': {area for area, _, _ in links},
        }

    def raw_index(self, coordinate, axis):
        origin, width = self.grid['origins'][axis], self.grid['widths'][axis]
        quotient = self.round(self.round(coordinate - origin) / width)
        return int(quotient) if -2147483648 <= quotient < 2147483648 else -2147483648

    def cell_index(self, position):
        x, z = (max(0, self.raw_index(self.number(position[lane]), axis))
                for axis, lane in enumerate((0, 2)))
        cells = self.grid['cells']
        x = min(x, len(cells) - 1)
        return x, min(z, len(cells[x]) - 1)

    def footprint(self, points, radii, matrix):
        projected = [tuple(map(self.number, self.compiler.shared.project(point, matrix))) for point in points]
        axes = (0, 2)
        lower = [min(self.raw_index(self.round(point[lane] - radius), axis)
                     for point, radius in zip(projected, radii, strict=True))
                 for axis, lane in enumerate(axes)]
        upper = [max(self.raw_index(self.round(point[lane] + radius), axis)
                     for point, radius in zip(projected, radii, strict=True))
                 for axis, lane in enumerate(axes)]
        cells = self.grid['cells']
        return {(x, z) for x in range(max(0, lower[0]), min(len(cells), upper[0] + 1))
                for z in range(max(0, lower[1]), min(len(cells[x]), upper[1] + 1))}

    def clear_of_circles(self, points, radii, matrix):
        projected = [tuple(map(self.number, self.compiler.shared.project(point, matrix))) for point in points]
        scales = {axis: math.hypot(self.number(matrix[axis]), self.number(matrix[axis + 8]))
                  for axis in (0, 2)}
        for index, (a, b) in enumerate(zip(projected[:-1], projected[1:], strict=True)):
            radius = max(radii[index:index + 2])
            extent = {axis: scale * radius for axis, scale in scales.items()}
            min_x, min_z = (min(a[axis], b[axis]) - extent[axis] for axis in (0, 2))
            max_x, max_z = (max(a[axis], b[axis]) + extent[axis] for axis in (0, 2))
            for x1, x2, z1, z2 in self.circles:
                if x1 > max_x:
                    break
                if x2 >= min_x and z1 <= max_z and z2 >= min_z:
                    return False
        return True

    def unique_zone(self, point, expected):
        x, z = self.cell_index(point)
        registered = self.grid['cells'][x][z][0]
        if expected not in registered:
            return False
        px, y, pz = map(self.number, point)
        if any(x1 <= px <= x2 and z1 <= pz <= z2
               for _, _, (x1, x2, z1, z2) in self.exclusions.get(expected, ())):
            return False
        candidates = []
        keys = sorted(registered) if self.is_world else self.zones
        for key in keys:
            zone = self.zones[key]
            band = zone['bands']
            if not self.number(band['lower_bits']) <= y <= self.number(band['upper_bits']):
                continue
            state = self.zone_math.containment(point, zone, self.inverses[key])
            if state != 'outside':
                candidates.append((key, state))
        return candidates == [(expected, 'inside')]

    def check_zones(self, old, new, zone):
        for before, after in zip(self.samples(old), self.samples(new), strict=True):
            if before[1] != after[1]:
                raise Refusal('end sample height changed')
            if self.cell_index(before) != self.cell_index(after):
                raise Refusal('end sample grid cell changed')
            if not self.unique_zone(before, zone) or not self.unique_zone(after, zone):
                raise Refusal('end sample lacks the same unique interior zone')

    def vectors(self, endpoint, zone_key):
        zone = self.zones[zone_key]
        polygon = self.polygons[zone_key]
        inverse = self.inverses[zone_key]
        results = []
        shorter = 0
        for stretch in self.compiler.stretches(endpoint):
            _, _, distance = self.crossings.closest(stretch.world_start, stretch.world_end,
                                                    zone, polygon, inverse)
            outer = min(distance, stretch.cap)
            for cylinder, contour, _ in self.exclusions.get(zone_key, ()):
                if self.negative_crossings.passes_cylinder(cylinder, stretch.world_start, stretch.world_end):
                    exclusion = self.negative_crossings.distance(stretch.world_start, stretch.world_end, contour)
                    if exclusion is not None:
                        distance = min(distance, exclusion)
            shorter += distance < outer
            results.append(self.write_point(self.compiler, stretch, distance))
        return results, shorter

    def cost(self, points, factor):
        length = 0.
        for a, b in zip(points[:-1], points[1:], strict=True):
            length = self.round(length + self.compiler.shared.distance(a, b))
        return self.bits(length * self.number(factor))

    def plan(self, pair, path_key, delta):
        pair = sorted(pair, key=lambda endpoint: endpoint['side'])
        indices = tuple(entry['graph_index'] for entry in pair)
        assert self.path_nodes[path_key] == indices
        if self.divergent_nodes.intersection(indices):
            raise Refusal('authored and compiled zone bindings differ')
        info = self.path_inputs[indices]
        matrix = info['matrix_bits']
        points = info['local_point_bits']
        if len(points) != 2:
            raise Refusal('only two-point paths are in this preview')
        if not all(len(endpoint['samples']['local_pair_bits']) == 2 and endpoint['matrix_bits'] == matrix
                   for endpoint in pair):
            raise Refusal('path reports disagree')
        if delta[1] != 0. or not all(math.isfinite(d) for d in delta):
            raise Refusal('only finite local horizontal moves are reviewed')
        # Pin the world-Y direction and the affine frame for this profile.
        if [self.number(matrix[i]) for i in (1, 5, 9, 3, 7, 11, 15)] != [0., 1., 0., 0., 0., 0., 1.]:
            raise Refusal('path frame can mix horizontal and vertical movement')
        moved = [self.bits(self.number(word) + change) if change else word
                 for word, change in zip(points[0], delta, strict=True)]
        if moved == points[0]:
            raise Refusal('point bytes did not change')
        edited = [moved, points[1]]
        if moved == points[1]:
            raise Refusal('endpoint duplicates its adjacent point')

        radii = [self.number(endpoint['samples']['radius_bits']) for endpoint in pair]
        mounted_cells = self.path_cells[path_key]
        if self.footprint(points, radii, matrix) != mounted_cells:
            raise Refusal('mount and cache path cells disagree')
        if self.footprint(edited, radii, matrix) != mounted_cells:
            raise Refusal('path cell footprint changed')
        if not all(self.clear_of_circles(candidate, radii, matrix) for candidate in (points, edited)):
            raise Refusal('path can overlap a cached collision circle')

        vectors, positions = [], {}
        shortened = 0
        height = self.height_inputs[pair[0]['height_key']]
        assert height['matrix_bits'] == matrix and height['local_point_bits'] == points
        inverse = self.zone_math.inverse(matrix)
        top, bottom = height['settings']['tolerances']
        low, high = map(self.number, height['band_bits'])
        local_y = [self.number(point[1]) for point in points]
        for side, endpoint in enumerate(pair):
            node = indices[side]
            zone_key = self.nodes[node][0]
            sample = endpoint['samples']
            assert sample['local_pair_bits'] == [points[side], points[1 - side]]
            cached = self.path_records[path_key][side]
            stock_vectors, _ = self.vectors(endpoint, zone_key)
            if list(map(tuple, stock_vectors)) != cached:
                raise Refusal('stock crossing does not reproduce cache')
            if self.compiler.shared.project(cached[0], matrix) != list(self.positions[node]):
                raise Refusal('stock center does not reproduce graph')
            changed = dict(endpoint, samples=dict(sample, local_pair_bits=[edited[side], edited[1 - side]]))
            self.check_zones(endpoint, changed, zone_key)
            changed_vectors, changes = self.vectors(changed, zone_key)
            vectors.append(changed_vectors)
            shortened += changes
            positions[node] = self.compiler.shared.project(vectors[-1][0], matrix)
            if not self.unique_zone(positions[node], zone_key):
                raise Refusal('recomputed transition lacks the same unique interior zone')
            for position in (self.positions[node], positions[node]):
                local = self.compiler.shared.project(position, inverse)
                if not (low <= self.number(position[1]) <= high
                        and min(local_y) - bottom <= self.number(local[1]) <= max(local_y) + top):
                    raise Refusal('transition leaves the path height limits')

        replacements = []
        old_path_cost = self.cost(points, info['cost_factor_bits'])
        new_path_cost = self.cost(edited, info['cost_factor_bits'])
        for key, edge in self.edge_inputs.items():
            source, target, through_path = key
            if source not in positions and target not in positions:
                continue
            if through_path:
                before, after = old_path_cost, new_path_cost
            else:
                factor = self.number(edge['zone_factor_bits'])
                old_source, old_target = self.positions[source], self.positions[target]
                before = self.bits(self.compiler.shared.distance(old_source, old_target) * factor)
                after = self.bits(self.compiler.shared.distance(
                    positions.get(source, old_source), positions.get(target, old_target)) * factor)
            if before != edge['stored_cost_bits']:
                raise Refusal('stock edge weight does not reproduce cache')
            if before != after:
                replacements.append((key, before, after))
        return moved, mounted_cells, vectors, positions, replacements, shortened

    def verify_patch(self, path, vectors, positions, edge_replacements):
        edits = {}
        address = self.path_offsets[path]
        edits[address] = struct.pack('<18I', *(word for side in vectors for vector in side for word in vector))
        for index, words in positions.items():
            edits[self.graph_offsets['positions'][index]] = struct.pack('<3I', *words)
        for key, _, after in edge_replacements:
            edits[self.graph_offsets['edges'][key]] = struct.pack('<I', after)
        changed = bytearray(self.archive)
        restored = {}
        for offset, payload in sorted(edits.items()):
            end = offset + len(payload)
            restored[offset] = changed[offset:end]
            changed[offset:end] = payload

        patched = bytes(changed)
        parsed_vectors, parsed_positions = {}, []
        self.scan_paths(patched, self.cache, records=parsed_vectors)
        _, nodes = self.scan_graph(patched, self.graph_bytes, positions=parsed_positions)
        assert nodes == self.nodes
        assert parsed_vectors[path] == tuple([tuple(vector) for vector in side] for side in vectors)
        assert all(record == self.path_records[key] for key, record in parsed_vectors.items() if key != path)
        assert all(point == tuple(positions.get(index, self.positions[index]))
                   for index, point in enumerate(parsed_positions))
        for key, before, after in edge_replacements:
            offset = self.graph_offsets['edges'][key]
            assert struct.unpack_from('<I', self.archive, offset)[0] == before
            assert struct.unpack_from('<I', patched, offset)[0] == after
        touched = set()
        for offset, payload in restored.items():
            end = offset + len(payload)
            touched.update(range(offset, end))
            changed[offset:end] = payload
        assert bytes(changed) == self.archive
        changed_bytes = [at for at, (a, b) in enumerate(zip(self.archive, patched, strict=True)) if a != b]
        assert changed_bytes and set(changed_bytes) <= touched
        return hashlib.sha256(patched).hexdigest(), len(changed_bytes)


def check_refusals(preview, endpoints, identity):
    cases = (
        ((0., 0., 0.), 'point bytes did not change'),
        ((0., 25., 0.), 'only finite local horizontal moves are reviewed'),
        ((25000., 0., 0.), 'path cell footprint changed'),
    )
    for delta, expected in cases:
        try:
            preview.plan(endpoints, identity, delta)
        except Refusal as reason:
            assert str(reason) == expected, (delta, reason)
        else:
            raise AssertionError(f'{delta} unexpectedly accepted')
    return len(cases)


def read_door_paths(root, identity):
    folder = root / 'step4-nav-door-live'
    raw = (folder / 'world-1.jsonl').read_bytes()
    assert raw == (folder / 'world-2.jsonl').read_bytes()
    digest = hashlib.sha256(raw).hexdigest()
    verification = json.loads((folder / 'bindings-verification.json').read_bytes())
    assert digest == verification['all_sectors_report_sha256']
    doors = [json.loads(line)['result'] for line in raw.decode('utf-8-sig').splitlines()]
    assert len(doors) * 2 == verification['repeated_queries_all_loaded_sectors']
    paths = set()
    for result in doors:
        assert result['ok']
        targets = [result.get('door_path')]
        if result.get('marker_area_is_path'):
            targets.append(result['marker_area'])
        for target in targets:
            if target is not None:
                paths.add(identity(f"{target['guid']} / {target['metadata']}")[0])
    return paths, digest


def verified_finding(preview, candidate, identity):
    key, delta, (moved, cells, vectors, positions, weights, shortened) = candidate
    path = identity(key)
    patched_hash, changed_bytes = preview.verify_patch(path, vectors, positions, weights)
    result = dict(
        path=key, local_delta_cm=delta, new_point_bits=moved, cells=sorted(cells),
        old_intersections_bits=preview.path_records[path], new_intersections_bits=vectors,
        node_positions=[dict(index=at, before=preview.positions[at], after=value)
                        for at, value in positions.items()],
        edge_weights=[dict(source=a, target=b, through_path=bool(kind), before=before, after=after)
                      for (a, b, kind), before, after in weights],
        in_memory_xnav_sha256=patched_hash, changed_bytes=changed_bytes,
    )
    if preview.is_world:
        result['shortened_stretches'] = shortened
        result['linked_exclusions'] = [len(preview.exclusions.get(preview.nodes[node][0], ()))
                                       for node in preview.path_nodes[path]]
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--evidence', type=Path, required=True)
    parser.add_argument('--world', choices=('Testlevel', 'World'), default='Testlevel')
    args = parser.parse_args()
    stage = args.evidence
    crossing = runpy.run_path(str(HERE / 'check-navigation-nav-path-zone-crossings.py'))
    root = stage.parent
    path_folder = root / 'step4-nav-path-intersections'
    zone_folder = root / 'step4-nav-zone-geometry'
    paths, path_hash = crossing['read_reports'](path_folder)
    zones, zone_hash = crossing['read_reports'](zone_folder)
    archive = (path_folder / f'{args.world}.xnav').read_bytes()
    assert archive == (zone_folder / f'{args.world}.xnav').read_bytes()
    graph_folder = root / 'step2/area-graph-inputs'
    graph_raw = (graph_folder / 'owners-area-graph-inputs.json').read_bytes()
    assert graph_raw == (graph_folder / 'owners-area-graph-inputs-repeat.json').read_bytes()
    cache, = [cache for cache in paths['caches'] if cache['path'].endswith(f'_{args.world}.xnav')]
    graph_cache, = [item for item in json.loads(graph_raw)['caches'] if item['path'] == cache['path']]
    methods = runpy.run_path(str(HERE / 'check-navigation-area-graph-inputs.py'))
    native = methods['check_code'](args.game, SPANS)
    geometry_inputs = paths['nav_path_geometry']
    preview = Preview(archive, cache, zones['nav_zone_geometry']['zones'],
                      graph_cache['area_graph_inputs'], geometry_inputs['heights'], methods, args.game)
    identity = crossing['identity']
    consumers = Counter()
    if preview.is_world:
        native.extend(methods['check_code'](args.game, crossing['SPANS']))
        doors, door_hash = read_door_paths(root, identity)
        preview.cached_consumers['observed door paths'] = doors
    by_path = {}
    for endpoint in geometry_inputs['caches'][cache['path']]['endpoints']:
        by_path.setdefault(endpoint['height_key'], []).append(endpoint)
    refusals = Counter()
    candidates = []
    by_kind = Counter()
    first_by_kind = {}
    deltas = ((25., 0., 0.), (-25., 0., 0.), (0., 0., 25.), (0., 0., -25.))
    for key, endpoints in by_path.items():
        path = identity(key)
        if preview.is_world:
            dependencies = [kind for kind, guids in preview.cached_consumers.items() if path[0] in guids]
            if dependencies:
                consumers.update(dependencies)
                refusals['path has cached or observed consumers'] += len(deltas)
                continue
        for delta in deltas:
            try:
                result = preview.plan(endpoints, path, delta)
            except Refusal as reason:
                refusals[str(reason)] += 1
                continue
            _, _, _, positions, weights, shortened = result
            changed_positions = sum(preview.positions[at] != tuple(value) for at, value in positions.items())
            if not (changed_positions and any(edge[2] for edge, _, _ in weights)
                    and any(not edge[2] for edge, _, _ in weights)):
                continue
            candidate = (key, delta, result)
            candidates.append(candidate)
            linked = any(preview.nodes[node][0] in preview.exclusions for node in preview.path_nodes[path])
            kind = 'shortens at exclusion' if shortened else (
                'linked exclusions' if linked else 'no linked exclusions')
            by_kind[kind] += 1
            first_by_kind.setdefault(kind, candidate)
    assert candidates, refusals
    key = candidates[0][0]
    findings = verified_finding(preview, candidates[0], identity)
    explicit_refusals = check_refusals(preview, by_path[key], identity(key))
    output = dict(path_survey_sha256=path_hash, zone_survey_sha256=zone_hash,
                  graph_survey_sha256=hashlib.sha256(graph_raw).hexdigest(),
                  archive_sha256=hashlib.sha256(archive).hexdigest(), native=native,
                  eligible_changing_nodes_and_weights=len(candidates), refusals=refusals,
                  explicit_refusals=explicit_refusals, preview=findings)
    if preview.is_world:
        total = len(by_path) * len(deltas)
        output.update(world=args.world, compiled_paths=len(by_path), attempts=total,
                      below_required_changes=total - len(candidates) - refusals.total(),
                      eligible_paths=len({key for key, _, _ in candidates}), eligible_by_kind=by_kind,
                      excluded_consumers=consumers, door_observations_sha256=door_hash,
                      reviewed_candidates={kind: verified_finding(preview, value, identity)
                                           for kind, value in first_by_kind.items()})
    stage.mkdir(parents=True, exist_ok=True)
    (stage / 'verification.json').write_text(json.dumps(output, indent=2) + '\n', encoding='utf-8')
    print(key, findings['local_delta_cm'], f"{len(findings['edge_weights'])} directed edge weights, "
          f"{findings['changed_bytes']} bytes changed in memory")
    if preview.is_world:
        print(f'{len(candidates)} candidates across {output["eligible_paths"]} paths', dict(by_kind))
        print('Refused:', dict(refusals))


if __name__ == '__main__':
    main()
