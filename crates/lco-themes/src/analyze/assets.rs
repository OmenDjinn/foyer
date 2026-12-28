//! The asset checks of the pipeline (spec 3.3): every literal path of a `.slint` source (escape,
//! existence, format, size, font licence), SVG limits, and the image size limits that the theme
//! parameters share.

use super::*;

/// Literal asset paths in `.slint` sources (spec 3.3): escapes, missing files, sizes, font licences.
pub(super) fn scan_assets(
    theme_dir: &Path,
    tid: &str,
    m: &Manifest,
    contract_globals: &[String],
    px: &mut PixelBudget,
    diags: &mut Vec<Diagnostic>,
) {
    // dot folders are scanned too (a `.hidden/x.slint` can be imported); links are never followed
    fn collect(dir: &Path, out: &mut Vec<PathBuf>, total: &mut u64, depth: usize, n: &mut usize) {
        if depth > MAX_WALK_DEPTH {
            return;
        }
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        for e in rd.flatten() {
            *n += 1;
            if *n > MAX_WALK_FILES {
                return;
            }
            let p = e.path();
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                collect(&p, out, total, depth + 1, n);
            } else {
                *total += e.metadata().map(|m| m.len()).unwrap_or(0);
                if p.extension().is_some_and(|x| x == "slint" || x == "svg") {
                    out.push(p);
                }
            }
        }
    }
    let (mut files, mut total) = (vec![], 0u64);
    collect(theme_dir, &mut files, &mut total, 0, &mut 0);
    files.sort();
    if total > 20 * 1024 * 1024 {
        diags.push(Diagnostic::warning(
            code::ASSET_TOO_LARGE,
            tid,
            format!(
                "the theme folder is {} MB; the limit is 20 MB",
                total / 1024 / 1024
            ),
        ));
    }
    let root = std::fs::canonicalize(theme_dir).unwrap_or(theme_dir.to_path_buf());
    for f in files {
        let rel_file = f
            .strip_prefix(theme_dir)
            .unwrap_or(&f)
            .to_string_lossy()
            .to_string();
        if f.extension().is_some_and(|x| x == "svg") {
            check_svg(&f, &rel_file, tid, diags);
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&f) else {
            continue;
        };
        // a global with a contract name must come from api.slint: a copy with another signature
        // would pass the property and callback-name checks (the interpreter does not expose
        // callback signatures)
        let aliases = scan_export_aliases(&text);
        for (off, name) in scan_global_decls(&text).into_iter().chain(aliases) {
            if contract_globals.contains(&name) {
                let (l, c) = manifest::line_col(&text, off);
                diags.push(
                    Diagnostic::error(
                        code::WRONG_TYPE,
                        tid,
                        format!(
                            "declares the global '{name}', which is part of the contract: use `export * from \"@lco/api.slint\"` instead of a copy"
                        ),
                    )
                    .at(rel_file.clone(), l, c),
                );
            }
        }
        for (off, lit, is_font) in scan_asset_refs(&text) {
            let (l, c) = manifest::line_col(&text, off);
            let cx = AssetCtx {
                theme_dir,
                root: &root,
                tid,
                m,
                rel_file: &rel_file,
                at: (l, c),
            };
            check_asset_ref(
                &cx,
                f.parent().unwrap_or(theme_dir),
                &lit,
                is_font,
                px,
                diags,
            );
        }
    }
}

/// Most bytes of an SVG the validator reads (a bigger one is refused, not parsed).
const MAX_SVG_BYTES: u64 = 2 * 1024 * 1024;

/// The deepest an SVG may nest elements: the renderer recurses and a bomb of nested groups
/// would overflow its stack (r22-VL-7).
const MAX_SVG_DEPTH: usize = 64;

/// The depth at which the element nesting of `text` first goes over `max`, if it does. Tags are
/// read by their brackets: comments, CDATA, processing instructions and quoted attribute values
/// are skipped, `/>` closes at once.
fn svg_depth_over(text: &str, max: usize) -> Option<usize> {
    let b = text.as_bytes();
    let (mut i, mut depth) = (0, 0usize);
    while i < b.len() {
        if b[i] != b'<' {
            i += 1;
            continue;
        }
        let rest = &text[i..];
        if rest.starts_with("<!--") {
            i += rest.find("-->").map_or(b.len() - i, |e| e + 3);
            continue;
        }
        if rest.starts_with("<![CDATA[") {
            i += rest.find("]]>").map_or(b.len() - i, |e| e + 3);
            continue;
        }
        let closing = rest.starts_with("</");
        let special = rest.starts_with("<?") || rest.starts_with("<!");
        // find the end of the tag, outside quotes
        let mut j = i + 1;
        let mut q = 0u8;
        while j < b.len() {
            match (q, b[j]) {
                (0, b'"') | (0, b'\'') => q = b[j],
                (x, c) if x != 0 && c == x => q = 0,
                (0, b'>') => break,
                _ => {}
            }
            j += 1;
        }
        let self_closed = j > 0 && b.get(j - 1) == Some(&b'/');
        if closing {
            depth = depth.saturating_sub(1);
        } else if !special && !self_closed {
            depth += 1;
            if depth > max {
                return Some(depth);
            }
        }
        i = j + 1;
    }
    None
}

