//! Compiled navigation map inspection and guarded layer/cache edits (XNAV v6).

use crate::{
    archive::{Archive, StrRef},
    bin_io::{Reader, Result, Writer},
    lrent::{EntityProxy, PropertyId},
};

mod area_graph;
mod circle_clusters;
mod cost_save;
mod geometry;
mod helper_test_results;
mod interaction_bindings;
mod path_cost;
mod path_crossing;
mod path_geometry;
#[cfg(test)]
mod path_geometry_save_tests;
mod path_topology;
mod zone_cost;
mod zone_topology;
pub use area_graph::{AreaGraph, GraphArea, GraphEdge, GraphNode};
pub use circle_clusters::{CircleClusterGroup, CircleClusterRecord, CircleClusters};
pub use cost_save::{CostPlan as PathCostPlan, CostPlan as PathGeometryPlan, CostPlan as ZoneCostPlan};
pub use geometry::{CollisionCircle, Geometry, NegativeZone, PreferredPath};
pub use helper_test_results::{HelperTestRecord, HelperTestResults};
pub use interaction_bindings::{InteractionBinding, InteractionBindings};
pub use path_cost::plan_path_cost;
pub use path_geometry::{
    plan_monastery_path_endpoint_move, plan_monastery_path_endpoint_moves,
    plan_testlevel_path_endpoint_move,
};
pub use path_topology::{PathIntersection, PathRecord, PathTopology};
pub use zone_cost::plan_zone_cost;
pub use zone_topology::{ZoneLinks, ZoneTopology};

#[cfg(test)]
pub(crate) use path_cost::tests::cache as path_cost_fixture_cache;

pub const SIGNATURE: &str = "GE3-NAV-MAP";
pub const LIST_CLASSES: [&str; 6] = [
    "gCNavZone_PS",
    "gCNavPath_PS",
    "gCPrefPath_PS",
    "gCNegZone_PS",
    "gCCollisionCircle_PS",
    "gCInteraction_PS",
];

pub(crate) fn cache_path(world: &str) -> String {
    let basename = world.rsplit('/').next().unwrap().trim_end_matches(".wrl");
    format!("data/compiled/navigation/compiled_navigation_{basename}.xnav")
}

struct Complete<'a> {
    grid: Grid<'a>,
    zones: ZoneTopology<'a>,
    paths: PathTopology<'a>,
    graph: AreaGraph<'a>,
    graph_offset: usize,
}

fn complete(archive: &Archive) -> Result<Complete<'_>> {
    let grid = Grid::read(archive)?;
    let geometry = grid.geometry()?;
    let zones = geometry.zone_topology()?;
    let circles = zones.circle_clusters()?;
    let paths = circles.path_topology()?;
    let interactions = paths.interaction_bindings()?;
    let helpers = interactions.helper_test_results()?;
    let graph = helpers.area_graph()?;
    let graph_bytes = helpers.remaining_graph();
    if !graph.remaining_graph().is_empty()
        || graph.reconstructed_graph() != graph_bytes
        || grid.reconstructed_body() != archive.body
    {
        return Reader::new(graph_bytes)
            .err("compiled navigation archive does not round-trip exactly");
    }
    Ok(Complete {
        grid,
        zones,
        paths,
        graph,
        graph_offset: archive.body.len() - graph_bytes.len(),
    })
}

pub(crate) fn validate_complete(bytes: &[u8]) -> Result<()> {
    let archive = Archive::read(bytes)?;
    complete(&archive)?;
    if archive.write() != bytes {
        return Reader::new(bytes).err("compiled navigation container does not round-trip exactly");
    }
    Ok(())
}

pub(crate) fn check_path_binding(
    bytes: &[u8],
    id: PropertyId,
    endpoints: [PropertyId; 2],
) -> crate::document::Result<()> {
    let archive = Archive::read(bytes)?;
    let cache = complete(&archive)?;
    if archive.write() != bytes {
        return Err("mounted navigation archive does not round-trip exactly".into());
    }
    path_cost::check_path_grid(&cache.grid, id)?;
    path_cost::cached_path(&cache.paths, id)?;
    path_cost::check_path_endpoints(&cache.graph, id, endpoints)?;
    Ok(())
}

