//! Slint's interpreter lies in `vendor/` with a patch (side release of phase 6a, 30 November 2026; `vendor/README.md`).
//! Here: the build takes the files (that they are the release with the patch: nxe1_vendor.rs), the patch does what it is for
//! (nothing is copied that was copied before: counted in bytes), and a theme sees no difference at the places the patch
//! changes (the tests of the last part pass with the released interpreter as well). No network, nothing from `~/.cargo`.

use lco_themes::headless::{self, Shown};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, ModelRc, PhysicalSize, VecModel};
use slint_interpreter::{ComponentDefinition, ComponentInstance, Struct, Value};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;

// ---------------------------------------------------------------- what the program allocates

/// The system's allocator, with a count of what each thread asked for.
struct Counting;

thread_local! {
    static ASKED: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
}

fn count(bytes: usize) {
    let _ = ASKED.try_with(|a| a.set((a.get().0 + 1, a.get().1 + bytes)));
}

// SAFETY: every call goes to the system's allocator with the arguments it came with
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        count(l.size());
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        count(l.size());
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        count(size);
        unsafe { System.realloc(p, l, size) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// The bytes this thread asks for while `f` runs.
fn bytes<T>(f: impl FnOnce() -> T) -> (usize, T) {
    let before = ASKED.get().1;
    let out = f();
    (ASKED.get().1 - before, out)
}

// ---------------------------------------------------------------- the files

fn vendor() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../vendor")
        .canonicalize()
        .expect("vendor/")
}

/// The build takes the interpreter from vendor/: `Cargo.lock` has it without a source, and what is built is the patched
/// one (the released one copies the body of a function for every call; see the tests below for the rest).
#[test]
fn smooth_vendor_is_what_is_built() {
    let root = vendor().join("..");
    let lock = std::fs::read_to_string(root.join("Cargo.lock")).unwrap();
    let block = lock
        .split("[[package]]")
        .find(|b| b.contains("\nname = \"slint-interpreter\"\n"))
        .expect("slint-interpreter in Cargo.lock");
    assert!(block.contains("\nversion = \"1.19.0\"\n"), "{block}");
    assert!(!block.contains("\nsource = "), "{block}");
    let toml = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
    assert!(
        toml.contains("\nslint-interpreter = { path = \"vendor/slint/slint-interpreter\" }\n"),
        "the line of the patch in Cargo.toml"
    );
    assert!(call_bytes(400) < call_bytes(1) + 1000);
}

// ---------------------------------------------------------------- small scenes

/// Compile a scene; its last component is the one to create.
fn compile(source: &str) -> ComponentDefinition {
    headless::init();
    let mut c = slint_interpreter::Compiler::default();
    c.set_style("fluent".into());
    let r = lco_themes::loader::block_on(
        c.build_from_source(source.to_string(), PathBuf::from("smooth-scene.slint")),
    );
    let said: Vec<String> = r
        .diagnostics()
        .filter(|d| d.level() == slint_interpreter::DiagnosticLevel::Error)
        .map(|d| d.to_string())
        .collect();
    assert_eq!(
        said,
        Vec::<String>::new(),
        "the scene does not compile:\n{source}"
    );
    r.components().last().expect("a component")
}

/// Compile, create and show a scene.
fn scene(source: &str) -> Shown<ComponentInstance> {
    let c = compile(source).create().unwrap();
    c.window().set_size(PhysicalSize::new(400, 300));
    let c = Shown::new(c).unwrap();
    headless::advance(16);
    c
}

fn num(c: &ComponentInstance, name: &str) -> f64 {
    match c.get_property(name) {
        Ok(Value::Number(n)) => n,
        other => panic!("{name}: {other:?}"),
    }
}

fn text(c: &ComponentInstance, name: &str) -> String {
    match c.get_property(name) {
        Ok(Value::String(s)) => s.to_string(),
        other => panic!("{name}: {other:?}"),
    }
}

fn set(c: &ComponentInstance, name: &str, v: impl Into<Value>) {
    c.set_property(name, v.into())
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));
}

fn call(c: &ComponentInstance, name: &str, args: &[Value]) -> Value {
    c.invoke(name, args)
        .unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

fn n(v: f64) -> Value {
    Value::Number(v)
}

/// A press and a release of the left button.
fn click(c: &ComponentInstance, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    c.window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    c.window()
        .dispatch_event(WindowEvent::PointerPressed { position, button });
    c.window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
    headless::advance(16);
}

/// Code that is as long as `terms` says and of which the short part runs while `root.k` is above 0: it costs as much as
/// it is long when it is copied, and as little as it is short when it is not.
fn code(terms: usize) -> String {
    format!("(root.k > 0 ? root.k : {})", list_of(terms))
}

/// The number of `terms`, written as a list of them.
fn list_of(terms: usize) -> String {
    format!("[{}].length", vec!["root.k"; terms].join(", "))
}

// ---------------------------------------------------------------- nothing is copied any more

/// The bytes a call of a function asks for whose body has `terms` terms that it does not come to.
fn call_bytes(terms: usize) -> usize {
    let long = list_of(terms);
    let c = scene(&format!(
        "export global G {{ in property <float> k: 1;
            public pure function g(x: float) -> float {{ if (x > 0) {{ return x; }} return {}; }} }}
        export component S inherits Window {{
            in property <float> k: 1;
            public pure function f(x: float) -> float {{ if (x > 0) {{ return x; }} return {long}; }}
            callback by-slint(float) -> float;
            by-slint(x) => {{ return root.f(x) + G.g(x); }}
        }}",
        long.replace("root.k", "self.k"),
    ));
    let mut total = 0;
    for _ in 0..2 {
        total = bytes(|| call(&c, "f", &[n(3.)])).0
            + bytes(|| c.invoke_global("G", "g", &[n(3.)]).unwrap()).0
            + bytes(|| call(&c, "by-slint", &[n(3.)])).0;
    }
    assert_eq!(call(&c, "by-slint", &[n(3.)]), n(6.));
    assert_eq!(call(&c, "f", &[n(-1.)]), n(terms as f64));
    assert_eq!(c.invoke_global("G", "g", &[n(-1.)]), Ok(n(terms as f64)));
    total
}

