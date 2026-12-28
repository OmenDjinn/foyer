//! The outside of a GLB file: header and chunks, and a look over the JSON before anything is built
//! from it.
use crate::limits;
use crate::refused::Refused;

#[derive(Debug)]
pub struct Glb<'a> {
    pub json: &'a [u8],
    pub bin: Option<&'a [u8]>,
}

fn u32_at(b: &[u8], at: usize) -> Option<usize> {
    let end = at.checked_add(4)?;
    Some(u32::from_le_bytes(b.get(at..end)?.try_into().ok()?) as usize)
}

/// Takes a file apart. What follows the length of the header is ignored, so are chunks nobody
/// knows.
pub fn split(data: &[u8]) -> Result<Glb<'_>, Refused> {
    if data.len() > limits::FILE {
        return Err(Refused::TooLarge);
    }
    if data.get(..4) != Some(b"glTF") {
        return Err(Refused::NotGltf);
    }
    match u32_at(data, 4) {
        Some(2) => {}
        Some(_) => return Err(Refused::NotGltf),
        None => return Err(Refused::CutOff),
    }
    let len = u32_at(data, 8).ok_or(Refused::CutOff)?;
    let data = data.get(..len).ok_or(Refused::CutOff)?;
    let (mut at, mut json, mut bin, mut n) = (12usize, None, None, 0);
    while at < data.len() {
        let (Some(size), Some(kind)) = (u32_at(data, at), u32_at(data, at + 4)) else {
            // less than a chunk's header is left: padding, if the JSON is already there
            if json.is_some() && data.len() - at < 8 {
                break;
            }
            return Err(Refused::CutOff);
        };
        let from = at + 8;
        let to = from.checked_add(size).ok_or(Refused::CutOff)?;
        let part = data.get(from..to).ok_or(Refused::CutOff)?;
        match kind {
            0x4E4F_534A if n == 0 => json = Some(part),
            _ if n == 0 => return Err(Refused::NotGltf),
            0x004E_4942 if n == 1 => bin = Some(part),
            _ => {}
        }
        n += 1;
        at = to;
    }
    let json = json.ok_or(Refused::CutOff)?;
    scan(json)?;
    Ok(Glb { json, bin })
}

/// Counts what the JSON will turn into. serde_json has no limits of its own but the depth: forty
/// bytes of text like `[{},{},{}` grow to several kilobytes of structs, so 24 MB of them would fill
/// the memory before one number of it has been looked at.
pub fn scan(json: &[u8]) -> Result<(), Refused> {
    if json.len() > limits::JSON {
        return Err(Refused::TooMuchText);
    }
    let (mut depth, mut objects, mut values) = (0usize, 0usize, 1usize);
    let mut i = 0;
    while i < json.len() {
        match json[i] {
            b'"' => {
                i += 1;
                loop {
                    match json.get(i) {
                        None => return Err(Refused::Broken),
                        Some(b'"') => break,
                        Some(b'\\') => i += 2,
                        Some(_) => i += 1,
                    }
                }
            }
            c @ (b'{' | b'[') => {
                depth += 1;
                values += 1;
                objects += (c == b'{') as usize;
                if depth > limits::JSON_DEPTH {
                    return Err(Refused::TooMuchText);
                }
            }
            b'}' | b']' => depth = depth.checked_sub(1).ok_or(Refused::Broken)?,
            b',' => values += 1,
            _ => {}
        }
        i += 1;
    }
    if objects > limits::JSON_OBJECTS || values > limits::JSON_VALUES {
        return Err(Refused::TooMuchText);
    }
    Ok(())
}
