use super::*;
#[cfg(test)]
#[path = "save_tests.rs"]
mod tests;
use crate::{
    document::FileChange,
    property_sets::{
        Entry,
        collider::{self, Asset, Assets},
    },
    references::{Index, Key, Namespace},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, LazyLock},
};

static SIGNATURES: LazyLock<BTreeSet<String>> = LazyLock::new(|| {
    let d: serde_json::Value = serde_json::from_str(include_str!(
        "../../../data/rigidbody-peer-signatures-rev2045.json"
    ))
    .expect("checked rigid-body signatures");
    d["signatures"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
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
    template: bool,
    owner_frame: Option<Vec<u8>>,
    creator: Option<Creator>,
    library: Option<Arc<Assets>>,
    assets: Vec<Arc<Asset>>,
}
fn check_owner(objects: &[PropertyObject], strings: &[String]) -> Result<(), String> {
    let mut peers = objects
        .iter()
        .map(|o| o.class(strings))
        .filter(|&s| s != CLASS)
        .collect::<Vec<_>>();
    peers.sort_unstable();
    if objects.iter().filter(|o| o.class(strings) == CLASS).count() != 1
        || !SIGNATURES.contains(&peers.join(","))
    {
        return Err("rigid-body ordinary Item peer signature is unreviewed".into());
    }
    Ok(())
}
impl SavePolicy {
    pub(in crate::property_sets) fn new(
        before_entries: &[Entry],
        entries: &[Entry],
        strings: &[String],
        template: bool,
    ) -> Result<Self, String> {
        let old = before_entries
            .iter()
            .find(|e| e.object.class(strings) == CLASS)
            .ok_or("rigid-body addition is refused")?;
        let new = entries
            .iter()
            .find(|e| e.object.class(strings) == CLASS)
            .ok_or("rigid-body removal is refused")?;
        check_rigid_body_values(&old.object, &new.object, strings)?;
        let mut retained = new.clone();
        retained.object.body.as_mut().unwrap().props =
            old.object.body.as_ref().unwrap().props.clone();
        if retained.bytes(template) != old.bytes(template) {
            return Err("rigid-body replacement changes wrapper/header bytes".into());
        }
        let objects = entries.iter().map(|e| e.object.clone()).collect::<Vec<_>>();
        check_owner(&objects, strings)?;
        if before_entries.len() != entries.len()
            || before_entries.iter().zip(entries).any(|(a, b)| {
                a.object.class(strings) != b.object.class(strings)
                    || (a.object.class(strings) != CLASS && a.bytes(template) != b.bytes(template))
            })
        {
            return Err("rigid-body replacement changes retained peer/order bytes".into());
        }
        Ok(Self {
            before: old.object.clone(),
            frames: entries.iter().map(|e| e.bytes(template)).collect(),
            strings: strings.into(),
            template,
            owner_frame: None,
            creator: None,
            library: None,
            assets: Vec::new(),
        })
    }
    pub(crate) fn bind_owner(&mut self, index: &Index, key: Key) -> Result<Option<Key>, String> {
        let node = index.require(key)?;
        if (key.namespace == Namespace::Template) != self.template
            || !node
                .document
                .ends_with(if self.template { ".tple" } else { ".lrent" })
        {
            return Err("rigid-body owner namespace/source differs".into());
        }
        let (objects, strings, _, _) = index.authored_owner(key)?;
        check_owner(&objects, &strings)?;
        let collider = objects
            .iter()
            .find(|o| o.class(&strings) == collider::CLASS)
            .ok_or("rigid-body collider peer is missing")?;
        let world = index.owner_authoring_matrix(key)?;
        let library = index.collider_assets()?.clone();
        let mut assets = BTreeMap::new();
        library.geometry(collider, &strings, &world, &mut assets)?;
        let binding = index.owner_template_binding(key)?;
        if self.template {
            if binding.is_some() {
                return Err("indirect rigid-body template remains read-only".into());
            }
        } else {
            let creator = binding.ok_or("rigid-body owner without creator remains read-only")?;
            index.require(creator)?;
            if index.owner_template_binding(creator)?.is_some() {
                return Err("indirect rigid-body creator remains read-only".into());
            }
            let (objects, strings, _, frames) = index.authored_owner(creator)?;
            check_owner(&objects, &strings)?;
            let body = objects
                .iter()
                .find(|o| o.class(&strings) == CLASS)
                .ok_or("creator body is missing")?;
            check_rigid_body_values(body, body, &strings)?;
            let collider = objects
                .iter()
                .find(|o| o.class(&strings) == collider::CLASS)
                .ok_or("creator collider is missing")?;
            library.geometry(collider, &strings, &world, &mut assets)?;
            self.creator = Some(Creator {
                key: creator,
                envelope: index.owner_envelope_frame(creator)?,
                frames,
                strings: strings.into(),
            });
        }
        self.assets = assets.into_values().collect();
        self.library = Some(library);
        self.owner_frame = Some(index.owner_envelope_frame(key)?);
        Ok(binding)
    }
    pub(crate) fn validate(
        &self,
        index: &Index,
        key: Key,
        changes: &[FileChange],
    ) -> Result<(), String> {
        let (objects, strings, _, frames) = index.authored_owner(key)?;
        if (key.namespace == Namespace::Template) != self.template
            || !strings.starts_with(&self.strings)
            || frames != self.frames
        {
            return Err("rigid-body final save changes planned sets/peers/string bindings".into());
        }
        check_owner(&objects, &strings)?;
        let body = objects
            .iter()
            .find(|o| o.class(&strings) == CLASS)
            .ok_or("rigid-body final save removes body")?;
        check_rigid_body_values(&self.before, body, &strings)?;
        if self.owner_frame.as_ref() != Some(&index.owner_envelope_frame(key)?) {
            return Err(
                "rigid-body final save changes owner/ancestor envelope or hierarchy".into(),
            );
        }
        if index.owner_template_binding(key)? != self.creator.as_ref().map(|c| c.key) {
            return Err("rigid-body final save changes creator binding".into());
        }
        if let Some(c) = &self.creator {
            if index.owner_template_binding(c.key)?.is_some() {
                return Err("rigid-body final save introduces creator chain".into());
            }
            let (objects, strings, _, frames) = index.authored_owner(c.key)?;
            if !strings.starts_with(&c.strings)
                || frames != c.frames
                || index.owner_envelope_frame(c.key)? != c.envelope
            {
                return Err("rigid-body final save changes checked creator".into());
            }
            check_owner(&objects, &strings)?;
        }
        self.library
            .as_ref()
            .ok_or("rigid-body asset guard is unbound")?
            .validate(&self.assets, changes)
    }
}
