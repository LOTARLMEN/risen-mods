//! Prepare and install a bounded Testlevel_Plane diagnostic layer.
use risen_formats::{
    archive::Archive,
    bin_io::{Reader, Writer},
    bounds, collision,
    document::{Plan, Target},
    lrent::{Creator, EntityPropertySet, Lrent},
    property_sets::{collider as collider_schema, rigid_body},
    props::{ClassData, PropertyObject},
    strs::StrWalk,
    tple::{TemplateSet, Tple},
    vfs::{GameVfs, Source},
};
use serde_json::json;
use std::{error::Error, fs, path::Path};

#[path = "rigid_body_cold_load/conversion.rs"]
mod conversion;
#[path = "rigid_body_cold_load/stock.rs"]
mod stock;

const LAYER: &str = "data/common/projects/Testlevel_Plane/_Intern/Testlevel_Plane_Intern_01.lrent";
const CRATE: &str = "data/common/templates/Objects/_Architecture/Obj_Dec_Crate_01.tple";
const DONOR: &str = "data/common/templates/Items/Weapons_Swords/It_1H_Club.tple";
const COLLIDER: &str = "eCCollisionShape_PS";
const DEDICATED_NAME: &str = "RisenMods_Diag_PhysicsCrate";
const CASES: [(&str, bool, bool, bool); 5] = [
    ("stock", false, false, false),
    ("static_with_body", true, false, false),
    ("dynamic_with_body", true, true, false),
    ("dynamic_with_stale_creator_date", true, true, true),
    ("dynamic_without_body", false, true, false),
];
const FILTER_CASES: [(&str, bool, bool, bool); 5] = [
    ("stock", false, false, false),
    ("static_shape", true, true, false),
    ("dynamic_shape", true, true, false),
    ("dual_shapes", true, true, false),
    ("dual_shapes_with_stale_creator_date", true, true, true),
];
const CREATOR_CASES: [(&str, bool, bool, bool); 5] = [
    ("stock_stale_pair", true, true, true),
    ("dedicated_equal_without_pair", false, false, false),
    ("dedicated_stale_without_pair", false, false, true),
    ("dedicated_equal_pair", true, true, false),
    ("dedicated_stale_pair", true, true, true),
];

fn make_body(
    source: &TemplateSet,
    source_strings: &[String],
    target: &mut Archive,
    mass: f32,
) -> Result<PropertyObject, Box<dyn Error>> {
    rigid_body::check_rigid_body_schema(&source.object, source_strings)?;
    let mut object = source.object.clone();
    let mut remap = |index: &mut risen_formats::archive::StrRef| {
        *index = target.intern(&source_strings[index.0 as usize]);
    };
    let mut walk = StrWalk::new(source_strings, &mut remap);
    walk.object(&mut object);
    if !walk.unknown.is_empty() {
        return Err("unknown string references in donor body".into());
    }
    let properties = &mut object.body.as_mut().ok_or("missing body frame")?.props.list;
    for (name, value) in [
        ("TotalMass", mass.to_le_bytes()),
        ("BodyFlag", 126u32.to_le_bytes()),
    ] {
        let value_bytes = &mut properties
            .iter_mut()
            .find(|property| target.str(property.name) == name)
            .ok_or("missing body property")?
            .value;
        let offset = value_bytes.len() - value.len();
        value_bytes[offset..].copy_from_slice(&value);
    }
    rigid_body::check_rigid_body_schema(&object, &target.strings)?;
    Ok(object)
}

