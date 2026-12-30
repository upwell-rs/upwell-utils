//! URL-encoded forms through `serde_urlencoded`.

#[cfg(test)]
mod tests;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::formats::support::data_from;
use crate::wire::Running;
use crate::{Decode, Encode, Format, FormatError, FormatId, IntRange, Limits};

/// URL-encoded form data: no extension, `application/x-www-form-urlencoded`.
///
/// A form is a flat map of text pairs, so the root must be a map and there is no null.
///
/// `Form` writes only a flat map or struct of scalars: a nested map or sequence fails to
/// encode. Every value is written as text, and scalars read back from that text, so a
/// self-describing target such as `serde_json::Value` reads every value as a string.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Form;

impl Format for Form {
    const ID: FormatId = FormatId::new("form");
    const MEDIA_TYPES: &'static [&'static str] = &["application/x-www-form-urlencoded"];
    /// A form holds text pairs under a map, and reads integers as `i64` or `u64`. Only flat
    /// maps of scalars encode: nested maps and sequences fail at encode, which these limits do
    /// not express. Scalars read back from their text.
    const LIMITS: Limits = Limits::ANY
        .with_null(false)
        .with_ints(IntRange::I64OrU64)
        .with_root_map(true);
}

impl<T: Serialize + ?Sized> Encode<T> for Form {
    fn encode(value: &T) -> Result<Vec<u8>, FormatError> {
        let _running = Running::enter::<Self>();

        serde_urlencoded::to_string(value)
            .map(String::into_bytes)
            .map_err(|e| data_from(Self::ID, e))
    }
}

impl<T: DeserializeOwned> Decode<T> for Form {
    fn decode(bytes: &[u8]) -> Result<T, FormatError> {
        let _running = Running::enter::<Self>();

        serde_urlencoded::from_bytes(bytes).map_err(|e| data_from(Self::ID, e))
    }
}
