use super::*;
#[cfg(test)]
#[path = "save_tests.rs"]
pub(crate) mod save_tests;
use crate::{
    document::FileChange,
    property_sets::{self as ps, Entry},
    references::{Index, Key, Namespace},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, LazyLock},
};

static SIGNATURES: LazyLock<BTreeSet<String>> = LazyLock::new(|| {
    let data: serde_json::Value = serde_json::from_str(include_str!(
        "../../../data/collider-peer-signatures-rev2045.json"
    ))
    .expect("checked collider signatures");
    data["signatures"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_owned())
        .collect()
});
#[derive(Debug, Clone)]
struct Creator {
    key: Key,
    envelope: Vec<u8>,
    frames: Vec<Vec<u8>>,
    strings: Arc<[String]>,
}
#[derive(Debug, Clone)]
pub(crate) struct SavePolicy {
    before: PropertyObject,
    frames: Vec<Vec<u8>>,
    strings: Arc<[String]>,
    owner_frame: Option<Vec<u8>>,
    creator: Option<Creator>,
    library: Option<Arc<Assets>>,
    assets: Vec<Arc<Asset>>,
}
impl SavePolicy {
    pub(in crate::property_sets) fn new(
        before_entries: &[Entry],
        entries: &[Entry],
        strings: &[String],
        template: bool,
    ) -> ps::Result<Self> {
        if template {
            return Err(format!("{CLASS}: template owners are read-only"));
        }
        let before = before_entries
            .iter()
            .find(|e| e.object.class(strings) == CLASS)
            .ok_or("collider addition is refused")?;
        let after = entries
            .iter()
            .find(|e| e.object.class(strings) == CLASS)
            .ok_or("collider removal is refused")?;
        check_collider_values(&before.object, &after.object, strings)?;
        let mut retained = after.clone();
        retained.object.body.as_mut().unwrap().props =
            before.object.body.as_ref().unwrap().props.clone();
        if retained.bytes(false) != before.bytes(false) {
            return Err("collider replacement changes wrapper/header bytes".into());
        }
        let mut peers: Vec<_> = entries
            .iter()
            .map(|e| e.object.class(strings))
            .filter(|c| *c != CLASS)
            .collect();
        peers.sort_unstable();
        let signature = if peers.is_empty() {
            "<none>".into()
        } else {
            peers.join(",")
        };
        if !SIGNATURES.contains(&signature) {
            return Err("collider owner peer signature is unreviewed".into());
        }
        if before_entries.len() != entries.len()
            || before_entries.iter().zip(entries).any(|(a, b)| {
                a.object.class(strings) != b.object.class(strings)
                    || (a.object.class(strings) != CLASS && a.bytes(false) != b.bytes(false))
            })
        {
            return Err("collider replacement changes retained peer/order bytes".into());
        }
        Ok(Self {
            before: before.object.clone(),
            frames: entries.iter().map(|e| e.bytes(false)).collect(),
            strings: strings.into(),
            owner_frame: None,
            creator: None,
            library: None,
            assets: Vec::new(),
        })
    }
    pub(crate) fn bind_owner(&mut self, index: &Index, key: Key) -> ps::Result<Key> {
        let node = index.require(key)?;
        if key.namespace != Namespace::Entity || !node.document.ends_with(".lrent") {
            return Err("collider replacement requires a mounted layer instance".into());
        }
        let creator = index
            .owner_template_binding(key)?
            .ok_or("collider owner without creator remains read-only")?;
        let target = index.require(creator)?;
        if target
            .classes
            .iter()
            .filter(|c| c.as_str() == CLASS)
            .count()
            != 1
        {
            return Err("collider creator must have exactly one collider role".into());
        }
        if index.owner_template_binding(creator)?.is_some() {
            return Err("indirect collider creator remains read-only".into());
        }
        let (objects, strings, _, frames) = index.authored_owner(creator)?;
        let object = objects
            .iter()
            .find(|o| o.class(&strings) == CLASS)
            .ok_or("creator collider is missing")?;
        let world = index.owner_layer_world_matrix(key)?;
        let library = index.collider_assets()?.clone();
        let mut assets = BTreeMap::new();
        library.geometry(&self.before, &self.strings, &world, &mut assets)?;
        library.geometry(object, &strings, &world, &mut assets)?;
        self.assets = assets.into_values().collect();
        self.library = Some(library);
        self.owner_frame = Some(index.owner_envelope_frame(key)?);
        self.creator = Some(Creator {
            key: creator,
            envelope: index.owner_envelope_frame(creator)?,
            frames,
            strings: strings.into(),
        });
        Ok(creator)
    }
    pub(crate) fn validate(
        &self,
        index: &Index,
        key: Key,
        changes: &[FileChange],
    ) -> ps::Result<()> {
        let (objects, strings, _, frames) = index.authored_owner(key)?;
        if !index.require(key)?.document.ends_with(".lrent")
            || !strings.starts_with(&self.strings)
            || frames != self.frames
        {
            return Err("collider final save changes planned sets/peers/string bindings".into());
        }
        let object = objects
            .iter()
            .find(|o| o.class(&strings) == CLASS)
            .ok_or("collider final save removes the set")?;
        check_collider_values(&self.before, object, &strings)?;
        if self.owner_frame.as_ref() != Some(&index.owner_envelope_frame(key)?) {
            return Err("collider final save changes owner/ancestor envelope or hierarchy".into());
        }
        let creator = self
            .creator
            .as_ref()
            .ok_or("collider creator guard is unbound")?;
        if index.owner_template_binding(key)? != Some(creator.key)
            || index.owner_template_binding(creator.key)?.is_some()
        {
            return Err("collider final save changes creator binding".into());
        }
        let (objects, strings, _, frames) = index.authored_owner(creator.key)?;
        if !strings.starts_with(&creator.strings)
            || frames != creator.frames
            || index.owner_envelope_frame(creator.key)? != creator.envelope
            || objects
                .iter()
                .filter(|o| o.class(&strings) == CLASS)
                .count()
                != 1
        {
            return Err("collider final save changes checked creator template".into());
        }
        self.library
            .as_ref()
            .ok_or("collider resource guard is unbound")?
            .validate(&self.assets, changes)
    }
}