#[derive(Debug)]
pub struct Header {
    pub version: u32,
    pub reserved: u32,
    pub date: [u8; 8],
    pub registered_counts: [u32; 6],
}

#[derive(Debug)]
pub struct Cell {
    pub zones: Vec<EntityProxy>,
    pub paths: Vec<EntityProxy>,
}

#[derive(Debug)]
pub struct Grid<'a> {
    header: Header,
    columns: Vec<Vec<Cell>>,
    // The native stream uses min X, max X, min Z, max Z, cell width X, cell width Z.
    parameters: [f32; 6],
    remaining_graph: &'a [u8],
    strings: &'a [String],
}

impl<'a> Grid<'a> {
    pub fn read(archive: &'a Archive) -> Result<Self> {
        let mut reader = Reader::new(&archive.body);
        if archive.version != 1 || archive.table_version != 1 {
            return reader.err("unsupported compiled navigation archive version");
        }
        if reader.bytes(SIGNATURE.len())? != SIGNATURE.as_bytes() {
            return reader.err("bad compiled navigation signature");
        }
        let version = reader.u32()?;
        if version != 6 {
            return reader.err(format!("unsupported compiled navigation version {version}"));
        }
        let reserved = reader.u32()?;
        let date = reader.array()?;
        let mut registered_counts = [0; 6];
        for count in &mut registered_counts {
            *count = reader.u32()?;
        }

        let column_count = array_count(&mut reader, 5)?;
        let mut columns = Vec::with_capacity(column_count);
        for _ in 0..column_count {
            let cell_count = array_count(&mut reader, 10)?;
            let mut column = Vec::with_capacity(cell_count);
            for _ in 0..cell_count {
                let zones = read_proxies(&mut reader)?;
                let paths = read_proxies(&mut reader)?;
                column.push(Cell { zones, paths });
            }
            columns.push(column);
        }
        let parameters = reader.f32s()?;
        let remaining_graph = reader.bytes(reader.remaining())?;
        let header = Header {
            version,
            reserved,
            date,
            registered_counts,
        };
        Ok(Self {
            header,
            columns,
            parameters,
            remaining_graph,
            strings: &archive.strings,
        })
    }

    pub fn columns(&self) -> &[Vec<Cell>] {
        &self.columns
    }

    pub fn header(&self) -> &Header {
        &self.header
    }

    pub fn parameters(&self) -> [f32; 6] {
        self.parameters
    }

    pub fn remaining_graph(&self) -> &[u8] {
        self.remaining_graph
    }

    /// Inspect the geometry records immediately after the spatial grid.
    pub fn geometry(&self) -> Result<Geometry<'a>> {
        Geometry::read(self.remaining_graph, self.strings)
    }

    /// Look up the compiled cell candidates at a world X/Z position in centimeters.
    /// This matches the indexed branch's truncation and edge clamping. Entity resolution,
    /// geometric tests and the engine's full-list fallback are separate operations.
    pub fn cell_at(&self, [x, z]: [f32; 2]) -> Option<([usize; 2], &Cell)> {
        let [min_x, _, min_z, _, width_x, width_z] = self.parameters;
        let x = cell_index(x, min_x, width_x, self.columns.len())?;
        let z = cell_index(z, min_z, width_z, self.columns.first()?.len())?;
        Some(([x, z], self.columns[x].get(z)?))
    }

    /// Enumerate the registered grid footprint for a two-point path in world coordinates.
    /// Registration clips the rectangle at the grid edges. Point queries use `cell_at`.
    pub fn path_cells(&self, points: [[f32; 3]; 2], radii: [f32; 2]) -> Option<Vec<[usize; 2]>> {
        let [min_x, _, min_z, _, width_x, width_z] = self.parameters;
        if !points.iter().flatten().all(|value| value.is_finite())
            || !radii.iter().all(|value| value.is_finite() && *value > 0.)
            || self.columns.is_empty()
            || self.columns.iter().any(Vec::is_empty)
        {
            return None;
        }
        let range = |axis: usize, origin, width| {
            let low = (points[0][axis] - radii[0]).min(points[1][axis] - radii[1]);
            let high = (points[0][axis] + radii[0]).max(points[1][axis] + radii[1]);
            Some((
                raw_cell_index(low, origin, width)?,
                raw_cell_index(high, origin, width)?,
            ))
        };
        let (min_x, max_x) = range(0, min_x, width_x)?;
        let (min_z, max_z) = range(2, min_z, width_z)?;
        let x = min_x.max(0) as usize
            ..self
                .columns
                .len()
                .min(max_x.saturating_add(1).max(0) as usize);
        let z_end = max_z.saturating_add(1).max(0) as usize;
        Some(
            x.flat_map(|x| {
                let z = min_z.max(0) as usize..self.columns[x].len().min(z_end);
                z.map(move |z| [x, z])
            })
            .collect(),
        )
    }

    /// Reassemble the inspected prefix and copy the unparsed graph verbatim for round-trip checks.
    pub fn reconstructed_body(&self) -> Vec<u8> {
        let mut writer = Writer::default();
        writer.bytes(SIGNATURE.as_bytes());
        writer.u32(self.header.version);
        writer.u32(self.header.reserved);
        writer.bytes(&self.header.date);
        for count in self.header.registered_counts {
            writer.u32(count);
        }
        write_count(&mut writer, self.columns.len());
        for column in &self.columns {
            write_count(&mut writer, column.len());
            for cell in column {
                for proxies in [&cell.zones, &cell.paths] {
                    write_count(&mut writer, proxies.len());
                    for proxy in proxies {
                        proxy.write(&mut writer);
                    }
                }
            }
        }
        writer.f32s(&self.parameters);
        writer.bytes(self.remaining_graph);
        writer.buf
    }
}

