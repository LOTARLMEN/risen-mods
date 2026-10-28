//! gCCombatSystem_PS read-only schema and combat library name resolution.
//! See notes/gameplay-combat-system-review.md.
use crate::{
    archive::Archive,
    bin_io::Reader,
    props::{ClassData, PropertyObject},
    value::Value,
    vfs::GameVfs,
};
use std::collections::BTreeMap;

pub type Result<T> = std::result::Result<T, String>;
pub const CLASS: &str = "gCCombatSystem_PS";

/// Native StaticConstructor order (tools/check-gameplay-combat-system.py).
pub const FIELDS: &[(&str, &str)] = &[
    ("CombatSpecies", "bCString"),
    ("ActiveFightAI", "bCString"),
    ("PassiveFightAI", "bCString"),
    (
        "FightAIMode",
        "bTPropertyContainer<enum gECombatFightAIMode>",
    ),
    ("ActiveAttacker", "eCEntityProxy"),
    ("FightVoice", "bCString"),
];
/// Inherited eCEntityPropertySet wire: u16 2 and RenderingEnabled=1, as in every stock set.
/// Native also reads a cleared bit or a byte-less v1, but neither occurs; keep them unreviewed.
pub const CLASS_DATA: [u8; 3] = [2, 0, 1];

/// Exact v1 list and base payload, with every typed value validated. Does not resolve the
/// species against compiled_combatspecies.bin, constrain names/enum values or approve edits.
pub fn check_combat_system_schema(object: &PropertyObject, strings: &[String]) -> Result<()> {
    let b = object
        .body
        .as_ref()
        .ok_or_else(|| format!("{CLASS}: empty property set"))?;
    if strings.get(b.class.0 as usize).map(String::as_str) != Some(CLASS) {
        return Err(format!("{CLASS}: wrong class"));
    }
    if object.version != 1
        || b.unknown1 != 1
        || b.unknown2 != 1
        || b.unknown3 != 1
        || b.unknown4 != 0
        || b.unknown5 != 201
        || b.props.version != 201
    {
        return Err(format!("{CLASS}: unreviewed object/property header"));
    }
    if b.class_version != 1 || !matches!(&b.data, ClassData::Raw(raw) if raw == &CLASS_DATA) {
        return Err(format!("{CLASS}: unreviewed class version/data"));
    }
    if b.props.list.len() != FIELDS.len()
        || !b.props.list.iter().zip(FIELDS).all(|(p, (name, ty))| {
            p.version == 30
                && strings.get(p.name.0 as usize).map(String::as_str) == Some(*name)
                && strings.get(p.ty.0 as usize).map(String::as_str) == Some(*ty)
        })
    {
        return Err(format!("{CLASS}: unreviewed property list/type/version"));
    }
    for p in &b.props.list {
        p.typed(strings)
            .map_err(|e| format!("{CLASS}: invalid {}: {e}", strings[p.name.0 as usize]))?;
    }
    super::validate_object(object, strings)
}

/// gCCombatAdmin::LoadSpecieses source in the mounted VFS.
pub const LIBRARY_SCOPE: &str = "data/compiled/library";
pub const LIBRARY_FILE: &str = "compiled_combatspecies.bin";

/// One gCCombatSpecies document: the style, move and FightAI lists of gCCombatSpecies::OnRead.
#[derive(Debug, Clone)]
pub struct CombatSpecies {
    pub title: String,
    pub styles: Vec<String>,
    pub moves: usize,
    pub fight_ais: Vec<String>,
}

impl CombatSpecies {
    /// GetCurrentFightAI compares names with bCString::CompareNoCase.
    pub fn has_fight_ai(&self, name: &str) -> bool {
        self.fight_ais.iter().any(|a| a.eq_ignore_ascii_case(name))
    }
}

/// Species keyed like gCCombatAdmin: the lower-cased document file title without `.xcs`.
/// Only ASCII names are accepted, so the key never depends on native locale lower-casing.
#[derive(Debug, Clone)]
pub struct CombatLibrary {
    species: BTreeMap<String, CombatSpecies>,
}

fn ascii_key(name: &str) -> Result<String> {
    if !name.is_ascii() {
        return Err(format!("non-ASCII combat name {name:?}"));
    }
    Ok(name.to_ascii_lowercase())
}

fn object_name(object: &PropertyObject, strings: &[String]) -> Result<String> {
    let p = object
        .body
        .as_ref()
        .and_then(|b| b.props.get(strings, "Name"))
        .ok_or("combat library object without Name")?;
    match p.typed(strings).map_err(|e| e.to_string())? {
        Value::String(name) if !name.is_empty() => Ok(name),
        _ => Err("combat library object Name is not a nonempty bCString".into()),
    }
}

