//! Parameters, variants, palettes and their resolution (spec 3.6).
//!
//! Order, later wins: manifest default, variant, palette, user overrides. The result goes to the
//! theme root property named by each param's `target` and to `Params.items`. Switching a variant
//! or palette is only a property change (no recompile).

/// Smallest text-size factor the user can set.
pub const FONT_SCALE_MIN: f64 = 0.8;
/// Largest text-size factor the user can set.
pub const FONT_SCALE_MAX: f64 = 1.6;

use crate::chain::Chain;
use crate::diag::{Diagnostic, code};
use crate::manifest::{PaletteSpec, ParamSpec, VariantSpec};
use crate::schema::ApiSchema;
use serde_json::Value as Json;
use slint::{Brush, Color};
use slint_interpreter::{ComponentInstance, Value, ValueType};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub enum PVal {
    Bool(bool),
    Num(f64),
    Str(String),
}

impl PVal {
    pub fn from_json(j: &Json) -> Option<PVal> {
        match j {
            Json::Bool(b) => Some(PVal::Bool(*b)),
            Json::Number(n) => n.as_f64().map(PVal::Num),
            Json::String(s) => Some(PVal::Str(s.clone())),
            _ => None,
        }
    }
    pub fn to_json(&self) -> Json {
        match self {
            PVal::Bool(b) => Json::Bool(*b),
            PVal::Num(n) => serde_json::Number::from_f64(*n)
                .map(Json::Number)
                .unwrap_or(Json::Null),
            PVal::Str(s) => Json::String(s.clone()),
        }
    }
}

/// `#rgb`, `#rrggbb`, `#rrggbbaa`
pub fn parse_color(s: &str) -> Option<Color> {
    let h = s.strip_prefix('#')?;
    let v = |i: usize, n: usize| u8::from_str_radix(h.get(i..i + n)?, 16).ok();
    match h.len() {
        3 => Some(Color::from_rgb_u8(
            v(0, 1)? * 17,
            v(1, 1)? * 17,
            v(2, 1)? * 17,
        )),
        6 => Some(Color::from_rgb_u8(v(0, 2)?, v(2, 2)?, v(4, 2)?)),
        8 => Some(Color::from_argb_u8(v(6, 2)?, v(0, 2)?, v(2, 2)?, v(4, 2)?)),
        _ => None,
    }
}

/// `~/.config/lutris-console/themes/<id>.toml`
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UserSettings {
    pub variant: Option<String>,
    pub palette: Option<String>,
    pub font_scale: Option<f64>,
    pub params: BTreeMap<String, PVal>,
}

impl UserSettings {
    pub fn path(config_dir: &Path, id: &str) -> PathBuf {
        config_dir.join(format!("{id}.toml"))
    }

    pub fn load(config_dir: Option<&Path>, id: &str) -> UserSettings {
        let Some(dir) = config_dir else {
            return Default::default();
        };
        let path = Self::path(dir, id);
        // a settings file is a few lines; a huge one is not ours
        if std::fs::metadata(&path).is_ok_and(|m| m.len() > 256 * 1024) {
            return Default::default();
        }
        let Ok(text) = std::fs::read_to_string(path) else {
            return Default::default();
        };
        let Ok(t) = toml::from_str::<toml::Table>(&text) else {
            return Default::default();
        };
        let mut u = UserSettings {
            variant: t.get("variant").and_then(|v| v.as_str()).map(String::from),
            palette: t.get("palette").and_then(|v| v.as_str()).map(String::from),
            font_scale: t
                .get("font_scale")
                .and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64)))
                .filter(|f| f.is_finite()),
            ..Default::default()
        };
        if let Some(p) = t.get("params").and_then(|v| v.as_table()) {
            for (k, v) in p {
                let pv = match v {
                    toml::Value::Boolean(b) => PVal::Bool(*b),
                    toml::Value::Integer(i) => PVal::Num(*i as f64),
                    toml::Value::Float(f) if f.is_finite() => PVal::Num(*f),
                    toml::Value::String(s) => PVal::Str(s.clone()),
                    _ => continue,
                };
                u.params.insert(k.clone(), pv);
            }
        }
        u
    }

    pub fn save(&self, config_dir: &Path, id: &str) -> std::io::Result<()> {
        std::fs::create_dir_all(config_dir)?;
        let mut t = toml::Table::new();
        if let Some(v) = &self.variant {
            t.insert("variant".into(), v.clone().into());
        }
        if let Some(v) = &self.palette {
            t.insert("palette".into(), v.clone().into());
        }
        if let Some(v) = self.font_scale {
            t.insert("font_scale".into(), v.into());
        }
        let mut p = toml::Table::new();
        for (k, v) in &self.params {
            p.insert(
                k.clone(),
                match v {
                    PVal::Bool(b) => (*b).into(),
                    PVal::Num(n) => (*n).into(),
                    PVal::Str(s) => s.clone().into(),
                },
            );
        }
        if !p.is_empty() {
            t.insert("params".into(), p.into());
        }
        let path = Self::path(config_dir, id);
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, toml::to_string_pretty(&t).unwrap_or_default())?;
        std::fs::rename(tmp, path)
    }
}

