//! Strict collider wire inspection; the separate edit policy permits only existing IsClimbable.
use crate::{
    bin_io::Reader,
    props::{ClassData, PropertyObject},
    value::Value,
};
pub const CLASS: &str = "eCCollisionShape_PS";
pub const SHAPE: &str = "eCCollisionShape";
#[path = "collider/assets.rs"]
mod assets;
pub(crate) use assets::{Asset, Assets};
#[path = "collider/save.rs"]
mod save;
pub(crate) use save::SavePolicy;
#[cfg(test)]
pub(crate) use save::save_tests as fixtures;
pub const PS_FIELDS: &[(&str, &str)] = &[
    ("Group", "bTPropertyContainer<enum eECollisionGroup>"),
    ("Range", "bTPropertyContainer<enum eEPhysicRangeType>"),
    ("DisableCollision", "bool"),
    ("DisableResponse", "bool"),
    ("IgnoredByTraceRay", "bool"),
    ("IsUnique", "bool"),
    ("IsClimbable", "bool"),
    ("HitByProjectile", "bool"),
];
pub const SHAPE_FIELDS: &[(&str, &str)] = &[
    (
        "ShapeType",
        "bTPropertyContainer<enum eECollisionShapeType>",
    ),
    ("Group", "bTPropertyContainer<enum eEShapeGroup>"),
    ("Material", "bTPropertyContainer<enum eEShapeMaterial>"),
    (
        "ShapeAABBAdaptMode",
        "bTPropertyContainer<enum eEShapeAABBAdapt>",
    ),
    ("IgnoredByTraceRay", "bool"),
    ("EnableCCD", "bool"),
    ("OverrideEntityAABB", "bool"),
    ("DisableCollision", "bool"),
    ("DisableResponse", "bool"),
    ("TriggersOnTouch", "bool"),
    ("TriggersOnUntouch", "bool"),
    ("TriggersOnIntersect", "bool"),
    ("SkinWidth", "float"),
    ("IsLazyGenerated", "bool"),
    ("FileVersion", "short"),
];
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColliderLayout {
    Current,
    WithoutProjectile,
    WithoutClimbOrProjectile,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeLayout {
    Current,
    LegacyClimbTarget,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NonfiniteComponent {
    pub offset: usize,
    pub bits: u32,
    pub region: &'static str,
}
#[derive(Debug, Clone)]
pub struct ShapeData {
    pub layout: ShapeLayout,
    pub kind: u32,
    /// Raw OuterAABBLocal coordinates, including the native empty box.
    pub outer_aabb: [f32; 6],
    pub override_entity_aabb: bool,
    /// Raw geometry/cache floats are preserved even when nonfinite; this is not edit approval.
    pub nonfinite: Vec<NonfiniteComponent>,
}
#[derive(Debug, Clone)]
pub struct ColliderData {
    pub layout: ColliderLayout,
    pub shapes: Vec<ShapeData>,
}
fn header(
    o: &PropertyObject,
    strings: &[String],
    class: &str,
    version: u16,
    fields: &[(&str, &str)],
) -> Result<(), String> {
    let bad = || format!("{class}: unreviewed object header/property list/version");
    let b = o.body.as_ref().ok_or_else(bad)?;
    if o.class(strings) != class
        || o.version != 1
        || b.unknown1 != 1
        || b.unknown2 != 1
        || b.unknown3 != 1
        || b.unknown4 != 0
        || b.class_version != version
        || b.unknown5 != 201
        || b.props.version != 201
        || b.props.list.len() != fields.len()
        || !b.props.list.iter().zip(fields).all(|(p, &(name, ty))| {
            strings.get(p.name.0 as usize).map(String::as_str) == Some(name)
                && strings.get(p.ty.0 as usize).map(String::as_str) == Some(ty)
                && p.version == 30
        })
    {
        return Err(bad());
    }
    Ok(())
}
fn floats<const N: usize>(
    r: &mut Reader<'_>,
    region: &'static str,
    out: &mut Vec<NonfiniteComponent>,
) -> Result<[f32; N], String> {
    let mut values = [0.; N];
    for value in &mut values {
        let offset = r.pos();
        let bits = r.u32().map_err(|e| e.to_string())?;
        *value = f32::from_bits(bits);
        if !value.is_finite() {
            out.push(NonfiniteComponent {
                offset,
                bits,
                region,
            });
        }
    }
    Ok(values)
}
pub fn check_collision_shape_schema(
    o: &PropertyObject,
    strings: &[String],
) -> Result<ShapeData, String> {
    let b = o.body.as_ref().ok_or("empty collision shape")?;
    let mut fields = SHAPE_FIELDS.to_vec();
    let layout = if b.props.list.len() == SHAPE_FIELDS.len() + 1 {
        fields.insert(12, ("EnabledAsClimbTarget", "bool"));
        ShapeLayout::LegacyClimbTarget
    } else {
        ShapeLayout::Current
    };
    header(o, strings, SHAPE, 74, &fields)?;
    super::validate_object(o, strings)?;
    let Value::Enum { value: kind, .. } =
        b.props.list[0].typed(strings).map_err(|e| e.to_string())?
    else {
        return Err("collision shape has no typed ShapeType".into());
    };
    let ClassData::Raw(raw) = &b.data else {
        return Err("collision shape class data must be raw".into());
    };
    let mut r = Reader::new(raw);
    if r.u16().map_err(|e| e.to_string())? != 74 {
        return Err("unreviewed collision shape wire version".into());
    }
    let mut nonfinite = Vec::new();
    match kind {
        1 | 6 => {
            let index = r.u16().map_err(|e| e.to_string())?;
            if strings.get(index as usize).is_none() {
                return Err("invalid collision mesh string".into());
            }
            r.u16().map_err(|e| e.to_string())?; // Resource index; no resource resolution implied.
        }
        3 => {
            floats::<15>(&mut r, "box", &mut nonfinite)?;
        }
        4 => {
            floats::<14>(&mut r, "capsule", &mut nonfinite)?;
        }
        5 => {
            floats::<4>(&mut r, "sphere", &mut nonfinite)?;
        }
        _ => return Err(format!("unreviewed collision ShapeType {kind}")),
    }
    if r.u16().map_err(|e| e.to_string())? != 1 {
        return Err("unreviewed collision ObjectRefBase version".into());
    }
    let outer_aabb = floats(&mut r, "outer_aabb", &mut nonfinite)?;
    floats::<3>(&mut r, "last_position", &mut nonfinite)?;
    if r.remaining() != 0 {
        return Err("bytes after collision shape wire".into());
    }
    Ok(ShapeData {
        layout,
        kind,
        outer_aabb,
        override_entity_aabb: b.props.list[6].value == [1],
        nonfinite,
    })
}
pub fn check_collider_schema(
    o: &PropertyObject,
    strings: &[String],
) -> Result<ColliderData, String> {
    let b = o.body.as_ref().ok_or("empty collision PS")?;
    let (layout, count) = match b.props.list.len() {
        8 => (ColliderLayout::Current, 8),
        7 => (ColliderLayout::WithoutProjectile, 7),
        6 => (ColliderLayout::WithoutClimbOrProjectile, 6),
        _ => return Err("unreviewed collision PS property list".into()),
    };
    header(o, strings, CLASS, 63, &PS_FIELDS[..count])?;
    super::validate_object(o, strings)?;
    let ClassData::Raw(raw) = &b.data else {
        return Err("collision PS class data must be raw".into());
    };
    let mut r = Reader::new(raw);
    if r.u16().map_err(|e| e.to_string())? != 63 {
        return Err("unreviewed collision PS wire version".into());
    }
    let count = r.u32().map_err(|e| e.to_string())? as usize;
    if count > r.remaining() / 3 {
        return Err("invalid collision shape count".into());
    }
    let mut shapes = Vec::with_capacity(count);
    for _ in 0..count {
        let shape = PropertyObject::read(&mut r, strings).map_err(|e| e.to_string())?;
        shapes.push(check_collision_shape_schema(&shape, strings)?);
    }
    if r.remaining() != 0 {
        return Err("bytes after collision PS wire".into());
    }
    Ok(ColliderData { layout, shapes })
}

/// Accepted value/wire policy only. Owner, creator, geometry/resource and final-save eligibility
/// are separate; this function does not enable a structural replacement profile.
pub fn check_collider_values(
    before: &PropertyObject,
    after: &PropertyObject,
    strings: &[String],
) -> Result<Vec<&'static str>, String> {
    let data = check_collider_schema(before, strings)?;
    check_collider_schema(after, strings)?;
    let a = before.body.as_ref().unwrap();
    let b = after.body.as_ref().unwrap();
    let Some(target) = a
        .props
        .list
        .iter()
        .position(|p| strings[p.name.0 as usize] == "IsClimbable")
    else {
        return Err(format!("{CLASS}: missing IsClimbable remains read-only"));
    };
    if data.shapes.iter().any(|s| !s.nonfinite.is_empty()) {
        return Err(format!(
            "{CLASS}: nonfinite raw shape data remains read-only"
        ));
    }
    if a.class != b.class || a.props.list.len() != b.props.list.len() {
        return Err(format!("{CLASS}: class/property metadata must stay exact"));
    }
    let (ClassData::Raw(old), ClassData::Raw(new)) = (&a.data, &b.data) else {
        unreachable!()
    };
    if old != new {
        return Err(format!("{CLASS}: nested shape class data is frozen"));
    }
    let mut changed = Vec::new();
    for (i, (a, b)) in a.props.list.iter().zip(&b.props.list).enumerate() {
        let field = strings[a.name.0 as usize].as_str();
        if a.name != b.name || a.ty != b.ty || a.version != b.version {
            return Err(format!("{CLASS}: {field} metadata must stay exact"));
        }
        if a.value == b.value {
            continue;
        }
        if i != target {
            return Err(format!(
                "{CLASS}: {field} is frozen by the IsClimbable policy"
            ));
        }
        changed.push("IsClimbable");
    }
    Ok(changed)
}

#[cfg(test)]
#[path = "collider_tests.rs"]
mod tests;
