//! End-to-end late save refusals in isolated game trees.
use super as cl;
use super::*;
use crate::property_sets as ps;
use crate::{
    archive::{Archive, StrRef},
    bin_io::Writer,
    document::Plan as SavePlan,
    lrent::*,
    props::{ObjectBody, Properties, Property},
    references::{self, Builder, Key, Namespace},
    vfs::GameVfs,
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
pub(crate) struct ReferenceGame(pub(crate) PathBuf);
impl ReferenceGame {
    pub(crate) fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "risen-clock-atomic-{}",
            crate::props::format_guid(&new_guid(), true)
        ));
        std::fs::create_dir_all(p.join("bin")).unwrap();
        std::fs::write(p.join("bin/mountlist_packed.ini"),"[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\n").unwrap();
        Self(p)
    }
}
impl Drop for ReferenceGame {
    fn drop(&mut self) {
        let p = std::fs::canonicalize(&self.0).unwrap();
        assert_eq!(
            p.parent().unwrap(),
            std::fs::canonicalize(std::env::temp_dir()).unwrap()
        );
        assert!(
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("risen-clock-atomic-")
        );
        std::fs::remove_dir_all(p).unwrap();
    }
}
pub(crate) fn intern(strings: &mut Vec<String>, s: &str) -> StrRef {
    if let Some(i) = strings.iter().position(|v| v == s) {
        return StrRef(i as u16);
    }
    strings.push(s.into());
    StrRef((strings.len() - 1) as u16)
}

pub(crate) fn object(
    strings: &mut Vec<String>,
    class: &str,
    version: u16,
    data: ClassData,
    list: Vec<Property>,
) -> PropertyObject {
    PropertyObject {
        version: 1,
        body: Some(ObjectBody {
            unknown1: 1,
            unknown2: 1,
            class: intern(strings, class),
            unknown3: 1,
            unknown4: 0,
            class_version: version,
            unknown5: 201,
            props: Properties { version: 201, list },
            data,
        }),
    }
}

pub(crate) fn prop(strings: &mut Vec<String>, name: &str, ty: &str, value: Vec<u8>) -> Property {
    Property {
        name: intern(strings, name),
        ty: intern(strings, ty),
        version: 30,
        value,
    }
}

fn entity(at: f32) -> DynamicEntity {
    let matrix = quat_matrix([0., 0., 0., 1.], [at, 0., 0.]);
    let local_box = [-1.; 3]
        .into_iter()
        .chain([1.; 3])
        .collect::<Vec<_>>()
        .try_into()
        .unwrap();
    let b = transform_box(local_box, &matrix);
    DynamicEntity {
        version: 214,
        version2: None,
        id: PropertyId {
            guid: new_guid(),
            extra: 23,
        },
        name: StrRef(0),
        local_matrix: matrix,
        world_box: b,
        world_sphere: box_sphere(b),
        local_box,
        creator: Creator::Proxy(EntityProxy {
            version: 1,
            id: None,
        }),
        geo_version: 214,
        geo_unknown: None,
        world_matrix: matrix,
        geo_box: b,
        geo_sphere: box_sphere(b),
        render_alpha_view_range: Some([1., 1.]),
        geo_unknown16: None,
        cache_in_range: Some(0.),
        entity_version: 217,
        node_version: 210,
        enabled: 1,
        rendering_enabled: 1,
        unknown_b1: 0,
        flags_4000_8000_10000: Some([1; 3]),
        unknown_b2: None,
        unknown_b3: 1,
        picking_enabled: 1,
        collision_enabled: 1,
        insert_type: 0,
        locked: 0,
        unknown_b4: None,
        flag_200: 0,
        unknown_b5: None,
        data_changed: 12345,
        unknown_b67: None,
        flag_40000: Some(0),
        save_game_relevant: Some(1),
        property_sets: Vec::new(),
    }
}