#[derive(Debug, Clone)]
pub struct ResolvedParam {
    pub spec: ParamSpec,
    pub value: PVal,
    /// folder of the theme that declared it (for `image` params)
    pub dir: PathBuf,
}

#[derive(Debug, Clone)]
pub struct Resolved {
    pub items: Vec<ResolvedParam>,
    pub variant: String,
    pub palette: String,
    pub font_scale: f64,
    pub revision: u64,
    pub variants: Vec<VariantSpec>,
    pub palettes: Vec<PaletteSpec>,
}

impl Resolved {
    pub fn get(&self, key: &str) -> Option<&PVal> {
        self.items
            .iter()
            .find(|i| i.spec.key == key)
            .map(|i| &i.value)
    }
}

/// The params, variants and palettes of a chain after the merge: a param and a palette with the
/// folder of the theme that declared it.
type Merged = (
    Vec<(ParamSpec, PathBuf)>,
    Vec<VariantSpec>,
    Vec<(PaletteSpec, PathBuf)>,
);

/// Params, variants and palettes of the whole chain: the base-most first, so a child's entry with the
/// same key or id replaces the parent's.
fn merged(chain: &Chain) -> Merged {
    let (mut ps, mut vs, mut cs): Merged = (vec![], vec![], vec![]);
    for t in chain.themes.iter().rev() {
        for p in &t.manifest.param {
            ps.retain(|(x, _)| x.key != p.key);
            ps.push((p.clone(), t.dir.clone()));
        }
        for v in &t.manifest.variant {
            vs.retain(|x| x.id != v.id);
            vs.push(v.clone());
        }
        for c in &t.manifest.palette {
            cs.retain(|(x, _)| x.id != c.id);
            cs.push((c.clone(), t.dir.clone()));
        }
    }
    (ps, vs, cs)
}

fn coerce(spec: &ParamSpec, v: &PVal) -> Result<PVal, String> {
    match (spec.kind.as_str(), v) {
        ("toggle", PVal::Bool(_)) => Ok(v.clone()),
        ("slider", PVal::Num(n)) => {
            if !n.is_finite() {
                return Err("not a finite number".into());
            }
            let mut n = *n;
            if let Some(min) = spec.min {
                n = n.max(min);
            }
            if let Some(max) = spec.max {
                n = n.min(max);
            }
            Ok(PVal::Num(n))
        }
        ("select", PVal::Str(s)) => {
            if spec.options.is_empty() || spec.options.iter().any(|o| &o.id == s) {
                Ok(v.clone())
            } else {
                Err(format!("'{s}' is not one of the options"))
            }
        }
        ("color", PVal::Str(s)) => parse_color(s)
            .map(|_| v.clone())
            .ok_or_else(|| format!("'{s}' is not a colour (#rgb, #rrggbb or #rrggbbaa)")),
        ("image", PVal::Str(s)) => {
            let p = Path::new(s);
            if p.is_absolute()
                || p.components()
                    .any(|c| !matches!(c, std::path::Component::Normal(_)))
            {
                Err(format!(
                    "'{s}' must be a relative path inside the theme folder"
                ))
            } else {
                Ok(v.clone())
            }
        }
        ("text" | "font", PVal::Str(_)) => Ok(v.clone()),
        (kind, other) => Err(format!("a {kind} param cannot take {other:?}")),
    }
}

