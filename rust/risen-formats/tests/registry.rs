//! Independent registration fixtures. No installed game files are changed.
use risen_formats::{
    archive::{Archive, StrRef},
    bin_io::Writer,
    lrent::{DynamicContext, DynamicLayer, Lrent},
    props::{ClassData, ObjectBody, Properties, Property, PropertyObject},
    registry::{self, Builder, EdgeKind, FileKind, Resolution},
    vfs::GameVfs,
};
use std::path::PathBuf;
const BASE: &str = "data/common/projects";

#[path = "registry/edits.rs"]
mod edits;

fn object(class: u16, data: ClassData, props: Vec<Property>) -> PropertyObject {
    PropertyObject {
        version: 1,
        body: Some(ObjectBody {
            unknown1: 1,
            unknown2: 1,
            class: StrRef(class),
            unknown3: 1,
            unknown4: 0,
            class_version: 200,
            unknown5: 201,
            props: Properties {
                version: 201,
                list: props,
            },
            data,
        }),
    }
}
fn project(class: &str, data: &[u8], names: &[&str], startup: Option<u8>) -> Vec<u8> {
    let mut body = Writer::default();
    body.u32(0xD0DEFADE);
    let props = startup
        .map(|v| Property {
            name: StrRef(1),
            ty: StrRef(2),
            version: 30,
            value: vec![v],
        })
        .into_iter()
        .collect();
    object(0, ClassData::Raw(data.into()), props).write(&mut body);
    Archive {
        version: 1,
        body: body.buf,
        table_version: 1,
        strings: [class, "EnabledOnStartup", "bool"]
            .into_iter()
            .chain(names.iter().copied())
            .map(String::from)
            .collect(),
    }
    .write()
}
fn world(reference: &str) -> Vec<u8> {
    project("gCWorld", &[200, 0, 3, 0], &[reference], None)
}
fn sector(layers: &[&str], enabled: u8, startup: Option<u8>) -> Vec<u8> {
    let mut data = Writer::default();
    data.u16(200);
    data.u8(enabled);
    data.u32(layers.len() as u32);
    data.u32(0xDEADBEEF);
    for i in 0..layers.len() {
        data.u16(i as u16 + 3);
    }
    project("gCSector", &data.buf, layers, startup)
}
fn layer() -> Vec<u8> {
    let context = object(
        1,
        ClassData::DynamicContext(Box::new(DynamicContext {
            version: 212,
            enabled: Some(1),
            unknown: None,
            context_box: Some([0.; 6]),
            entities: vec![],
            hierarchy: vec![(-1, -1)],
        })),
        vec![],
    );
    Lrent {
        archive: Archive {
            version: 1,
            body: vec![],
            table_version: 1,
            strings: vec!["gCDynamicLayer".into(), "eCEntityDynamicContext".into()],
        },
        body_magic: 0xD0DEFADE,
        root: object(
            0,
            ClassData::DynamicLayer(Box::new(DynamicLayer {
                magic: u64::from_le_bytes(*b"GENOMEDL"),
                version: 1,
                context,
            })),
            vec![],
        ),
    }
    .write()
}
fn graph(local: Option<&[u8]>) -> registry::Index {
    let mut builder = Builder::new();
    builder
        .add(
            &format!("{BASE}/World/World.wrl"),
            &world("#G3:/data/common/projects/World/World.wrldatasc"),
        )
        .unwrap();
    builder
        .add(
            &format!("{BASE}/World/World.wrldatasc"),
            b"; keep\r\n[Sector.List]\r\nEnabled=false\r\nDisabled=true\r\nAbsent=false\r\n",
        )
        .unwrap();
    builder
        .add(
            &format!("{BASE}/World/Enabled.sec"),
            &sector(&["LayerA", "MissingLayer"], 1, Some(1)),
        )
        .unwrap();
    builder
        .add(
            &format!("{BASE}/World/Disabled.sec"),
            &sector(&["LayerB"], 0, Some(0)),
        )
        .unwrap();
    builder
        .add(&format!("{BASE}/World/LayerA.lrent"), &layer())
        .unwrap();
    builder
        .add(&format!("{BASE}/World/LayerB.lrent"), &layer())
        .unwrap();
    if let Some(bytes) = local {
        builder
            .add(&format!("{BASE}/World/World_local.wrldatasc"), bytes)
            .unwrap();
    }
    builder.finish()
}

