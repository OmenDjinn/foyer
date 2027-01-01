//! libmpv, opened by name at run time. The signatures are copied by hand from `mpv/client.h` and
//! `mpv/render.h` (libmpv 2.x); nothing here is linked at build time.

use std::ffi::{CString, c_char, c_int, c_void};

pub type Handle = *mut c_void;
pub type RenderCtx = *mut c_void;

/// `mpv_render_param`
#[repr(C)]
pub struct Param {
    pub kind: c_int,
    pub data: *mut c_void,
}
/// `mpv_event` (the fields up to `data`)
#[repr(C)]
pub struct Event {
    pub id: c_int,
    pub error: c_int,
    pub reply_userdata: u64,
    pub data: *mut c_void,
}
/// `mpv_event_end_file` (the first two fields)
#[repr(C)]
pub struct EndFile {
    pub reason: c_int,
    pub error: c_int,
}

const EVENT_NONE: c_int = 0;
const EVENT_SHUTDOWN: c_int = 1;
const EVENT_COMMAND_REPLY: c_int = 5;
const EVENT_END_FILE: c_int = 7;
const EVENT_SEEK: c_int = 20;
const EVENT_PLAYBACK_RESTART: c_int = 21;
pub const END_FILE_EOF: c_int = 0;
pub const END_FILE_ERROR: c_int = 4;
pub const FORMAT_FLAG: c_int = 3;
pub const FORMAT_DOUBLE: c_int = 5;
pub const PARAM_API_TYPE: c_int = 1;
pub const PARAM_SW_SIZE: c_int = 17;
pub const PARAM_SW_FORMAT: c_int = 18;
pub const PARAM_SW_STRIDE: c_int = 19;
pub const PARAM_SW_POINTER: c_int = 20;
pub const UPDATE_FRAME: u64 = 1;

/// What mpv tells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Told {
    /// it has taken in the command with this number ([`Session::send`]); false: it could not do it
    Did(u64, bool),
    /// it goes to another place
    Goes,
    /// it is there: the first picture was shown
    There,
    /// the file is over: the reason (`END_FILE_…`) and the error
    End(c_int, c_int),
    Shutdown,
}

/// The resolved functions; `_lib` keeps them valid.
pub struct Lib {
    _lib: libloading::Library,
    pub create: unsafe extern "C" fn() -> Handle,
    pub set_option_string: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    pub initialize: unsafe extern "C" fn(Handle) -> c_int,
    pub command: unsafe extern "C" fn(Handle, *mut *const c_char) -> c_int,
    pub command_async: unsafe extern "C" fn(Handle, u64, *mut *const c_char) -> c_int,
    pub wait_event: unsafe extern "C" fn(Handle, f64) -> *mut Event,
    pub get_property: unsafe extern "C" fn(Handle, *const c_char, c_int, *mut c_void) -> c_int,
    pub set_property_string: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    pub render_create: unsafe extern "C" fn(*mut RenderCtx, Handle, *mut Param) -> c_int,
    pub render_update: unsafe extern "C" fn(RenderCtx) -> u64,
    pub render: unsafe extern "C" fn(RenderCtx, *mut Param) -> c_int,
    pub render_free: unsafe extern "C" fn(RenderCtx),
    pub terminate_destroy: unsafe extern "C" fn(Handle),
}

impl Lib {
    /// The one of the part "mpv", then `libmpv.so.2` and `libmpv.so` of the system; an error names what was missing.
    pub fn open() -> Result<Lib, String> {
        let mut last = String::new();
        let ours = lco_base::parts::file("mpv", "lib/libmpv.so.2");
        let theirs = ["libmpv.so.2", "libmpv.so"].map(std::path::PathBuf::from);
        for name in ours.into_iter().chain(theirs) {
            // SAFETY: loading a shared library runs its initialisers; libmpv's are the usual ones.
            match unsafe { libloading::Library::new(&name) } {
                Ok(lib) => return Self::resolve(lib),
                Err(e) => last = e.to_string(),
            }
        }
        Err(last)
    }

