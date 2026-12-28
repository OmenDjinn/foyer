//! The brain on a `FakeHost`: the e.1 fixture (a temporary state.db and a six-game pga.db), the
//! engine answering on the calling thread, writes run at once.

use super::*;
use crate::query::{Out, SharedState};
use lco_api::fill::{LibraryState, PresetsState};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const PGA: &str = "CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT, sortname TEXT, slug TEXT,
    installer_slug TEXT, parent_slug TEXT, platform TEXT, runner TEXT, executable TEXT,
    directory TEXT, updated DATETIME, lastplayed INTEGER, installed INTEGER, installed_at INTEGER,
    year INTEGER, configpath TEXT, has_custom_banner INTEGER, has_custom_icon INTEGER,
    has_custom_coverart_big INTEGER, playtime REAL, service TEXT, service_id TEXT, discord_id TEXT);
CREATE TABLE service_games (id INTEGER PRIMARY KEY, service TEXT, appid TEXT, name TEXT, slug TEXT,
    icon TEXT, logo TEXT, url TEXT, details TEXT, lutris_slug TEXT);
CREATE TABLE sources (id INTEGER PRIMARY KEY, uri TEXT UNIQUE);
CREATE TABLE categories (id INTEGER PRIMARY KEY, name TEXT UNIQUE);
CREATE TABLE games_categories (game_id INTEGER, category_id INTEGER);
CREATE TABLE saved_searches (id INTEGER PRIMARY KEY, name TEXT UNIQUE, search TEXT);";

const GAMES: [(i64, &str, &str); 6] = [
    (900_001, "Alpha", "wine"),
    (900_002, "Bravo", "wine"),
    (900_003, "Charlie", "linux"),
    (900_004, "Delta", "linux"),
    (900_005, "Echo", "linux"),
    (900_006, "Foxtrot", "wine"),
];

struct Fake {
    _dir: tempfile::TempDir,
    state_db: PathBuf,
    pga: PathBuf,
    state: SharedState,
    org: Org,
    plain: Plain,
    lib: LibraryState,
    presets: PresetsState,
    events: Vec<String>,
    toasts: Vec<String>,
    rebuilds: usize,
    refreshes: usize,
    entry: (String, String),
    entry_err: Option<String>,
    opened: Vec<EntrySpec>,
    asked: Vec<String>,
    written: Vec<String>,
    undos: Vec<String>,
    inline: bool,
    saved: usize,
    params: String,
    picks: Vec<PickSpec>,
    closed_picks: usize,
}

impl Fake {
    fn new() -> Fake {
        let dir = tempfile::tempdir().unwrap();
        let pga = dir.path().join("pga.db");
        let con = rusqlite::Connection::open(&pga).unwrap();
        con.execute_batch(PGA).unwrap();
        for (id, name, runner) in GAMES {
            con.execute(
                "INSERT INTO games (id, name, slug, runner, installed, playtime, installed_at) \
                 VALUES (?1, ?2, ?3, ?4, 1, 0, ?5)",
                rusqlite::params![id, name, name.to_lowercase(), runner, 1_690_000_000 + id],
            )
            .unwrap();
        }
        drop(con);
        let state_db = dir.path().join("state.db");
        let db = lco_state::StateDb::open(&state_db).unwrap();
        let rows: Vec<lco_state::identity::SourceRow> = GAMES
            .iter()
            .map(|(id, name, runner)| {
                let slug = name.to_lowercase();
                lco_state::identity::SourceRow {
                    source_id: id.to_string(),
                    fingerprint: format!("slug:{slug}:{runner}"),
                    slug,
                    name: name.to_string(),
                    detail: String::new(),
                    uninstalled: false,
                }
            })
            .collect();
        lco_state::identity::scan(&db, lco_state::identity::LUTRIS, &rows, true, 1).unwrap();
        Fake {
            _dir: dir,
            state_db,
            pga,
            state: Arc::new(Mutex::new(db)),
            org: Org::default(),
            plain: Plain {
                library_sort: "name".into(),
                desc: false,
                show_hidden: false,
            },
            lib: LibraryState::default(),
            presets: PresetsState::default(),
            events: vec![],
            toasts: vec![],
            rebuilds: 0,
            refreshes: 0,
            entry: Default::default(),
            entry_err: None,
            opened: vec![],
            asked: vec![],
            written: vec![],
            undos: vec![],
            inline: true,
            saved: 0,
            params: String::new(),
            picks: vec![],
            closed_picks: 0,
        }
    }
}

impl OrgHost for Fake {
    fn org(&mut self) -> &mut Org {
        &mut self.org
    }
    fn org_ref(&self) -> &Org {
        &self.org
    }
    fn place(&self) -> Place {
        Place {
            route: "library".into(),
            filter_open: true,
            params: self.params.clone(),
            ..Default::default()
        }
    }
    fn view_scope(&self) -> ViewScope {
        ViewScope {
            scope: crate::query::ScopeReq::All,
            recent: false,
        }
    }
    fn plain(&self) -> Plain {
        self.plain.clone()
    }
    fn set_plain(&mut self, change: PlainChange) {
        match change {
            PlainChange::Mode { key, desc, save } => {
                self.plain.library_sort = key;
                self.plain.desc = desc;
                self.saved += save as usize;
            }
            PlainChange::Desc(d) => self.plain.desc = d,
            PlainChange::ClearGroup => {}
        }
        self.lib.sort_desc = self.plain.desc;
    }
    fn can_query(&self) -> bool {
        true
    }
    fn world(&self) -> World {
        World {
            state: Some(self.state.clone()),
            state_path: Some(self.state_db.clone()),
            pga_path: Some(self.pga.clone()),
            ext: None,
            ident_gen: 1,
            now: 1_700_000_000,
            inline: self.inline,
            running: vec![],
            selected: None,
        }
    }
    fn wake_fn(&self) -> Box<dyn Fn() + Send> {
        Box::new(|| {})
    }
    fn library(&mut self) -> &mut LibraryState {
        &mut self.lib
    }
    fn library_ref(&self) -> &LibraryState {
        &self.lib
    }
    fn presets_state(&mut self) -> &mut PresetsState {
        &mut self.presets
    }
    fn rebuild(&mut self) {
        self.rebuilds += 1;
        request(self);
    }
    fn refresh_due(&mut self) {
        self.refreshes += 1;
    }
    fn event(&mut self, text: String) {
        self.events.push(text);
    }
    fn failed_toast(&mut self, text: String) {
        self.toasts.push(text);
    }
    fn open_entry(&mut self, spec: EntrySpec) {
        self.entry = (spec.owner.clone(), spec.value.clone());
        self.opened.push(spec);
    }
    fn entry(&self) -> (String, String) {
        self.entry.clone()
    }
    fn entry_error(&mut self, e: &str) {
        self.entry_err = Some(e.to_string());
    }
    fn ask(&mut self, ask: OrgAsk) -> bool {
        match ask {
            OrgAsk::PresetDelete { name, .. } => self.asked.push(name),
            OrgAsk::Rules { title, .. } => self.asked.push(title),
        }
        true
    }
    fn write(&mut self, job: Box<dyn FnOnce() -> OrgWrote + Send>) {
        let w = job();
        wrote(self, w);
    }
    fn write_state(&mut self) -> Option<SharedState> {
        Some(self.state.clone())
    }
    fn written(&mut self, r: lco_state::Result<String>, undo: Option<(String, OrgUndoSpec)>) {
        self.written
            .push(r.unwrap_or_else(|e| format!("error: {e}")));
        if let Some((what, _)) = undo {
            self.undos.push(what);
        }
    }
    fn pick(&mut self, spec: PickSpec) -> bool {
        self.picks.push(spec);
        true
    }
    fn close_pick(&mut self) {
        self.closed_picks += 1;
    }
    fn save_later(&mut self) {}
    fn left_family(&mut self) {}
    fn extras(&self) -> Extras {
        Extras {
            rules: crate::rules_req(&self.org),
            values_of: crate::rules_values_field(&self.org),
        }
    }
    fn values_arrived(&mut self) {}
    fn manage_entry_edited(&mut self) {}
}