/// An SVG may draw only what it holds itself: any `href` or `url(..)` that is not a `#fragment`
/// or a `data:` URI would let the renderer read a file of the machine (r22-VL-7). A DOCTYPE or
/// ENTITY is refused too (`asset-escape`); a file over 2 MB or nested over 64 deep is refused as
/// `asset-too-large` and not parsed.
fn check_svg(f: &Path, rel_file: &str, tid: &str, diags: &mut Vec<Diagnostic>) {
    let bad = |msg: String| {
        Diagnostic::error(code::ASSET_ESCAPE, tid, msg).at(rel_file.to_string(), 1, 1)
    };
    // a size or depth problem is not a path escape: tools that filter on the code read it right
    let too_big = |msg: String| {
        Diagnostic::error(code::ASSET_TOO_LARGE, tid, msg).at(rel_file.to_string(), 1, 1)
    };
    let len = std::fs::metadata(f).map(|m| m.len()).unwrap_or(0);
    if len > MAX_SVG_BYTES {
        diags.push(too_big(format!(
            "{rel_file} is {} MB; an SVG over 2 MB is not accepted",
            len / 1024 / 1024
        )));
        return;
    }
    let Ok(text) = std::fs::read_to_string(f) else {
        return;
    };
    let low = text.to_ascii_lowercase();
    if low.contains("<!entity") || low.contains("<!doctype") {
        diags.push(bad(format!(
            "{rel_file} has a DOCTYPE or ENTITY, which is not accepted"
        )));
    }
    if let Some(d) = svg_depth_over(&text, MAX_SVG_DEPTH) {
        diags.push(too_big(format!(
            "{rel_file} nests elements more than {MAX_SVG_DEPTH} deep (at depth {d}); not accepted"
        )));
        return;
    }
    let mut refs: Vec<String> = vec![];
    // attribute values named href (also xlink:href), either quote
    let mut from = 0;
    while let Some(p) = low[from..].find("href") {
        let mut j = from + p + 4;
        from = j;
        let b = low.as_bytes();
        while j < b.len() && b[j].is_ascii_whitespace() {
            j += 1;
        }
        if b.get(j) != Some(&b'=') {
            continue;
        }
        j += 1;
        while j < b.len() && b[j].is_ascii_whitespace() {
            j += 1;
        }
        if let Some(&q) = b.get(j)
            && (q == b'"' || q == b'\'')
            && let Some(e) = low[j + 1..].find(q as char)
        {
            refs.push(text[j + 1..j + 1 + e].trim().to_string());
        }
    }
    // url(...) in attributes and styles
    let mut from = 0;
    while let Some(p) = low[from..].find("url(") {
        let st = from + p + 4;
        from = st;
        if let Some(e) = low[st..].find(')') {
            refs.push(
                text[st..st + e]
                    .trim()
                    .trim_matches(|c| c == '"' || c == '\'')
                    .to_string(),
            );
        }
    }
    for r in refs {
        let l = r.to_ascii_lowercase();
        if !(r.starts_with('#') || l.starts_with("data:")) {
            diags.push(bad(format!(
                "{rel_file} refers to '{r}'; an SVG may only use #fragments and data: URIs"
            )));
        }
    }
}

/// Report the pixel total once, after every folder of the chain was scanned (r22-VL-9).
pub(super) fn report_pixel_budget(tid: &str, px: &PixelBudget, diags: &mut Vec<Diagnostic>) {
    if px.total > MAX_TOTAL_PIXELS {
        diags.push(Diagnostic::error(
            code::ASSET_TOO_LARGE,
            tid,
            format!(
                "the images the theme refers to add up to {} million pixels; the limit is {} million",
                px.total / 1_000_000,
                MAX_TOTAL_PIXELS / 1_000_000
            ),
        ));
    }
}

/// Images seen so far and their pixels, shared by every folder of one theme chain.
#[derive(Default)]
pub(super) struct PixelBudget {
    seen: std::collections::HashSet<PathBuf>,
    total: u64,
}

