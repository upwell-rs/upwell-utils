//! The serializer of a map key for [`to_value`](super::to_value).

use serde::Serialize;
use serde::ser::{self, Impossible};

use crate::edit::check::Fault;

/// The reason for a map key that is not a string.
const NON_STRING_KEY: &str = "a map key is not a string";

/// The serializer of a map key: a string, a char or a unit variant's name. Anything else is
/// [`NON_STRING_KEY`].
pub(super) struct KeySerializer;

/// Rejects each listed scalar as a map key.
macro_rules! reject_keys {
    ($($method:ident($type:ty)),+ $(,)?) => {
        $(
            fn $method(self, _value: $type) -> Result<String, Fault> {
                Err(Fault::new(NON_STRING_KEY))
            }
        )+
    };
}

impl ser::Serializer for KeySerializer {
    type Ok = String;
    type Error = Fault;
    type SerializeSeq = Impossible<String, Fault>;
    type SerializeTuple = Impossible<String, Fault>;
    type SerializeTupleStruct = Impossible<String, Fault>;
    type SerializeTupleVariant = Impossible<String, Fault>;
    type SerializeMap = Impossible<String, Fault>;
    type SerializeStruct = Impossible<String, Fault>;
    type SerializeStructVariant = Impossible<String, Fault>;

    reject_keys!(
        serialize_bool(bool),
        serialize_i8(i8),
        serialize_i16(i16),
        serialize_i32(i32),
        serialize_i64(i64),
        serialize_i128(i128),
        serialize_u8(u8),
        serialize_u16(u16),
        serialize_u32(u32),
        serialize_u64(u64),
        serialize_u128(u128),
        serialize_f32(f32),
        serialize_f64(f64),
        serialize_bytes(&[u8]),
        serialize_unit_struct(&'static str),
    );

    fn serialize_char(self, value: char) -> Result<String, Fault> {
        Ok(value.to_string())
    }

    fn serialize_str(self, value: &str) -> Result<String, Fault> {
        Ok(value.to_string())
    }

    fn serialize_none(self) -> Result<String, Fault> {
        Err(Fault::new(NON_STRING_KEY))
    }

    fn serialize_some<T: Serialize + ?Sized>(self, _value: &T) -> Result<String, Fault> {
        Err(Fault::new(NON_STRING_KEY))
    }

    fn serialize_unit(self) -> Result<String, Fault> {
        Err(Fault::new(NON_STRING_KEY))
    }

    fn serialize_unit_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
    ) -> Result<String, Fault> {
        Ok(variant.to_string())
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _name: &'static str,
        value: &T,
    ) -> Result<String, Fault> {
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _name: &'static str,
        _index: u32,
        _variant: &'static str,
        _value: &T,
    ) -> Result<String, Fault> {
        Err(Fault::new(NON_STRING_KEY))
    }

    fn serialize_seq(self, _len: Option<usize>) -> Result<Self::SerializeSeq, Fault> {
        Err(Fault::new(NON_STRING_KEY))
    }

    fn serialize_tuple(self, _len: usize) -> Result<Self::SerializeTuple, Fault> {
        Err(Fault::new(NON_STRING_KEY))
    }

    fn serialize_tuple_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeTupleStruct, Fault> {
        Err(Fault::new(NON_STRING_KEY))
    }

    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeTupleVariant, Fault> {
        Err(Fault::new(NON_STRING_KEY))
    }

    fn serialize_map(self, _len: Option<usize>) -> Result<Self::SerializeMap, Fault> {
        Err(Fault::new(NON_STRING_KEY))
    }

    fn serialize_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStruct, Fault> {
        Err(Fault::new(NON_STRING_KEY))
    }

    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStructVariant, Fault> {
        Err(Fault::new(NON_STRING_KEY))
    }
}
