//! Read-only census of Party class data payloads; observations do not define edit domains.
//! Native wire (Game.dll OnRead 0x950460 / OnWrite 0x9503a0): v1 u8 + u32 count + member proxies,
//! v2 nothing, v3 party name (string index) + IsLeader + proxy of the owner (GetEntity).
#[path = "census/mod.rs"]
mod census;
use census::Document;
use risen_formats::{
    archive::StrRef, property_sets::party, props::ClassData, strs::StrWalk, vfs::GameVfs,
};
use serde::Serialize;
use std::collections::BTreeMap;

const CLASS: &str = "gCParty_PS";
type Counts = BTreeMap<String, usize>;

#[derive(Default, Serialize)]
struct Survey {
    files: usize,
    sets: usize,
    class_versions: Counts,
    schema: Counts,
    string_sites: Counts,
    legacy_payloads: Counts,
    legacy_files: Counts,
    v3_names: Counts,
    v3_is_leader: Counts,
    v3_proxy: Counts,
    v3_owner: Counts,
    refusals: Counts,
    samples: BTreeMap<String, String>,
}
fn bump(counts: &mut Counts, key: impl Into<String>) {
    *counts.entry(key.into()).or_default() += 1;
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("party_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let mut survey = Survey {
        files: docs.len(),
        ..Survey::default()
    };
    for (path, d) in &docs {
        let strings = d.strings();
        let guids: Vec<[u8; 16]> = match d {
            Document::Layer(l) => l.entities().iter().map(|e| e.id.guid).collect(),
            Document::Template(t) => t.entities.iter().map(|e| e.id.guid).collect(),
        };
        for at in d
            .owners()
            .filter(|&at| d.classes(at).iter().any(|c| c == CLASS))
        {
            survey.sets += 1;
            let sample = format!("{path}#{at}");
            let object = d.object(at, CLASS);
            let body = object.body.as_ref().ok_or("empty Party set")?;
            let ClassData::Raw(raw) = &body.data else {
                return Err("non-raw Party payload".into());
            };
            let version = body.class_version;
            bump(
                &mut survey.class_versions,
                format!("{}/{version}", d.kind()),
            );
            match party::check_party_schema(&object, strings) {
                Ok(data) => {
                    bump(&mut survey.schema, format!("{:?}", data.layout));
                    let owner = match d {
                        Document::Layer(l) => l.entities()[at].id,
                        Document::Template(t) => t.entities[at].id,
                    };
                    if let Err(e) = party::check_owner_proxy(&data, &owner) {
                        bump(&mut survey.refusals, e);
                    }
                }
                Err(e) => bump(&mut survey.refusals, e),
            }
            // String sites the transfer walker sees (remapped when sets move between files).
            let mut sites = 0;
            let mut count = |_: &mut StrRef| sites += 1;
            let mut walker = StrWalk::new(strings, &mut count);
            walker.object(&mut object.clone());
            let unknown = walker.unknown.clone();
            bump(
                &mut survey.string_sites,
                format!("v{version} sites={sites} unknown={unknown:?}"),
            );
            let hex: String = raw.iter().map(|b| format!("{b:02x}")).collect();
            if version != 3 {
                bump(&mut survey.legacy_payloads, format!("v{version} {hex}"));
                bump(&mut survey.legacy_files, format!("v{version} {path}"));
                continue;
            }
            if raw.len() != 28 || raw[..2] != [3, 0] {
                bump(&mut survey.refusals, format!("v3 shape {hex}"));
                survey.samples.entry(hex).or_insert(sample);
                continue;
            }
            let Some(name) = strings.get(u16::from_le_bytes([raw[2], raw[3]]) as usize) else {
                bump(&mut survey.refusals, "name index out of range");
                continue;
            };
            bump(&mut survey.v3_names, format!("{name:?}"));
            bump(&mut survey.v3_is_leader, format!("{:02x}", raw[4]));
            bump(
                &mut survey.v3_proxy,
                format!(
                    "v{} present={} extra={}",
                    u16::from_le_bytes([raw[5], raw[6]]),
                    raw[7],
                    u32::from_le_bytes(raw[24..28].try_into().unwrap())
                ),
            );
            let guid: [u8; 16] = raw[8..24].try_into().unwrap();
            let owner = if guid == guids[at] {
                "owner"
            } else if guids.contains(&guid) {
                "other entity in document"
            } else {
                "outside document"
            };
            bump(&mut survey.v3_owner, owner);
            survey.samples.entry(owner.into()).or_insert(sample);
        }
    }
    let fresh = GameVfs::open(&game)?;
    for (path, d) in &docs {
        assert_eq!(
            fresh.read(fresh.find("data/common", path)?)?,
            d.bytes(),
            "input changed: {path}"
        );
    }
    println!("{}", serde_json::to_string_pretty(&survey)?);
    if survey.sets == 0 || !survey.refusals.is_empty() {
        return Err("missing Party sets or refusals; inspect the report".into());
    }
    Ok(())
}
