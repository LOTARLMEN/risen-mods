//! Ref arrays are u32 count + accessor objects, without the ordinary array's u8 presence.
use super::*;

#[derive(Debug)]
struct Source {
    array_type: String,
    header: Vec<u8>,
    before: Option<ObjectValue>,
}

#[derive(Debug, Clone)]
pub struct AccessorValue {
    body: Option<ObjectValue>,
    source: Arc<Source>,
}
impl PartialEq for AccessorValue {
    fn eq(&self, other: &Self) -> bool {
        self.source.array_type == other.source.array_type
            && self.source.header == other.source.header
            && self.body == other.body
    }
}
impl AccessorValue {
    pub fn version(&self) -> u16 {
        u16::from_le_bytes(self.source.header[..2].try_into().unwrap())
    }
    pub fn body(&self) -> Option<&ObjectValue> {
        self.body.as_ref()
    }
    pub fn body_mut(&mut self) -> Option<&mut ObjectValue> {
        self.body.as_mut()
    }
}

fn wire_size(ty: &str, bytes: &[u8]) -> Result<usize> {
    if bytes.len() < 3 {
        return Err(error(ty, "truncated accessor header"));
    }
    if !flag(ty, bytes[2])? {
        return Ok(3);
    }
    if bytes.len() < 19 {
        return Err(error(ty, "truncated accessor header"));
    }
    let n = u32::from_le_bytes(bytes[15..19].try_into().unwrap()) as usize;
    19usize
        .checked_add(n)
        .filter(|&len| len <= bytes.len())
        .ok_or_else(|| error(ty, "accessor size exceeds payload"))
}

pub(super) fn decode(
    ty: &str,
    bytes: &[u8],
    context: &DecodeContext<'_>,
    depth: usize,
) -> Result<Vec<AccessorValue>> {
    check_depth(ty, depth)?;
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    if bytes.len() < 4 {
        return Err(error(ty, "truncated reference array count"));
    }
    let count = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
    if count > (bytes.len() - 4) / 3 {
        return Err(error(ty, "reference array count exceeds payload"));
    }
    let mut offset = 4;
    let mut items = Vec::with_capacity(count.min(4096));
    for _ in 0..count {
        let len = wire_size(ty, &bytes[offset..])?;
        let raw = &bytes[offset..offset + len];
        let (header, body) = if raw[2] == 0 {
            (raw.to_vec(), None)
        } else {
            let class = string(
                context.strings,
                u16::from_le_bytes(raw[6..8].try_into().unwrap()),
                ty,
            )?;
            // The sized property payload is the same as ObjectValue; keep the accessor header
            // separately and supply its class version as the inner object's read-only version.
            let mut base = raw[11..13].to_vec();
            base.extend_from_slice(&raw[15..]);
            (
                raw[..15].to_vec(),
                Some(object::decode(&class, &base, context, depth + 1)?),
            )
        };
        items.push(AccessorValue {
            source: Arc::new(Source {
                array_type: ty.into(),
                header,
                before: body.clone(),
            }),
            body,
        });
        offset += len;
    }
    if offset != bytes.len() {
        return Err(error(ty, "trailing reference array bytes"));
    }
    Ok(items)
}

pub(super) fn encode(
    ty: &str,
    original: &[u8],
    items: &[AccessorValue],
    pool: &mut StringPool<'_>,
    domain: Option<&EnumDomain<'_>>,
    depth: usize,
) -> Result<Vec<u8>> {
    check_depth(ty, depth)?;
    if items.is_empty() && (original.is_empty() || original == [0, 0, 0, 0]) {
        return Ok(original.to_vec());
    }
    let mut bytes = u32::try_from(items.len())
        .map_err(|_| error(ty, "reference array count exceeds u32"))?
        .to_le_bytes()
        .to_vec();
    for item in items {
        if item.source.array_type != ty {
            return Err(error(
                ty,
                "accessor donor has a different declared array type",
            ));
        }
        bytes.extend_from_slice(&item.source.header);
        match (&item.source.before, &item.body) {
            (Some(old), Some(next)) => {
                let base = object::encode(old.type_name(), old, next, pool, domain, depth + 1)?;
                bytes.extend_from_slice(&base[2..]);
            }
            (None, None) => {}
            _ => return Err(error(ty, "accessor presence cannot change")),
        }
    }
    Ok(bytes)
}