fn make_creator(
    seed: &Path,
    stock: &Tple,
    source: &TemplateSet,
    source_strings: &[String],
) -> Result<Tple, Box<dyn Error>> {
    let bytes = fs::read(seed)?;
    let mut creator = Tple::read(&bytes)?;
    let template = creator.template().ok_or("expected direct creator seed")?;
    let original = stock
        .template()
        .ok_or("expected direct stock crate template")?;
    if creator.write() != bytes
        || creator.name(template) != DEDICATED_NAME
        || creator.name(&creator.entities[0]) != format!("{DEDICATED_NAME}.tple")
        || template.id.guid == original.id.guid
        || creator.entities[0].id.guid == stock.entities[0].id.guid
        || template.data_changed != original.data_changed
        || template
            .sets
            .iter()
            .map(|set| set.object.class(creator.strings()))
            .ne(original
                .sets
                .iter()
                .map(|set| set.object.class(stock.strings())))
    {
        return Err("unexpected dedicated creator seed".into());
    }
    let body = make_body(source, source_strings, &mut creator.archive, 25.)?;
    let strings = &creator.archive.strings;
    let entity = &mut creator.entities[1];
    let collider = &mut entity
        .sets
        .iter_mut()
        .find(|set| set.object.class(strings) == COLLIDER)
        .ok_or("missing dedicated collider")?
        .object;
    let shapes = collision::shapes(collider, strings)?;
    if shapes.len() != 1
        || shapes[0].kind != 3
        || shapes[0].group != Some(1)
        || bounds::enum_value(collider, strings, "Group") != Some(1)
    {
        return Err("expected one Static box on the creator seed".into());
    }
    set_group(collider, strings, 2)?;
    apply_shape_filters(collider, strings, true)?;
    entity.sets.push(TemplateSet {
        id: source.id,
        class: body.body.as_ref().unwrap().class,
        object: body,
        magic: source.magic,
    });
    entity.data_changed = entity
        .data_changed
        .checked_add(10_000_000)
        .ok_or("creator date overflows")?;
    Ok(creator)
}

fn set_group(
    object: &mut PropertyObject,
    strings: &[String],
    value: u32,
) -> Result<(), Box<dyn Error>> {
    let group = object
        .body
        .as_mut()
        .ok_or("missing group owner")?
        .props
        .list
        .iter_mut()
        .find(|property| strings[property.name.0 as usize] == "Group")
        .ok_or("missing group")?;
    let [_, _, group @ ..] = group.value.as_mut_slice() else {
        return Err("missing enum wrapper".into());
    };
    if group.len() != 4 {
        return Err("unexpected group size".into());
    }
    group.copy_from_slice(&value.to_le_bytes());
    Ok(())
}

