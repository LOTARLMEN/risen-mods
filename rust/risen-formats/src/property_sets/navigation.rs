//! Native navigation schemas and reviewed navigation property-set edits.
use crate::{
    props::{ClassData, PropertyObject},
    value::Value,
};
use serde::Deserialize;
use std::{collections::BTreeMap, sync::LazyLock};

#[path = "nav_label_removal.rs"]
mod label_removal;
pub use label_removal::{
    LabelPresencePlan, MonasteryLabelPlan, StartPointLabelPlan, plan_hlp_guard_label_addition,
    plan_hlp_guard_label_removal, plan_hlp_story_label_addition, plan_hlp_story_label_removal,
    plan_sp_don_label_addition, plan_sp_don_label_removal, plan_sp_harbour_label_addition,
    plan_sp_harbour_label_removal, plan_sp_monastery_label_addition,
    plan_sp_monastery_label_removal, plan_sp_start_label_addition, plan_sp_start_label_removal,
    plan_start_point_label_group_addition, plan_start_point_label_group_removal,
};

pub const CLASSES: &[&str] = &[
    "gCCollisionCircle_PS",
    "gCDynamicCollisionCircle_PS",
    "gCNavigation_PS",
    "gCNavZone_PS",
    "gCNegZone_PS",
    "gCNavPath_PS",
    "gCPrefPath_PS",
    "gCNavHelper_PS",
    "gCNavOffset_PS",
    "gCAnchor_PS",
    "gCAIHelper_FreePoint_PS",
    "gCAIHelper_Label_PS",
    "gCAIZone_PS",
    "gCArena_PS",
];
#[derive(Deserialize)]
struct Catalogue {
    classes: BTreeMap<String, ClassSchema>,
}
#[derive(Deserialize)]
struct ClassSchema {
    type_id: u16,
    raw_len: usize,
    schemas: Vec<Schema>,
}
#[derive(Deserialize)]
struct Schema {
    class_version: u16,
    wire_version: u16,
    fields: Vec<(String, String)>,
}
static CATALOGUE: LazyLock<Catalogue> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../data/navigation-schemas-rev2045.json"))
        .expect("checked navigation schema catalogue")
});

#[derive(Debug, Clone)]
pub struct NavigationData {
    pub type_id: u16,
    pub wire_version: u16,
    /// Eight native bCDateTime bytes, retained exactly without timestamp conversion/repair.
    pub timestamp_bytes: Option<[u8; 8]>,
    /// Authored/runtime-looking observations remain raw typed values, not edit domains.
    pub values: Vec<Value>,
}
pub fn check_navigation_schema(
    object: &PropertyObject,
    strings: &[String],
) -> Result<NavigationData, String> {
    let class = object.class(strings);
    let bad = || format!("{class}: unreviewed navigation header/schema/version/payload");
    let c = CATALOGUE.classes.get(class).ok_or_else(bad)?;
    let b = object.body.as_ref().ok_or_else(bad)?;
    if object.version != 1
        || b.unknown1 != 1
        || b.unknown2 != 1
        || b.unknown3 != 1
        || b.unknown4 != 0
        || b.unknown5 != 201
        || b.props.version != 201
    {
        return Err(bad());
    }
    let ClassData::Raw(raw) = &b.data else {
        return Err(bad());
    };
    if raw.len() != c.raw_len || raw.len() < 2 {
        return Err(bad());
    }
    let wire = u16::from_le_bytes(raw[..2].try_into().unwrap());
    let found = c.schemas.iter().any(|s| {
        s.class_version == b.class_version
            && s.wire_version == wire
            && s.fields.len() == b.props.list.len()
            && b.props.list.iter().zip(&s.fields).all(|(p, (name, ty))| {
                p.version == 30
                    && strings.get(p.name.0 as usize) == Some(name)
                    && strings.get(p.ty.0 as usize) == Some(ty)
            })
    });
    if !found {
        return Err(bad());
    }
    super::validate_object(object, strings)?;
    let values = b
        .props
        .list
        .iter()
        .map(|p| p.typed(strings).map_err(|e| format!("{class}: {e}")))
        .collect::<Result<_, _>>()?;
    Ok(NavigationData {
        type_id: c.type_id,
        wire_version: wire,
        timestamp_bytes: if raw.len() == 10 {
            Some(raw[2..].try_into().unwrap())
        } else {
            None
        },
        values,
    })
}

#[cfg(test)]
#[path = "navigation_tests.rs"]
pub(crate) mod tests;
