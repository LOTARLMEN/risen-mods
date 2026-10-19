//! Enum domains backed by named reference definitions and the shipped Rev.2045 corpus.
//! Observed unknown numbers are diagnostics, never extra selectable members.
use crate::value::EnumDomain;
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Debug, Deserialize)]
pub struct EnumMember {
    pub name: String,
    pub value: u32,
    /// Count markers remain available for inspection, but cannot be chosen as new values.
    pub selectable: bool,
}

#[derive(Debug, Deserialize)]
pub struct ObservedValue {
    pub value: u32,
    pub count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnumStatus {
    Known,
    Sentinel,
    UnknownValue { value: u32 },
    UnknownBits { bits: u32 },
}

#[derive(Debug, Deserialize)]
#[serde(from = "SchemaData")]
pub struct EnumSchema {
    name: String,
    mask: Option<u32>,
    members: Vec<EnumMember>,
    observed: Vec<ObservedValue>,
    values: Vec<u32>,
}

#[derive(Deserialize)]
struct SchemaData {
    name: String,
    mask: Option<u32>,
    members: Vec<EnumMember>,
    observed: Vec<ObservedValue>,
}

impl From<SchemaData> for EnumSchema {
    fn from(data: SchemaData) -> Self {
        let mut values: Vec<_> = data
            .members
            .iter()
            .filter(|m| m.selectable)
            .map(|m| m.value)
            .collect();
        values.sort_unstable();
        values.dedup();
        Self {
            name: data.name,
            mask: data.mask,
            members: data.members,
            observed: data.observed,
            values,
        }
    }
}

impl EnumSchema {
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn members(&self) -> &[EnumMember] {
        &self.members
    }
    pub fn observed(&self) -> &[ObservedValue] {
        &self.observed
    }
    pub fn mask(&self) -> Option<u32> {
        self.mask
    }

    pub fn domain(&self) -> EnumDomain<'_> {
        match self.mask {
            Some(mask) => EnumDomain::Flags {
                name: &self.name,
                mask,
            },
            None => EnumDomain::Values {
                name: &self.name,
                values: &self.values,
            },
        }
    }

    /// Source unknowns may be retained unchanged. Changing them still needs a known target/domain.
    pub fn permits(&self, old: u32, new: u32) -> bool {
        old == new || self.domain().accepts(&self.name, old, new)
    }

    pub fn status(&self, value: u32) -> EnumStatus {
        if let Some(mask) = self.mask {
            let unknown = value & !mask;
            return if unknown == 0 {
                EnumStatus::Known
            } else {
                EnumStatus::UnknownBits { bits: unknown }
            };
        }
        if self.values.binary_search(&value).is_ok() {
            return EnumStatus::Known;
        }
        if self
            .members
            .iter()
            .any(|m| m.value == value && !m.selectable)
        {
            return EnumStatus::Sentinel;
        }
        EnumStatus::UnknownValue { value }
    }

    /// Exact, fully qualified reference label; no heuristic short-name or cross-enum aliases.
    pub fn value_by_name(&self, name: &str) -> Option<u32> {
        self.members
            .iter()
            .find(|m| m.selectable && m.name == name)
            .map(|m| m.value)
    }

    pub fn names_for_value(&self, value: u32) -> impl Iterator<Item = &str> {
        self.members
            .iter()
            .filter(move |m| m.value == value)
            .map(|m| m.name.as_str())
    }
}

#[derive(Debug, Deserialize)]
pub struct UnresolvedEnum {
    pub name: String,
    pub observed: Vec<ObservedValue>,
}

#[derive(Debug, Deserialize)]
pub struct Provenance {
    pub reference: String,
    pub reference_sha256: String,
    pub game: String,
    pub corpus_files: usize,
}

#[derive(Deserialize)]
struct Catalog {
    version: u32,
    provenance: Provenance,
    schemas: Vec<EnumSchema>,
    unresolved: Vec<UnresolvedEnum>,
}

static CATALOG: LazyLock<Catalog> = LazyLock::new(|| {
    let catalog: Catalog = serde_json::from_str(include_str!("../data/enum-catalog-rev2045.json"))
        .expect("checked-in enum catalogue must parse");
    assert_eq!(catalog.version, 1, "unsupported enum catalogue version");
    catalog
});

pub fn catalog() -> &'static [EnumSchema] {
    &CATALOG.schemas
}
pub fn unresolved() -> &'static [UnresolvedEnum] {
    &CATALOG.unresolved
}
pub fn provenance() -> &'static Provenance {
    &CATALOG.provenance
}

/// Exact enum identifier only. An observed type without a definition deliberately returns None.
pub fn schema(name: &str) -> Option<&'static EnumSchema> {
    catalog()
        .binary_search_by(|s| s.name.as_str().cmp(name))
        .ok()
        .map(|i| &catalog()[i])
}
