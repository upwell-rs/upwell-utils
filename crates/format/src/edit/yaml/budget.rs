//! Reading a YAML text into a [`Read`] tree within a [`Budget`]: the format's reader gives each
//! alias as a full copy of what it names, so a small text can read as gigabytes.

use std::cell::Cell;
use std::fmt;

use serde::de::{DeserializeSeed, Deserializer, EnumAccess, Error, MapAccess, SeqAccess};
use serde::de::{VariantAccess, Visitor};

use super::read::Read;
use crate::edit::Value;

/// What any text may read as, whatever its length.
const BASE: usize = 4 << 20;

/// What each byte of a text may read as, on top of [`BASE`].
const PER_BYTE: usize = 32;

/// What a node costs, on top of the bytes of its string or tag.
const NODE: usize = 16;

/// How many digits of a number cost as much as one byte of a string: they are read for every
/// alias, but not kept.
const DIGITS_PER_BYTE: usize = 16;

/// How much of a text's nodes may still be read. A text without an alias has no limit.
pub(super) struct Budget {
    /// What is left, or `None` once a node cost more than that.
    left: Cell<Option<usize>>,
    /// What a number costs: the reader does not say how long it was, so the longest one's.
    number: usize,
}

impl Budget {
    /// The budget for reading `text`.
    pub(super) fn of(text: &str) -> Self {
        let left = if text.contains('*') {
            text.len().saturating_mul(PER_BYTE).saturating_add(BASE)
        } else {
            usize::MAX
        };
        let digits = text
            .split(|c: char| !c.is_ascii_digit())
            .map(str::len)
            .max()
            .unwrap_or_default();

        Self {
            left: Cell::new(Some(left)),
            number: NODE.max(digits / DIGITS_PER_BYTE),
        }
    }

    /// Whether the text had more nodes than the budget allows.
    pub(super) fn is_spent(&self) -> bool {
        self.left.get().is_none()
    }

    /// Takes `cost` off, or fails when less is left.
    fn spend<E: Error>(&self, cost: usize) -> Result<(), E> {
        let left = self.left.get().and_then(|left| left.checked_sub(cost));

        self.left.set(left);

        left.map(|_| ())
            .ok_or_else(|| E::custom("the text reads as too many nodes"))
    }

    /// The number `value`.
    fn number<E: Error>(&self, value: Value) -> Result<Read, E> {
        self.spend(self.number)?;

        Ok(Read::Scalar(value))
    }
}

impl<'de> DeserializeSeed<'de> for &Budget {
    type Value = Read;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Read, D::Error> {
        deserializer.deserialize_any(self)
    }
}

/// The visitor that reads any YAML node into a [`Read`].
impl<'de> Visitor<'de> for &Budget {
    type Value = Read;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a YAML node")
    }

    fn visit_bool<E: Error>(self, value: bool) -> Result<Read, E> {
        self.spend(NODE)?;

        Ok(Read::Scalar(Value::Bool(value)))
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<Read, E> {
        self.number(Value::Int(i128::from(value)))
    }

    fn visit_i128<E: Error>(self, value: i128) -> Result<Read, E> {
        self.number(Value::Int(value))
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Read, E> {
        self.number(Value::Int(i128::from(value)))
    }

    fn visit_u128<E: Error>(self, value: u128) -> Result<Read, E> {
        self.number(match i128::try_from(value) {
            Ok(int) => Value::Int(int),
            Err(_) => Value::Str(value.to_string()),
        })
    }

    fn visit_f64<E: Error>(self, value: f64) -> Result<Read, E> {
        self.number(Value::Float(value))
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Read, E> {
        self.spend(NODE + value.len())?;

        Ok(Read::from(value))
    }

    fn visit_unit<E: Error>(self) -> Result<Read, E> {
        self.spend(NODE)?;

        Ok(Read::Scalar(Value::Null))
    }

    fn visit_none<E: Error>(self) -> Result<Read, E> {
        self.visit_unit()
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Read, D::Error> {
        self.deserialize(deserializer)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Read, A::Error> {
        let mut items = Vec::new();

        self.spend(NODE)?;

        while let Some(item) = seq.next_element_seed(self)? {
            items.push(item);
        }

        Ok(Read::Seq(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Read, A::Error> {
        let mut entries = Vec::new();

        self.spend(NODE)?;

        while let Some(entry) = map.next_entry_seed(self, self)? {
            entries.push(entry);
        }

        Ok(Read::Map(entries))
    }

    fn visit_enum<A: EnumAccess<'de>>(self, data: A) -> Result<Read, A::Error> {
        let (tag, content) = data.variant::<String>()?;

        self.spend(NODE + tag.len())?;

        Ok(Read::Tagged(
            tag,
            Box::new(content.newtype_variant_seed(self)?),
        ))
    }
}
