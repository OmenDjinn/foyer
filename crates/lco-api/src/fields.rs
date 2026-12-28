//! Field models: building the ordered `[Field]` of a game, with the "never show made-up values"
//! rule built into the constructors. A field with no real value is `unknown` (or `loading`), never
//! an empty string or a zero.
//!
//! `text`, `number` and `progress_bar` are primitives: they only refuse an empty value. The
//! typed constructors (`duration`, `size`, `date`, `tier`, `controller`, `edition`, `modes`) hold
//! the unknown rules of the fields the base theme shows: a missing duration is not "0 h", a date
//! is written in UTC so a release date does not move a day with the time zone, a standard
//! edition is not a marker. Whoever fills a field builds it with one of these.

use super::mirror::Field;
use std::collections::HashMap;

/// Groups a theme is expected to know. Anything else goes to its generic details list.
pub const KNOWN_GROUPS: &[&str] = &[
    "badges",
    "stats",
    "details",
    "about",
    "system",
    "achievements",
    "links",
];

/// `value`
pub const STATE_VALUE: &str = "value";
/// `loading`
pub const STATE_LOADING: &str = "loading";
/// `unknown`
pub const STATE_UNKNOWN: &str = "unknown";

impl Field {
    fn base(key: &str, label: &str, kind: &str, group: &str) -> Field {
        Field {
            key: key.into(),
            label: label.into(),
            kind: kind.into(),
            group: group.into(),
            progress: -1.0,
            state: STATE_UNKNOWN.into(),
            ..Default::default()
        }
    }

    /// A text-like field. An empty (or whitespace) text yields an `unknown` field: the host never
    /// fills defaults.
    pub fn text(key: &str, label: &str, kind: &str, group: &str, text: &str) -> Field {
        let mut f = Field::base(key, label, kind, group);
        if !text.trim().is_empty() {
            f.state = STATE_VALUE.into();
            f.text = text.to_string();
        }
        f
    }

    /// A numeric field of the given `kind` (`number`, `duration`, `size`, ...): `num` for bars
    /// and sorting, `text` the formatted display. A non-finite number or an empty text gives an
    /// `unknown` field.
    pub fn number(key: &str, label: &str, kind: &str, group: &str, num: f32, text: &str) -> Field {
        let mut f = Field::base(key, label, kind, group);
        if num.is_finite() && !text.trim().is_empty() {
            f.state = STATE_VALUE.into();
            f.num = num;
            f.text = text.to_string();
        }
        f
    }

    /// A progress bar field, 0..1. Out-of-range values are clamped; NaN gives `unknown`.
    #[cfg(any(test, feature = "test-support"))]
    pub fn progress_bar(key: &str, label: &str, group: &str, frac: f32, text: &str) -> Field {
        let mut f = Field::base(key, label, "progress", group);
        if frac.is_finite() {
            f.state = STATE_VALUE.into();
            f.progress = frac.clamp(0.0, 1.0);
            f.num = f.progress;
            f.text = text.to_string();
        }
        f
    }

    /// A duration in seconds. `None`, a negative number, or (with `zero_is_unknown`) zero gives
    /// `unknown`: a source that has no time for a game must not show "0 h". `num` is hours.
    pub fn duration(
        key: &str,
        label: &str,
        group: &str,
        secs: Option<i64>,
        zero_is_unknown: bool,
    ) -> Field {
        match secs {
            Some(s) if s > 0 || (s == 0 && !zero_is_unknown) => {
                let hours = s as f32 / 3600.0;
                let text = if s < 3600 {
                    format!("{} min", s / 60)
                } else if (hours - hours.round()).abs() < 0.05 {
                    format!("{} h", hours.round() as i64)
                } else {
                    format!("{hours:.1} h")
                };
                Field::number(key, label, "duration", group, hours, &text)
            }
            _ => Field::unknown(key, label, "duration", group),
        }
    }

    /// A size in bytes ("12.4 GB", binary units). `None` or zero gives `unknown`.
    pub fn size(key: &str, label: &str, group: &str, bytes: Option<u64>) -> Field {
        const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
        match bytes {
            Some(b) if b > 0 => {
                let (mut v, mut i) = (b as f64, 0);
                while v >= 1024.0 && i < U.len() - 1 {
                    v /= 1024.0;
                    i += 1;
                }
                let text = if i == 0 {
                    format!("{b} B")
                } else {
                    format!("{v:.1} {}", U[i])
                };
                Field::number(key, label, "size", group, b as f32, &text)
            }
            _ => Field::unknown(key, label, "size", group),
        }
    }

