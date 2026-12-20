//! The value tree `Json5` decodes through.
//!
//! `json5` reads the text once into a [`Value`], whose own `Deserialize` never swallows an
//! error, and the target type is then read out of the tree. A `Deserialize` impl of the target
//! that ignores an error therefore cannot make `json5` walk the inside of a string as
//! structure, and reading the target recurses no deeper than the tree, which the depth guard
//! bounds.

mod de;
#[cfg(test)]
mod tests;

use std::fmt;

use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};

/// A parsed JSON5 value. Integers past the `i64` and `u64` ranges are floats, as `json5` reads
/// them, and map entries keep their document order.
#[derive(Debug, PartialEq)]
pub(super) enum Value {
    /// `null`.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// A negative integer.
    I64(i64),
    /// A non-negative integer.
    U64(u64),
    /// A float, `NaN` and `Infinity` included.
    F64(f64),
    /// A string.
    String(String),
    /// An array.
    Seq(Vec<Value>),
    /// An object, its entries in document order.
    Map(Vec<(String, Value)>),
}

impl Value {
    /// Parses `text`, whose nesting the depth guard has already bounded.
    pub(super) fn parse(text: &str) -> Result<Self, json5::Error> {
        json5::from_str(text)
    }
}

impl<'de> Deserialize<'de> for Value {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(ValueVisitor)
    }
}

/// Builds a [`Value`] from whatever the parser reports, passing every error on.
struct ValueVisitor;

impl<'de> Visitor<'de> for ValueVisitor {
    type Value = Value;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON5 value")
    }

    fn visit_unit<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_bool<E>(self, value: bool) -> Result<Value, E> {
        Ok(Value::Bool(value))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Value, E> {
        Ok(Value::I64(value))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Value, E> {
        Ok(Value::U64(value))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Value, E> {
        Ok(Value::F64(value))
    }

    fn visit_str<E>(self, value: &str) -> Result<Value, E> {
        Ok(Value::String(value.to_owned()))
    }

    fn visit_string<E>(self, value: String) -> Result<Value, E> {
        Ok(Value::String(value))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut items = Vec::new();

        while let Some(item) = seq.next_element()? {
            items.push(item);
        }

        Ok(Value::Seq(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut entries = Vec::new();

        while let Some(entry) = map.next_entry()? {
            entries.push(entry);
        }

        Ok(Value::Map(entries))
    }
}

/// The error of reading the target type out of a [`Value`]. Its message is serde's, and it is
/// kept only as the source of a data error.
#[derive(Debug)]
pub(super) struct DataError(String);

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DataError {}

impl serde::de::Error for DataError {
    fn custom<T: fmt::Display>(message: T) -> Self {
        Self(message.to_string())
    }
}
