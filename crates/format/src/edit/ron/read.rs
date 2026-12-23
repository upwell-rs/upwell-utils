//! Reading a RON document as a [`Value`]: the tree an edit is checked against, and the text of a
//! map key as `ron` reads it.

use ron::error::SpannedError;

use super::names::Named;
use crate::edit::Value;
use crate::edit::value::same_float;

/// The document in `text` as a tree. A map key is its text, or the name of the unit variant it
/// is, a struct is a map, `Some(x)` is `x`, a unit variant elsewhere is a null, and a repeated
/// key keeps its first position and its last value. An error is located in `text`.
pub(super) fn read(text: &str) -> Result<Value, SpannedError> {
    let named = Named::new(text);

    ron::from_str(&named.text).map_err(|error| named.relocate(text, error))
}

/// The text of the key `key` of a RON map, written as RON writes a key, or `None` when it is
/// not a scalar.
pub(super) fn key_text(key: &str) -> Option<String> {
    match read(&format!("{{{key}: ()}}")).ok()? {
        Value::Map(mut entries) if entries.len() == 1 => entries.pop().map(|(key, _)| key),
        _ => None,
    }
}

/// Whether the node at the non-empty `path` of `document` holds `value`.
pub(super) fn holds(document: &Value, path: &[&str], value: &Value) -> bool {
    find(document, path).is_some_and(|found| same(found, value))
}

/// Whether `document` has no node at the non-empty `path`.
pub(super) fn lacks(document: &Value, path: &[&str]) -> bool {
    find(document, path).is_none()
}

/// The node at `path` of `document`, found through maps.
pub(super) fn find<'d>(document: &'d Value, path: &[&str]) -> Option<&'d Value> {
    path.iter()
        .try_fold(document, |current, segment| match current {
            Value::Map(entries) => entries
                .iter()
                .find(|(key, _)| key == segment)
                .map(|(_, item)| item),
            _ => None,
        })
}

/// Whether `left` and `right` are the same value: floats are the same by bits, so the sign of
/// zero counts, and NaN is equal to NaN.
pub(super) fn same(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Float(left), Value::Float(right)) => same_float(*left, *right),
        (Value::Seq(left), Value::Seq(right)) => {
            left.len() == right.len() && left.iter().zip(right).all(|(l, r)| same(l, r))
        }
        (Value::Map(left), Value::Map(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .zip(right)
                    .all(|((lk, lv), (rk, rv))| lk == rk && same(lv, rv))
        }
        _ => left == right,
    }
}