fn layer(_classes: &[&str]) -> Lrent {
    let mut strings = vec!["Entity".into()];
    let mut entities: Vec<_> = [0., 10., 30., -100.].map(entity).into();
    entities[2].local_matrix = quat_matrix([0., 0., 0., 1.], [20., 0., 0.]);
    entities[1].geo_box = box_union(entities[1].world_box, entities[2].geo_box);
    entities[1].geo_sphere = box_sphere(entities[1].geo_box);
    let mut context = DynamicContext {
        version: 212,
        enabled: Some(1),
        unknown: None,
        context_box: Some(EMPTY_BOX),
        entities,
        hierarchy: vec![(0, 1), (1, 2), (0, 3), (-1, -1)],
    };
    context.update_root_bounds();
    let context = object(
        &mut strings,
        "eCEntityDynamicContext",
        1,
        ClassData::DynamicContext(Box::new(context)),
        Vec::new(),
    );
    let root = object(
        &mut strings,
        "gCDynamicLayer",
        1,
        ClassData::DynamicLayer(Box::new(DynamicLayer {
            magic: u64::from_le_bytes(*b"GENOMEDL"),
            version: 1,
            context,
        })),
        Vec::new(),
    );
    Lrent {
        archive: Archive {
            version: 1,
            body: Vec::new(),
            table_version: 1,
            strings,
        },
        body_magic: 0xD0DEFADE,
        root,
    }
}

const CLASS: &str = so::CLOCK;
const SOURCE: &str = "data/common/projects/World/SysDyn_Test.lrent";

pub(crate) fn owner(peers: &[&str]) -> Lrent {
    let mut l = layer(&[]);
    let s = &mut l.archive.strings;
    let fields = so::CLOCK_FIELDS
        .iter()
        .map(|&(name, ty)| {
            let value = if ty == "float" {
                12f32.to_le_bytes().to_vec()
            } else {
                (if name == "Hour" { 12i32 } else { 0 })
                    .to_le_bytes()
                    .to_vec()
            };
            prop(s, name, ty, value)
        })
        .collect();
    let mut objects = vec![object(s, CLASS, 74, ClassData::Raw(vec![74, 0]), fields)];
    for peer in peers {
        let raw = if *peer == so::PERSISTENCE {
            vec![1, 0, 1, 0, 0, 0, 0]
        } else {
            vec![]
        };
        objects.push(object(s, peer, 1, ClassData::Raw(raw), vec![]));
    }
    let name = intern(s, "World_MCP");
    let e = &mut l.context_mut().unwrap().entities[1];
    e.name = name;
    e.property_sets = objects
        .into_iter()
        .map(|object| EntityPropertySet {
            unknown: object.body.as_ref().unwrap().class_version,
            object,
            magic: 0xDEADC0DE,
        })
        .collect();
    l
}
fn change(l: &Lrent, field: &str, value: Value) -> Lrent {
    let mut l = l.clone();
    let mut strings = l.strings().to_vec();
    l.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list
        .iter_mut()
        .find(|p| strings[p.name.0 as usize] == field)
        .unwrap()
        .set_typed(&mut strings, &value, None)
        .unwrap();
    l.archive.strings = strings;
    l
}
fn project(class: &str, data: &[u8], names: &[&str]) -> Vec<u8> {
    let mut strings = vec![class.into(), "EnabledOnStartup".into(), "bool".into()];
    strings.extend(names.iter().map(|s| s.to_string()));
    let props = if class == "gCSector" {
        vec![Property {
            name: StrRef(1),
            ty: StrRef(2),
            version: 30,
            value: vec![1],
        }]
    } else {
        vec![]
    };
    let root = object(
        &mut strings,
        class,
        200,
        ClassData::Raw(data.to_vec()),
        props,
    );
    let mut w = Writer::default();
    w.u32(0xD0DEFADE);
    root.write(&mut w);
    Archive {
        version: 1,
        body: w.buf,
        table_version: 1,
        strings,
    }
    .write()
}
pub(crate) fn sector(names: &[&str]) -> Vec<u8> {
    let mut w = Writer::default();
    w.u16(200);
    w.u8(1);
    w.u32(names.len() as u32);
    w.u32(0xDEADBEEF);
    for i in 0..names.len() {
        w.u16(i as u16 + 3);
    }
    project("gCSector", &w.buf, names)
}
pub(crate) fn write(game: &ReferenceGame, path: &str, bytes: &[u8]) -> std::path::PathBuf {
    let p = game.0.join(path);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, bytes).unwrap();
    p
}
pub(crate) fn world(game: &ReferenceGame, name: &str) {
    write(
        game,
        &format!("data/common/projects/{name}/{name}.wrl"),
        &project(
            "gCWorld",
            &[200, 0, 3, 0],
            &[&format!(
                "#G3:/data/common/projects/{name}/{name}.wrldatasc"
            )],
        ),
    );
    write(
        game,
        &format!("data/common/projects/{name}/{name}.wrldatasc"),
        b"[Sector.List]\nSysDyn_Test=true\n",
    );
}
pub(crate) fn setup(l: &Lrent) -> ReferenceGame {
    let game = ReferenceGame::new();
    write(&game, SOURCE, &l.write());
    world(&game, "World");
    write(
        &game,
        "data/common/projects/World/SysDyn_Test.sec",
        &sector(&["SysDyn_Test"]),
    );
    game
}
pub(crate) fn refs(game: &ReferenceGame) -> references::Index {
    references::Index::from_vfs(&GameVfs::open(&game.0).unwrap(), "data/common/projects").unwrap()
}
fn plan(l: &Lrent, edits: &[Edit], game: &ReferenceGame) -> ps::Result<ps::Plan> {
    ps::plan_layer_in_project(
        l,
        1,
        edits,
        &mut GameVfs::open(&game.0).unwrap(),
        &refs(game),
        SOURCE,
    )
}
fn replace(l: &Lrent, donor: &Lrent, game: &ReferenceGame) -> ps::Result<ps::Plan> {
    plan(
        l,
        &[Edit::Replace(Donor::from_layer(donor, 1, CLASS)?)],
        game,
    )
}

