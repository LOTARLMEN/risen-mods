//! Read the mounted quest actors and destinations that name Hlp_Story owners.
use super::Result;
use risen_formats::{
    archive::Archive,
    bin_io::{Reader, Writer},
    props::{Properties, Property, PropertyObject},
    value::Value,
    vfs::GameVfs,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Serialize)]
pub(super) struct Report {
    sha256: String,
    quests: usize,
    actors: usize,
    story_actors: BTreeMap<String, Vec<Actor>>,
    story_destinations: BTreeMap<String, String>,
}

#[derive(Serialize)]
struct Actor {
    index: usize,
    name: String,
    role: u32,
}

pub(super) fn inspect(vfs: &GameVfs, story_names: &BTreeSet<&str>) -> Result<Report> {
    let entry = vfs.find("data/compiled/library", "compiled_quests.bin")?;
    let bytes = vfs.read(entry)?;
    let archive = Archive::read(&bytes)?;
    let mut reader = Reader::new(&archive.body);
    if reader.bytes(5)? != b"V001\x01" {
        return Err("unreviewed compiled quest document archive".into());
    }
    let count = reader.u32()? as usize;
    if count > reader.remaining() / 10 {
        return Err("compiled quest count exceeds the document index".into());
    }
    let mut names = Vec::with_capacity(count);
    let mut unique = BTreeSet::new();
    for _ in 0..count {
        reader.bytes(8)?;
        let index = reader.u16()?;
        let name = archive
            .strings
            .get(usize::from(index))
            .and_then(|s| s.strip_suffix(".xqst"))
            .ok_or("invalid compiled quest document name")?;
        if name.is_empty() || !unique.insert(name) {
            return Err(format!("empty or repeated compiled quest name {name:?}").into());
        }
        names.push(name);
    }

    let mut report = Report {
        sha256: format!("{:x}", Sha256::digest(&bytes)),
        quests: count,
        ..Report::default()
    };
    let mut encoded = Writer::default();
    encoded.bytes(&archive.body[..reader.pos()]);
    for name in names {
        let object = PropertyObject::read(&mut reader, &archive.strings)?;
        if object.class(&archive.strings) != "gCQuest" {
            return Err(format!("{name}: expected a gCQuest document").into());
        }
        let body = object.body.as_ref().ok_or("empty gCQuest document")?;
        let actors = body
            .props
            .get(&archive.strings, "Actors")
            .ok_or("gCQuest Actors field is absent")?;
        let actors = read_actors(actors, &archive.strings)?;
        report.actors += actors.len();
        let matched: Vec<_> = actors
            .into_iter()
            .filter(|actor| story_names.contains(actor.name.as_str()))
            .collect();
        if !matched.is_empty() {
            report.story_actors.insert(name.to_owned(), matched);
        }
        let Value::String(destination) = object.typed(&archive.strings, "DestinationEntity")?
        else {
            return Err(format!("{name}: unexpected quest destination field").into());
        };
        if story_names.contains(destination.as_str()) {
            report
                .story_destinations
                .insert(name.to_owned(), destination);
        }
        object.write(&mut encoded);
    }
    if reader.remaining() != 0 || encoded.buf != archive.body || archive.write() != bytes {
        return Err("compiled quest archive does not round-trip exactly".into());
    }
    Ok(report)
}

fn read_actors(property: &Property, strings: &[String]) -> Result<Vec<Actor>> {
    if strings.get(usize::from(property.ty.0)).map(String::as_str)
        != Some("bTObjArray<class gCQuestActor>")
        || property.version != 30
    {
        return Err("unreviewed quest Actors property type or version".into());
    }
    let mut reader = Reader::new(&property.value);
    if reader.u8()? != 1 {
        return Err("unreviewed quest actor array marker".into());
    }
    let count = reader.u32()? as usize;
    if count > reader.remaining() / 6 {
        return Err("quest actor count exceeds its property frame".into());
    }
    let mut actors = Vec::with_capacity(count);
    for index in 0..count {
        if reader.u16()? != 201 {
            return Err("unreviewed quest actor version".into());
        }
        let size = reader.u32()? as usize;
        let mut entry = Reader::new(reader.bytes(size)?);
        let props = Properties::read(&mut entry)?;
        if props.version != 201
            || props.list.len() != 2
            || entry.u16()? != 201
            || entry.remaining() != 0
        {
            return Err("unreviewed quest actor frame".into());
        }
        let actor = props
            .get(strings, "Actor")
            .ok_or("quest actor name is absent")?;
        let role = props
            .get(strings, "ActorType")
            .ok_or("quest actor role is absent")?;
        let Value::StringProxy(name) = actor.typed(strings)? else {
            return Err("quest actor name is not an entity string proxy".into());
        };
        let Value::Enum {
            name: enumeration,
            value: role,
        } = role.typed(strings)?
        else {
            return Err("quest actor role is not an enum".into());
        };
        if enumeration != "gEQuestActor" {
            return Err("unreviewed quest actor role enum".into());
        }
        actors.push(Actor {
            index,
            name: name.unwrap_or_default(),
            role,
        });
    }
    if reader.remaining() != 0 {
        return Err("trailing bytes in quest actor array".into());
    }
    Ok(actors)
}
