//! Read-only v44 legacy Focus wire from the mounted corpus. No Rev.2045 native class ID.
use crate::{
    props::{ClassData, PropertyObject},
    value::Value,
};
pub const CLASS: &str = "gCFocus_PS";

/// Exact observed order, including the historical spelling PreferedRange.
pub fn fields() -> Vec<(String, String)> {
    let mut fields = vec![
        (
            "FocusLookAtMode".into(),
            "bTPropertyContainer<enum gEFocusLookAt>".into(),
        ),
        (
            "FocusLookAtKeysFOR".into(),
            "bTPropertyContainer<enum gEFocusLookAtKeysFOR>".into(),
        ),
    ];
    for mode in ["Normal", "Melee", "Ranged", "Magic"] {
        for target in ["Item", "Character", "Interact"] {
            for suffix in [
                "ScanRange",
                "ScanAzi",
                "ScanElevUp",
                "ScanElevDown",
                "Priority",
            ] {
                fields.push((format!("{mode}Mode{target}{suffix}"), "float".into()));
            }
        }
    }
    for (name, ty) in [
        ("AutoCollectFocus", "bool"),
        ("FocusLockMaxDistance", "float"),
        ("NormalModePreferedRange", "float"),
        ("InteractHighPriorityBonus", "float"),
        ("DrawFocusName", "bool"),
        ("HighlightFocus", "bool"),
        ("HighlightFocusInFight", "bool"),
        ("HardFocusMaxAzi", "float"),
        ("HardFocusMaxElev", "float"),
        ("HardFocusMaxRange", "float"),
        ("CurrentMode", "bTPropertyContainer<enum gEFocus>"),
        ("CurrentEntity", "eCEntityProxy"),
        ("FocusLocked", "bool"),
        ("EnableRangeRating", "bool"),
        ("OverrideItemPriority", "float"),
        ("OverrideCharacterPriority", "float"),
        ("OverrideInteractPriority", "float"),
        ("OverrideRange", "float"),
    ] {
        fields.push((name.into(), ty.into()));
    }
    fields
}

/// Inspect the observed serialized schema without supplying editable enum domains or a native ID.
pub fn check_legacy_focus_schema(
    object: &PropertyObject,
    strings: &[String],
) -> Result<Vec<Value>, String> {
    let bad = |what| format!("{CLASS}: unreviewed legacy {what}");
    let b = object.body.as_ref().ok_or_else(|| bad("empty set"))?;
    if object.class(strings) != CLASS
        || object.version != 1
        || b.unknown1 != 1
        || b.unknown2 != 1
        || b.unknown3 != 1
        || b.unknown4 != 0
        || b.class_version != 44
        || b.unknown5 != 201
        || b.props.version != 201
    {
        return Err(bad("class/header/version"));
    }
    let expected = fields();
    if b.props.list.len() != expected.len()
        || !b.props.list.iter().zip(expected).all(|(p, (name, ty))| {
            strings.get(p.name.0 as usize) == Some(&name)
                && strings.get(p.ty.0 as usize) == Some(&ty)
                && p.version == 30
        })
    {
        return Err(bad("property list/type/version"));
    }
    if !matches!(&b.data, ClassData::Raw(raw) if raw == &[44, 0]) {
        return Err(bad("class data"));
    }
    super::validate_object(object, strings)?;
    b.props
        .list
        .iter()
        .map(|p| p.typed(strings).map_err(|e| format!("{CLASS}: {e}")))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        archive::StrRef,
        bin_io::Writer,
        props::{ObjectBody, Properties, Property},
    };
    fn fixture() -> (PropertyObject, Vec<String>) {
        let mut s = vec![CLASS.into()];
        let list = fields()
            .into_iter()
            .map(|(name, ty)| {
                let value = match ty.as_str() {
                    "float" => 1f32.to_le_bytes().to_vec(),
                    "bool" => vec![1],
                    "eCEntityProxy" => vec![1, 0, 0],
                    _ => [vec![1, 0], u32::MAX.to_le_bytes().to_vec()].concat(),
                };
                let name_ref = StrRef(s.len() as u16);
                s.push(name);
                let type_ref = StrRef(s.len() as u16);
                s.push(ty);
                Property {
                    name: name_ref,
                    ty: type_ref,
                    version: 30,
                    value,
                }
            })
            .collect();
        (
            PropertyObject {
                version: 1,
                body: Some(ObjectBody {
                    unknown1: 1,
                    unknown2: 1,
                    class: StrRef(0),
                    unknown3: 1,
                    unknown4: 0,
                    class_version: 44,
                    unknown5: 201,
                    props: Properties { version: 201, list },
                    data: ClassData::Raw(vec![44, 0]),
                }),
            },
            s,
        )
    }
    #[test]
    fn legacy_focus_reads_unknown_enum_bits_without_enabling_native_or_edit_profiles() {
        let (o, s) = fixture();
        let mut before = Writer::default();
        o.write(&mut before);
        let values = check_legacy_focus_schema(&o, &s).unwrap();
        assert_eq!(values.len(), 80);
        assert!(matches!(
            &values[0],
            Value::Enum {
                value: u32::MAX,
                ..
            }
        ));
        let mut after = Writer::default();
        o.write(&mut after);
        assert_eq!(after.buf, before.buf);
        assert!(super::super::class_type(CLASS).is_none());
        assert!(super::super::profile(CLASS).is_none());
    }
    #[test]
    fn legacy_focus_refuses_unreviewed_metadata_and_malformed_values() {
        for mode in 0..18 {
            let (mut o, mut s) = fixture();
            let b = o.body.as_mut().unwrap();
            match mode {
                0 => o.version += 1,
                1 => b.unknown1 += 1,
                2 => b.unknown2 = 0,
                3 => b.unknown3 += 1,
                4 => b.unknown4 = 1,
                5 => b.class_version += 1,
                6 => b.unknown5 += 1,
                7 => b.props.version += 1,
                8 => b.data = ClassData::Raw(vec![44, 0, 0]),
                9 => b.props.list[0].version += 1,
                10 => {
                    b.props.list.pop();
                }
                11 => b.props.list[0].name = b.props.list[1].name,
                12 => b.props.list[0].ty = b.props.list[2].ty,
                13 => b.props.list[2].value = f32::NAN.to_le_bytes().to_vec(),
                14 => b.props.list[62].value = vec![2],
                15 => b.props.list[0].value.push(0),
                16 => b.props.list[73].value = vec![1, 0, 1],
                _ => s[0] = "Unreviewed_PS".into(),
            }
            assert!(check_legacy_focus_schema(&o, &s).is_err(), "case {mode}");
        }
    }
}