const LIST: &str = "data/common/projects/World/World.wrldatasc";
const SECTOR: &str = "data/common/projects/World/SysDyn_Test.sec";
const WORLD: &str = "data/common/projects/World/World.wrl";
pub(crate) fn state(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, files: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, files)
            } else {
                files.insert(
                    path.strip_prefix(root).unwrap().into(),
                    std::fs::read(path).unwrap(),
                );
            }
        }
    }
    let mut files = BTreeMap::new();
    walk(root, root, &mut files);
    files
}
struct Fixture {
    game: ReferenceGame,
    original: Lrent,
    changed: Lrent,
    operation: ps::Plan,
    index: references::Index,
}
impl Fixture {
    fn new() -> Self {
        Self::with_owner(owner(cl::PEER_SIGNATURES[2]))
    }
    fn with_owner(original: Lrent) -> Self {
        let game = setup(&original);
        let changed = change(
            &change(
                &change(&original, "Hour", Value::Integer(23)),
                "Minute",
                Value::Integer(30),
            ),
            "Second",
            Value::Integer(45),
        );
        let operation = replace(&original, &changed, &game).unwrap();
        let index = refs(&game);
        assert_eq!(operation.after_bytes(), changed.write());
        Self {
            game,
            original,
            changed,
            operation,
            index,
        }
    }
    fn key(&self) -> Key {
        Key {
            namespace: Namespace::Entity,
            guid: self.original.entities()[1].id.guid,
        }
    }
    fn policy(&self) -> SavePolicy {
        let mut p = self.operation.report.clock_policy.clone().unwrap();
        p.bind_owner(&self.index, self.key()).unwrap();
        p
    }
    fn save(&self, late: &Lrent, staged: bool) -> SavePlan {
        let dest = self.game.0.join(if staged {
            "risen-mods/build/staged/clock.lrent"
        } else {
            SOURCE
        });
        let mut p = SavePlan::write(
            &self.game.0,
            &dest,
            if staged {
                None
            } else {
                Some(self.original.write())
            },
            late.write(),
            false,
        )
        .unwrap();
        if staged {
            p.stage_reference_document(SOURCE).unwrap();
        }
        p.guard_references(self.operation.reference_guard.clone().unwrap())
            .unwrap();
        p
    }
    fn compose(&self, staged: bool, changes: &[(String, Vec<u8>)]) -> SavePlan {
        let mut p = self.save(&self.changed, staged);
        for (i, (source, bytes)) in changes.iter().enumerate() {
            let dest = self.game.0.join(if staged {
                format!(
                    "risen-mods/build/staged/dep-{i}.{}",
                    source.rsplit('.').next().unwrap()
                )
            } else {
                source.clone()
            });
            let baseline = std::fs::read(&dest).ok();
            let mut side =
                SavePlan::write(&self.game.0, &dest, baseline, bytes.clone(), false).unwrap();
            if staged {
                side.stage_reference_document(source).unwrap();
            }
            p.merge(side).unwrap();
        }
        p
    }
    fn graph(&self, owner: &Lrent, changes: &[(String, Vec<u8>)]) -> references::Index {
        let mut b = Builder::new();
        b.add_layer(SOURCE, owner).unwrap();
        for (path, bytes) in changes.iter().filter(|(p, _)| p.ends_with(".lrent")) {
            b.add_layer(path, &Lrent::read(bytes).unwrap()).unwrap();
        }
        b.finish()
    }
    fn refuse(&self, p: SavePlan, label: &str, expected: &str) {
        let before = state(&self.game.0);
        let error = p.apply().unwrap_err().to_string();
        assert!(error.contains(expected), "{label}: {error}");
        assert_eq!(
            state(&self.game.0),
            before,
            "{label}: writes or backup before refusal"
        );
        assert!(!self.game.0.join("risen-mods/backup").exists());
    }
}
fn raw(l: &mut Lrent, index: usize, bytes: Vec<u8>) {
    l.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list[index]
        .value = bytes;
}