/// A function's body is read where it is: a call costs the same however long the body is (from Rust, from Slint, of a
/// component and of a global).
#[test]
fn smooth_a_call_does_not_copy_the_function() {
    let (short, long) = (call_bytes(1), call_bytes(400));
    println!("a call: {short} bytes with a short body, {long} with a long one");
    assert!(
        long < short + 1000,
        "{short} bytes, {long} with a long body"
    );
}

/// Every place of a component that has code: with the code as `@` (`k` is 1, then 6, 7 and 2).
const PLACES: [(&str, &str); 14] = [
    (
        "a property",
        "property <float> q: @; changed k => { p = q; }",
    ),
    (
        "a property of an item",
        "r := Rectangle { width: @ * 1px; } changed k => { p = r.width / 1px; }",
    ),
    (
        "an animation",
        "changed k => { p = k; } animate p { duration: @ * 100ms; }",
    ),
    (
        "a transition",
        "states [ s when k > 5: { p: k; in { animate p { duration: @ * 100ms; } } out { animate p { duration: @ * 100ms; } } } ]",
    ),
    (
        "a callback",
        "callback c(); c => { p = @; } changed k => { c(); }",
    ),
    (
        "a callback of an item",
        "t := TouchArea { clicked => { p = @; } } changed k => { t.clicked(); }",
    ),
    ("a change handler", "changed k => { p = @; }"),
    (
        "a timer",
        "Timer { interval: @ * 100ms; running: k > 5; triggered => { p = @; } }",
    ),
    ("a condition", "if @ > 5 : Rectangle { init => { p = k; } }"),
    (
        "a model",
        "for i in floor(@ / 3) : Rectangle { init => { p = k; } }",
    ),
    (
        "a layout",
        "HorizontalLayout { spacing: @ * 1px; Rectangle { } r := Rectangle { horizontal-stretch: @; changed x => { p = self.x / 1px; } } }",
    ),
    ("the code at the start", "init => { p = @; }"),
    (
        "a two-way binding",
        "property <float> a: @; property <float> q <=> a; changed q => { p = q; }",
    ),
    (
        "a function",
        "function f() -> float { return @; } changed k => { p = f(); }",
    ),
];

/// The bytes one more instance of a component with `code` in it asks for, and those its code asks for when what it looks
/// at changes (its timers start, its properties move to the new values, its handlers run).
fn instance_bytes(code: &str) -> (usize, usize) {
    let d = compile(&format!(
        "component C {{ in property <float> k: 1; out property <float> out: p; property <float> p; {code} }}
        export component S inherits Window {{
            in property <float> k: 1;
            out property <float> out: c.out;
            c := C {{ k: root.k; }}
        }}",
    ));
    let show = || Shown::new(d.create().unwrap()).unwrap();
    let work = |c: &ComponentInstance| {
        for k in [6., 7., 2.] {
            set(c, "k", n(k));
            for _ in 0..3 {
                headless::advance(1000);
                num(c, "out");
            }
        }
    };
    let first = show();
    work(&first);
    let (create, second) = bytes(show);
    (create, bytes(|| work(&second)).0)
}

/// All instances of a component share its code: one more asks for the same memory however long the code is, when it is
/// made and when its code runs.
#[test]
fn smooth_instances_share_the_code() {
    let mut bad = vec![];
    for (what, place) in PLACES {
        let with = |terms| instance_bytes(&place.replace('@', &code(terms)));
        let (short, long) = (with(1), with(400));
        println!("{what}: {short:?} bytes with short code, {long:?} with long code");
        if long.0 > short.0 + 1000 || long.1 > short.1 + 1000 {
            bad.push(format!("{what}: {short:?} bytes, {long:?} with long code"));
        }
    }
    assert_eq!(bad, Vec::<String>::new());
}

/// A struct is copied when somebody writes to it, not when somebody reads it; its default is made once.
#[test]
fn smooth_a_struct_is_not_copied_to_be_read() {
    let with = |fields: usize| {
        let names: Vec<String> = (0..fields).map(|i| format!("f{i}")).collect();
        let types = names
            .iter()
            .map(|f| format!("{f}: float,"))
            .collect::<String>();
        let d = compile(&format!(
            "export struct Big {{ {types} }}
            export component S inherits Window {{
                in property <float> k: 1;
                in-out property <Big> big;
                out property <float> sum: root.k + root.big.f0 + root.big.f1;
            }}"
        ));
        let c = d.create().unwrap();
        assert_eq!(num(&c, "sum"), 1.);
        set(&c, "k", n(2.));
        let (read, v) = bytes(|| num(&c, "sum"));
        assert_eq!(v, 2.);
        let (create, _other) = bytes(|| d.create().unwrap());
        (read, create)
    };
    let (few, many) = (with(2), with(200));
    println!("a struct of 2 and of 200 fields, bytes to read and to create: {few:?} {many:?}");
    assert!(many.0 < few.0 + 500, "read: {few:?} {many:?}");
    assert!(many.1 < few.1 + 2000, "create: {few:?} {many:?}");
}

