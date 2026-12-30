//! Postcard through `postcard`.

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::formats::support::data_from;
use crate::wire::Running;
use crate::{Decode, Encode, Format, FormatError, FormatId};

/// Postcard, a compact binary format: no extension, `application/x-postcard`.
///
/// Postcard is not self-describing, so a decode error is a data error with no location.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Postcard;

impl Format for Postcard {
    const ID: FormatId = FormatId::new("postcard");
    const MEDIA_TYPES: &'static [&'static str] = &["application/x-postcard"];
    const BINARY: bool = true;
}

impl<T: Serialize + ?Sized> Encode<T> for Postcard {
    fn encode(value: &T) -> Result<Vec<u8>, FormatError> {
        let _running = Running::enter::<Self>();

        postcard::to_allocvec(value).map_err(|e| data_from(Self::ID, e))
    }
}

impl<T: DeserializeOwned> Decode<T> for Postcard {
    fn decode(bytes: &[u8]) -> Result<T, FormatError> {
        let _running = Running::enter::<Self>();

        postcard::from_bytes(bytes).map_err(|e| data_from(Self::ID, e))
    }
}

#[cfg(test)]
mod tests;