#[test]
fn clock_revealed_packed_sector_uses_native_spelling() {
    fn pak(name: &str, bytes: &[u8]) -> Vec<u8> {
        // Same uncompressed single-file G3V0 fixture as tests/registry/edits.rs.
        let mut dir = Writer::default();
        dir.u32(0);
        for _ in 0..3 {
            dir.u64(0);
        }
        dir.u32(16);
        dir.u32(1);
        dir.u32(0);
        dir.u32(name.len() as u32);
        dir.bytes(name.as_bytes());
        dir.u8(0);
        dir.u64(48);
        dir.u64(0);
        dir.u64(0);
        dir.u64(200);
        for _ in 0..3 {
            dir.u32(0);
        }
        dir.u32(bytes.len() as u32);
        dir.u32(bytes.len() as u32);
        let mut out = Writer::default();
        out.u32(1);
        out.bytes(b"G3V0");
        out.u64(0);
        out.u32(0);
        out.u32(0);
        out.u64(48);
        out.u64(48 + bytes.len() as u64);
        out.u64(48 + bytes.len() as u64 + dir.buf.len() as u64);
        out.bytes(bytes);
        out.bytes(&dir.buf);
        out.buf
    }
    for lower in [false, true] {
        let mut f = Fixture::new();
        let packed_name = if lower {
            "World/sysdyn_test.sec"
        } else {
            "World/SysDyn_Test.sec"
        };
        let sector = f.game.0.join(SECTOR);
        let bytes = std::fs::read(&sector).unwrap();
        write(
            &f.game,
            "data/common/projects.pak",
            &pak(packed_name, &bytes),
        );
        let vfs = GameVfs::open(&f.game.0).unwrap();
        let visible = vfs.find("data/common", SECTOR).unwrap();
        assert_eq!(visible.path, SECTOR);
        assert_eq!(
            vfs.revealed(visible).unwrap().path,
            format!("data/common/projects/{packed_name}")
        );
        f.operation = replace(&f.original, &f.changed, &f.game).unwrap();
        f.index = refs(&f.game);
        let mut save = f.save(&f.changed, false);
        save.merge(SavePlan::remove_override(&f.game.0, &sector).unwrap())
            .unwrap();
        if lower {
            f.refuse(save, "revealed sector loses native SysDyn role", "SysDyn");
        } else {
            let saved = save.apply().unwrap();
            assert!(!sector.exists());
            assert_eq!(
                std::fs::read(f.game.0.join(SOURCE)).unwrap(),
                f.changed.write()
            );
            crate::project::restore_documents(&saved.backup.unwrap(), false).unwrap();
            assert_eq!(std::fs::read(&sector).unwrap(), bytes);
            assert_eq!(
                std::fs::read(f.game.0.join(SOURCE)).unwrap(),
                f.original.write()
            );
        }
    }
}

