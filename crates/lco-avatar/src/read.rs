//! Numbers out of the file's buffers. The gltf crate has readers for this; they trust the file: an
//! accessor without a buffer view gives as many zeros as it says (a file of 200 bytes can ask for
//! 48 GB, and no `catch_unwind` catches that), and wrong types panic. Here every offset and count
//! is checked with the bytes that are really there before anything is allocated.
use crate::limits;
use crate::refused::{Refused, Stop};
use gltf::json::accessor::{ComponentType, IndexComponentType, Type};
use gltf::json::validation::Checked;
use gltf::json::{Index, Root};
use std::borrow::Cow;

pub struct Source<'a> {
    pub root: &'a Root,
    pub stop: &'a Stop,
    bufs: Vec<Cow<'a, [u8]>>,
}

/// where the elements of an accessor lie
struct Place<'a> {
    data: Option<&'a [u8]>,
    stride: usize,
    count: usize,
    kind: ComponentType,
    parts: usize,
    norm: bool,
}

fn size(c: ComponentType) -> usize {
    match c {
        ComponentType::I8 | ComponentType::U8 => 1,
        ComponentType::I16 | ComponentType::U16 => 2,
        ComponentType::U32 | ComponentType::F32 => 4,
    }
}

fn parts(t: Type) -> usize {
    match t {
        Type::Scalar => 1,
        Type::Vec2 => 2,
        Type::Vec3 => 3,
        Type::Vec4 | Type::Mat2 => 4,
        Type::Mat3 => 9,
        Type::Mat4 => 16,
    }
}

/// one number, as a float. `b` holds at least the bytes of its type (checked by the caller).
#[inline(always)]
fn number(kind: ComponentType, norm: bool, b: &[u8]) -> f32 {
    match (kind, norm) {
        (ComponentType::F32, _) => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
        (ComponentType::U8, true) => b[0] as f32 / 255.0,
        (ComponentType::U8, false) => b[0] as f32,
        (ComponentType::U16, true) => u16::from_le_bytes([b[0], b[1]]) as f32 / 65535.0,
        (ComponentType::U16, false) => u16::from_le_bytes([b[0], b[1]]) as f32,
        (ComponentType::I8, true) => (b[0] as i8 as f32 / 127.0).max(-1.0),
        (ComponentType::I8, false) => b[0] as i8 as f32,
        (ComponentType::I16, true) => (i16::from_le_bytes([b[0], b[1]]) as f32 / 32767.0).max(-1.0),
        (ComponentType::I16, false) => i16::from_le_bytes([b[0], b[1]]) as f32,
        (ComponentType::U32, _) => u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32,
    }
}

#[inline(always)]
fn whole(kind: ComponentType, b: &[u8]) -> Option<u32> {
    match kind {
        ComponentType::U8 => Some(b[0] as u32),
        ComponentType::U16 => Some(u16::from_le_bytes([b[0], b[1]]) as u32),
        ComponentType::U32 => Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]])),
        _ => None,
    }
}

/// base64 as in `data:` addresses; what is not of its alphabet is skipped
pub fn base64(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3 + 3);
    let (mut acc, mut n) = (0u32, 0);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        acc = acc << 6 | v as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((acc >> n) as u8);
        }
    }
    out
}

/// the bytes of a `data:` address; anything else is another file
pub fn data_uri(uri: &str) -> Result<Vec<u8>, Refused> {
    match uri
        .strip_prefix("data:")
        .and_then(|r| r.split_once("base64,"))
    {
        Some((_, d)) => Ok(base64(d)),
        None => Err(Refused::OtherFiles),
    }
}

