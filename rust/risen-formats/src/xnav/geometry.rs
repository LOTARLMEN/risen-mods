//! Geometry records in the order used by XNAV v6 WriteLists and ReadLists.

use super::{
    PropertyId, Reader, Result, Writer, ZoneTopology, array_count, read_array, write_array,
};

#[derive(Debug)]
pub struct NegativeZone {
    pub nav_test_result: u32,
    pub world_points: Vec<[f32; 3]>,
    pub radius: f32,
    pub world_radius_offset: [f32; 3],
    pub counterclockwise: bool,
    pub zone_id: PropertyId,
    pub entity_id: PropertyId,
}

#[derive(Debug)]
pub struct CollisionCircle {
    pub world_offsets: Vec<[f32; 3]>,
    pub radii: Vec<f32>,
    pub obstacle_type: u32,
    pub zone_ids: Vec<PropertyId>,
    pub entity_id: PropertyId,
    pub world_y: f32,
}

#[derive(Debug)]
pub struct PreferredPath {
    pub nav_test_result: u32,
    pub entity_id: PropertyId,
    pub world_points: Vec<[f32; 3]>,
    pub point_radii: Vec<f32>,
    pub radius: f32,
    pub world_radius_offset: [f32; 3],
    pub zone_id: PropertyId,
}

#[derive(Debug)]
pub struct Geometry<'a> {
    negative_zones: Vec<NegativeZone>,
    collision_circles: Vec<CollisionCircle>,
    preferred_paths: Vec<PreferredPath>,
    remaining_graph: &'a [u8],
    strings: &'a [String],
}

impl<'a> Geometry<'a> {
    pub(super) fn read(graph: &'a [u8], strings: &'a [String]) -> Result<Self> {
        let mut r = Reader::new(graph);

        // ReadLists follows each geometry array in order and takes its metadata from
        // the same position in the preceding array.
        let zone_results = read_array(&mut r, 4, |r| r.u32())?;
        if array_count(&mut r, 62)? != zone_results.len() {
            return r.err("negative-zone metadata and geometry counts differ");
        }
        let mut negative_zones = Vec::with_capacity(zone_results.len());
        for nav_test_result in zone_results {
            let world_points = read_array(&mut r, 12, |r| r.f32s())?;
            let radius = r.f32()?;
            let world_radius_offset = r.f32s()?;
            let counterclockwise = match r.u8()? {
                0 => false,
                1 => true,
                _ => return r.err("invalid negative-zone winding byte"),
            };
            negative_zones.push(NegativeZone {
                nav_test_result,
                world_points,
                radius,
                world_radius_offset,
                counterclockwise,
                zone_id: PropertyId::read(&mut r)?,
                entity_id: PropertyId::read(&mut r)?,
            });
        }

        let collision_circles = read_array(&mut r, 43, |r| {
            Ok(CollisionCircle {
                world_offsets: read_array(r, 12, |r| r.f32s())?,
                radii: read_array(r, 4, |r| r.f32())?,
                obstacle_type: r.u32()?,
                zone_ids: read_array(r, 20, PropertyId::read)?,
                entity_id: PropertyId::read(r)?,
                world_y: r.f32()?,
            })
        })?;

        let path_metadata = read_array(&mut r, 24, |r| Ok((r.u32()?, PropertyId::read(r)?)))?;
        if array_count(&mut r, 46)? != path_metadata.len() {
            return r.err("preferred-path metadata and geometry counts differ");
        }
        let mut preferred_paths = Vec::with_capacity(path_metadata.len());
        for (nav_test_result, entity_id) in path_metadata {
            preferred_paths.push(PreferredPath {
                nav_test_result,
                entity_id,
                world_points: read_array(&mut r, 12, |r| r.f32s())?,
                point_radii: read_array(&mut r, 4, |r| r.f32())?,
                radius: r.f32()?,
                world_radius_offset: r.f32s()?,
                zone_id: PropertyId::read(&mut r)?,
            });
        }

        Ok(Self {
            negative_zones,
            collision_circles,
            preferred_paths,
            remaining_graph: r.bytes(r.remaining())?,
            strings,
        })
    }

    pub fn negative_zones(&self) -> &[NegativeZone] {
        &self.negative_zones
    }

    pub fn collision_circles(&self) -> &[CollisionCircle] {
        &self.collision_circles
    }

    pub fn preferred_paths(&self) -> &[PreferredPath] {
        &self.preferred_paths
    }

    pub fn remaining_graph(&self) -> &[u8] {
        self.remaining_graph
    }

    /// Inspect the zone topology and check its indices against these geometry arrays.
    pub fn zone_topology(&self) -> Result<ZoneTopology<'a>> {
        ZoneTopology::read(
            self.remaining_graph,
            self.strings,
            [
                self.negative_zones.len(),
                self.collision_circles.len(),
                self.preferred_paths.len(),
            ],
        )
    }

    /// Reassemble the post-grid bytes for round-trip checks.
    pub fn reconstructed_graph(&self) -> Vec<u8> {
        let mut w = Writer::default();
        write_array(&mut w, &self.negative_zones, |w, zone| {
            w.u32(zone.nav_test_result)
        });
        write_array(&mut w, &self.negative_zones, |w, zone| {
            write_array(w, &zone.world_points, |w, point| w.f32s(point));
            w.f32(zone.radius);
            w.f32s(&zone.world_radius_offset);
            w.u8(u8::from(zone.counterclockwise));
            zone.zone_id.write(w);
            zone.entity_id.write(w);
        });
        write_array(&mut w, &self.collision_circles, |w, circle| {
            write_array(w, &circle.world_offsets, |w, point| w.f32s(point));
            write_array(w, &circle.radii, |w, radius| w.f32(*radius));
            w.u32(circle.obstacle_type);
            write_array(w, &circle.zone_ids, |w, id| id.write(w));
            circle.entity_id.write(w);
            w.f32(circle.world_y);
        });
        write_array(&mut w, &self.preferred_paths, |w, path| {
            w.u32(path.nav_test_result);
            path.entity_id.write(w);
        });
        write_array(&mut w, &self.preferred_paths, |w, path| {
            write_array(w, &path.world_points, |w, point| w.f32s(point));
            write_array(w, &path.point_radii, |w, radius| w.f32(*radius));
            w.f32(path.radius);
            w.f32s(&path.world_radius_offset);
            path.zone_id.write(w);
        });
        w.bytes(self.remaining_graph);
        w.buf
    }
}
