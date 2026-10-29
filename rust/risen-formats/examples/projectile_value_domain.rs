//! Read-only step 3a evidence for Projectile2 value rules: per-role stock script names (checked
//! against Script_Game by tools/check-gameplay-projectile-domain.py --stock), and whether every stock
//! value is inside the R1–R4 domains. Stock values outside them are reported, never repaired.
#[path = "census/mod.rs"]
mod census;
use risen_formats::{
    property_sets::{
        effect::EffectLibrary,
        projectile::{self, ProjectileLayout},
    },
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

type Counts = BTreeMap<String, usize>;

#[derive(Default, Serialize)]
struct Report {
    files: usize,
    effect_keys: usize,
    sets: usize,
    layouts: Counts,
    /// Distinct nonempty names per script role in the mounted corpus.
    stock_scripts: BTreeMap<&'static str, BTreeSet<String>>,
    /// "field value" -> count for values the R1–R4 rules would refuse as new values.
    outside_domain: Counts,
    /// "field value" -> count for accepted nonempty ShootEffect keys and script names.
    resolved: Counts,
}
fn bump(counts: &mut Counts, key: String) {
    *counts.entry(key).or_default() += 1;
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("projectile_value_domain GAME")?;
    let vfs = GameVfs::open(&game)?;
    let library = EffectLibrary::load(&vfs)?;
    let docs = census::documents(&vfs)?;
    let mut r = Report {
        files: docs.len(),
        effect_keys: library.iter().count(),
        ..Report::default()
    };
    for (_, d) in &docs {
        let strings = d.strings();
        for at in d.owners() {
            if !d.classes(at).iter().any(|c| c == projectile::CLASS) {
                continue;
            }
            r.sets += 1;
            let v = projectile::check_projectile_schema(&d.object(at, projectile::CLASS), strings)?;
            bump(&mut r.layouts, format!("{:?}", v.layout));
            if v.layout == ProjectileLayout::WithoutSweepTest {
                bump(&mut r.outside_domain, "layout WithoutSweepTest".into());
            }
            if v.start_velocity <= 0.0 {
                bump(
                    &mut r.outside_domain,
                    format!("StartVelocity {}", v.start_velocity),
                );
            }
            if let Some(radius) = v.sweep_test_radius.filter(|r| *r <= 0.0) {
                bump(&mut r.outside_domain, format!("SweepTestRadius {radius}"));
            }
            if v.flight_path_type != 0 {
                bump(
                    &mut r.outside_domain,
                    format!("FlightPathType {}", v.flight_path_type),
                );
            }
            if v.distance_to_impact.is_some_and(|d| d != 0.0) {
                bump(&mut r.outside_domain, "DistanceToImpact nonzero".into());
            }
            if !v.shoot_effect.is_empty() {
                let ok = library.contains(&v.shoot_effect);
                bump(
                    if ok {
                        &mut r.resolved
                    } else {
                        &mut r.outside_domain
                    },
                    format!("ShootEffect {}", v.shoot_effect),
                );
            }
            for (role, name, allowed) in [
                (
                    "ShootScript",
                    &v.shoot_script,
                    &projectile::ALLOWED_SHOOT_SCRIPTS[..],
                ),
                (
                    "OnIntersectScript",
                    &v.on_intersect_script,
                    &projectile::ALLOWED_INTERSECT_SCRIPTS[..],
                ),
                (
                    "OnHitScript",
                    &v.on_hit_script,
                    &projectile::ALLOWED_HIT_SCRIPTS[..],
                ),
            ] {
                let Some(name) = name else { continue };
                r.stock_scripts
                    .entry(role)
                    .or_default()
                    .insert(name.clone());
                let ok = allowed.contains(&name.as_str());
                bump(
                    if ok {
                        &mut r.resolved
                    } else {
                        &mut r.outside_domain
                    },
                    format!("{role} {name}"),
                );
            }
        }
    }
    println!("{}", serde_json::to_string_pretty(&r)?);
    Ok(())
}
