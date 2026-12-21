//! How a new entry writes its key: as a field name in a struct, and in a map as a key of the
//! type its siblings' keys are, so that what reads the map as its type reads the new key too.

use ron::value::Number;

use super::document::{KEY_TYPE, NOT_A_FIELD};
use super::lex::{Kind, is_ident, is_raw_ident, lex};
use super::locate::Style;
use super::write::{char_literal, variant};

/// What a map key is under its `Some(…)`s.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Base {
    Str,
    Int,
    Float,
    Bool,
    Char,
    /// A unit variant's name.
    Variant,
}

/// The type of a map key: `somes` times `Some(…)` around a key of type `base`.
#[derive(Clone, Copy, PartialEq, Eq)]
struct KeyType {
    somes: usize,
    base: Base,
}

/// What a key is when its siblings do not say: a string.
const STRING: KeyType = KeyType {
    somes: 0,
    base: Base::Str,
};

/// How a table of `style` writes the key `name`, beside the keys written as `siblings`, or the
/// reason it cannot.
///
/// A struct writes a field identifier, raw (`r#name`) when `name` is not a plain one, and
/// refuses a name no field can have. A map whose keys all have one type writes `name` as one
/// more of it, inside as many `Some(…)` as they are, and refuses a name that type cannot hold
/// as itself; a map with no keys, or keys of different types, writes a quoted string.
pub(super) fn key(style: Style, name: &str, siblings: &[&str]) -> Result<String, &'static str> {
    match style {
        Style::Map => map_key(name, siblings).ok_or(KEY_TYPE),
        Style::Struct => field(name).ok_or(NOT_A_FIELD),
    }
}

/// `name` as a field identifier.
pub(super) fn field(name: &str) -> Option<String> {
    if is_ident(name) {
        Some(name.to_string())
    } else if is_raw_ident(name) {
        Some(format!("r#{name}"))
    } else {
        None
    }
}

/// `name` as a key of a map whose keys are written as `siblings`.
pub(super) fn map_key(name: &str, siblings: &[&str]) -> Option<String> {
    let mut types = siblings.iter().map(|sibling| key_type(sibling));
    let shared = match types.next() {
        Some(Some(first)) if types.all(|other| other == Some(first)) => first,
        _ => STRING,
    };
    let base = base_key(shared.base, name)?;

    Some((0..shared.somes).fold(base, |inner, _| format!("Some({inner})")))
}

/// The type of the key written as `text`, or `None` when it is not one the editor writes.
fn key_type(text: &str) -> Option<KeyType> {
    type_of(ron::from_str(text).ok()?, text)
}

/// The type of `value`, a key read from `text`.
fn type_of(value: ron::Value, text: &str) -> Option<KeyType> {
    let base = match value {
        ron::Value::Option(Some(inner)) => {
            let inner = type_of(*inner, text)?;

            return Some(KeyType {
                somes: inner.somes + 1,
                ..inner
            });
        }
        ron::Value::String(_) => Base::Str,
        ron::Value::Bool(_) => Base::Bool,
        ron::Value::Char(_) => Base::Char,
        ron::Value::Number(Number::F32(_) | Number::F64(_)) => Base::Float,
        ron::Value::Number(_) => Base::Int,
        ron::Value::Unit if names(text) => Base::Variant,
        _ => return None,
    };

    Some(KeyType { somes: 0, base })
}

/// Whether `text`, a key `ron` reads as a unit, names it: a unit variant rather than `()`.
fn names(text: &str) -> bool {
    lex(text).is_ok_and(|tokens| {
        tokens
            .iter()
            .any(|token| token.kind == Kind::Ident && text.get(token.span()) != Some("Some"))
    })
}

/// `name` written as a key of type `base`, when it reads back as `name`.
fn base_key(base: Base, name: &str) -> Option<String> {
    match base {
        Base::Str => ron::to_string(name).ok(),
        Base::Int => int_key(name),
        Base::Float => {
            let float: f64 = name.parse().ok()?;

            (float.to_string() == name)
                .then(|| ron::to_string(&float).ok())
                .flatten()
        }
        Base::Bool => matches!(name, "true" | "false").then(|| name.to_string()),
        Base::Char => char_literal(name),
        Base::Variant => variant(name),
    }
}

/// `name` as an integer key, when it is an integer `ron` reads in its own text.
fn int_key(name: &str) -> Option<String> {
    let text = match name.parse::<i64>() {
        Ok(int) => int.to_string(),
        Err(_) => name.parse::<u64>().ok()?.to_string(),
    };

    (text == name).then_some(text)
}