    /// A calendar date from unix seconds, written `YYYY-MM-DD` in UTC (never the local zone: a
    /// release date must not move with the viewer). `None` gives `unknown`.
    pub fn date(key: &str, label: &str, group: &str, unix: Option<i64>) -> Field {
        let Some(t) = unix else {
            return Field::unknown(key, label, "date", group);
        };
        let (y, m, d) = lco_base::civil_from_days(t.div_euclid(86_400));
        let mut f = Field::text(key, label, "date", group, &format!("{y:04}-{m:02}-{d:02}"));
        f.num = t as f32;
        f
    }

    /// A ProtonDB tier. Only the known tiers are values; "pending", empty or anything else is
    /// `unknown`. `raw` keeps the lowercase tier for colours and icons.
    #[cfg(any(test, feature = "test-support"))]
    pub fn tier(key: &str, label: &str, group: &str, tier: &str) -> Field {
        let t = tier.trim().to_lowercase();
        if !["platinum", "gold", "silver", "bronze", "borked"].contains(&t.as_str()) {
            return Field::unknown(key, label, "tier", group);
        }
        let mut f = Field::text(key, label, "tier", group, &capitalise(&t));
        f.raw = t;
        f
    }

    /// Controller support: `full`, `partial` or `none`; anything else is `unknown`.
    pub fn controller(key: &str, label: &str, group: &str, support: &str) -> Field {
        let (text, raw) = match support.trim().to_lowercase().as_str() {
            "full" => ("Full", "full"),
            "partial" => ("Partial", "partial"),
            "none" => ("None", "none"),
            _ => return Field::unknown(key, label, "controller", group),
        };
        let mut f = Field::text(key, label, "controller", group, text);
        f.raw = raw.into();
        f
    }

    /// The edition marker only ("Deluxe Edition"). Empty or "standard" is not a marker: the
    /// field is `unknown`, so a theme shows nothing.
    pub fn edition(key: &str, label: &str, group: &str, marker: &str) -> Field {
        let m = marker.trim();
        if m.is_empty()
            || m.eq_ignore_ascii_case("standard")
            || m.eq_ignore_ascii_case("standard edition")
        {
            return Field::unknown(key, label, "edition", group);
        }
        Field::text(key, label, "edition", group, m)
    }

    /// Game modes ("Single-player", "Co-op"): empty entries are dropped, none left is `unknown`.
    pub fn modes(key: &str, label: &str, group: &str, modes: &[&str]) -> Field {
        let items: Vec<String> = modes
            .iter()
            .map(|m| m.trim())
            .filter(|m| !m.is_empty())
            .map(String::from)
            .collect();
        let mut f = Field::text(key, label, "modes", group, &items.join(", "));
        if f.has_value() {
            f.items = items;
        }
        f
    }

    /// A field whose value is on its way.
    pub fn loading(key: &str, label: &str, kind: &str, group: &str) -> Field {
        let mut f = Field::base(key, label, kind, group);
        f.state = STATE_LOADING.into();
        f
    }

    /// A field no source could fill.
    pub fn unknown(key: &str, label: &str, kind: &str, group: &str) -> Field {
        Field::base(key, label, kind, group)
    }

    /// Where the value came from ("steam-local", "Steam, 2 days ago").
    pub fn with_source(mut self, source: &str, provenance: &str) -> Field {
        self.source = source.into();
        self.provenance = provenance.into();
        self
    }

    /// When the value was read from its source (unix seconds). The host turns it into an age
    /// when it pushes (`stamp_ages`), so the text is never older than the clock says.
    pub fn with_as_of(mut self, secs: i64) -> Field {
        self.as_of_s = secs.clamp(-1, i64::from(i32::MAX)) as i32;
        self
    }

    /// Display order inside the group.
    pub fn ordered(mut self, order: i32) -> Field {
        self.order = order;
        self
    }

    /// Mark as shown from the cache while the source is unreachable.
    pub fn stale(mut self) -> Field {
        self.stale = true;
        self
    }

    /// Mark as set by the user.
    pub fn overridden(mut self) -> Field {
        self.overridden = true;
        self
    }

    /// Accent colour from the source.
    pub fn colored(mut self, c: slint::Color) -> Field {
        self.color = c;
        self.has_color = true;
        self
    }

    /// Link target, opened through Actions.
    pub fn with_url(mut self, url: &str) -> Field {
        self.url = url.into();
        self
    }

    /// Does it carry a real value?
    pub fn has_value(&self) -> bool {
        self.state == STATE_VALUE
    }
}

#[cfg(any(test, feature = "test-support"))]
fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

/// "just now", "5 min ago", "3 hours ago", "2 days ago", "4 months ago", "2 years ago".
pub fn format_age(now: i64, then: i64) -> String {
    let d = (now - then).max(0);
    let (n, unit) = match d {
        0..=59 => return "just now".into(),
        60..=3599 => (d / 60, "min"),
        3600..=86_399 => (d / 3600, "hour"),
        86_400..=2_591_999 => (d / 86_400, "day"),
        2_592_000..=31_535_999 => (d / 2_592_000, "month"),
        _ => (d / 31_536_000, "year"),
    };
    let plural = if n == 1 || unit == "min" { "" } else { "s" };
    format!("{n} {unit}{plural} ago")
}