#[test]
fn clock_retains_opaque_billboard_peer_without_enabling_donor_transfer() {
    const PEER: &str = "eCSpeedTreeBBMesh_PS";
    let mut l = owner(cl::PEER_SIGNATURES[0]);
    let i = l.entities()[1]
        .property_sets
        .iter()
        .position(|s| s.object.class(l.strings()) == PEER)
        .unwrap();
    l.context_mut().unwrap().entities[1].property_sets[i]
        .object
        .body
        .as_mut()
        .unwrap()
        .data = ClassData::Raw(vec![1, 0, 0xff, 0, 0x45, 0x67]);
    assert!(
        Donor::from_layer(&l, 1, PEER)
            .unwrap_err()
            .contains("unsupported")
    );
    let f = Fixture::with_owner(l);
    for staged in [false, true] {
        let saved = f.save(&f.changed, staged).apply().unwrap();
        let output = f.game.0.join(if staged {
            "risen-mods/build/staged/clock.lrent"
        } else {
            SOURCE
        });
        let bytes = std::fs::read(&output).unwrap();
        assert_eq!(Lrent::read(&bytes).unwrap().write(), f.changed.write());
        crate::project::restore_documents(&saved.backup.unwrap(), false).unwrap();
        assert_eq!(
            std::fs::read(f.game.0.join(SOURCE)).unwrap(),
            f.original.write()
        );
        if staged {
            assert!(!output.exists());
        }
    }
    let policy = f.policy();
    let mut late = f.changed.clone();
    late.context_mut().unwrap().entities[1].property_sets[i]
        .object
        .body
        .as_mut()
        .unwrap()
        .data = ClassData::Raw(vec![1, 0]);
    assert!(
        policy
            .validate(&f.graph(&late, &[]), f.key(), &[])
            .unwrap_err()
            .contains("planned sets")
    );
    for staged in [false, true] {
        // Successful cycles above legitimately left backup manifests; the refusal itself
        // must leave the entire filesystem (including those manifests) byte-exact.
        let before = state(&f.game.0);
        let error = f.save(&late, staged).apply().unwrap_err().to_string();
        assert!(error.contains("planned sets"), "{error}");
        assert_eq!(state(&f.game.0), before);
    }
}

