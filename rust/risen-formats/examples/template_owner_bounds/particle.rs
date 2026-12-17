use std::{collections::BTreeMap, error::Error, path::Path};

use risen_formats::{
    bounds::{
        hierarchy::preview_world_node_update,
        particle::{ParticleBoundarySample, ParticleBoundarySpace, preview_particle_boundary},
    },
    lrent::EMPTY_BOX,
};
use serde::{Deserialize, Serialize};

pub(super) const FIXTURES: [(&str, &str); 2] = [
    ("independent", "VFX_EMT_AFire_Test01"),
    ("relative", "VFX_EMT_AFire_Test01b"),
];
pub(super) const MASTER_FIXTURE: &str = "VFX_EMT_Titan_Appear_02";
pub(super) const MASTER_CREATOR: &str = "{3D1A6F2D-48A0-40C8-9EBD-EFA60AD3C63B}";

#[derive(Deserialize)]
struct Capture {
    ok: bool,
    reset: bool,
    coordinates: usize,
    entry_count: usize,
    accepted: usize,
    callback: [u32; 6],
    before: [u32; 6],
    local: [u32; 6],
    world_node: [u32; 6],
    world_tree: [u32; 6],
    matrix: [u32; 16],
    inverse: Option<[u32; 16]>,
    records: Vec<[u32; 14]>,
}

#[derive(Serialize)]
struct Observation {
    records: usize,
    accepted: usize,
    reset: bool,
    local_before_refresh_matches: bool,
}

fn verify_capture(
    capture: Capture,
    coordinates: usize,
    reset: bool,
) -> Result<Observation, Box<dyn Error>> {
    assert!(capture.ok);
    assert_eq!(capture.coordinates, coordinates);
    assert_eq!(capture.reset, reset);
    if reset {
        assert!(capture.records.is_empty());
        assert_eq!(capture.callback, [0; 6]);
    } else {
        assert_eq!(capture.entry_count, capture.records.len());
        assert!(capture.accepted > 0);
    }
    let records: Vec<_> = capture
        .records
        .iter()
        .map(|words| {
            let [x, y, z, dx, dy, dz, sx, sy, sz, age, limit, a, b, _] = words.map(f32::from_bits);
            ParticleBoundarySample {
                position: [x, y, z],
                extent: [dx, dy, dz],
                secondary: [sx, sy, sz],
                times: [age, limit],
                positive_fields: [a, b],
                flags: words[13],
            }
        })
        .collect();
    let space = match (coordinates == 0 && !reset, capture.inverse) {
        (true, Some(inverse)) => ParticleBoundarySpace::World {
            world_to_owner: inverse.map(f32::from_bits),
        },
        (false, None) => ParticleBoundarySpace::Owner,
        _ => return Err("unexpected inverse owner matrix in particle capture".into()),
    };
    let preview = preview_particle_boundary(&records, space)?;
    assert_eq!(
        preview.accepted, capture.accepted,
        "accepted particle count"
    );
    assert_eq!(
        preview.local_box.map(f32::to_bits),
        capture.callback,
        "particle callback"
    );
    assert_eq!(capture.local, capture.callback, "refreshed local box");
    let world = preview_world_node_update(
        preview.local_box,
        &capture.matrix.map(f32::from_bits),
        EMPTY_BOX,
        false,
    )?;
    assert_eq!(
        world.world_box.map(f32::to_bits),
        capture.world_node,
        "world node box"
    );
    assert_eq!(
        capture.world_node, capture.world_tree,
        "leaf world tree box"
    );
    Ok(Observation {
        records: records.len(),
        accepted: preview.accepted,
        reset,
        local_before_refresh_matches: capture.before == capture.local,
    })
}

pub(super) fn verify(run: &Path) -> Result<serde_json::Value, Box<dyn Error>> {
    let mut fixtures = BTreeMap::new();
    for (coordinates, &(name, _)) in FIXTURES.iter().enumerate() {
        let mut observations = Vec::new();
        for suffix in ["0", "1", "2", "reset"] {
            let path = run.join(format!("{name}-{suffix}.json"));
            let capture = super::read_capture(&path)?;
            observations.push(verify_capture(capture, coordinates, suffix == "reset")?);
        }
        fixtures.insert(name, observations);
    }
    Ok(serde_json::to_value(fixtures)?)
}

#[derive(Deserialize)]
struct MasterState {
    ok: bool,
    members: usize,
    master: Option<String>,
}

