//! Owner and creator envelopes retained around a constrained movement replacement.
use super::*;
use crate::{bin_io::Writer, lrent::DynamicContext};

fn ancestors(hierarchy: &[(i32, i32)], count: usize, owner: usize) -> Result<Vec<usize>> {
    let mut parents = BTreeMap::new();
    for &(parent, child) in hierarchy {
        if (parent, child) == (-1, -1) {
            continue;
        }
        if parent < 0
            || child < 0
            || parent as usize >= count
            || child as usize >= count
            || parents.insert(child as usize, parent as usize).is_some()
        {
            return Err("invalid or duplicate owner hierarchy link".into());
        }
    }
    let mut seen = BTreeSet::new();
    let mut chain = Vec::new();
    let mut at = Some(owner);
    while let Some(i) = at {
        if !seen.insert(i) {
            return Err("cycle in owner ancestry".into());
        }
        chain.push(i);
        at = parents.get(&i).copied();
    }
    Ok(chain)
}

impl Index {
    /// Exact owning/ancestor envelopes and document hierarchy, excluding only the owner's
    /// sets (guarded separately). String indices require a separately retained pool prefix.
    pub(crate) fn owner_envelope_frame(&self, key: Key) -> Result<Vec<u8>> {
        let node = self.require(key)?;
        let document = self
            .documents
            .get(&document_key(&node.document)?)
            .ok_or("missing authored owner document")?;
        let mut w = Writer::default();
        w.u32(
            node.document
                .len()
                .try_into()
                .map_err(|_| "document path too long")?,
        );
        w.bytes(node.document.as_bytes());
        w.u32(node.entity.try_into().map_err(|_| "owner index overflow")?);
        match document.kind {
            DocumentKind::Layer => {
                let l = Lrent::read(&document.baseline).map_err(|e| e.to_string())?;
                let context = l.context().ok_or("missing owner context")?;
                // Retain context metadata/hierarchy without cloning every unrelated actor.
                let header = DynamicContext {
                    version: context.version,
                    enabled: context.enabled,
                    unknown: context.unknown,
                    context_box: context.context_box,
                    entities: Vec::new(),
                    hierarchy: context.hierarchy.clone(),
                };
                header.write(&mut w);
                for i in ancestors(&context.hierarchy, context.entities.len(), node.entity)? {
                    let mut e = context
                        .entities
                        .get(i)
                        .ok_or("missing owner ancestor")?
                        .clone();
                    if i == node.entity {
                        e.property_sets.clear();
                    }
                    e.write(&mut w);
                }
            }
            DocumentKind::Template => {
                let t = Tple::read(&document.baseline).map_err(|e| e.to_string())?;
                w.u32(
                    t.entities
                        .len()
                        .try_into()
                        .map_err(|_| "template size overflow")?,
                );
                for &(a, b) in &t.hierarchy {
                    w.i32(a);
                    w.i32(b);
                }
                for i in ancestors(&t.hierarchy, t.entities.len(), node.entity)? {
                    let mut e = t
                        .entities
                        .get(i)
                        .ok_or("missing template ancestor")?
                        .clone();
                    if i == node.entity {
                        e.sets.clear();
                    }
                    e.write(&mut w);
                }
            }
        }
        Ok(w.buf)
    }

    pub(crate) fn owner_template_binding(&self, key: Key) -> Result<Option<Key>> {
        let node = self.require(key)?;
        let document = self
            .documents
            .get(&document_key(&node.document)?)
            .ok_or("missing bound owner document")?;
        let id = match document.kind {
            DocumentKind::Layer => {
                let l = Lrent::read(&document.baseline).map_err(|e| e.to_string())?;
                let e = l.entities().get(node.entity).ok_or("missing bound owner")?;
                match &e.creator {
                    Creator::Proxy(p) => p.id,
                    Creator::Old { id, .. } => *id,
                }
            }
            DocumentKind::Template => {
                let t = Tple::read(&document.baseline).map_err(|e| e.to_string())?;
                t.entities
                    .get(node.entity)
                    .ok_or("missing bound template")?
                    .ref_template
            }
        };
        Ok(id.map(|id| Key {
            namespace: Namespace::Template,
            guid: id.guid,
        }))
    }
}