pub(super) struct AssetCtx<'a> {
    pub(super) theme_dir: &'a Path,
    pub(super) root: &'a Path,
    pub(super) tid: &'a str,
    pub(super) m: &'a Manifest,
    pub(super) rel_file: &'a str,
    pub(super) at: (u32, u32),
}

/// What a literal path is, after Slint's own reading: a backslash is a separator, so it is
/// turned into `/` first. `Remote` is data: and http(s) (nothing is read), `Absolute` is a
/// rooted path, a drive letter or any other URL scheme.
pub(super) enum LitKind {
    Remote,
    Absolute,
    Relative(String),
}

pub(super) fn classify_literal(lit: &str) -> LitKind {
    let n = lit.replace('\\', "/");
    let low = n.to_ascii_lowercase();
    if low.starts_with("data:") || low.starts_with("http://") || low.starts_with("https://") {
        return LitKind::Remote;
    }
    let nb = n.as_bytes();
    let drive = nb.len() >= 2 && nb[0].is_ascii_alphabetic() && nb[1] == b':';
    let scheme = n.find(':').is_some_and(|i| {
        i > 0
            && n[..i].starts_with(|c: char| c.is_ascii_alphabetic())
            && n[..i]
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    });
    if n.starts_with('/') || drive || scheme || Path::new(&n).is_absolute() {
        return LitKind::Absolute;
    }
    LitKind::Relative(n)
}

/// All checks of one literal: escape, existence, format, dimensions, size, font licence.
/// `base` is the folder the literal is relative to.
pub(super) fn check_asset_ref(
    cx: &AssetCtx,
    base: &Path,
    lit: &str,
    is_font: bool,
    px: &mut PixelBudget,
    diags: &mut Vec<Diagnostic>,
) {
    let (tid, root, theme_dir, m) = (cx.tid, cx.root, cx.theme_dir, cx.m);
    let at = |d: Diagnostic| d.at(cx.rel_file.to_string(), cx.at.0, cx.at.1);
    if lit.contains('\u{fffd}') {
        diags.push(at(Diagnostic::error(
            code::ASSET_ESCAPE,
            tid,
            "a path built with a \\{..} template cannot be checked; write the path as a plain string"
                .to_string(),
        )));
        return;
    }
    let lp_s = match classify_literal(lit) {
        LitKind::Remote => return,
        LitKind::Absolute => {
            diags.push(at(Diagnostic::error(
                code::ASSET_ESCAPE,
                tid,
                format!("'{lit}' points outside the theme folder"),
            )));
            return;
        }
        LitKind::Relative(n) => n,
    };
    let lp = Path::new(&lp_s);
    let full = loader::normalize(&base.join(lp));
    let real = if full.exists() {
        std::fs::canonicalize(&full).unwrap_or(full.clone())
    } else {
        full.clone()
    };
    let inside = real.starts_with(root) || full.starts_with(theme_dir);
    if !inside || !real.starts_with(root) && real.exists() {
        diags.push(at(Diagnostic::error(
            code::ASSET_ESCAPE,
            tid,
            format!("'{lit}' points outside the theme folder"),
        )));
        return;
    }
    if !real.exists() {
        let lvl = if lit.contains("optional/") {
            Level::Info
        } else {
            Level::Warning
        };
        diags.push(at(Diagnostic::new(
            lvl,
            code::ASSET_MISSING,
            tid,
            format!("{lit} not found"),
        )));
        return;
    }
    let size = std::fs::metadata(&real).map(|m| m.len()).unwrap_or(0);
    let ext = real
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    // this build loads PNG, JPEG and SVG (Slint's `image-default-formats` is off): a WebP,
    // GIF or BMP would compile and then draw nothing
    if matches!(
        ext.as_str(),
        "webp" | "gif" | "bmp" | "tif" | "tiff" | "ico" | "avif"
    ) {
        diags.push(at(Diagnostic::warning(
            code::IMAGE_FORMAT,
            tid,
            format!("{lit} is a .{ext} file; this app loads PNG, JPEG and SVG images only"),
        )));
    }
    let limit = match ext.as_str() {
        "ogg" | "wav" | "mp3" | "flac" => 3,
        "webm" | "mp4" => 12,
        _ => 4,
    } * 1024
        * 1024;
    let dims = image_size(&real);
    if let Some((w, h)) = dims
        && px.seen.insert(real.clone())
    {
        px.total += (w as u64) * (h as u64);
    }
    if let Some((w, h)) = dims
        && dims_too_big(w, h)
    {
        diags.push(at(Diagnostic::error(
            code::ASSET_TOO_LARGE,
            tid,
            format!("{lit} is {w}x{h} pixels; the limit is 8192 on a side and 40 million pixels"),
        )));
    }
    if size > limit {
        diags.push(at(Diagnostic::warning(
            code::ASSET_TOO_LARGE,
            tid,
            format!(
                "{lit} is {} MB; the limit is {} MB",
                size / 1024 / 1024,
                limit / 1024 / 1024
            ),
        )));
    }
    if is_font {
        let rel_to_theme = real
            .strip_prefix(root)
            .unwrap_or(&real)
            .to_string_lossy()
            .to_string();
        if !m.font.iter().any(|f| f.file == rel_to_theme) {
            diags.push(at(Diagnostic::warning(
                code::FONT_LICENSE,
                tid,
                format!("font '{lit}' has no license entry in theme.toml"),
            )));
        }
    }
}

