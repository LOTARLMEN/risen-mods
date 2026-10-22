//! Project list `Projects.prj`: a gCProject in a GENOMFLE archive, like `.wrl`/`.sec`.
//! The `Worlds` property is stored empty; the world names live in the class data:
//! u16 version, i32 count, count x string (table index). Game.dll Rev.2045
//! gCProject::OnRead 0x98fad0 skips empty names, appends the static ".wrl" (initializer
//! 0x48a090) and looks the file up by name with eCArchiveManager::GetFile; a missing
//! file is skipped silently, a found one goes to ImportWorld 0x98fec0, which ignores a
//! base name GetWorld already knows. New Game finds its world only through this list.

use crate::archive::{Archive, StrRef};
use crate::bin_io::{Reader, Result, Writer};
use crate::props::{ClassData, PropertyObject};
use crate::world::BODY_MAGIC;

/// The only class-data version observed and accepted for writing.
pub const PROJECT_DATA_VERSION: u16 = 200;
pub const WORLD_FILE_EXT: &str = ".wrl";

#[derive(Debug, Clone)]
pub struct ProjectList {
    pub archive: Archive,
    pub root: PropertyObject,
    pub data_version: u16,
    pub worlds: Vec<StrRef>,
}

impl ProjectList {
    pub fn read(data: &[u8]) -> Result<Self> {
        let mut archive = Archive::read(data)?;
        let body = std::mem::take(&mut archive.body);
        let mut r = Reader::new(&body);
        if r.u32()? != BODY_MAGIC {
            return r.err("bad project body magic");
        }
        let root = PropertyObject::read(&mut r, &archive.strings)?;
        if r.remaining() != 0 {
            return r.err(format!("{} bytes after the project object", r.remaining()));
        }
        if root.class(&archive.strings) != "gCProject" {
            return r.err("expected a gCProject object");
        }
        let Some(ClassData::Raw(raw)) = root.body.as_ref().map(|b| &b.data) else {
            return r.err("gCProject class data missing");
        };
        let mut c = Reader::new(raw);
        let data_version = c.u16()?;
        let count = c.u32()? as i32;
        if count < 0 || count as usize > c.remaining() / 2 {
            return c.err(format!("project world count {count} does not fit the class data"));
        }
        let worlds = (0..count).map(|_| StrRef::read(&mut c)).collect::<Result<Vec<_>>>()?;
        if c.remaining() != 0 {
            return c.err(format!("{} bytes of gCProject data not read", c.remaining()));
        }
        if worlds.iter().any(|s| s.0 as usize >= archive.strings.len()) {
            return c.err("project world name outside string table");
        }
        Ok(Self { archive, root, data_version, worlds })
    }

    pub fn write(&self) -> Vec<u8> {
        let mut root = self.root.clone();
        let mut data = Writer::default();
        data.u16(self.data_version);
        data.u32(self.worlds.len() as u32);
        for s in &self.worlds {
            s.write(&mut data);
        }
        root.body.as_mut().expect("read checked the body").data = ClassData::Raw(data.buf);
        let mut w = Writer::default();
        w.u32(BODY_MAGIC);
        root.write(&mut w);
        Archive { body: w.buf, ..self.archive.clone() }.write()
    }

    /// Listed names in file order, including empty ones the game skips.
    pub fn world_names(&self) -> Vec<&str> {
        self.worlds.iter().map(|&s| self.archive.str(s)).collect()
    }

    /// Whether the game would import a world of this name (no-case, as gCProject::GetWorld).
    pub fn lists(&self, name: &str) -> bool {
        self.world_names().iter().any(|n| !n.is_empty() && n.eq_ignore_ascii_case(name))
    }

    /// A copy with `name` appended. Refuses names the native list could not hold or that it
    /// already lists under any ASCII case; existing entries and strings stay exact.
    pub fn with_world(&self, name: &str) -> std::result::Result<Self, String> {
        if self.data_version != PROJECT_DATA_VERSION {
            return Err(format!("gCProject data version {} not reviewed", self.data_version));
        }
        if name.is_empty() || name.chars().any(|c| c as u32 > 255 || c.is_control()) {
            return Err("world name must be non-empty Latin-1 without control characters".into());
        }
        if self.lists(name) {
            return Err(format!("project list already has world {name}"));
        }
        let mut out = self.clone();
        let reference = match out.archive.strings.iter().position(|s| s == name) {
            Some(i) => StrRef(u16::try_from(i).map_err(|_| "project string index overflow")?),
            None => {
                let i = u16::try_from(out.archive.strings.len()).map_err(|_| "project string table is full")?;
                out.archive.strings.push(name.to_owned());
                StrRef(i)
            }
        };
        out.worlds.push(reference);
        Ok(out)
    }
}
