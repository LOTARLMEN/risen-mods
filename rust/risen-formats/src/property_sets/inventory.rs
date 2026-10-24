//! gCInventory_PS class data (Game.dll OnRead 0x8c1460 / OnWrite 0x8c14d0): strict layout and
//! the donor policy of the Inventory edit profile (notes/gameplay-inventory-review.md).
use crate::{
    bin_io::Reader,
    value::{ObjectValue, Value},
};
#[cfg(test)]
#[path = "inventory_tests.rs"]
mod tests;

pub type Result<T> = std::result::Result<T, String>;

#[derive(Debug, Clone)]
pub struct InventoryData {
    /// Stack-array bool written by OnWrite 0x8c150a (always 1 there).
    pub stack_flag: u8,
    pub stacks: Vec<ObjectValue>,
    /// Slot-array version: 3 = indexed records, 2 = positional records after a bool.
    pub slot_version: u16,
    /// v2 bool (None for v3).
    pub slot_flag: Option<u8>,
    /// (slot index, gCInventorySlot) in stream order; v2 indices are positions.
    pub slots: Vec<(u32, ObjectValue)>,
}

fn object(ty: &str, raw: &[u8], at: &mut usize, strings: &[String]) -> Result<ObjectValue> {
    let (value, len) =
        crate::value::decode_object_base(ty, &raw[*at..], strings).map_err(|e| e.to_string())?;
    *at += len;
    match value {
        Value::Object(object) => Ok(object),
        _ => Err(format!("{ty}: expected object-base record")),
    }
}

/// Layout written by the native OnWrite: u16 212; stack array u16 2, bool, u32 n, n stack
/// records (reader 0x8cab20); slots u16 3, u32 n, n x (u32 index, gCInventorySlot) (0x8c9640),
/// or the older u16 2, bool, u32 n, n positional records. The v2 reader stores record i in
/// equipment slot i without bounding n by the 15 slots, so n > 15 is refused. Stack array v1
/// and slot array v1 (accessor objects) are refused here.
pub fn parse_inventory(raw: &[u8], strings: &[String]) -> Result<InventoryData> {
    let e = |e: crate::bin_io::ParseError| e.to_string();
    let mut r = Reader::new(raw);
    if r.u16().map_err(e)? != 212 {
        return Err("gCInventory_PS: unreviewed class-data version".into());
    }
    if r.u16().map_err(e)? != 2 {
        return Err("gCInventory_PS: unreviewed stack-array version".into());
    }
    let stack_flag = r.u8().map_err(e)?;
    let count = r.u32().map_err(e)? as usize;
    // An object-base record is at least 12 bytes (u16, u32 size, u16, u32 count).
    if count > r.remaining() / 12 {
        return Err("gCInventory_PS: stack count exceeds payload".into());
    }
    let mut at = r.pos();
    let mut stacks = Vec::with_capacity(count);
    for _ in 0..count {
        stacks.push(object("gCInventoryStack", raw, &mut at, strings)?);
    }
    let mut r = Reader::new(&raw[at..]);
    let slot_version = r.u16().map_err(e)?;
    let slot_flag = match slot_version {
        3 => None,
        2 => Some(r.u8().map_err(e)?),
        _ => return Err("gCInventory_PS: unreviewed slot-array version".into()),
    };
    let count = r.u32().map_err(e)? as usize;
    if slot_version == 2 && count > 15 {
        return Err("gCInventory_PS: v2 slot count exceeds the 15 native slots".into());
    }
    if count > r.remaining() / 12 {
        return Err("gCInventory_PS: slot count exceeds payload".into());
    }
    at += r.pos();
    let mut slots = Vec::with_capacity(count);
    for position in 0..count as u32 {
        let index = if slot_version == 3 {
            let index = raw
                .get(at..at + 4)
                .ok_or("gCInventory_PS: truncated slot index")?;
            at += 4;
            u32::from_le_bytes(index.try_into().unwrap())
        } else {
            position
        };
        slots.push((index, object("gCInventorySlot", raw, &mut at, strings)?));
    }
    if at != raw.len() {
        return Err("gCInventory_PS: trailing class data".into());
    }
    Ok(InventoryData {
        stack_flag,
        stacks,
        slot_version,
        slot_flag,
        slots,
    })
}

