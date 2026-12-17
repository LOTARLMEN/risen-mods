//! Additional Rev.2045 read layouts for reference assessment only.
//! Knowing the references does not authorize copying/rebinding baked geometry; identity-preserving
//! transfers of a reviewed subset use these layouts through `StrWalk::for_transfer`.
use super::*;
use std::collections::BTreeMap;
use std::ops::Range;
type Result<T> = std::result::Result<T, String>;

pub(crate) fn class_reference_layout(
    strings: &[String],
    class: &str,
    props: &Properties,
    data: &[u8],
) -> Result<Vec<LayoutSite>> {
    layout_at(strings, class, props, data, 0)
}

/// Locate each complete portal record in the shared room/occluder wire layout.
pub(crate) fn spatial_portal_records(
    strings: &[String],
    class: &str,
    data: &[u8],
) -> Result<(u32, Vec<Range<usize>>)> {
    let mut layout = Layout {
        r: Reader::new(data), strings, sites: Vec::new(), depth: 0, cached_boundary: None,
    };
    layout.spatial_cell_prefix(class)?;
    let mut records = Vec::new();
    let version = layout.cell(|range| records.push(range))?;
    if layout.r.remaining() != 0 {
        return Err(format!("{} bytes left", layout.r.remaining()));
    }
    Ok((version, records))
}

/// Capture a serialized cache only while validating its complete reference frame.
/// This does not authorize copying or establish a loaded/rebuilt runtime boundary.
pub(crate) fn class_cached_boundary(strings: &[String], class: &str, data: &[u8]) -> Result<Option<[f32;6]>> {
    if !matches!(class,"eCLightStreaks_PS"|"eCVegetation_PS") {
        return Err("unreviewed boundary cache class".into());
    }
    let mut scan=Layout {r:Reader::new(data),strings,sites:vec![],depth:0,cached_boundary:None};
    scan.class(class)?;
    if scan.r.remaining()!=0 {return Err(format!("{} bytes left",scan.r.remaining()));}
    Ok(scan.cached_boundary)
}

pub(crate) fn visit_streak_polygon_vertices(
    strings: &[String],
    data: &[u8],
    mut visit: impl FnMut([f32; 3]) -> Result<()>,
) -> Result<()> {
    let mut scan = Layout { r: Reader::new(data), strings, sites: Vec::new(), depth: 0, cached_boundary: None };
    scan.light_streaks(Some(&mut visit))?;
    if scan.r.remaining() != 0 {
        return Err(format!("{} bytes left", scan.r.remaining()));
    }
    Ok(())
}

pub(crate) struct VegetationGrid {
    pub version: u16,
    pub node_dimension: f32,
    pub nodes: BTreeMap<u32, [f32; 6]>,
    pub stored_boundary: Option<[f32; 6]>,
}

pub(crate) fn vegetation_grid(strings: &[String], data: &[u8]) -> Result<VegetationGrid> {
    let mut scan = Layout { r: Reader::new(data), strings, sites: Vec::new(), depth: 0, cached_boundary: None };
    let mut nodes = BTreeMap::new();
    let (version, node_dimension) = scan.vegetation(Some(&mut nodes))?;
    if scan.r.remaining() != 0 {
        return Err(format!("{} bytes left", scan.r.remaining()));
    }
    Ok(VegetationGrid { version, node_dimension, nodes, stored_boundary: scan.cached_boundary })
}

fn layout_at(
    strings: &[String],
    class: &str,
    props: &Properties,
    data: &[u8],
    depth: usize,
) -> Result<Vec<LayoutSite>> {
    if depth > 64 {
        return Err("reference accessor nesting exceeds reviewed limit".into());
    }
    if let Ok(sites) = class_layout(strings, class, props, data) {
        return Ok(sites);
    }
    let mut scan = Layout {
        r: Reader::new(data),
        strings,
        sites: vec![],
        depth,
        cached_boundary: None,
    };
    scan.class(class)?;
    if scan.r.remaining() != 0 {
        return Err(format!("{} bytes left", scan.r.remaining()));
    }
    Ok(scan.sites)
}

