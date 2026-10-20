//! Name edits preserve the original table; only reviewed entity-name sites may change.
use super::Lrent;
use crate::{
    archive::StrRef,
    props::{ClassData, PropertyObject},
    strs::{self, SiteKind},
};
type Result<T> = std::result::Result<T, String>;

fn validate(name: &str) -> Result<()> {
    if name.trim().is_empty()
        || name.chars().count() > u16::MAX as usize
        || name.chars().any(|c| c as u32 > 255 || c.is_control())
    {
        return Err("entity name must be nonempty printable Latin-1, at most 65535 bytes".into());
    }
    Ok(())
}

fn intern(strings: &mut Vec<String>, name: &str) -> Result<StrRef> {
    if let Some(i) = strings.iter().position(|s| s == name) {
        return u16::try_from(i)
            .map(StrRef)
            .map_err(|_| "entity-name string index overflow".into());
    }
    let index = u16::try_from(strings.len()).map_err(|_| "entity-name string table is full")?;
    strings.push(name.to_owned());
    Ok(StrRef(index))
}

impl Lrent {
    /// Edit one non-root name in memory, preserving all previous string slots and payloads.
    /// For project dependencies and saving use registry::Index::rename_entity.
    pub fn set_entity_name(&mut self, entity: usize, name: &str) -> Result<()> {
        validate(name)?;
        let current = self
            .entities()
            .get(entity)
            .ok_or("entity index out of range")?;
        if entity == 0 {
            return Err("cannot rename the layer root".into());
        }
        let old = self
            .strings()
            .get(current.name.0 as usize)
            .ok_or("invalid entity-name index")?;
        if old == name {
            return Ok(());
        }
        let slot = intern(&mut self.archive.strings, name)?;
        self.context_mut().unwrap().entities[entity].name = slot;
        Ok(())
    }
}

struct Rewrite<'a> {
    original: &'a [String],
    strings: &'a mut Vec<String>,
    old: &'a str,
    new: &'a str,
    count: usize,
}
impl Rewrite<'_> {
    fn sites(&mut self, data: &mut [u8], sites: Vec<strs::LayoutSite>) -> Result<()> {
        for site in sites.into_iter().filter(|s| s.kind == SiteKind::EntityName) {
            let value = &mut data[site.offset..site.offset + 2];
            let index = u16::from_le_bytes(value.try_into().unwrap());
            if self
                .original
                .get(index as usize)
                .is_some_and(|s| s == self.old)
            {
                value.copy_from_slice(&intern(self.strings, self.new)?.0.to_le_bytes());
                self.count += 1;
            }
        }
        Ok(())
    }
    fn object(&mut self, object: &mut PropertyObject) -> Result<()> {
        let class = object.class(self.original).to_owned();
        let Some(body) = &mut object.body else {
            return Ok(());
        };
        for prop in &mut body.props.list {
            let Some(ty) = self.original.get(prop.ty.0 as usize) else {
                continue;
            };
            let mut sites = vec![];
            // Unknown layouts stay exact; final reference coverage must reject the save.
            if strs::whole_value_sites(self.original, ty, &prop.value, &mut sites).is_ok() {
                self.sites(&mut prop.value, sites)?;
            }
        }
        match &mut body.data {
            ClassData::Raw(data) => {
                if let Ok(sites) =
                    strs::class_reference_layout(self.original, &class, &body.props, data)
                {
                    self.sites(data, sites)?;
                }
            }
            ClassData::DynamicLayer(layer) => self.object(&mut layer.context)?,
            ClassData::DynamicContext(context) => {
                for entity in &mut context.entities {
                    for set in &mut entity.property_sets {
                        self.object(&mut set.object)?;
                    }
                }
            }
            ClassData::Sector(_) | ClassData::World(_) => (),
        }
        Ok(())
    }
}

pub(crate) fn rewrite_references(layer: &mut Lrent, old: &str, new: &str) -> Result<usize> {
    validate(new)?;
    // Empty strings are not name dependencies. Naming an unnamed entity must not bind them.
    if old.is_empty() || old == new {
        return Ok(0);
    }
    let original = layer.archive.strings.clone();
    let mut edit = Rewrite {
        original: &original,
        strings: &mut layer.archive.strings,
        old,
        new,
        count: 0,
    };
    edit.object(&mut layer.root)?;
    Ok(edit.count)
}

/// Only property-set dependencies, never the template entities' own names.
pub(crate) fn rewrite_template_references(
    template: &mut crate::tple::Tple,
    old: &str,
    new: &str,
) -> Result<usize> {
    validate(new)?;
    if old.is_empty() || old == new {
        return Ok(0);
    }
    let original = template.archive.strings.clone();
    let mut edit = Rewrite {
        original: &original,
        strings: &mut template.archive.strings,
        old,
        new,
        count: 0,
    };
    for entity in &mut template.entities {
        for set in &mut entity.sets {
            edit.object(&mut set.object)?;
        }
    }
    Ok(edit.count)
}