/// The position of an item is read in place, and the properties of an item are found without a list made for it.
#[test]
fn smooth_positions_and_item_properties_are_read_in_place() {
    let with = |items: usize| {
        let rows: String = (0..items)
            .map(|i| format!("Rectangle {{ x: {i}px + root.k * 1px; y: root.k * 1px; width: 3px; height: 3px; }}"))
            .collect();
        let c = scene(&format!(
            "export component S inherits Window {{ in property <float> k: 1; {rows} }}"
        ));
        let mv = |x: f32| {
            let position = LogicalPosition::new(x, 200.);
            c.window()
                .dispatch_event(WindowEvent::PointerMoved { position });
        };
        mv(1.);
        mv(2.);
        bytes(|| mv(3.)).0
    };
    let (few, many) = (with(1), with(101));
    println!("a move of the pointer over 1 and 101 items: {few} and {many} bytes");
    assert!(
        many < few + 100 * 40,
        "{few} bytes for 1 item, {many} for 101"
    );

    let c = scene(
        "export component S inherits Window {
            in property <float> k: 1;
            t := Text { text: \"a\"; font-size: 10px; opacity: 0.5; }
            public function read() -> float { return root.k + t.font-size / 1px + t.letter-spacing / 1px; }
            public function nothing() -> float { return root.k; }
        }",
    );
    for f in ["read", "nothing"] {
        call(&c, f, &[]);
    }
    let (read, _) = bytes(|| call(&c, "read", &[]));
    let (nothing, _) = bytes(|| call(&c, "nothing", &[]));
    println!("two properties of a Text: {read} bytes, none: {nothing}");
    assert!(read < nothing + 200, "{read} bytes, {nothing} without them");
}

/// What an item tree is made of is kept once for all its instances.
#[test]
fn smooth_instances_share_the_tables_of_their_tree() {
    let with = |items: usize| {
        let rows = "Rectangle { }".repeat(items);
        let d = compile(&format!(
            "component Row {{ {rows} }}
            export component S inherits Window {{
                in-out property <int> rows: 1;
                for i in root.rows : Row {{ }}
            }}"
        ));
        let c = Shown::new(d.create().unwrap()).unwrap();
        c.window().set_size(PhysicalSize::new(100, 100));
        headless::advance(16);
        let count = || {
            i_slint_backend_testing::ElementHandle::find_by_element_type_name(&*c, "Rectangle")
                .count()
        };
        assert!(count() >= items);
        let (b, _) = bytes(|| {
            set(&c, "rows", n(11.));
            headless::advance(16);
            count()
        });
        b / 10
    };
    let (few, many) = (with(10), with(110));
    let each = (many - few) / 100;
    println!("a row of 10 and of 110 items: {few} and {many} bytes, {each} per item");
    // an item itself asks for about 560 bytes; with tables of its own for every instance it is about 1 KB
    assert!(each < 700, "{each} bytes per item");
}

// ---------------------------------------------------------------- a theme sees no difference

/// A function and a binding whose code runs again while it runs (Slint's compiler refuses a function that calls itself and
/// a callback does not run twice at a time, so each step down goes through a callback of its own that Rust answers): each
/// run has its own arguments and variables.
#[test]
fn smooth_code_runs_again_while_it_runs() {
    let c = scene(
        "export global G {
            callback r1(int) -> int; callback r2(int) -> int; callback r3(int) -> int;
            public function fact(x: int) -> int {
                let mine = x;
                if (x <= 1) { return 1; }
                let rest = x == 4 ? r1(x - 1) : x == 3 ? r2(x - 1) : r3(x - 1);
                return mine * rest * 100 + x;
            }
        }
        export component S inherits Window {
            callback r1(int) -> string; callback r2(int) -> string; callback r3(int) -> string;
            public function down(x: int) -> string {
                let mine = x + \":\";
                if (x <= 0) { return \".\"; }
                let rest = x == 3 ? r1(x - 1) : x == 2 ? r2(x - 1) : r3(x - 1);
                return mine + x + \" \" + rest + mine;
            }
            in-out property <int> k: 1;
            pure callback seen(int) -> int;
            out property <int> bound: k > 0 ? seen(k) + k : 0;
            out property <int> other: k * 100;
        }",
    );
    for r in ["r1", "r2", "r3"] {
        let weak = c.as_weak();
        c.set_callback(r, move |a| call(&weak.unwrap(), "down", a))
            .unwrap();
        let weak = c.as_weak();
        c.set_global_callback("G", r, move |a| {
            weak.unwrap().invoke_global("G", "fact", a).unwrap()
        })
        .unwrap();
    }
    // a binding whose code asks for another binding of the same component while it runs
    let weak = c.as_weak();
    c.set_callback("seen", move |_| {
        weak.unwrap().get_property("other").unwrap()
    })
    .unwrap();
    let said = |v: &str| Value::String(v.into());
    assert_eq!(call(&c, "down", &[n(0.)]), said("."));
    assert_eq!(call(&c, "down", &[n(3.)]), said("3:3 2:2 1:1 .1:2:3:"));
    // ((1 * 2 * 100 + 2) * 3 * 100 + 3) * 4 * 100 + 4
    assert_eq!(
        c.invoke_global("G", "fact", &[n(4.)]),
        Ok(n(((202. * 300. + 3.) * 400.) + 4.))
    );
    assert_eq!(num(&c, "bound"), 101.);
    set(&c, "k", n(3.));
    assert_eq!(num(&c, "bound"), 303.);
}

