//! The `Deserialize` impl of [`Value`]: the visitors that read any self-describing value.

use std::fmt;

use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};

use super::{Value, insert};

/// The reason for a map with two different keys, such as `1` and `"1"`, that are the same text:
/// one of their entries would be lost.
pub(crate) const KEYS_COLLIDE: &str = "two different keys of a map read as the same string";

impl<'de> Deserialize<'de> for Value {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(ValueVisitor)
    }
}

/// The visitor that reads any self-describing value into a [`Value`]: bytes as a sequence of
/// integers, and `Some(x)` as `x`.
struct ValueVisitor;

impl<'de> Visitor<'de> for ValueVisitor {
    type Value = Value;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a self-describing value")
    }

    fn visit_bool<E>(self, value: bool) -> Result<Value, E> {
        Ok(Value::Bool(value))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Value, E> {
        Ok(Value::Int(i128::from(value)))
    }

    fn visit_i128<E>(self, value: i128) -> Result<Value, E> {
        Ok(Value::Int(value))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Value, E> {
        Ok(Value::Int(i128::from(value)))
    }

    fn visit_u128<E: de::Error>(self, value: u128) -> Result<Value, E> {
        i128::try_from(value)
            .map(Value::Int)
            .map_err(|_| E::custom("an integer does not fit in an i128"))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Value, E> {
        Ok(Value::Float(value))
    }

    fn visit_char<E>(self, value: char) -> Result<Value, E> {
        Ok(Value::Str(value.to_string()))
    }

    fn visit_str<E>(self, value: &str) -> Result<Value, E> {
        Ok(Value::Str(value.to_string()))
    }

    fn visit_string<E>(self, value: String) -> Result<Value, E> {
        Ok(Value::Str(value))
    }

    fn visit_bytes<E>(self, value: &[u8]) -> Result<Value, E> {
        let items = value.iter().map(|byte| Value::Int(i128::from(*byte)));

        Ok(Value::Seq(items.collect()))
    }

    fn visit_unit<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_none<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        Value::deserialize(deserializer)
    }

    fn visit_newtype_struct<D: Deserializer<'de>>(
        self,
        deserializer: D,
    ) -> Result<Value, D::Error> {
        Value::deserialize(deserializer)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut items = Vec::with_capacity(seq.size_hint().unwrap_or(0).min(4096));

        while let Some(item) = seq.next_element()? {
            items.push(item);
        }

        Ok(Value::Seq(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut entries: Vec<(String, Value)> =
            Vec::with_capacity(map.size_hint().unwrap_or(0).min(4096));
        let mut sources = Vec::with_capacity(entries.capacity());

        while let Some((Key { text, source }, item)) = map.next_entry()? {
            match insert(&mut entries, text, item) {
                Some(index) if sources[index] != source => {
                    return Err(de::Error::custom(KEYS_COLLIDE));
                }
                Some(_) => {}
                None => sources.push(source),
            }
        }

        Ok(Value::Map(entries))
    }
}

/// A map key: a string, or a scalar in its natural text (RON and YAML allow non-string keys),
/// seen through `Some(…)`.
struct Key {
    text: String,
    source: KeySource,
}

/// What a key was before it became text. Two keys with the same text are the same key only when
/// they have the same source.
#[derive(Clone, Copy, PartialEq, Eq)]
struct KeySource {
    kind: KeyKind,
    /// How many `Some(…)` the key was inside.
    somes: usize,
}

/// The type of a key, or of what is inside its `Some(…)`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum KeyKind {
    /// A boolean.
    Bool,
    /// An integer.
    Int,
    /// A float.
    Float,
    /// A character.
    Char,
    /// A string.
    Str,
}

impl Key {
    /// The key of `kind` that reads as `text`, outside any `Some(…)`.
    fn new(kind: KeyKind, text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            source: KeySource { kind, somes: 0 },
        }
    }
}

impl<'de> Deserialize<'de> for Key {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(KeyVisitor)
    }
}

/// The visitor that reads a map key into a [`Key`].
struct KeyVisitor;

impl<'de> Visitor<'de> for KeyVisitor {
    type Value = Key;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a string or scalar map key")
    }

    fn visit_bool<E>(self, value: bool) -> Result<Key, E> {
        Ok(Key::new(KeyKind::Bool, value.to_string()))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Key, E> {
        Ok(Key::new(KeyKind::Int, value.to_string()))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Key, E> {
        Ok(Key::new(KeyKind::Int, value.to_string()))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Key, E> {
        Ok(Key::new(KeyKind::Float, value.to_string()))
    }

    fn visit_char<E>(self, value: char) -> Result<Key, E> {
        Ok(Key::new(KeyKind::Char, value.to_string()))
    }

    fn visit_str<E>(self, value: &str) -> Result<Key, E> {
        Ok(Key::new(KeyKind::Str, value))
    }

    fn visit_string<E>(self, value: String) -> Result<Key, E> {
        Ok(Key::new(KeyKind::Str, value))
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Key, D::Error> {
        let mut key = Key::deserialize(deserializer)?;

        key.source.somes += 1;

        Ok(key)
    }
}
