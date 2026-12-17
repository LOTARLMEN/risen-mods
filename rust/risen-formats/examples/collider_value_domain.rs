//! Accepted IsClimbable value/wire rules only; no owner/resource eligibility or edit profile.
#[path = "census/mod.rs"]
mod census;
use risen_formats::{property_sets::collider as cl, props::ClassData, vfs::GameVfs};
use serde_json::json;
use std::collections::BTreeMap;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("collider_value_domain GAME")?;
    let vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let (mut owners, mut accepted, mut frozen, mut bad_bool, mut shape_change) = (0, 0, 0, 0, 0);
    let mut readonly = BTreeMap::<String, usize>::new();
    for (_, d) in &docs {
        for at in d
            .owners()
            .filter(|&at| d.classes(at).iter().any(|c| c == cl::CLASS))
        {
            owners += 1;
            let before = d.object(at, cl::CLASS);
            if let Err(e) = cl::check_collider_values(&before, &before, d.strings()) {
                *readonly.entry(e).or_default() += 1;
                continue;
            }
            let mut after = before.clone();
            let list = &mut after.body.as_mut().unwrap().props.list;
            list[6].value[0] ^= 1;
            let fields = list.len();
            assert_eq!(
                cl::check_collider_values(&before, &after, d.strings())?,
                vec!["IsClimbable"]
            );
            accepted += 1;
            for i in (0..fields).filter(|&i| i != 6) {
                let mut bad = before.clone();
                let p = &mut bad.body.as_mut().unwrap().props.list[i];
                if p.value.len() == 1 {
                    p.value[0] ^= 1;
                } else {
                    p.value[2] ^= 1;
                }
                assert!(
                    cl::check_collider_values(&before, &bad, d.strings())
                        .unwrap_err()
                        .contains("frozen")
                );
                frozen += 1;
            }
            let mut bad = before.clone();
            bad.body.as_mut().unwrap().props.list[6].value = vec![2];
            assert!(cl::check_collider_values(&before, &bad, d.strings()).is_err());
            bad_bool += 1;
            let mut bad = before.clone();
            bad.body.as_mut().unwrap().data = ClassData::Raw(vec![63, 0, 0, 0, 0, 0]);
            assert!(
                cl::check_collider_values(&before, &bad, d.strings())
                    .unwrap_err()
                    .contains("frozen")
            );
            shape_change += 1;
        }
    }
    let fresh = GameVfs::open(&game)?;
    for (path, d) in &docs {
        assert_eq!(fresh.read(fresh.find("data/common", path)?)?, d.bytes());
    }
    assert_eq!(owners, 20228);
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({"files":docs.len(),"owners":owners,
        "accepted_value_noops":accepted,"accepted_value_toggles":accepted,"read_only_owners":readonly,
        "frozen_field_refusals":frozen,"noncanonical_bool_refusals":bad_bool,"shape_change_refusals":shape_change,
        "value_checks_only":true}))?
    );
    Ok(())
}
