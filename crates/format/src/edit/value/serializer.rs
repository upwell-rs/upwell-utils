//! [`to_value`]: a serde `Serializer` that writes any `Serialize` value as a [`Value`].

use serde::Serialize;
use serde::ser;

use super::Value;
use super::writers::{MapWriter, SeqWriter, tagged};
use crate::edit::check::Fault;
use crate::{FormatError, FormatId};

/// The id the errors of [`to_value`] report: the value has no format yet.
const VALUE: FormatId = FormatId::new("value");

/// The reason for an integer past `i128`.
const INT_TOO_LARGE: &str = "an integer does not fit in an i128";

/// The reason for a failure the value's own `Serialize` impl reported. Its message is dropped,
/// since it may quote the value.
const CUSTOM: &str = "the value's Serialize impl failed";

/// Writes `value` as a [`Value`].
///
/// A struct or map becomes a [`Value::Map`] (a repeated key keeps its first position and its
/// last value), a sequence, tuple or byte string a [`Value::Seq`], `None` and unit
/// [`Value::Null`], and `Some`, a newtype struct and a newtype wrapper their content. An enum is
/// externally tagged: a unit variant is its name, any other variant a one-entry map from its
/// name to its content. Floats are kept as they are, NaN and infinity included; whether a format
/// can write them is checked when an editor writes them.
///
/// # Errors
///
/// Returns a `Data` [`FormatError`] with format id `value`, the path to the offending node and a
/// fixed reason, and no source, when a map key is not a string (or a char or unit variant), an
/// integer does not fit in an `i128`, or the value's `Serialize` impl fails. A custom message
/// from that impl is dropped, since it may quote the value.
pub fn to_value<T: Serialize + ?Sized>(value: &T) -> Result<Value, FormatError> {
    to_value_at(&[], value)
}

/// [`to_value`] for the value at key path `at`, which prefixes the path of an error.
pub(crate) fn to_value_at<T: Serialize + ?Sized>(
    at: &[&str],
    value: &T,
) -> Result<Value, FormatError> {
    value
        .serialize(ValueSerializer)
        .map_err(|fault| fault.into_error(VALUE, at))
}

impl ser::Error for Fault {
    fn custom<M: std::fmt::Display>(_message: M) -> Self {
        Self::new(CUSTOM)
    }
}

/// The serializer into a [`Value`].
pub(super) struct ValueSerializer;

impl ser::Serializer for ValueSerializer {
    type Ok = Value;
    type Error = Fault;
    type SerializeSeq = SeqWriter;
    type SerializeTuple = SeqWriter;
    type SerializeTupleStruct = SeqWriter;
    type SerializeTupleVariant = SeqWriter;
    type SerializeMap = MapWriter;
    type SerializeStruct = MapWriter;
    type SerializeStructVariant = MapWriter;

    fn serialize_bool(self, value: bool) -> Result<Value, Fault> {
        Ok(Value::Bool(value))
    }

    fn serialize_i8(self, value: i8) -> Result<Value, Fault> {
        Ok(Value::Int(i128::from(value)))
    }

    fn serialize_i16(self, value: i16) -> Result<Value, Fault> {
        Ok(Value::Int(i128::from(value)))
    }

    fn serialize_i32(self, value: i32) -> Result<Value, Fault> {
        Ok(Value::Int(i128::from(value)))
    }

    fn serialize_i64(self, value: i64) -> Result<Value, Fault> {
        Ok(Value::Int(i128::from(value)))
    }

    fn serialize_i128(self, value: i128) -> Result<Value, Fault> {
        Ok(Value::Int(value))
    }

    fn serialize_u8(self, value: u8) -> Result<Value, Fault> {
        Ok(Value::Int(i128::from(value)))
    }

    fn serialize_u16(self, value: u16) -> Result<Value, Fault> {
        Ok(Value::Int(i128::from(value)))
    }

    fn serialize_u32(self, value: u32) -> Result<Value, Fault> {
        Ok(Value::Int(i128::from(value)))
    }

    fn serialize_u64(self, value: u64) -> Result<Value, Fault> {
        Ok(Value::Int(i128::from(value)))
    }

    fn serialize_u128(self, value: u128) -> Result<Value, Fault> {
        i128::try_from(value)
            .map(Value::Int)
            .map_err(|_| Fault::new(INT_TOO_LARGE))
    }

    fn serialize_f32(self, value: f32) -> Result<Value, Fault> {
        Ok(Value::Float(f64::from(value)))
    }

    fn serialize_f64(self, value: f64) -> Result<Value, Fault> {
        Ok(Value::Float(value))
    }

    fn serialize_char(self, value: char) -> Result<Value, Fault> {
        Ok(Value::Str(value.to_string()))
    }

    fn serialize_str(self, value: &str) -> Result<Value, Fault> {
        Ok(Value::Str(value.to_string()))
    }

    fn serialize_bytes(self, value: &[u8]) -> Result<Value, Fault> {
        Ok(Value::Seq(
            value
                .iter()
                .map(|byte| Value::Int(i128::from(*byte)))
                .collect(),
        ))
    }

    fn serialize_none(self) -> Result<Value, Fault> {
        Ok(Value::Null)
    }

    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<Value, Fault> {
        value.serialize(self)
    }

    fn serialize_unit(self) -> Result<Value, Fault> {
        Ok(Value::Null)
    }

    fn serialize_unit_struct(self, _name: &'static str) -> Result<Value, Fault> {
        Ok(Value::Null)
    }

    fn serialize_unit_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
    ) -> Result<Value, Fault> {
        Ok(Value::Str(variant.to_string()))
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _name: &'static str,
        value: &T,
    ) -> Result<Value, Fault> {
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<Value, Fault> {
        let value = value
            .serialize(self)
            .map_err(|fault| fault.under_key(variant))?;

        Ok(tagged(Some(variant), value))
    }

    fn serialize_seq(self, len: Option<usize>) -> Result<SeqWriter, Fault> {
        Ok(SeqWriter::new(None, len.unwrap_or(0)))
    }

    fn serialize_tuple(self, len: usize) -> Result<SeqWriter, Fault> {
        self.serialize_seq(Some(len))
    }

    fn serialize_tuple_struct(self, _name: &'static str, len: usize) -> Result<SeqWriter, Fault> {
        self.serialize_seq(Some(len))
    }

    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<SeqWriter, Fault> {
        Ok(SeqWriter::new(Some(variant), len))
    }

    fn serialize_map(self, len: Option<usize>) -> Result<MapWriter, Fault> {
        Ok(MapWriter::new(None, len.unwrap_or(0)))
    }

    fn serialize_struct(self, _name: &'static str, len: usize) -> Result<MapWriter, Fault> {
        self.serialize_map(Some(len))
    }

    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<MapWriter, Fault> {
        Ok(MapWriter::new(Some(variant), len))
    }
}
