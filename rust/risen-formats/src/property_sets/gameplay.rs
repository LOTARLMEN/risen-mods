//! Reviewed non-geometric gameplay metadata. Native evidence: check-gameplay-sets.py.
//! Peer retention here does not authorize geometric edits or editing the peers themselves.
use super::*;

pub(super) fn raw_references(class: &str) -> bool {
    matches!(class, "gCItem_PS" | "gCInteraction_PS")
}

pub(super) fn absolute_template_references(class: &str) -> bool {
    class == "gCRecipe_PS" || raw_references(class)
}

pub(super) fn leaf(class: &str) -> bool {
    matches!(
        class,
        "gCBook_PS" | "gCLetter_PS" | "gCRecipe_PS" | "gCCastInfo_PS"
    )
}

pub(super) fn retained_peer(class: &str) -> bool {
    matches!(
        class,
        "gCItem_PS"
            | "gCInteraction_PS"
            | "eCRigidBody_PS"
            | "gCDialog_PS"
            | "gCNavOffset_PS"
            | "gCDamage_PS"
    )
}

pub(super) fn validate_leaf(entry: &Entry, strings: &[String]) -> Result<()> {
    let class = entry.class_name(strings)?;
    if !leaf(class) {
        return Ok(());
    }
    let body = entry.object.body.as_ref().unwrap();
    if body.class_version != 1 || !matches!(&body.data, ClassData::Raw(raw) if raw == &[1, 0]) {
        return Err(format!(
            "{class}: unreviewed gameplay class-data version/layout"
        ));
    }
    let expected: &[(&str, &str)] = match class {
        "gCBook_PS" => &[
            ("Header", "gCBookLocString"),
            ("LeftText", "gCBookLocString"),
            ("RightText", "gCBookLocString"),
        ],
        "gCLetter_PS" => &[
            ("Header", "gCLetterLocString"),
            ("Text", "gCLetterLocString"),
        ],
        "gCRecipe_PS" => &[
            ("Craft", "bTPropertyContainer<enum gERecipeCategory>"),
            ("CraftIngredients", "bTObjArray<class gCCraftIngredient>"),
            ("RequiredSkills", "bTObjArray<class gCSkillValue>"),
            ("ResultAmount", "long"),
            ("ResultItem", "eCTemplateEntityProxy"),
        ],
        "gCCastInfo_PS" => &[
            ("CastAmmo", "eCTemplateEntityProxy"),
            ("CastFail", "eCTemplateEntityProxy"),
            ("CastInfo", "bCString"),
            ("CastItem", "eCTemplateEntityProxy"),
            ("ConsumeItem", "bool"),
            ("FocusMode", "bCString"),
            ("ManaCost", "long"),
            ("StartTask", "bCString"),
        ],
        _ => unreachable!(),
    };
    if body.props.list.len() != expected.len() {
        return Err(format!(
            "{class}: incomplete/unreviewed gameplay property list"
        ));
    }
    for &(name, ty) in expected {
        let property = body
            .props
            .get(strings, name)
            .ok_or_else(|| format!("{class}: missing {name}"))?;
        if strings.get(property.ty.0 as usize).map(String::as_str) != Some(ty) {
            return Err(format!("{class}.{name}: expected {ty}"));
        }
        property.typed(strings).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub(super) fn validate_owner(entries: &[Entry], strings: &[String]) -> Result<()> {
    let get = |class: &str| entries.iter().find(|e| e.object.class(strings) == class);
    for entry in entries.iter().filter(|e| leaf(e.object.class(strings))) {
        validate_leaf(entry, strings)?;
        let class = entry.object.class(strings);
        let interaction =
            get("gCInteraction_PS").ok_or_else(|| format!("{class}: requires gCInteraction_PS"))?;
        let props = &interaction.object.body.as_ref().unwrap().props;
        let Value::Enum { name, value } =
            props.typed(strings, "UseType").map_err(|e| e.to_string())?
        else {
            return Err("gCInteraction_PS.UseType: expected enum".into());
        };
        if name != "gEInteractionUseType" {
            return Err("gCInteraction_PS.UseType: unexpected enum domain".into());
        }
        if class == "gCBook_PS" && value == 12 {
            continue;
        }
        if get("gCItem_PS").is_none() {
            return Err(format!(
                "{class}: requires gCItem_PS (except Bookstand books)"
            ));
        }
        // Current packed/mounted owners use Item or None for inventory-only magic templates.
        if value > 1 {
            return Err(format!(
                "{class}: unsupported owner interaction UseType {value}"
            ));
        }
    }
    Ok(())
}
