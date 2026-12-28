//! Conversion of Rust values to interpreter `Value`s, and the small struct builder the
//! mirrors use. Field names are the Slint names (kebab-case); the interpreter normalises them.

use slint::{Brush, Color, Image, Model, ModelRc, SharedString, VecModel};
use slint_interpreter::{Struct, Value};

/// Slint type of a field (scalar kind, element type of a list, name of a struct), used by the contract test that compares the mirrors with
/// `themes/lco/api.slint`.
#[cfg(any(test, feature = "test-support"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `string`
    String,
    /// `int`
    Int,
    /// `float`
    Float,
    /// `bool`
    Bool,
    /// `color`
    Color,
    /// `image`
    Image,
    /// `[T]`, with the element type
    List(&'static Kind),
    /// a named struct, with its Slint name
    Struct(&'static str),
}

/// A Rust value that has a Slint counterpart.
pub trait ToValue {
    /// The coarse Slint type.
    #[cfg(any(test, feature = "test-support"))]
    const KIND: Kind;
    /// Build the interpreter value.
    fn to_value(&self) -> Value;
}

impl ToValue for String {
    #[cfg(any(test, feature = "test-support"))]
    const KIND: Kind = Kind::String;
    fn to_value(&self) -> Value {
        Value::String(SharedString::from(self.as_str()))
    }
}
impl ToValue for i32 {
    #[cfg(any(test, feature = "test-support"))]
    const KIND: Kind = Kind::Int;
    fn to_value(&self) -> Value {
        Value::Number(f64::from(*self))
    }
}
impl ToValue for f32 {
    #[cfg(any(test, feature = "test-support"))]
    const KIND: Kind = Kind::Float;
    fn to_value(&self) -> Value {
        Value::Number(f64::from(*self))
    }
}
/// A float kept at full width (E3-5b.2b part 3: Live sends `Themes.motion-scale` and the `Tokens` numbers as `f64`).
impl ToValue for f64 {
    #[cfg(any(test, feature = "test-support"))]
    const KIND: Kind = Kind::Float;
    fn to_value(&self) -> Value {
        Value::Number(*self)
    }
}
impl ToValue for bool {
    #[cfg(any(test, feature = "test-support"))]
    const KIND: Kind = Kind::Bool;
    fn to_value(&self) -> Value {
        Value::Bool(*self)
    }
}
impl ToValue for Color {
    #[cfg(any(test, feature = "test-support"))]
    const KIND: Kind = Kind::Color;
    fn to_value(&self) -> Value {
        Value::Brush(Brush::SolidColor(*self))
    }
}
impl ToValue for Image {
    #[cfg(any(test, feature = "test-support"))]
    const KIND: Kind = Kind::Image;
    fn to_value(&self) -> Value {
        Value::Image(self.clone())
    }
}
impl<T: ToValue> ToValue for Vec<T> {
    #[cfg(any(test, feature = "test-support"))]
    const KIND: Kind = Kind::List(&T::KIND);
    fn to_value(&self) -> Value {
        Value::Model(ModelRc::new(VecModel::from(
            self.iter().map(ToValue::to_value).collect::<Vec<_>>(),
        )))
    }
}

/// Build a struct value from `(slint-name, value)` pairs.
pub fn make_struct(fields: Vec<(&'static str, Value)>) -> Value {
    Value::Struct(Struct::from_iter(
        fields.into_iter().map(|(k, v)| (k.to_string(), v)),
    ))
}

/// Read a callback argument.
pub trait FromArg: Sized {
    /// The Slint type name of the callback argument.
    #[cfg(any(test, feature = "test-support"))]
    const SLINT: &'static str;
    /// `None` when the value has another type.
    fn from_arg(v: &Value) -> Option<Self>;
}
impl FromArg for String {
    #[cfg(any(test, feature = "test-support"))]
    const SLINT: &'static str = "string";
    fn from_arg(v: &Value) -> Option<Self> {
        match v {
            Value::String(s) => Some(s.to_string()),
            _ => None,
        }
    }
}
impl FromArg for i32 {
    #[cfg(any(test, feature = "test-support"))]
    const SLINT: &'static str = "int";
    fn from_arg(v: &Value) -> Option<Self> {
        match v {
            Value::Number(n) if n.is_finite() => Some(n.round() as i32),
            _ => None,
        }
    }
}
impl FromArg for f32 {
    #[cfg(any(test, feature = "test-support"))]
    const SLINT: &'static str = "float";
    fn from_arg(v: &Value) -> Option<Self> {
        match v {
            Value::Number(n) if n.is_finite() => Some(*n as f32),
            _ => None,
        }
    }
}
impl FromArg for bool {
    #[cfg(any(test, feature = "test-support"))]
    const SLINT: &'static str = "bool";
    fn from_arg(v: &Value) -> Option<Self> {
        match v {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }
}

/// Parse `#rrggbb` or `#rrggbbaa` (a manifest or extension colour). `None` when malformed.
pub fn parse_hex_color(s: &str) -> Option<Color> {
    let h = s.strip_prefix('#')?;
    if !h.is_ascii() || !(h.len() == 6 || h.len() == 8) {
        return None;
    }
    let b = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    let a = if h.len() == 8 { b(6)? } else { 255 };
    Some(Color::from_argb_u8(a, b(0)?, b(2)?, b(4)?))
}

/// Deep equality of two values. `Value`'s own `==` treats two models as different unless they
/// are the same object, so a struct holding a list never compared equal and every push redrew.
pub fn same_value(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Model(x), Value::Model(y)) => {
            x.row_count() == y.row_count()
                && (0..x.row_count()).all(|i| match (x.row_data(i), y.row_data(i)) {
                    (Some(p), Some(q)) => same_value(&p, &q),
                    (None, None) => true,
                    _ => false,
                })
        }
        (Value::Struct(x), Value::Struct(y)) => {
            x.iter().count() == y.iter().count()
                && x.iter()
                    .all(|(k, v)| y.get_field(k).is_some_and(|w| same_value(v, w)))
        }
        _ => a == b,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_colours() {
        assert_eq!(
            parse_hex_color("#ff0080"),
            Some(Color::from_rgb_u8(255, 0, 128))
        );
        assert_eq!(
            parse_hex_color("#ff008080"),
            Some(Color::from_argb_u8(128, 255, 0, 128))
        );
        assert_eq!(parse_hex_color("ff0080"), None);
        assert_eq!(parse_hex_color("#ff00"), None);
        assert_eq!(parse_hex_color("#gg0080"), None);
        assert_eq!(parse_hex_color("#ééé"), None);
    }

    #[test]
    fn args_round() {
        assert_eq!(i32::from_arg(&Value::Number(3.0)), Some(3));
        assert_eq!(i32::from_arg(&Value::Number(f64::NAN)), None);
        assert_eq!(String::from_arg(&Value::Bool(true)), None);
        assert_eq!(bool::from_arg(&Value::Bool(true)), Some(true));
    }
}