impl<'a> Source<'a> {
    pub fn new(
        root: &'a Root,
        bin: Option<&'a [u8]>,
        stop: &'a Stop,
    ) -> Result<Source<'a>, Refused> {
        if root.buffers.len() > limits::BUFFERS {
            return Err(Refused::OtherFiles);
        }
        let mut bufs = vec![];
        for (i, b) in root.buffers.iter().enumerate() {
            stop.ok()?;
            let all: Cow<[u8]> = match &b.uri {
                Some(u) => Cow::Owned(data_uri(u)?),
                None if i == 0 => Cow::Borrowed(bin.ok_or(Refused::CutOff)?),
                None => return Err(Refused::CutOff),
            };
            let len = usize::try_from(b.byte_length.0).map_err(|_| Refused::CutOff)?;
            if len > all.len() {
                return Err(Refused::CutOff);
            }
            bufs.push(match all {
                Cow::Borrowed(b) => Cow::Borrowed(&b[..len]),
                Cow::Owned(mut v) => {
                    v.truncate(len);
                    Cow::Owned(v)
                }
            });
        }
        Ok(Source { root, stop, bufs })
    }

    pub fn view(&self, i: Index<gltf::json::buffer::View>) -> Result<&[u8], Refused> {
        let v = self
            .root
            .buffer_views
            .get(i.value())
            .ok_or(Refused::Numbers)?;
        let b = self.bufs.get(v.buffer.value()).ok_or(Refused::Numbers)?;
        let from = usize::try_from(v.byte_offset.map(|o| o.0).unwrap_or(0))
            .map_err(|_| Refused::Numbers)?;
        let len = usize::try_from(v.byte_length.0).map_err(|_| Refused::Numbers)?;
        let to = from.checked_add(len).ok_or(Refused::Numbers)?;
        b.get(from..to).ok_or(Refused::CutOff)
    }

    /// how many elements an accessor says it has
    pub fn count(&self, i: usize) -> Result<usize, Refused> {
        let a = self.root.accessors.get(i).ok_or(Refused::Numbers)?;
        usize::try_from(a.count.0).map_err(|_| Refused::Numbers)
    }

    fn place(&self, i: usize) -> Result<Place<'_>, Refused> {
        let a = self.root.accessors.get(i).ok_or(Refused::Numbers)?;
        let count = self.count(i)?;
        let Checked::Valid(kind) = a.component_type.as_ref() else {
            return Err(Refused::Numbers);
        };
        let Checked::Valid(t) = a.type_.as_ref() else {
            return Err(Refused::Numbers);
        };
        let (kind, parts) = (kind.0, parts(*t));
        let elem = size(kind) * parts;
        let mut stride = elem;
        let data = match a.buffer_view {
            None => None,
            Some(v) => {
                let view = self.view(v)?;
                if let Some(s) = self
                    .root
                    .buffer_views
                    .get(v.value())
                    .and_then(|v| v.byte_stride)
                {
                    if s.0 < elem {
                        return Err(Refused::Numbers);
                    }
                    stride = s.0;
                }
                let from = usize::try_from(a.byte_offset.map(|o| o.0).unwrap_or(0))
                    .map_err(|_| Refused::Numbers)?;
                let d = view.get(from..).ok_or(Refused::CutOff)?;
                if count > 0 {
                    let need = (count - 1)
                        .checked_mul(stride)
                        .and_then(|n| n.checked_add(elem))
                        .ok_or(Refused::Numbers)?;
                    if need > d.len() {
                        return Err(Refused::CutOff);
                    }
                }
                Some(d)
            }
        };
        Ok(Place {
            data,
            stride,
            count,
            kind,
            parts,
            norm: a.normalized,
        })
    }

    /// All elements of an accessor as floats, `N` numbers each. `most` is checked before anything
    /// is allocated.
    pub fn floats<const N: usize>(
        &self,
        i: usize,
        most: usize,
        over: Refused,
    ) -> Result<Vec<[f32; N]>, Refused> {
        self.stop.ok()?;
        let p = self.place(i)?;
        if p.count > most {
            return Err(over);
        }
        if p.parts != N {
            return Err(Refused::Numbers);
        }
        let s = size(p.kind);
        let mut out = vec![[0.0f32; N]; p.count];
        if let Some(d) = p.data {
            for (o, e) in out.iter_mut().zip(d.chunks(p.stride)) {
                for (k, x) in o.iter_mut().enumerate() {
                    *x = number(p.kind, p.norm, &e[k * s..]);
                }
            }
        }
        if let Some(sp) = &self.root.accessors[i].sparse {
            let n = usize::try_from(sp.count.0).map_err(|_| Refused::Numbers)?;
            if n > p.count {
                return Err(Refused::Numbers);
            }
            let at = self.sparse_indices(sp, n)?;
            let v = self.view(sp.values.buffer_view)?;
            let from = usize::try_from(sp.values.byte_offset.0).map_err(|_| Refused::Numbers)?;
            let v = v.get(from..).ok_or(Refused::CutOff)?;
            if n.checked_mul(s * N).is_none_or(|need| need > v.len()) {
                return Err(Refused::CutOff);
            }
            for (k, e) in at.iter().zip(v.chunks_exact(s * N)) {
                let o = out.get_mut(*k as usize).ok_or(Refused::Numbers)?;
                for (c, x) in o.iter_mut().enumerate() {
                    *x = number(p.kind, p.norm, &e[c * s..]);
                }
            }
        }
        Ok(out)
    }

    /// The first `n` elements, of a list that may be longer. Only those are looked at: many skins
    /// may share one long list.
    pub fn first<const N: usize>(&self, i: usize, n: usize) -> Result<Vec<[f32; N]>, Refused> {
        self.stop.ok()?;
        let p = self.place(i)?;
        // patches are allowed by the format, and written by nobody for matrices
        if p.count < n || p.parts != N || self.root.accessors[i].sparse.is_some() {
            return Err(Refused::Numbers);
        }
        let s = size(p.kind);
        let mut out = vec![[0.0f32; N]; n];
        if let Some(d) = p.data {
            for (o, e) in out.iter_mut().zip(d.chunks(p.stride)) {
                for (k, x) in o.iter_mut().enumerate() {
                    *x = number(p.kind, p.norm, &e[k * s..]);
                }
            }
        }
        Ok(out)
    }

    fn sparse_indices(
        &self,
        sp: &gltf::json::accessor::sparse::Sparse,
        n: usize,
    ) -> Result<Vec<u32>, Refused> {
        let Checked::Valid(k) = sp.indices.component_type.as_ref() else {
            return Err(Refused::Numbers);
        };
        let kind = match k {
            IndexComponentType(ComponentType::U8) => ComponentType::U8,
            IndexComponentType(ComponentType::U16) => ComponentType::U16,
            IndexComponentType(ComponentType::U32) => ComponentType::U32,
            _ => return Err(Refused::Numbers),
        };
        let v = self.view(sp.indices.buffer_view)?;
        let from = usize::try_from(sp.indices.byte_offset.0).map_err(|_| Refused::Numbers)?;
        let v = v.get(from..).ok_or(Refused::CutOff)?;
        let s = size(kind);
        if n.checked_mul(s).is_none_or(|need| need > v.len()) {
            return Err(Refused::CutOff);
        }
        Ok(v.chunks_exact(s)
            .take(n)
            .filter_map(|b| whole(kind, b))
            .collect())
    }

    /// Whole numbers (indices of vertices and joints), `N` each.
    pub fn wholes<const N: usize>(
        &self,
        i: usize,
        most: usize,
        over: Refused,
    ) -> Result<Vec<[u32; N]>, Refused> {
        self.stop.ok()?;
        let p = self.place(i)?;
        if p.count > most {
            return Err(over);
        }
        if p.parts != N
            || !matches!(
                p.kind,
                ComponentType::U8 | ComponentType::U16 | ComponentType::U32
            )
        {
            return Err(Refused::Numbers);
        }
        let s = size(p.kind);
        let mut out = vec![[0u32; N]; p.count];
        if let Some(d) = p.data {
            for (o, e) in out.iter_mut().zip(d.chunks(p.stride)) {
                for (k, x) in o.iter_mut().enumerate() {
                    *x = whole(p.kind, &e[k * s..]).unwrap_or(0);
                }
            }
        }
        if self.root.accessors[i].sparse.is_some() {
            // allowed by the format, written by nobody for indices
            return Err(Refused::Numbers);
        }
        Ok(out)
    }
}

/// Text out of a file, made safe to show: no control marks, no marks that turn the writing
/// direction, no more than `most` letters.
pub fn clean(s: &str, most: usize) -> String {
    let ok = |c: char| {
        !c.is_control()
            && !matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}')
    };
    let mut out = String::new();
    let mut n = 0;
    for c in s
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| ok(*c))
    {
        if c == ' ' && (out.is_empty() || out.ends_with(' ')) {
            continue;
        }
        if n == most {
            break;
        }
        out.push(c);
        n += 1;
    }
    out.truncate(out.trim_end().len());
    out
}