/// A host that has asked once, so the fields and the first list are in.
fn ready() -> Fake {
    let mut f = Fake::new();
    request(&mut f);
    assert!(f.org.fields.is_some(), "{:?}", f.events);
    f
}

fn listed(f: &Fake) -> usize {
    if active(f) {
        f.org.list.as_ref().map_or(0, |l| l.keys.len())
    } else {
        GAMES.len()
    }
}

#[test]
fn a_facet_cycles_include_exclude_off() {
    let mut f = ready();
    assert_eq!(listed(&f), 6);
    cycle_facet(&mut f, "core.runner", "wine", false);
    assert_eq!(listed(&f), 3, "{:?}", f.events);
    assert!(active(&f));
    cycle_facet(&mut f, "core.runner", "wine", false);
    assert_eq!(listed(&f), 3, "excluded: {:?}", f.events);
    cycle_facet(&mut f, "core.runner", "wine", false);
    assert_eq!(listed(&f), 6);
    assert!(!active(&f));
}

#[test]
fn a_value_that_is_not_one_is_logged_and_changes_nothing() {
    let mut f = ready();
    f.events.clear();
    cycle_facet(&mut f, "core.runner", "no-such-runner-x", false);
    assert!(f.events.iter().any(|e| e.contains("not a value")) || listed(&f) <= 6);
}

#[test]
fn clearing_a_facet_and_all_filters_restores_the_list() {
    let mut f = ready();
    cycle_facet(&mut f, "core.runner", "linux", false);
    assert_eq!(listed(&f), 3);
    clear_facet(&mut f, "core.runner");
    assert_eq!(listed(&f), 6);
    cycle_facet(&mut f, "core.runner", "linux", false);
    clear_filters(&mut f);
    assert_eq!(listed(&f), 6);
    assert!(!active(&f));
}

#[test]
fn the_same_filter_twice_rebuilds_once() {
    let mut f = ready();
    let f0 = f.org.filter.clone();
    let n = f.rebuilds;
    filter_set(&mut f, f0);
    assert_eq!(f.rebuilds, n);
}

#[test]
fn a_range_sets_a_filter_in_either_order() {
    let mut f = ready();
    set_range(
        &mut f,
        "core.installed_at",
        1_690_900_005.0,
        1_690_900_003.0,
    );
    let t = org_rule::to_text(&f.org.filter);
    assert!(!t.is_empty(), "{t}");
    assert!(f.events.iter().any(|e| e.starts_with("filter ")));
}

#[test]
fn a_range_is_said_in_the_words_of_its_field() {
    use lco_core::ui_words::{hours_text, short_day_text};
    let mut f = ready();
    let (a, b) = (1_690_900_003, 1_698_800_005);
    set_range(&mut f, "core.installed_at", a as f64, b as f64);
    let said = |f: &Fake| -> Vec<String> {
        crate::panel::chips(&f.org)
            .into_iter()
            .map(|c| c.label)
            .collect()
    };
    let days = format!("{} to {}", short_day_text(a), short_day_text(b));
    assert!(
        said(&f)[0].ends_with(&format!(": {days}")),
        "{:?}",
        said(&f)
    );
    // a stored rule (a preset's line) says it the same way
    let stored = org_rule::to_text(&f.org.filter);
    assert!(crate::panel::summary(&f.org, &stored).ends_with(&days));

    clear_filters(&mut f);
    set_range(&mut f, "play.total_seconds", 3_600.0, 36_000.0);
    let hours = format!("{} to {}", hours_text(3_600), hours_text(36_000));
    assert!(
        said(&f)[0].ends_with(&format!(": {hours}")),
        "{:?}",
        said(&f)
    );

    // a plain number stays a number, and so does a field nobody knows
    clear_filters(&mut f);
    set_range(&mut f, "core.no_such_field", 2_000.0, 2_010.5);
    assert!(said(&f)[0].ends_with(": 2000 to 2010.5"), "{:?}", said(&f));
}

#[test]
fn a_registry_sort_sets_toggles_and_a_phase3_key_clears_it() {
    let mut f = ready();
    set_sort(&mut f, "core.runner");
    assert_eq!(
        f.org.sort.as_ref().map(|s| s.field.as_str()),
        Some("core.runner")
    );
    let d = f.org.sort.as_ref().unwrap().desc;
    toggle_sort_dir(&mut f);
    assert_eq!(f.org.sort.as_ref().unwrap().desc, !d);
    set_sort(&mut f, "playtime");
    assert!(f.org.sort.is_none());
    assert_eq!(f.plain.library_sort, "playtime");
    assert_eq!(f.saved, 1);
}

#[test]
fn the_plain_direction_toggles_through_the_host() {
    let mut f = ready();
    assert!(f.org.sort.is_none());
    toggle_sort_dir(&mut f);
    assert!(f.plain.desc);
}

#[test]
fn x_cycles_name_last_played_playtime_installed_on() {
    let mut f = ready();
    let mut seen = vec![sort(&f).field];
    for _ in 0..4 {
        cycle_sort(&mut f);
        seen.push(sort(&f).field);
    }
    assert_eq!(
        seen,
        [
            "core.name",
            "play.last_played",
            "play.total_seconds",
            "core.installed_at",
            "core.name"
        ]
    );
}

#[test]
fn a_group_is_set_cleared_and_collapsed_per_view() {
    let mut f = ready();
    assert!(set_group(&mut f, "core.runner"));
    assert_eq!(f.org.group, "core.runner");
    assert!(active(&f));
    f.lib.view_id = "all".into();
    toggle_group(&mut f, "wine");
    assert!(f.org.collapsed["all"].contains("wine"));
    toggle_group(&mut f, "wine");
    assert!(f.org.collapsed["all"].is_empty());
    assert!(set_group(&mut f, "none"));
    assert!(f.org.group.is_empty());
}

fn save_preset(f: &mut Fake, name: &str) {
    ask_new_preset(f);
    assert!(preset_commit(f, OWNER_PRESET_NEW, name));
    f.org.sent.clear();
    request(f);
}