/// The one size limit for an image a theme or its parameters bring: 8192 px on a side, 40 million
/// pixels (r17-TS-4).
pub(crate) fn dims_too_big(w: u32, h: u32) -> bool {
    w > 8192 || h > 8192 || (w as u64) * (h as u64) > 40_000_000
}

/// True when the file's header claims more pixels than `dims_too_big` allows (a decoder would try
/// to allocate that much).
pub(crate) fn image_file_too_big(p: &Path) -> bool {
    image_size(p).is_some_and(|(w, h)| dims_too_big(w, h))
}

/// The size an SVG claims for itself: `width` and `height` of the root element, else the
/// `viewBox`, converted to pixels (96 per inch, em 16 px). The renderer rasterises at this size,
/// so it counts like a raster header (r17-TS-4). The whole file is read (the asset size limit
/// keeps it small) and comments, the XML declaration, a DOCTYPE and processing instructions
/// before the root are skipped. A percentage gives no size; a unit that is not known counts as
/// too big, so it cannot hide a size.
pub(crate) fn svg_size(p: &Path) -> Option<(u32, u32)> {
    use std::io::Read;
    let mut buf = Vec::new();
    std::fs::File::open(p)
        .ok()?
        .take(8 * 1024 * 1024)
        .read_to_end(&mut buf)
        .ok()?;
    let text = String::from_utf8_lossy(&buf).to_string();
    let tag = svg_root_tag(&text)?;
    let attrs = svg_attrs(tag);
    let attr = |name: &str| -> Option<String> {
        attrs
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.clone())
    };
    const BIG: f64 = u32::MAX as f64;
    let num = |v: &str| -> Option<f64> {
        let v = v.trim();
        // an entity that could not be decoded hides what the number is: too big
        if v.contains('&') {
            return Some(BIG);
        }
        // an `e` is an exponent only when a digit or sign follows (`1em` is 1 em)
        let b = v.as_bytes();
        let mut end = 0;
        while end < b.len() {
            let c = b[end];
            let exp = (c == b'e' || c == b'E')
                && end > 0
                && b.get(end + 1)
                    .is_some_and(|n| n.is_ascii_digit() || *n == b'-' || *n == b'+');
            if !(c.is_ascii_digit() || c == b'.' || c == b'-' || c == b'+' || exp) {
                break;
            }
            end += 1;
        }
        let (n, unit) = v.split_at(end);
        let n = n
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite() && *n > 0.0)?;
        let per = match unit.trim().to_ascii_lowercase().as_str() {
            "" | "px" => 1.0,
            "in" => 96.0,
            "cm" => 96.0 / 2.54,
            "mm" => 96.0 / 25.4,
            "pt" => 4.0 / 3.0,
            "pc" => 16.0,
            "em" => 16.0,
            "ex" => 8.0,
            "%" => return None,
            _ => return Some(BIG),
        };
        Some(n * per)
    };
    let clamp = |v: f64| v.min(BIG) as u32;
    let (w, h) = (
        attr("width").and_then(|v| num(&v)),
        attr("height").and_then(|v| num(&v)),
    );
    if let (Some(w), Some(h)) = (w, h) {
        return Some((clamp(w), clamp(h)));
    }
    let vb = attr("viewBox")?;
    let n: Vec<f64> = vb
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|x| !x.is_empty())
        .filter_map(|x| x.parse().ok())
        .collect();
    if n.len() == 4 && n[2] > 0.0 && n[3] > 0.0 {
        return Some((clamp(w.unwrap_or(n[2])), clamp(h.unwrap_or(n[3]))));
    }
    None
}