pub fn resolve(
    chain: &Chain,
    user: &UserSettings,
    variant: Option<&str>,
    palette: Option<&str>,
    revision: u64,
    diags: &mut Vec<Diagnostic>,
) -> Resolved {
    let tid = chain.theme().id.clone();
    let (specs, variants, palettes) = merged(chain);
    let mut warn = |msg: String| {
        diags.push(Diagnostic::warning(code::PARAM_INVALID, &tid, msg).at("theme.toml", 1, 1))
    };

    let mut values: BTreeMap<String, PVal> = BTreeMap::new();
    for (s, _) in &specs {
        match PVal::from_json(&s.default)
            .ok_or_else(|| "default is not a scalar".to_string())
            .and_then(|d| coerce(s, &d))
        {
            Ok(v) => {
                values.insert(s.key.clone(), v);
            }
            Err(e) => warn(format!("param '{}': default: {e}; ignored", s.key)),
        }
    }
    let spec_of = |k: &str| specs.iter().find(|(s, _)| s.key == k).map(|(s, _)| s);
    let layer = |what: &str,
                 id: &str,
                 src: &BTreeMap<String, Json>,
                 values: &mut BTreeMap<String, PVal>,
                 warn: &mut dyn FnMut(String)| {
        for (k, j) in src {
            let Some(spec) = spec_of(k) else {
                warn(format!("{what} '{id}' sets unknown param '{k}'; ignored"));
                continue;
            };
            match PVal::from_json(j)
                .ok_or_else(|| "not a scalar".to_string())
                .and_then(|v| coerce(spec, &v))
            {
                Ok(v) => {
                    values.insert(k.clone(), v);
                }
                Err(e) => warn(format!("param '{k}': {what} '{id}': {e}; ignored")),
            }
        }
    };

    let pick = |want: Option<&str>, ids: Vec<(&str, bool)>| -> String {
        if let Some(w) = want
            && ids.iter().any(|(i, _)| *i == w)
        {
            return w.to_string();
        }
        ids.iter()
            .find(|(_, d)| *d)
            .or(ids.first())
            .map(|(i, _)| i.to_string())
            .unwrap_or_default()
    };
    let variant_id = pick(
        variant.or(user.variant.as_deref()),
        variants
            .iter()
            .map(|v| (v.id.as_str(), v.default))
            .collect(),
    );
    let palette_id = pick(
        palette.or(user.palette.as_deref()),
        palettes
            .iter()
            .map(|(p, _)| (p.id.as_str(), p.default))
            .collect(),
    );

    let mut collected: Vec<String> = vec![];
    if let Some(v) = variants.iter().find(|v| v.id == variant_id) {
        layer("variant", &v.id, &v.params, &mut values, &mut |m| {
            collected.push(m)
        });
    }
    if let Some((p, dir)) = palettes.iter().find(|(p, _)| p.id == palette_id) {
        let mut src = p.values.clone();
        if let Some(f) = &p.file {
            match read_palette_file(dir, f).and_then(|t| toml::from_str::<toml::Table>(&t).ok()) {
                Some(t) => {
                    for (k, v) in t {
                        if let Ok(j) = serde_json::to_value(&v) {
                            src.entry(k).or_insert(j);
                        }
                    }
                }
                None => collected.push(format!("palette '{}': cannot read {f}; ignored", p.id)),
            }
        }
        layer("palette", &p.id, &src, &mut values, &mut |m| {
            collected.push(m)
        });
    }
    let user_json: BTreeMap<String, Json> = user
        .params
        .iter()
        .map(|(k, v)| (k.clone(), v.to_json()))
        .collect();
    layer(
        "user setting",
        "overrides",
        &user_json,
        &mut values,
        &mut |m| collected.push(m),
    );
    for m in collected {
        warn(m);
    }

    let items = specs
        .iter()
        .filter_map(|(s, dir)| {
            values.get(&s.key).map(|v| ResolvedParam {
                spec: s.clone(),
                value: v.clone(),
                dir: dir.clone(),
            })
        })
        .collect();
    let mut scales: Vec<f64> = vec![];
    for t in chain.themes.iter().rev() {
        if !t.manifest.font_scales.is_empty() {
            scales = t.manifest.font_scales.clone();
        }
    }
    let mut fs = user
        .font_scale
        .unwrap_or(1.0)
        .clamp(FONT_SCALE_MIN, FONT_SCALE_MAX);
    if !scales.is_empty() && !scales.iter().any(|s| (s - fs).abs() < 1e-6) {
        fs = scales
            .iter()
            .copied()
            .min_by(|a, b| (a - fs).abs().total_cmp(&(b - fs).abs()))
            .unwrap_or(1.0);
    }
    Resolved {
        items,
        variant: variant_id,
        palette: palette_id,
        font_scale: fs,
        revision,
        variants: variants.clone(),
        palettes: palettes.into_iter().map(|(p, _)| p).collect(),
    }
}

