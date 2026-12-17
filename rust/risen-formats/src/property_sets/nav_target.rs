//! OnlyPlayerAsTarget replacement for the reviewed mounted World attack paths.

use super::{Donor, Edit, Entry, Report, Result, SetChange, navigation, navigation_save};
use crate::{
    lrent::PropertyId,
    references::{Index, Key, Namespace},
    registry::{self, SelectedLayer},
    value::Value,
};
use std::{collections::BTreeMap, sync::Arc};

pub(super) const CLASS: &str = "gCNavPath_PS";
const ZONE: &str = "gCNavZone_PS";
const WORLD: &str = "data/common/projects/world/world.wrl";
const LOW: &str = "data/common/templates/navigation/navzones/nav_path_attack_low.tple";
const HIGH: &str = "data/common/templates/navigation/navzones/nav_path_attack_high.tple";
const FLAG: usize = 3;

pub(super) fn replace(
    entries: &mut [Entry],
    strings: &mut Vec<String>,
    names: &BTreeMap<String, usize>,
    edits: &[Edit],
    owner: PropertyId,
    mounted: bool,
    mut report: Report,
) -> Result<Report> {
    if !mounted {
        return Err(
            "NavPath target flag needs an existing mounted layer owner and project snapshot".into(),
        );
    }
    let [Edit::Replace(donor)] = edits else {
        return Err(
            "NavPath target flag requires one replacement without presence or mixed edits".into(),
        );
    };
    if names.len() != 1 || !names.contains_key(CLASS) {
        return Err("NavPath target flag needs an ordinary one-set attack path".into());
    }
    let entry = &mut entries[names[CLASS]];
    let Donor {
        entry: proposed,
        strings: donor_strings,
        ..
    } = donor;
    let original = navigation::check_navigation_schema(&entry.object, strings)?;
    let candidate = navigation::check_navigation_schema(&proposed.object, donor_strings)?;
    if original.wire_version != 43 || candidate.wire_version != 43 {
        return Err("NavPath target flag requires the existing v43 field".into());
    }
    let old_body = entry.object.body.as_ref().unwrap();
    let new_body = proposed.object.body.as_ref().unwrap();
    if entry.magic != proposed.magic
        || original.timestamp_bytes != candidate.timestamp_bytes
        || old_body
            .props
            .list
            .iter()
            .zip(&new_body.props.list)
            .enumerate()
            .any(|(index, (old, new))| index != FLAG && old.value != new.value)
    {
        return Err("NavPath replacement may change only OnlyPlayerAsTarget".into());
    }
    let [Value::EntityProxy(Some(a)), Value::EntityProxy(Some(b))] = &original.values[4..6] else {
        return Err("NavPath target flag needs two existing endpoint zone IDs".into());
    };
    let before = entry.bytes(false);
    entry.object.body.as_mut().unwrap().props.list[FLAG]
        .set_typed(strings, &candidate.values[FLAG], None)
        .map_err(|err| err.to_string())?;
    let after = entry.bytes(false);
    if before != after {
        report.changes.push(SetChange {
            class_name: CLASS.into(),
            type_id: original.type_id,
            before: Some(before),
            after: Some(after),
        });
    }
    report.navigation_policy = Some(navigation_save::SavePolicy::new(
        navigation_save::Profile::PathTarget(PathTarget {
            id: owner,
            endpoints: [*a, *b],
        }),
        entries,
        strings,
    ));
    Ok(report)
}

#[derive(Debug, Clone, Copy)]
pub(super) struct PathTarget {
    id: PropertyId,
    endpoints: [PropertyId; 2],
}

impl PathTarget {
    pub(super) fn check_creator(&self, index: &Index, owner: Key, creator: Key) -> Result<()> {
        let owner = index.require(owner)?;
        let template = index.require(creator)?;
        let expected = match owner.name.as_str() {
            "Nav_Path_Attack_Low" => LOW,
            "Nav_Path_Attack_High" => HIGH,
            _ => return Err("NavPath target flag requires a reviewed stock attack path".into()),
        };
        if template.document != expected || template.name != owner.name {
            return Err(
                "NavPath target flag requires the matching stock attack-path creator".into(),
            );
        }
        let (sets, strings, _, _) = index.authored_owner(creator)?;
        let [set] = sets.as_slice() else {
            return Err("NavPath target flag requires the ordinary one-set creator".into());
        };
        if set.class(&strings) != CLASS {
            return Err("NavPath target flag creator lacks its NavPath property set".into());
        }
        let schema = navigation::check_navigation_schema(set, &strings)?;
        if schema.wire_version != 43 || schema.values[FLAG] != Value::Bool(true) {
            return Err("NavPath target flag requires a restricted v43 creator".into());
        }
        Ok(())
    }

    pub(super) fn check_cache(
        &self,
        registration: &SelectedLayer,
        cache: Option<&[u8]>,
    ) -> Result<()> {
        if registration.world != WORLD {
            return Err("NavPath target flag is reviewed for World attack paths".into());
        }
        crate::xnav::check_path_binding(
            cache.ok_or("NavPath target flag requires the selected-world navigation cache")?,
            self.id,
            self.endpoints,
        )
        .map_err(|err| err.to_string())
    }

    pub(super) fn endpoints(
        &self,
        index: &Index,
        registry: &registry::Index,
    ) -> Result<[Endpoint; 2]> {
        let [a, b] = self.endpoints.map(|id| Endpoint::read(index, registry, id));
        Ok([a?, b?])
    }
}

#[derive(Debug, Clone)]
pub(super) struct Endpoint {
    registration: SelectedLayer,
    frame: Vec<u8>,
    set: Vec<u8>,
    strings: Arc<[String]>,
}

impl Endpoint {
    fn read(index: &Index, registry: &registry::Index, id: PropertyId) -> Result<Self> {
        let key = Key {
            namespace: Namespace::Entity,
            guid: id.guid,
        };
        let owner = index.require(key)?;
        if index.layer_owner_id(key)? != id {
            return Err("NavPath endpoint zone property ID differs from the layer".into());
        }
        let registration = SelectedLayer::find(registry, &owner.document)?;
        if registration.world != WORLD {
            return Err("NavPath endpoint zone is outside the selected World".into());
        }
        let (sets, strings, _, frames) = index.authored_owner(key)?;
        let mut zones = sets
            .iter()
            .enumerate()
            .filter(|(_, set)| set.class(&strings) == ZONE);
        let (slot, set) = zones
            .next()
            .ok_or("NavPath endpoint must retain its NavZone set")?;
        if zones.next().is_some() {
            return Err("NavPath endpoint has multiple NavZone sets".into());
        }
        navigation::check_navigation_schema(set, &strings)?;
        Ok(Self {
            registration,
            frame: index.owner_envelope_frame(key)?,
            set: frames[slot].clone(),
            strings: strings.into(),
        })
    }

    pub(super) fn matches(&self, before: &Self) -> bool {
        self.registration == before.registration
            && self.frame == before.frame
            && self.set == before.set
            && self.strings.starts_with(&before.strings)
    }
}

#[cfg(test)]
#[path = "nav_target_tests.rs"]
mod tests;
