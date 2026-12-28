//! The built-in sources: Lutris playtime and last played, and the size of the game's folder.
//! They implement the same `MetadataSource` trait as an extension.

use super::*;

/// What the Lutris database knows about a game (the app fills this from `lco_core::library`).
#[derive(Debug, Clone, Default)]
pub struct LutrisFacts {
    pub playtime_hours: f64,
    pub lastplayed: Option<i64>,
}

/// Finds the Lutris facts of a game.
pub type LutrisLookup = Arc<dyn Fn(&GameRef) -> Option<LutrisFacts> + Send + Sync>;

/// Lutris-DB playtime and last played, through the same trait as any extension.
pub struct LutrisSource {
    pub lookup: LutrisLookup,
}

/// The date of a unix time in the user's time zone (a game played at 00:30 local time is
/// shown with that day, not the day before).
fn local_date(unix: i64) -> String {
    let t = unix as libc::time_t;
    // SAFETY: localtime_r writes only into the tm we give it; a null result means "no answer".
    let tm = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&t, &mut tm).is_null() {
            return iso_date(unix);
        }
        tm
    };
    format!(
        "{:04}-{:02}-{:02}",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday
    )
}

fn iso_date(unix: i64) -> String {
    let (y, m, d) = lco_base::civil_from_days(unix.div_euclid(86_400));
    format!("{y:04}-{m:02}-{d:02}")
}

impl MetadataSource for LutrisSource {
    fn id(&self) -> &str {
        "lutris"
    }
    fn priority(&self) -> i64 {
        100
    }
    fn ttl_s(&self) -> i64 {
        30
    }
    /// A local source is cheap to ask again: "nothing yet" must not hide a game for a day.
    fn negative_ttl_s(&self) -> i64 {
        30
    }
    fn fields(&self) -> Vec<String> {
        vec!["playtime".into(), "last_played".into()]
    }
    fn wants(&self, game: &GameRef, _: &BTreeMap<String, String>) -> bool {
        game.ids.contains_key("lutris_id")
    }
    fn fetch(&self, req: &MetaRequest, _: Option<&AtomicBool>) -> Result<MetaAnswer, SourceError> {
        let Some(f) = (self.lookup)(&req.game) else {
            return Err(SourceError::NotFound);
        };
        let mut a = MetaAnswer::default();
        // 0 hours with no last-played date means "never played / unknown", not "0 h"
        if f.playtime_hours > 0.0 {
            a.fields.insert(
                "playtime".into(),
                FieldValue {
                    value: json!((f.playtime_hours * 3600.0).round()),
                    kind: Some("duration".into()),
                    ..Default::default()
                },
            );
        }
        if let Some(t) = f.lastplayed.filter(|t| *t > 0) {
            a.fields.insert(
                "last_played".into(),
                FieldValue {
                    value: json!(local_date(t)),
                    kind: Some("date".into()),
                    as_of: Some(t),
                    ..Default::default()
                },
            );
        }
        if a.fields.is_empty() {
            a.not_found = true;
        }
        Ok(a)
    }
}

/// Size of the install folder, computed locally. No made-up numbers: a folder that is missing
/// or too large to scan in budget gives no value.
pub struct DiskSizeSource;

pub const DISK_SCAN_MAX_ENTRIES: usize = 300_000;

/// The result of measuring a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirSize {
    pub bytes: u64,
    /// Why `bytes` is only "at least": a subfolder that could not be read, or a scan that was
    /// stopped. `None` when the figure is exact (the size of the files in the folder, as `du`
    /// counts: symbolic links are not followed, hard links count once).
    pub partial: Option<&'static str>,
    /// The scan ended early (too many entries or out of time): worth caching for a long time,
    /// because measuring again would end the same way.
    pub stopped: bool,
}

/// Add up the file sizes under `root`. Symbolic links are not followed (as `du`), a file with
/// several hard links is counted once, and a subfolder that cannot be read is skipped (the
/// result then says it is a lower bound). `Err` only when `root` itself cannot be read.
pub fn dir_size(
    root: &std::path::Path,
    max_entries: usize,
    deadline: std::time::Instant,
) -> Result<DirSize, String> {
    use std::os::unix::fs::MetadataExt;
    let mut out = DirSize {
        bytes: 0,
        partial: None,
        stopped: false,
    };
    let mut seen = 0usize;
    let mut links: std::collections::HashSet<(u64, u64)> = Default::default();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        let rd = match std::fs::read_dir(&d) {
            Ok(rd) => rd,
            Err(e) if d == root => return Err(e.to_string()),
            Err(_) => {
                out.partial.get_or_insert("some folders could not be read");
                continue;
            }
        };
        for e in rd.flatten() {
            seen += 1;
            if seen > max_entries {
                out.partial = Some("it has too many files to count");
                out.stopped = true;
                return Ok(out);
            }
            if std::time::Instant::now() > deadline {
                out.partial = Some("counting took too long");
                out.stopped = true;
                return Ok(out);
            }
            let Ok(ft) = e.file_type() else { continue };
            // like `du`: a symbolic link takes no room of its own and is not followed
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                stack.push(e.path());
            } else if let Ok(md) = e.metadata() {
                if md.nlink() > 1 && !links.insert((md.dev(), md.ino())) {
                    continue;
                }
                out.bytes += md.len();
            }
        }
    }
    Ok(out)
}