/// Most bytes of a palette file.
const MAX_PALETTE_BYTES: u64 = 64 * 1024;

/// Read a palette file: a plain relative path to a regular file (no link, nothing like
/// /dev/zero) of at most 64 KB inside the theme folder (r22-VL-8).
fn read_palette_file(dir: &Path, f: &str) -> Option<String> {
    let rel = Path::new(f);
    if rel.is_absolute()
        || rel
            .components()
            .any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
        return None;
    }
    let p = dir.join(rel);
    // a link anywhere in the path inside the folder is refused, not only at the end
    let mut cur = dir.to_path_buf();
    for c in rel.components() {
        cur.push(c);
        if std::fs::symlink_metadata(&cur)
            .ok()?
            .file_type()
            .is_symlink()
        {
            return None;
        }
    }
    let md = std::fs::symlink_metadata(&p).ok()?;
    if !md.is_file() || md.len() > MAX_PALETTE_BYTES {
        return None;
    }
    std::fs::read_to_string(p).ok()
}

fn to_value(item: &ResolvedParam) -> Option<Value> {
    Some(match (&item.value, item.spec.kind.as_str()) {
        (PVal::Bool(b), _) => Value::Bool(*b),
        (PVal::Num(n), _) => Value::Number(*n),
        (PVal::Str(s), "color") => Value::Brush(Brush::SolidColor(parse_color(s)?)),
        (PVal::Str(s), "image") => {
            // the path was checked on load; this also refuses a link that leaves the folder
            let root = item.dir.canonicalize().ok()?;
            let full = item.dir.join(s).canonicalize().ok()?;
            if !full.starts_with(&root) {
                return None;
            }
            // the header is read first: the 8192 px limit holds for a parameter image too
            if crate::analyze::image_file_too_big(&full) {
                return None;
            }
            Value::Image(slint::Image::load_from_path(&full).ok()?)
        }
        (PVal::Str(s), _) => Value::String(s.as_str().into()),
    })
}

fn compatible(want: &ValueType, v: &Value) -> bool {
    matches!(
        (want, v),
        (ValueType::Bool, Value::Bool(_))
            | (ValueType::Number, Value::Number(_))
            | (ValueType::String, Value::String(_))
            | (ValueType::Brush, Value::Brush(_))
            | (ValueType::Image, Value::Image(_))
    )
}

