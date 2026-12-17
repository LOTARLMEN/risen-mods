//! Serialized creator/ref_template chains; never a simulation of native PatchEntity.
use super::*;

#[derive(Debug, Clone, Serialize)]
pub struct TemplateChainLink {
    pub source: Node,
    /// Always the template namespace, even if a world entity has the same GUID.
    pub target: Key,
    /// Raw bCPropertyID metadata; not part of GUID identity and never normalized.
    pub extra: u32,
}

#[derive(Debug, Clone, Serialize)]
pub enum TemplateChainEnd {
    NoCreator,
    Direct(Node),
    Missing(Key),
    Ambiguous { target: Key, candidates: Vec<Node> },
    Cycle(Key),
}

#[derive(Debug, Clone, Serialize)]
pub struct TemplateChain {
    pub owner: Node,
    /// Includes the unresolved or cycle-closing edge, in traversal order.
    pub links: Vec<TemplateChainLink>,
    pub end: TemplateChainEnd,
}

impl Index {
    /// Follow the selected owner's serialized creator (for a layer) or ref_template
    /// (for a template), then only template references. Source identity must be unique;
    /// missing/ambiguous/cyclic targets are explicit terminal observations. Iterative
    /// traversal uses only this immutable snapshot and preserves all edge metadata.
    ///
    /// A direct end does not prove native load/patch success, class overlay order,
    /// creator assignment, geometry adaptation, live state or edit eligibility.
    pub fn authored_template_chain(&self, owner: Key) -> Result<TemplateChain> {
        let mut node = self.require(owner)?.clone();
        let owner = node.clone();
        let mut links = Vec::new();
        let mut seen = BTreeSet::from([node.key]);
        let end = loop {
            let Some(id) = self.owner_template_id(node.key)? else {
                break if node.key.namespace == Namespace::Template {
                    TemplateChainEnd::Direct(node)
                } else { TemplateChainEnd::NoCreator };
            };
            let target = Key { namespace: Namespace::Template, guid: id.guid };
            links.push(TemplateChainLink { source: node, target, extra: id.extra });
            match self.resolve(target) {
                Resolution::Missing => break TemplateChainEnd::Missing(target),
                Resolution::Ambiguous(candidates) => break TemplateChainEnd::Ambiguous {
                    target, candidates: candidates.to_vec(),
                },
                Resolution::Unique(next) => {
                    if !seen.insert(next.key) { break TemplateChainEnd::Cycle(next.key); }
                    node = next.clone();
                }
            }
        };
        Ok(TemplateChain { owner, links, end })
    }
}
