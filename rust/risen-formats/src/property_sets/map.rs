//! Observed gCMapInfo_PS and gCMap_PS project payloads and the narrow value rules (OpenSpec 2.2f).
//! Native evidence: tools/check-gameplay-map*.py, notes/gameplay-map-review.md.
//! Schema acceptance resolves no names; value rules resolve only loc keys and CanUse scripts.
use crate::{
    props::{ClassData, PropertyObject},
    value::Value,
};

pub const INFO_CLASS: &str = "gCMapInfo_PS";
pub const CLASS: &str = "gCMap_PS";
pub type Result<T> = std::result::Result<T, String>;

/// Rev.2045 gCMapInfo_PS StaticConstructor order (all 177 corpus sets).
pub const INFO_FIELDS: &[(&str, &str)] = &[
    ("MapImage", "eCGuiBitmapProxy2"),
    ("ToolTip", "eCLocString"),
    ("CalcRotation", "bool"),
];
/// Rev.2045 gCMap_PS StaticConstructor order (all 12 corpus sets). Priority is registered as
/// `long` although the native accessor returns `unsigned long`.
pub const MAP_FIELDS: &[(&str, &str)] = &[
    ("Marker", "bTObjArray<class gCMapEntry>"),
    ("Title", "eCLocString"),
    ("Image", "eCGuiBitmapProxy2"),
    ("DefaultMarkerImage", "eCGuiBitmapProxy2"),
    ("MapTopLeft", "bCVector2"),
    ("MapBottomRight", "bCVector2"),
    ("CanUse", "eCScriptProxyScript"),
    ("Priority", "long"),
];
/// gCMapEntry registration order; the element inherits bCObjectBase's u16 201 class data.
pub const ENTRY_FIELDS: &[(&str, &str)] = &[
    ("Entity", "eCEntityStringProxy"),
    ("Overlay", "eCGuiBitmapProxy2"),
];
pub const ENTRY_CLASS: &str = "gCMapEntry";
pub const ENTRY_DATA: [u8; 2] = [201, 0];
/// OnWrite emits u16 1; OnRead discards it.
pub const INFO_DATA: [u8; 2] = [1, 0];
/// OnWrite emits u16 2; OnRead skips nothing for v2 (v1 legacy marker lists are not observed).
pub const MAP_DATA: [u8; 2] = [2, 0];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapInfoData {
    pub map_image: String,
    pub tool_tip: String,
    pub calc_rotation: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapEntry {
    /// Entity name (not a GUID); None is an absent proxy.
    pub entity: Option<String>,
    pub overlay: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MapData {
    pub markers: Vec<MapEntry>,
    pub title: String,
    pub image: String,
    pub default_marker_image: String,
    pub top_left: [f32; 2],
    pub bottom_right: [f32; 2],
    pub can_use: Option<String>,
    pub priority: i64,
}

fn same_fields(object: &PropertyObject, strings: &[String], fields: &[(&str, &str)]) -> bool {
    let list = &object.body.as_ref().unwrap().props.list;
    list.len() == fields.len()
        && list.iter().zip(fields).all(|(p, (name, ty))| {
            p.version == 30
                && strings.get(p.name.0 as usize).map(String::as_str) == Some(*name)
                && strings.get(p.ty.0 as usize).map(String::as_str) == Some(*ty)
        })
}

/// Shared header/class-data/property-list check; returns the decoded values in list order.
fn checked_values(
    object: &PropertyObject,
    strings: &[String],
    class: &str,
    class_version: u16,
    data: &[u8],
    fields: &[(&str, &str)],
) -> Result<Vec<Value>> {
    let b = object
        .body
        .as_ref()
        .ok_or_else(|| format!("{class}: empty property set"))?;
    if strings.get(b.class.0 as usize).map(String::as_str) != Some(class) {
        return Err(format!("{class}: wrong class"));
    }
    if object.version != 1
        || b.unknown1 != 1
        || b.unknown2 != 1
        || b.unknown3 != 1
        || b.unknown4 != 0
        || b.unknown5 != 201
        || b.props.version != 201
    {
        return Err(format!("{class}: unreviewed object/property header"));
    }
    if b.class_version != class_version {
        return Err(format!(
            "{class}: unreviewed class version {}",
            b.class_version
        ));
    }
    if !matches!(&b.data, ClassData::Raw(raw) if raw[..] == *data) {
        return Err(format!("{class}: unreviewed class data"));
    }
    if !same_fields(object, strings, fields) {
        return Err(format!("{class}: unreviewed property list/type/version"));
    }
    let values = b
        .props
        .list
        .iter()
        .zip(fields)
        .map(|(p, (name, _))| {
            p.typed(strings)
                .map_err(|e| format!("{class}: invalid {name}: {e}"))
        })
        .collect::<Result<Vec<_>>>()?;
    super::validate_object(object, strings)?;
    Ok(values)
}

/// Exact observed header, list and class data with typed values. No bitmap or loc-key lookup.
pub fn check_map_info_schema(object: &PropertyObject, strings: &[String]) -> Result<MapInfoData> {
    let values = checked_values(object, strings, INFO_CLASS, 1, &INFO_DATA, INFO_FIELDS)?;
    match <[Value; 3]>::try_from(values) {
        Ok([Value::String(map_image), Value::String(tool_tip), Value::Bool(calc_rotation)]) => {
            Ok(MapInfoData {
                map_image,
                tool_tip,
                calc_rotation,
            })
        }
        _ => Err(format!("{INFO_CLASS}: unexpected typed values")),
    }
}

fn entry(value: &Value) -> Result<MapEntry> {
    let Value::Object(o) = value else {
        return Err(format!("{CLASS}: Marker element is not an object"));
    };
    if o.type_name() != ENTRY_CLASS
        || o.version() != 201
        || o.properties_version() != 201
        || o.class_data() != ENTRY_DATA
    {
        return Err(format!(
            "{CLASS}: unreviewed {ENTRY_CLASS} header/class data"
        ));
    }
    let fields = o.fields();
    if fields.len() != ENTRY_FIELDS.len()
        || fields
            .iter()
            .zip(ENTRY_FIELDS)
            .any(|(f, (name, ty))| f.name() != *name || f.type_name() != *ty || f.version() != 30)
    {
        return Err(format!("{CLASS}: unreviewed {ENTRY_CLASS} property list"));
    }
    match (fields[0].value(), fields[1].value()) {
        (Value::StringProxy(entity), Value::String(overlay)) => Ok(MapEntry {
            entity: entity.clone(),
            overlay: overlay.clone(),
        }),
        _ => Err(format!("{CLASS}: unexpected {ENTRY_CLASS} values")),
    }
}

/// Exact observed header, list, class data and gCMapEntry elements with typed values. Entity
/// names are not resolved here: stock `PC_Hero` is runtime-bound and ambiguous in the corpus.
pub fn check_map_schema(object: &PropertyObject, strings: &[String]) -> Result<MapData> {
    let values = checked_values(object, strings, CLASS, 2, &MAP_DATA, MAP_FIELDS)?;
    let Ok(
        [Value::Array(markers), Value::String(title), Value::String(image), Value::String(default_marker_image), Value::Vector2(top_left), Value::Vector2(bottom_right), Value::StringProxy(can_use), Value::Integer(priority)],
    ) = <[Value; 8]>::try_from(values)
    else {
        return Err(format!("{CLASS}: unexpected typed values"));
    };
    Ok(MapData {
        markers: markers
            .iter()
            .map(|e| entry(&e.value))
            .collect::<Result<_>>()?,
        title,
        image,
        default_marker_image,
        top_left,
        bottom_right,
        can_use,
        priority,
    })
}

/// R2: the three stock MapInfo bitmaps (all 177 corpus sets). Bitmap resources are not resolved.
pub const MAP_IMAGES: [&str; 3] = [
    "map_overlay_target_default",
    "map_marker_player",
    "map_marker_head",
];

/// Rule R3 CanUse names (tasks.md 2.2f step 3): every `CanUse*` entry of the Script_Game
/// ScriptInit Script table, exact case (QueryScript compares exactly). Generated and compared
/// with the native census by tools/check-gameplay-map-domain.py (`--print-rust`); do not edit by hand.
pub const ALLOWED_CAN_USE: [&str; 6] = [
    "CanUse_Map_BD_VulcanRight",
    "CanUse_Map_BD_Waterfall",
    "CanUse_Map_Druidjail",
    "CanUse_Map_LizardScouts",
    "CanUse_Map_Oldmine",
    "CanUse_Map_Vulcan",
];

/// Property metadata stays byte-exact; returns the indices whose value bytes differ.
fn changed_fields(
    before: &PropertyObject,
    after: &PropertyObject,
    class: &str,
    fields: &[(&str, &str)],
) -> Result<Vec<usize>> {
    let (old, new) = (
        &before.body.as_ref().unwrap().props.list,
        &after.body.as_ref().unwrap().props.list,
    );
    let mut changed = Vec::new();
    for (index, (a, b)) in old.iter().zip(new).enumerate() {
        if a.name != b.name || a.ty != b.ty || a.version != b.version {
            return Err(format!(
                "{class}: {} property metadata must stay byte-exact",
                fields[index].0
            ));
        }
        if a.value != b.value {
            changed.push(index);
        }
    }
    Ok(changed)
}

/// R2/R4 for gCMapInfo_PS: MapImage a stock bitmap, ToolTip empty or a mounted localisation key,
/// CalcRotation a canonical bool (schema). Unchanged stock values are retained without review.
/// Returns the changed field names.
pub fn check_map_info_values(
    before: &PropertyObject,
    after: &PropertyObject,
    strings: &[String],
    loc: &crate::loc::LocCatalogue,
) -> Result<Vec<&'static str>> {
    let old = check_map_info_schema(before, strings)?;
    let new = check_map_info_schema(after, strings)?;
    let changed = changed_fields(before, after, INFO_CLASS, INFO_FIELDS)?;
    for &index in &changed {
        match index {
            0 if old.map_image != new.map_image
                && !MAP_IMAGES.contains(&new.map_image.as_str()) =>
            {
                return Err(format!(
                    "{INFO_CLASS}: MapImage {:?} is not a stock map marker bitmap",
                    new.map_image
                ));
            }
            1 if old.tool_tip != new.tool_tip
                && !new.tool_tip.is_empty()
                && !loc.contains(&new.tool_tip) =>
            {
                return Err(format!(
                    "{INFO_CLASS}: ToolTip {:?} is not a mounted localisation key",
                    new.tool_tip
                ));
            }
            _ => {}
        }
    }
    Ok(changed.iter().map(|&i| INFO_FIELDS[i].0).collect())
}

/// R3/R4 for gCMap_PS: Title a nonempty mounted localisation key, Priority 0..=i32::MAX, CanUse
/// absent or in [`ALLOWED_CAN_USE`], bounds finite with width > 0 and height < 0. Marker, Image
/// and DefaultMarkerImage are frozen. Returns the changed field names.
pub fn check_map_values(
    before: &PropertyObject,
    after: &PropertyObject,
    strings: &[String],
    loc: &crate::loc::LocCatalogue,
) -> Result<Vec<&'static str>> {
    let old = check_map_schema(before, strings)?;
    let new = check_map_schema(after, strings)?;
    let changed = changed_fields(before, after, CLASS, MAP_FIELDS)?;
    for &index in &changed {
        let field = MAP_FIELDS[index].0;
        match index {
            0 | 2 | 3 => return Err(format!("{CLASS}: {field} is frozen by the narrow policy")),
            1 if old.title != new.title && !loc.contains(&new.title) => {
                return Err(format!(
                    "{CLASS}: Title {:?} is not a nonempty mounted localisation key",
                    new.title
                ));
            }
            4 | 5 => {
                let [left, top] = new.top_left;
                let [right, bottom] = new.bottom_right;
                if ![left, top, right, bottom].iter().all(|v| v.is_finite())
                    || right - left <= 0.0
                    || bottom - top >= 0.0
                {
                    return Err(format!(
                        "{CLASS}: map bounds must be finite with width > 0 and height < 0"
                    ));
                }
            }
            6 if old.can_use != new.can_use => {
                if let Some(name) = &new.can_use
                    && !ALLOWED_CAN_USE.contains(&name.as_str())
                {
                    return Err(format!(
                        "{CLASS}: CanUse {name:?} is not a registered CanUse script (exact case)"
                    ));
                }
            }
            7 if !(0..=i64::from(i32::MAX)).contains(&new.priority) => {
                return Err(format!("{CLASS}: Priority must be 0..=2147483647"));
            }
            _ => {}
        }
    }
    Ok(changed.iter().map(|&i| MAP_FIELDS[i].0).collect())
}