fn array_count(reader: &mut Reader<'_>, minimum_item_size: usize) -> Result<usize> {
    if reader.u8()? != 1 {
        return reader.err("unsupported compiled navigation array marker");
    }
    let count = reader.i32()?;
    if count < 0 || count as usize > reader.remaining() / minimum_item_size {
        return reader.err("compiled navigation array count exceeds remaining data");
    }
    Ok(count as usize)
}

fn read_proxies(reader: &mut Reader<'_>) -> Result<Vec<EntityProxy>> {
    read_array(reader, 3, read_proxy)
}

fn read_proxy(reader: &mut Reader<'_>) -> Result<EntityProxy> {
    let version = reader.u16()?;
    if version != 1 {
        return reader.err("unsupported compiled navigation entity proxy version");
    }
    let id = match reader.u8()? {
        0 => None,
        1 => Some(PropertyId::read(reader)?),
        _ => return reader.err("invalid compiled navigation entity proxy presence byte"),
    };
    Ok(EntityProxy { version, id })
}

fn read_set_proxy(
    r: &mut Reader<'_>,
    strings: &[String],
    expected_classes: &[&str],
) -> Result<(Option<StrRef>, EntityProxy)> {
    if r.u16()? != 1 {
        return r.err("unsupported compiled navigation property-set proxy version");
    }
    let class = match r.u8()? {
        0 => None,
        1 => {
            let reference = StrRef::read(r)?;
            match strings.get(usize::from(reference.0)) {
                Some(name) if expected_classes.contains(&name.as_str()) => Some(reference),
                Some(_) => return r.err("unexpected compiled navigation property-set proxy class"),
                None => {
                    return r
                        .err("compiled navigation property-set proxy string index out of range");
                }
            }
        }
        _ => return r.err("invalid compiled navigation property-set proxy presence byte"),
    };
    Ok((class, read_proxy(r)?))
}

fn write_set_proxy(w: &mut Writer, class: Option<StrRef>, entity: &EntityProxy) {
    w.u16(1);
    w.u8(u8::from(class.is_some()));
    if let Some(class) = class {
        class.write(w);
    }
    entity.write(w);
}

fn write_count(writer: &mut Writer, count: usize) {
    writer.u8(1);
    writer.u32(count as u32);
}