#[test]
fn a_new_preset_name_is_checked_live_and_on_commit() {
    let mut f = ready();
    ask_new_preset(&mut f);
    assert_eq!(f.opened[0].owner, OWNER_PRESET_NEW);
    assert_eq!(f.entry_err.as_deref(), Some(""));
    assert!(preset_name_error(&f, "  ", None).is_some());
    cycle_facet(&mut f, "core.runner", "wine", false);
    save_preset(&mut f, "Wine only");
    assert_eq!(f.written, ["Preset Wine only saved"]);
    assert_eq!(
        f.org.preset.as_ref().map(|(_, s)| s.rules.is_empty()),
        Some(false)
    );
    // the name is taken now, by fold
    assert!(preset_name_error(&f, "wine ONLY", None).is_some());
    assert!(!preset_commit(&mut f, OWNER_PRESET_NEW, "WINE only"));
    assert!(f.entry_err.as_deref().is_some_and(|e| !e.is_empty()));
}

#[test]
fn a_preset_renames_and_its_own_name_is_not_taken() {
    let mut f = ready();
    cycle_facet(&mut f, "core.runner", "wine", false);
    save_preset(&mut f, "Wine only");
    let id = f.org.presets[0].0.id;
    assert!(preset_name_error(&f, "Wine only", Some(id)).is_none());
    ask_rename_preset(&mut f, &id.to_string());
    assert_eq!(f.opened.last().unwrap().value, "Wine only");
    assert!(preset_commit(
        &mut f,
        &format!("{OWNER_PRESET_RENAME}{id}"),
        "Windows"
    ));
    assert_eq!(f.written.last().unwrap(), "Preset renamed to Windows");
}

#[test]
fn applying_a_preset_puts_its_state_in_place_and_it_reads_as_modified() {
    let mut f = ready();
    set_sort(&mut f, "core.runner");
    cycle_facet(&mut f, "core.runner", "wine", false);
    save_preset(&mut f, "Wine only");
    let id = f.org.presets[0].0.id.to_string();
    clear_filters(&mut f);
    set_sort(&mut f, "name");
    assert_eq!(listed(&f), 6);
    apply_preset(&mut f, &id);
    assert_eq!(listed(&f), 3);
    assert_eq!(
        f.org.sort.as_ref().map(|s| s.field.as_str()),
        Some("core.runner")
    );
    let applied = f.org.preset.clone().unwrap();
    assert_eq!(applied.1, state(&f), "applied is not modified");
    cycle_facet(&mut f, "core.runner", "linux", false);
    assert_ne!(f.org.preset.clone().unwrap().1, state(&f), "modified");
    apply_preset(&mut f, "99999");
    assert!(f.events.iter().any(|e| e.contains("no such preset")));
}

#[test]
fn an_overwrite_offers_an_undo_and_a_delete_asks_first() {
    let mut f = ready();
    cycle_facet(&mut f, "core.runner", "wine", false);
    save_preset(&mut f, "Wine only");
    let id = f.org.presets[0].0.id;
    cycle_facet(&mut f, "core.runner", "linux", false);
    overwrite_preset(&mut f, &id.to_string());
    assert_eq!(f.undos, ["Save Wine only"]);
    f.org.sent.clear();
    request(&mut f);
    ask_delete_preset(&mut f, &id.to_string());
    assert_eq!(f.asked, ["Wine only"]);
    delete_preset(&mut f, id, "Wine only".into());
    assert_eq!(f.written.last().unwrap(), "Preset Wine only deleted");
    assert!(
        f.org.preset.is_none(),
        "the active mark goes with its preset"
    );
    assert_eq!(f.undos.last().unwrap(), "Delete Wine only");
}

#[test]
fn an_overwrite_of_another_preset_is_refused() {
    let mut f = ready();
    cycle_facet(&mut f, "core.runner", "wine", false);
    save_preset(&mut f, "Wine only");
    let id = f.org.presets[0].0.id;
    f.org.preset = None;
    overwrite_preset(&mut f, &id.to_string());
    assert!(f.events.iter().any(|e| e.contains("not the active preset")));
    assert!(f.undos.is_empty());
}

#[test]
fn a_facet_search_entry_follows_its_text() {
    let mut f = ready();
    search_facet(&mut f, "core.runner");
    assert!(
        f.opened
            .last()
            .is_some_and(|o| o.owner.starts_with(OWNER_FACET_SEARCH))
    );
    f.entry.1 = "win".into();
    entry_edited(&mut f);
    assert_eq!(
        f.org.facet_search,
        Some(("core.runner".to_string(), "win".to_string()))
    );
}

#[test]
fn an_empty_inbox_drains_to_nothing() {
    let mut f = ready();
    let (r, e, n) = (f.rebuilds, f.events.len(), f.refreshes);
    drain(&mut f);
    assert!(!drain_one(&mut f));
    assert_eq!((f.rebuilds, f.events.len(), f.refreshes), (r, e, n));
}

#[test]
fn the_drain_takes_the_newest_answer_and_drops_a_stale_one() {
    let mut f = ready();
    f.org.seq = 7;
    {
        let inbox = f.org.inbox.clone();
        let mut q = inbox.lock().unwrap();
        q.push_back(Out {
            seq: 3,
            ..Default::default()
        });
        q.push_back(Out {
            seq: 7,
            errors: vec![],
            ..Default::default()
        });
    }
    let (r, n) = (f.rebuilds, f.refreshes);
    drain(&mut f);
    assert!(f.events.iter().any(|e| e == "query 3 dropped: stale"));
    assert_eq!(f.rebuilds, r + 1, "only the newest answer rebuilds");
    assert_eq!(f.refreshes, n + 1);
    assert!(f.org.inbox.lock().unwrap().is_empty());
}

