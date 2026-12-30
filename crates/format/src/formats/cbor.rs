//! CBOR through `ciborium`.

#[cfg(test)]
mod tests;

use serde::Serialize;
use serde::de::DeserializeOwned;

use ciborium::de::Error as DecodeError;

use crate::formats::support::{
    byte_location, data_at, data_from, reject_trailing, syntax_at, too_deep,
};
use crate::wire::Running;
use crate::{Decode, Encode, Format, FormatError, FormatId, IntRange, Limits};

/// CBOR, a compact binary format: `.cbor`, `application/cbor`.
///
/// Input that is not valid CBOR, ends early or goes on after the value is a syntax error at the
/// byte where it fails, and input nested too deep is a syntax error without a location. Valid
/// CBOR that does not fit the target type is a data error, located at the item that failed when
/// `ciborium` says which. Two kinds of invalid CBOR are data errors too, because `ciborium`
/// reports them as such: a break code where no indefinite-length item is open, and a two-byte
/// simple value below 32.
///
/// A location in CBOR input is line 1, with the byte offset plus 1 as the column.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Cbor;

impl Format for Cbor {
    const ID: FormatId = FormatId::new("cbor");
    const EXTENSIONS: &'static [&'static str] = &["cbor"];
    const MEDIA_TYPES: &'static [&'static str] = &["application/cbor"];
    /// CBOR integers span `i64` and `u64`.
    const LIMITS: Limits = Limits::ANY.with_ints(IntRange::I64OrU64);
    const BINARY: bool = true;
}

impl<T: Serialize + ?Sized> Encode<T> for Cbor {
    fn encode(value: &T) -> Result<Vec<u8>, FormatError> {
        let _running = Running::enter::<Self>();

        let mut out = Vec::new();

        ciborium::into_writer(value, &mut out).map_err(|e| data_from(Self::ID, e))?;

        Ok(out)
    }
}

impl<T: DeserializeOwned> Decode<T> for Cbor {
    fn decode(bytes: &[u8]) -> Result<T, FormatError> {
        let _running = Running::enter::<Self>();

        let mut rest = bytes;

        let value = ciborium::from_reader(&mut rest).map_err(|e| classify(bytes, e))?;

        reject_trailing(Self::ID, bytes, rest)?;

        Ok(value)
    }
}

/// The error for a failed decode of `bytes`: malformed or truncated input is a syntax error,
/// anything else a data error.
fn classify(bytes: &[u8], error: DecodeError<std::io::Error>) -> FormatError {
    match error {
        DecodeError::Syntax(offset) => syntax_at(Cbor::ID, byte_location(offset), error),
        DecodeError::Io(_) => syntax_at(Cbor::ID, byte_location(bytes.len()), error),
        DecodeError::Semantic(Some(offset), _) => data_at(Cbor::ID, byte_location(offset), error),
        DecodeError::RecursionLimitExceeded => too_deep(Cbor::ID, None),
        _ => data_from(Cbor::ID, error),
    }
}
