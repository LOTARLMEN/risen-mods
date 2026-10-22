//! OpenSpec 3.3: which entities the copy walker refuses, by reason, and whether the transfer walker
//! carries them. Every newly accepted subtree is transferred in memory into another mounted layer
//! (different string table); its string-resolved bytes must equal the source, the destination must
//! round-trip and copies (`check_movable`) must still refuse. Writes nothing.
use risen_formats::{
    archive::StrRef,
    lrent::{DynamicEntity, Lrent},
    strs::{resolved_transfer_entity, StrWalk},
    vfs::GameVfs,
};
use std::collections::{BTreeMap, BTreeSet};

fn walk(strings: &[String], e: &DynamicEntity, transfer: bool) -> BTreeSet<String> {
    let mut e = e.clone();
    let mut f = |_: &mut StrRef| {};
    let mut w = if transfer { StrWalk::for_transfer(strings, &mut f) } else { StrWalk::new(strings, &mut f) };
    w.entity(&mut e);
    w.unknown.iter().map(|u| u.to_string()).collect()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("transfer_profile_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let mut layers = Vec::new();
    for file in vfs.files("data/common/projects", ".lrent") {
        layers.push((file.path.clone(), Lrent::read(&vfs.read(file)?)?));
    }
    let (mut total, mut copy_refused, mut transfer_refused) = (0usize, 0usize, 0usize);
    let mut reasons: BTreeMap<(&str, String), (usize, BTreeSet<String>, String)> = BTreeMap::new();
    let (mut moved, mut failures) = (0usize, Vec::new());
    for (n, (path, layer)) in layers.iter().enumerate() {
        let strings = layer.strings();
        let Some(context) = layer.context() else { continue };
        for (i, entity) in layer.entities().iter().enumerate().skip(1) {
            total += 1;
            let copy = walk(strings, entity, false);
            let transfer = walk(strings, entity, true);
            copy_refused += !copy.is_empty() as usize;
            transfer_refused += !transfer.is_empty() as usize;
            for (kind, set) in [("copy", &copy), ("transfer", &transfer)] {
                for reason in set {
                    let slot = reasons.entry((kind, reason.clone())).or_insert_with(|| {
                        (0, BTreeSet::new(), format!("{path}#{i} {}", strings[entity.name.0 as usize]))
                    });
                    slot.0 += 1;
                    slot.1.insert(path.clone());
                }
            }
            // Transfer each newly accepted subtree root once (its parent chain stays in place).
            if copy.is_empty() || !transfer.is_empty() {
                continue;
            }
            if context.subtree(i).iter().any(|&j| !walk(strings, &context.entities[j], true).is_empty()) {
                continue;
            }
            let (dest_path, dest) = &layers[(n + 1) % layers.len()];
            let (mut from, mut to) = (layer.clone(), dest.clone());
            let result = from.transfer_subtree(i, &mut to, 0).map_err(|e| e.to_string()).and_then(|at| {
                let reread = Lrent::read(&to.write()).map_err(|e| e.to_string())?;
                if reread.write() != to.write() {
                    return Err("destination does not round-trip".into());
                }
                for (k, &j) in context.subtree(i).iter().enumerate() {
                    let mut moved = reread.entities()[at + k].clone();
                    moved.local_matrix = context.entities[j].local_matrix;
                    let (a, b) = (resolved_transfer_entity(strings, &context.entities[j]), resolved_transfer_entity(reread.strings(), &moved));
                    if a != b || !a.2.is_empty() {
                        return Err(format!("resolved entity {k} differs"));
                    }
                }
                if dest.strings().len() > 1 && layer.check_movable(i).is_ok() {
                    return Err("copy walker accepts the level class".into());
                }
                Ok(())
            });
            match result {
                Ok(()) => moved += 1,
                Err(why) => failures.push(format!("{path}#{i} -> {dest_path}: {why}")),
            }
        }
    }
    println!("entities {total}; copy walker refuses {copy_refused}, transfer walker refuses {transfer_refused}");
    for ((kind, reason), (n, layers, sample)) in &reasons {
        println!("{kind:8} {n:6} entities {:4} layers | {reason} | e.g. {sample}", layers.len());
    }
    println!("in-memory transfers of newly accepted entities: {moved} ok, {} failed", failures.len());
    for f in &failures {
        println!("FAIL {f}");
    }
    if failures.is_empty() { Ok(()) } else { Err("transfer check failed".into()) }
}
