//! Dependency-only view of Rev.2045 compiled_imagelists.bin. No GUI writer or raw XML importer.
use super::*;
use crate::archive::Archive;

const LIBRARY: &str = "data/compiled/library/compiled_imagelists.bin";
#[cfg(test)]
#[path = "gui_tests.rs"]
mod tests;

#[derive(Default)]
struct Library {
    // Keep every occurrence: duplicated names must not silently select a different atlas.
    images: BTreeMap<String, Vec<Option<String>>>,
}

fn raw(object: &PropertyObject) -> Result<&[u8]> {
    let body = object.body.as_ref().ok_or("empty GUI image object")?;
    match &body.data {
        ClassData::Raw(data) if body.class_version == 1 => Ok(data),
        _ => Err("unreviewed GUI image class version/layout".into()),
    }
}

fn string(object: &PropertyObject, strings: &[String], field: &str) -> Result<String> {
    let body = object.body.as_ref().ok_or("empty GUI image object")?;
    let mut names = BTreeSet::new();
    for property in &body.props.list {
        let name = strings
            .get(property.name.0 as usize)
            .ok_or("bad GUI property name")?;
        if !names.insert(name) {
            return Err(format!("duplicate GUI property {name}"));
        }
    }
    let property = body
        .props
        .get(strings, field)
        .ok_or_else(|| format!("missing GUI {field}"))?;
    if strings.get(property.ty.0 as usize).map(String::as_str) != Some("bCString") {
        return Err(format!("GUI {field}: expected bCString"));
    }
    match property.typed(strings).map_err(|e| e.to_string())? {
        Value::String(value) if value.is_ascii() && !value.contains('\0') => Ok(value),
        _ => Err(format!("GUI {field}: unreviewed string encoding")),
    }
}

fn count(reader: &mut Reader<'_>) -> Result<usize> {
    let count = reader.u32().map_err(|e| e.to_string())? as usize;
    // Even a null accessor needs three bytes; the loop cannot outrun the remaining input.
    if count > reader.remaining() / 3 {
        return Err("invalid GUI object count".into());
    }
    Ok(count)
}

impl Library {
    fn read(bytes: &[u8]) -> Result<Self> {
        let archive = Archive::read(bytes).map_err(|e| e.to_string())?;
        if archive.version != 1 || archive.table_version != 1 {
            return Err("unreviewed GUI archive version".into());
        }
        let strings = &archive.strings;
        let mut r = Reader::new(&archive.body);
        if r.bytes(4).map_err(|e| e.to_string())? != b"V001"
            || r.u8().map_err(|e| e.to_string())? != 1
        {
            return Err("unreviewed GUI library header".into());
        }
        let n = r.u32().map_err(|e| e.to_string())? as usize;
        if n > r.remaining() / 10 {
            return Err("invalid GUI library document count".into());
        }
        for _ in 0..n {
            r.bytes(8).map_err(|e| e.to_string())?; // two native timestamp words
            let title = r.u16().map_err(|e| e.to_string())?;
            strings
                .get(title as usize)
                .ok_or("bad GUI document title index")?;
        }
        let mut library = Self::default();
        for _ in 0..n {
            let collection = PropertyObject::read(&mut r, strings).map_err(|e| e.to_string())?;
            if collection.class(strings) != "eCGuiImageCollection2" {
                return Err("unreviewed GUI library document class".into());
            }
            string(&collection, strings, "ImageCollectionName")?;
            let mut data = Reader::new(raw(&collection)?);
            for _ in 0..count(&mut data)? {
                let list = PropertyObject::read(&mut data, strings).map_err(|e| e.to_string())?;
                library.list(&list, strings)?;
            }
            if data.bytes(data.remaining()).map_err(|e| e.to_string())? != [1, 0] {
                return Err("unreviewed GUI collection tail".into());
            }
        }
        if r.remaining() != 0 {
            return Err("trailing GUI library data".into());
        }
        Ok(library)
    }

    fn list(&mut self, list: &PropertyObject, strings: &[String]) -> Result<()> {
        if list.class(strings) != "eCGuiImageList2" {
            return Err("unreviewed GUI image list class".into());
        }
        let texture = string(list, strings, "TextureName")?;
        let mut r = Reader::new(raw(list)?);
        if r.u16().map_err(|e| e.to_string())? != 1 {
            return Err("unreviewed GUI image list base version".into());
        }
        for _ in 0..count(&mut r)? {
            let image = PropertyObject::read(&mut r, strings).map_err(|e| e.to_string())?;
            if !matches!(
                image.class(strings),
                "eCGuiImage2" | "eCGuiSplitImage2" | "eCGuiLayeredImage2"
            ) || raw(&image)? != [1, 0]
            {
                return Err("unreviewed GUI image class/layout".into());
            }
            let name = string(&image, strings, "ImageName")?;
            if !name.is_empty() {
                // Layered images also occur in the library. Their component dependencies need
                // a separate policy: retain the name as unresolved rather than blocking every
                // ordinary bitmap or accidentally validating just the containing atlas.
                let atlas = (image.class(strings) != "eCGuiLayeredImage2").then(|| texture.clone());
                self.images
                    .entry(name.to_ascii_lowercase())
                    .or_default()
                    .push(atlas);
            }
        }
        if r.remaining() != 0 {
            return Err("trailing GUI image list data".into());
        }
        Ok(())
    }

    fn texture(&self, name: &str) -> Result<&str> {
        if !name.is_ascii() || name.contains('\0') {
            return Err("unreviewed GUI bitmap name encoding".into());
        }
        // QueryBitmapA uses PathGetFileName (keeps the extension), then ToLower.
        let name = name
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(name)
            .to_ascii_lowercase();
        match self.images.get(&name).map(Vec::as_slice) {
            Some([Some(texture)]) if !texture.is_empty() => Ok(texture),
            Some([None]) => Err(format!(
                "{name}: layered GUI bitmap dependencies are not reviewed"
            )),
            Some(_) => Err(format!("{name}: ambiguous/empty GUI bitmap atlas")),
            None => Err(format!("{name}: missing GUI bitmap name")),
        }
    }
}

pub(super) fn resolve(vfs: &GameVfs, name: &str) -> Result<String> {
    // The native loader can rebuild the compiled library from raw XML. That import/priority
    // policy is not implemented by this dependency-only reader; never assume the binary wins.
    if vfs
        .files("data/raw/gui2/imagelists", "")
        .chain(vfs.files("data/common/gui2/imagelists", ""))
        .any(|e| {
            e.path.to_ascii_lowercase().ends_with(".ximc")
                || e.path.to_ascii_lowercase().ends_with(".ximl")
        })
    {
        return Err("GUI bitmap dependency needs the raw XML import policy".into());
    }
    let entry = vfs
        .find("data/compiled/library", LIBRARY)
        .map_err(|e| e.to_string())?;
    let library = Library::read(&vfs.read(entry).map_err(|e| e.to_string())?)?;
    let texture = library.texture(name)?;
    let base = texture.rsplit(['/', '\\']).next().unwrap_or(texture);
    let image = asset_name(base, "_ximg")?;
    let atlas = vfs
        .find("data/compiled/images", &image)
        .map_err(|e| e.to_string())?;
    Ok(format!("{}#{name} -> {}", entry.path, atlas.path))
}
