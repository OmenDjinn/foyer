//! The Rust side of the theme API (`themes/lco/api.slint`), the contract between the app and a
//! theme.
//!
//! * [`mirror`], [`value`]: typed mirrors of every struct of the contract, checked against the
//!   .slint file, and the conversion of Rust values to interpreter values.
//! * [`host`]: `ApiHost` keeps every pushed value and list model, binds a theme instance
//!   (`attach`), replays after a swap, answers the pure callbacks, queues the others as
//!   [`events::ApiEvent`]s and applies guarded late updates. Its lists are patched by key
//!   ([`keyed`]) or built by the `lco-view` thread ([`lazy`]); [`store_caps`] are the limits of
//!   a theme's `ThemeStore`.
//! * [`fill`]: `ApiState` and the code that pushes it into every global.
//! * [`nav`], [`textentry`], [`forms`], [`actions`], [`fields`], [`media`], [`hints`], [`assets`],
//!   [`badges`], [`zone_keys`]: the logic behind the globals, pure and unit tested.
//! * [`mock`], [`hub_lite`]: mock libraries for the dev mode and the conformance tests, and a
//!   small stand-in for the Hub that drives the widgets of the test theme. The `api_gallery`
//!   example of lco-ui uses them through this crate, so both stay outside `cfg(test)`.
//!
//! Nothing here knows about Lutris, the old `state` module or the router; the app's Hub is what
//! connects the app to it.

// the `family!` macro: before the modules that use it
#[macro_use]
mod family_macro;

pub mod actions;
pub mod assets;
pub mod badges;
pub mod events;
pub mod fields;
pub mod fill;
pub mod forms;
pub mod hints;
pub mod host;
pub mod hub_lite;
pub mod keyed;
pub mod lazy;
pub mod logo;
pub mod media;
pub mod menu_family;
pub mod mirror;
pub mod mock;
pub mod nav;
pub mod page;
pub mod page_family;
pub mod services;
pub mod shell_family;
pub mod store_caps;
pub mod textentry;
pub mod value;
pub mod zone_keys;

// `contract_tests`, `widget_fix_tests` and `testing` are also built with the `test-support`
// feature: the tests that stayed in lco-ui (`api_base_theme_tests`, `api_drawn_tests`,
// `api_memory_tests`) and its other tests use their helpers. Outside `cfg(test)` only the helpers
// are left, the tests are not compiled.
#[cfg(any(test, feature = "test-support"))]
#[cfg_attr(not(test), allow(dead_code, unused_imports))]
pub mod contract_tests;
#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub mod dynamic_members;
#[cfg(test)]
mod e3_bench;
#[cfg(test)]
mod golden_members;
#[cfg(test)]
mod licence_tests;
#[cfg(test)]
mod models_tests;
#[cfg(test)]
mod parity_tests;
#[cfg(any(test, feature = "test-support"))]
#[cfg_attr(not(test), allow(dead_code, unused_imports))]
pub mod widget_fix_tests;
#[cfg(test)]
mod widget_tests;
#[cfg(test)]
mod words_tests;

/// Test platform setup, the one place that calls `init_no_event_loop`: it panics when run twice
/// on a thread, so every test goes through this guarded helper.
#[cfg(any(test, feature = "test-support"))]
pub mod testing {
    use super::contract_tests::{instantiate, themes_dir};
    use super::events::ApiEvent;
    use super::host::{Callback, Sink};
    use super::hub_lite::HubLite;
    use super::mock::Case;
    use slint::platform::{Key, WindowEvent};
    use slint::{ComponentHandle, PhysicalSize, SharedString};
    use slint_interpreter::{ComponentInstance, Value};
    use std::cell::Cell;
    use std::rc::Rc;
    use std::time::Duration;

    /// A theme instance of a test. Tests never call `show()` themselves: a window that stays shown
    /// is never freed (see [`lco_themes::headless::Shown`]; `rigs_give_their_memory_back` and
    /// `every_window_of_a_test_is_hidden_again` check it).
    pub type Shown = lco_themes::headless::Shown<ComponentInstance>;

    /// What `ApiHost::attach` gets from a test that owns its instance.
    impl Sink for Shown {
        fn set_property(&self, global: &str, prop: &str, value: Value) -> Result<(), String> {
            Sink::set_property(&**self, global, prop, value)
        }
        fn get_property(&self, global: &str, prop: &str) -> Option<Value> {
            Sink::get_property(&**self, global, prop)
        }
        fn set_callback(&self, global: &str, name: &str, f: Callback) -> Result<(), String> {
            Sink::set_callback(&**self, global, name, f)
        }
    }

