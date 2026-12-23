//! Reading a YAML text as the format's reader does, keeping what a [`Value`] drops: the type of
//! every key, repeated keys, and tags. An edit finds its entry in this tree, and is checked
//! against it.

use std::fmt;

use serde::de::{Deserialize, Deserializer, EnumAccess, MapAccess, SeqAccess};
use serde::de::{VariantAccess, Visitor};

use crate::Yaml;
use crate::edit::Value;
use crate::edit::value::same_float;

/// A node of a YAML document, with every alias replaced by what it reads.
#[derive(Clone, Debug)]
pub(super) enum Read {
    /// A null, a boolean, a number or a string.
    Scalar(Value),
    /// A sequence.
    Seq(Vec<Read>),
    /// A mapping: every entry in its order, a repeated key's too.
    Map(Vec<(Read, Read)>),
    /// A node with a tag that is not one of YAML's own.
    Tagged(String, Box<Read>),
}

impl Read {
    /// `text` as the format's reader reads it.
    pub(super) fn parse(text: &str) -> Result<Self, serde_yaml_ng::Error> {
        Yaml::read(text.as_bytes())
    }

    /// The node as a key path segment, or `None` when no segment names it: the text that
    /// [`Value`] reads the key as.
    pub(super) fn segment(&self) -> Option<String> {
        match self {
            Self::Scalar(Value::Bool(boolean)) => Some(boolean.to_string()),
            Self::Scalar(Value::Int(int)) => Some(int.to_string()),
            Self::Scalar(Value::Float(float)) => Some(float.to_string()),
            Self::Scalar(Value::Str(text)) => Some(text.clone()),
            _ => None,
        }
    }

    /// The entries of the mapping that `at` leads to, an entry's index for each mapping on the
    /// way, or `None` when it leads to no mapping.
    pub(super) fn entries_at(&mut self, at: &[usize]) -> Option<&mut Vec<(Self, Self)>> {
        match (self, at.split_first()) {
            (Self::Map(entries), None) => Some(entries),
            (Self::Map(entries), Some((index, rest))) => {
                entries.get_mut(*index)?.1.entries_at(rest)
            }
            _ => None,
        }
    }

    /// Whether the two nodes are the same: floats by their bits, and mappings with their entries
    /// in the same order.
    pub(super) fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Scalar(Value::Float(left)), Self::Scalar(Value::Float(right))) => {
                same_float(*left, *right)
            }
            (Self::Scalar(left), Self::Scalar(right)) => left == right,
            (Self::Seq(left), Self::Seq(right)) => {
                left.len() == right.len() && left.iter().zip(right).all(|(l, r)| l.same(r))
            }
            (Self::Map(left), Self::Map(right)) => {
                left.len() == right.len()
                    && left
                        .iter()
                        .zip(right)
                        .all(|((lk, lv), (rk, rv))| lk.same(rk) && lv.same(rv))
            }
            (Self::Tagged(left, inner), Self::Tagged(right, other)) => {
                left == right && inner.same(other)
            }
            _ => false,
        }
    }
}

impl From<&Value> for Read {
    fn from(value: &Value) -> Self {
        match value {
            Value::Seq(items) => Self::Seq(items.iter().map(Self::from).collect()),
            Value::Map(entries) => Self::Map(
                entries
                    .iter()
                    .map(|(key, item)| (Self::from(key.as_str()), Self::from(item)))
                    .collect(),
            ),
            scalar => Self::Scalar(scalar.clone()),
        }
    }
}

impl From<&str> for Read {
    fn from(text: &str) -> Self {
        Self::Scalar(Value::Str(text.to_string()))
    }
}

impl<'de> Deserialize<'de> for Read {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(ReadVisitor)
    }
}

/// The visitor that reads any YAML node into a [`Read`].
struct ReadVisitor;

impl<'de> Visitor<'de> for ReadVisitor {
    type Value = Read;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a YAML node")
    }

    fn visit_bool<E>(self, value: bool) -> Result<Read, E> {
        Ok(Read::Scalar(Value::Bool(value)))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Read, E> {
        Ok(Read::Scalar(Value::Int(i128::from(value))))
    }

    fn visit_i128<E>(self, value: i128) -> Result<Read, E> {
        Ok(Read::Scalar(Value::Int(value)))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Read, E> {
        Ok(Read::Scalar(Value::Int(i128::from(value))))
    }

    fn visit_u128<E>(self, value: u128) -> Result<Read, E> {
        Ok(Read::Scalar(match i128::try_from(value) {
            Ok(int) => Value::Int(int),
            Err(_) => Value::Str(value.to_string()),
        }))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Read, E> {
        Ok(Read::Scalar(Value::Float(value)))
    }

    fn visit_str<E>(self, value: &str) -> Result<Read, E> {
        Ok(Read::from(value))
    }

    fn visit_unit<E>(self) -> Result<Read, E> {
        Ok(Read::Scalar(Value::Null))
    }

    fn visit_none<E>(self) -> Result<Read, E> {
        Ok(Read::Scalar(Value::Null))
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Read, D::Error> {
        Read::deserialize(deserializer)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Read, A::Error> {
        let mut items = Vec::new();

        while let Some(item) = seq.next_element()? {
            items.push(item);
        }

        Ok(Read::Seq(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Read, A::Error> {
        let mut entries = Vec::new();

        while let Some(entry) = map.next_entry()? {
            entries.push(entry);
        }

        Ok(Read::Map(entries))
    }

    fn visit_enum<A: EnumAccess<'de>>(self, data: A) -> Result<Read, A::Error> {
        let (tag, content) = data.variant::<String>()?;

        Ok(Read::Tagged(tag, Box::new(content.newtype_variant()?)))
    }
}
