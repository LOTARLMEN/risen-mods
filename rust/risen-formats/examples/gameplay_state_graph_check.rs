//! Read-only gCStateGraph_PS operation census over the mounted corpus. No installation writes.
//! Every real owner gets a no-op replacement, a removal and a changed replacement (a stock donor
//! whose state names include the owner's), each compared byte for byte with the expected
//! document; stock sets outside the donor policy must be refused as donors. Up to LIMIT (second
//! argument, default 40) owners per kind without a graph, whose classes are all observed
//! StateGraph peers, get an addition that must change nothing but the set. The owner-script and
//! script-entity tables are checked against tools/check-gameplay-stategraph.py output (third
//! argument). notes/gameplay-stategraph-review.md; parallel runner: examples/census/mod.rs.
#[path = "census/mod.rs"]
mod census;
use census::{Check, Document, Merge, same_outside};
use risen_formats::{
    property_sets::{
        Donor, Edit, state_graph, state_graph_script_entities, state_graph_scripts,
    },
    references,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const CLASS: &str = "gCStateGraph_PS";
/// Donors tried per changed replacement or addition.
const DONORS: usize = 4;
/// Pool donors kept per distinct state-name set.
const PER_NAMES: usize = 2;
/// Classes next to a StateGraph in the mounted corpus (examples/state_graph_owner_survey).
const PEERS: &[&str] = &[
    "eCAnimation_PS",
    "eCBillboard_PS",
    "eCCollisionShape_PS",
    "eCDecal_PS",
    "eCIlluminated_PS",
    "eCMesh_PS",
    "eCMover_PS",
    "eCRigidBody_PS",
    "gCCollisionCircle_PS",
    "gCDoor_PS",
    "gCInteraction_PS",
    "gCInventory_PS",
    "gCLock_PS",
    "gCNavHelper_PS",
    "gCNavOffset_PS",
];

#[derive(Default, Serialize)]
struct Extra {
    /// Stock sets outside the donor policy, by reason.
    stock_donor_policy: BTreeMap<String, usize>,
    /// Stock sets outside the donor policy refused as replacements of other owners.
    stock_donors_refused: usize,
}
impl Merge for Extra {
    fn absorb(&mut self, other: Self) {
        self.stock_donor_policy.absorb(other.stock_donor_policy);
        self.stock_donors_refused += other.stock_donors_refused;
    }
}

/// (state names, donor, plays animations).
type Pool = Vec<(BTreeSet<String>, Donor, bool)>;

fn names(document: &Document, at: usize) -> Result<BTreeSet<String>, String> {
    let data = state_graph::check_state_graph_schema(&document.object(at, CLASS), document.strings())?;
    Ok(data.states.into_iter().map(|s| s.name).collect())
}

/// No-op, removal, policy-outside donors and a changed replacement for every real owner.
fn owners(
    vfs: &mut GameVfs,
    refs: &references::Index,
    path: &str,
    original: &Document,
    pool: &Pool,
    outside: &[Donor],
) -> Result<Check<Extra>, String> {
    let mut check = Check::<Extra>::default();
    let before = original.bytes();
    let kind = original.kind();
    let project = Some((refs, path));
    for at in original.owners() {
        if !original.classes(at).iter().any(|c| c == CLASS) {
            continue;
        }
        let sample = format!("{path}#{at}");
        *check.owners.entry(format!("{kind}/{CLASS}")).or_default() += 1;
        let d = original.donor(at, CLASS)?;
        let result = original
            .plan(at, &[Edit::Replace(d)], vfs, project)
            .and_then(|p| {
                (p.after_bytes() == before.as_slice())
                    .then_some(())
                    .ok_or("no-op replacement changed bytes".into())
            });
        check.record(format!("{kind}/{CLASS}/noop"), result, &sample);

        let result = original
            .plan(at, &[Edit::Remove(CLASS.into())], vfs, project)
            .and_then(|p| {
                assert!(p.report().bounds.is_none());
                assert!(p.report().removed_state_graph);
                (p.after_bytes() == original.without(at, CLASS).bytes())
                    .then_some(())
                    .ok_or("removal changed more than the set".into())
            });
        check.record(format!("{kind}/{CLASS}/remove"), result, &sample);

        for donor in outside {
            original
                .plan(at, &[Edit::Replace(donor.clone())], vfs, project)
                .map(|_| ())
                .expect_err("StateGraph donor outside the policy accepted");
            check.extra.stock_donors_refused += 1;
        }
        let own = names(original, at)?;
        let mut result = Err("no stock donor carries every state name".to_owned());
        for (_, donor, _) in pool.iter().filter(|(n, _, _)| n.is_superset(&own)).take(DONORS) {
            match original.plan(at, &[Edit::Replace(donor.clone())], vfs, project) {
                Ok(p) if p.after_bytes() != before.as_slice() => {
                    assert!(p.report().bounds.is_none());
                    let changed = original.applied(p)?;
                    result = same_outside(original, &changed, at, CLASS)
                        .then_some(())
                        .ok_or("replacement changed more than the set".into());
                    break;
                }
                Ok(_) => {}
                Err(e) => result = Err(e),
            }
        }
        check.record(format!("{kind}/{CLASS}/replace"), result, &sample);
    }
    assert_eq!(original.bytes(), before);
    Ok(check)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let usage = "gameplay_state_graph_check GAME [LIMIT] [CONSUMERS_JSON]";
    let game = std::env::args().nth(1).ok_or(usage)?;
    let limit: usize = std::env::args().nth(2).map_or(Ok(40), |a| a.parse())?;
    if let Some(path) = std::env::args().nth(3) {
        // The owner-script table is exactly the native literals of each listed script, and the
        // script-entity names are among the names the consumers look up.
        let consumers: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path)?)?;
        for (script, needed) in state_graph_scripts() {
            let mut native = BTreeSet::new();
            for list in consumers["script_game_consumers"][script]
                .as_object()
                .ok_or(format!("{script}: not a native consumer"))?
                .values()
            {
                native.extend(list.as_array().unwrap().iter().map(|n| n.as_str().unwrap()));
            }
            native.remove("");
            assert_eq!(native, needed.iter().copied().collect(), "{script}");
        }
        let looked_up: BTreeSet<_> = consumers["entity_names"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_str().unwrap())
            .collect();
        for name in state_graph_script_entities() {
            assert!(looked_up.contains(name), "{name}");
        }
    }
    let started = std::time::Instant::now();
    let mut vfs = GameVfs::open(&game)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let documents = census::documents(&vfs)?;
    let mut check = Check::<Extra> {
        files: documents.len(),
        ..Default::default()
    };
    let mut outside = Vec::new();
    let mut pool: Pool = Vec::new();
    let mut seen: BTreeMap<BTreeSet<String>, Vec<&str>> = BTreeMap::new();
    for (path, document) in &documents {
        for at in document.owners() {
            if !document.classes(at).iter().any(|c| c == CLASS) {
                continue;
            }
            let object = document.object(at, CLASS);
            let data = match state_graph::validate_state_graph_donor(&object, document.strings()) {
                Ok(data) => data,
                Err(e) => {
                    *check.extra.stock_donor_policy.entry(e).or_default() += 1;
                    if outside.len() < 8 {
                        outside.push(document.donor(at, CLASS)?);
                    }
                    continue;
                }
            };
            let own = names(document, at)?;
            let paths = seen.entry(own.clone()).or_default();
            if paths.len() < PER_NAMES && !paths.contains(&path.as_str()) {
                paths.push(path);
                pool.push((own, document.donor(at, CLASS)?, data.plays_animations()));
            }
        }
    }
    assert!(!outside.is_empty(), "stock StateGraph sets outside the donor policy");
    for part in census::parallel(&game, &documents, |vfs, path, original| {
        owners(vfs, &refs, path, original, &pool, &outside)
    })? {
        check.merge(part);
    }
    eprintln!("owners done in {:?}", started.elapsed());
    // Additions stop after LIMIT successes per kind, so they run sequentially in document order.
    for (path, original) in &documents {
        let kind = original.kind();
        let project = Some((&refs, path.as_str()));
        for at in original.owners() {
            let classes = original.classes(at);
            let key = format!("{kind}/{CLASS}/add");
            // Only owners the policy can accept: the save envelope, observed peers, and an
            // Interaction or Billboard like the stock owners (plain meshes would only refuse).
            let envelope = match original {
                Document::Layer(l) => l.entities()[at].save_game_relevant == Some(1),
                Document::Template(t) => {
                    let f = &t.entities[at].flags;
                    f.len() >= 8 && f[1] == 1 && f[3] == 1 && f[4] == 1
                }
            };
            if !envelope
                || !classes
                    .iter()
                    .any(|c| c == "gCInteraction_PS" || c == "eCBillboard_PS")
                || classes.iter().any(|c| c == CLASS || !PEERS.contains(&c.as_str()))
                || check.count(&key) >= limit
            {
                continue;
            }
            // PlayAni drives eCMover_PS: owners without one get donors without animations.
            let mover = classes.iter().any(|c| c == "eCMover_PS");
            let candidates: Vec<_> = pool.iter().filter(|(_, _, animated)| mover || !animated).collect();
            let start = check.count(&key);
            let mut result = Err("no donor tried".to_owned());
            for i in 0..DONORS {
                let donor = candidates[(start * DONORS + i) % candidates.len()].1.clone();
                match original.plan(at, &[Edit::Add(donor)], &mut vfs, project) {
                    Ok(p) => {
                        assert!(p.report().bounds.is_none());
                        let changed = original.applied(p)?;
                        result = (same_outside(original, &changed, at, CLASS)
                            && changed.classes(at).iter().any(|c| c == CLASS))
                        .then_some(())
                        .ok_or("addition changed more than the set".into());
                        break;
                    }
                    Err(e) => result = Err(e),
                }
            }
            check.record(key, result, &format!("{path}#{at}"));
        }
    }
    eprintln!("additions done in {:?}", started.elapsed());
    println!("{}", serde_json::to_string_pretty(&check)?);
    Ok(())
}
