//! How a new entry writes its key: as a field name in a struct, and in a map as a key of the
//! type its siblings' keys are, so that what reads the map as its type reads the new key too.

use ron::value::Number;

use super::lex::{is_ident_continue, is_ident_start, is_raw_ident_char};
use super::locate::Style;
use super::write::char_literal;

/// A type of map key other than a string.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scalar {
    Int,
    Float,
    Bool,
    Char,
}

/// How a table of `style` writes the key `name`, beside the keys written as `siblings`.
///
/// A struct writes a field identifier, raw (`r#name`) when `name` is not a plain one, and `None`
/// for a name no field can have. A map whose keys are all integers, floats, booleans or
/// characters writes `name` as one more of them when it reads back as `name`, and writes a
/// quoted string otherwise.
pub(super) fn key(style: Style, name: &str, siblings: &[&str]) -> Option<String> {
    match style {
        Style::Map => map_key(name, siblings),
        Style::Struct => field(name),
    }
}

/// `name` as a field identifier.
fn field(name: &str) -> Option<String> {
    let plain =
        name.chars().next().is_some_and(is_ident_start) && name.chars().all(is_ident_continue);

    if plain {
        Some(name.to_string())
    } else if !name.is_empty() && name.chars().all(is_raw_ident_char) {
        Some(format!("r#{name}"))
    } else {
        None
    }
}

/// `name` as a key of a map whose keys are written as `siblings`.
fn map_key(name: &str, siblings: &[&str]) -> Option<String> {
    let mut scalars = siblings.iter().map(|sibling| scalar(sibling));
    let shared = match scalars.next() {
        Some(Some(first)) if scalars.all(|other| other == Some(first)) => Some(first),
        _ => None,
    };

    shared
        .and_then(|scalar| scalar_key(scalar, name))
        .or_else(|| ron::to_string(name).ok())
}

/// The type of the key written as `text`, when it is not a string.
fn scalar(text: &str) -> Option<Scalar> {
    match ron::from_str::<ron::Value>(text).ok()? {
        ron::Value::Bool(_) => Some(Scalar::Bool),
        ron::Value::Char(_) => Some(Scalar::Char),
        ron::Value::Number(Number::F32(_) | Number::F64(_)) => Some(Scalar::Float),
        ron::Value::Number(_) => Some(Scalar::Int),
        _ => None,
    }
}

/// `name` written as a key of type `scalar`, when it reads back as `name`.
fn scalar_key(scalar: Scalar, name: &str) -> Option<String> {
    match scalar {
        Scalar::Int => int_key(name),
        Scalar::Float => {
            let float: f64 = name.parse().ok()?;

            (float.to_string() == name)
                .then(|| ron::to_string(&float).ok())
                .flatten()
        }
        Scalar::Bool => matches!(name, "true" | "false").then(|| name.to_string()),
        Scalar::Char => char_literal(name),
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
