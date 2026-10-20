//! Fixed navigation/water records. Wire fields with unconfirmed semantics keep neutral names.
use super::*;
use crate::bin_io::{ParseError, Reader};

#[derive(Debug, Clone, PartialEq)]
pub struct Routine {
    pub name: String,
    pub working_point: Option<PropertyId>,
    pub relaxing_point: Option<PropertyId>,
    pub sleeping_point: Option<PropertyId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VisitedNavCluster {
    pub tag: i32,
    pub position: [f32; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrailElement {
    pub position: [f32; 3],
    pub rotation: [f32; 4],
    pub tag: i32,
    pub marker: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WaterFields {
    pub vector0: [f32; 3],
    pub points: Vec<[f32; 3]>,
    pub scalar: f32,
    pub vector1: [f32; 3],
    pub vector2: [f32; 4],
}

fn parse<T>(ty: &str, result: std::result::Result<T, ParseError>) -> Result<T> {
    result.map_err(|e| error(ty, e.to_string()))
}

fn proxy_size(ty: &str, r: &mut Reader<'_>) -> Result<()> {
    parse(ty, r.bytes(2))?;
    if flag(ty, parse(ty, r.u8())?)? {
        parse(ty, r.bytes(20))?;
    }
    Ok(())
}

fn points_end(ty: &str, bytes: &[u8]) -> Result<usize> {
    let mut r = Reader::new(bytes);
    if flag(ty, parse(ty, r.u8())?)? {
        let count = parse(ty, r.u32())? as usize;
        if count > r.remaining() / 12 {
            return Err(error(ty, "water point count exceeds payload"));
        }
        parse(ty, r.bytes(count * 12))?;
    }
    Ok(r.pos())
}

pub(super) fn wire_size(ty: &str, bytes: &[u8]) -> Result<usize> {
    let mut r = Reader::new(bytes);
    match Kind::of(ty) {
        Kind::Routine => {
            parse(ty, r.bytes(4))?;
            for _ in 0..3 {
                proxy_size(ty, &mut r)?;
            }
        }
        Kind::WaterSubZone => {
            if parse(ty, r.u16())? >= 2 {
                parse(ty, r.bytes(12))?;
                let n = points_end(ty, &bytes[r.pos()..])?;
                parse(ty, r.bytes(n + 32))?;
            }
        }
        Kind::VisitedNavCluster => {
            parse(ty, r.bytes(16))?;
        }
        Kind::TrailElement => {
            parse(ty, r.bytes(33))?;
        }
        _ => return Err(error(ty, "unsupported structured value")),
    }
    Ok(r.pos())
}

pub(super) fn decode(ty: &str, bytes: &[u8], context: &DecodeContext<'_>) -> Result<Value> {
    size(ty, bytes, wire_size(ty, bytes)?)?;
    Ok(match Kind::of(ty) {
        Kind::Routine => {
            let name = string(
                context.strings,
                u16::from_le_bytes(bytes[2..4].try_into().unwrap()),
                ty,
            )?;
            let mut offset = 4;
            let mut ids = Vec::with_capacity(3);
            for _ in 0..3 {
                let n = element_size("eCEntityProxy", &bytes[offset..], false)?;
                let Value::EntityProxy(id) =
                    decode_at("eCEntityProxy", &bytes[offset..offset + n], context, 0)?
                else {
                    unreachable!()
                };
                ids.push(id);
                offset += n;
            }
            Value::Routine(Routine {
                name,
                working_point: ids[0],
                relaxing_point: ids[1],
                sleeping_point: ids[2],
            })
        }
        Kind::VisitedNavCluster => Value::VisitedNavCluster(VisitedNavCluster {
            tag: i32::from_le_bytes(bytes[..4].try_into().unwrap()),
            position: floats(ty, &bytes[4..])?,
        }),
        Kind::TrailElement => {
            let pose = floats::<7>(ty, &bytes[..28])?;
            Value::TrailElement(TrailElement {
                position: pose[..3].try_into().unwrap(),
                rotation: pose[3..].try_into().unwrap(),
                tag: i32::from_le_bytes(bytes[28..32].try_into().unwrap()),
                marker: bytes[32],
            })
        }
        Kind::WaterSubZone => {
            let version = u16::from_le_bytes(bytes[..2].try_into().unwrap());
            if version < 2 {
                Value::WaterSubZone(None)
            } else {
                let n = points_end(ty, &bytes[14..])?;
                let point_bytes = &bytes[14..14 + n];
                let mut points = Vec::new();
                if point_bytes[0] == 1 {
                    for p in point_bytes[5..].chunks_exact(12) {
                        points.push(floats(ty, p)?);
                    }
                }
                let tail = floats::<8>(ty, &bytes[14 + n..])?;
                Value::WaterSubZone(Some(WaterFields {
                    vector0: floats(ty, &bytes[2..14])?,
                    points,
                    scalar: tail[0],
                    vector1: tail[1..4].try_into().unwrap(),
                    vector2: tail[4..].try_into().unwrap(),
                }))
            }
        }
        _ => return Err(error(ty, "unsupported structured value")),
    })
}

pub(super) fn encode(
    ty: &str,
    original: &[u8],
    before: &Value,
    value: &Value,
    pool: &mut StringPool<'_>,
) -> Result<Vec<u8>> {
    let bad = || {
        error(
            ty,
            "value does not match the declared structured type/version",
        )
    };
    let mut bytes = Vec::new();
    match (Kind::of(ty), before, value) {
        (Kind::Routine, Value::Routine(old), Value::Routine(next)) => {
            bytes.extend_from_slice(&original[..2]);
            let name = encode_at(
                "bCString",
                &original[2..4],
                &Value::String(old.name.clone()),
                &Value::String(next.name.clone()),
                pool,
                None,
                0,
            )?;
            bytes.extend_from_slice(&name);
            let mut offset = 4;
            for (a, b) in [old.working_point, old.relaxing_point, old.sleeping_point]
                .into_iter()
                .zip([next.working_point, next.relaxing_point, next.sleeping_point])
            {
                let n = element_size("eCEntityProxy", &original[offset..], false)?;
                bytes.extend_from_slice(&encode_at(
                    "eCEntityProxy",
                    &original[offset..offset + n],
                    &Value::EntityProxy(a),
                    &Value::EntityProxy(b),
                    pool,
                    None,
                    0,
                )?);
                offset += n;
            }
        }
        (Kind::VisitedNavCluster, _, Value::VisitedNavCluster(next)) => {
            bytes.extend_from_slice(&next.tag.to_le_bytes());
            put_floats(ty, &mut bytes, &next.position)?;
        }
        (Kind::TrailElement, _, Value::TrailElement(next)) => {
            put_floats(ty, &mut bytes, &next.position)?;
            put_floats(ty, &mut bytes, &next.rotation)?;
            bytes.extend_from_slice(&next.tag.to_le_bytes());
            bytes.push(next.marker);
        }
        (Kind::WaterSubZone, Value::WaterSubZone(old), Value::WaterSubZone(next)) => {
            if old.is_some() != next.is_some() {
                return Err(bad());
            }
            bytes.extend_from_slice(&original[..2]);
            if let Some(next) = next {
                put_floats(ty, &mut bytes, &next.vector0)?;
                let end = points_end(ty, &original[14..])?;
                let old_points = &original[14..14 + end];
                if next.points.is_empty() && (old_points == [0] || old_points == [1, 0, 0, 0, 0]) {
                    bytes.extend_from_slice(old_points);
                } else {
                    bytes.push(1);
                    bytes.extend_from_slice(
                        &u32::try_from(next.points.len())
                            .map_err(|_| error(ty, "water point count exceeds u32"))?
                            .to_le_bytes(),
                    );
                    for p in &next.points {
                        put_floats(ty, &mut bytes, p)?;
                    }
                }
                put_floats(ty, &mut bytes, &[next.scalar])?;
                put_floats(ty, &mut bytes, &next.vector1)?;
                put_floats(ty, &mut bytes, &next.vector2)?;
            }
        }
        _ => return Err(bad()),
    }
    Ok(bytes)
}
