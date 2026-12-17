//! Accepted TotalMass value rules only; no owner/creator/geometry eligibility inferred.
#[path = "census/mod.rs"]
mod census;
use risen_formats::{property_sets::rigid_body as rb, props::ClassData, vfs::GameVfs};
use std::collections::BTreeMap;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("rigidbody_value_domain GAME")?;
    let vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let (mut owners, mut accepted, mut replacements, mut frozen, mut bad_mass, mut raw_refusals) =
        (0, 0, 0, 0, 0, 0);
    let mut readonly = BTreeMap::<String, usize>::new();
    for (_, d) in &docs {
        for at in d
            .owners()
            .filter(|&at| d.classes(at).iter().any(|c| c == rb::CLASS))
        {
            owners += 1;
            let before = d.object(at, rb::CLASS);
            if let Err(e) = rb::check_rigid_body_values(&before, &before, d.strings()) {
                *readonly.entry(e).or_default() += 1;
                continue;
            }
            accepted += 1;
            for mass in [0.2f32, 1., 150., 300.] {
                let mut after = before.clone();
                after.body.as_mut().unwrap().props.list[0].value = mass.to_le_bytes().to_vec();
                rb::check_rigid_body_values(&before, &after, d.strings())?;
                replacements += 1;
            }
            for i in 1..rb::FIELDS.len() {
                let mut after = before.clone();
                after.body.as_mut().unwrap().props.list[i].value[0] ^= 1;
                assert!(rb::check_rigid_body_values(&before, &after, d.strings()).is_err());
                frozen += 1;
            }
            for mass in [
                0f32,
                -1.,
                f32::from_bits(0.2f32.to_bits() - 1),
                f32::from_bits(300f32.to_bits() + 1),
                f32::INFINITY,
                f32::NAN,
            ] {
                let mut after = before.clone();
                after.body.as_mut().unwrap().props.list[0].value = mass.to_le_bytes().to_vec();
                assert!(rb::check_rigid_body_values(&before, &after, d.strings()).is_err());
                bad_mass += 1;
            }
            let mut after = before.clone();
            let ClassData::Raw(raw) = &mut after.body.as_mut().unwrap().data else {
                unreachable!()
            };
            raw[29] ^= 1;
            assert!(rb::check_rigid_body_values(&before, &after, d.strings()).is_err());
            raw_refusals += 1;
        }
    }
    let fresh = GameVfs::open(game)?;
    for (path, d) in &docs {
        assert_eq!(fresh.read(fresh.find("data/common", path)?)?, d.bytes());
    }
    assert_eq!(owners, 5917);
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({"files":docs.len(),"owners":owners,
        "accepted_value_noops":accepted,"accepted_mass_values":replacements,"readonly":readonly,
        "frozen_field_refusals":frozen,"invalid_mass_refusals":bad_mass,"raw_change_refusals":raw_refusals,
        "value_checks_only":true}))?
    );
    Ok(())
}
