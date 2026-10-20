//! Read-only census and operation probes of LRENT/TPLE property sets. No installed file writes.
use risen_formats::{
    lrent::Lrent,
    pak::Pak,
    property_sets::{self as ps, Donor, Edit},
    props::{ClassData, PropertyObject},
    tple::Tple,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Default, Serialize)]
struct Class {
    ids: BTreeMap<u16, usize>,
    versions: BTreeMap<u16, usize>,
    data_sizes: BTreeMap<usize, usize>,
    properties: BTreeMap<String, String>,
    sample: String,
}
#[derive(Default, Serialize)]
struct Check {
    files: usize,
    entities: usize,
    sets: usize,
    wrapper_version_mismatches: usize,
    layer_magic: BTreeMap<u32, usize>,
    template_magic: BTreeMap<u32, usize>,
    classes: BTreeMap<String, Class>,
    configurations: BTreeMap<String, usize>,
    probes: Probes,
}
const REVIEWED: &[&str] = &[
    "eCMesh_PS",
    "eCIlluminated_PS",
    "eCBillboard_PS",
    "eCDecal_PS",
    "eCStrip_PS",
];
#[derive(Default, Serialize)]
struct Probes {
    attempts: usize,
    noops: BTreeMap<String, usize>,
    removals: BTreeMap<String, usize>,
    additions: BTreeMap<String, usize>,
    value_replacements: BTreeMap<String, usize>,
    cross_document_additions: BTreeMap<String, usize>,
    cross_document_cycles: BTreeMap<String, usize>,
    cycle_samples: BTreeMap<String, String>,
    retained_resources: usize,
    conservative_aggregate_plans: usize,
    targeted_template_checks: BTreeMap<String, String>,
    refused: BTreeMap<String, usize>,
    refusal_samples: BTreeMap<String, String>,
    #[serde(skip)]
    sampled: BTreeMap<String, usize>,
    #[serde(skip)]
    donors: BTreeMap<String, Donor>,
}
impl Probes {
    fn refusal(&mut self, operation: &str, error: String, path: &str) {
        *self.refused.entry(operation.into()).or_default() += 1;
        self.refusal_samples
            .entry(format!("{operation}: {error}"))
            .or_insert_with(|| path.into());
    }
    fn sample(&mut self, kind: &str, classes: &[String], class: &str) -> bool {
        let mut sorted = classes.to_vec();
        sorted.sort();
        let key = format!("{kind}:{class}:{}", sorted.join(","));
        let count = self.sampled.entry(key).or_default();
        *count += 1;
        *count <= 2
    }
    fn layer(&mut self, l: &Lrent, path: &str, vfs: &mut GameVfs) {
        for i in 1..l.entities().len() {
            let classes: Vec<_> = l.entities()[i]
                .property_sets
                .iter()
                .map(|s| s.object.class(l.strings()).into())
                .collect();
            for &class in REVIEWED.iter().filter(|c| classes.iter().any(|s| s == **c)) {
                if !self.sample("lrent", &classes, class) {
                    continue;
                }
                self.attempts += 1;
                let d = match Donor::from_layer(l, i, class) {
                    Ok(d) => d,
                    Err(e) => {
                        self.refusal("donor", e, path);
                        continue;
                    }
                };
                let original = l.write();
                match ps::plan_layer(l, i, &[Edit::Replace(d.clone())], vfs) {
                    Ok(p) => {
                        assert_eq!(p.after_bytes(), original);
                        assert!(p.report().changes.is_empty());
                        self.retained_resources += p.report().retained_resources.len();
                        *self.noops.entry(class.into()).or_default() += 1;
                    }
                    Err(e) => self.refusal("layer-noop", e, path),
                }
                if let Some(other) = self.donors.get(class) {
                    match ps::plan_layer(l, i, &[Edit::Replace(other.clone())], vfs) {
                        Ok(p) if !p.report().changes.is_empty() => {
                            *self.value_replacements.entry(class.into()).or_default() += 1;
                        }
                        Ok(_) => {}
                        Err(e) => self.refusal("cross-replace", e, path),
                    }
                }
                match ps::plan_layer(l, i, &[Edit::Remove(class.into())], vfs) {
                    Ok(p) => {
                        let mut changed = l.clone();
                        p.apply_layer(&mut changed).unwrap();
                        assert_eq!(
                            Lrent::read(&changed.write()).unwrap().write(),
                            changed.write()
                        );
                        assert_eq!(
                            changed.entities()[i].property_sets.len() + 1,
                            l.entities()[i].property_sets.len()
                        );
                        *self.removals.entry(class.into()).or_default() += 1;
                        match ps::plan_layer(&changed, i, &[Edit::Add(d.clone())], vfs) {
                            Ok(p) => {
                                p.apply_layer(&mut changed).unwrap();
                                // Add appends a set. Compare each object's exact bytes, independent of order;
                                // a fresh bounds calculation may intentionally differ from cached authored bounds.
                                for old in &l.entities()[i].property_sets {
                                    let new = changed.entities()[i]
                                        .property_sets
                                        .iter()
                                        .find(|s| {
                                            s.object.class(changed.strings())
                                                == old.object.class(l.strings())
                                        })
                                        .unwrap();
                                    let mut a = risen_formats::bin_io::Writer::default();
                                    let mut b = risen_formats::bin_io::Writer::default();
                                    old.object.write(&mut a);
                                    new.object.write(&mut b);
                                    assert_eq!(a.buf, b.buf);
                                    assert_eq!(old.unknown, new.unknown);
                                    assert_eq!(old.magic, new.magic);
                                }
                                *self.additions.entry(class.into()).or_default() += 1;
                            }
                            Err(e) => self.refusal("layer-add-back", e, path),
                        }
                    }
                    Err(e) => self.refusal("layer-remove", e, path),
                }
                // A real changed donor: vary a finite field, rather than only testing no-ops.
                let mut source = l.clone();
                let field = match class {
                    "eCMesh_PS" => "MeshFileName",
                    "eCIlluminated_PS" => "StaticLightingType",
                    "eCStrip_PS" => "OffsetLeft",
                    _ => "Offset",
                };
                let strings = source.strings().to_vec();
                let props = &mut source.context_mut().unwrap().entities[i]
                    .property_sets
                    .iter_mut()
                    .find(|s| s.object.class(&strings) == class)
                    .unwrap()
                    .object
                    .body
                    .as_mut()
                    .unwrap()
                    .props;
                if let Some(p) = props
                    .list
                    .iter_mut()
                    .find(|p| strings[p.name.0 as usize] == field)
                {
                    let value = p.typed(&strings).unwrap();
                    let next = match value {
                        risen_formats::value::Value::Vector3(mut v) => {
                            v[1] += 1.;
                            Some(risen_formats::value::Value::Vector3(v))
                        }
                        _ => None,
                    };
                    if let Some(next) = next {
                        let mut table = strings.clone();
                        p.set_typed(&mut table, &next, None).unwrap();
                        assert_eq!(table, strings);
                        let modified = Donor::from_layer(&source, i, class).unwrap();
                        match ps::plan_layer(l, i, &[Edit::Replace(modified)], vfs) {
                            Ok(p) => {
                                assert!(!p.report().changes.is_empty());
                                *self.value_replacements.entry(class.into()).or_default() += 1;
                            }
                            Err(e) => self.refusal("layer-replace", e, path),
                        }
                    }
                }
                // Cross-table addition from an actual earlier file, targeting a missing reviewed set.
                for (other, donor) in self.donors.clone() {
                    if classes.contains(&other) {
                        continue;
                    }
                    match ps::plan_layer(l, i, &[Edit::Add(donor)], vfs) {
                        Ok(p) => {
                            assert_eq!(p.report().changes.len(), 1);
                            self.conservative_aggregate_plans +=
                                usize::from(p.report().conservative_aggregate_bounds);
                            *self
                                .cross_document_additions
                                .entry(other.clone())
                                .or_default() += 1;
                            // Exercise removal after adding to a real owner with another exact
                            // bounds source. Removing a native owner's last source must still refuse.
                            let mut changed = l.clone();
                            let added_bounds = p.report().bounds.as_ref().map(|b| b.local_box);
                            assert_eq!(added_bounds.is_some(), other != "eCIlluminated_PS");
                            p.apply_layer(&mut changed).unwrap();
                            if let Some(expected) = added_bounds {
                                assert_eq!(changed.entities()[i].local_box, expected);
                            }
                            match ps::plan_layer(&changed, i, &[Edit::Remove(other.clone())], vfs) {
                                Ok(p) => {
                                    assert_eq!(p.report().changes.len(), 1);
                                    self.conservative_aggregate_plans +=
                                        usize::from(p.report().conservative_aggregate_bounds);
                                    let restored_bounds =
                                        p.report().bounds.as_ref().map(|b| b.local_box);
                                    assert_eq!(
                                        restored_bounds.is_some(),
                                        other != "eCIlluminated_PS"
                                    );
                                    p.apply_layer(&mut changed).unwrap();
                                    if let Some(expected) = restored_bounds {
                                        assert_eq!(changed.entities()[i].local_box, expected);
                                        assert_eq!(
                                            changed.context().unwrap().context_box,
                                            Some(
                                                changed.context().unwrap().computed_root_bounds().0
                                            )
                                        );
                                    }
                                    assert_eq!(
                                        Lrent::read(&changed.write()).unwrap().write(),
                                        changed.write()
                                    );
                                    // Original peer sets, identity and pose survive the complete cycle.
                                    let before = &l.entities()[i];
                                    let after = &changed.entities()[i];
                                    assert_eq!(before.id, after.id);
                                    assert_eq!(before.local_matrix, after.local_matrix);
                                    assert_eq!(before.world_matrix, after.world_matrix);
                                    assert_eq!(
                                        format!("{:?}", before.property_sets),
                                        format!("{:?}", after.property_sets)
                                    );
                                    assert!(risen_formats::bounds::valid_box(after.local_box));
                                    assert_eq!(
                                        after.world_box,
                                        risen_formats::lrent::transform_box(
                                            after.local_box,
                                            &after.world_matrix
                                        )
                                    );
                                    let mut ancestors = vec![i];
                                    let mut node = i;
                                    while let Some(parent) = l.context().unwrap().parent(node) {
                                        ancestors.push(parent);
                                        node = parent;
                                    }
                                    for (index, entity) in l.entities().iter().enumerate() {
                                        if !ancestors.contains(&index) {
                                            assert_eq!(
                                                format!("{entity:?}"),
                                                format!("{:?}", changed.entities()[index])
                                            );
                                        }
                                    }
                                    *self
                                        .cross_document_cycles
                                        .entry(other.clone())
                                        .or_default() += 1;
                                    self.cycle_samples
                                        .entry(other)
                                        .or_insert_with(|| format!("{path} [{i}]"));
                                }
                                Err(e) => self.refusal("cross-add-remove", e, path),
                            }
                        }
                        Err(e) => self.refusal("cross-add", e, path),
                    }
                }
                self.donors.entry(class.into()).or_insert(d);
                assert_eq!(l.write(), original);
            }
        }
    }
    fn template(&mut self, t: &Tple, path: &str, vfs: &mut GameVfs) {
        let Some(e) = t.template() else {
            return;
        };
        if path.ends_with("Obj_EVT_Special_Titan_FarAway_01.tple") {
            let class = "eCBillboard_PS";
            let original = t.write();
            let donor = Donor::from_template(t, 1, class).unwrap();
            let plan = ps::plan_template(t, &[Edit::Replace(donor)], vfs).unwrap();
            assert_eq!(plan.after_bytes(), original);
            assert_eq!(plan.report().retained_resources.len(), 1);
            assert!(plan.report().resources.is_empty());
            let mut source = t.clone();
            let strings = source.strings().to_vec();
            let offset = source.entities[1]
                .sets
                .iter_mut()
                .find(|s| s.object.class(&strings) == class)
                .unwrap()
                .object
                .body
                .as_mut()
                .unwrap()
                .props
                .list
                .iter_mut()
                .find(|p| strings[p.name.0 as usize] == "Offset")
                .unwrap();
            let risen_formats::value::Value::Vector3(mut value) = offset.typed(&strings).unwrap()
            else {
                panic!("billboard Offset");
            };
            value[1] += 1.;
            offset.value = value.iter().flat_map(|v| v.to_le_bytes()).collect();
            let donor = Donor::from_template(&source, 1, class).unwrap();
            // The vanilla owner also has an unreviewed mover. No-op must work, but
            // changing its Offset must still refuse that independent dependency.
            let error = ps::plan_template(t, &[Edit::Replace(donor)], vfs).unwrap_err();
            assert!(error.contains("eCMover_PS"), "{error}");
            assert_eq!(t.write(), original);
            self.targeted_template_checks.insert(
                path.into(),
                "byte-identical noop; changed Offset correctly refuses unreviewed eCMover_PS"
                    .into(),
            );
        }
        let classes: Vec<_> = e
            .sets
            .iter()
            .map(|s| s.object.class(t.strings()).into())
            .collect();
        for &class in REVIEWED.iter().filter(|c| classes.iter().any(|s| s == **c)) {
            if !self.sample("tple", &classes, class) {
                continue;
            }
            self.attempts += 1;
            let d = match Donor::from_template(t, 1, class) {
                Ok(d) => d,
                Err(e) => {
                    self.refusal("donor", e, path);
                    continue;
                }
            };
            let original = t.write();
            match ps::plan_template(t, &[Edit::Replace(d.clone())], vfs) {
                Ok(p) => {
                    assert_eq!(p.after_bytes(), original);
                    assert!(p.report().changes.is_empty());
                    self.retained_resources += p.report().retained_resources.len();
                    *self.noops.entry(class.into()).or_default() += 1;
                }
                Err(e) => self.refusal("template-noop", e, path),
            }
            match ps::plan_template(t, &[Edit::Remove(class.into())], vfs) {
                Ok(p) => {
                    let mut changed = t.clone();
                    p.apply_template(&mut changed).unwrap();
                    assert_eq!(
                        Tple::read(&changed.write()).unwrap().write(),
                        changed.write()
                    );
                    *self.removals.entry(class.into()).or_default() += 1;
                    match ps::plan_template(&changed, &[Edit::Add(d.clone())], vfs) {
                        Ok(p) => {
                            assert_eq!(p.report().changes.len(), 1);
                            *self.additions.entry(class.into()).or_default() += 1;
                        }
                        Err(e) => self.refusal("template-add-back", e, path),
                    }
                }
                Err(e) => self.refusal("template-remove", e, path),
            }
            self.donors.entry(class.into()).or_insert(d);
            assert_eq!(t.write(), original);
        }
    }
}
impl Check {
    fn entity(
        &mut self,
        strings: &[String],
        sets: Vec<(u16, &PropertyObject)>,
        path: &str,
        index: usize,
    ) {
        self.entities += 1;
        let mut configuration = Vec::new();
        for (id, object) in sets {
            let class_name = object.class(strings).to_owned();
            configuration.push(class_name.clone());
            let class = self.classes.entry(class_name).or_default();
            if class.sample.is_empty() {
                class.sample = format!("{path} [{index}]");
            }
            *class.ids.entry(id).or_default() += 1;
            if let Some(body) = &object.body {
                self.wrapper_version_mismatches += usize::from(id != body.class_version);
                *class.versions.entry(body.class_version).or_default() += 1;
                if let ClassData::Raw(data) = &body.data {
                    *class.data_sizes.entry(data.len()).or_default() += 1;
                }
                for p in &body.props.list {
                    class.properties.insert(
                        strings[p.name.0 as usize].clone(),
                        strings[p.ty.0 as usize].clone(),
                    );
                }
            }
            self.sets += 1;
        }
        configuration.sort();
        *self
            .configurations
            .entry(configuration.join(","))
            .or_default() += 1;
    }
}
fn main() {
    let mut check = Check::default();
    let mut args = std::env::args().skip(1);
    let first = args
        .next()
        .expect("[--probe GAME] projects.pak templates.pak");
    let mut vfs = if first == "--probe" {
        Some(GameVfs::open(args.next().expect("game path")).unwrap())
    } else {
        None
    };
    let paths = if vfs.is_some() {
        args.collect::<Vec<_>>()
    } else {
        std::iter::once(first).chain(args).collect()
    };
    for path in paths {
        let pak = Pak::open(path).unwrap();
        for entry in &pak.entries {
            let name = entry.path.to_ascii_lowercase();
            if !name.ends_with(".lrent") && !name.ends_with(".tple") {
                continue;
            }
            let raw = pak.read(entry).unwrap();
            let written = if name.ends_with(".lrent") {
                let l = Lrent::read(&raw).unwrap();
                if let Some(vfs) = &mut vfs {
                    check.probes.layer(&l, &entry.path, vfs);
                }
                for (i, entity) in l.entities().iter().enumerate() {
                    for set in &entity.property_sets {
                        *check.layer_magic.entry(set.magic).or_default() += 1;
                    }
                    check.entity(
                        l.strings(),
                        entity
                            .property_sets
                            .iter()
                            .map(|s| (s.unknown, &s.object))
                            .collect(),
                        &entry.path,
                        i,
                    );
                }
                l.write()
            } else {
                let t = Tple::read(&raw).unwrap();
                if let Some(vfs) = &mut vfs {
                    check.probes.template(&t, &entry.path, vfs);
                }
                for (i, entity) in t.entities.iter().enumerate() {
                    for set in &entity.sets {
                        *check.template_magic.entry(set.magic).or_default() += 1;
                    }
                    check.entity(
                        t.strings(),
                        entity.sets.iter().map(|s| (s.id, &s.object)).collect(),
                        &entry.path,
                        i,
                    );
                }
                t.write()
            };
            assert_eq!(written, raw, "{}", entry.path);
            check.files += 1;
        }
    }
    println!("{}", serde_json::to_string_pretty(&check).unwrap());
}
