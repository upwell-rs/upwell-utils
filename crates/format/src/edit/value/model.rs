//! The [`Value`] type and its `Serialize` impl.

use serde::ser::{Serialize, SerializeMap, SerializeSeq, Serializer};

/// A self-describing value an edit writes: what any `Serialize` value becomes through
/// [`to_value`](super::to_value).
///
/// It serializes as the matching serde data type (an integer as the narrowest of `i64`, `u64`
/// and `i128` that holds it) and deserializes from any self-describing format. A map keeps its
/// keys in order; a repeated key keeps its first position and its last value. A key that is not a
/// string (RON, YAML and CBOR have them) is read as its text, and reading fails when that makes
/// two different keys of a map the same, such as `1` and `"1"`.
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
/// position and takes the last value. The position of a repeated key, or `None` for a new one.
pub(crate) fn insert(
    entries: &mut Vec<(String, Value)>,
    key: String,
    value: Value,
) -> Option<usize> {
    let held = entries.iter().position(|(existing, _)| *existing == key);

    match held {
        Some(index) => entries[index].1 = value,
        None => entries.push((key, value)),
    }

    held
}

impl Serialize for Value {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Nulls {
            value: self,
            null: NullAs::Unit,
        }
        .serialize(serializer)
    }
}

#[cfg(feature = "ron")]
impl Value {
    /// The value serialized as [`Value`] serializes, but with every null as `None` rather than a
    /// unit.
    pub(crate) fn nulls_as_none(&self) -> impl Serialize + '_ {
        Nulls {
            value: self,
            null: NullAs::None,
        }
    }
}

/// How a [`Nulls`] serializes a null.
#[derive(Clone, Copy)]
enum NullAs {
    /// As a unit, `()`.
    Unit,
    /// As `None`.
    #[cfg_attr(
        not(feature = "ron"),
        allow(dead_code, reason = "only the RON editor writes nulls as `None`")
    )]
    None,
}

/// A [`Value`] serialized with every null as `null` says.
struct Nulls<'a> {
    value: &'a Value,
    null: NullAs,
}

impl Nulls<'_> {
    /// `value`, serialized with the same nulls.
    fn with<'v>(&self, value: &'v Value) -> Nulls<'v> {
        Nulls {
            value,
            null: self.null,
        }
    }
}

impl Serialize for Nulls<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.value {
            Value::Null => match self.null {
                NullAs::Unit => serializer.serialize_unit(),
                NullAs::None => serializer.serialize_none(),
            },
            Value::Bool(value) => serializer.serialize_bool(*value),
            Value::Int(value) => serialize_int(*value, serializer),
            Value::Float(value) => serializer.serialize_f64(*value),
            Value::Str(value) => serializer.serialize_str(value),
            Value::Seq(items) => {
                let mut seq = serializer.serialize_seq(Some(items.len()))?;

                for item in items {
                    seq.serialize_element(&self.with(item))?;
                }

                seq.end()
            }
            Value::Map(entries) => {
                let mut map = serializer.serialize_map(Some(entries.len()))?;

                for (key, item) in entries {
                    map.serialize_entry(key, &self.with(item))?;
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
#[cfg(any(feature = "toml", feature = "ron", feature = "yaml"))]
pub(crate) fn same_float(left: f64, right: f64) -> bool {
    left.to_bits() == right.to_bits() || (left.is_nan() && right.is_nan())
}