/// Current stack layout (3137 corpus stacks).
const STACK_FIELDS: &[(&str, &str)] = &[
    ("Amount", "int"),
    ("Selection", "int"),
    ("SelectLimit", "int"),
    ("QuickSlot", "int"),
    ("Type", "bTPropertyContainer<enum gEStackType>"),
    ("EquipSlot", "bTPropertyContainer<enum gEEquipSlot>"),
    ("Template", "eCTemplateEntityProxy"),
];
/// Older layout (66 stacks, e.g. SummonedSkeleton/HoshiHelper templates); missing
/// Selection/SelectLimit keep their defaults.
const LEGACY_STACK_FIELDS: &[(&str, &str)] = &[
    ("Amount", "int"),
    ("QuickSlot", "int"),
    ("Type", "bTPropertyContainer<enum gEStackType>"),
    ("TransactionCount", "int"),
    ("EquipSlot", "bTPropertyContainer<enum gEEquipSlot>"),
    ("Template", "eCTemplateEntityProxy"),
];
/// Legacy stacks that also carry slot fields (18 stacks in 5 sets); the extra fields are null/0.
const LEGACY_SLOT_STACK_FIELDS: &[(&str, &str)] = &[
    ("Amount", "int"),
    ("QuickSlot", "int"),
    ("Type", "bTPropertyContainer<enum gEStackType>"),
    ("TransactionCount", "int"),
    ("EquipSlot", "bTPropertyContainer<enum gEEquipSlot>"),
    ("Template", "eCTemplateEntityProxy"),
    ("Item", "eCEntityProxy"),
    ("CachedItem", "eCTemplateEntityProxy"),
    ("Slot", "bTPropertyContainer<enum gESlot>"),
];
const SLOT_FIELDS: &[(&str, &str)] = &[("Template", "eCTemplateEntityProxy")];
/// Slot records of the v2 slot array (105 corpus sets).
const LEGACY_SLOT_FIELDS: &[(&str, &str)] = &[
    ("Template", "eCTemplateEntityProxy"),
    ("Item", "eCEntityProxy"),
    ("CachedItem", "eCTemplateEntityProxy"),
    ("Slot", "bTPropertyContainer<enum gESlot>"),
];
/// Stack bitfield width at +0x58 (SetAmount 0x8cece0, SetSelectLimit 0x8cee10).
const STACK_BITS_MAX: i64 = 0x1f_ffff;

fn same_layout(object: &ObjectValue, expected: &[(&str, &str)]) -> bool {
    object.fields().len() == expected.len()
        && object
            .fields()
            .iter()
            .zip(expected)
            .all(|(f, &(name, ty))| f.name() == name && f.type_name() == ty && f.version() == 30)
}

fn integer(object: &ObjectValue, name: &str) -> Result<i64> {
    match object.get(name).map_err(|e| e.to_string())? {
        Value::Integer(n) => Ok(*n),
        _ => Err(format!("{}.{name}: expected integer", object.type_name())),
    }
}

fn enumeration(object: &ObjectValue, name: &str, domain: &str, max: u32) -> Result<u32> {
    match object.get(name).map_err(|e| e.to_string())? {
        Value::Enum { name: d, value } if d == domain && *value <= max => Ok(*value),
        _ => Err(format!(
            "{}.{name}: expected {domain} 0..={max}",
            object.type_name()
        )),
    }
}

/// Legacy Item/CachedItem/Slot fields: every corpus record has them null and gESlot 0 (the only
/// gESlot name in Game.dll is gESlot_None).
fn legacy_slot_fields(object: &ObjectValue) -> Result<()> {
    let empty = matches!(object.get("Item"), Ok(Value::EntityProxy(None)))
        && matches!(object.get("CachedItem"), Ok(Value::EntityProxy(None)));
    if !empty || enumeration(object, "Slot", "gESlot", 0).is_err() {
        return Err(format!(
            "{}: unreviewed legacy Item/CachedItem/Slot values",
            object.type_name()
        ));
    }
    Ok(())
}

fn header(object: &ObjectValue) -> Result<()> {
    if object.version() != 201
        || object.properties_version() != 201
        || object.class_data() != [1, 0]
    {
        return Err(format!(
            "{}: unreviewed record header/class data",
            object.type_name()
        ));
    }
    Ok(())
}