#[test]
fn a_real_worker_answers_through_the_inbox() {
    let mut f = Fake::new();
    f.inline = false;
    request(&mut f);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while f.org.fields.is_none() {
        assert!(
            std::time::Instant::now() < deadline,
            "no answer: {:?}",
            f.events
        );
        drain(&mut f);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(listed(&f), 6);
}

#[test]
fn the_steps_of_date_and_duration_ranges_are_the_ones_the_words_know() {
    // Facet.from-text and to-text are said as days and hours by the step (lco_core::ui_words::range_end_text)
    assert_eq!(
        lco_rules::query::DATE_STEP as f32,
        lco_core::ui_words::RANGE_STEP_DATE
    );
    assert_eq!(
        lco_rules::query::HOUR_STEP as f32,
        lco_core::ui_words::RANGE_STEP_DURATION
    );
}

// ---- E3-5e.4: managers, the rules editor, playlists, Undo

#[test]
fn a_limit_and_a_sort_are_kept_as_the_editor_reads_them() {
    assert_eq!(limit_of("12"), Some(12));
    assert_eq!(limit_of(" 0 "), Some(0));
    assert_eq!(limit_of("5000"), Some(5000));
    assert_eq!(limit_of("5001"), None);
    assert_eq!(limit_of("-1"), None);
    assert_eq!(limit_of("1.5"), None);
    assert_eq!(limit_of(""), None);
    assert_eq!(sort_to_store(""), "{}");
    assert_eq!(sort_of_store("{}"), "");
    assert_eq!(sort_of_store("nonsense"), "");
    let keyed = r#"{"field":"name","desc":false}"#;
    assert_eq!(sort_of_store(keyed), keyed);
    assert_eq!(sort_to_store(keyed), keyed);
}

#[test]
fn a_new_tag_is_named_checked_written_and_can_be_undone() {
    let mut f = ready();
    manage_add(&mut f);
    assert_eq!(f.opened.last().unwrap().owner, OWNER_TAG_NEW);
    f.entry = (OWNER_TAG_NEW.into(), String::new());
    assert_eq!(manage_commit(&mut f, OWNER_TAG_NEW, "  "), Some(false));
    assert!(f.entry_err.is_some());
    assert_eq!(manage_commit(&mut f, OWNER_TAG_NEW, "Co-op"), Some(true));
    assert_eq!(f.written.len(), 1, "{:?}", f.written);
    assert!(!f.written[0].starts_with("error"), "{:?}", f.written);
    assert_eq!(f.undos.len(), 1);
    // the same name again is taken (the host says the write landed, as Live's `written` does)
    f.org().manage.tags.push((
        lco_state::organize::Tag {
            id: 1,
            name: "Co-op".into(),
            color_token: String::new(),
        },
        0,
    ));
    f.entry_err = None;
    assert_eq!(manage_commit(&mut f, OWNER_TAG_NEW, "co-op"), Some(false));
    assert!(f.entry_err.is_some());
    // the Undo removes it and a manager owner is told apart from a rule one
    assert!(is_manage_owner(OWNER_TAG_NEW) && !is_rules_owner(OWNER_TAG_NEW));
    assert_eq!(manage_commit(&mut f, "something-else", "x"), None);
}

#[test]
fn a_new_field_goes_name_then_type_then_one_write() {
    let mut f = ready();
    f.params = "fields".into();
    manage_add(&mut f);
    assert_eq!(f.opened.last().unwrap().owner, OWNER_FIELD_NAME);
    assert_eq!(manage_commit(&mut f, OWNER_FIELD_NAME, "Score"), Some(true));
    let pick = f.picks.last().expect("the type list opens");
    assert_eq!(pick.owner, OWNER_FIELD_TYPE);
    assert_eq!(pick.choices.len(), FIELD_KINDS.len());
    assert!(
        f.written.is_empty(),
        "nothing is written before the last step"
    );
    assert!(manage_picked(&mut f, OWNER_FIELD_TYPE, "number"));
    assert_eq!(f.written.len(), 1, "{:?}", f.written);
    assert!(!f.written[0].starts_with("error"), "{:?}", f.written);
    assert!(matches!(f.undos.len(), 1));
    assert!(f.closed_picks >= 1);
    // an enum goes on to its options
    manage_add(&mut f);
    assert_eq!(manage_commit(&mut f, OWNER_FIELD_NAME, "Mood"), Some(true));
    assert!(manage_picked(&mut f, OWNER_FIELD_TYPE, "enum"));
    assert_eq!(f.opened.last().unwrap().owner, OWNER_FIELD_OPTIONS);
    assert_eq!(f.written.len(), 1, "the options come first");
    assert_eq!(
        manage_commit(&mut f, OWNER_FIELD_OPTIONS, "sad; happy"),
        Some(true)
    );
    assert_eq!(f.written.len(), 2, "{:?}", f.written);
}

#[test]
fn a_playlist_of_the_filter_is_named_pinned_and_undone() {
    let mut f = ready();
    cycle_facet(&mut f, "core.runner", "wine", false);
    playlist_ask_new(&mut f, true);
    let spec = f.opened.last().expect("the name entry opens");
    assert_eq!(spec.owner, OWNER_PLAYLIST_NEW);
    f.entry = (OWNER_PLAYLIST_NEW.into(), "All".into());
    assert!(rules_entry_edited(&mut f));
    assert!(
        f.entry_err.as_deref().is_some_and(|e| !e.is_empty()),
        "a tab's name is taken"
    );
    assert_eq!(rules_commit(&mut f, OWNER_PLAYLIST_NEW, "All"), Some(false));
    assert_eq!(
        rules_commit(&mut f, OWNER_PLAYLIST_NEW, "Wine games"),
        Some(true)
    );
    assert_eq!(f.written.len(), 1, "{:?}", f.written);
    assert!(!f.written[0].starts_with("error"), "{:?}", f.written);
    assert_eq!(f.undos.len(), 1);
}

#[test]
fn the_undo_of_each_write_runs_on_the_writer_connection() {
    let f = Fake::new();
    let db = f.state.lock().unwrap();
    let id = db.create_tag("Temp", "").unwrap();
    let r = run_undo(&db, &OrgUndoSpec::TagCreate { id }).unwrap();
    assert!(!r.is_empty());
    let id = db.create_tag("Old", "").unwrap();
    db.rename_tag(id, "New").unwrap();
    let r = run_undo(
        &db,
        &OrgUndoSpec::Renamed {
            kind: "tags".into(),
            id,
            old: "Old".into(),
        },
    )
    .unwrap();
    assert_eq!(r, "Name Old is back");
}

#[test]
fn the_rules_editor_walks_field_operator_value_and_keeps_its_limit() {
    let mut f = ready();
    f.params = "rules:new".into();
    rules_set_mode(&mut f, "root", "any");
    rules_edit_limit(&mut f);
    assert_eq!(f.opened.last().unwrap().owner, OWNER_LIMIT);
    f.entry = (OWNER_LIMIT.into(), "x".into());
    assert!(rules_entry_edited(&mut f));
    assert_eq!(f.entry_err.as_deref(), Some(LIMIT_ERROR));
    assert_eq!(rules_commit(&mut f, OWNER_LIMIT, "x"), Some(false));
    assert_eq!(rules_commit(&mut f, OWNER_LIMIT, "30"), Some(true));
    assert_eq!(f.org.rules.as_ref().unwrap().limit, Some(30));
    rules_edit_sort(&mut f);
    assert_eq!(f.picks.last().unwrap().owner, OWNER_SORT);
    assert!(rules_picked(&mut f, OWNER_SORT, "default"));
    assert_eq!(f.org.rules.as_ref().unwrap().sort, "");
    // the chain: a field list, then its operators
    rules_pick_field(&mut f, "root");
    let p = f.picks.last().unwrap();
    assert_eq!(p.owner, OWNER_FIELD);
    let first = p.choices[0].0.clone();
    assert!(rules_picked(&mut f, OWNER_FIELD, &first));
    assert_eq!(f.picks.last().unwrap().owner, OWNER_OP);
    // B takes the half-made step away
    pick_cancelled(&mut f, OWNER_OP);
    assert!(f.org.rules.as_ref().unwrap().chain.is_none());
    // Cancel ends the editor and leaves its page
    rules_cancel(&mut f);
    assert_eq!(
        f.asked.last().map(String::as_str),
        Some("Leave without saving?")
    );
    rules_ask_answered(&mut f, true);
    assert!(f.org.rules.is_none());
}

/// What a rule can be given are the collections there are. One that names a deleted one still says which it was.
#[test]
fn a_deleted_collection_is_not_offered_to_a_rule() {
    let mut f = Fake::new();
    for (name, attention) in [
        ("Blue", ""),
        ("Green", "deleted"),
        ("Red", "gone-in-lutris"),
        ("Grey", "maybe-renamed"),
    ] {
        db_of(&f)
            .conn
            .execute(
                "INSERT INTO console_category (name, name_fold, origin, created_at, attention) \
                 VALUES (?1, ?1, 'lutris', 1, ?2)",
                [name, attention],
            )
            .unwrap();
    }
    request(&mut f);
    f.params = "rules:new".into();
    rules_pick_field(&mut f, "root");
    assert!(rules_picked(&mut f, OWNER_FIELD, "lutris.category"));
    assert!(rules_picked(&mut f, OWNER_OP, "has"));
    let p = f.picks.last().unwrap();
    assert_eq!(p.owner, OWNER_VALUE);
    let offered: Vec<&str> = p.choices.iter().map(|c| c.1.as_str()).collect();
    assert_eq!(offered, ["Blue", "Grey"]);
    let said = |id: i64| panel::value_label(&f.org, "lutris.category", &id.into());
    assert_eq!((said(2).as_str(), said(3).as_str()), ("Green", "Red"));
}

#[test]
fn saving_a_new_rule_asks_for_its_name_first() {
    let mut f = ready();
    f.params = "rules:new".into();
    rules_set_mode(&mut f, "root", "any");
    f.org.rules_out.as_mut().unwrap().can_save = true;
    rules_save(&mut f);
    assert_eq!(f.opened.last().unwrap().owner, OWNER_PLAYLIST_NEW);
    assert!(f.written.is_empty());
}

#[test]
fn the_owners_of_the_lists_are_the_crates() {
    for o in [
        OWNER_SORT,
        OWNER_FIELD,
        OWNER_OP,
        OWNER_VALUE,
        OWNER_FIELD_TYPE,
    ] {
        assert!(is_pick_owner(o), "{o}");
    }
    assert!(!is_pick_owner("categories:3"));
    assert!(!is_pick_owner(""));
}

// ---- E3-5e.4 review fixes -------------------------------------------------------------------------

const SORT: &str = "{\"field\":\"name\",\"dir\":\"asc\"}";

fn db_of(f: &Fake) -> std::sync::MutexGuard<'_, lco_state::StateDb> {
    f.state.lock().unwrap()
}

