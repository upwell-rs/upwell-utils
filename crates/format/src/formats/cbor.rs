//! CBOR through `ciborium`.

#[cfg(test)]
mod tests;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::formats::support::{data_from, syntax_at};
use crate::{Decode, Encode, Format, FormatError, FormatId, IntRange, Limits, Location};

/// CBOR, a compact binary format: `.cbor`, `application/cbor`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Cbor;

impl Format for Cbor {
    const ID: FormatId = FormatId::new("cbor");
    const EXTENSIONS: &'static [&'static str] = &["cbor"];
    const MEDIA_TYPES: &'static [&'static str] = &["application/cbor"];
    /// CBOR integers span `i64` and `u64`.
    const LIMITS: Limits = Limits::ANY.with_ints(IntRange::I64OrU64);
}

impl<T: Serialize + ?Sized> Encode<T> for Cbor {
    fn encode(value: &T) -> Result<Vec<u8>, FormatError> {
        let mut out = Vec::new();

        ciborium::into_writer(value, &mut out).map_err(|e| data_from(Self::ID, e))?;

        Ok(out)
    }
}

impl<T: DeserializeOwned> Decode<T> for Cbor {
    fn decode(bytes: &[u8]) -> Result<T, FormatError> {
        ciborium::from_reader(bytes).map_err(|e| match e {
            ciborium::de::Error::Syntax(offset) => {
                syntax_at(Self::ID, Some(Location::of_offset(bytes, offset)), e)
            }
            _ => data_from(Self::ID, e),
        })
    }
}