#[test]
fn clock_late_owner_values_frames_strings_and_envelopes_refuse_before_write() {
    let f = Fixture::new();
    let policy = f.policy();
    for mode in 0..36 {
        let mut late = f.changed.clone();
        match mode {
            0 => late = f.original.clone(),
            1 => raw(&mut late, 4, 22i32.to_le_bytes().to_vec()),
            2 => raw(&mut late, 5, 29i32.to_le_bytes().to_vec()),
            3 => raw(&mut late, 6, 44i32.to_le_bytes().to_vec()),
            4 => raw(&mut late, 4, 24i32.to_le_bytes().to_vec()),
            5 => raw(&mut late, 5, 60i32.to_le_bytes().to_vec()),
            6 => raw(&mut late, 6, (-1i32).to_le_bytes().to_vec()),
            7 => raw(&mut late, 7, 6f32.to_le_bytes().to_vec()),
            8..=11 => raw(&mut late, mode - 8, 1i32.to_le_bytes().to_vec()),
            12 => late.context_mut().unwrap().entities[1].property_sets[1].magic ^= 1,
            13 => late.context_mut().unwrap().entities[1].property_sets[0].magic ^= 1,
            14 => {
                late.context_mut().unwrap().entities[1].property_sets[0]
                    .object
                    .body
                    .as_mut()
                    .unwrap()
                    .unknown4 ^= 1
            }
            15 | 16 => {
                let at = StrRef(late.strings().len() as u16);
                late.archive
                    .strings
                    .push(if mode == 15 { "Hour" } else { "long" }.into());
                let p = &mut late.context_mut().unwrap().entities[1].property_sets[0]
                    .object
                    .body
                    .as_mut()
                    .unwrap()
                    .props
                    .list[4];
                if mode == 15 { p.name = at } else { p.ty = at }
            }
            17 => {
                late.context_mut().unwrap().entities[1].property_sets[0]
                    .object
                    .body
                    .as_mut()
                    .unwrap()
                    .props
                    .list[4]
                    .version += 1
            }
            18 => {
                late.context_mut().unwrap().entities[1].property_sets[0]
                    .object
                    .body
                    .as_mut()
                    .unwrap()
                    .data = ClassData::Raw(vec![1, 0])
            }
            19 => {
                late.context_mut().unwrap().entities[1]
                    .property_sets
                    .remove(0);
            }
            20 => {
                late.context_mut().unwrap().entities[1]
                    .property_sets
                    .remove(1);
            }
            21 => {
                let c = intern(&mut late.archive.strings, "Unknown_PS");
                late.context_mut().unwrap().entities[1].property_sets[1]
                    .object
                    .body
                    .as_mut()
                    .unwrap()
                    .class = c;
            }
            22 | 23 => {
                let at = StrRef(late.strings().len() as u16);
                late.archive
                    .strings
                    .push(if mode == 22 { "LateOwner" } else { "World_MCP" }.into());
                late.context_mut().unwrap().entities[1].name = at;
            }
            24 => late.context_mut().unwrap().entities[1].enabled ^= 1,
            25 => late.context_mut().unwrap().entities[1].local_matrix[13] += 1.,
            26 => late.context_mut().unwrap().entities[1].save_game_relevant = Some(0),
            27 => late.context_mut().unwrap().entities[0].enabled ^= 1,
            28 => late.context_mut().unwrap().entities[0].local_matrix[13] += 1.,
            29 => late.context_mut().unwrap().hierarchy = vec![(0, 1), (0, 2), (0, 3), (-1, -1)],
            30 => late.context_mut().unwrap().entities[1].property_sets[0]
                .object
                .body
                .as_mut()
                .unwrap()
                .props
                .list
                .swap(4, 5),
            31 => {
                late.context_mut().unwrap().entities[1].creator = Creator::Proxy(EntityProxy {
                    version: 1,
                    id: Some(PropertyId {
                        guid: [42; 16],
                        extra: 0,
                    }),
                })
            }
            32 => late.context_mut().unwrap().entities[1].world_box[0] -= 1.,
            33 => {
                let at = late
                    .strings()
                    .iter()
                    .position(|s| s == "World_MCP")
                    .unwrap();
                late.archive.strings[at] = "LateOwner".into();
            }
            34 => late.context_mut().unwrap().entities[1].id.extra ^= 1,
            _ => {
                let name = intern(&mut late.archive.strings, "LateRoot");
                late.context_mut().unwrap().entities[0].name = name;
            }
        }
        for staged in [false, true] {
            let p = f.save(&late, staged);
            let error = policy
                .validate(&f.graph(&late, &[]), f.key(), p.files())
                .unwrap_err();
            assert!(error.contains(CLASS), "owner {mode}: {error}");
            f.refuse(p, &format!("owner {mode}, staged={staged}"), CLASS);
        }
    }
}