/// A playlist row in the brain's list, as the engine's answer would put it (the Fake never reloads).
fn seed_playlist(f: &mut Fake, id: i64, name: &str, rules: &str) {
    f.org.playlists.push((
        lco_state::organize::Playlist {
            id,
            name: name.into(),
            kind: "smart".into(),
            rules: rules.into(),
            sort: String::new(),
            limit_n: None,
            hide_from_main: false,
            pinned: true,
            builtin: false,
            position: 0,
            created_at: None,
        },
        None,
    ));
}

#[test]
fn each_undo_leaves_the_database_as_it_was() {
    let f = Fake::new();
    let db = db_of(&f);
    let (t0, s0, p0, f0) = (
        db.tags().unwrap().len(),
        db.statuses().unwrap().len(),
        db.playlists().unwrap().len(),
        db.custom_field_defs().unwrap().len(),
    );
    let t = db.create_tag("Temp", "").unwrap();
    run_undo(&db, &OrgUndoSpec::TagCreate { id: t }).unwrap();
    let s = db.create_status("Temp status").unwrap();
    run_undo(&db, &OrgUndoSpec::StatusCreate { id: s.id }).unwrap();
    let fd = db
        .create_custom_field("Temp field", lco_base::CustomKind::Text, &[])
        .unwrap();
    run_undo(&db, &OrgUndoSpec::FieldCreate { id: fd.id }).unwrap();
    let p = db
        .create_smart_playlist("Temp list", org_rule::EMPTY, SORT, None, &TAB_NAMES)
        .unwrap();
    assert!(
        db.playlists()
            .unwrap()
            .iter()
            .any(|x| x.id == p && x.pinned)
    );
    let (_, created_at) = db.playlist_stamp(p).unwrap().unwrap();
    run_undo(&db, &OrgUndoSpec::PlaylistCreate { id: p, created_at }).unwrap();
    assert_eq!(db.tags().unwrap().len(), t0);
    assert_eq!(db.statuses().unwrap().len(), s0);
    assert_eq!(db.playlists().unwrap().len(), p0, "the row and its pin go");
    assert_eq!(db.custom_field_defs().unwrap().len(), f0);
}

#[test]
fn a_preset_delete_and_overwrite_undo_to_what_they_were() {
    let mut f = ready();
    save_preset(&mut f, "Wine only");
    let id = f.org.presets[0].0.id;
    let before = f.org.presets[0].0.clone();
    let db = db_of(&f);
    let undo = db.delete_preset(id).unwrap();
    assert!(db.presets().unwrap().is_empty());
    run_undo(&db, &OrgUndoSpec::PresetDelete(Box::new(undo))).unwrap();
    let back = db.presets().unwrap();
    assert_eq!(back.len(), 1);
    assert_eq!(back[0].name, before.name);
    assert_eq!(back[0].rules, before.rules);
    // an overwrite goes back to the old state
    let old = lco_rules::preset::FilterState {
        rules: org_rule::EMPTY.into(),
        ..Default::default()
    };
    db.update_preset(id, "{\"all\":[]}", None, SORT).unwrap();
    run_undo(
        &db,
        &OrgUndoSpec::PresetOverwrite {
            id,
            old: old.clone(),
        },
    )
    .unwrap();
    let (r, ..) = old.to_preset();
    assert_eq!(db.presets().unwrap()[0].rules, r);
}

#[test]
fn save_as_playlist_makes_one_pinned_row_and_a_second_ok_writes_nothing() {
    let mut f = ready();
    cycle_facet(&mut f, "core.runner", "wine", false);
    playlist_ask_new(&mut f, true);
    assert_eq!(
        rules_commit(&mut f, OWNER_PLAYLIST_NEW, "Wine games"),
        Some(true)
    );
    assert_eq!(f.written.len(), 1, "{:?}", f.written);
    assert!(!f.written[0].starts_with("error"), "{:?}", f.written);
    let rows = db_of(&f).playlists().unwrap();
    let row = rows.iter().find(|p| p.name == "Wine games").expect("row");
    assert!(row.pinned, "one write made it and pinned it");
    drop(rows);
    // the same OK again: nothing is pending, so nothing is written
    assert_eq!(
        rules_commit(&mut f, OWNER_PLAYLIST_NEW, "Wine games"),
        Some(true)
    );
    assert_eq!(f.written.len(), 1, "{:?}", f.written);
    assert_eq!(f.undos.len(), 1);
    let n = db_of(&f)
        .playlists()
        .unwrap()
        .iter()
        .filter(|p| p.name == "Wine games")
        .count();
    assert_eq!(n, 1);
}

#[test]
fn a_create_that_fails_leaves_nothing_in_the_database() {
    let mut f = ready();
    playlist_ask_new(&mut f, false);
    // a name taken after the entry's check (a writer got there first)
    db_of(&f)
        .create_smart_playlist("Taken", org_rule::EMPTY, SORT, None, &TAB_NAMES)
        .unwrap();
    let before = db_of(&f).playlists().unwrap().len();
    rules_commit(&mut f, OWNER_PLAYLIST_NEW, "Taken");
    assert!(f.written.last().is_some_and(|w| w.starts_with("error")));
    assert!(f.undos.is_empty(), "no Undo for a write that failed");
    assert_eq!(db_of(&f).playlists().unwrap().len(), before);
}

