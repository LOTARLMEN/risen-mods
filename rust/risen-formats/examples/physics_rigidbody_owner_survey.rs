//! Read-only mounted body/peer/creator/raw-state census; no donor eligibility is inferred.
#[path = "census/mod.rs"]
mod census;
use census::Document;
use risen_formats::{bounds, lrent::Creator, property_sets::rigid_body as rb, vfs::GameVfs};
use serde::Serialize;
use std::collections::BTreeMap;
type Counts = BTreeMap<String, usize>;
#[derive(Default, Serialize)]
struct Report {
    files: usize,
    sets: usize,
    owners: Counts,
    signatures: Counts,
    peers: Counts,
    actor_kinds: Counts,
    authored_tuples: Counts,
    raw_flags: Counts,
    raw_vector_bits: Counts,
    raw_blocks: BTreeMap<usize, Counts>,
    raw_nonfinite_words: usize,
    creator_bindings: Counts,
    creator_mass_comparison: Counts,
    envelopes: Counts,
    samples: BTreeMap<String, String>,
}
fn bump(c: &mut Counts, k: impl Into<String>) {
    *c.entry(k.into()).or_default() += 1;
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("physics_rigidbody_owner_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let mut templates: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for (path, d) in &docs {
        if let Document::Template(t) = d {
            for at in d.owners() {
                templates
                    .entry(t.entities[at].id.guid)
                    .or_default()
                    .push((path, d, at));
            }
        }
    }
    let mut r = Report {
        files: docs.len(),
        ..Report::default()
    };
    for (path, d) in &docs {
        for at in d
            .owners()
            .filter(|&at| d.classes(at).iter().any(|c| c == rb::CLASS))
        {
            let sample = format!("{path}#{at}");
            let o = d.object(at, rb::CLASS);
            let checked = rb::check_rigid_body_schema(&o, d.strings())?;
            r.sets += 1;
            bump(&mut r.owners, d.kind());
            let mut classes = d.classes(at);
            classes.sort();
            for c in classes.iter().filter(|c| c.as_str() != rb::CLASS) {
                bump(&mut r.peers, c);
            }
            let signature = classes.join(",");
            bump(&mut r.signatures, &signature);
            r.samples.entry(signature).or_insert(sample.clone());
            let kind = if classes.iter().any(|c| c == "gCNPC_PS") {
                "NPC"
            } else if classes.iter().any(|c| c == "gCItem_PS") {
                "Item"
            } else {
                "other"
            };
            bump(&mut r.actor_kinds, kind);
            let flag = bounds::enum_value(&o, d.strings(), "BodyFlag").ok_or("missing BodyFlag")?;
            let physics =
                risen_formats::collision::checked_boolean(&o, d.strings(), "PhysicsEnabled")?
                    .ok_or("missing PhysicsEnabled")?;
            let mass = bounds::floats::<1>(&o, d.strings(), "TotalMass").ok_or("missing mass")?[0];
            let linear =
                bounds::floats::<1>(&o, d.strings(), "LinearDamping").ok_or("missing damping")?[0];
            let angular =
                bounds::floats::<1>(&o, d.strings(), "AngularDamping").ok_or("missing damping")?[0];
            bump(
                &mut r.authored_tuples,
                format!(
                    "{}/{kind}/mass{mass}/linear{linear}/angular{angular}/flag{flag}/physics{physics}",
                    d.kind()
                ),
            );
            let flags = format!(
                "{}/{kind}/{:?}/body{flag}/physics{physics}",
                d.kind(),
                checked.state_flags
            );
            bump(&mut r.raw_flags, &flags);
            r.samples.entry(flags).or_insert(sample.clone());
            bump(
                &mut r.raw_vector_bits,
                format!("{:08x?}", checked.vector_bits),
            );
            r.raw_nonfinite_words += checked
                .vector_bits
                .iter()
                .flatten()
                .filter(|&&v| !f32::from_bits(v).is_finite())
                .count();
            for (i, block) in checked.opaque_blocks.iter().enumerate() {
                bump(r.raw_blocks.entry(i).or_default(), format!("{block:02x?}"));
                r.raw_nonfinite_words += block
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|w| !f32::from_le_bytes(**w).is_finite())
                    .count();
            }
            if let Document::Layer(l) = d {
                let e = &l.entities()[at];
                bump(
                    &mut r.envelopes,
                    format!(
                        "{kind}/enabled{}/collision{}/geometry{}/save{:?}/children{}",
                        e.enabled,
                        e.collision_enabled,
                        e.unknown_b3,
                        e.save_game_relevant,
                        l.context().unwrap().children(at).len()
                    ),
                );
                let creator = match &e.creator {
                    Creator::Proxy(p) => p.id,
                    Creator::Old { id, .. } => *id,
                };
                let binding = match creator
                    .and_then(|id| templates.get(&id.guid))
                    .map(Vec::as_slice)
                {
                    None if creator.is_none() => "none".into(),
                    None => "missing".into(),
                    Some([(_, td, ti)]) => {
                        let classes = td.classes(*ti);
                        if classes.iter().any(|c| c == rb::CLASS) {
                            let to = td.object(*ti, rb::CLASS);
                            rb::check_rigid_body_schema(&to, td.strings())?;
                            let same = bounds::value(&o, d.strings(), "TotalMass")
                                == bounds::value(&to, td.strings(), "TotalMass");
                            bump(&mut r.creator_mass_comparison, format!("{kind}/same{same}"));
                        }
                        format!(
                            "unique/body{}/collider{}",
                            classes.iter().any(|c| c == rb::CLASS),
                            classes.iter().any(|c| c == "eCCollisionShape_PS")
                        )
                    }
                    Some(_) => "ambiguous".into(),
                };
                bump(&mut r.creator_bindings, format!("{kind}/{binding}"));
            }
        }
    }
    assert_eq!(r.sets, 5917);
    assert_eq!(r.peers["eCCollisionShape_PS"], r.sets);
    let fresh = GameVfs::open(&game)?;
    for (path, d) in &docs {
        assert_eq!(fresh.read(fresh.find("data/common", path)?)?, d.bytes());
    }
    println!("{}", serde_json::to_string_pretty(&r)?);
    Ok(())
}
