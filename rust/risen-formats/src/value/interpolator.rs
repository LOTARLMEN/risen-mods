//! Exact mover key layouts. Unknown linear key bytes are donor metadata, not guessed flags.
use super::*;

#[derive(Debug, Clone, PartialEq)]
pub struct LinearKey<const N: usize> {
    pub time: f32,
    pub value: [f32; N],
    flags: [u8; 2],
}
impl<const N: usize> LinearKey<N> {
    pub fn flags(&self) -> [u8; 2] {
        self.flags
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BezierKey<const N: usize> {
    pub time: f32,
    /// Five wire values in source order. No tangent/control-point semantics are inferred.
    pub values: [[f32; N]; 5],
}

fn payload<'a>(ty: &str, b: &'a [u8], width: usize) -> Result<&'a [u8]> {
    if b.len() < 5 || b[0] != 1 {
        return Err(error(ty, "invalid interpolator header"));
    }
    let count = u32::from_le_bytes(b[1..5].try_into().unwrap()) as usize;
    if count > (b.len() - 5) / width || b.len() - 5 != count * width {
        return Err(error(
            ty,
            "interpolator count/stride does not match payload",
        ));
    }
    Ok(&b[5..])
}
fn linear<const N: usize>(ty: &str, b: &[u8]) -> Result<Vec<LinearKey<N>>> {
    payload(ty, b, 4 + N * 4 + 2)?
        .chunks_exact(4 + N * 4 + 2)
        .map(|key| {
            Ok(LinearKey {
                time: floats::<1>(ty, &key[..4])?[0],
                value: floats(ty, &key[4..4 + N * 4])?,
                flags: key[4 + N * 4..].try_into().unwrap(),
            })
        })
        .collect()
}
fn bezier<const N: usize>(ty: &str, b: &[u8]) -> Result<Vec<BezierKey<N>>> {
    payload(ty, b, 4 + 5 * N * 4)?
        .chunks_exact(4 + 5 * N * 4)
        .map(|key| {
            let mut values = [[0.; N]; 5];
            for (i, item) in values.iter_mut().enumerate() {
                *item = floats(ty, &key[4 + i * N * 4..4 + (i + 1) * N * 4])?;
            }
            Ok(BezierKey {
                time: floats::<1>(ty, &key[..4])?[0],
                values,
            })
        })
        .collect()
}
pub(super) fn decode(ty: &str, b: &[u8]) -> Result<Value> {
    Ok(match Kind::of(ty) {
        Kind::LinearVector => Value::LinearVector(linear(ty, b)?),
        Kind::LinearQuaternion => Value::LinearQuaternion(linear(ty, b)?),
        Kind::BezierVector => Value::BezierVector(bezier(ty, b)?),
        Kind::BezierQuaternion => Value::BezierQuaternion(bezier(ty, b)?),
        _ => return Err(error(ty, "unsupported interpolator type")),
    })
}
fn header(ty: &str, count: usize) -> Result<Vec<u8>> {
    let mut bytes = vec![1];
    bytes.extend_from_slice(
        &u32::try_from(count)
            .map_err(|_| error(ty, "interpolator count exceeds u32"))?
            .to_le_bytes(),
    );
    Ok(bytes)
}
fn encode_linear<const N: usize>(ty: &str, keys: &[LinearKey<N>]) -> Result<Vec<u8>> {
    let mut bytes = header(ty, keys.len())?;
    for key in keys {
        put_floats(ty, &mut bytes, &[key.time])?;
        put_floats(ty, &mut bytes, &key.value)?;
        bytes.extend_from_slice(&key.flags);
    }
    Ok(bytes)
}
fn encode_bezier<const N: usize>(ty: &str, keys: &[BezierKey<N>]) -> Result<Vec<u8>> {
    let mut bytes = header(ty, keys.len())?;
    for key in keys {
        put_floats(ty, &mut bytes, &[key.time])?;
        for value in &key.values {
            put_floats(ty, &mut bytes, value)?;
        }
    }
    Ok(bytes)
}
pub(super) fn encode(ty: &str, value: &Value) -> Result<Vec<u8>> {
    match (Kind::of(ty), value) {
        (Kind::LinearVector, Value::LinearVector(keys)) => encode_linear(ty, keys),
        (Kind::LinearQuaternion, Value::LinearQuaternion(keys)) => encode_linear(ty, keys),
        (Kind::BezierVector, Value::BezierVector(keys)) => encode_bezier(ty, keys),
        (Kind::BezierQuaternion, Value::BezierQuaternion(keys)) => encode_bezier(ty, keys),
        _ => Err(error(
            ty,
            "value does not match the declared interpolator type",
        )),
    }
}
