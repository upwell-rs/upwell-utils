//! The [`Value`] type and its `Serialize` impl.

use serde::ser::{Serialize, SerializeMap, SerializeSeq, Serializer};

/// A self-describing value an edit writes: what any `Serialize` value becomes through
/// [`to_value`](super::to_value).
///
/// It serializes as the matching serde data type (an integer as the narrowest of `i64`, `u64`
/// and `i128` that holds it) and deserializes from any self-describing format. A map keeps its
/// keys in order; a repeated key keeps its first position and its last value.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Value {
    /// A null, unit or `None`.
    Null,
    /// A boolean.
    Bool(bool),
    /// An integer.
    Int(i128),
    /// A floating-point number.
    Float(f64),
    /// A string.
    Str(String),
    /// A sequence.
    Seq(Vec<Value>),
    /// A map with string keys, in order.
    Map(Vec<(String, Value)>),
}

/// Sets `key` to `value` in `entries`: a new key goes last, and a repeated key keeps its first
/// position and takes the last value.
pub(crate) fn insert(entries: &mut Vec<(String, Value)>, key: String, value: Value) {
    match entries.iter_mut().find(|(existing, _)| *existing == key) {
        Some(entry) => entry.1 = value,
        None => entries.push((key, value)),
    }
}

impl Serialize for Value {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Null => serializer.serialize_unit(),
            Self::Bool(value) => serializer.serialize_bool(*value),
            Self::Int(value) => serialize_int(*value, serializer),
            Self::Float(value) => serializer.serialize_f64(*value),
            Self::Str(value) => serializer.serialize_str(value),
            Self::Seq(items) => {
                let mut seq = serializer.serialize_seq(Some(items.len()))?;

                for item in items {
                    seq.serialize_element(item)?;
                }

                seq.end()
            }
            Self::Map(entries) => {
                let mut map = serializer.serialize_map(Some(entries.len()))?;

                for (key, item) in entries {
                    map.serialize_entry(key, item)?;
                }

                map.end()
            }
        }
    }
}

/// Serializes `value` as the narrowest of `i64`, `u64` and `i128` that holds it, so formats with
/// no 128-bit integers write every integer they can hold.
fn serialize_int<S: Serializer>(value: i128, serializer: S) -> Result<S::Ok, S::Error> {
    if let Ok(value) = i64::try_from(value) {
        serializer.serialize_i64(value)
    } else if let Ok(value) = u64::try_from(value) {
        serializer.serialize_u64(value)
    } else {
        serializer.serialize_i128(value)
    }
}

/// Whether `left` and `right` are the same float: the sign of zero counts, and NaN is equal to
/// NaN.
#[cfg(any(feature = "toml", feature = "ron"))]
pub(crate) fn same_float(left: f64, right: f64) -> bool {
    left.to_bits() == right.to_bits() || (left.is_nan() && right.is_nan())
}
