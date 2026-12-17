use crate::{
    bin_io::{Reader, Result as ReadResult},
    lrent::PropertyId,
    props::{ClassData, PropertyObject},
};

/// An ordered snapshot of the serialized links in one portal cell.
#[derive(Debug)]
pub struct StoredPortalCell<'a> {
    pub version: u32,
    pub links: Vec<StoredPortalLink<'a>>,
}

/// A serialized link and its original bytes. Optional fields depend on the wire version.
#[derive(Debug)]
pub struct StoredPortalLink<'a> {
    pub version: u16,
    pub points: [[f32; 3]; 4],
    pub normal: [f32; 3],
    pub proxy_version: u16,
    pub proxy_flag: u8,
    pub target: Option<PropertyId>,
    pub stored_box: Option<[f32; 6]>,
    pub stored_area: Option<f32>,
    pub wire: &'a [u8],
}

/// Inspect links after validating the complete room or occluder frame.
/// Retain every record, including historically missing fields and unresolved proxies.
pub fn stored_portal_cell<'a>(
    object: &'a PropertyObject,
    strings: &[String],
) -> Result<StoredPortalCell<'a>, String> {
    let body = object.body.as_ref().ok_or("missing portal cell body")?;
    let ClassData::Raw(raw) = &body.data else {
        return Err("portal cell data is not raw".into());
    };
    let mut reader = Reader::new(raw);
    if reader.u32().map_err(|error| error.to_string())? != u32::from(body.class_version) {
        return Err("portal cell outer/payload version mismatch".into());
    }
    let (version, records) =
        crate::strs::spatial_portal_records(strings, object.class(strings), raw)?;
    let links = records
        .into_iter()
        .map(|range| read_link(&raw[range]))
        .collect::<ReadResult<_>>()
        .map_err(|error| error.to_string())?;
    Ok(StoredPortalCell { version, links })
}

fn read_link(wire: &[u8]) -> ReadResult<StoredPortalLink<'_>> {
    let mut reader = Reader::new(wire);
    let version = reader.u16()?;
    let mut points = [[0.; 3]; 4];
    for point in &mut points {
        *point = reader.f32s()?;
    }
    let normal = reader.f32s()?;
    let proxy_version = reader.u16()?;
    let proxy_flag = reader.u8()?;
    let target = (proxy_flag != 0)
        .then(|| PropertyId::read(&mut reader))
        .transpose()?;
    let stored_box = (version > 1).then(|| reader.f32s()).transpose()?;
    let stored_area = (version > 2).then(|| reader.f32()).transpose()?;
    debug_assert_eq!(reader.remaining(), 0);
    Ok(StoredPortalLink {
        version,
        points,
        normal,
        proxy_version,
        proxy_flag,
        target,
        stored_box,
        stored_area,
        wire,
    })
}

/// Calculate the box the historical reader and the current writer derive from the four points.
/// Preserve the first point's sign when equal coordinates include signed zero.
pub fn portal_point_box(points: &[[f32; 3]; 4]) -> Option<[f32; 6]> {
    if !points.iter().flatten().all(|value| value.is_finite()) {
        return None;
    }
    let mut bounds = [
        f32::MAX,
        f32::MAX,
        f32::MAX,
        -f32::MAX,
        -f32::MAX,
        -f32::MAX,
    ];
    for point in points {
        for (axis, &value) in point.iter().enumerate() {
            if value < bounds[axis] {
                bounds[axis] = value;
            }
            if value > bounds[axis + 3] {
                bounds[axis + 3] = value;
            }
        }
    }
    Some(bounds)
}

/// Calculate the legacy reader's area in supplied point order. Native uses two triangles
/// across diagonal 0–2 and evaluates Heron's formula in single precision.
pub fn portal_point_area([a, b, c, d]: &[[f32; 3]; 4]) -> Option<f32> {
    fn length(a: &[f32; 3], b: &[f32; 3]) -> f32 {
        let [x, y, z] = std::array::from_fn(|axis| a[axis] - b[axis]);
        ((x * x + y * y) + z * z).sqrt()
    }
    let diagonal = length(c, a);
    let area = triangle_edge_area(length(a, d), length(d, c), diagonal)
        + triangle_edge_area(length(b, a), length(c, b), diagonal);
    area.is_finite().then_some(area)
}

pub(super) fn triangle_edge_area(first: f32, second: f32, third: f32) -> f32 {
    let half = ((second + first) + third) * 0.5;
    (((half - first) * half) * (half - second) * (half - third)).sqrt()
}