fn extra_world(name: &str, stem: &str, l: &Lrent) -> Vec<(String, Vec<u8>)> {
    vec![
        (
            format!("data/common/projects/{name}/{name}.wrl"),
            project(
                "gCWorld",
                &[200, 0, 3, 0],
                &[&format!(
                    "#G3:/data/common/projects/{name}/{name}.wrldatasc"
                )],
            ),
        ),
        (
            format!("data/common/projects/{name}/{name}.wrldatasc"),
            format!("[Sector.List]\n{stem}=true\n").into_bytes(),
        ),
        (
            format!("data/common/projects/{name}/{stem}.sec"),
            sector(&[stem]),
        ),
        (
            format!("data/common/projects/{name}/{stem}.lrent"),
            l.write(),
        ),
    ]
}
fn registry_case(mode: usize) -> Vec<(String, Vec<u8>)> {
    match mode {
        0 => vec![(LIST.into(), b"[Sector.List]\n".to_vec())],
        1 | 2 => vec![(
            "data/common/projects/World/World_local.wrldatasc".into(),
            format!("[Sector.List]\nSysDyn_Test={}\n", mode == 2).into_bytes(),
        )],
        3 => vec![(SECTOR.into(), sector(&[]))],
        4 => {
            let mut data = Writer::default();
            data.u16(200);
            data.u8(0);
            data.u32(1);
            data.u32(0xDEADBEEF);
            data.u16(3);
            vec![(
                SECTOR.into(),
                project("gCSector", &data.buf, &["SysDyn_Test"]),
            )]
        }
        5 => {
            let mut p = crate::world::ProjectFile::read(&sector(&["SysDyn_Test"])).unwrap();
            p.root.body.as_mut().unwrap().props.list[0].value = vec![0];
            vec![(SECTOR.into(), p.write())]
        }
        6 => vec![
            (
                WORLD.into(),
                project(
                    "gCWorld",
                    &[200, 0, 3, 0],
                    &["#G3:/data/common/projects/World/Alternate.wrldatasc"],
                ),
            ),
            (
                "data/common/projects/World/Alternate.wrldatasc".into(),
                b"[Sector.List]\nSysDyn_Test=true\n".to_vec(),
            ),
        ],
        7 => vec![
            (
                "data/common/projects/Other/Other.wrl".into(),
                project(
                    "gCWorld",
                    &[200, 0, 3, 0],
                    &["#G3:/data/common/projects/Other/Other.wrldatasc"],
                ),
            ),
            (
                "data/common/projects/Other/Other.wrldatasc".into(),
                b"[Sector.List]\nSysDyn_Test=true\n".to_vec(),
            ),
        ],
        8 => vec![(SECTOR.into(), sector(&["SysDyn_Test", "SysDyn_Test"]))],
        9 => vec![
            (
                LIST.into(),
                b"[Sector.List]\nSysDyn_Test=true\nSysDyn_Extra=true\n".to_vec(),
            ),
            (
                "data/common/projects/World/SysDyn_Extra.sec".into(),
                sector(&[]),
            ),
        ],
        10 => vec![
            (SECTOR.into(), sector(&["SysDyn_Test", "OtherOwner"])),
            (
                "data/common/projects/World/OtherOwner.lrent".into(),
                owner(cl::PEER_SIGNATURES[2]).write(),
            ),
        ],
        11 => vec![
            (
                LIST.into(),
                b"[Sector.List]\nSysDyn_Test=true\nOther=true\n".to_vec(),
            ),
            (
                "data/common/projects/World/Other.sec".into(),
                sector(&["SysDyn_Test"]),
            ),
        ],
        12 => vec![(LIST.into(), b"[Sector.List]\nMissing=true\n".to_vec())],
        13 => vec![(SECTOR.into(), sector(&["sysdyn_test"]))],
        _ => vec![(LIST.into(), b"[Sector.List]\nSysDyn_Test=false\n".to_vec())],
    }
}
#[test]
fn clock_composed_registry_and_mcp_rebindings_refuse_in_both_save_forms() {
    let f = Fixture::new();
    let policy = f.policy();
    for mode in 0..15 {
        let changes = registry_case(mode);
        for staged in [false, true] {
            let p = f.compose(staged, &changes);
            let error = policy
                .validate(&f.graph(&f.changed, &changes), f.key(), p.files())
                .expect_err(&format!("registry {mode}, staged={staged}"));
            assert!(error.contains(CLASS), "registry {mode}: {error}");
            f.refuse(p, &format!("registry {mode}, staged={staged}"), CLASS);
        }
    }
    // Distinct staging files must not mask two outputs for one virtual registry document.
    let duplicate = vec![
        (
            LIST.into(),
            b"; first\n[Sector.List]\nSysDyn_Test=true\n".to_vec(),
        ),
        (
            LIST.into(),
            b"; second\n[Sector.List]\nSysDyn_Test=true\n".to_vec(),
        ),
    ];
    f.refuse(
        f.compose(true, &duplicate),
        "duplicate staged registry source",
        "duplicate registry source",
    );
}

