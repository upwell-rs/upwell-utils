//! The MessagePack format.

use rmp_serde::decode::Error as DecodeError;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::formats::support::{byte_location, data_from, reject_trailing, syntax_at, too_deep};
use crate::wire::Running;
use crate::{Decode, Encode, Format, FormatError, FormatId, IntRange, Limits};

/// MessagePack, a compact binary format: `.msgpack` and the `application/msgpack`,
/// `application/vnd.msgpack` and `application/x-msgpack` media types.
///
/// Structs are written as maps keyed by field name, so a reader that does not know the
/// field order can still read them.
///
/// Input that is not valid MessagePack, is nested deeper than 128 levels or goes on after the
/// value is a syntax error. Valid MessagePack that does not fit the target type, such as a
/// wrong type or a missing field, is a data error. Neither carries a location, except the
/// depth and trailing-input errors, which point at the offending byte: line 1, with the byte
/// offset plus 1 as the column.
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
    const BINARY: bool = true;
}

impl<T: Serialize + ?Sized> Encode<T> for MessagePack {
    fn encode(value: &T) -> Result<Vec<u8>, FormatError> {
        let _running = Running::enter::<Self>();

        rmp_serde::to_vec_named(value).map_err(|e| data_from(Self::ID, e))
    }
}

impl<T: DeserializeOwned> Decode<T> for MessagePack {
    fn decode(bytes: &[u8]) -> Result<T, FormatError> {
        let _running = Running::enter::<Self>();

        if let Some(offset) = super::depth::too_deep(bytes) {
            return Err(too_deep(Self::ID, byte_location(offset)));
        }

        let mut rest = bytes;
        let mut decoder = rmp_serde::Deserializer::new(&mut rest);
        decoder.set_max_depth(super::depth::DECODER_DEPTH);

        let value = T::deserialize(&mut decoder).map_err(classify)?;

        reject_trailing(Self::ID, bytes, rest)?;

        Ok(value)
    }
}

/// The error for a failed decode: input that is not MessagePack is a syntax error, anything
/// else, serde's own errors included, a data error.
fn classify(error: DecodeError) -> FormatError {
    if matches!(error, DecodeError::DepthLimitExceeded) {
        return too_deep(MessagePack::ID, None);
    }

    let syntax = match &error {
        DecodeError::InvalidMarkerRead(_)
        | DecodeError::InvalidDataRead(_)
        | DecodeError::Utf8Error(_) => true,
        DecodeError::TypeMismatch(marker) => marker.to_u8() == RESERVED,
        _ => false,
    };

    if syntax {
        syntax_at(MessagePack::ID, None, error)
    } else {
        data_from(MessagePack::ID, error)
    }
}

/// The marker MessagePack reserves and never writes.
const RESERVED: u8 = 0xc1;
