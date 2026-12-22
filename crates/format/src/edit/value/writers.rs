//! The compound writers of [`to_value`](super::to_value): the sequence and map a serde
//! `Serializer` fills in element by element.

use serde::Serialize;
use serde::ser;

use super::key::KeySerializer;
use super::serializer::ValueSerializer;
use super::{Value, insert};
use crate::edit::check::Fault;

/// The reason for a map value that comes without a key before it.
const NO_KEY: &str = "a map value has no key before it";

/// A sequence being written, wrapped in a one-entry map under `variant` for a tuple variant.
pub(super) struct SeqWriter {
    variant: Option<&'static str>,
    items: Vec<Value>,
}

/// A map being written, wrapped in a one-entry map under `variant` for a struct variant.
pub(super) struct MapWriter {
    variant: Option<&'static str>,
    entries: Vec<(String, Value)>,
    key: Option<String>,
}

/// `value` under `variant`, as an externally tagged enum writes it.
pub(super) fn tagged(variant: Option<&'static str>, value: Value) -> Value {
    match variant {
        Some(variant) => Value::Map(vec![(variant.to_string(), value)]),
        None => value,
    }
}

/// `fault`, reached through `variant` when the value is an enum variant's content.
fn under_variant(variant: Option<&'static str>, fault: Fault) -> Fault {
    match variant {
        Some(variant) => fault.under_key(variant),
        None => fault,
    }
}

impl SeqWriter {
    /// A writer for a sequence of `len` items, the content of `variant` when there is one.
    pub(super) fn new(variant: Option<&'static str>, len: usize) -> Self {
        Self {
            variant,
            items: Vec::with_capacity(len),
        }
    }

    /// Appends `value` as the next item.
    fn push<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Fault> {
        let index = self.items.len();
        let value = value
            .serialize(ValueSerializer)
            .map_err(|fault| under_variant(self.variant, fault.under_index(index)))?;

        self.items.push(value);

        Ok(())
    }

    /// The finished sequence, tagged with its variant.
    fn finish(self) -> Value {
        tagged(self.variant, Value::Seq(self.items))
    }
}

/// Implements a sequence-writing `Serialize*` trait for [`SeqWriter`], whose `$method` appends
/// one item.
macro_rules! seq_writer {
    ($trait:ident, $method:ident) => {
        impl ser::$trait for SeqWriter {
            type Ok = Value;
            type Error = Fault;

            fn $method<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Fault> {
                self.push(value)
            }

            fn end(self) -> Result<Value, Fault> {
                Ok(self.finish())
            }
        }
    };
}

seq_writer!(SerializeSeq, serialize_element);
seq_writer!(SerializeTuple, serialize_element);
seq_writer!(SerializeTupleStruct, serialize_field);
seq_writer!(SerializeTupleVariant, serialize_field);

impl MapWriter {
    /// A writer for a map of `len` entries, the content of `variant` when there is one.
    pub(super) fn new(variant: Option<&'static str>, len: usize) -> Self {
        Self {
            variant,
            entries: Vec::with_capacity(len),
            key: None,
        }
    }

    /// Sets `key` to `value`.
    fn field<T: Serialize + ?Sized>(&mut self, key: String, value: &T) -> Result<(), Fault> {
        let value = value
            .serialize(ValueSerializer)
            .map_err(|fault| under_variant(self.variant, fault.under_key(&key)))?;

        insert(&mut self.entries, key, value);

        Ok(())
    }

    /// The finished map, tagged with its variant.
    fn finish(self) -> Value {
        tagged(self.variant, Value::Map(self.entries))
    }
}

impl ser::SerializeMap for MapWriter {
    type Ok = Value;
    type Error = Fault;

    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), Fault> {
        self.key = Some(key.serialize(KeySerializer)?);

        Ok(())
    }

    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Fault> {
        let key = self.key.take().ok_or(Fault::new(NO_KEY))?;

        self.field(key, value)
    }

    fn end(self) -> Result<Value, Fault> {
        Ok(self.finish())
    }
}

/// Implements a field-writing `Serialize*` trait for [`MapWriter`].
macro_rules! field_writer {
    ($trait:ident) => {
        impl ser::$trait for MapWriter {
            type Ok = Value;
            type Error = Fault;

            fn serialize_field<T: Serialize + ?Sized>(
                &mut self,
                key: &'static str,
                value: &T,
            ) -> Result<(), Fault> {
                self.field(key.to_string(), value)
            }

            fn end(self) -> Result<Value, Fault> {
                Ok(self.finish())
            }
        }
    };
}

field_writer!(SerializeStruct);
field_writer!(SerializeStructVariant);
