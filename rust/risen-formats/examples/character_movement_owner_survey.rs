//! Correlated movement tuning/owner evidence, not an enabled donor or save policy.
use risen_formats::{
    bin_io::Writer,
    lrent::{Creator, Lrent},
    property_sets::character_movement::{MovementLayout, check_character_movement_schema},
    props::PropertyObject,
    references::{self, Key, Namespace},
    strs::StrWalk,
    tple::Tple,
    value::Value,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

type Counts = BTreeMap<String, usize>;
type Signature = Vec<(String, String, u16, Vec<u8>)>;
type BodySignature = Vec<(Vec<u8>, Vec<String>)>;
const CLASS: &str = "gCCharacterMovement_PS";
const SPEEDS: &[&str] = &["ForwardSpeedMax", "StrafeSpeedMax", "BackwardSpeedMax"];
// Concrete native dependencies plus the systems whose removal is not justified by the
// lookup scan. Co-occurrence alone is not a proof that every one is mandatory at runtime.
const ACTOR_PEERS: &[&str] = &[
    "eCAnimation_PS",
    "eCCollisionShape_PS",
    "eCRigidBody_PS",
    "gCNPC_PS",
    "gCCombatSystem_PS",
    "gCNavigation_PS",
    "gCScriptRoutine_PS",
    "gCParty_PS",
    "gCSkills_PS",
    "gCInventory_PS",
    "gCInteraction_PS",
    "gCDamage_PS",
    "gCEffect_PS",
];

#[derive(Default, Serialize)]
struct Profile {
    owners: usize,
    sample: String,
    species: Counts,
    animation_bearing: Counts,
    /// Joint NPC appearance key, rather than independent marginal species/bearing counts.
    npc_appearance: Counts,
    /// Joint species/gender/bearing and canonical animation/body/collider objects.
    body_bindings: Counts,
    save_envelopes: Counts,
}
#[derive(Default, Serialize)]
struct Family {
    /// All 55 non-speed scalars, with original float bits (including sign of zero).
    preserved_fields: BTreeMap<String, String>,
    speeds: BTreeMap<String, Profile>,
}
#[derive(Default, Serialize)]
struct Survey {
    files: usize,
    owners: usize,
    layouts: Counts,
    fresh_state: Counts,
    owner_envelopes: Counts,
    named_owners: usize,
    creator_bound_layer_owners: usize,
    incoming_guid_owners: usize,
    incoming_name_owners: usize,
    incoming_fields: Counts,
    actor_peer_presence: Counts,
    missing_actor_peers: Counts,
    duplicate_classes: Counts,
    inconsistent_outer_headers: Counts,
    /// Read-only candidate families: exact current/fresh non-speed scalar equality.
    /// A family with several speeds is still not an approved replacement domain.
    current_fresh_families: Vec<Family>,
    current_fresh_owners: usize,
    owners_with_distinct_speed_candidate: usize,
    owners_with_matching_appearance_speed_candidate: usize,
    owners_with_matching_body_speed_candidate: usize,
    body_binding_groups: usize,
    body_binding_refusals: Counts,
    distinct_speed_pairs: usize,
    samples: BTreeMap<String, String>,
    scope: String,
}
fn bump(map: &mut Counts, key: impl Into<String>) {
    *map.entry(key.into()).or_default() += 1;
}
fn signature(o: &PropertyObject, strings: &[String], speeds: bool) -> Signature {
    o.body
        .as_ref()
        .unwrap()
        .props
        .list
        .iter()
        .filter(|p| SPEEDS.contains(&strings[p.name.0 as usize].as_str()) == speeds)
        .map(|p| {
            (
                strings[p.name.0 as usize].clone(),
                strings[p.ty.0 as usize].clone(),
                p.version,
                p.value.clone(),
            )
        })
        .collect()
}
fn text(o: &PropertyObject, strings: &[String], name: &str) -> Result<String, String> {
    o.typed(strings, name)
        .map(|v| format!("{v:?}"))
        .map_err(|e| e.to_string())
}
// Normalize string indices in copies, retaining every referenced string in walk order and
// every other byte. Unknown layouts refuse comparison instead of becoming matching bodies.
fn body_signature(sets: &[&PropertyObject], strings: &[String]) -> Result<BodySignature, String> {
    ["eCAnimation_PS", "eCRigidBody_PS", "eCCollisionShape_PS"]
        .iter()
        .map(|class| {
            let original = sets
                .iter()
                .find(|o| o.class(strings) == *class)
                .ok_or_else(|| format!("missing {class}"))?;
            let mut copy = (**original).clone();
            let mut meanings = Vec::new();
            let mut invalid = false;
            let mut collect = |r: &mut risen_formats::archive::StrRef| {
                if let Some(s) = strings.get(r.0 as usize) {
                    meanings.push(s.clone());
                } else {
                    invalid = true;
                }
                r.0 = 0;
            };
            let mut walk = StrWalk::new(strings, &mut collect);
            walk.object(&mut copy);
            if !walk.unknown.is_empty() {
                return Err(format!("{class}: {:?}", walk.unknown));
            }
            if invalid {
                return Err(format!("{class}: invalid string index"));
            }
            let mut writer = Writer::default();
            copy.write(&mut writer);
            Ok((writer.buf, meanings))
        })
        .collect()
}
struct Owner<'a> {
    key: Key,
    place: String,
    name: &'a str,
    strings: &'a [String],
    sets: Vec<&'a PropertyObject>,
    envelope: String,
}
fn inspect(
    s: &mut Survey,
    families: &mut BTreeMap<Signature, Family>,
    bodies: &mut BTreeMap<BodySignature, usize>,
    refs: &references::Index,
    owner: Owner<'_>,
) -> Result<(), String> {
    let Owner {
        key,
        place,
        name,
        strings,
        sets,
        envelope,
    } = owner;
    let Some(movement) = sets.iter().find(|o| o.class(strings) == CLASS) else {
        return Ok(());
    };
    s.owners += 1;
    s.named_owners += usize::from(!name.is_empty());
    bump(&mut s.owner_envelopes, envelope.clone());
    let layout = check_character_movement_schema(movement, strings)?;
    bump(&mut s.layouts, format!("{layout:?}"));
    let mut classes = BTreeSet::new();
    for o in &sets {
        if !classes.insert(o.class(strings)) {
            bump(&mut s.duplicate_classes, o.class(strings));
        }
    }
    for peer in ACTOR_PEERS {
        if classes.contains(peer) {
            bump(&mut s.actor_peer_presence, *peer);
        } else {
            bump(&mut s.missing_actor_peers, *peer);
            s.samples
                .entry(format!("missing {peer}"))
                .or_insert(place.clone());
        }
    }
    let incoming: Vec<_> = refs.incoming(key).collect();
    s.incoming_guid_owners += usize::from(!incoming.is_empty());
    s.incoming_name_owners += usize::from(refs.incoming_names(key).next().is_some());
    for r in incoming {
        let field = r
            .source
            .field
            .split('/')
            .filter(|p| !p.starts_with("entities[") && !p.starts_with("sets["))
            .collect::<Vec<_>>()
            .join("/");
        bump(&mut s.incoming_fields, field);
    }
    // Observed fresh-state discriminator, not a global numeric/default policy. Compare
    // float bits so this report never silently normalizes an input's negative zero.
    let fresh = ["FallVelocity", "LastFallVelocity"].iter().all(
        |name| matches!(movement.typed(strings, name), Ok(Value::Float(v)) if v.to_bits() == 0),
    ) && movement.typed(strings, "DoHeightCorrection").ok() == Some(Value::Bool(true))
        && ["DisableTranslation", "DisableRotation"]
            .iter()
            .all(|name| movement.typed(strings, name).ok() == Some(Value::Bool(false)));
    bump(
        &mut s.fresh_state,
        if fresh {
            "observed fresh state"
        } else {
            "other state"
        },
    );
    if layout != MovementLayout::Current || !fresh {
        return Ok(());
    }
    s.current_fresh_owners += 1;
    let non_speed = signature(movement, strings, false);
    let family = families.entry(non_speed.clone()).or_insert_with(|| Family {
        preserved_fields: non_speed
            .iter()
            .map(|(n, _, _, raw)| (n.clone(), format!("{raw:02x?}")))
            .collect(),
        ..Family::default()
    });
    let speed = SPEEDS
        .iter()
        .map(|n| text(movement, strings, n).map(|v| format!("{n}={v}")))
        .collect::<Result<Vec<_>, _>>()?
        .join(" ");
    let profile = family.speeds.entry(speed).or_default();
    profile.owners += 1;
    if profile.sample.is_empty() {
        profile.sample = place;
    }
    bump(&mut profile.save_envelopes, envelope);
    if let Some(npc) = sets.iter().find(|o| o.class(strings) == "gCNPC_PS") {
        bump(&mut profile.species, text(npc, strings, "Species")?);
        bump(
            &mut profile.animation_bearing,
            text(npc, strings, "AnimationBearing")?,
        );
        bump(
            &mut profile.npc_appearance,
            risen_formats::property_sets::npc::appearance_key(npc, strings)?,
        );
        match body_signature(&sets, strings) {
            Ok(body) => {
                let next = bodies.len();
                let id = bodies.entry(body).or_insert(next);
                let kind = ["Species", "Gender", "AnimationBearing"]
                    .iter()
                    .map(|n| text(npc, strings, n).map(|v| format!("{n}={v}")))
                    .collect::<Result<Vec<_>, _>>()?
                    .join(" ");
                bump(&mut profile.body_bindings, format!("{kind} body={id}"));
            }
            Err(e) => bump(&mut s.body_binding_refusals, e),
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("character_movement_owner_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let mut s = Survey { scope: "Read-only joint scalar/owner census. No donor edit, numeric domain, presence transition, actor construction or final-save safety is authorized by these observations.".into(), ..Survey::default() };
    let mut families = BTreeMap::new();
    let mut bodies = BTreeMap::new();
    for entry in vfs
        .files("data/common/projects", ".lrent")
        .chain(vfs.files("data/common/templates", ".tple"))
    {
        let bytes = vfs.read(entry)?;
        if entry.path.to_ascii_lowercase().ends_with(".lrent") {
            let l = Lrent::read(&bytes)?;
            assert_eq!(l.write(), bytes);
            for (at, e) in l.entities().iter().enumerate() {
                let has_movement = e
                    .property_sets
                    .iter()
                    .any(|p| p.object.class(l.strings()) == CLASS);
                if has_movement {
                    s.creator_bound_layer_owners += usize::from(match &e.creator {
                        Creator::Proxy(p) => p.id.is_some(),
                        Creator::Old { id, .. } => id.is_some(),
                    });
                    for set in &e.property_sets {
                        if set.unknown
                            != set.object.body.as_ref().ok_or("empty peer")?.class_version
                        {
                            bump(
                                &mut s.inconsistent_outer_headers,
                                set.object.class(l.strings()),
                            );
                        }
                    }
                }
                inspect(
                    &mut s,
                    &mut families,
                    &mut bodies,
                    &refs,
                    Owner {
                        key: Key {
                            namespace: Namespace::Entity,
                            guid: e.id.guid,
                        },
                        place: format!("{}#{at}", entry.path),
                        name: &l.strings()[e.name.0 as usize],
                        strings: l.strings(),
                        sets: e.property_sets.iter().map(|p| &p.object).collect(),
                        envelope: format!(
                            "layer save={:?} geometry={} enabled={} collision={}",
                            e.save_game_relevant, e.unknown_b3, e.enabled, e.collision_enabled
                        ),
                    },
                )?;
            }
        } else {
            let t = Tple::read(&bytes)?;
            assert_eq!(t.write(), bytes);
            for (at, e) in t.entities.iter().enumerate() {
                if e.sets.iter().any(|p| p.object.class(t.strings()) == CLASS) {
                    for set in &e.sets {
                        let body = set.object.body.as_ref().ok_or("empty peer")?;
                        if set.id != body.class_version || set.class != body.class {
                            bump(
                                &mut s.inconsistent_outer_headers,
                                set.object.class(t.strings()),
                            );
                        }
                    }
                }
                inspect(
                    &mut s,
                    &mut families,
                    &mut bodies,
                    &refs,
                    Owner {
                        key: Key {
                            namespace: Namespace::Template,
                            guid: e.id.guid,
                        },
                        place: format!("{}#{at}", entry.path),
                        name: &t.strings()[e.name.0 as usize],
                        strings: t.strings(),
                        sets: e.sets.iter().map(|p| &p.object).collect(),
                        envelope: format!(
                            "template flags={:?} indirection={}",
                            e.flags,
                            e.ref_template.is_some()
                        ),
                    },
                )?;
            }
        }
        s.files += 1;
        assert_eq!(vfs.read(entry)?, bytes, "input changed: {}", entry.path);
    }
    for family in families.into_values() {
        let n = family.speeds.len();
        if n > 1 {
            s.owners_with_distinct_speed_candidate +=
                family.speeds.values().map(|p| p.owners).sum::<usize>();
            s.distinct_speed_pairs += n * (n - 1); // ordered distinct profiles, not owner pairs
            for (speed, profile) in &family.speeds {
                for (appearance, count) in &profile.npc_appearance {
                    if family.speeds.iter().any(|(other_speed, other)| {
                        speed != other_speed && other.npc_appearance.contains_key(appearance)
                    }) {
                        s.owners_with_matching_appearance_speed_candidate += count;
                    }
                }
                for (body, count) in &profile.body_bindings {
                    if family.speeds.iter().any(|(other_speed, other)| {
                        speed != other_speed && other.body_bindings.contains_key(body)
                    }) {
                        s.owners_with_matching_body_speed_candidate += count;
                    }
                }
            }
        }
        s.current_fresh_families.push(family);
    }
    assert_eq!(
        s.current_fresh_owners,
        s.current_fresh_families
            .iter()
            .flat_map(|f| f.speeds.values())
            .map(|p| p.owners)
            .sum::<usize>()
    );
    assert!(s.owners > 0, "no movement owners");
    s.body_binding_groups = bodies.len();
    println!("{}", serde_json::to_string_pretty(&s)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use risen_formats::{
        archive::StrRef,
        props::{ClassData, ObjectBody, Properties, Property},
    };

    fn fixture(prefix: bool) -> (Vec<PropertyObject>, Vec<String>) {
        let mut strings: Vec<String> = if prefix {
            vec!["unrelated".into()]
        } else {
            Vec::new()
        };
        let mut intern = |s: &str| {
            strings.push(s.into());
            StrRef((strings.len() - 1) as u16)
        };
        let sets = ["eCAnimation_PS", "eCRigidBody_PS", "eCCollisionShape_PS"]
            .iter()
            .map(|class| {
                let class = intern(class);
                let resource = intern("body_A");
                PropertyObject {
                    version: 1,
                    body: Some(ObjectBody {
                        unknown1: 1,
                        unknown2: 1,
                        class,
                        unknown3: 1,
                        unknown4: 0,
                        class_version: 1,
                        unknown5: 201,
                        props: Properties {
                            version: 201,
                            list: vec![
                                Property {
                                    name: intern("Resource"),
                                    ty: intern("bCString"),
                                    version: 30,
                                    value: resource.0.to_le_bytes().to_vec(),
                                },
                                Property {
                                    name: intern("Scale"),
                                    ty: intern("float"),
                                    version: 30,
                                    value: 0f32.to_le_bytes().to_vec(),
                                },
                            ],
                        },
                        data: ClassData::Raw(Vec::new()),
                    }),
                }
            })
            .collect();
        (sets, strings)
    }
    fn key(sets: &[PropertyObject], strings: &[String]) -> Result<BodySignature, String> {
        body_signature(&sets.iter().collect::<Vec<_>>(), strings)
    }
    fn bytes(sets: &[PropertyObject]) -> Vec<u8> {
        let mut w = Writer::default();
        for o in sets {
            o.write(&mut w);
        }
        w.buf
    }
    #[test]
    fn body_comparison_ignores_pool_indices_without_modifying_inputs() {
        let (a, sa) = fixture(false);
        let (b, sb) = fixture(true);
        let before = bytes(&a);
        let shifted = bytes(&b);
        assert_ne!(before, shifted);
        assert_eq!(key(&a, &sa).unwrap(), key(&b, &sb).unwrap());
        assert_eq!(bytes(&a), before);
        assert_eq!(bytes(&b), shifted);
    }
    #[test]
    fn body_comparison_keeps_resource_meanings_scalar_bits_and_headers() {
        let (a, strings) = fixture(false);
        let baseline = key(&a, &strings).unwrap();
        let mut other_strings = strings.clone();
        other_strings[1] = "body_B".into();
        assert_ne!(baseline, key(&a, &other_strings).unwrap());
        let mut b = a.clone();
        b[0].body.as_mut().unwrap().props.list[1].value = (-0f32).to_le_bytes().to_vec();
        assert_ne!(baseline, key(&b, &strings).unwrap());
        let mut b = a.clone();
        b[0].body.as_mut().unwrap().unknown4 = 1;
        assert_ne!(baseline, key(&b, &strings).unwrap());
    }
    #[test]
    fn body_comparison_refuses_missing_peer_unknown_payload_and_invalid_string() {
        let (a, strings) = fixture(false);
        assert!(key(&a[..2], &strings).is_err());
        let mut b = a.clone();
        b[0].body.as_mut().unwrap().data = ClassData::Raw(vec![1]);
        assert!(key(&b, &strings).is_err());
        let mut b = a.clone();
        b[0].body.as_mut().unwrap().props.list[0].value = u16::MAX.to_le_bytes().to_vec();
        assert!(key(&b, &strings).is_err());
    }
}