impl DiskSizeSource {
    /// [`MetadataSource::fetch`] with the entry cap chosen (the real one is
    /// [`DISK_SCAN_MAX_ENTRIES`]; tests use a small one to reach the "scan stopped" answer).
    pub fn fetch_limited(
        &self,
        req: &MetaRequest,
        max_entries: usize,
    ) -> Result<MetaAnswer, SourceError> {
        let dir = req.game.dir.as_deref().ok_or(SourceError::NotFound)?;
        let p = std::path::Path::new(dir);
        if !p.is_dir() {
            return Err(SourceError::NotFound);
        }
        let r = dir_size(
            p,
            max_entries,
            std::time::Instant::now() + std::time::Duration::from_secs(5),
        )
        .map_err(|e| SourceError::Unavailable(format!("the folder cannot be read: {e}")))?;
        let mut a = MetaAnswer::default();
        // a lower bound is shown as "at least": never an exact-looking figure that is too low
        let text = match r.partial {
            None => human_bytes(r.bytes),
            Some(why) => format!("at least {} ({why})", human_bytes(r.bytes)),
        };
        a.fields.insert(
            "disk_size".into(),
            FieldValue {
                value: json!(r.bytes),
                kind: Some("number".into()),
                text: Some(text),
                ..Default::default()
            },
        );
        if r.stopped {
            // measuring again would end the same way: keep this for hours, not an hour
            a.ttl_s = Some(6 * 3600);
        }
        Ok(a)
    }
}

impl MetadataSource for DiskSizeSource {
    fn id(&self) -> &str {
        "disk-size"
    }
    fn priority(&self) -> i64 {
        90
    }
    fn ttl_s(&self) -> i64 {
        3600
    }
    fn negative_ttl_s(&self) -> i64 {
        30
    }
    fn fields(&self) -> Vec<String> {
        vec!["disk_size".into()]
    }
    fn wants(&self, game: &GameRef, _: &BTreeMap<String, String>) -> bool {
        game.installed && game.dir.is_some()
    }
    fn fetch(&self, req: &MetaRequest, _: Option<&AtomicBool>) -> Result<MetaAnswer, SourceError> {
        self.fetch_limited(req, DISK_SCAN_MAX_ENTRIES)
    }
}

pub fn human_bytes(n: u64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i < U.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{n} B")
    } else {
        format!("{v:.1} {}", U[i])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_dates() {
        assert_eq!(iso_date(0), "1970-01-01");
        assert_eq!(iso_date(1_795_312_345), "2026-11-22");
        assert_eq!(iso_date(951_782_400), "2000-02-29");
        assert_eq!(iso_date(4_107_542_400), "2100-03-01");
        assert_eq!(iso_date(-86_400), "1969-12-31");
        assert_eq!(iso_date(-2_203_891_200), "1900-03-01");
    }

    unsafe extern "C" {
        fn tzset();
    }

    #[test]
    fn last_played_uses_the_local_zone() {
        // 2026-11-21 23:30 UTC. At UTC+14 that is already the 22nd; at UTC-10 still the 21st.
        let t = 1_795_303_800;
        assert_eq!(iso_date(t), "2026-11-21");
        let old = std::env::var("TZ").ok();
        // SAFETY: only this test changes TZ, and it puts it back
        unsafe {
            std::env::set_var("TZ", "UTC-14");
            tzset();
        }
        let east = local_date(t);
        unsafe {
            std::env::set_var("TZ", "UTC+10");
            tzset();
        }
        let west = local_date(t);
        unsafe {
            match old {
                Some(v) => std::env::set_var("TZ", v),
                None => std::env::remove_var("TZ"),
            }
            tzset();
        }
        assert_eq!(east, "2026-11-22");
        assert_eq!(west, "2026-11-21");
    }

    #[test]
    fn bytes() {
        assert_eq!(human_bytes(10), "10 B");
        assert_eq!(human_bytes(1536), "1.5 KB");
        assert_eq!(human_bytes(6_700_000_000), "6.2 GB");
    }
}