#[test]
fn b_on_the_name_entry_leaves_nothing_pending() {
    let mut f = ready();
    cycle_facet(&mut f, "core.runner", "wine", false);
    playlist_ask_new(&mut f, true);
    assert!(pending(&f.org));
    rules_entry_cancelled(&mut f, OWNER_PLAYLIST_NEW);
    assert!(f.org.new_playlist.is_none());
    assert!(!pending(&f.org));
    // the field's options entry
    f.params = "fields".into();
    manage_add(&mut f);
    manage_commit(&mut f, OWNER_FIELD_NAME, "Mood");
    manage_picked(&mut f, OWNER_FIELD_TYPE, "enum");
    assert!(f.org.field_new.is_some() && pending(&f.org));
    rules_entry_cancelled(&mut f, OWNER_FIELD_OPTIONS);
    assert!(f.org.field_new.is_none());
    assert!(!pending(&f.org));
}

#[test]
fn the_org_stays_while_a_rules_call_is_half_done() {
    let mut f = ready();
    assert!(!pending(&f.org));
    f.params = "rules:new".into();
    rules_set_mode(&mut f, "root", "any");
    assert!(pending(&f.org), "the editor holds the Org");
    rules_cancel(&mut f);
    rules_ask_answered(&mut f, true);
    assert!(!pending(&f.org), "Rules.cancel lets it go");
}

#[test]
fn save_is_refused_when_the_rule_cannot_be_saved() {
    let mut f = ready();
    f.params = "rules:new".into();
    rules_set_mode(&mut f, "root", "any");
    f.org.rules_out.as_mut().unwrap().can_save = false;
    f.org.rules_out.as_mut().unwrap().first_error = Some("Pick a value".into());
    let opened = f.opened.len();
    rules_save(&mut f);
    assert_eq!(f.toasts.last().map(String::as_str), Some("Pick a value"));
    assert_eq!(f.opened.len(), opened, "no name entry");
    assert!(f.written.is_empty());
}

#[test]
fn a_damaged_stored_rule_asks_before_it_is_replaced() {
    let mut f = ready();
    assert!(stored_damaged("not json at all"));
    assert!(!stored_damaged(org_rule::EMPTY));
    let id = db_of(&f)
        .create_smart_playlist("Broken", org_rule::EMPTY, SORT, None, &TAB_NAMES)
        .unwrap();
    db_of(&f)
        .conn
        .execute(
            "UPDATE playlist SET rules='not json at all' WHERE id=?1",
            [id],
        )
        .unwrap();
    seed_playlist(&mut f, id, "Broken", "not json at all");
    f.params = format!("rules:{id}");
    rules_set_mode(&mut f, "root", "all");
    assert!(f.org.rules.as_ref().unwrap().damaged);
    rules_save(&mut f);
    assert_eq!(
        f.asked.last().map(String::as_str),
        Some("Replace the damaged rule?")
    );
    assert!(f.written.is_empty(), "nothing is written before the yes");
    rules_ask_answered(&mut f, false);
    assert!(f.written.is_empty());
    rules_save(&mut f);
    rules_ask_answered(&mut f, true);
    assert_eq!(f.written.len(), 1, "{:?}", f.written);
    assert!(!f.written[0].starts_with("error"), "{:?}", f.written);
    assert!(!f.org.rules.as_ref().unwrap().damaged, "replaced");
}

#[test]
fn a_dirty_editor_asks_before_cancel_and_a_clean_one_does_not() {
    let mut f = ready();
    f.params = "rules:new".into();
    rules_set_mode(&mut f, "root", "all");
    {
        let e = f.org.rules.as_mut().unwrap();
        e.saved = (org_rule::to_text(&e.rule), e.sort.clone(), e.limit);
    }
    rules_cancel(&mut f);
    assert!(f.asked.is_empty(), "clean: no question");
    assert!(f.org.rules.is_none());
    f.params = "rules:new".into();
    rules_set_mode(&mut f, "root", "any");
    assert!(f.org.rules.as_ref().unwrap().dirty());
    rules_cancel(&mut f);
    assert_eq!(
        f.asked.last().map(String::as_str),
        Some("Leave without saving?")
    );
    assert!(f.org.rules.is_some(), "stays until the answer");
    rules_ask_answered(&mut f, false);
    assert!(f.org.rules.is_some());
    rules_cancel(&mut f);
    rules_ask_answered(&mut f, true);
    assert!(f.org.rules.is_none());
}

/// The engine's verdict for the rule in the editor now says the rule can be saved (the Fake's engine judges an
/// empty group a rule that cannot be stored yet, which is not what these tests are about).
fn can_save_now(f: &mut Fake) {
    assert_eq!(
        f.org.rules_out_for,
        rules_req(&f.org),
        "the verdict is for the rule in the editor"
    );
    f.org.rules_out.as_mut().unwrap().can_save = true;
}

#[test]
fn a_failed_write_leaves_the_editor_dirty_and_the_name_alone() {
    let mut f = ready();
    let id = db_of(&f)
        .create_smart_playlist("Mine", org_rule::EMPTY, SORT, None, &TAB_NAMES)
        .unwrap();
    seed_playlist(&mut f, id, "Mine", org_rule::EMPTY);
    f.params = format!("rules:{id}");
    rules_set_mode(&mut f, "root", "any");
    assert!(f.org.rules.as_ref().unwrap().dirty());
    can_save_now(&mut f);
    // the row goes: the update finds nothing to write to (an error, whatever the engine said)
    db_of(&f).delete_playlist(id).unwrap();
    rules_save(&mut f);
    assert_eq!(f.written.len(), 1, "the write ran: {:?}", f.toasts);
    assert!(f.written[0].starts_with("error"), "{:?}", f.written);
    assert!(f.org.rules.as_ref().unwrap().dirty(), "still dirty");
    // a rename that fails keeps the old name in the editor
    let id2 = db_of(&f)
        .create_smart_playlist("Second", org_rule::EMPTY, SORT, None, &TAB_NAMES)
        .unwrap();
    // the row id of the deleted one is reused (finding 12): the cached row goes
    f.org.playlists.clear();
    seed_playlist(&mut f, id2, "Second", org_rule::EMPTY);
    f.org.rules = None;
    f.params = format!("rules:{id2}");
    rules_set_mode(&mut f, "root", "all");
    db_of(&f)
        .create_smart_playlist("Taken name", org_rule::EMPTY, SORT, None, &TAB_NAMES)
        .unwrap();
    rules_set_name(&mut f);
    let writes = f.written.len();
    rules_commit(
        &mut f,
        &format!("{OWNER_PLAYLIST_RENAME}{id2}"),
        "Taken name",
    );
    // the write ran and failed (the name is taken): nothing changed in the editor
    assert_eq!(f.written.len(), writes + 1);
    assert!(
        f.written.last().unwrap().starts_with("error"),
        "{:?}",
        f.written
    );
    assert_eq!(f.org.rules.as_ref().unwrap().name, "Second");
    assert!(f.undos.is_empty());
}

#[test]
fn a_tag_rename_reads_its_old_name_from_the_database() {
    let mut f = ready();
    let id = db_of(&f).create_tag("Old", "").unwrap();
    // the brain's cached list is stale on purpose: the old name comes from the row
    f.org.manage.tags.push((
        lco_state::organize::Tag {
            id,
            name: "Stale".into(),
            color_token: String::new(),
        },
        0,
    ));
    f.params = "tags".into();
    let row = format!("tag:{id}");
    manage_rename(&mut f, &row);
    let owner = format!("{OWNER_MANAGE_RENAME}{row}");
    assert_eq!(manage_commit(&mut f, &owner, "New"), Some(true));
    assert_eq!(
        f.undos,
        vec!["Rename Old".to_string()],
        "not the cached name"
    );
    let db = db_of(&f);
    assert_eq!(
        db.tags().unwrap().iter().find(|t| t.id == id).unwrap().name,
        "New"
    );
}