/// Which params have a usable target property on a theme (`param-invalid` warnings for the others).
/// 1.9: a param the sources read through `Params.color("key")` and the like needs no property on the
/// root (`reads`, from `tomlcheck::param_reads`): only a param that has neither is ignored.
pub fn check_targets(
    def: &slint_interpreter::ComponentDefinition,
    resolved: &Resolved,
    tid: &str,
    reads: &crate::tomlcheck::ParamReads,
) -> Vec<Diagnostic> {
    let props: BTreeMap<String, ValueType> = def.properties().collect();
    let mut out = vec![];
    for it in &resolved.items {
        let t = it.spec.target();
        match (props.get(t), to_value(it)) {
            (None, _) if reads.reads(&it.spec.key) => {}
            (None, _) => out.push(Diagnostic::warning(code::PARAM_INVALID, tid, format!("param '{}': the Theme root has no property '{t}'; ignored", it.spec.key)).at("theme.toml", 1, 1)),
            (Some(ty), Some(v)) if !compatible(ty, &v) => {
                out.push(Diagnostic::warning(code::PARAM_INVALID, tid, format!("param '{}': property '{t}' has type {ty:?}, a {} param needs a different one; ignored", it.spec.key, it.spec.kind)).at("theme.toml", 1, 1))
            }
            (_, None) => out.push(Diagnostic::warning(code::PARAM_INVALID, tid, format!("param '{}': value cannot be converted; ignored", it.spec.key)).at("theme.toml", 1, 1)),
            _ => {}
        }
    }
    out
}

/// Set every usable param on the Theme root, fill `Params.*`. Safe to call again on a live
/// instance (variant or palette switch): only property writes.
pub fn apply(inst: &ComponentInstance, schema: &ApiSchema, resolved: &Resolved) {
    let def = inst.definition();
    let props: BTreeMap<String, ValueType> = def.properties().collect();
    let mut rows = vec![];
    for it in &resolved.items {
        if let (Some(ty), Some(v)) = (props.get(it.spec.target()), to_value(it))
            && compatible(ty, &v)
        {
            let _ = inst.set_property(it.spec.target(), v);
        }
        let mut r = schema
            .row("Param")
            .set("key", it.spec.key.as_str())
            .set("kind", it.spec.kind.as_str());
        match &it.value {
            PVal::Bool(b) => r = r.set("flag", *b),
            PVal::Num(n) => r = r.set("num", *n).set("text", n.to_string()),
            PVal::Str(s) => {
                r = r.set("text", s.as_str());
                if let Some(c) = parse_color(s).filter(|_| it.spec.kind == "color") {
                    r = r.set("color", c);
                }
            }
        }
        rows.push(r.build());
    }
    let set = |p: &str, v: Value| {
        let _ = inst.set_global_property("Params", p, v);
    };
    set("items", ApiSchema::model(rows));
    set("revision", Value::Number(resolved.revision as f64));
    set("variant", Value::String(resolved.variant.as_str().into()));
    set("palette", Value::String(resolved.palette.as_str().into()));
    set("font-scale", Value::Number(resolved.font_scale));
}

#[cfg(test)]
mod palette_file_tests {
    use super::read_palette_file;

    #[test]
    fn a_palette_file_must_be_a_small_regular_file_inside_the_folder() {
        // r22-VL-8
        let t = tempfile::tempdir().unwrap();
        let d = t.path();
        std::fs::write(d.join("ok.toml"), "accent = \"#fff\"\n").unwrap();
        assert!(read_palette_file(d, "ok.toml").is_some());
        std::os::unix::fs::symlink("/dev/zero", d.join("zero.toml")).unwrap();
        assert!(
            read_palette_file(d, "zero.toml").is_none(),
            "link to /dev/zero"
        );
        std::os::unix::fs::symlink(d.join("ok.toml"), d.join("other.toml")).unwrap();
        assert!(
            read_palette_file(d, "other.toml").is_none(),
            "link to another file"
        );
        std::fs::create_dir(d.join("real")).unwrap();
        std::fs::write(d.join("real/p.toml"), "a = 1").unwrap();
        std::os::unix::fs::symlink(d.join("real"), d.join("lnkdir")).unwrap();
        assert!(
            read_palette_file(d, "lnkdir/p.toml").is_none(),
            "linked folder"
        );
        assert!(read_palette_file(d, "../ok.toml").is_none());
        assert!(read_palette_file(d, "/etc/hostname").is_none());
        std::fs::write(d.join("big.toml"), vec![b'#'; 70 * 1024]).unwrap();
        assert!(read_palette_file(d, "big.toml").is_none(), "over 64 KB");
        assert!(read_palette_file(d, "real").is_none(), "a folder");
    }
}