struct Layout<'a> {
    r: Reader<'a>,
    strings: &'a [String],
    sites: Vec<LayoutSite>,
    depth: usize,
    cached_boundary: Option<[f32;6]>,
}
impl Layout<'_> {
    fn u8(&mut self) -> Result<u8> {
        self.r.u8().map_err(|e| e.msg)
    }
    fn u16(&mut self) -> Result<u16> {
        self.r.u16().map_err(|e| e.msg)
    }
    fn u32(&mut self) -> Result<u32> {
        self.r.u32().map_err(|e| e.msg)
    }
    fn skip(&mut self, bytes: usize) -> Result<()> {
        self.r.bytes(bytes).map(|_| ()).map_err(|e| e.msg)
    }
    fn flag(&mut self) -> Result<bool> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            v => Err(format!("invalid flag {v}")),
        }
    }
    fn version16(&mut self, allowed: &[u16]) -> Result<u16> {
        let v = self.u16()?;
        if allowed.contains(&v) {
            Ok(v)
        } else {
            Err(format!("unreviewed version {v}"))
        }
    }
    fn count(&mut self, stride: usize) -> Result<usize> {
        let n = self.u32()? as usize;
        if n > self.r.remaining() / stride {
            return Err("count exceeds payload".into());
        }
        Ok(n)
    }
    fn array(&mut self, stride: usize) -> Result<()> {
        let n = self.array_count(stride)?;
        self.skip(n * stride)
    }
    fn array_count(&mut self, stride: usize) -> Result<usize> {
        if self.u8()? != 1 {
            return Err("unreviewed array header".into());
        }
        self.count(stride)
    }
    fn value(&mut self, ty: &str) -> Result<()> {
        value_sites(self.strings, ty, &mut self.r, &mut self.sites)
    }
    fn class(&mut self, class: &str) -> Result<()> {
        match class {
            "eCPortalRoom_PS" | "eCOccluder_PS" => {
                self.spatial_cell_prefix(class)?;
                self.cell(|_| {}).map(|_| ())
            }
            "eCVegetation_PS" => self.vegetation(None).map(|_| ()),
            "eCVegetation_Mesh" => self.vegetation_mesh(),
            "eCSpeedTreeBBMesh_PS" => {
                self.version16(&[1])?;
                self.array(16)?;
                self.array(12)?;
                entity_set(&mut self.r)
            }
            "gCSectorPersistence_PS" => {
                self.version16(&[1])?;
                if self.u8()? != 1 {
                    return Err("unreviewed sector array header".into());
                }
                let n = self.count(5)?;
                for _ in 0..n {
                    self.version16(&[1])?;
                    // Sector filenames, not entity names. Registry edits have their own policy.
                    self.value("bCString")?;
                    self.flag()?;
                }
                Ok(())
            }
            "eCLightStreaks_PS" => self.light_streaks(None),
            "eCParticle_PS" => {
                let v = self.version16(&[2, 3])?;
                for stride in [8, 16, 16, 20, 16] {
                    self.scale(stride)?;
                }
                // Version 2 has a discarded legacy byte block after the curves.
                if v == 2 {
                    let legacy = self.u32()?;
                    let n = self.u32()? as usize;
                    // One stock Testlevel_Philipp_02 record declares 45 bytes but retains 38.
                    // Native discards this buffer, never resolving entities/strings from it.
                    // Recognize only the exact reviewed tail; do not repair it or permit a
                    // general truncated-blob fallback. StrWalk still refuses this record.
                    const STOCK_TAIL: &[u8] = &[
                        1, 0, 0, 0, 0x87, 0, 0, 0, 0xfa, 0x43, 0, 0, 0xfa, 0x43, 0, 0, 0x7a, 0x44,
                        0, 0, 0x7a, 0x44, 0, 0, 0x80, 0x3f, 0, 0, 0x80, 0x3f, 0, 0, 0x80, 0x3f, 0,
                        0, 0x80, 0x3f,
                    ];
                    if legacy == 2 && n == 45 && self.r.remaining() == STOCK_TAIL.len() {
                        if self.r.bytes(STOCK_TAIL.len()).map_err(|e| e.msg)? != STOCK_TAIL {
                            return Err("unreviewed truncated particle tail".into());
                        }
                    } else {
                        self.skip(n)?;
                    }
                }
                Ok(())
            }
            _ => Err(format!("unknown class {class}")),
        }
    }
    fn scale(&mut self, stride: usize) -> Result<()> {
        let version = self.u32()?;
        let bytes = self.u32()? as usize;
        if version == 1 {
            if bytes != 0 {
                let n = self.count(stride)?;
                if bytes != n * stride {
                    return Err("particle curve byte count differs".into());
                }
                self.skip(bytes)?;
            }
        } else {
            // Native scale readers discard legacy blobs without interpreting their contents.
            self.skip(bytes)?;
        }
        Ok(())
    }
    fn bsp(&mut self, depth: usize) -> Result<()> {
        if depth > 128 {
            return Err("BSP depth exceeds reviewed limit".into());
        }
        if self.u32()? != 0x4e505342 {
            return Err("invalid BSP magic".into());
        }
        self.version16(&[1])?;
        self.skip(32)?; // plane and sphere, including retained uninitialized numeric bytes
        if self.u8()? != 1 {
            return Err("unreviewed polygon array header".into());
        }
        let n = self.count(128)?;
        self.skip(n * 128)?; // plane, nine points, signed valid-point count
        self.flag()?;
        if self.flag()? {
            self.bsp(depth + 1)?;
        }
        if self.flag()? {
            self.bsp(depth + 1)?;
        }
        Ok(())
    }
    fn portal(&mut self) -> Result<()> {
        let v = self.version16(&[1, 2, 3])?;
        self.skip(60)?; // four points and normal
        self.value("eCEntityProxy")?;
        if v > 1 {
            self.skip(24)?;
        } // older native versions recompute the box
        if v > 2 {
            self.skip(4)?;
        } // older native versions recompute area
        Ok(())
    }
    fn cell(&mut self, mut record: impl FnMut(Range<usize>)) -> Result<u32> {
        let v = self.u32()?;
        if !matches!(v, 2..=4) {
            return Err(format!("unreviewed portal cell version {v}"));
        }
        if self.u8()? != 1 {
            return Err("unreviewed portal array header".into());
        }
        let n = self.count(65)?;
        for _ in 0..n {
            let start = self.r.pos();
            self.portal()?;
            record(start..self.r.pos());
        }
        Ok(v)
    }

    fn spatial_cell_prefix(&mut self, class: &str) -> Result<()> {
        match class {
            "eCPortalRoom_PS" => self.room_cell_prefix(),
            "eCOccluder_PS" => self.occluder_cell_prefix(),
            _ => Err("unreviewed spatial portal class".into()),
        }
    }

    fn room_cell_prefix(&mut self) -> Result<()> {
        let version = self.u32()?;
        if !matches!(version, 3 | 4) {
            return Err(format!("unreviewed portal room version {version}"));
        }
        self.skip(24)?;
        if self.flag()? {
            self.bsp(0)?;
        }
        if version == 3 {
            self.u16()?;
            self.skip(24)?;
            self.flag()?;
            let n = self.count(260)?;
            self.skip(n * 260)?;
            self.skip(6)?;
            let n = self.u16()? as usize;
            self.skip(n * 2)?;
        }
        Ok(())
    }
    fn occluder_cell_prefix(&mut self) -> Result<()> {
        let version = self.u32()?;
        match version {
            2 | 3 => {
                self.skip(24)?;
                if version == 2 {
                    self.skip(4)?;
                } else {
                    self.array(32)?;
                }
                self.array(12)?;
                self.array(44)?;
                self.array(if version == 2 { 16 } else { 20 })
            }
            _ => Err(format!("unreviewed occluder version {version}")),
        }
    }
    fn object(&mut self) -> Result<()> {
        self.u16()?;
        if !self.flag()? {
            return Ok(());
        }
        self.skip(3)?;
        let class_slot = self.r.pos();
        let index = self.u16()? as usize;
        let class = self
            .strings
            .get(index)
            .ok_or("invalid accessor class index")?;
        self.sites.push(LayoutSite::string(class_slot));
        self.skip(7)?;
        let bytes = self.u32()? as usize;
        let start = self.r.pos();
        let data = self.r.bytes(bytes).map_err(|e| e.msg)?;
        let mut sub = Reader::new(data);
        let props = Properties::read(&mut sub).map_err(|e| e.msg)?;
        let raw_at = sub.pos();
        let mut sites = vec![];
        props_sites(self.strings, &mut Reader::new(data), &mut sites)?;
        self.sites
            .extend(sites.into_iter().map(|s| s.shifted(start)));
        let sites = layout_at(self.strings, class, &props, &data[raw_at..], self.depth + 1)?;
        self.sites
            .extend(sites.into_iter().map(|s| s.shifted(start + raw_at)));
        Ok(())
    }
    fn light_streaks(&mut self, mut visit: Option<&mut dyn FnMut([f32; 3]) -> Result<()>>) -> Result<()> {
        self.version16(&[1])?;
        let polygons = self.count(29)?;
        for _ in 0..polygons {
            self.skip(24)?;
            let vertices = self.array_count(12)?;
            if let Some(visit) = &mut visit {
                for _ in 0..vertices {
                    visit(self.r.f32s::<3>().map_err(|e| e.msg)?)?;
                }
            } else {
                self.skip(vertices * 12)?;
            }
        }
        self.cached_boundary = Some(self.r.f32s::<6>().map_err(|e| e.msg)?);
        Ok(())
    }
    fn vegetation_mesh(&mut self) -> Result<()> {
        let v = self.version16(&[2, 3])?;
        self.skip(12)?; // mesh number and date
        self.value("bCString")?;
        if v == 2 {
            self.skip(24)?;
            for stride in [12, 12, 8, 4] {
                self.array(stride)?;
            }
        }
        Ok(())
    }
    fn vegetation(&mut self, mut v1_nodes: Option<&mut BTreeMap<u32, [f32; 6]>>) -> Result<(u16, f32)> {
        self.version16(&[3])?;
        if self.u8()? != 1 {
            return Err("unreviewed vegetation names header".into());
        }
        let n = self.count(4)?;
        for _ in 0..n {
            self.version16(&[0, 1])?;
            self.value("bCString")?;
        }
        self.u32()?; // native mesh allocation capacity, followed by accessor count
        let n = self.count(3)?;
        for _ in 0..n {
            self.object()?;
        }
        let grid = self.version16(&[1, 2])?;
        let node_dimension = self.r.f32().map_err(|e| e.msg)?;
        let slots = if v1_nodes.is_some() {
            Some(vegetation_grid_slots(&mut self.r)?)
        } else {
            self.skip(16)?; // integer rect
            None
        };
        let n = self.count(34)?;
        for _ in 0..n {
            let slot = self.u32()?;
            self.version16(&[1])?;
            if slots.is_some_and(|slots| slot >= slots) {
                return Err("Vegetation node index outside grid".into());
            }
            if let (1, Some(nodes)) = (grid, &mut v1_nodes) {
                // The reader reuses an occupied slot and overwrites the node's box.
                nodes.insert(slot, self.r.f32s::<6>().map_err(|e| e.msg)?);
            } else {
                self.skip(24)?;
            }
            let n = self.count(44)?;
            self.skip(n * 44)?;
        }
        if grid > 1 {
            self.cached_boundary=Some(self.r.f32s::<6>().map_err(|e|e.msg)?);
        }
        Ok((grid, node_dimension))
    }
}

fn vegetation_grid_slots(reader: &mut Reader<'_>) -> Result<u32> {
    let mut read = || reader.i32().map_err(|e| e.msg);
    let [left, top, right, bottom] = [read()?, read()?, read()?, read()?];
    if left > right || top > bottom {
        return Ok(0);
    }
    let width = right.checked_sub(left).ok_or("Vegetation grid width overflows")?;
    let height = bottom.checked_sub(top).ok_or("Vegetation grid height overflows")?;
    let slots = width.checked_mul(height).ok_or("Vegetation grid slot count overflows")? as u32;
    // ResizeGrid passes the byte size for the pointer array as a 32-bit value.
    (slots + 4).checked_mul(8).ok_or("Vegetation grid allocation size overflows")?;
    Ok(slots)
}