    thread_local!(static DONE: Cell<bool> = const { Cell::new(false) });

    /// Install the testing backend on this thread, once.
    pub fn init_platform() {
        DONE.with(|d| {
            if !d.replace(true) {
                i_slint_backend_testing::init_no_event_loop();
            }
        });
    }

    /// A test that measures the whole process (its heap, its resident memory) runs in a child
    /// process of this program that runs nothing else. True in that child: measure. Otherwise this
    /// starts the child for the test `name` (its full name), fails when the child fails, and returns
    /// false.
    pub fn alone(name: &str) -> bool {
        const CHILD: &str = "LCO_TEST_ALONE";
        if std::env::var(CHILD).as_deref() == Ok(name) {
            return true;
        }
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args([name, "--exact", "--nocapture", "--test-threads=1"])
            .env(CHILD, name)
            .output()
            .unwrap();
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        // "1 passed": a name that matches no test would run nothing and exit with 0
        assert!(
            out.status.success() && said.contains("1 passed"),
            "{name} in a process of its own: {said}"
        );
        print!("{said}");
        false
    }

    /// Let `ms` of mock time pass in small steps (a timer fires at most once per step) so `changed`
    /// handlers and timers run.
    pub fn advance(ms: u64) {
        let mut left = ms;
        while left > 0 {
            let step = left.min(20);
            i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(step));
            slint::platform::update_timers_and_animations();
            left -= step;
        }
    }

    /// Press and release a key (or a typed text) in the window of `i`.
    pub fn press(i: &ComponentInstance, k: impl Into<SharedString>) {
        let s: SharedString = k.into();
        i.window()
            .dispatch_event(WindowEvent::KeyPressed { text: s.clone() });
        i.window()
            .dispatch_event(WindowEvent::KeyReleased { text: s });
    }

    /// A theme instance and the `HubLite` that answers its callbacks.
    pub struct Rig {
        pub inst: Rc<Shown>,
        pub hub: HubLite,
    }

    /// A rig on the test theme (`themes/_test-widgets`).
    pub fn rig(case: Case, n: usize) -> Rig {
        let (inst, _) = instantiate(&themes_dir().join("_test-widgets/theme.slint"));
        inst.window().set_size(PhysicalSize::new(1920, 1080));
        let inst = Rc::new(Shown::new(inst).unwrap());
        let mut hub = HubLite::new(case, n);
        hub.attach(inst.clone());
        inst.invoke("lco-focus", &[]).unwrap();
        Rig { inst, hub }
    }

    impl Rig {
        /// Press a key, then [`Rig::settle`].
        pub fn key(&mut self, k: Key) -> Vec<ApiEvent> {
            press(&self.inst, k);
            self.settle()
        }

        /// Let the hub answer what the theme called, run the timers and `changed` handlers, and
        /// answer again; fails on an error the host collected. Returns every event of both rounds.
        pub fn settle(&mut self) -> Vec<ApiEvent> {
            let mut all = self.hub.pump();
            i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(300));
            // `changed` handlers run here, as they do between event loop turns in the app
            slint::platform::update_timers_and_animations();
            all.extend(self.hub.pump());
            let errs = self.hub.host.take_errors();
            assert!(errs.is_empty(), "{errs:#?}");
            all
        }

        /// The `focus-owner` property of the theme.
        pub fn owner(&self) -> String {
            match ComponentInstance::get_property(&self.inst, "focus-owner").unwrap() {
                Value::String(s) => s.to_string(),
                v => panic!("focus-owner is {v:?}"),
            }
        }

        /// Open the library page and give it the focus.
        pub fn go_library(&mut self) {
            self.hub.nav.go("library", "").unwrap();
            self.hub.refresh();
            self.inst.invoke("lco-focus", &[]).unwrap();
        }
    }

    /// A scratch folder under `target/` (on the work drive, never /tmp, which is a RAM disk). It is
    /// removed when the guard drops, also when an assertion fails; `.path()` is the folder.
    pub fn scratch_dir(tag: &str) -> tempfile::TempDir {
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-tmp");
        std::fs::create_dir_all(&d).unwrap();
        tempfile::Builder::new().prefix(tag).tempdir_in(d).unwrap()
    }
}