#[cfg(test)]
mod image_param_tests {
    use super::*;

    #[test]
    fn an_image_parameter_over_the_pixel_limit_is_not_decoded() {
        // r17-TS-4: the same limit as the theme's own assets
        let t = tempfile::tempdir().unwrap();
        let big = t.path().join("big.png");
        image::RgbaImage::new(9000, 1).save(&big).unwrap();
        let small = t.path().join("small.png");
        image::RgbaImage::new(40, 30).save(&small).unwrap();
        assert!(crate::analyze::image_file_too_big(&big));
        assert!(!crate::analyze::image_file_too_big(&small));
        // an SVG claims its size in its root element (r17-TS-4)
        let svg = t.path().join("huge.svg");
        std::fs::write(
            &svg,
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100000\" height=\"100000\"/>",
        )
        .unwrap();
        assert!(crate::analyze::image_file_too_big(&svg));
        let small_svg = t.path().join("ok.svg");
        std::fs::write(
            &small_svg,
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"/>",
        )
        .unwrap();
        assert!(!crate::analyze::image_file_too_big(&small_svg));
        assert!(
            to_value(&ResolvedParam {
                dir: t.path().to_path_buf(),
                value: PVal::Str("huge.svg".into()),
                spec: ParamSpec {
                    key: "bg".into(),
                    label: "Bg".into(),
                    kind: "image".into(),
                    default: serde_json::Value::Null,
                    min: None,
                    max: None,
                    step: None,
                    unit: None,
                    options: vec![],
                    target: None,
                    section: None,
                    help: None,
                    when: None,
                    entrance: None,
                    first: false,
                },
            })
            .is_none()
        );
        let item = |f: &str| ResolvedParam {
            dir: t.path().to_path_buf(),
            value: PVal::Str(f.into()),
            spec: ParamSpec {
                key: "bg".into(),
                label: "Bg".into(),
                kind: "image".into(),
                default: serde_json::Value::Null,
                min: None,
                max: None,
                step: None,
                unit: None,
                options: vec![],
                target: None,
                section: None,
                help: None,
                when: None,
                entrance: None,
                first: false,
            },
        };
        assert!(to_value(&item("big.png")).is_none());
        assert!(matches!(
            to_value(&item("small.png")),
            Some(Value::Image(_))
        ));
    }

    #[test]
    fn a_linked_image_file_or_folder_that_leaves_the_theme_folder_is_not_loaded() {
        // r9-TL-2: the name check passes `link.png` and `lnkdir/x.png`; reading refuses them
        let t = tempfile::tempdir().unwrap();
        let theme = t.path().join("theme");
        let out = t.path().join("out");
        std::fs::create_dir_all(&theme).unwrap();
        std::fs::create_dir_all(&out).unwrap();
        image::RgbaImage::new(7, 7)
            .save(out.join("outside.png"))
            .unwrap();
        image::RgbaImage::new(5, 5)
            .save(theme.join("mine.png"))
            .unwrap();
        std::os::unix::fs::symlink(out.join("outside.png"), theme.join("link.png")).unwrap();
        std::os::unix::fs::symlink(&out, theme.join("lnkdir")).unwrap();
        let item = |f: &str| ResolvedParam {
            dir: theme.clone(),
            value: PVal::Str(f.into()),
            spec: ParamSpec {
                key: "logo".into(),
                label: "Logo".into(),
                kind: "image".into(),
                default: serde_json::Value::Null,
                min: None,
                max: None,
                step: None,
                unit: None,
                options: vec![],
                target: None,
                section: None,
                help: None,
                when: None,
                entrance: None,
                first: false,
            },
        };
        assert!(to_value(&item("link.png")).is_none(), "linked file");
        assert!(
            to_value(&item("lnkdir/outside.png")).is_none(),
            "linked folder"
        );
        match to_value(&item("mine.png")) {
            Some(Value::Image(i)) => assert_eq!((i.size().width, i.size().height), (5, 5)),
            other => panic!("control: {other:?}"),
        }
    }
}
