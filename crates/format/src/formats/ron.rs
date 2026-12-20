//! RON through `ron`.

#[cfg(test)]
mod tests;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::formats::support::{data_from, syntax_at};
use crate::{Decode, Encode, Format, FormatError, FormatId, IntRange, Limits, Location};

/// RON: `.ron`, with no media type.
///
/// Every decode failure is a syntax error with a location. `ron` reports syntax and the shape of
/// the value in one error type, and it does not tell them apart, so a value of the wrong shape is
/// reported as a syntax error too.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Ron;

impl Format for Ron {
    const ID: FormatId = FormatId::new("ron");
    const EXTENSIONS: &'static [&'static str] = &["ron"];
    /// RON reads integers as `i64` or `u64`, and writes `None`, `inf` and `NaN`.
    const LIMITS: Limits = Limits::ANY.with_ints(IntRange::I64OrU64);
}

impl<T: Serialize + ?Sized> Encode<T> for Ron {
    fn encode(value: &T) -> Result<Vec<u8>, FormatError> {
        ron::to_string(value)
            .map(String::into_bytes)
            .map_err(|e| data_from(Self::ID, e))
    }
}

impl<T: DeserializeOwned> Decode<T> for Ron {
    fn decode(bytes: &[u8]) -> Result<T, FormatError> {
        let text = std::str::from_utf8(bytes).map_err(|e| {
            syntax_at(
                Self::ID,
                Some(Location::of_offset(bytes, e.valid_up_to())),
                e,
            )
        })?;

        ron::from_str(text).map_err(|e| {
            // `ron` is 1-based in both line and column.
            let start = e.span.start;
            let location = Location::new(start.line, start.col);

            syntax_at(Self::ID, location, e)
        })
    }
}