/// Put the age into `provenance` of every field that has a source label and an `as_of_s`:
/// "Steam" becomes "Steam, 2 days ago". Called once per push on freshly built fields (the label
/// is what `with_source` was given, so calling it twice would repeat the age).
pub fn stamp_ages(fields: &mut [Field], now: i64) {
    for f in fields {
        if f.as_of_s >= 0 && !f.provenance.is_empty() {
            f.provenance = format!(
                "{}, {}",
                f.provenance,
                format_age(now, i64::from(f.as_of_s))
            );
        }
    }
}

/// The ordered fields of one game.
#[derive(Debug, Clone, Default)]
pub struct FieldSet {
    by_key: HashMap<String, Field>,
    /// Rank and `as_of` of the stored field (see `put_from`).
    meta: HashMap<String, (i32, i64)>,
}

/// How much a source is trusted for a field. A higher rank replaces a lower one; at the same rank
/// the newer `as_of` (seconds, 0 = unknown) wins.
pub fn source_priority(source: &str) -> i32 {
    match source {
        "" => 0,
        "lutris" => 10,
        _ => 20,
    }
}

impl FieldSet {
    /// An empty set.
    pub fn new() -> FieldSet {
        FieldSet::default()
    }

    /// Add a field. Rules: a user override always wins; a real value never gets replaced by an
    /// `unknown` or `loading` one (late or failed sources must not erase good data); otherwise
    /// the later field wins.
    ///
    /// The rank comes from the field's `source` (`source_priority`), the freshness is unknown.
    pub fn put(&mut self, f: Field) {
        let rank = source_priority(&f.source);
        self.put_from(f, rank, 0);
    }

    /// `put` with an explicit source rank and `as_of` (unix seconds the value was read, 0 when
    /// unknown). Beyond the `put` rules: a lower rank never replaces a higher one when both have
    /// a value; at the same rank an older `as_of` never replaces a newer one; a stale field never
    /// replaces a fresh one.
    pub fn put_from(&mut self, f: Field, rank: i32, as_of: i64) {
        if let Some(old) = self.by_key.get(&f.key) {
            let (orank, oas) = self.meta.get(&f.key).copied().unwrap_or((0, 0));
            let both = old.has_value() && f.has_value();
            let keep = (old.overridden && !f.overridden)
                || (old.has_value() && !f.has_value() && !f.overridden)
                || (both && !f.overridden && rank < orank)
                || (both && !f.overridden && rank == orank && as_of < oas)
                || (both && !f.overridden && f.stale && !old.stale);
            if keep {
                return;
            }
        }
        self.meta.insert(f.key.clone(), (rank, as_of));
        self.by_key.insert(f.key.clone(), f);
    }

    /// Make sure these keys exist, as `unknown` when no source gave them (so a theme can show
    /// an em dash without reflowing).
    #[cfg(any(test, feature = "test-support"))]
    pub fn ensure(&mut self, keys: &[(&str, &str, &str, &str)]) {
        for (key, label, kind, group) in keys {
            self.by_key
                .entry((*key).to_string())
                .or_insert_with(|| Field::unknown(key, label, kind, group));
        }
    }

    /// The fields in display order: known groups first in `KNOWN_GROUPS` order, other groups
    /// after (alphabetical), then by `order`, then by key.
    pub fn into_vec(self) -> Vec<Field> {
        let mut v: Vec<Field> = self.by_key.into_values().collect();
        v.sort_by(|a, b| {
            let ga = group_rank(&a.group);
            let gb = group_rank(&b.group);
            ga.cmp(&gb)
                .then(a.order.cmp(&b.order))
                .then(a.key.cmp(&b.key))
        });
        v
    }
}

fn group_rank(g: &str) -> (usize, String) {
    match KNOWN_GROUPS.iter().position(|k| *k == g) {
        Some(i) => (i, String::new()),
        None => (KNOWN_GROUPS.len(), g.to_string()),
    }
}

/// Fields of one group, in order (for Rust-side tests and the hint of what a theme does).
#[cfg(any(test, feature = "test-support"))]
pub fn in_group<'a>(fields: &'a [Field], group: &str) -> Vec<&'a Field> {
    fields.iter().filter(|f| f.group == group).collect()
}

/// Fields whose group no theme is guaranteed to know: they go to the generic details list.
#[cfg(any(test, feature = "test-support"))]
pub fn unknown_group(fields: &[Field]) -> Vec<&Field> {
    fields
        .iter()
        .filter(|f| !KNOWN_GROUPS.contains(&f.group.as_str()))
        .collect()
}

#[cfg(test)]
#[path = "fields_tests.rs"]
mod tests;