impl CombatLibrary {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let archive = Archive::read(data).map_err(|e| e.to_string())?;
        let strings = &archive.strings;
        let err = |e: crate::bin_io::ParseError| format!("combat library: {e}");
        let mut r = Reader::new(&archive.body);
        if r.bytes(4).map_err(err)? != b"V001" || r.u8().map_err(err)? != 1 {
            return Err("combat library: unexpected archive header".into());
        }
        let count = r.u32().map_err(err)? as usize;
        let mut titles = Vec::new();
        for _ in 0..count {
            r.bytes(8).map_err(err)?;
            let index = r.u16().map_err(err)? as usize;
            titles.push(
                strings
                    .get(index)
                    .ok_or("combat library: title index")?
                    .clone(),
            );
        }
        let mut species = BTreeMap::new();
        for title in titles {
            let o = PropertyObject::read(&mut r, strings).map_err(err)?;
            if o.class(strings) != "gCCombatSpecies" {
                return Err(format!("combat library: {title} is not a gCCombatSpecies"));
            }
            let Some(ClassData::Raw(data)) = o.body.as_ref().map(|b| &b.data) else {
                return Err(format!("combat library: {title} has no class data"));
            };
            // u16 version, then styles, moves and FightAIs, each u32 count + objects.
            let mut c = Reader::new(data);
            if c.u16().map_err(err)? != 1 {
                return Err(format!(
                    "combat library: {title} unreviewed species data version"
                ));
            }
            let mut lists = Vec::new();
            for _ in 0..3 {
                let n = c.u32().map_err(err)?;
                let mut names = Vec::new();
                for _ in 0..n {
                    let item = PropertyObject::read(&mut c, strings).map_err(err)?;
                    names.push(object_name(&item, strings).map_err(|e| format!("{title}: {e}"))?);
                }
                lists.push(names);
            }
            if c.remaining() != 0 {
                return Err(format!("combat library: {title} has trailing class data"));
            }
            let stem = title
                .strip_suffix(".xcs")
                .ok_or_else(|| format!("combat library: title {title:?} without .xcs"))?;
            let key = ascii_key(stem)?;
            for ai in &lists[2] {
                ascii_key(ai)?;
            }
            let fight_ais = lists.pop().unwrap();
            let moves = lists.pop().unwrap().len();
            let entry = CombatSpecies {
                title: title.clone(),
                styles: lists.pop().unwrap(),
                moves,
                fight_ais,
            };
            if key.is_empty() || species.insert(key, entry).is_some() {
                return Err(format!(
                    "combat library: empty or duplicate species key {title:?}"
                ));
            }
        }
        if r.remaining() != 0 {
            return Err("combat library: trailing archive body bytes".into());
        }
        Ok(Self { species })
    }

    pub fn load(vfs: &GameVfs) -> Result<Self> {
        let entry = vfs
            .find(LIBRARY_SCOPE, LIBRARY_FILE)
            .map_err(|e| e.to_string())?;
        Self::parse(&vfs.read(entry).map_err(|e| e.to_string())?)
    }

    /// gCCombatSystem_PS::GetSpecies: lower-cased lookup; empty and non-ASCII names do not resolve.
    pub fn get(&self, name: &str) -> Option<&CombatSpecies> {
        self.species.get(&ascii_key(name).ok()?)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &CombatSpecies)> {
        self.species.iter()
    }
}

/// Names a changed set must resolve: a nonempty species in `library` and Active/PassiveFightAI
/// empty (current style default) or in that species' FightAI list. Ten native GetSpecies
/// callers dereference the result unchecked; an unresolved FightAI silently disables the AI.
pub fn check_combat_names(
    object: &PropertyObject,
    strings: &[String],
    library: &CombatLibrary,
) -> Result<()> {
    let b = object
        .body
        .as_ref()
        .ok_or_else(|| format!("{CLASS}: empty property set"))?;
    let name = |field: &str| -> Result<String> {
        let p = b
            .props
            .get(strings, field)
            .ok_or_else(|| format!("{CLASS}: missing {field}"))?;
        match p
            .typed(strings)
            .map_err(|e| format!("{CLASS}: {field}: {e}"))?
        {
            Value::String(s) => Ok(s),
            _ => Err(format!("{CLASS}: {field} is not a bCString")),
        }
    };
    let species_name = name("CombatSpecies")?;
    let species = library.get(&species_name).ok_or_else(|| {
        format!("{CLASS}: CombatSpecies {species_name:?} does not resolve in {LIBRARY_FILE}")
    })?;
    for field in ["ActiveFightAI", "PassiveFightAI"] {
        let ai = name(field)?;
        if !ai.is_empty() && !species.has_fight_ai(&ai) {
            return Err(format!(
                "{CLASS}: {field} {ai:?} is not a FightAI of species {species_name:?}"
            ));
        }
    }
    Ok(())
}

