//! MessagePack through `rmp-serde`.

#[cfg(test)]
mod tests;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::formats::support::data_from;
use crate::{Decode, Encode, Format, FormatError, FormatId, IntRange, Limits};

/// MessagePack, a compact binary format: `.msgpack` and the `application/msgpack`,
/// `application/vnd.msgpack` and `application/x-msgpack` media types.
///
/// Structs are written as maps keyed by field name, so a reader that does not know the
/// field order can still read them.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct MessagePack;

impl Format for MessagePack {
    const ID: FormatId = FormatId::new("msgpack");
    const EXTENSIONS: &'static [&'static str] = &["msgpack"];
    const MEDIA_TYPES: &'static [&'static str] = &[
        "application/msgpack",
        "application/vnd.msgpack",
        "application/x-msgpack",
    ];
    /// MessagePack integers span `i64` and `u64`.
    const LIMITS: Limits = Limits::ANY.with_ints(IntRange::I64OrU64);
}

impl<T: Serialize + ?Sized> Encode<T> for MessagePack {
    fn encode(value: &T) -> Result<Vec<u8>, FormatError> {
        rmp_serde::to_vec_named(value).map_err(|e| data_from(Self::ID, e))
    }
}

impl<T: DeserializeOwned> Decode<T> for MessagePack {
    fn decode(bytes: &[u8]) -> Result<T, FormatError> {
        rmp_serde::from_slice(bytes).map_err(|e| data_from(Self::ID, e))
    }
}
