//! RON through `ron`.

#[cfg(test)]
mod tests;

use ron::error::SpannedError;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::formats::support::{data_at, data_from, syntax_at, utf8};
use crate::wire::Running;
use crate::{Decode, Encode, Format, FormatError, FormatId, IntRange, Limits, Location};

/// RON: `.ron`, with no media type.
///
/// Input that is not valid RON is a syntax error with a location. Valid RON that does not fit the
/// target type, such as a wrong type or a missing field, is a data error, located when the error
/// has a position.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Ron;

impl Format for Ron {
    const ID: FormatId = FormatId::new("ron");
    const EXTENSIONS: &'static [&'static str] = &["ron"];
    /// RON reads integers as `i64` or `u64`, and writes `None`, `inf` and `NaN`.
    const LIMITS: Limits = Limits::ANY.with_ints(IntRange::I64OrU64);
}

impl Ron {
    /// Where `error` starts, as a [`Location`].
    pub(crate) fn location(error: &SpannedError) -> Option<Location> {
        Location::new(error.span.start.line, error.span.start.col)
    }
}

impl<T: Serialize + ?Sized> Encode<T> for Ron {
    fn encode(value: &T) -> Result<Vec<u8>, FormatError> {
        let _running = Running::enter::<Self>();

        ron::to_string(value)
            .map(String::into_bytes)
            .map_err(|e| data_from(Self::ID, e))
    }
}

impl<T: DeserializeOwned> Decode<T> for Ron {
    fn decode(bytes: &[u8]) -> Result<T, FormatError> {
        let _running = Running::enter::<Self>();

        let text = utf8(Self::ID, bytes)?;

        ron::from_str(text).map_err(|e| {
            let location = Self::location(&e);

            match ron::from_str::<ron::Value>(text) {
                Err(_) => syntax_at(Self::ID, location, e),
                Ok(_) => data_at(Self::ID, location, e),
            }
        })
    }
}
