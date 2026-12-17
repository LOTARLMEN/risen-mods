use risen_formats::{
    lrent::Lrent,
    property_sets::{self, Donor, Edit},
    references::Index,
    value::Value,
    vfs::GameVfs,
};

pub(super) const CLASS: &str = "gCAIZone_PS";
pub(super) const NAV_ZONE: &str = "gCNavZone_PS";

pub(super) fn check_layer_refusal(
    layer: &Lrent,
    at: usize,
    field: &str,
    proposed: &Value,
    source: &str,
    refs: &Index,
    vfs: &mut GameVfs,
) -> Result<String, Box<dyn std::error::Error>> {
    let mut edited = layer.clone();
    let mut strings = edited.strings().to_vec();
    let sets = &mut edited.context_mut().unwrap().entities[at].property_sets;
    let ordinary = sets.len() == 2
        && sets
            .iter()
            .any(|set| set.object.class(&strings) == NAV_ZONE);
    let set = sets
        .iter_mut()
        .find(|set| set.object.class(&strings) == CLASS)
        .ok_or("missing mounted AIZone set")?;
    let previous = set.object.typed(&strings, field)?;
    if previous == *proposed {
        return Err(format!("{source}#{at}: {field} probe must change the value").into());
    }
    set.object.set_typed(&mut strings, field, proposed, None)?;
    edited.archive.strings = strings;
    let edit = Edit::Replace(Donor::from_layer(&edited, at, CLASS)?);
    let expected = if ordinary {
        "AIZone Group and SecurityLevelFunc must be preserved"
    } else {
        "AIZone Guild requires exactly the AIZone and NavZone owner pair"
    };
    match property_sets::plan_layer_in_project(layer, at, &[edit], vfs, refs, source) {
        Err(reason) if reason.ends_with(expected) => Ok(reason),
        Err(reason) => Err(format!("{source}#{at}: unexpected {field} refusal: {reason}").into()),
        Ok(_) => Err(format!("{source}#{at}: accepted an unreviewed {field} edit").into()),
    }
}
