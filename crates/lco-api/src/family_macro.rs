//! The `family!` macro (End 3, E3-5b.1; moved here in E3-5b.2b so `page_family` and `shell_family` share it).
//!
//! Per global it makes the `*Part` enum (one variant per member Live puts), `apply`, `member`, the member list, `push_*_part`
//! (ONE send) and `push_*` (every member). The send kinds: `set`, `list` (patched in place), `fresh` (a NEW model when the
//! rows change, for a list the theme copies or watches with `changed`), `keyed` (patched by the rows' `id`), `games`, `sections`
//! and `owned` (an `in-out`
//! member: the theme writes it too, so every put lands). The module is declared with `#[macro_use]` before the modules that
//! use the macros; the macros need `ApiHost` in scope where they are used.

/// One send of a part: how the host takes the value.
macro_rules! send {
    (set, $h:expr, $g:expr, $m:expr, $v:expr) => {
        $h.set($g, $m, $v)
    };
    (list, $h:expr, $g:expr, $m:expr, $v:expr) => {
        $h.set_list($g, $m, $v)
    };
    // a list the theme copies or watches with `changed`: changed rows are a NEW model, as Live puts it (E3-5b.2b)
    (fresh, $h:expr, $g:expr, $m:expr, $v:expr) => {
        $h.set_list_fresh($g, $m, $v)
    };
    // rows matched by their `id`: one that changed is written where it stands, one that came or went is one insert or remove
    (keyed, $h:expr, $g:expr, $m:expr, $v:expr) => {
        $h.set_keyed_list($g, $m, $v, |r| r.id.clone())
    };
    (games, $h:expr, $g:expr, $m:expr, $v:expr) => {
        $h.set_games($g, $m, $v)
    };
    (sections, $h:expr, $g:expr, $m:expr, $v:expr) => {
        $h.set_sections($g, $m, $v)
    };
    // an `in-out` member: the theme writes it too, so every put lands (nothing is kept to compare with)
    (owned, $h:expr, $g:expr, $m:expr, $v:expr) => {
        $h.set_theme_owned($g, $m, $v)
    };
}

macro_rules! family {
    ($State:ty, $Part:ident, $push_part:ident, $push:ident, $Members:ident, $G:literal;
     $( $V:ident($T:ty) $kind:ident $f:ident $name:literal ),+ $(,)?) => {
        #[doc = concat!("One member of `", $G, "` (E3-5b.1).")]
        #[derive(Clone)]
        pub enum $Part { $( #[doc = concat!("`", $G, ".", $name, "`")] $V($T) ),+ }

        #[doc = concat!("The members of `", $G, "` Live puts, in the order of the parts.")]
        pub const $Members: &[&str] = &[ $( $name ),+ ];

        impl $Part {
            /// The part into the state it belongs to.
            pub fn apply(&self, s: &mut $State) {
                match self { $( $Part::$V(x) => s.$f = x.clone() ),+ }
            }
            /// The member's name in `api.slint`.
            pub fn member(&self) -> &'static str {
                match self { $( $Part::$V(_) => $name ),+ }
            }
            /// How the host takes a member (`set`, `list`, `fresh`, ...), by its name in `api.slint`.
            pub fn kind_of(member: &str) -> Option<&'static str> {
                match member { $( $name => Some(stringify!($kind)), )+ _ => None }
            }
        }

        #[doc = concat!("ONE member of `", $G, "`: one send.")]
        pub fn $push_part(h: &mut ApiHost, p: &$Part) {
            match p { $( $Part::$V(x) => send!($kind, h, $G, $name, x) ),+ }
        }

        #[doc = concat!("Every member of `", $G, "` that Live puts, from the state.")]
        pub fn $push(h: &mut ApiHost, s: &$State) {
            $( send!($kind, h, $G, $name, &s.$f); )+
        }
    };
}