/// The attributes of a start tag, read the way an XML parser does: a name, `=`, the whole quoted
/// value (skipped past before the next name is looked for), with character references and the
/// five named entities decoded.
fn svg_attrs(tag: &str) -> Vec<(String, String)> {
    let b = tag.as_bytes();
    let mut i = tag
        .find(|c: char| c.is_ascii_whitespace())
        .unwrap_or(b.len());
    let mut out = Vec::new();
    loop {
        while i < b.len() && (b[i].is_ascii_whitespace() || b[i] == b'/') {
            i += 1;
        }
        let ns = i;
        while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'=' && b[i] != b'/' {
            i += 1;
        }
        if i == ns {
            return out;
        }
        let name = tag[ns..i].to_string();
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if b.get(i) != Some(&b'=') {
            return out;
        }
        i += 1;
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        let Some(&q) = b.get(i).filter(|c| **c == b'"' || **c == b'\'') else {
            return out;
        };
        let vs = i + 1;
        let ve = tag[vs..].find(q as char).map_or(b.len(), |k| vs + k);
        out.push((name, xml_unescape(&tag[vs..ve])));
        i = ve + 1;
    }
}

/// Decodes `&#N;`, `&#xH;`, `&lt;`, `&gt;`, `&amp;`, `&quot;` and `&apos;`. Any other `&` stays.
fn xml_unescape(v: &str) -> String {
    let mut out = String::new();
    let mut rest = v;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let dec = rest.find(';').and_then(|e| {
            let n = &rest[1..e];
            let c = match n {
                "lt" => '<',
                "gt" => '>',
                "amp" => '&',
                "quot" => '"',
                "apos" => '\'',
                _ => {
                    let d = n.strip_prefix('#')?;
                    let code = match d.strip_prefix(['x', 'X']) {
                        Some(h) => u32::from_str_radix(h, 16).ok()?,
                        None => d.parse().ok()?,
                    };
                    char::from_u32(code)?
                }
            };
            Some((c, e + 1))
        });
        match dec {
            Some((c, n)) => {
                out.push(c);
                rest = &rest[n..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// The start tag of the root element, after comments, `<?...?>` and `<!DOCTYPE ...>`. `>` inside
/// a quoted value does not end the tag.
fn svg_root_tag(text: &str) -> Option<&str> {
    let mut i = 0;
    loop {
        let rest = &text[i..];
        let lt = i + rest.find('<')?;
        let r = &text[lt..];
        if let Some(x) = r.strip_prefix("<!--") {
            i = lt + 4 + x.find("-->")? + 3;
        } else if let Some(x) = r.strip_prefix("<?") {
            i = lt + 2 + x.find("?>")? + 2;
        } else if let Some(x) = r.strip_prefix("<![CDATA[") {
            i = lt + 9 + x.find("]]>")? + 3;
        } else if r.starts_with("<!") {
            // a DOCTYPE, maybe with an internal subset in [ ]
            let mut depth = 0i32;
            let mut end = None;
            for (k, c) in r.char_indices().skip(2) {
                match c {
                    '[' => depth += 1,
                    ']' => depth -= 1,
                    '>' if depth <= 0 => {
                        end = Some(k + 1);
                        break;
                    }
                    _ => {}
                }
            }
            i = lt + end?;
        } else {
            let mut quote = None;
            for (k, c) in r.char_indices() {
                match (quote, c) {
                    (Some(q), c) if c == q => quote = None,
                    (Some(_), _) => {}
                    (None, '"' | '\'') => quote = Some(c),
                    (None, '>') => return Some(&r[..k]),
                    _ => {}
                }
            }
            return Some(r);
        }
    }
}

/// Pixel size of an image file, read from the header only: a raster image (PNG, JPEG, WebP) or an SVG
/// (its declared size).
fn image_size(p: &Path) -> Option<(u32, u32)> {
    if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) {
        return svg_size(p);
    }
    let r = image::ImageReader::open(p)
        .ok()?
        .with_guessed_format()
        .ok()?;
    // a PNG with a damaged chunk still gets its claimed size from the header: what the file says
    // is what a decoder would try to allocate
    r.into_dimensions().ok().or_else(|| png_size(p))
}

fn png_size(p: &Path) -> Option<(u32, u32)> {
    use std::io::Read;
    let mut h = [0u8; 24];
    std::fs::File::open(p).ok()?.read_exact(&mut h).ok()?;
    if &h[..8] != b"\x89PNG\r\n\x1a\n" || &h[12..16] != b"IHDR" {
        return None;
    }
    Some((
        u32::from_be_bytes(h[16..20].try_into().ok()?),
        u32::from_be_bytes(h[20..24].try_into().ok()?),
    ))
}