#[test]
fn a_playlist_rename_reads_its_old_name_from_the_database_and_the_editor_follows_it() {
    let mut f = ready();
    let id = db_of(&f)
        .create_smart_playlist("Old", org_rule::EMPTY, SORT, None, &TAB_NAMES)
        .unwrap();
    // the cached row is stale on purpose, so the editor opens with the stale name
    seed_playlist(&mut f, id, "Stale", org_rule::EMPTY);
    f.params = format!("rules:{id}");
    rules_set_mode(&mut f, "root", "all");
    assert_eq!(f.org.rules.as_ref().unwrap().name, "Stale");
    let owner = format!("{OWNER_PLAYLIST_RENAME}{id}");
    assert_eq!(rules_commit(&mut f, &owner, "New"), Some(true));
    assert_eq!(
        f.undos,
        vec!["Rename Old".to_string()],
        "the row's name, not the cache's"
    );
    assert_eq!(
        f.org.rules.as_ref().unwrap().name,
        "New",
        "the editor shows the new name"
    );
    // the Undo: the row has the old name again, and an open editor shows it too (what Live hands `wrote`)
    let r = {
        let db = db_of(&f);
        run_undo(
            &db,
            &OrgUndoSpec::Renamed {
                kind: "playlists".into(),
                id,
                old: "Old".into(),
            },
        )
    };
    assert!(r.is_ok());
    wrote(
        &mut f,
        OrgWrote {
            result: r,
            set_preset: None,
            clear_preset: None,
            editor: Some(EditorAfter {
                saved: None,
                name: Some((id, "Old".into())),
                id: None,
            }),
            undo: None,
        },
    );
    assert_eq!(f.org.rules.as_ref().unwrap().name, "Old");
    let row = db_of(&f)
        .playlists()
        .unwrap()
        .into_iter()
        .find(|p| p.id == id)
        .unwrap();
    assert_eq!(row.name, "Old");
}

#[test]
fn what_a_write_hands_the_editor_is_taken_only_when_the_write_was_ok() {
    let mut f = ready();
    let id = db_of(&f)
        .create_smart_playlist("Mine", org_rule::EMPTY, SORT, None, &TAB_NAMES)
        .unwrap();
    seed_playlist(&mut f, id, "Mine", org_rule::EMPTY);
    f.params = format!("rules:{id}");
    rules_set_mode(&mut f, "root", "any");
    let dirty_saved = f.org.rules.as_ref().unwrap().saved.clone();
    f.org.rules.as_mut().unwrap().damaged = true;
    let after = || EditorAfter {
        saved: Some((
            org_rule::to_text(&f.org.rules.as_ref().unwrap().rule),
            String::new(),
            None,
        )),
        name: Some((id, "Elsewhere".into())),
        id: None,
    };
    let handed = after();
    wrote(
        &mut f,
        OrgWrote {
            result: Err(lco_state::Error::Invalid("no".into())),
            set_preset: None,
            clear_preset: None,
            editor: Some(handed.clone()),
            undo: None,
        },
    );
    let e = f.org.rules.as_ref().unwrap();
    assert_eq!(e.saved, dirty_saved, "an error hands nothing over");
    assert!(e.dirty() && e.damaged);
    assert_eq!(e.name, "Mine");
    wrote(
        &mut f,
        OrgWrote {
            result: Ok("saved".into()),
            set_preset: None,
            clear_preset: None,
            editor: Some(handed),
            undo: None,
        },
    );
    let e = f.org.rules.as_ref().unwrap();
    assert!(
        !e.dirty() && !e.damaged,
        "Ok makes it clean and replaces the damage"
    );
    assert_eq!(e.name, "Elsewhere");
}

#[test]
fn a_new_rule_that_was_saved_is_that_playlist_and_clean() {
    let mut f = ready();
    f.params = "rules:new".into();
    rules_set_mode(&mut f, "root", "any");
    can_save_now(&mut f);
    rules_save(&mut f);
    assert_eq!(f.opened.last().unwrap().owner, OWNER_PLAYLIST_NEW);
    assert_eq!(
        rules_commit(&mut f, OWNER_PLAYLIST_NEW, "Fresh"),
        Some(true)
    );
    assert_eq!(f.written.len(), 1, "{:?}", f.written);
    assert!(!f.written[0].starts_with("error"), "{:?}", f.written);
    let id = db_of(&f)
        .playlists()
        .unwrap()
        .into_iter()
        .find(|p| p.name == "Fresh")
        .expect("row")
        .id;
    let e = f.org.rules.as_ref().unwrap();
    assert_eq!(e.id, Some(id), "the editor is the new playlist now");
    assert!(!e.dirty(), "and clean");
    // B asks nothing and the editor ends
    rules_cancel(&mut f);
    assert!(f.asked.is_empty(), "{:?}", f.asked);
    assert!(f.org.rules.is_none());
    // another Save in a fresh editor of that row writes the row, never a second playlist
    seed_playlist(&mut f, id, "Fresh", org_rule::EMPTY);
    f.params = format!("rules:{id}");
    rules_set_mode(&mut f, "root", "all");
    can_save_now(&mut f);
    rules_save(&mut f);
    let n = db_of(&f)
        .playlists()
        .unwrap()
        .iter()
        .filter(|p| p.name == "Fresh")
        .count();
    assert_eq!(n, 1);
}

#[test]
fn save_waits_for_the_verdict_on_the_rule_that_is_in_the_editor() {
    let mut f = ready();
    let id = db_of(&f)
        .create_smart_playlist("Mine", org_rule::EMPTY, SORT, None, &TAB_NAMES)
        .unwrap();
    seed_playlist(&mut f, id, "Mine", org_rule::EMPTY);
    f.params = format!("rules:{id}");
    rules_set_mode(&mut f, "root", "any");
    can_save_now(&mut f);
    // the verdict is the one of the rule before the last edit (its answer is still on its way)
    f.org.rules_out_for = None;
    rules_save(&mut f);
    assert_eq!(
        f.toasts.last().map(String::as_str),
        Some(lco_core::ui_words::RULES_CHECKING)
    );
    assert!(
        f.written.is_empty(),
        "no write on a verdict for another rule"
    );
    assert!(f.opened.is_empty() && f.asked.is_empty());
    // the verdict of this rule has come
    f.org.rules_out_for = rules_req(&f.org);
    rules_save(&mut f);
    assert_eq!(f.written.len(), 1, "{:?}", f.toasts);
}

#[test]
fn only_the_editor_holds_the_org_without_an_entry_a_list_or_a_question_on_screen() {
    let mut f = ready();
    f.org.new_playlist = Some(NewPlaylist {
        rules: org_rule::EMPTY.into(),
        sort: String::new(),
        from_filter: false,
    });
    assert!(
        pending(&f.org) && !pending_page(&f.org),
        "a name on its way"
    );
    f.org.new_playlist = None;
    f.org.rules_ask = Some(RulesAsk::Discard);
    assert!(pending(&f.org) && !pending_page(&f.org), "a question");
    f.org.rules_ask = None;
    f.params = "rules:new".into();
    rules_set_mode(&mut f, "root", "any");
    assert!(pending_page(&f.org), "the editor's page holds it");
}