fn read_array<T>(
    reader: &mut Reader<'_>,
    minimum_item_size: usize,
    mut read_item: impl FnMut(&mut Reader<'_>) -> Result<T>,
) -> Result<Vec<T>> {
    let count = array_count(reader, minimum_item_size)?;
    (0..count).map(|_| read_item(reader)).collect()
}

fn write_array<T>(writer: &mut Writer, values: &[T], mut write_item: impl FnMut(&mut Writer, &T)) {
    write_count(writer, values.len());
    for value in values {
        write_item(writer, value);
    }
}

fn read_index(r: &mut Reader<'_>, count: usize, kind: &str) -> Result<u32> {
    let index = r.u32()?;
    if index as usize >= count {
        return r.err(format!(
            "{kind} index {index} out of range for {count} records"
        ));
    }
    Ok(index)
}

fn read_indices(r: &mut Reader<'_>, count: usize, kind: &str) -> Result<Vec<u32>> {
    read_array(r, 4, |r| read_index(r, count, kind))
}

fn cell_index(position: f32, origin: f32, width: f32, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    let index = raw_cell_index(position, origin, width)?;
    Some((index.max(0) as usize).min(last))
}

fn raw_cell_index(position: f32, origin: f32, width: f32) -> Option<i32> {
    if !position.is_finite() || !origin.is_finite() || !width.is_finite() || width <= 0. {
        return None;
    }
    let scaled = (position - origin) / width;
    // CVTTSS2SI yields INT_MIN on overflow.
    Some(if (-2147483648.0..2147483648.0).contains(&scaled) {
        scaled as i32
    } else {
        i32::MIN
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (Archive, usize) {
        let mut w = Writer::default();
        w.bytes(b"GE3-NAV-MAP");
        w.u32(6);
        w.u32(0x4321);
        w.bytes(b"raw date");
        for count in [2, 1, 0, 1, 2, 1] {
            w.u32(count);
        }
        // Two columns of three cells. Only cell [1, 2] has candidates.
        write_count(&mut w, 2);
        for x in 0..2 {
            write_count(&mut w, 3);
            for z in 0..3 {
                if [x, z] == [1, 2] {
                    write_count(&mut w, 2);
                    for byte in [0x42, 0x23] {
                        w.bytes(&[1, 0, 1]);
                        w.bytes(&[byte; 16]);
                        w.u32(7 + u32::from(byte));
                    }
                    write_count(&mut w, 1);
                    w.bytes(&[1, 0, 0]);
                } else {
                    write_count(&mut w, 0);
                    write_count(&mut w, 0);
                }
            }
        }
        w.f32s(&[-100., 0., 200., 217., 50., 6.]);
        let prefix_bytes = w.buf.len();
        w.bytes(&[0xfe, 0x00, 0x19]);
        let archive = Archive {
            version: 1,
            body: w.buf,
            table_version: 1,
            strings: vec![],
        };
        (archive, prefix_bytes)
    }

    #[test]
    fn grid_lookup_keeps_stream_order_and_clamps_native_indices() {
        let (archive, _) = fixture();
        let grid = Grid::read(&archive).unwrap();
        assert_eq!(grid.header().registered_counts, [2, 1, 0, 1, 2, 1]);
        assert_eq!(grid.header().date, *b"raw date");
        assert_eq!(grid.remaining_graph(), &[0xfe, 0x00, 0x19]);
        assert_eq!(grid.reconstructed_body(), archive.body);

        let (indices, cell) = grid.cell_at([-50., 212.]).unwrap();
        assert_eq!(indices, [1, 2]);
        let ids: Vec<_> = cell.zones.iter().map(|proxy| proxy.id.unwrap()).collect();
        assert_eq!(
            ids,
            [
                PropertyId {
                    guid: [0x42; 16],
                    extra: 73
                },
                PropertyId {
                    guid: [0x23; 16],
                    extra: 42
                }
            ]
        );
        assert_eq!(cell.paths[0].id, None);
        for (position, expected) in [
            ([-50.01, 211.99], [0, 1]),
            ([-300., 0.], [0, 0]),
            ([500., 500.], [1, 2]),
            ([f32::MAX, f32::MAX], [0, 0]),
        ] {
            assert_eq!(grid.cell_at(position).unwrap().0, expected);
        }
        assert!(grid.cell_at([f32::NAN, 0.]).is_none());
    }

    #[test]
    fn grid_rejects_unreviewed_markers_counts_and_truncated_prefixes() {
        let (archive, prefix_bytes) = fixture();
        for size in 0..prefix_bytes {
            let mut truncated = archive.clone();
            truncated.body.truncate(size);
            assert!(
                Grid::read(&truncated).is_err(),
                "accepted truncation at {size}"
            );
        }
        for (offset, value) in [(11, 7), (51, 0), (55, 0xff), (116, 0), (123, 2)] {
            let mut malformed = archive.clone();
            assert_ne!(malformed.body[offset], value);
            malformed.body[offset] = value;
            assert!(
                Grid::read(&malformed).is_err(),
                "accepted mutation at {offset}"
            );
        }
        // The prefix can be read independently of the remainder.
        let mut prefix = archive;
        prefix.body.truncate(prefix_bytes);
        assert!(Grid::read(&prefix).unwrap().remaining_graph().is_empty());
    }

    fn geometry_fixture() -> (Archive, usize) {
        let (mut archive, prefix) = fixture();
        archive.body.truncate(prefix);
        let mut w = Writer::default();
        let id = |w: &mut Writer, byte| {
            w.bytes(&[byte; 16]);
            w.u32(u32::from(byte) + 10);
        };
        w.bytes(&[1, 1, 0, 0, 0]);
        w.u32(12);
        w.bytes(&[1, 1, 0, 0, 0, 1, 1, 0, 0, 0]);
        w.f32s(&[1., 2., 3.]);
        w.f32s(&[4., 5., 6., 7.]);
        w.u8(1);
        id(&mut w, 0x11);
        id(&mut w, 0x12);

        w.bytes(&[1, 1, 0, 0, 0, 1, 0, 0, 0, 0, 1, 1, 0, 0, 0]);
        w.u32(0x7fc0_1234);
        w.u32(14);
        w.bytes(&[1, 2, 0, 0, 0]);
        id(&mut w, 0x11);
        id(&mut w, 0x11);
        id(&mut w, 0x13);
        w.f32(-0.);

        w.bytes(&[1, 1, 0, 0, 0]);
        w.u32(15);
        id(&mut w, 0x14);
        w.bytes(&[1, 1, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0]);
        w.f32s(&[8., 9., 10., 11.]);
        id(&mut w, 0x15);
        w.bytes(&[0xde, 0x00, 0xfe]);
        archive.body.extend(w.buf);
        (archive, prefix)
    }

    #[test]
    fn geometry_pairs_metadata_and_preserves_exact_graph_bytes() {
        let (archive, prefix) = geometry_fixture();
        let geometry = Grid::read(&archive).unwrap().geometry().unwrap();
        let [zone] = geometry.negative_zones() else {
            panic!("expected one zone")
        };
        assert_eq!(zone.nav_test_result, 12);
        assert_eq!(zone.world_points, [[1., 2., 3.]]);
        assert_eq!(zone.world_radius_offset, [5., 6., 7.]);
        assert!(zone.counterclockwise);
        assert_eq!(zone.zone_id.guid, [0x11; 16]);
        assert_eq!(zone.entity_id.guid, [0x12; 16]);
        let [circle] = geometry.collision_circles() else {
            panic!("expected one circle")
        };
        assert!(circle.world_offsets.is_empty());
        assert_eq!(circle.radii[0].to_bits(), 0x7fc0_1234);
        assert_eq!(circle.obstacle_type, 14);
        assert_eq!(circle.zone_ids, [zone.zone_id, zone.zone_id]);
        assert_eq!(circle.entity_id.extra, 29);
        assert_eq!(circle.world_y.to_bits(), (-0.0_f32).to_bits());
        let [path] = geometry.preferred_paths() else {
            panic!("expected one path")
        };
        assert_eq!(path.nav_test_result, 15);
        assert_eq!(path.entity_id.guid, [0x14; 16]);
        assert_eq!(path.radius, 8.);
        assert_eq!(path.zone_id.guid, [0x15; 16]);
        assert_eq!(geometry.remaining_graph(), &[0xde, 0, 0xfe]);
        assert_eq!(geometry.reconstructed_graph(), archive.body[prefix..]);
    }

    #[test]
    fn geometry_refuses_bad_framing_without_changing_grid_inspection() {
        let (archive, prefix) = geometry_fixture();
        for end in prefix..archive.body.len() - 3 {
            let mut truncated = archive.clone();
            truncated.body.truncate(end);
            assert!(
                Grid::read(&truncated).unwrap().geometry().is_err(),
                "accepted truncation at {end}"
            );
        }
        for (offset, value, expected) in [
            (0, 0, "array marker"),
            (4, 0xff, "array count"),
            (10, 0, "negative-zone metadata"),
            (47, 2, "winding byte"),
            (210, 0, "preferred-path metadata"),
        ] {
            let mut malformed = archive.clone();
            malformed.body[prefix + offset] = value;
            let error = Grid::read(&malformed).unwrap().geometry().unwrap_err();
            assert!(
                error.msg.contains(expected),
                "unexpected error at {offset}: {error}"
            );
        }
    }

    fn zone_topology_fixture() -> (Archive, usize) {
        let (mut archive, _) = geometry_fixture();
        archive.strings = vec!["gCNavPath_PS".into(), "gCNavZone_PS".into()];
        let prefix = archive.body.len() - 3;
        archive.body.truncate(prefix);
        let mut w = Writer::default();
        write_count(&mut w, 2);
        w.u32(13);
        w.u32(28);
        write_count(&mut w, 2);
        w.bytes(&[1, 0, 1, 1, 0, 1, 0, 1]);
        w.bytes(&[0x45; 16]);
        w.u32(93);
        w.u32(123);
        for indices in [&[0, 0][..], &[0], &[0]] {
            write_array(&mut w, indices, |w, index| w.u32(*index));
        }
        w.bytes(&[1, 0, 0, 1, 0, 0]);
        w.u32(u32::MAX);
        for _ in 0..3 {
            write_count(&mut w, 0);
        }
        w.bytes(&[0xfc, 0x11]);
        archive.body.extend(w.buf);
        (archive, prefix)
    }

    #[test]
    fn zone_topology_keeps_ordered_links_and_both_proxy_presence_fields() {
        let (archive, prefix) = zone_topology_fixture();
        let geometry = Grid::read(&archive).unwrap().geometry().unwrap();
        let topology = geometry.zone_topology().unwrap();
        let [zone, empty] = topology.zones() else {
            panic!("expected two zone records");
        };
        assert_eq!(zone.nav_test_result, 13);
        assert_eq!(zone.net_index, 123);
        assert_eq!(zone.class, Some(crate::archive::StrRef(1)));
        assert_eq!(zone.entity.id.unwrap().guid, [0x45; 16]);
        assert_eq!(zone.entity.id.unwrap().extra, 93);
        assert_eq!(zone.negative_zones, [0, 0]);
        assert_eq!(zone.collision_circles, [0]);
        assert_eq!(zone.preferred_paths, [0]);
        assert_eq!(empty.nav_test_result, 28);
        assert_eq!(empty.net_index, u32::MAX);
        assert_eq!(empty.class, None);
        assert_eq!(empty.entity.id, None);
        assert_eq!(topology.remaining_graph(), &[0xfc, 0x11]);
        assert_eq!(topology.reconstructed_graph(), archive.body[prefix..]);
    }

    #[test]
    fn zone_topology_rejects_bad_proxies_or_indices_and_keeps_geometry_available() {
        let (archive, prefix) = zone_topology_fixture();
        for end in prefix..archive.body.len() - 2 {
            let mut truncated = archive.clone();
            truncated.body.truncate(end);
            let geometry = Grid::read(&truncated).unwrap().geometry().unwrap();
            assert!(
                geometry.zone_topology().is_err(),
                "accepted truncation at {end}"
            );
        }
        for (offset, value, expected) in [
            (14, 1, "topology counts differ"),
            (18, 2, "property-set proxy version"),
            (20, 2, "property-set proxy presence"),
            (21, 0, "proxy class"),
            (21, 2, "string index"),
            (25, 2, "entity proxy presence"),
            (50, 0, "array marker"),
            (55, 1, "negative-zone topology index"),
            (68, 1, "collision-circle topology index"),
            (77, 1, "preferred-path topology index"),
        ] {
            let mut malformed = archive.clone();
            malformed.body[prefix + offset] = value;
            let geometry = Grid::read(&malformed).unwrap().geometry().unwrap();
            let error = geometry.zone_topology().unwrap_err();
            assert!(
                error.msg.contains(expected),
                "unexpected error at {offset}: {error}"
            );
        }
    }
}