/// Strict read-only gCInventory_PS schema (notes/gameplay-inventory-review.md). Refuses what
/// the native reader would silently drop or truncate: stacks with Amount 0 / null template
/// (0x8cac96-0x8cacc6), Amount/SelectLimit beyond the 21-bit fields, Selection above
/// SelectLimit, and v3 slot indices outside the 1..14 the reader keeps (0x8c96c3). Does not
/// authorize edits.
pub fn check_inventory_schema(
    object: &crate::props::PropertyObject,
    strings: &[String],
) -> Result<InventoryData> {
    let body = object.body.as_ref().ok_or("empty property set")?;
    if body.class_version != 212 {
        return Err("gCInventory_PS: unreviewed class version".into());
    }
    let fields: Vec<_> = body
        .props
        .list
        .iter()
        .map(|p| {
            (
                strings.get(p.name.0 as usize).map(String::as_str),
                strings.get(p.ty.0 as usize).map(String::as_str),
            )
        })
        .collect();
    if fields
        != [
            (Some("GeneratedPlunder"), Some("bool")),
            (Some("GeneratedTrade"), Some("bool")),
        ]
    {
        return Err("gCInventory_PS: unreviewed property list".into());
    }
    for p in &body.props.list {
        if !matches!(p.typed(strings), Ok(Value::Bool(_))) {
            return Err("gCInventory_PS: unreadable Generated flag".into());
        }
    }
    let crate::props::ClassData::Raw(raw) = &body.data else {
        return Err("gCInventory_PS: class data must be raw".into());
    };
    let data = parse_inventory(raw, strings)?;
    if data.stack_flag != 1 || data.slot_flag.is_some_and(|f| f != 1) {
        return Err("gCInventory_PS: unreviewed array flag".into());
    }
    for stack in &data.stacks {
        header(stack)?;
        let slot_fields = same_layout(stack, LEGACY_SLOT_STACK_FIELDS);
        let legacy = slot_fields || same_layout(stack, LEGACY_STACK_FIELDS);
        if !legacy && !same_layout(stack, STACK_FIELDS) {
            return Err("gCInventoryStack: unreviewed field layout".into());
        }
        if slot_fields {
            legacy_slot_fields(stack)?;
        }
        let amount = integer(stack, "Amount")?;
        if !(1..=STACK_BITS_MAX).contains(&amount) {
            return Err("gCInventoryStack: Amount outside the native 1..2^21-1".into());
        }
        if !legacy {
            let limit = integer(stack, "SelectLimit")?;
            let selection = integer(stack, "Selection")?;
            if !(0..=STACK_BITS_MAX).contains(&limit) || !(0..=limit).contains(&selection) {
                return Err(
                    "gCInventoryStack: Selection/SelectLimit outside native bitfields".into(),
                );
            }
        } else if integer(stack, "TransactionCount")? != 0 {
            return Err("gCInventoryStack: unreviewed TransactionCount".into());
        }
        if integer(stack, "QuickSlot")? < -1 {
            return Err("gCInventoryStack: QuickSlot below -1".into());
        }
        enumeration(stack, "Type", "gEStackType", 2)?;
        enumeration(stack, "EquipSlot", "gEEquipSlot", 9)?;
        if !matches!(stack.get("Template"), Ok(Value::EntityProxy(Some(_)))) {
            return Err("gCInventoryStack: null Template".into());
        }
    }
    let mut previous = None;
    for (index, slot) in &data.slots {
        header(slot)?;
        if data.slot_version == 3 {
            if !same_layout(slot, SLOT_FIELDS) {
                return Err("gCInventorySlot: unreviewed field layout".into());
            }
            if !(1..=14).contains(index) || previous.is_some_and(|p| p >= *index) {
                return Err("gCInventorySlot: index outside 1..14 or not increasing".into());
            }
            if !matches!(slot.get("Template"), Ok(Value::EntityProxy(Some(_)))) {
                return Err("gCInventorySlot: null Template".into());
            }
        } else if !same_layout(slot, LEGACY_SLOT_FIELDS) {
            return Err("gCInventorySlot: unreviewed v2 field layout".into());
        } else {
            legacy_slot_fields(slot)?;
        }
        previous = Some(*index);
    }
    Ok(data)
}

/// Edit donors (notes/gameplay-inventory-review.md): only the layout the native OnWrite emits
/// today (current stack fields, slot array v3) and the values every mounted inventory has:
/// no equipped/quick-slot/selected stack and no Generated plunder/trade flag. Existing sets
/// that pass `check_inventory_schema` may still be replaced or removed.
pub fn validate_inventory_donor(
    object: &crate::props::PropertyObject,
    strings: &[String],
) -> Result<()> {
    let data = check_inventory_schema(object, strings)?;
    for p in &object.body.as_ref().unwrap().props.list {
        if !matches!(p.typed(strings), Ok(Value::Bool(false))) {
            return Err("gCInventory_PS: Generated flags outside the reviewed donor values".into());
        }
    }
    if data.slot_version != 3 {
        return Err("gCInventory_PS: legacy v2 slot array is not a reviewed donor layout".into());
    }
    for stack in &data.stacks {
        if !same_layout(stack, STACK_FIELDS) {
            return Err("gCInventoryStack: legacy layout is not a reviewed donor layout".into());
        }
        if integer(stack, "QuickSlot")? != -1
            || integer(stack, "Selection")? != 0
            || integer(stack, "SelectLimit")? != 0
            || enumeration(stack, "EquipSlot", "gEEquipSlot", 0).is_err()
        {
            return Err(
                "gCInventoryStack: equipped/quick-slot/selection values not reviewed for donors"
                    .into(),
            );
        }
    }
    Ok(())
}

/// Stack and slot Template targets; every one must be an Item template (stock targets are
/// Item templates, GetDependencies 0x8c1680 loads them as template dependencies).
pub(super) fn item_template_targets(
    object: &crate::props::PropertyObject,
    strings: &[String],
) -> Result<std::collections::BTreeSet<[u8; 16]>> {
    let data = check_inventory_schema(object, strings)?;
    let mut out = std::collections::BTreeSet::new();
    for record in data.stacks.iter().chain(data.slots.iter().map(|(_, s)| s)) {
        if let Ok(Value::EntityProxy(Some(id))) = record.get("Template") {
            out.insert(id.guid);
        }
    }
    Ok(out)
}