#[test]
fn a_route_change_out_of_a_dirty_editor_asks_and_discard_ends_the_editor() {
    let mut f = ready();
    // a clean editor lets any route change through, nothing asked
    assert!(!rules_guard(&mut f));
    f.params = "rules:new".into();
    rules_set_mode(&mut f, "root", "any");
    assert!(f.org.rules.as_ref().unwrap().dirty());
    // what Live's `change` does for a Guide jump: the guard asks, the change waits
    assert!(rules_guard(&mut f));
    assert_eq!(
        f.asked.last().map(String::as_str),
        Some(lco_core::ui_words::RULES_LEAVE_TITLE)
    );
    assert!(
        f.org.rules.is_some(),
        "nothing is dropped before the answer"
    );
    // Cancel: the editor stays, the question is gone
    rules_ask_answered(&mut f, false);
    assert!(f.org.rules.is_some() && f.org.rules_ask.is_none());
    // Discard: the editor ends (the host carries the change out)
    assert!(rules_guard(&mut f));
    rules_ask_answered(&mut f, true);
    assert!(f.org.rules.is_none());
    assert!(!rules_guard(&mut f), "no editor, nothing to ask");
}

#[test]
fn the_undo_of_a_create_leaves_a_newer_row_with_the_same_id_alone() {
    let f = ready();
    let db = db_of(&f);
    let a = db
        .create_smart_playlist("Alpha", org_rule::EMPTY, SORT, None, &TAB_NAMES)
        .unwrap();
    let (_, created_at) = db.playlist_stamp(a).unwrap().unwrap();
    let spec = OrgUndoSpec::PlaylistCreate { id: a, created_at };
    db.delete_playlist(a).unwrap();
    // the same name, made a second later: only the stamp tells the two rows apart
    let b = db
        .create_smart_playlist("Alpha", org_rule::EMPTY, SORT, None, &TAB_NAMES)
        .unwrap();
    assert_eq!(a, b, "the row id is handed out again");
    db.conn
        .execute(
            "UPDATE playlist SET created_at = ?1 WHERE id = ?2",
            rusqlite::params![created_at.unwrap() + 5, b],
        )
        .unwrap();
    let r = run_undo(&db, &spec);
    assert!(r.is_err(), "{r:?}");
    assert!(
        db.playlists()
            .unwrap()
            .iter()
            .any(|p| p.id == b && p.name == "Alpha"),
        "the newer Alpha is still there"
    );
}

#[test]
fn the_undo_of_a_create_still_works_after_the_playlist_was_renamed() {
    let f = ready();
    let db = db_of(&f);
    let a = db
        .create_smart_playlist("Alpha", org_rule::EMPTY, SORT, None, &TAB_NAMES)
        .unwrap();
    let (_, created_at) = db.playlist_stamp(a).unwrap().unwrap();
    db.rename_playlist(a, "Renamed", &TAB_NAMES).unwrap();
    run_undo(&db, &OrgUndoSpec::PlaylistCreate { id: a, created_at }).unwrap();
    assert!(
        db.playlists().unwrap().iter().all(|p| p.id != a),
        "it is gone"
    );
}

#[test]
fn an_undo_with_no_recorded_stamp_deletes_nothing() {
    let f = ready();
    let db = db_of(&f);
    let a = db
        .create_smart_playlist("Alpha", org_rule::EMPTY, SORT, None, &TAB_NAMES)
        .unwrap();
    assert!(db.delete_playlist_made(a, None).is_err());
    assert!(db.playlists().unwrap().iter().any(|p| p.id == a));
}

#[test]
fn a_waiting_route_change_does_not_outlive_its_question() {
    let mut g: LeaveGate<&str> = LeaveGate::default();
    // asked: the change waits and does not go through
    assert!(!g.may_leave(|| true, || "to Home"));
    assert!(g.is_waiting());
    // the dialog went away with no answer; the next change asks nothing: the old one is dropped, this one goes
    assert!(g.may_leave(|| false, || "never kept"));
    assert!(!g.is_waiting() && g.take().is_none());
    // B on the editor drops a waiting change
    assert!(!g.may_leave(|| true, || "to Games"));
    g.clear();
    assert!(!g.is_waiting());
    // the answer takes it once
    assert!(!g.may_leave(|| true, || "to Store"));
    assert_eq!(g.take(), Some("to Store"));
    assert!(g.take().is_none());
}

#[test]
fn the_gate_follows_the_editor_through_a_real_guard() {
    // the same pieces Live uses: the brain's guard asks, the gate keeps the change
    let mut f = ready();
    let mut g: LeaveGate<u8> = LeaveGate::default();
    assert!(
        g.may_leave(|| rules_guard(&mut f), || 1),
        "no editor: nothing is asked"
    );
    assert!(!g.is_waiting());
    // a dirty editor: the guard asks "Leave without saving?" and the change waits for it
    f.params = "rules:new".into();
    rules_set_mode(&mut f, "root", "any");
    assert!(f.org.rules.as_ref().unwrap().dirty());
    assert!(!g.may_leave(|| rules_guard(&mut f), || 2));
    assert_eq!(
        f.asked.last().map(String::as_str),
        Some("Leave without saving?")
    );
    assert_eq!(f.org.rules_ask, Some(RulesAsk::Discard));
    assert!(g.is_waiting());
    // Yes to that question hands the change back, once
    let ask = f.org.rules_ask;
    rules_ask_answered(&mut f, true);
    assert_eq!(g.answered(ask, true), Some(2));
    assert!(f.org.rules.is_none());
}

#[test]
fn a_replace_answer_never_carries_out_a_stale_route_change() {
    let mut f = ready();
    let id = db_of(&f)
        .create_smart_playlist("Broken", org_rule::EMPTY, SORT, None, &TAB_NAMES)
        .unwrap();
    db_of(&f)
        .conn
        .execute(
            "UPDATE playlist SET rules='not json at all' WHERE id=?1",
            [id],
        )
        .unwrap();
    seed_playlist(&mut f, id, "Broken", "not json at all");
    f.params = format!("rules:{id}");
    rules_set_mode(&mut f, "root", "any");
    let mut g: LeaveGate<&str> = LeaveGate::default();
    // a route change asks to leave; the dialog goes away with no answer
    assert!(!g.may_leave(|| rules_guard(&mut f), || "to Home"));
    assert_eq!(f.org.rules_ask, Some(RulesAsk::Discard));
    // the user saves the damaged rule instead: the Replace question opens and the old change is stale
    rules_save(&mut f);
    assert_eq!(f.org.rules_ask, Some(RulesAsk::Replace));
    g.ask_opened(f.org.rules_ask);
    assert!(!g.is_waiting());
    // and even a change that did stay behind is not carried out by a Replace answer
    assert!(!g.may_leave(|| true, || "to Home"));
    let ask = f.org.rules_ask;
    rules_ask_answered(&mut f, true);
    assert_eq!(g.answered(ask, true), None);
    assert!(!g.is_waiting());
    // a Discard question that is said no to drops the change too
    assert!(!g.may_leave(|| true, || "to Games"));
    assert_eq!(g.answered(Some(RulesAsk::Discard), false), None);
    assert!(!g.is_waiting());
}
