//! Reading a target type out of a [`Value`], as `json5` reads it out of text.

use serde::de::value::{MapDeserializer, SeqDeserializer};
use serde::de::{
    DeserializeSeed, Deserializer, EnumAccess, Error as _, IntoDeserializer, VariantAccess, Visitor,
};
use serde::forward_to_deserialize_any;

use super::{DataError, Value};

impl<'de> IntoDeserializer<'de, DataError> for Value {
    type Deserializer = Self;

    fn into_deserializer(self) -> Self {
        self
    }
}

impl<'de> Deserializer<'de> for Value {
    type Error = DataError;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, DataError> {
        match self {
            Self::Null => visitor.visit_unit(),
            Self::Bool(value) => visitor.visit_bool(value),
            Self::I64(value) => visitor.visit_i64(value),
            Self::U64(value) => visitor.visit_u64(value),
            Self::F64(value) => visitor.visit_f64(value),
            Self::String(value) => visitor.visit_string(value),
            Self::Seq(items) => visit_seq(items, visitor),
            Self::Map(entries) => visit_map(entries, visitor),
        }
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, DataError> {
        match self {
            Self::Null => visitor.visit_none(),
            other => visitor.visit_some(other),
        }
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        visitor: V,
    ) -> Result<V::Value, DataError> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, DataError> {
        match self {
            Self::String(variant) => visitor.visit_enum(variant.into_deserializer()),
            Self::Map(entries) => visitor.visit_enum(Variant::of(entries)?),
            other => other.deserialize_any(visitor),
        }
    }

    fn deserialize_bytes<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, DataError> {
        match self {
            Self::String(hex) => visitor.visit_byte_buf(decode_hex(&hex)?),
            other => other.deserialize_any(visitor),
        }
    }

    fn deserialize_byte_buf<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, DataError> {
        self.deserialize_bytes(visitor)
    }

    forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string unit unit_struct
        seq tuple tuple_struct map struct identifier ignored_any
    }
}

/// Visits `items` as a sequence that must be read to its end.
fn visit_seq<'de, V: Visitor<'de>>(items: Vec<Value>, visitor: V) -> Result<V::Value, DataError> {
    let mut seq = SeqDeserializer::new(items.into_iter());
    let value = visitor.visit_seq(&mut seq)?;
    seq.end()?;

    Ok(value)
}

/// Visits `entries` as a map that must be read to its end.
fn visit_map<'de, V: Visitor<'de>>(
    entries: Vec<(String, Value)>,
    visitor: V,
) -> Result<V::Value, DataError> {
    let mut map = MapDeserializer::new(entries.into_iter().map(|(key, value)| (Key(key), value)));
    let value = visitor.visit_map(&mut map)?;
    map.end()?;

    Ok(value)
}

/// Bytes written by `json5` as a string of hex digit pairs.
fn decode_hex(hex: &str) -> Result<Vec<u8>, DataError> {
    let digit = |byte: u8| char::from(byte).to_digit(16);

    hex.as_bytes()
        .chunks(2)
        .map(|pair| match pair {
            [high, low] => digit(*high)
                .zip(digit(*low))
                .and_then(|(high, low)| u8::try_from(high * 16 + low).ok()),
            _ => None,
        })
        .collect::<Option<_>>()
        .ok_or_else(|| DataError::custom("bytes are not pairs of hex digits"))
}

/// An enum written as an object with one entry: the key names the variant and the value holds
/// its content.
struct Variant {
    name: String,
    content: Value,
}

impl Variant {
    /// The variant `entries` hold, which must be exactly one.
    fn of(entries: Vec<(String, Value)>) -> Result<Self, DataError> {
        let count = entries.len();
        let mut entries = entries.into_iter();

        match (entries.next(), entries.next()) {
            (Some((name, content)), None) => Ok(Self { name, content }),
            _ => Err(DataError::invalid_length(
                count,
                &"an object with one entry",
            )),
        }
    }
}

impl<'de> EnumAccess<'de> for Variant {
    type Error = DataError;
    type Variant = Value;

    fn variant_seed<S: DeserializeSeed<'de>>(
        self,
        seed: S,
    ) -> Result<(S::Value, Value), DataError> {
        Ok((seed.deserialize(Key(self.name))?, self.content))
    }
}

impl<'de> VariantAccess<'de> for Value {
    type Error = DataError;

    fn unit_variant(self) -> Result<(), DataError> {
        serde::Deserialize::deserialize(self)
    }

    fn newtype_variant_seed<S: DeserializeSeed<'de>>(self, seed: S) -> Result<S::Value, DataError> {
        seed.deserialize(self)
    }

    fn tuple_variant<V: Visitor<'de>>(self, _: usize, visitor: V) -> Result<V::Value, DataError> {
        self.deserialize_any(visitor)
    }

    fn struct_variant<V: Visitor<'de>>(
        self,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, DataError> {
        self.deserialize_any(visitor)
    }
}

/// An object key. It reads as a string, and as a number, bool or null by parsing it as JSON5,
/// as `json5` reads keys. Parsing a key as a primitive never recurses.
struct Key(String);

impl Key {
    /// The key parsed as JSON5 into the primitive `P`.
    fn parse<P: serde::de::DeserializeOwned>(&self) -> Result<P, DataError> {
        json5::from_str(&self.0).map_err(DataError::custom)
    }
}

impl<'de> IntoDeserializer<'de, DataError> for Key {
    type Deserializer = Self;

    fn into_deserializer(self) -> Self {
        self
    }
}

/// Key methods that parse the key into a primitive and visit it.
macro_rules! parse_key {
    ($($method:ident: $visit:ident $ty:ty),* $(,)?) => {$(
        fn $method<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, DataError> {
            visitor.$visit(self.parse::<$ty>()?)
        }
    )*};
}

impl<'de> Deserializer<'de> for Key {
    type Error = DataError;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, DataError> {
        visitor.visit_string(self.0)
    }

    parse_key! {
        deserialize_bool: visit_bool bool,
        deserialize_i8: visit_i8 i8,
        deserialize_i16: visit_i16 i16,
        deserialize_i32: visit_i32 i32,
        deserialize_i64: visit_i64 i64,
        deserialize_i128: visit_i128 i128,
        deserialize_u8: visit_u8 u8,
        deserialize_u16: visit_u16 u16,
        deserialize_u32: visit_u32 u32,
        deserialize_u64: visit_u64 u64,
        deserialize_u128: visit_u128 u128,
        deserialize_f32: visit_f32 f32,
        deserialize_f64: visit_f64 f64,
    }

    fn deserialize_unit<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, DataError> {
        self.parse::<()>()?;
        visitor.visit_unit()
    }

    fn deserialize_unit_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        visitor: V,
    ) -> Result<V::Value, DataError> {
        self.deserialize_unit(visitor)
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, DataError> {
        visitor.visit_some(self)
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        visitor: V,
    ) -> Result<V::Value, DataError> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, DataError> {
        visitor.visit_enum(self.0.into_deserializer())
    }

    fn deserialize_bytes<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, DataError> {
        visitor.visit_byte_buf(decode_hex(&self.0)?)
    }

    fn deserialize_byte_buf<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, DataError> {
        self.deserialize_bytes(visitor)
    }

    forward_to_deserialize_any! {
        char str string seq tuple tuple_struct map struct identifier ignored_any
    }
}