#[test]
fn registration_selection_and_sector_flags_are_separate_and_disabled_edges_survive() {
    let index = graph(None);
    let view = index.world_view("World").unwrap();
    assert!(view.local_world_data.is_none());
    assert!(!view.sectors[0].listed_value);
    assert!(view.sectors.iter().all(|s| s.selected_by_world)); // native initial selection, not processing.
    assert_eq!(view.sectors[0].sector_enabled, Some(1));
    assert_eq!(view.sectors[1].sector_enabled, Some(0));
    assert_eq!(view.sectors[1].sector_startup_enabled, Some(false));
    assert_eq!(
        index
            .incoming(&format!("{BASE}/World/Disabled.sec"))
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        index
            .incoming(&format!("{BASE}/World/LayerB.lrent"))
            .unwrap()
            .len(),
        1
    );
    assert_eq!(index.unresolved().count(), 2); // Absent sector + missing layer; optional local is excluded.
    assert!(matches!(view.sectors[2].sector, Resolution::Missing));
    assert!(
        index
            .assess_removal(&[format!("{BASE}/World/Disabled.sec")].into())
            .unwrap()
            .require_clear_registration_graph()
            .is_err()
    );
}

#[test]
fn local_list_overrides_selection_and_does_not_register_local_only_sectors() {
    let index = graph(Some(b"[Sector.List]\nENABLED=true\nLocalOnly=true\n"));
    let view = index.world_view("WORLD.WRL").unwrap();
    assert!(view.local_world_data.is_some());
    assert!(view.sectors[0].selected_by_world);
    assert!(!view.sectors[1].selected_by_world);
    assert_eq!(view.sectors[1].local_value, None);
    assert_eq!(view.sectors.len(), 3);
    let local = index
        .registrations()
        .iter()
        .find(|e| e.kind == EdgeKind::LocalWorldData)
        .unwrap();
    assert!(matches!(local.resolution, Resolution::Unique(_)));
    assert!(
        index
            .registrations()
            .iter()
            .any(|e| e.spelling == "LocalOnly")
    );
}

#[test]
fn ambiguous_basenames_keep_all_candidates_and_explicit_paths_never_fallback() {
    let mut builder = Builder::new();
    for dir in ["A", "B"] {
        builder
            .add(&format!("{BASE}/{dir}/Same.sec"), &sector(&[], 1, None))
            .unwrap();
        builder
            .add(&format!("{BASE}/{dir}/Same.lrent"), &layer())
            .unwrap();
    }
    builder
        .add(
            &format!("{BASE}/W.wrldatasc"),
            b"[Sector.List]\nSame=false\n",
        )
        .unwrap();
    let index = builder.finish();
    assert!(
        matches!(index.resolve(FileKind::Sector, "Same.sec"), Resolution::Ambiguous(paths) if paths.len()==2)
    );
    assert!(matches!(
        index.resolve(FileKind::Sector, "#G3:/DATA/COMMON/PROJECTS/A/SAME.SEC"),
        Resolution::Unique(_)
    ));
    assert!(matches!(
        index.resolve(FileKind::Sector, "Missing/Same.sec"),
        Resolution::Missing
    ));
    assert!(matches!(
        index.resolve(FileKind::Sector, "../A/Same.sec"),
        Resolution::Invalid(_)
    ));
    assert!(matches!(
        index.resolve(FileKind::WorldData, "A/Same.sec"),
        Resolution::Invalid(_)
    ));
    assert_eq!(
        index.incoming(&format!("{BASE}/B/Same.sec")).unwrap().len(),
        1
    );
}

#[test]
fn removal_checks_exclude_removed_source_documents_and_retain_missing_targets() {
    let mut builder = Builder::new();
    let layer_path = format!("{BASE}/Layer.lrent");
    let sector_path = format!("{BASE}/Sector.sec");
    builder.add(&layer_path, &layer()).unwrap();
    builder
        .add(&sector_path, &sector(&["Layer"], 0, None))
        .unwrap();
    let index = builder.finish();
    assert!(
        index
            .assess_removal(&[layer_path.clone()].into())
            .unwrap()
            .require_clear_registration_graph()
            .is_err()
    );
    index
        .assess_removal(&[layer_path, sector_path].into())
        .unwrap()
        .require_clear_registration_graph()
        .unwrap();
    assert!(
        index
            .assess_removal(&[format!("{BASE}/Missing.lrent")].into())
            .unwrap()
            .require_clear_registration_graph()
            .is_err()
    );
}

#[test]
fn valid_non_ascii_basenames_resolve_and_unknown_path_forms_block_a_clear_assessment() {
    let mut builder = Builder::new();
    let path = format!("{BASE}/Layer é (1).lrent");
    builder.add(&path, &layer()).unwrap();
    builder
        .add(
            &format!("{BASE}/Known.sec"),
            &sector(&["Layer é (1)"], 1, None),
        )
        .unwrap();
    builder
        .add(
            &format!("{BASE}/Unknown.sec"),
            &sector(&["Folder/Unknown"], 1, None),
        )
        .unwrap();
    let index = builder.finish();
    assert_eq!(index.incoming(&path).unwrap().len(), 1);
    assert_eq!(index.gaps().len(), 1);
    assert!(
        index
            .assess_removal(&[format!("{BASE}/Known.sec")].into())
            .unwrap()
            .require_clear_registration_graph()
            .is_err()
    );
}