#[test]
fn clock_fresh_registry_and_mount_checks_refuse_stale_cached_bindings() {
    let f = Fixture::new();
    let _policy = f.policy();
    for mode in 0..7 {
        let (path, after) = match mode {
            0 => (
                LIST,
                Some(b"; external edit\n[Sector.List]\nSysDyn_Test=true\n".to_vec()),
            ),
            1 => (LIST, None),
            2 => (SECTOR, Some(sector(&[]))),
            3 => (SECTOR, None),
            4 => ("data/common/projects/World/New.sec", Some(sector(&[]))),
            5 => {
                let mut bytes = std::fs::read(f.game.0.join("bin/mountlist_packed.ini")).unwrap();
                bytes.extend(b"; changed after planning\n");
                ("bin/mountlist_packed.ini", Some(bytes))
            }
            _ => (
                SOURCE,
                Some(change(&f.original, "Hour", Value::Integer(11)).write()),
            ),
        };
        let full = f.game.0.join(path);
        let before = std::fs::read(&full).ok();
        if let Some(bytes) = &after {
            write(&f.game, path, bytes);
        } else {
            std::fs::remove_file(&full).unwrap();
        }
        // Prove that the plan-time registry cache still approves its original owner.
        f.index
            .clock_registry()
            .unwrap()
            .binding(&SOURCE.to_ascii_lowercase(), &f.index, f.key())
            .unwrap();
        for staged in [false, true] {
            let p = f.save(&f.changed, staged);
            let before_files = state(&f.game.0);
            let error = p.apply().unwrap_err().to_string();
            assert!(
                error.contains("changed") || error.contains("baseline"),
                "disk {mode}: {error}"
            );
            assert_eq!(
                state(&f.game.0),
                before_files,
                "disk {mode}: overwrote externally changed data or created artifacts"
            );
            assert!(!f.game.0.join("risen-mods/backup").exists());
        }
        if let Some(bytes) = before {
            std::fs::write(full, bytes).unwrap();
        } else {
            std::fs::remove_file(full).unwrap();
        }
    }
}

#[test]
fn clock_planned_and_unrelated_composed_states_save_and_restore_exactly() {
    let f = Fixture::new();
    let data_before = state(&f.game.0.join("data"));
    let policy = f.policy();
    let mut appended = f.changed.clone();
    appended
        .archive
        .strings
        .push("Unused, harmless tail".into());
    for staged in [false, true] {
        let p = f.save(&appended, staged);
        policy
            .validate(&f.graph(&appended, &[]), f.key(), p.files())
            .unwrap();
    }
    for mode in 0..3 {
        let changes = match mode {
            0 => vec![],
            1 => vec![(
                LIST.into(),
                b"; unrelated comment\n[Sector.List]\nSysDyn_Test=true\n".to_vec(),
            )],
            _ => extra_world("Other", "SysDyn_Other", &owner(cl::PEER_SIGNATURES[2])),
        };
        for staged in [false, true] {
            let p = f.compose(staged, &changes);
            policy
                .validate(&f.graph(&f.changed, &changes), f.key(), p.files())
                .unwrap();
            let expected: Vec<_> = p
                .files()
                .iter()
                .map(|c| (c.path.clone(), c.after.clone().unwrap(), c.before.is_none()))
                .collect();
            let saved = p.apply().unwrap();
            for (path, bytes, _) in &expected {
                let actual = std::fs::read(path).unwrap();
                assert_eq!(actual, *bytes);
                if path.extension().is_some_and(|e| e == "lrent") {
                    assert_eq!(Lrent::read(&actual).unwrap().write(), actual);
                }
            }
            crate::project::restore_documents(&saved.backup.unwrap(), false).unwrap();
            assert_eq!(state(&f.game.0.join("data")), data_before);
            for (path, _, new) in expected {
                if new {
                    assert!(!path.exists());
                }
            }
        }
    }
}
