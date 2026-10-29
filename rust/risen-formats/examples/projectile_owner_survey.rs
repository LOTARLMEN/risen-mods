//! Read-only ownership evidence for gCProjectile2_PS: owners, peer signatures, layouts, script
//! names and ShootEffect resolution in the mounted effect library. Decodes through the strict
//! step 1 schema; co-occurrence is not an edit policy. Script registration is checked natively by
//! tools/check-gameplay-projectile-consumers.py.
#[path = "census/mod.rs"]
mod census;
use census::Document;
use risen_formats::{
    property_sets::{effect::EffectLibrary, projectile},
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::BTreeMap;

type Counts = BTreeMap<String, usize>;

#[derive(Serialize)]
struct Owner {
    document: String,
    name: String,
    layout: String,
    flight_path: u32,
    shoot_effect: String,
    /// None for an empty name (Shoot skips it), else whether the mounted library has the key.
    shoot_effect_resolves: Option<bool>,
    scripts: [Option<String>; 3],
    peers: String,
}
#[derive(Default, Serialize)]
struct Survey {
    files: usize,
    owners: usize,
    by_kind: Counts,
    signatures: Counts,
    layouts: Counts,
    unresolved_effects: Vec<String>,
    owner_list: Vec<Owner>,
}
fn bump(counts: &mut Counts, key: impl Into<String>) {
    *counts.entry(key.into()).or_default() += 1;
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("projectile_owner_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let library = EffectLibrary::load(&vfs)?;
    let docs = census::documents(&vfs)?;
    let mut s = Survey {
        files: docs.len(),
        ..Survey::default()
    };
    for (path, d) in &docs {
        let strings = d.strings();
        for at in d.owners() {
            let classes = d.classes(at);
            if !classes.iter().any(|c| c == projectile::CLASS) {
                continue;
            }
            let name_ref = match d {
                Document::Layer(l) => l.entities()[at].name,
                Document::Template(t) => t.entities[at].name,
            };
            let name = strings
                .get(name_ref.0 as usize)
                .ok_or("invalid owner name")?
                .clone();
            let v = projectile::check_projectile_schema(&d.object(at, projectile::CLASS), strings)?;
            let mut peers: Vec<_> = classes
                .iter()
                .filter(|c| *c != projectile::CLASS)
                .cloned()
                .collect();
            peers.sort();
            let peers = peers.join(",");
            let item = peers.contains("gCItem_PS");
            s.owners += 1;
            bump(
                &mut s.by_kind,
                format!("{} {}", d.kind(), if item { "item" } else { "other" }),
            );
            bump(&mut s.signatures, &peers);
            bump(&mut s.layouts, format!("{:?}", v.layout));
            let resolves = (!v.shoot_effect.is_empty()).then(|| library.contains(&v.shoot_effect));
            if resolves == Some(false) {
                s.unresolved_effects
                    .push(format!("{path}#{at} {}", v.shoot_effect));
            }
            s.owner_list.push(Owner {
                document: format!("{path}#{at}"),
                name,
                layout: format!("{:?}", v.layout),
                flight_path: v.flight_path_type,
                shoot_effect: v.shoot_effect,
                shoot_effect_resolves: resolves,
                scripts: [v.shoot_script, v.on_intersect_script, v.on_hit_script],
                peers,
            });
        }
    }
    println!("{}", serde_json::to_string_pretty(&s)?);
    Ok(())
}