/// R5 reviewed unchanged peers of the mounted MapInfo owners (170 FreePoint quest targets, 7 NPCs).
/// This authorizes no edits to those systems.
pub const INFO_PEERS: &[&str] = &[
    "gCMapInfo_PS",
    "gCAIHelper_FreePoint_PS",
    "gCAIHelper_Label_PS",
    "eCAnimation_PS",
    "eCCollisionShape_PS",
    "eCIlluminated_PS",
    "eCRigidBody_PS",
    "gCCharacterMovement_PS",
    "gCCombatSystem_PS",
    "gCDamage_PS",
    "gCDialog_PS",
    "gCDynamicCollisionCircle_PS",
    "gCEffect_PS",
    "gCInteraction_PS",
    "gCInventory_PS",
    "gCNPC_PS",
    "gCNavigation_PS",
    "gCParty_PS",
    "gCScriptRoutine_PS",
    "gCSkills_PS",
];
/// R5 reviewed unchanged peers of the 12 mounted map items.
pub const MAP_PEERS: &[&str] = &[
    "gCMap_PS",
    "gCItem_PS",
    "gCInteraction_PS",
    "eCCollisionShape_PS",
    "eCIlluminated_PS",
    "eCMesh_PS",
    "eCRigidBody_PS",
];

fn check_values(
    class: &str,
    before: &PropertyObject,
    after: &PropertyObject,
    strings: &[String],
    loc: &crate::loc::LocCatalogue,
) -> Result<Vec<&'static str>> {
    if class == INFO_CLASS {
        check_map_info_values(before, after, strings, loc)
    } else {
        check_map_values(before, after, strings, loc)
    }
}

