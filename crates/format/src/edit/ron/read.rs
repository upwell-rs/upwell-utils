//! Reading a RON document as a [`Value`]: the tree an edit is checked against, and the text of a
//! map key as `ron` reads it.

use std::fmt;

use ron::error::SpannedError;
use serde::Deserialize;
use serde::de::{self, Deserializer, MapAccess, SeqAccess, Visitor};

use crate::edit::Value;

/// The document in `text` as a tree. A map key is its text, a struct is a map, `Some(x)` is
/// `x`, and a repeated key keeps its first position and its last value.
pub(super) fn read(text: &str) -> Result<Value, SpannedError> {
    ron::from_str::<Read>(text).map(|read| read.0)
}

/// The text of the key `key` of a RON map, written as RON writes a key, or `None` when it is
/// not a scalar.
pub(super) fn key_text(key: &str) -> Option<String> {
    match read(&format!("{{{key}: ()}}")).ok()? {
        Value::Map(mut entries) if entries.len() == 1 => Some(entries.remove(0).0),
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
fn find<'d>(document: &'d Value, path: &[&str]) -> Option<&'d Value> {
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
fn same(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Float(left), Value::Float(right)) => {
            left.to_bits() == right.to_bits() || (left.is_nan() && right.is_nan())
        }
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

/// A [`Value`] read from any RON, as `ron` describes it.
struct Read(Value);

impl<'de> Deserialize<'de> for Read {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(Reader)
    }
}

/// The visitor that builds a [`Read`].
struct Reader;

impl<'de> Visitor<'de> for Reader {
    type Value = Read;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a RON value")
    }

    fn visit_bool<E: de::Error>(self, value: bool) -> Result<Read, E> {
        Ok(Read(Value::Bool(value)))
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Read, E> {
        Ok(Read(Value::Int(i128::from(value))))
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<Read, E> {
        Ok(Read(Value::Int(i128::from(value))))
    }

    fn visit_i128<E: de::Error>(self, value: i128) -> Result<Read, E> {
        Ok(Read(Value::Int(value)))
    }

    fn visit_u128<E: de::Error>(self, value: u128) -> Result<Read, E> {
        i128::try_from(value)
            .map(|int| Read(Value::Int(int)))
            .map_err(|_| E::custom("an integer outside i128"))
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<Read, E> {
        Ok(Read(Value::Float(value)))
    }

    fn visit_char<E: de::Error>(self, value: char) -> Result<Read, E> {
        Ok(Read(Value::Str(value.to_string())))
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<Read, E> {
        Ok(Read(Value::Str(value.to_string())))
    }

    fn visit_bytes<E: de::Error>(self, value: &[u8]) -> Result<Read, E> {
        let items = value.iter().map(|b| Value::Int(i128::from(*b))).collect();

        Ok(Read(Value::Seq(items)))
    }

    fn visit_none<E: de::Error>(self) -> Result<Read, E> {
        Ok(Read(Value::Null))
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Read, D::Error> {
        Read::deserialize(deserializer)
    }

    fn visit_unit<E: de::Error>(self) -> Result<Read, E> {
        Ok(Read(Value::Null))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Read, A::Error> {
        let mut items = Vec::new();

        while let Some(Read(item)) = seq.next_element()? {
            items.push(item);
        }

        Ok(Read(Value::Seq(items)))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Read, A::Error> {
        let mut entries: Vec<(String, Value)> = Vec::new();

        while let Some((Read(key), Read(item))) = map.next_entry()? {
            let key = scalar_text(&key).ok_or_else(|| de::Error::custom("a map key"))?;

            crate::edit::value::insert(&mut entries, key, item);
        }

        Ok(Read(Value::Map(entries)))
    }
}

/// The text of a scalar map key.
fn scalar_text(key: &Value) -> Option<String> {
    match key {
        Value::Str(text) => Some(text.clone()),
        Value::Int(int) => Some(int.to_string()),
        Value::Float(float) => Some(float.to_string()),
        Value::Bool(boolean) => Some(boolean.to_string()),
        _ => None,
    }
}