#[derive(Deserialize)]
struct MasterCapture {
    #[serde(flatten)]
    state: MasterState,
    master_local: [u32; 6],
    master_records: usize,
    master_accepted: usize,
    master_enabled: bool,
    callback: [u32; 6],
    local: [u32; 6],
    world_node: [u32; 6],
    world_tree: [u32; 6],
    matrix: [u32; 16],
    instance_records: usize,
    marker_restored: Option<bool>,
}

pub(super) fn verify_master(run: &Path) -> Result<serde_json::Value, Box<dyn Error>> {
    let registration: MasterState = super::read_capture(&run.join("first-registration.json"))?;
    let master: MasterState = super::read_capture(&run.join("first-master.json"))?;
    assert!(registration.ok);
    assert_eq!(registration.members, 1);
    assert!(master.master.is_some(), "first instance acquired a master");
    if registration.master.is_some() {
        assert_eq!(registration.master, master.master);
    }
    for (name, members) in [
        ("initial", 0),
        ("shared", 2),
        ("remaining", 1),
        ("final", 0),
    ] {
        let status: MasterState = super::read_capture(&run.join(format!("{name}.json")))?;
        assert!(status.ok, "{name}");
        assert_eq!(status.members, members, "{name}");
        let expected = if members == 0 {
            None
        } else {
            master.master.as_deref()
        };
        assert_eq!(status.master.as_deref(), expected, "{name}");
    }
    assert!(master.ok);
    assert_eq!(master.members, 1);
    let owner_before: serde_json::Value = super::read_capture(&run.join("master-owner.json"))?;
    assert_eq!(owner_before["present"], true);
    assert_eq!(owner_before["kill_flag"], false);
    assert_eq!(owner_before["kill_queued"], false);
    let owner_after: serde_json::Value =
        super::read_capture(&run.join("removed-master-final.json"))?;
    assert_eq!(owner_after["ok"], true);
    if owner_after["present"] == true {
        assert_eq!(owner_after["kill_flag"], true);
        assert_eq!(owner_after["kill_queued"], false);
    } else {
        assert_eq!(owner_after["present"], false);
    }
    let mut observations = BTreeMap::new();
    for (name, members, marker) in [
        ("first-master", 1, false),
        ("paired-first", 2, false),
        ("paired-second", 2, false),
        ("settled", 2, false),
        ("marker-first", 2, true),
        ("marker-second", 2, true),
        ("remaining-box", 1, false),
    ] {
        let capture: MasterCapture = super::read_capture(&run.join(format!("{name}.json")))?;
        assert!(capture.state.ok, "{name}");
        assert_eq!(capture.state.master, master.master, "{name}");
        assert_eq!(capture.state.members, members, "{name}");
        assert!(capture.master_accepted <= capture.master_records, "{name}");
        assert_eq!(capture.instance_records, 0, "{name}");
        assert_eq!(capture.callback, capture.master_local, "{name} delegation");
        assert_eq!(capture.local, capture.callback, "{name} local box");
        let world = preview_world_node_update(
            capture.local.map(f32::from_bits),
            &capture.matrix.map(f32::from_bits),
            EMPTY_BOX,
            false,
        )?;
        assert_eq!(
            world.world_box.map(f32::to_bits),
            capture.world_node,
            "{name} world node"
        );
        assert_eq!(capture.world_tree, capture.world_node, "{name} leaf tree");
        if marker {
            let sample = [-96., -21., -73., 45., 88., 120.].map(f32::to_bits);
            assert_eq!(capture.master_local, sample, "{name} marker");
            assert_eq!(capture.marker_restored, Some(true), "{name} restoration");
        }
        if name == "settled" {
            assert!(
                capture.master_accepted > 0,
                "expected live master particles"
            );
            assert_ne!(capture.master_local, [0; 6], "expected live master bounds");
        }
        observations.insert(
            name,
            serde_json::json!({
                "marker": marker,
                "master_enabled": capture.master_enabled,
                "master_records": capture.master_records,
                "master_accepted": capture.master_accepted,
                "instance_records": capture.instance_records,
                "world_node": capture.world_node,
            }),
        );
    }
    assert_ne!(
        observations["marker-first"]["world_node"],
        observations["marker-second"]["world_node"]
    );
    Ok(serde_json::json!({
        "members": [0, 1, 2, 1, 0],
        "master_at_first_registration_sample": registration.master.is_some(),
        "owner_after_registry_removal": owner_after,
        "box_matches": 4 * observations.len(),
        "captures": observations,
    }))
}