fn apply_shape_filters(
    object: &mut PropertyObject,
    strings: &[String],
    retain_static: bool,
) -> Result<(), Box<dyn Error>> {
    collider_schema::check_collider_schema(object, strings)?;
    let ClassData::Raw(raw) = &mut object.body.as_mut().ok_or("missing collider body")?.data else {
        return Err("missing raw collider data".into());
    };
    let mut reader = Reader::new(raw);
    let version = reader.u16()?;
    if reader.u32()? != 1 {
        return Err("expected one source box".into());
    }
    let start = reader.pos();
    let mut shape = PropertyObject::read(&mut reader, strings)?;
    if reader.remaining() != 0 {
        return Err("unexpected collider data after the source box".into());
    }
    set_group(&mut shape, strings, 2)?;
    let mut writer = Writer::default();
    writer.u16(version);
    writer.u32(if retain_static { 2 } else { 1 });
    if retain_static {
        writer.bytes(&raw[start..]);
    }
    shape.write(&mut writer);
    *raw = writer.buf;
    collider_schema::check_collider_schema(object, strings)?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if let [option, game, stage, scratch] = args.as_slice()
        && option == "--verify-conversion"
    {
        return conversion::verify(Path::new(game), Path::new(stage), Path::new(scratch));
    }
    if let [option, scratch] = args.as_slice()
        && option == "--verify-mounted-conversion"
    {
        return conversion::verify_mounted(Path::new(scratch));
    }
    if let [option, game] = args.as_slice()
        && option == "--inspect-stock-crates"
    {
        return stock::inspect(Path::new(game));
    }
    let [game, fixture, staged, mode, options @ ..] = args.as_slice() else {
        return Err(
            "usage: rigid_body_cold_load GAME STOCK-CRATES.LRENT STAGED.LRENT --stage|--install [--shape-filters|--creator SEED.TPLE]"
                .into(),
        );
    };
    let (selected, seed) = match options {
        [] => (CASES, None),
        [arg] if arg == "--shape-filters" => (FILTER_CASES, None),
        [arg, seed] if arg == "--creator" => (CREATOR_CASES, Some(Path::new(seed))),
        _ => return Err("unknown diagnostic option".into()),
    };
    let install = match mode.to_str() {
        Some("--install") => true,
        Some("--stage") => false,
        _ => return Err("expected --stage or --install".into()),
    };
    let vfs = GameVfs::open(Path::new(game))?;
    let layer_entry = vfs.find("data/common/projects", LAYER)?;
    if vfs.no_physical || !matches!(layer_entry.source, Source::Packed { .. }) {
        return Err(
            "expected the packed Testlevel_Plane layer with loose overrides enabled".into(),
        );
    }
    let base = vfs.read(layer_entry)?;
    let stock = Lrent::read(&base)?;
    let fixture = fs::read(fixture)?;
    let mut layer = Lrent::read(&fixture)?;

    let creator_entry = vfs.find("data/common/templates", CRATE)?;
    let creator = Tple::read(&vfs.read(creator_entry)?)?;
    let donor_file = Tple::read(&vfs.read(vfs.find("data/common/templates", DONOR)?)?)?;
    let creator_entity = &creator.entities[1];
    if stock.write() != base
        || layer.write() != fixture
        || stock.entities().len() != 3
        || layer.entities().len() != 3 + selected.len()
        || creator_entity.id.text() != "{32996769-CFC3-4447-8103-17E3DDD84DA2}"
        || creator_entity.ref_template.is_some()
        || creator_entity
            .sets
            .iter()
            .any(|set| set.object.class(creator.strings()) == rigid_body::CLASS)
    {
        return Err("unexpected baseline, crate fixture or creator".into());
    }
    for (old, new) in stock.entities()[1..].iter().zip(&layer.entities()[1..3]) {
        if risen_formats::strs::resolved_entity(stock.strings(), old)
            != risen_formats::strs::resolved_entity(layer.strings(), new)
        {
            return Err("stock camera or hero changed in the spawn fixture".into());
        }
    }

    let source_strings = donor_file.strings();
    let source = donor_file.entities[1]
        .sets
        .iter()
        .find(|set| set.object.class(source_strings) == rigid_body::CLASS)
        .ok_or("missing donor body")?;
    let dedicated = seed
        .map(|seed| make_creator(seed, &creator, source, source_strings))
        .transpose()?;
    let dedicated_entity = dedicated.as_ref().and_then(Tple::template);
    let mass = if dedicated.is_some() { 35. } else { 25. };
    let object = make_body(source, source_strings, &mut layer.archive, mass)?;
    let body = EntityPropertySet {
        unknown: source.id,
        object,
        magic: source.magic,
    };
    let strings = layer.strings().to_vec();
    let context = layer.context_mut().ok_or("missing layer context")?;
    let mut cases = Vec::new();
    for (owner, (case, add_body, dynamic_group, stale_date)) in
        context.entities[3..].iter_mut().zip(selected)
    {
        let Creator::Proxy(proxy) = &mut owner.creator else {
            return Err("expected crate creator proxy".into());
        };
        if proxy.id.as_ref().map(|id| id.guid) != Some(creator_entity.id.guid)
            || strings[owner.name.0 as usize] != "Obj_Dec_Crate_01"
            || owner.data_changed != creator_entity.data_changed
            || owner
                .property_sets
                .iter()
                .any(|set| set.object.class(&strings) == rigid_body::CLASS)
        {
            return Err("unexpected spawned crate".into());
        }
        let collider = &mut owner
            .property_sets
            .iter_mut()
            .find(|set| set.object.class(&strings) == COLLIDER)
            .ok_or("missing crate collider")?
            .object;
        let shapes = collision::shapes(collider, &strings)?;
        if shapes.len() != 1
            || shapes[0].kind != 3
            || shapes[0].group != Some(1)
            || bounds::enum_value(collider, &strings, "Group") != Some(1)
        {
            return Err("expected a crate with one Static box and a Static collider group".into());
        }
        if dynamic_group {
            set_group(collider, &strings, 2)?;
        }
        match case {
            "dynamic_shape" => apply_shape_filters(collider, &strings, false)?,
            "dual_shapes"
            | "dual_shapes_with_stale_creator_date"
            | "stock_stale_pair"
            | "dedicated_equal_pair"
            | "dedicated_stale_pair" => {
                apply_shape_filters(collider, &strings, true)?;
            }
            _ => {}
        }
        let shape_groups: Vec<_> = collision::shapes(collider, &strings)?
            .iter()
            .map(|shape| shape.group)
            .collect();
        if add_body {
            owner.property_sets.push(body.clone());
        }
        if let Some(template) = dedicated_entity.filter(|_| case != "stock_stale_pair") {
            proxy.id = Some(template.id.clone());
            owner.data_changed = template.data_changed;
        }
        if stale_date {
            owner.data_changed ^= 1;
        }
        let mut metadata = json!({"case": case, "guid": owner.id.text(), "body": add_body,
            "group": if dynamic_group { 2 } else { 1 }, "creator_date_matches": !stale_date});
        if selected != CASES {
            metadata["shape_groups"] = json!(shape_groups);
        }
        if dedicated.is_some() {
            metadata["creator"] = json!(proxy.id.as_ref().unwrap().text());
            metadata["body_mass"] = json!(add_body.then_some(mass));
        }
        cases.push(metadata);
    }
    let bytes = layer.write();
    if Lrent::read(&bytes)?.write() != bytes {
        return Err("staged diagnostic layer failed the exact round trip".into());
    }
    let staged = Path::new(staged);
    let target = Target::mounted(&vfs, layer_entry, &base)?;
    if install && fs::read(staged)? != bytes {
        return Err("regenerated diagnostic layer differs from the checked stage".into());
    }
    let mut plan = target.plan_from(&base, bytes, (!install).then_some(staged))?;
    if plan.is_installed() != install {
        return Err("unexpected diagnostic write destination".into());
    }
    let mut dedicated_path = None;
    let mut dedicated_virtual = None;
    if let Some(creator) = dedicated {
        let filename = format!("{DEDICATED_NAME}.tple");
        let virtual_path = format!("{}/{}", CRATE.rsplit_once('/').unwrap().0, filename);
        if vfs
            .entries
            .iter()
            .any(|entry| entry.path.eq_ignore_ascii_case(&virtual_path))
        {
            return Err("dedicated creator is already mounted".into());
        }
        let staged_creator = staged.with_file_name(&filename);
        let destination = if install {
            creator_entry.loose.with_file_name(&filename)
        } else {
            staged_creator.clone()
        };
        let bytes = creator.write();
        if Tple::read(&bytes)?.write() != bytes || (install && fs::read(staged_creator)? != bytes) {
            return Err("dedicated creator bytes differ from the checked stage".into());
        }
        let creator_plan = Plan::write(&vfs.root, &destination, None, bytes, true)?;
        dedicated_path = Some(creator_plan.files()[0].path.clone());
        dedicated_virtual = Some(virtual_path);
        plan.merge(creator_plan)?;
    }
    let result = plan.apply()?;
    let path = &result.files[0].path;
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({"layer": LAYER, "path": path,
        "backup": result.backup, "creator": creator_entity.id.text(), "cases": cases,
        "dedicated_path": dedicated_path, "dedicated_virtual": dedicated_virtual}))?
    );
    Ok(())
}