/// R1/R5/R6 for one owner: replacement of an existing MapInfo or Map set only.
#[derive(Debug, Clone)]
pub(crate) struct SavePolicy {
    class: &'static str,
    frames: Vec<Vec<u8>>,
    strings: std::sync::Arc<[String]>,
    owner_frame: Option<Vec<u8>>,
    before: PropertyObject,
}
impl SavePolicy {
    pub(super) fn new(
        class: &str,
        before: Option<&super::Entry>,
        entries: &[super::Entry],
        strings: &[String],
        template: bool,
        loc: &crate::loc::LocCatalogue,
    ) -> Result<Self> {
        let (class, peers, required): (_, _, &[&str]) = if class == INFO_CLASS {
            (INFO_CLASS, INFO_PEERS, &["gCNPC_PS", "gCAIHelper_FreePoint_PS"])
        } else {
            (CLASS, MAP_PEERS, &["gCItem_PS"])
        };
        let before = before.ok_or_else(|| format!("{class}: adding the set is refused"))?;
        let after = entries
            .iter()
            .find(|e| e.object.class(strings) == class)
            .ok_or_else(|| format!("{class}: removing the set is refused"))?;
        check_values(class, &before.object, &after.object, strings, loc)?;
        let mut retained = after.clone();
        retained.object.body.as_mut().unwrap().props =
            before.object.body.as_ref().unwrap().props.clone();
        if retained.bytes(template) != before.bytes(template) {
            return Err(format!("{class}: replacement changes wrapper/header bytes"));
        }
        let classes: Vec<_> = entries.iter().map(|e| e.object.class(strings)).collect();
        if let Some(peer) = classes.iter().find(|c| !peers.contains(c)) {
            return Err(format!("{class}: owner peer {peer} is not reviewed"));
        }
        if !classes.iter().any(|c| required.contains(c)) {
            return Err(format!(
                "{class}: owner must carry one of {}",
                required.join("/")
            ));
        }
        Ok(Self {
            class,
            frames: entries.iter().map(|e| e.bytes(template)).collect(),
            strings: strings.into(),
            owner_frame: None,
            before: before.object.clone(),
        })
    }
    pub(crate) fn bind_owner(
        &mut self,
        index: &crate::references::Index,
        key: crate::references::Key,
    ) -> Result<()> {
        self.owner_frame = Some(index.owner_envelope_frame(key)?);
        Ok(())
    }
    /// R6: frames, string meanings, owner/ancestor envelope and R2–R4 against a fresh catalogue.
    pub(crate) fn validate(
        &self,
        index: &crate::references::Index,
        key: crate::references::Key,
        loc: &crate::loc::LocCatalogue,
    ) -> Result<()> {
        let class = self.class;
        let (objects, strings, _, frames) = index.authored_owner(key)?;
        if !strings.starts_with(&self.strings) || frames != self.frames {
            return Err(format!(
                "{class}: final save changes planned sets, peer frames or string bindings"
            ));
        }
        let object = objects
            .iter()
            .find(|o| o.class(&strings) == class)
            .ok_or_else(|| format!("{class}: final save removes the set"))?;
        check_values(class, &self.before, object, &strings, loc)?;
        if self.owner_frame.as_ref() != Some(&index.owner_envelope_frame(key)?) {
            return Err(format!(
                "{class}: final save changes owner/ancestor envelope or hierarchy"
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "map_tests.rs"]
mod tests;
