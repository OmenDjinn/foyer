//! Headless Slint platform for the validator, the CLI `check` and the tests: no window, no GPU,
//! mock time (timers fire when `advance` is called). The backend is built here, not through
//! `init_no_event_loop`, so its debug log is ours to read (`take_logs`): Slint reports binding
//! loops and similar problems there, and the conformance run fails on them.
//!
//! It has two kinds: one that draws nothing ([`try_init`]: text has fixed test metrics, a window has
//! no picture) and one whose windows Skia's rasterizer draws ([`try_init_skia`]: the machine's fonts,
//! `Window::take_snapshot()`). A thread has one of them, for good.

use i_slint_backend_testing::{TestingBackend, TestingBackendOptions};
use slint::ComponentHandle;
use std::cell::{Cell, RefCell};
use std::ops::Deref;
use std::rc::Rc;
use std::time::Duration;

/// What the windows of a thread's headless platform are drawn with.
#[derive(Clone, Copy, PartialEq)]
enum Draws {
    Nothing,
    Skia,
}

thread_local! {
    /// `Some(None)`: another platform was here first.
    static STATE: Cell<Option<Option<Draws>>> = const { Cell::new(None) };
    static LOGS: RefCell<Option<Rc<RefCell<Vec<String>>>>> = const { RefCell::new(None) };
}

fn install(draws: Draws) -> Result<(), String> {
    match STATE.with(|s| s.get()) {
        None => {}
        Some(Some(have)) if have == draws || draws == Draws::Nothing => return Ok(()),
        Some(Some(_)) => {
            return Err(
                "this thread's headless platform draws nothing: a thread that takes pictures has to ask for Skia first"
                    .into(),
            );
        }
        Some(None) => {
            return Err("the headless platform could not be installed on this thread".into());
        }
    }
    let backend = TestingBackend::new(TestingBackendOptions {
        mock_time: true,
        threading: false,
        renderer_name: (draws == Draws::Skia).then(|| "skia".into()),
    });
    let logs = backend.debug_logs.clone();
    let r = slint::platform::set_platform(Box::new(backend));
    STATE.with(|s| s.set(Some(r.is_ok().then_some(draws))));
    match r {
        Ok(()) => {
            LOGS.with(|l| *l.borrow_mut() = Some(logs));
            Ok(())
        }
        Err(e) => Err(format!(
            "the headless platform could not be installed (a Slint platform is already set: {e})"
        )),
    }
}

/// Install the testing platform on this thread (idempotent). `Err` when another platform is
/// already installed here (a window was created before): the caller must not go on, its checks
/// would run against the wrong backend.
pub fn try_init() -> Result<(), String> {
    install(Draws::Nothing)
}

/// [`try_init`] with pictures: Skia's rasterizer draws the windows of this thread, with the machine's
/// fonts, and `Window::take_snapshot()` returns what they show. The clock is the mock clock here too.
/// `Err` also when the thread has the platform that draws nothing. Whatever asks for a headless
/// platform only ([`try_init`]: the mock rig, the conformance driver) is content with this one.
pub fn try_init_skia() -> Result<(), String> {
    install(Draws::Skia)
}

/// `try_init` that panics on failure (tests): a silent fallback to a real window system would
/// make every later result meaningless.
pub fn init() {
    if let Err(e) = try_init() {
        panic!("{e}");
    }
}

/// `try_init_skia` that panics on failure (tests).
pub fn init_skia() {
    if let Err(e) = try_init_skia() {
        panic!("{e}");
    }
}

/// Messages Slint logged since the last call (binding loops, deprecations, runtime warnings).
pub fn take_logs() -> Vec<String> {
    LOGS.with(|l| {
        l.borrow()
            .as_ref()
            .map(|v| std::mem::take(&mut *v.borrow_mut()))
            .unwrap_or_default()
    })
}

/// Advance the mock clock and run timers and animations.
pub fn advance(ms: u64) {
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(ms));
    slint::platform::update_timers_and_animations();
}

/// A component whose window is shown while this value lives and hidden when it is dropped. Whatever
/// shows a window on this platform (the validator, the conformance driver, the mock rig, every test
/// of this crate and of lco-ui) holds it through this type.
///
/// `show()` makes the window keep a strong reference to its component until `hide()` (Slint:
/// "maintains an extra strong reference while the window is visible"), and the component owns its
/// window. A component that is shown and then only dropped is therefore never freed: the instance,
/// the compiled theme behind it and the compiler's object trees stay until the process ends (45 MB
/// for the widget test theme, 75 MB for base, debug build), and every later [`advance`] on the
/// thread goes on updating the lost window. Because of it the lco-ui test program needed more than
/// 20 GB (p6a-memleak, 2026-11-29).
pub struct Shown<T: ComponentHandle>(T);

impl<T: ComponentHandle> Shown<T> {
    /// Show `component`.
    pub fn new(component: T) -> Result<Shown<T>, slint::PlatformError> {
        component.show()?;
        Ok(Shown(component))
    }

    /// Take over a component that is shown already (the app shows its own window).
    pub fn adopt(component: T) -> Shown<T> {
        Shown(component)
    }
}

impl<T: ComponentHandle> Deref for Shown<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T: ComponentHandle> Drop for Shown<T> {
    fn drop(&mut self) {
        // while a failed test or a panicking theme is unwound, a second panic in here would abort
        // the whole program: that window stays, the report of the failure is worth more
        if !std::thread::panicking() {
            let _ = self.0.hide();
        }
    }
}