/// Retained actor systems only; none becomes editable through this profile.
pub const PEERS: &[&str] = super::character_movement::PEERS;
const NAMES: &[&str] = &["CombatSpecies", "ActiveFightAI", "PassiveFightAI"];

/// Authored donor state. Runtime attacker/mode/voice changes need a separate policy.
pub fn validate_combat_donor(object: &PropertyObject, strings: &[String]) -> Result<()> {
    check_combat_system_schema(object, strings)?;
    if !matches!(
        object.typed(strings, "FightAIMode"),
        Ok(Value::Enum { value: 0, .. })
    ) || !matches!(
        object.typed(strings, "ActiveAttacker"),
        Ok(Value::EntityProxy(None))
    ) || !matches!(object.typed(strings, "FightVoice"), Ok(Value::String(s)) if s.is_empty())
    {
        return Err(format!(
            "{CLASS}: unreviewed FightAIMode, ActiveAttacker or FightVoice"
        ));
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub(crate) struct SavePolicy {
    frames: Vec<Vec<u8>>,
    strings: std::sync::Arc<[String]>,
    owner_frame: Option<Vec<u8>>,
}
impl SavePolicy {
    pub(super) fn new(
        before: Option<&super::Entry>,
        entries: &[super::Entry],
        strings: &[String],
        template: bool,
        library: &CombatLibrary,
    ) -> Result<Self> {
        let before = before.ok_or_else(|| format!("{CLASS}: adding CombatSystem is refused"))?;
        let after = entries
            .iter()
            .find(|e| e.object.class(strings) == CLASS)
            .ok_or_else(|| format!("{CLASS}: removing CombatSystem is refused"))?;
        check_combat_system_schema(&before.object, strings)?;
        validate_combat_donor(&after.object, strings)?;
        check_combat_names(&after.object, strings, library)?;
        // Normalize just the three permitted string values. Everything else, including
        // outer wrappers/magic and the rendering bit, must be the recipient's exact bytes.
        let mut retained = after.clone();
        for (old, new) in before
            .object
            .body
            .as_ref()
            .unwrap()
            .props
            .list
            .iter()
            .zip(&mut retained.object.body.as_mut().unwrap().props.list)
        {
            if NAMES.contains(&strings[old.name.0 as usize].as_str()) {
                new.value.clone_from(&old.value);
            }
        }
        if retained.bytes(template) != before.bytes(template) {
            return Err(format!(
                "{CLASS}: replacement changes retained fields or wrapper/header"
            ));
        }
        let classes: std::collections::BTreeSet<_> =
            entries.iter().map(|e| e.object.class(strings)).collect();
        if !classes.contains("gCNPC_PS") || classes.contains("gCItem_PS") {
            return Err(format!(
                "{CLASS}: replacements require an NPC owner without Item"
            ));
        }
        for class in classes {
            if !PEERS.contains(&class) {
                return Err(format!("{CLASS}: owner peer {class} is not reviewed"));
            }
        }
        Ok(Self {
            frames: entries.iter().map(|e| e.bytes(template)).collect(),
            strings: strings.into(),
            owner_frame: None,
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
    pub(crate) fn validate(
        &self,
        index: &crate::references::Index,
        key: crate::references::Key,
        library: &CombatLibrary,
    ) -> Result<()> {
        let (objects, strings, _, frames) = index.authored_owner(key)?;
        if !strings.starts_with(&self.strings) || frames != self.frames {
            return Err(format!(
                "{CLASS}: final save changes planned sets, peer frames or string bindings"
            ));
        }
        let object = objects
            .iter()
            .find(|o| o.class(&strings) == CLASS)
            .ok_or_else(|| format!("{CLASS}: final save removes CombatSystem"))?;
        validate_combat_donor(object, &strings)?;
        check_combat_names(object, &strings, library)?;
        if self.owner_frame.as_ref() != Some(&index.owner_envelope_frame(key)?) {
            return Err(format!(
                "{CLASS}: final save changes owner/ancestor envelope or hierarchy"
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "combat_system_tests.rs"]
mod tests;
