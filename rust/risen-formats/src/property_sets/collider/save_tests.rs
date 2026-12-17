//! Atomic final-save fixtures; every write stays in an isolated temporary game tree.
use super::SavePolicy;
use crate as risen_formats;
use crate::{
    archive::{Archive, StrRef},
    bin_io::Writer,
    document::Plan as SavePlan,
    lrent::*,
    property_sets::{self as ps, Donor, Edit, collider as cl},
    props::{ClassData, ObjectBody, Properties, Property, PropertyObject},
    references::{self, Builder, Key, Namespace},
    tple::{TemplateEntity, TemplateSet, Tple},
    value::Value,
    vfs::GameVfs,
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
pub(crate) struct ReferenceGame(pub(crate) PathBuf);
impl ReferenceGame {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "risen-collider-atomic-{}",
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
                .starts_with("risen-collider-atomic-")
        );
        std::fs::remove_dir_all(p).unwrap();
    }
}
fn intern(strings: &mut Vec<String>, s: &str) -> StrRef {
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
fn prop(strings: &mut Vec<String>, name: &str, ty: &str, value: Vec<u8>) -> Property {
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
pub(crate) fn template(l: &Lrent) -> Tple {
    let make = |e: &DynamicEntity| TemplateEntity {
        version: 217,
        id: e.id,
        flags: vec![1; 8],
        ref_template: None,
        render_alpha: 1.,
        view_range: 1.,
        insert_type: 0,
        name: e.name,
        position: [1., 2., 3.],
        rotation: [0., 0., 0., 1.],
        old_a: Vec::new(),
        data_changed: 999,
        old_b: Vec::new(),
        tail: vec![0, 0, 0, 100],
        sets: e
            .property_sets
            .iter()
            .map(|s| TemplateSet {
                id: s.unknown,
                class: s.object.body.as_ref().unwrap().class,
                object: s.object.clone(),
                magic: s.magic,
            })
            .collect(),
    };
    Tple {
        archive: l.archive.clone(),
        version: 1,
        entities: vec![make(&l.entities()[0]), make(&l.entities()[1])],
        hierarchy: vec![(0, 1), (-1, -1)],
    }
}
const SOURCE: &str = "data/common/projects/World/Collider.lrent";
const CREATOR: &str = "data/common/templates/Creator.tple";
const CREATOR_GUID: [u8; 16] = [91; 16];
const RESOURCE: &str = "data/common/physics/fixture._xcom";

fn xcom() -> Vec<u8> {
    // Minimal MESH1 triangle, same wire exercised by tests/xcom.rs.
    let mut c = Writer::default();
    c.bytes(b"NXS\x01MESH");
    c.u32(1);
    c.u32(2);
    c.u32(0.001f32.to_bits());
    c.u32(255);
    c.u32(0);
    c.u32(3);
    c.u32(1);
    for f in [0f32, 0., 0., 1., 0., 0., 0., 0., 1.] {
        c.u32(f.to_bits());
    }
    for n in [0, 1, 2, 0] {
        c.u32(n);
    }
    c.u8(0);
    c.u32(0);
    c.u32(0);
    c.u32(12);
    c.bytes(b"OPC\x01");
    c.u32(1);
    c.u32(4);
    for f in [0.001f32, 0., 0., 0., 2., -1., -1., -1., 1., 1., 1.] {
        c.u32(f.to_bits());
    }
    c.bytes(&[0; 52]);
    c.u32(1);
    c.u8(0x3f);
    let mut w = Writer::default();
    w.bytes(b"GR01CM00");
    w.bytes(&[0; 16]);
    let object = w.buf.len();
    w.u16(1);
    w.u8(1);
    w.u16(1);
    w.u8(1);
    let name = "eCCollisionMeshResource2";
    w.u16(name.len() as u16);
    w.bytes(name.as_bytes());
    w.bytes(&[1, 0, 0]);
    w.u16(201);
    w.u16(201);
    w.u32(0);
    w.u16(201);
    w.u32(0);
    w.u16(201);
    let payload = w.buf.len();
    w.u32(1);
    w.bytes(&c.buf);
    w.u32(0);
    w.u32(0);
    for (i, n) in [object, payload - object, payload, w.buf.len() - payload]
        .into_iter()
        .enumerate()
    {
        w.buf[8 + i * 4..12 + i * 4].copy_from_slice(&(n as u32).to_le_bytes());
    }
    risen_formats::xcom::CollisionMesh::read(&w.buf).unwrap();
    w.buf
}
pub(crate) fn mesh_owner(index: u16) -> Lrent {
    let mut l = owner(8);
    let s = &mut l.archive.strings;
    let name = intern(s, "fixture.xnvmsh");
    let mut raw = Writer::default();
    raw.u16(74);
    raw.u16(name.0);
    raw.u16(index);
    raw.u16(1);
    for f in [-100f32, -100., -100., 100., 100., 100., 0., 0., 0.] {
        raw.u32(f.to_bits());
    }
    let mut props = fields(s, cl::SHAPE_FIELDS, true);
    props[0].value[2..6].copy_from_slice(&1u32.to_le_bytes());
    let shape = object(s, cl::SHAPE, 74, ClassData::Raw(raw.buf), props);
    let mut raw = Writer::default();
    raw.u16(63);
    raw.u32(1);
    shape.write(&mut raw);
    l.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .data = ClassData::Raw(raw.buf);
    l
}
pub(crate) fn with_resource(game: &ReferenceGame) {
    let mount = game.0.join("bin/mountlist_packed.ini");
    let mut text = std::fs::read_to_string(&mount).unwrap();
    text.push_str("data/common/physics\n");
    std::fs::write(mount, text).unwrap();
    write(game, RESOURCE, &xcom());
}
fn fields(s: &mut Vec<String>, schema: &[(&str, &str)], shape: bool) -> Vec<Property> {
    schema
        .iter()
        .map(|&(name, ty)| {
            let value = match ty {
                "bool" => vec![0],
                "float" => 0.1f32.to_le_bytes().to_vec(),
                "short" => 74u16.to_le_bytes().to_vec(),
                _ => [
                    vec![1, 0],
                    (if name == "ShapeType" {
                        3u32
                    } else if shape && name == "Group" {
                        1
                    } else {
                        0
                    })
                    .to_le_bytes()
                    .to_vec(),
                ]
                .concat(),
            };
            prop(s, name, ty, value)
        })
        .collect()
}
pub(crate) fn owner(count: usize) -> Lrent {
    let mut l = layer(&[]);
    let s = &mut l.archive.strings;
    let mut raw = Writer::default();
    raw.u16(74);
    for f in [0f32, 0., 0., 1., 1., 1., 1., 0., 0., 0., 1., 0., 0., 0., 1.] {
        raw.u32(f.to_bits());
    }
    raw.u16(1);
    for f in [-1f32, -1., -1., 1., 1., 1., 0., 0., 0.] {
        raw.u32(f.to_bits());
    }
    let props = fields(s, cl::SHAPE_FIELDS, true);
    let shape = object(s, cl::SHAPE, 74, ClassData::Raw(raw.buf), props);
    let mut raw = Writer::default();
    raw.u16(63);
    raw.u32(1);
    shape.write(&mut raw);
    let props = fields(s, &cl::PS_FIELDS[..count], false);
    let ps = object(s, cl::CLASS, 63, ClassData::Raw(raw.buf), props);
    l.context_mut().unwrap().entities[1].property_sets = vec![EntityPropertySet {
        unknown: 63,
        object: ps,
        magic: 0xDEADC0DE,
    }];
    l
}
fn change(l: &Lrent, field: &str, value: Value) -> Lrent {
    let mut l = l.clone();
    let mut s = l.strings().to_vec();
    l.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list
        .iter_mut()
        .find(|p| s[p.name.0 as usize] == field)
        .unwrap()
        .set_typed(&mut s, &value, None)
        .unwrap();
    l.archive.strings = s;
    l
}
fn write(game: &ReferenceGame, path: &str, bytes: &[u8]) {
    let path = game.0.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}
pub(crate) fn setup(mut l: Lrent) -> (ReferenceGame, Lrent, Tple) {
    let game = ReferenceGame::new();
    let mut t = template(&l);
    for (i, e) in t.entities.iter_mut().enumerate() {
        e.id.guid = [90 + i as u8; 16];
    }
    t.entities[1].id.guid = CREATOR_GUID;
    l.context_mut().unwrap().entities[1].creator = Creator::Proxy(EntityProxy {
        version: 1,
        id: Some(PropertyId {
            guid: CREATOR_GUID,
            extra: 7,
        }),
    });
    write(&game, SOURCE, &l.write());
    write(&game, CREATOR, &t.write());
    (game, l, t)
}
fn refs(game: &ReferenceGame) -> references::Index {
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
        &[Edit::Replace(Donor::from_layer(donor, 1, cl::CLASS)?)],
        game,
    )
}
fn state(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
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
    creator: Tple,
    operation: ps::Plan,
    index: references::Index,
}
impl Fixture {
    fn new(mesh: bool) -> Self {
        let (game, original, creator) = setup(if mesh { mesh_owner(0) } else { owner(8) });
        if mesh {
            with_resource(&game);
        }
        let changed = change(&original, "IsClimbable", Value::Bool(true));
        let operation = replace(&original, &changed, &game).unwrap();
        let index = refs(&game);
        assert_eq!(operation.after_bytes(), changed.write());
        Self {
            game,
            original,
            changed,
            creator,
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
        let mut policy = self.operation.report.collider_policy.clone().unwrap();
        policy.bind_owner(&self.index, self.key()).unwrap();
        policy
    }
    fn save(&self, late: &Lrent, staged: bool) -> SavePlan {
        let dest = self.game.0.join(if staged {
            "risen-mods/build/staged/collider.lrent"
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
    fn compose(&self, staged: bool, path: &str, bytes: Vec<u8>) -> SavePlan {
        let mut p = self.save(&self.changed, staged);
        let dest = self.game.0.join(if staged {
            "risen-mods/build/staged/creator.tple"
        } else {
            path
        });
        let mut side =
            SavePlan::write(&self.game.0, &dest, std::fs::read(&dest).ok(), bytes, false).unwrap();
        if staged {
            side.stage_reference_document(path).unwrap();
        }
        p.merge(side).unwrap();
        p
    }
    fn graph(&self, layer: &Lrent, creator: &Tple) -> references::Index {
        let mut b = Builder::new();
        b.add_layer(SOURCE, layer).unwrap();
        b.add_template(CREATOR, creator).unwrap();
        b.finish()
    }
    fn refuse(&self, p: SavePlan, label: &str) {
        let before = state(&self.game.0);
        let error = p.apply().unwrap_err().to_string();
        assert!(!error.is_empty(), "{label}");
        assert_eq!(
            state(&self.game.0),
            before,
            "{label}: writes or backup before refusal: {error}"
        );
        assert!(!self.game.0.join("risen-mods/backup").exists());
    }
}
fn body(l: &mut Lrent) -> &mut ObjectBody {
    l.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
}

#[test]
fn collider_late_owner_wire_strings_and_envelopes_are_atomic() {
    let f = Fixture::new(false);
    let policy = f.policy();
    for mode in 0..28 {
        let mut late = f.changed.clone();
        match mode {
            0 => late = f.original.clone(), // An allowed, but unplanned, flag value.
            1 => body(&mut late).props.list[6].value = vec![2],
            2 => body(&mut late).props.list[2].value = vec![1],
            3 => body(&mut late).props.list[6].version += 1,
            4 | 5 => {
                let at = StrRef(late.strings().len() as u16);
                late.archive
                    .strings
                    .push(if mode == 4 { "IsClimbable" } else { "bool" }.into());
                if mode == 4 {
                    body(&mut late).props.list[6].name = at;
                } else {
                    body(&mut late).props.list[6].ty = at;
                }
            }
            6 => body(&mut late).props.list.swap(2, 3),
            7 => body(&mut late).unknown4 ^= 1,
            8 => body(&mut late).data = ClassData::Raw(vec![63, 0, 0, 0, 0, 0]),
            9 => late.context_mut().unwrap().entities[1].property_sets[0].magic ^= 1,
            10 => late.context_mut().unwrap().entities[1].property_sets[0].unknown ^= 1,
            11 => late.context_mut().unwrap().entities[1]
                .property_sets
                .clear(),
            12 => {
                let copy = late.entities()[1].property_sets[0].clone();
                late.context_mut().unwrap().entities[1]
                    .property_sets
                    .push(copy);
            }
            13 => late.context_mut().unwrap().entities[1].enabled ^= 1,
            14 => late.context_mut().unwrap().entities[1].save_game_relevant = Some(0),
            15 => late.context_mut().unwrap().entities[1].local_matrix[13] += 1.,
            16 => late.context_mut().unwrap().entities[1].world_matrix[13] += 1.,
            17 => late.context_mut().unwrap().entities[1].world_box[0] -= 1.,
            18 => late.context_mut().unwrap().entities[1].id.extra ^= 1,
            19 => late.context_mut().unwrap().entities[1].id.guid = [45; 16],
            20 => {
                late.context_mut().unwrap().entities[1].creator = Creator::Proxy(EntityProxy {
                    version: 1,
                    id: None,
                })
            }
            21 => {
                late.context_mut().unwrap().entities[1].creator = Creator::Proxy(EntityProxy {
                    version: 1,
                    id: Some(PropertyId {
                        guid: CREATOR_GUID,
                        extra: 8,
                    }),
                })
            }
            22 => late.context_mut().unwrap().entities[0].enabled ^= 1,
            23 => late.context_mut().unwrap().entities[0].geo_box[0] -= 1.,
            24 => late.context_mut().unwrap().hierarchy = vec![(0, 1), (0, 2), (0, 3), (-1, -1)],
            25 => late.archive.strings[0] = "LateOwner".into(),
            26 => {
                let at = StrRef(late.strings().len() as u16);
                late.archive.strings.push(late.strings()[0].clone());
                late.context_mut().unwrap().entities[1].name = at;
            }
            _ => {
                body(&mut late).props.list.remove(7);
            }
        }
        let graph = f.graph(&late, &f.creator);
        assert!(
            policy.validate(&graph, f.key(), &[]).is_err(),
            "direct mode {mode}"
        );
        for staged in [false, true] {
            f.refuse(
                f.save(&late, staged),
                &format!("owner {mode}, staged={staged}"),
            );
        }
    }
}

#[test]
fn collider_composed_creator_frames_roles_strings_and_envelopes_are_atomic() {
    let f = Fixture::new(false);
    let policy = f.policy();
    for mode in 0..16 {
        let mut t = f.creator.clone();
        match mode {
            0 => t.entities[1].sets.clear(),
            1 => t.entities[1].sets[0].magic ^= 1,
            2 => t.entities[1].sets[0].id ^= 1,
            3 => {
                t.entities[1].sets[0]
                    .object
                    .body
                    .as_mut()
                    .unwrap()
                    .props
                    .list[6]
                    .value = vec![1]
            }
            4 => t.entities[1].sets[0].object.body.as_mut().unwrap().unknown4 ^= 1,
            5 => {
                t.entities[1].sets[0].object.body.as_mut().unwrap().data =
                    ClassData::Raw(vec![63, 0, 0, 0, 0, 0])
            }
            6 => t.entities[1].flags[0] ^= 1,
            7 => t.entities[1].position[0] += 1.,
            8 => t.entities[1].rotation[0] += 1.,
            9 => t.entities[1].id.extra ^= 1,
            10 => t.entities[1].id.guid = [46; 16],
            11 => {
                t.entities[1].ref_template = Some(PropertyId {
                    guid: [47; 16],
                    extra: 0,
                });
                t.entities[1].sets.clear();
            }
            12 => t.archive.strings[0] = "LateCreator".into(),
            13 => {
                t.archive.strings.push(t.archive.strings[0].clone());
                t.entities[1].name = StrRef((t.archive.strings.len() - 1) as u16);
            }
            14 => t.entities[0].flags[0] ^= 1,
            _ => {
                let copy = t.entities[1].sets[0].clone();
                t.entities[1].sets.push(copy);
            }
        }
        assert!(
            policy
                .validate(&f.graph(&f.changed, &t), f.key(), &[])
                .is_err(),
            "creator {mode}"
        );
        for staged in [false, true] {
            f.refuse(
                f.compose(staged, CREATOR, t.write()),
                &format!("creator {mode}, staged={staged}"),
            );
        }
    }
}

#[test]
fn collider_stale_disk_dependencies_and_duplicate_creator_refuse_without_writes() {
    for mode in 0..7 {
        let f = Fixture::new(true);
        match mode {
            0 => {
                let mut t = f.creator.clone();
                t.entities[1].flags[0] ^= 1;
                write(&f.game, CREATOR, &t.write());
            }
            1 => std::fs::remove_file(f.game.0.join(CREATOR)).unwrap(),
            2 => write(
                &f.game,
                "data/common/templates/Duplicate.tple",
                &f.creator.write(),
            ),
            3 => {
                let mut bytes = xcom();
                *bytes.last_mut().unwrap() ^= 1;
                write(&f.game, RESOURCE, &bytes);
            }
            4 => std::fs::remove_file(f.game.0.join(RESOURCE)).unwrap(),
            5 => write(&f.game, "data/common/physics/other/fixture._xcom", &xcom()),
            _ => {
                let path = f.game.0.join("bin/mountlist_packed.ini");
                let mut bytes = std::fs::read(&path).unwrap();
                bytes.extend_from_slice(b"; changed\n");
                std::fs::write(path, bytes).unwrap();
            }
        }
        for staged in [false, true] {
            f.refuse(
                f.save(&f.changed, staged),
                &format!("disk {mode}, staged={staged}"),
            );
        }
    }
}

#[test]
fn collider_composed_unchanged_creator_and_unrelated_document_save_restore() {
    for staged in [false, true] {
        let f = Fixture::new(true);
        let mut t = f.creator.clone();
        t.archive.strings.push("Unused appended string".into());
        let saved = f.compose(staged, CREATOR, t.write()).apply().unwrap();
        let out = f.game.0.join(if staged {
            "risen-mods/build/staged/collider.lrent"
        } else {
            SOURCE
        });
        assert_eq!(std::fs::read(&out).unwrap(), f.changed.write());
        crate::project::restore_documents(&saved.backup.unwrap(), false).unwrap();
        assert_eq!(
            std::fs::read(f.game.0.join(SOURCE)).unwrap(),
            f.original.write()
        );
        assert_eq!(
            std::fs::read(f.game.0.join(CREATOR)).unwrap(),
            f.creator.write()
        );
        if staged {
            assert!(!out.exists());
        }
        let mut unrelated = f.creator.clone();
        for (i, e) in unrelated.entities.iter_mut().enumerate() {
            e.id.guid = [60 + i as u8; 16];
        }
        let saved = f
            .compose(
                staged,
                "data/common/templates/Other.tple",
                unrelated.write(),
            )
            .apply()
            .unwrap();
        assert_eq!(std::fs::read(&out).unwrap(), f.changed.write());
        crate::project::restore_documents(&saved.backup.unwrap(), false).unwrap();
        assert_eq!(
            std::fs::read(f.game.0.join(SOURCE)).unwrap(),
            f.original.write()
        );
        assert!(!f.game.0.join("data/common/templates/Other.tple").exists());
    }
}

#[test]
fn collider_composed_resource_edits_refuse_at_document_boundary() {
    let f = Fixture::new(true);
    let before = state(&f.game.0);
    let resource = f.game.0.join(RESOURCE);
    assert!(SavePlan::remove_override(&f.game.0, &resource).is_err());
    assert!(SavePlan::write(&f.game.0, &resource, Some(xcom()), xcom(), false).is_err());
    let stage = f.game.0.join("risen-mods/build/staged/fixture._xcom");
    assert!(SavePlan::write(&f.game.0, &stage, None, xcom(), false).is_err());
    assert_eq!(state(&f.game.0), before);
}