#[test]
fn invalid_documents_legacy_layouts_and_startup_metadata_never_become_silent_empty_graphs() {
    let mut builder = Builder::new();
    assert!(
        builder
            .add(&format!("{BASE}/wrong.sec"), &world("world.wrldatasc"))
            .is_err()
    );
    assert!(
        builder
            .add("outside/World.wrl", &world("world.wrldatasc"))
            .is_err()
    );
    assert!(
        builder
            .add(&format!("{BASE}/../World.wrl"), &world("world.wrldatasc"))
            .is_err()
    );
    builder
        .add(
            &format!("{BASE}/old.wrl"),
            &project("gCWorld", &[35, 0], &[], None),
        )
        .unwrap();
    builder
        .add(
            &format!("{BASE}/old.sec"),
            &project("gCSector", &[199, 0, 1], &[], None),
        )
        .unwrap();
    builder
        .add(&format!("{BASE}/bad.sec"), &sector(&[], 7, Some(0x7f)))
        .unwrap();
    assert!(
        builder
            .add(&format!("{BASE}/BAD.SEC"), &sector(&[], 1, None))
            .is_err()
    );
    let mut duplicate = risen_formats::world::ProjectFile::read(&sector(&[], 1, Some(1))).unwrap();
    let props = &mut duplicate.root.body.as_mut().unwrap().props.list;
    let mut second = props[0].clone();
    second.value[0] = 0;
    props.push(second);
    builder
        .add(&format!("{BASE}/duplicate.sec"), &duplicate.write())
        .unwrap();
    let index = builder.finish();
    assert_eq!(index.gaps().len(), 4);
    assert_eq!(
        index
            .files()
            .find(|f| f.path.ends_with("/duplicate.sec"))
            .unwrap()
            .sector_startup_enabled,
        None
    );
    assert!(index.world_view("old").is_err());
    assert!(
        index
            .assess_removal(&[format!("{BASE}/bad.sec")].into())
            .unwrap()
            .require_clear_registration_graph()
            .is_err()
    );
}

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "risen-registry-test-{}",
            risen_formats::props::format_guid(&risen_formats::lrent::new_guid(), true)
        ));
        std::fs::create_dir_all(path.join("bin")).unwrap();
        std::fs::write(
            path.join("bin/mountlist_packed.ini"),
            "[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\n",
        )
        .unwrap();
        Self(path)
    }
    fn write(&self, path: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
        path
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let path = std::fs::canonicalize(&self.0).unwrap();
        assert_eq!(
            path.parent().unwrap(),
            std::fs::canonicalize(std::env::temp_dir()).unwrap()
        );
        assert!(
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("risen-registry-test-")
        );
        std::fs::remove_dir_all(path).unwrap();
    }
}

#[test]
fn mounted_registry_uses_vfs_candidates_and_detects_changed_added_removed_documents() {
    let temp = Temp::new();
    let name = format!("{BASE}/A/Same.sec");
    let before = sector(&[], 0, None);
    let path = temp.write(&name, &before);
    temp.write(&format!("{BASE}/B/Same.sec"), &sector(&[], 1, None));
    let vfs = GameVfs::open(&temp.0).unwrap();
    let index = registry::Index::from_vfs(&vfs).unwrap();
    let candidates = vfs.find_candidates(BASE, "Same.sec").unwrap();
    assert_eq!(candidates.len(), 2);
    assert!(vfs.find(BASE, "Same.sec").is_err());
    assert!(
        matches!(index.resolve(FileKind::Sector,"Same.sec"),Resolution::Ambiguous(paths) if paths==candidates.iter().map(|e|e.path.to_ascii_lowercase()).collect::<Vec<_>>())
    );
    index.verify_vfs(&GameVfs::open(&temp.0).unwrap()).unwrap();
    temp.write(&name, &sector(&[], 1, None));
    assert!(index.verify_vfs(&GameVfs::open(&temp.0).unwrap()).is_err());
    temp.write(&name, &before);
    let extra = temp.write(&format!("{BASE}/new.wrldatasc"), b"[Sector.List]\n");
    assert!(index.verify_vfs(&GameVfs::open(&temp.0).unwrap()).is_err());
    std::fs::remove_file(extra).unwrap();
    index.verify_vfs(&GameVfs::open(&temp.0).unwrap()).unwrap();
    std::fs::remove_file(path).unwrap();
    assert!(index.verify_vfs(&GameVfs::open(&temp.0).unwrap()).is_err());
}