/// The handlers of callbacks are replaced while other code runs; the code goes on to its end, and the next call is the
/// new handler's. (A handler that replaces itself while it runs is refused by Slint's core, with and without the patch.)
#[test]
fn smooth_handlers_are_replaced_while_code_runs() {
    let c = scene(
        "export global G {
            callback again(int) -> string;
            again(x) => { return \"first\" + x; }
            callback untouched() -> string;
            untouched => { return \"same\"; }
        }
        export component S inherits Window {
            out property <string> said;
            callback replace();
            callback work(int) -> string;
            work(x) => { return \"old\" + x; }
            callback inner() -> string;
            inner => { root.replace(); return work(1) + G.again(1) + G.untouched(); }
            public function outer() -> string {
                said = work(1);
                let got = inner();
                said += work(2) + G.again(2);
                return got;
            }
            in-out property <int> k;
            changed k => { said = \"changed\" + k; root.replace(); said += work(k); }
        }",
    );
    let (weak, round) = (c.as_weak(), Rc::new(Cell::new(0)));
    c.set_callback("replace", move |_| {
        let c = weak.unwrap();
        round.set(round.get() + 1);
        let r = round.get();
        let mine = move |what: &str, a: &[Value]| {
            let Value::Number(x) = a[0] else { panic!() };
            Value::String(format!("{what}{r}-{x} ").into())
        };
        c.set_callback("work", move |a| mine("new", a)).unwrap();
        c.set_global_callback("G", "again", move |a| mine("second", a))
            .unwrap();
        Value::Void
    })
    .unwrap();
    let said = |v: &str| Value::String(v.into());
    assert_eq!(c.invoke_global("G", "again", &[n(0.)]), Ok(said("first0")));
    assert_eq!(call(&c, "work", &[n(0.)]), said("old0"));
    assert_eq!(call(&c, "outer", &[]), said("new1-1 second1-1 same"));
    assert_eq!(text(&c, "said"), "old1new1-2 second1-2 ");
    assert_eq!(call(&c, "outer", &[]), said("new2-1 second2-1 same"));
    assert_eq!(text(&c, "said"), "new1-1 new2-2 second2-2 ");
    set(&c, "k", n(5.));
    headless::advance(16);
    assert_eq!(text(&c, "said"), "changed5new3-5 ");
}

/// Items whose own code makes them go away: a row of a model, the item of a condition, a popup. The rest of the code runs
/// to its end with the values of the item.
#[test]
fn smooth_an_item_goes_away_while_its_code_runs() {
    let c = scene(
        "export component S inherits Window {
            in-out property <[string]> rows;
            in-out property <bool> there: true;
            out property <string> said;
            out property <int> shown: there ? 1 : 0;
            callback remove(int);
            for r[i] in rows : TouchArea {
                property <string> own: r + i;
                x: 0px; y: i * 20px; width: 100px; height: 20px;
                clicked => { said += own; root.remove(i); said += \"-\" + own; said += \";\"; }
            }
            if there : TouchArea {
                property <string> own: \"if\" + shown;
                x: 200px; y: 0px; width: 100px; height: 20px;
                clicked => { root.there = false; said += own; said += \"/\" + self.width / 1px; }
            }
            p := PopupWindow {
                x: 0px; y: 100px; width: 100px; height: 20px;
                close-policy: no-auto-close;
                TouchArea {
                    property <string> own: \"popup\";
                    clicked => { p.close(); said += own; said += self.width / 1px; }
                }
            }
            public function open() { p.show(/* a popup */); }
        }",
    );
    let rows: Rc<VecModel<Value>> = Rc::new(VecModel::from(
        ["a", "b", "c"].map(|s| Value::String(s.into())).to_vec(),
    ));
    set(&c, "rows", Value::Model(ModelRc::from(rows.clone())));
    let r2 = rows.clone();
    c.set_callback("remove", move |a| {
        let Value::Number(i) = a[0] else { panic!() };
        r2.remove(i as usize);
        // the rows are made again while the handler of one of them runs
        headless::advance(16);
        Value::Void
    })
    .unwrap();
    headless::advance(16);
    click(&c, 90., 30.);
    assert_eq!(text(&c, "said"), "b1-b1;");
    assert_eq!(rows.row_count(), 2);
    click(&c, 90., 30.);
    assert_eq!(text(&c, "said"), "b1-b1;c1-c1;");
    click(&c, 90., 10.);
    assert_eq!(text(&c, "said"), "b1-b1;c1-c1;a0-a0;");
    assert_eq!(rows.row_count(), 0);

    set(&c, "there", true);
    let before = text(&c, "said");
    click(&c, 210., 10.);
    assert_eq!(text(&c, "said"), before.clone() + "if0/100");
    let before = text(&c, "said");
    call(&c, "open", &[]);
    headless::advance(16);
    click(&c, 10., 110.);
    assert_eq!(text(&c, "said"), before + "popup100");
}

fn s(fields: &[(&str, Value)]) -> Value {
    Value::Struct(
        fields
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect::<Struct>(),
    )
}

/// Two places that hold the same struct: what is written to one is not seen in the other.
#[test]
fn smooth_a_struct_belongs_to_who_writes_to_it() {
    let c = scene(
        "export struct Inner { x: int, words: string }
        export struct Outer { a: int, inner: Inner }
        export component S inherits Window {
            in-out property <Outer> one: { a: 1, inner: { x: 10, words: \"w\" } };
            in-out property <Outer> two;
            in-out property <Outer> three;
            in-out property <[Outer]> rows: [ { a: 1, inner: { x: 10 } }, { a: 2 } ];
            out property <int> one-x: one.inner.x;
            public function copy() { two = one; three = one; }
            public function write() { two.inner.x = 20; three.a = 30; }
            public function rows-write() { rows[0].inner.x += 5; rows[1] = rows[0]; rows[1].a = 99; }
            public pure function changed-copy(o: Outer) -> Outer { return { a: o.a + 1, inner: o.inner }; }
        }",
    );
    call(&c, "copy", &[]);
    let one = c.get_property("one").unwrap();
    assert_eq!(c.get_property("two").unwrap(), one);
    call(&c, "write", &[]);
    let inner = |x: f64| s(&[("x", n(x)), ("words", Value::String("w".into()))]);
    let is = |name: &str, a: f64, x: f64| {
        assert_eq!(
            c.get_property(name).unwrap(),
            s(&[("a", n(a)), ("inner", inner(x))]),
            "{name}"
        );
    };
    is("one", 1., 10.);
    is("two", 1., 20.);
    is("three", 30., 10.);
    assert_eq!(one, c.get_property("one").unwrap());
    assert_eq!(num(&c, "one-x"), 10.);
    // through Rust: a struct that was taken out is ours
    let Value::Struct(mut taken) = c.get_property("one").unwrap() else {
        panic!()
    };
    let copy = taken.clone();
    taken.set_field("a".into(), n(7.));
    assert_eq!(copy.get_field("a"), Some(&n(1.)));
    assert_eq!(taken.get_field("a"), Some(&n(7.)));
    is("one", 1., 10.);
    assert!(Value::Struct(taken.clone()) != Value::Struct(copy));
    set(&c, "one", Value::Struct(taken.clone()));
    taken.set_field("a".into(), n(8.));
    is("one", 7., 10.);
    is("two", 1., 20.);
    // a struct that lacks fields gets the defaults of its type, and is another one than the program's
    let short = s(&[("a", n(4.))]);
    set(&c, "three", short.clone());
    assert_eq!(
        c.get_property("three").unwrap(),
        s(&[
            ("a", n(4.)),
            (
                "inner",
                s(&[("x", n(0.)), ("words", Value::String("".into()))])
            )
        ])
    );
    assert_eq!(short, s(&[("a", n(4.))]));
    // rows of a model
    call(&c, "rows-write", &[]);
    let Value::Model(rows) = c.get_property("rows").unwrap() else {
        panic!()
    };
    let row = |i: usize| match rows.row_data(i).unwrap() {
        Value::Struct(s) => {
            let Some(Value::Struct(inner)) = s.get_field("inner").cloned() else {
                panic!()
            };
            (
                s.get_field("a").cloned().unwrap(),
                inner.get_field("x").cloned().unwrap(),
            )
        }
        other => panic!("{other:?}"),
    };
    assert_eq!(row(0), (n(1.), n(15.)));
    assert_eq!(row(1), (n(99.), n(15.)));
    let Value::Struct(o) = call(&c, "changed-copy", &[c.get_property("two").unwrap()]) else {
        panic!()
    };
    assert_eq!(o.get_field("a"), Some(&n(2.)));
    is("two", 1., 20.);
}

/// The default of a struct type is the same for every property of the type, and nobody can write into it: neither a field
/// nor a row of an array that the type's declaration gives it.
#[test]
fn smooth_the_default_of_a_struct_is_nobodys() {
    let d = compile(
        "export struct In { list: [int] = [1, 2, 3], none: [int], x: int = 4, text: string }
        export struct Out { in: In, flag: bool }
        export component S inherits Window {
            in-out property <Out> one;
            in-out property <Out> two;
            in-out property <In> three;
            in-out property <In> four;
            out property <int> len: two.in.list.length;
            public function write() { one.in.x = 5; one.in.text = \"t\"; one.flag = true; three.x = 6; }
            public function write-rows() { one.in.list[0] = 9; three.list[1] = 8; three.none[0] = 7; }
        }",
    );
    let (a, b) = (d.create().unwrap(), d.create().unwrap());
    // the fields x and text, the rows of the list, and whether its other list is empty
    let read = |i: Struct| -> (Value, Value, Vec<Value>, usize) {
        let list = |f: &str| match i.get_field(f) {
            Some(Value::Model(m)) => m.iter().collect::<Vec<_>>(),
            other => panic!("{f}: {other:?}"),
        };
        (
            i.get_field("x").cloned().unwrap(),
            i.get_field("text").cloned().unwrap(),
            list("list"),
            list("none").len(),
        )
    };
    let of = |c: &ComponentInstance, p: &str| match c.get_property(p).unwrap() {
        Value::Struct(o) => match o.get_field("in") {
            Some(Value::Struct(i)) => read(i.clone()),
            None => read(o),
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    };
    let row = |x: f64, text: &str, list: [f64; 3]| {
        (
            n(x),
            Value::String(text.into()),
            list.map(n).to_vec(),
            0usize,
        )
    };
    let fresh = row(4., "", [1., 2., 3.]);
    let all = ["one", "two", "three", "four"];
    for c in [&a, &b] {
        for p in all {
            assert_eq!(of(c, p), fresh, "{p}");
        }
    }
    call(&a, "write", &[]);
    assert_eq!(of(&a, "one"), row(5., "t", [1., 2., 3.]));
    assert_eq!(of(&a, "three"), row(6., "", [1., 2., 3.]));
    for (c, p) in [(&a, "two"), (&a, "four"), (&b, "one"), (&b, "three")] {
        assert_eq!(of(c, p), fresh, "{p}");
    }
    call(&a, "write-rows", &[]);
    assert_eq!(of(&a, "one"), row(5., "t", [9., 2., 3.]));
    assert_eq!(of(&a, "three"), row(6., "", [1., 8., 3.]));
    for (c, p) in [(&a, "two"), (&a, "four"), (&b, "one"), (&b, "three")] {
        assert_eq!(of(c, p), fresh, "{p}");
    }
    let c = d.create().unwrap();
    for p in all {
        assert_eq!(of(&c, p), fresh, "{p}");
    }
    assert_eq!(num(&c, "len"), 3.);
}

/// Two compilations in one process with the same names and other contents; the first one is dropped, its instance and the
/// values that came from it go on.
#[test]
fn smooth_two_compilations_do_not_meet() {
    let source = |text: &str, number: i32, extra: &str| {
        format!(
            "export struct Row {{ name: string, {extra} n: int }}
            export global G {{ out property <Row> row: {{ name: \"{text}\", n: {number} }}; callback ask() -> string;
                ask => {{ return row.name + {number}; }} }}
            export component S inherits Window {{
                in-out property <Row> own;
                out property <string> said: G.row.name + G.row.n + own.name + own.n;
                for i in 3 : Rectangle {{ x: i * {number}px; width: {number}px; height: 10px; }}
                public pure function f(x: int) -> int {{ return x + {number}; }}
            }}"
        )
    };
    let first = compile(&source("first", 1, ""));
    let one = Shown::new(first.create().unwrap()).unwrap();
    assert_eq!(text(&one, "said"), "first10");
    let kept = one.get_property("own").unwrap();
    let second = compile(&source("second", 2, "more: [int], also: color,"));
    let two = Shown::new(second.create().unwrap()).unwrap();
    assert_eq!(text(&two, "said"), "second20");
    drop(first);
    assert_eq!(text(&one, "said"), "first10");
    assert_eq!(call(&one, "f", &[n(1.)]), n(2.));
    assert_eq!(call(&two, "f", &[n(1.)]), n(3.));
    drop(one);
    for round in 0..20 {
        let c = scene(&source("again", 100 + round, "more: string,"));
        assert_eq!(text(&c, "said"), format!("again{}0", 100 + round));
        assert_eq!(
            c.invoke_global("G", "ask", &[]),
            Ok(Value::String(format!("again{}", 100 + round).into()))
        );
        let Value::Struct(own) = c.get_property("own").unwrap() else {
            panic!()
        };
        assert_eq!(own.iter().count(), 3);
    }
    assert_eq!(text(&two, "said"), "second20");
    let Value::Struct(kept) = kept else { panic!() };
    assert_eq!(kept.iter().count(), 2);
    let Value::Struct(own) = two.get_property("own").unwrap() else {
        panic!()
    };
    assert_eq!(own.iter().count(), 4);
}

/// Which code belongs to which place: every kind of it twice in one component, two components deep, with a child whose
/// binding the parent replaces.
#[test]
fn smooth_every_place_runs_its_own_code() {
    let c = scene(
        "export global Log { in-out property <string> t; public function add(s: string) { t += s + \" \"; } }
        component Child {
            in-out property <int> a: 1;
            in-out property <int> b: 2;
            in property <int> both: a * 10 + b;
            callback one(int) -> int;
            callback two(int) -> int;
            one(x) => { return x + a; }
            two(x) => { return x * 100 + b; }
            changed a => { Log.add(\"a\" + a); }
            changed b => { Log.add(\"b\" + b); }
            init => { Log.add(\"child\" + a); }
            if a > 5 : Rectangle { init => { Log.add(\"if\" + a); } }
            for i in b : Rectangle { init => { Log.add(\"for\" + i); } }
            public function f() -> int { return a; }
            public function g() -> int { return b * f(); }
        }
        component Middle {
            in-out property <int> k: 7;
            x1 := Child { a: root.k; }
            x2 := Child { b: 0; both: 5; two(x) => { return x - 1; } }
            out property <string> all: x1.both + \" \" + x2.both;
            public function calls() -> string {
                return x1.one(1) + \" \" + x1.two(1) + \" \" + x2.one(1) + \" \" + x2.two(1) + \" \" + x1.g() + \" \" + x2.g();
            }
        }
        export component S inherits Window {
            in-out property <int> k <=> m.k;
            m := Middle { }
            out property <string> all: m.all;
            out property <string> log: Log.t;
            public function calls() -> string { return m.calls(); }
            public function clear() { Log.t = \"\"; }
            in-out property <int> state-of: 0;
            out property <int> value: 0;
            states [
                low when state-of == 1 : { value: 11; }
                high when state-of == 2 : { value: 22; }
            ]
            in-out property <bool> run: false;
            out property <string> ticks;
            Timer { interval: 100ms; running: root.run; triggered => { root.ticks += \"x\"; } }
            Timer { interval: 250ms; running: root.run; triggered => { root.ticks += \"y\"; } }
            in-out property <duration> step: 10000s;
            out property <int> steps;
            Timer { interval: root.step; running: true; triggered => { root.steps += 1; } }
            out property <float> slow: state-of * 100;
            out property <float> fast: state-of * 100;
            out property <float> at-once: state-of * 100;
            animate slow { duration: 1000ms; easing: linear; }
            animate fast { duration: 100ms; easing: linear; }
            out property <float> by-state <=> stated.by-state;
            stated := Rectangle {
                in-out property <float> by-state: 0;
                states [
                    up when root.state-of == 1 : {
                        by-state: 100;
                        in { animate by-state { duration: 1000ms; easing: linear; } }
                    }
                ]
            }
        }",
    );
    assert_eq!(text(&c, "all"), "72 5");
    assert_eq!(
        call(&c, "calls", &[]),
        Value::String("8 102 2 0 14 0".into())
    );
    let log = text(&c, "log");
    let mut words: Vec<&str> = log.split_whitespace().collect();
    words.sort_unstable();
    assert_eq!(words, ["child1", "child7", "for0", "for1", "if7"], "{log}");
    call(&c, "clear", &[]);
    set(&c, "k", n(3.));
    headless::advance(16);
    assert_eq!(text(&c, "log"), "a3 ");
    assert_eq!(text(&c, "all"), "32 5");
    assert_eq!(
        call(&c, "calls", &[]),
        Value::String("4 102 2 0 6 0".into())
    );
    let near = |p: &str, want: f64| {
        let is = num(&c, p);
        assert!((is - want).abs() < 4., "{p}: {is}, not {want}");
    };
    let moving = ["slow", "fast", "at-once", "by-state"];
    for p in moving {
        near(p, 0.);
    }
    set(&c, "state-of", n(1.));
    headless::advance(0);
    for p in moving {
        near(p, if p == "at-once" { 100. } else { 0. });
    }
    headless::advance(50);
    near("slow", 5.);
    near("fast", 50.);
    near("by-state", 5.);
    headless::advance(450);
    near("slow", 50.);
    near("fast", 100.);
    near("by-state", 50.);
    headless::advance(600);
    near("slow", 100.);
    near("by-state", 100.);
    assert_eq!(num(&c, "steps"), 0.);
    set(&c, "step", n(100.));
    for _ in 0..100 {
        headless::advance(10);
    }
    let steps = num(&c, "steps");
    assert!((9. ..=11.).contains(&steps), "{steps} steps");
    set(&c, "step", n(1e9));
    for (state, value) in [(1., 11.), (2., 22.), (0., 0.)] {
        set(&c, "state-of", n(state));
        headless::advance(16);
        assert_eq!(num(&c, "value"), value);
    }
    set(&c, "run", true);
    for _ in 0..50 {
        headless::advance(10);
    }
    set(&c, "run", false);
    headless::advance(10);
    let ticks = text(&c, "ticks");
    // 500 ms of the mock clock: the last tick of each may be one step further on
    let (x, y) = (ticks.matches('x').count(), ticks.matches('y').count());
    assert!((4..=5).contains(&x) && (1..=2).contains(&y), "{ticks}");
    headless::advance(1000);
    assert_eq!(text(&c, "ticks"), ticks);
}

/// What an argument is when it is a struct or a list: the declared types of the arguments are known in the code of every
/// kind of function and callback.
#[test]
fn smooth_arguments_have_their_types() {
    let c = scene(
        "export global G {
            public pure function last(a: [string], b: [int]) -> string { return a[9] + b[9] + a[0]; }
            public pure function any(a: [string], b: [int]) -> int { return b[7]; }
            callback asked(int, [string]) -> string;
            asked(x, a) => { return a[x]; }
        }
        export component S inherits Window {
            callback c(int, [string]) -> string;
            c(x, a) => { return a[x]; }
            public pure function f(b: [int], a: [string]) -> string { return a[9]; }
            public pure function g(b: [int], a: [string]) -> int { return b[9]; }
            public function by-slint() -> string {
                return G.last([\"q\"], [1]) + \"|\" + f([1], [\"q\"]) + \"|\" + g([1], [\"q\"]) + \"|\" + G.asked(9, [\"q\"])
                    + \"|\" + c(9, [\"q\"]) + \"|\" + G.any([\"q\"], [1]);
            }
        }",
    );
    let list = |v: Vec<Value>| Value::Model(ModelRc::new(VecModel::from(v)));
    let (texts, numbers) = (
        list(vec![Value::String("q".into())]),
        list(vec![n(1.), n(2.)]),
    );
    let said = |v: &str| Value::String(v.into());
    assert_eq!(text_of(call(&c, "by-slint", &[])), "0q||0|||0");
    assert_eq!(call(&c, "f", &[numbers.clone(), texts.clone()]), said(""));
    assert_eq!(call(&c, "g", &[numbers.clone(), texts.clone()]), n(0.));
    for x in [9., -1., 1.] {
        assert_eq!(call(&c, "c", &[n(x), texts.clone()]), said(""));
        assert_eq!(
            c.invoke_global("G", "asked", &[n(x), texts.clone()]),
            Ok(said(""))
        );
    }
    let both = [texts.clone(), numbers.clone()];
    assert_eq!(c.invoke_global("G", "any", &both), Ok(n(0.)));
    assert_eq!(c.invoke_global("G", "last", &both), Ok(said("0q")));
}

/// Numbers are computed as before, the odd ones too.
#[test]
fn smooth_numbers_are_computed_as_before() {
    let c = scene(
        "export component S inherits Window {
            in property <float> a;
            in property <float> b;
            out property <string> all: (a + b) + \" \" + (a - b) + \" \" + (a * b) + \" \" + (a / b);
            out property <string> order: w(a < b) + w(a > b) + w(a <= b) + w(a >= b) + w(a == b) + w(a != b);
            pure function w(b: bool) -> string { return b ? \"true \" : \"false \"; }
            in property <string> t: \"t\";
            out property <string> mixed: (t + a) + w(t == \"t\") + (1px + 2px) / 1px + w(3s > 2s);
        }",
    );
    let nan = f64::NAN;
    let inf = f64::INFINITY;
    for (a, b, all, order) in [
        (6., 4., "10 2 24 1.5", "false true false true false true"),
        (2., 2., "4 0 4 1", "false false true true true false"),
        (1., 0., "1 1 0 inf", "false true false true false true"),
        (0., 0., "0 0 0 NaN", "false false true true true false"),
        (-0., 0., "0 0 0 NaN", "false false true true true false"),
        (0., -5., "-5 5 -0 -0", "false true false true false true"),
        (
            0.5,
            0.25,
            "0.75 0.25 0.125 2",
            "false true false true false true",
        ),
        (
            nan,
            1.,
            "NaN NaN NaN NaN",
            "false false false false false true",
        ),
        (
            inf,
            inf,
            "inf NaN inf NaN",
            "false false true true false true",
        ),
    ] {
        set(&c, "a", n(a));
        set(&c, "b", n(b));
        assert_eq!(text(&c, "all"), all, "{a} {b}");
        assert_eq!(text(&c, "order").trim(), order, "{a} {b}");
    }
    set(&c, "a", n(5.));
    assert_eq!(text(&c, "mixed"), "t5true 3true ");
}

/// The variables of a block, of the block in it and of the function that is called from there.
#[test]
fn smooth_local_variables_are_those_of_their_block() {
    let c = scene(
        "export struct P { x: int, y: int }
        export component S inherits Window {
            in-out property <[P]> rows: [ { x: 1, y: 2 }, { x: 3, y: 4 }, { x: 5, y: 6 } ];
            public function f(a: int) -> string {
                let v = a + 1;
                let w = v * 2;
                if (a > 0) {
                    let in-v = \"in\" + w;
                    let x = in-v + w;
                    return in-v + x + root.g(w) + v + w;
                } else {
                    let x = -1;
                    if (a < -10) { let in-v = x * 2; return in-v + root.g(in-v) + x; }
                }
                let x = w + v;
                return \"out\" + v + w + x;
            }
            public function g(a: int) -> string { let v = a; let w = v + v; return \"[\" + v + w + \"]\"; }
            public function rows-of(i: int) -> string {
                let row = rows[i];
                let x = row.x;
                let sum = row.y + rows[i + 1].x;
                return x + \" \" + sum + \" \" + g(row.x) + row.y;
            }
        }",
    );
    let got = |f: &str, a: f64| text_of(call(&c, f, &[n(a)]));
    assert_eq!(got("f", 1.), "in4in44[48]24");
    assert_eq!(got("f", -1.), "out000");
    assert_eq!(got("f", -20.), "-2[-2-4]-1");
    assert_eq!(got("rows-of", 0.), "1 5 [12]2");
    assert_eq!(got("rows-of", 1.), "3 9 [36]4");
}

fn text_of(v: Value) -> String {
    match v {
        Value::String(s) => s.to_string(),
        other => panic!("{other:?}"),
    }
}

/// The log of what ran, in order.
#[test]
fn smooth_the_order_is_the_same() {
    let c = scene(
        "export component S inherits Window {
            callback log(string);
            in-out property <int> k: 1;
            in-out property <int> twice: k * 2;
            property <int> seen-k: k;
            property <int> seen-twice: twice;
            changed k => { root.log(\"k\" + k + \",\" + twice); }
            changed seen-twice => { root.log(\"t\" + seen-twice + \",\" + seen-k); }
            changed twice => { root.log(\"w\" + twice); }
            public function go() { root.log(\"go\"); k = 5; root.log(\"mid\" + twice); k = 6; root.log(\"end\" + twice); }
            TouchArea {
                x: 0px; y: 0px; width: 50px; height: 50px;
                pointer-event(e) => {
                    if (e.kind == PointerEventKind.down) { root.log(\"down\"); }
                    if (e.kind == PointerEventKind.up) { root.log(\"up\"); }
                }
                clicked => { root.log(\"clicked\"); root.go(); }
                changed pressed => { root.log(self.pressed ? \"pressed\" : \"released\"); }
            }
        }",
    );
    let log: Rc<RefCell<Vec<String>>> = Default::default();
    let l2 = log.clone();
    c.set_callback("log", move |a| {
        let Value::String(s) = &a[0] else { panic!() };
        l2.borrow_mut().push(s.to_string());
        Value::Void
    })
    .unwrap();
    click(&c, 10., 10.);
    headless::advance(16);
    println!("{:?}", log.borrow());
    let got = log.take();
    let place = |w: &str| {
        got.iter()
            .position(|g| g == w)
            .unwrap_or_else(|| panic!("no {w} in {got:?}"))
    };
    assert!(place("down") < place("clicked"), "{got:?}");
    assert!(place("clicked") < place("go"), "{got:?}");
    assert!(place("go") < place("mid10"), "{got:?}");
    assert!(place("mid10") < place("end12"), "{got:?}");
    assert!(got.contains(&"k6,12".to_string()), "{got:?}");
    assert!(got.contains(&"t12,6".to_string()), "{got:?}");
    assert_eq!(
        got.iter().filter(|g| g.starts_with('k')).count(),
        1,
        "{got:?}"
    );
}

// ---------------------------------------------------------------- memory over time

/// A test that measures the whole process runs in a child process of this test program that runs nothing else. True in
/// that child: measure. Otherwise the child is started, must pass, and the answer is false (as in common/mod.rs).
fn alone(name: &str) -> bool {
    const CHILD: &str = "LCO_TEST_ALONE";
    if std::env::var(CHILD).as_deref() == Ok(name) {
        return true;
    }
    let exe = std::env::current_exe().unwrap();
    let out = Command::new(exe)
        .args([name, "--exact", "--nocapture", "--test-threads=1"])
        .env(CHILD, name)
        .output()
        .unwrap();
    let said = [out.stdout, out.stderr].concat();
    let said = String::from_utf8_lossy(&said);
    assert!(
        out.status.success() && said.contains("1 passed"),
        "{name} in a process of its own: {said}"
    );
    print!("{said}");
    false
}

/// Bytes in heap blocks that are in use (every arena and the mapped blocks), in KB.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn heap_kb() -> f64 {
    // SAFETY: mallinfo2 takes no pointers and only reads the allocator's own counters
    let m = unsafe { libc::mallinfo2() };
    (m.uordblks + m.hblkhd) as f64 / 1024.
}

/// A theme of many types and items, another one each time.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn big_source(round: usize) -> String {
    let mut types = String::new();
    let mut props = String::new();
    for t in 0..40 {
        let fields: String = (0..12)
            .map(|f| {
                format!(
                    "f{f}: {},",
                    ["int", "string", "color", "[int]"][(t + f) % 4]
                )
            })
            .collect();
        types += &format!("export struct T{t} {{ {fields} }}\n");
        props += &format!("in-out property <T{t}> p{t};\n");
    }
    format!(
        "{types}
        export component S inherits Window {{
            {props}
            out property <int> round: {round} + p0.f0;
            for i in 5 : Rectangle {{ x: i * 1px; width: {round}px; height: 5px; Text {{ text: i; }} TouchArea {{ }} }}
            Image {{ }} Path {{ }} Flickable {{ }} FocusScope {{ }} TextInput {{ }}
        }}"
    )
}

/// Reload after reload (`lco-theme dev`, the theme picker): what an older theme needed goes with it.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
#[test]
fn smooth_reloads_do_not_pile_up() {
    if !alone("smooth_reloads_do_not_pile_up") {
        return;
    }
    let mut after = vec![];
    for round in 0..80 {
        let c = scene(&big_source(round));
        assert_eq!(num(&c, "round"), round as f64);
        let weak = c.as_weak();
        drop(c);
        assert!(weak.upgrade().is_none());
        after.push(heap_kb());
    }
    let every_tenth: Vec<_> = after.iter().skip(9).step_by(10).collect();
    println!("KB after every tenth reload: {every_tenth:.0?}");
    // the defaults of the struct types of the last themes stay (1000 types at most, then all of them go): it rises and
    // falls, but it does not rise from one time to the next
    let top = |a: &[f64]| a.iter().fold(0f64, |m, v| m.max(*v));
    let (first, second) = (top(&after[..40]), top(&after[40..]));
    assert!(
        second < first + 300. && second < 8000.,
        "{first:.0} KB, then {second:.0} KB"
    );
}

/// Threads that compile and show a theme (the check of a theme that runs in this process) leave nothing behind.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
#[test]
fn smooth_threads_give_their_memory_back() {
    if !alone("smooth_threads_give_their_memory_back") {
        return;
    }
    let mut after = vec![];
    for round in 0..60 {
        std::thread::spawn(move || {
            let c = scene(&big_source(round));
            assert_eq!(num(&c, "round"), round as f64);
        })
        .join()
        .unwrap();
        after.push(heap_kb());
    }
    let every_tenth: Vec<_> = after.iter().skip(9).step_by(10).collect();
    println!("KB after every tenth thread: {every_tenth:.0?}");
    let each = (after[59] - after[9]) / 50.;
    assert!(each < 8., "{each:.1} KB stay of every thread");
}
