//! Read-only mounted set inventory: layouts, peers, native IDs and reference dependencies.
use risen_formats::{
    archive::StrRef,
    lrent::Lrent,
    property_sets::{self, Donor},
    props::{ClassData, PropertyObject},
    references::{self, Resolution},
    strs::StrWalk,
    tple::Tple,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Serialize)]
struct Class {
    native_type_id: Option<u16>,
    layer_sets: usize,
    template_sets: usize,
    versions: BTreeMap<u16, usize>,
    raw_bytes: BTreeMap<usize, usize>,
    properties: BTreeMap<String, BTreeMap<String, usize>>,
    peers: BTreeMap<String, usize>,
    donor_accepted: usize,
    donor_refusals: BTreeMap<String, usize>,
    copy_layout_gaps: BTreeMap<String, usize>,
    guid_refs: BTreeMap<String, usize>,
    name_refs: BTreeMap<String, usize>,
    reference_gaps: BTreeMap<String, usize>,
    sample: String,
}

#[derive(Default, Serialize)]
struct Inventory {
    files: usize,
    entities: usize,
    sets: usize,
    guid_refs_outside_sets: usize,
    name_refs_outside_sets: usize,
    reference_gaps_outside_sets: usize,
    classes: BTreeMap<String, Class>,
}

impl Inventory {
    fn entity(
        &mut self,
        strings: &[String],
        objects: &[&PropertyObject],
        donor_results: Vec<Result<Donor, String>>,
        template: bool,
        sample: &str,
    ) {
        self.entities += 1;
        let peers: BTreeSet<_> = objects
            .iter()
            .map(|o| o.class(strings).to_owned())
            .collect();
        for (object, donor) in objects.iter().zip(donor_results) {
            let name = object.class(strings);
            let class = self.classes.entry(name.into()).or_default();
            class.native_type_id = property_sets::class_type(name).map(|t| t.type_id);
            if template {
                class.template_sets += 1;
            } else {
                class.layer_sets += 1;
            }
            if class.sample.is_empty() {
                class.sample = sample.into();
            }
            for peer in peers.iter().filter(|p| p.as_str() != name) {
                *class.peers.entry(peer.clone()).or_default() += 1;
            }
            if let Some(body) = &object.body {
                *class.versions.entry(body.class_version).or_default() += 1;
                if let ClassData::Raw(raw) = &body.data {
                    *class.raw_bytes.entry(raw.len()).or_default() += 1;
                }
                for property in &body.props.list {
                    *class
                        .properties
                        .entry(strings[property.name.0 as usize].clone())
                        .or_default()
                        .entry(strings[property.ty.0 as usize].clone())
                        .or_default() += 1;
                }
            }
            match donor {
                Ok(_) => class.donor_accepted += 1,
                Err(why) => *class.donor_refusals.entry(why).or_default() += 1,
            }
            let mut copy = (*object).clone();
            let mut keep = |_: &mut StrRef| {};
            let mut walker = StrWalk::new(strings, &mut keep);
            walker.object(&mut copy);
            for gap in walker.unknown {
                *class.copy_layout_gaps.entry(gap.to_string()).or_default() += 1;
            }
            self.sets += 1;
        }
    }

    fn field_class(&mut self, field: &str) -> Option<&mut Class> {
        let mut parts = field.split('/');
        while let Some(part) = parts.next() {
            if part.starts_with("sets[") {
                return self.classes.get_mut(parts.next()?);
            }
        }
        None
    }

    fn references(&mut self, index: &references::Index) {
        for reference in index.references() {
            let resolution = match index.resolve(reference.target) {
                Resolution::Missing => "missing",
                Resolution::Ambiguous(_) => "ambiguous",
                Resolution::Unique(node) if node.document == reference.source.document => {
                    "same_document"
                }
                Resolution::Unique(_) => "external_document",
            };
            let key = format!("{:?}/{resolution}", reference.target.namespace);
            if let Some(class) = self.field_class(&reference.source.field) {
                *class.guid_refs.entry(key).or_default() += 1;
            } else {
                self.guid_refs_outside_sets += 1;
            }
        }
        for reference in index.name_references() {
            let resolution = match index.resolve_name(&reference.name) {
                Resolution::Missing => "missing",
                Resolution::Ambiguous(_) => "ambiguous",
                Resolution::Unique(node) if node.document == reference.source.document => {
                    "same_document"
                }
                Resolution::Unique(_) => "external_document",
            };
            if let Some(class) = self.field_class(&reference.source.field) {
                *class.name_refs.entry(resolution.into()).or_default() += 1;
            } else {
                self.name_refs_outside_sets += 1;
            }
        }
        for gap in index.gaps() {
            if let Some(class) = self.field_class(&gap.source.field) {
                *class.reference_gaps.entry(gap.reason.clone()).or_default() += 1;
            } else {
                self.reference_gaps_outside_sets += 1;
            }
        }
        assert_eq!(
            self.classes
                .values()
                .flat_map(|c| c.guid_refs.values())
                .sum::<usize>()
                + self.guid_refs_outside_sets,
            index.references().len()
        );
        assert_eq!(
            self.classes
                .values()
                .flat_map(|c| c.name_refs.values())
                .sum::<usize>()
                + self.name_refs_outside_sets,
            index.name_references().len()
        );
        assert_eq!(
            self.classes
                .values()
                .flat_map(|c| c.reference_gaps.values())
                .sum::<usize>()
                + self.reference_gaps_outside_sets,
            index.gaps().len()
        );
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("property_set_inventory GAME")?;
    let vfs = GameVfs::open(&game)?;
    let mut inventory = Inventory::default();
    let mut builder = references::Builder::new();
    for entry in vfs
        .files("data/common/projects", ".lrent")
        .chain(vfs.files("data/common/templates", ".tple"))
    {
        let bytes = vfs.read(entry)?;
        let written = if entry.path.to_ascii_lowercase().ends_with(".lrent") {
            let layer = Lrent::read(&bytes)?;
            builder.add_layer(&entry.path, &layer)?;
            for (i, entity) in layer.entities().iter().enumerate() {
                let objects: Vec<_> = entity.property_sets.iter().map(|s| &s.object).collect();
                let donors = objects
                    .iter()
                    .map(|o| Donor::from_layer(&layer, i, o.class(layer.strings())))
                    .collect();
                inventory.entity(
                    layer.strings(),
                    &objects,
                    donors,
                    false,
                    &format!("{}#{i}", entry.path),
                );
            }
            layer.write()
        } else {
            let template = Tple::read(&bytes)?;
            builder.add_template(&entry.path, &template)?;
            for (i, entity) in template.entities.iter().enumerate() {
                let objects: Vec<_> = entity.sets.iter().map(|s| &s.object).collect();
                let donors = objects
                    .iter()
                    .map(|o| Donor::from_template(&template, i, o.class(template.strings())))
                    .collect();
                inventory.entity(
                    template.strings(),
                    &objects,
                    donors,
                    true,
                    &format!("{}#{i}", entry.path),
                );
            }
            template.write()
        };
        assert_eq!(written, bytes, "{} round trip", entry.path);
        assert_eq!(vfs.read(entry)?, bytes, "{} input changed", entry.path);
        inventory.files += 1;
    }
    let index = builder.finish();
    inventory.references(&index);
    assert_eq!(inventory.files, index.document_count());
    assert_eq!(
        inventory.sets,
        inventory
            .classes
            .values()
            .map(|c| c.layer_sets + c.template_sets)
            .sum::<usize>()
    );
    assert!(inventory.files > 0);
    println!("{}", serde_json::to_string_pretty(&inventory)?);
    Ok(())
}