    fn resolve(lib: libloading::Library) -> Result<Lib, String> {
        macro_rules! sym {
            ($name:literal) => {
                // SAFETY: the type of the field the symbol goes into is the C signature of that function.
                *unsafe { lib.get($name) }.map_err(|e| e.to_string())?
            };
        }
        Ok(Lib {
            create: sym!(b"mpv_create\0"),
            set_option_string: sym!(b"mpv_set_option_string\0"),
            initialize: sym!(b"mpv_initialize\0"),
            command: sym!(b"mpv_command\0"),
            command_async: sym!(b"mpv_command_async\0"),
            wait_event: sym!(b"mpv_wait_event\0"),
            get_property: sym!(b"mpv_get_property\0"),
            set_property_string: sym!(b"mpv_set_property_string\0"),
            render_create: sym!(b"mpv_render_context_create\0"),
            render_update: sym!(b"mpv_render_context_update\0"),
            render: sym!(b"mpv_render_context_render\0"),
            render_free: sym!(b"mpv_render_context_free\0"),
            terminate_destroy: sym!(b"mpv_terminate_destroy\0"),
            _lib: lib,
        })
    }
}

/// One mpv core with a software render context.
pub struct Session<'a> {
    lib: &'a Lib,
    h: Handle,
    ctx: RenderCtx,
}

fn cs(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}

/// The words of a command as mpv takes them. They have to live as long as this.
fn args(words: &[CString]) -> Vec<*const c_char> {
    let end = std::iter::once(std::ptr::null());
    words.iter().map(|w| w.as_ptr()).chain(end).collect()
}

