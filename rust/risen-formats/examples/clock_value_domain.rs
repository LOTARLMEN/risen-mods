//! Accepted Clock value rules against all mounted owners; no planner/save profile is exercised.
#[path = "census/mod.rs"]
mod census;
use risen_formats::{property_sets::system_owner as so, vfs::GameVfs};
use serde_json::json;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("clock_value_domain GAME")?;
    let docs = census::documents(&GameVfs::open(game)?)?;
    let (mut owners, mut accepted, mut refused) = (0, 0, 0);
    for (_, d) in &docs {
        for at in d
            .owners()
            .filter(|&at| d.classes(at).iter().any(|c| c == so::CLOCK))
        {
            owners += 1;
            let before = d.object(at, so::CLOCK);
            assert!(so::check_clock_values(&before, &before, d.strings())?.is_empty());
            for time in [[0i32, 0, 0], [23, 59, 59], [12, 30, 15]] {
                let mut after = before.clone();
                let props = &mut after.body.as_mut().unwrap().props.list;
                for (p, v) in props[4..7].iter_mut().zip(time) {
                    p.value = v.to_le_bytes().to_vec();
                }
                assert!(!so::check_clock_values(&before, &after, d.strings())?.is_empty());
                accepted += 1;
            }
            for (index, value, expected) in [
                (4, -1i32, "Hour"),
                (4, 24, "Hour"),
                (5, -1, "Minute"),
                (5, 60, "Minute"),
                (6, -1, "Second"),
                (6, 60, "Second"),
                (0, 1, "frozen"),
                (1, 1, "frozen"),
                (2, 1, "frozen"),
                (3, 1, "frozen"),
                (7, 6f32.to_bits() as i32, "frozen"),
            ] {
                let mut after = before.clone();
                after.body.as_mut().unwrap().props.list[index].value = value.to_le_bytes().to_vec();
                let err = so::check_clock_values(&before, &after, d.strings()).unwrap_err();
                assert!(err.contains(expected), "{err}");
                refused += 1;
            }
        }
    }
    assert_eq!(owners, 5);
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({"files":docs.len(),"owners":owners,
        "noops":owners,"accepted_time_tuples":accepted,"refused_probes":refused,
        "hour":[0,23],"minute":[0,59],"second":[0,59],"value_checks_only":true}))?
    );
    Ok(())
}