impl<'a> Session<'a> {
    /// Create the core with these options (name, value), initialise it and make the render context.
    pub fn new(lib: &'a Lib, options: &[(&str, &str)]) -> Result<Session<'a>, String> {
        // SAFETY: plain libmpv calls on the handle this function owns until Drop.
        unsafe {
            let h = (lib.create)();
            if h.is_null() {
                return Err("mpv_create failed".into());
            }
            let mut s = Session {
                lib,
                h,
                ctx: std::ptr::null_mut(),
            };
            for (k, v) in options {
                // an unknown option is not fatal: another libmpv may lack it
                (lib.set_option_string)(h, cs(k).as_ptr(), cs(v).as_ptr());
            }
            let r = (lib.initialize)(h);
            if r < 0 {
                return Err(format!("mpv_initialize failed ({r})"));
            }
            let mut api = *b"sw\0";
            let mut params = [
                Param {
                    kind: PARAM_API_TYPE,
                    data: api.as_mut_ptr().cast(),
                },
                Param {
                    kind: 0,
                    data: std::ptr::null_mut(),
                },
            ];
            let r = (lib.render_create)(&mut s.ctx, h, params.as_mut_ptr());
            if r < 0 {
                s.ctx = std::ptr::null_mut();
                return Err(format!("no software render context ({r})"));
            }
            Ok(s)
        }
    }

    /// `mpv_command` with these words.
    pub fn command(&self, words: &[&str]) -> bool {
        let words: Vec<CString> = words.iter().map(|w| cs(w)).collect();
        // SAFETY: a NULL-terminated array of C strings that outlive the call.
        unsafe { (self.lib.command)(self.h, args(&words).as_mut_ptr()) >= 0 }
    }

    /// `mpv_command_async`: mpv does what it is sent one after the other, and tells when it has taken this one in
    /// ([`Told::Did`] with this number). False: it does not know the command.
    pub fn send(&self, number: u64, words: &[&str]) -> bool {
        let words: Vec<CString> = words.iter().map(|w| cs(w)).collect();
        // SAFETY: as in `command`; mpv copies the words before the call returns.
        unsafe { (self.lib.command_async)(self.h, number, args(&words).as_mut_ptr()) >= 0 }
    }

    pub fn set(&self, name: &str, value: &str) -> bool {
        // SAFETY: two C strings that outlive the call.
        unsafe {
            (self.lib.set_property_string)(self.h, cs(name).as_ptr(), cs(value).as_ptr()) >= 0
        }
    }

    pub fn f64_prop(&self, name: &str) -> Option<f64> {
        let mut v = 0f64;
        // SAFETY: FORMAT_DOUBLE writes one f64 through the pointer.
        let r = unsafe {
            (self.lib.get_property)(
                self.h,
                cs(name).as_ptr(),
                FORMAT_DOUBLE,
                (&raw mut v).cast(),
            )
        };
        (r >= 0).then_some(v)
    }

    /// A property that is yes or no; no when there is none.
    pub fn is(&self, name: &str) -> bool {
        let mut v: c_int = 0;
        // SAFETY: FORMAT_FLAG writes one int through the pointer.
        let r = unsafe {
            (self.lib.get_property)(self.h, cs(name).as_ptr(), FORMAT_FLAG, (&raw mut v).cast())
        };
        r >= 0 && v != 0
    }

    /// What mpv has told since the last time (waits `timeout` seconds for the first word).
    pub fn events(&self, timeout: f64) -> Vec<Told> {
        let mut out = Vec::new();
        let mut wait = timeout;
        loop {
            // SAFETY: the returned event is valid until the next wait_event call on this handle.
            let ev = unsafe { &*(self.lib.wait_event)(self.h, wait) };
            wait = 0.0;
            match ev.id {
                EVENT_NONE => break,
                EVENT_COMMAND_REPLY => out.push(Told::Did(ev.reply_userdata, ev.error >= 0)),
                EVENT_SEEK => out.push(Told::Goes),
                EVENT_PLAYBACK_RESTART => out.push(Told::There),
                EVENT_END_FILE if !ev.data.is_null() => {
                    // SAFETY: for END_FILE `data` points at an mpv_event_end_file.
                    let e = unsafe { &*(ev.data as *const EndFile) };
                    out.push(Told::End(e.reason, e.error));
                }
                EVENT_SHUTDOWN => {
                    out.push(Told::Shutdown);
                    break;
                }
                _ => {}
            }
        }
        out
    }

    /// When a new frame is due, draw it (RGBA bytes, `w`*`h`*4) into `dst`; with `again` the one mpv shows is drawn when
    /// there is no new one. True when one was drawn.
    ///
    /// # Safety
    /// `dst` must be valid for `stride * h` bytes of writing.
    pub unsafe fn render_frame(
        &self,
        dst: *mut u8,
        w: u32,
        h: u32,
        stride: usize,
        again: bool,
    ) -> bool {
        // SAFETY: the render context is live; the caller vouches for `dst`.
        unsafe {
            if (self.lib.render_update)(self.ctx) & UPDATE_FRAME == 0 && !again {
                return false;
            }
            let mut size = [w as c_int, h as c_int];
            let mut fmt = *b"rgb0\0";
            let mut stride = stride;
            let mut params = [
                Param {
                    kind: PARAM_SW_SIZE,
                    data: size.as_mut_ptr().cast(),
                },
                Param {
                    kind: PARAM_SW_FORMAT,
                    data: fmt.as_mut_ptr().cast(),
                },
                Param {
                    kind: PARAM_SW_STRIDE,
                    data: (&raw mut stride).cast(),
                },
                Param {
                    kind: PARAM_SW_POINTER,
                    data: dst.cast(),
                },
                Param {
                    kind: 0,
                    data: std::ptr::null_mut(),
                },
            ];
            (self.lib.render)(self.ctx, params.as_mut_ptr()) >= 0
        }
    }
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        // SAFETY: the render context goes before the core, as render.h demands.
        unsafe {
            if !self.ctx.is_null() {
                (self.lib.render_free)(self.ctx);
            }
            (self.lib.terminate_destroy)(self.h);
        }
    }
}
