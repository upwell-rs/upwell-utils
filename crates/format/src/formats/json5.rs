//! JSON5 through `json5`.

#[cfg(test)]
mod tests;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::formats::support::{data_at, data_from, syntax_at};
use crate::{Decode, Encode, Format, FormatError, FormatId, IntRange, Limits, Location};

/// JSON5: `.json5` and `.json`, `application/json5` and `application/json`.
///
/// JSON5 reads everything JSON does, so `Json5` is [`LENIENT`](Format::LENIENT) and claims the
/// JSON names too. It is chosen to read `.json` and `application/json` input. It is never chosen
/// to write them while a strict JSON format is in the set.
///
/// Input that is not valid JSON5 is a syntax error with a location. Valid JSON5 that does not fit
/// the target type, such as a wrong type or a missing field, is a data error, located when the
/// error has a position.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Json5;

impl Format for Json5 {
    const ID: FormatId = FormatId::new("json5");
    const EXTENSIONS: &'static [&'static str] = &["json5", "json"];
    const MEDIA_TYPES: &'static [&'static str] = &["application/json5", "application/json"];
    /// JSON5 reads integers as `i64` or `u64`, and writes null, `Infinity` and `NaN`. The
    /// `json5` writer prints a float with no fraction as an integer, so such a float cannot
    /// round-trip.
    const LIMITS: Limits = Limits::ANY
        .with_ints(IntRange::I64OrU64)
        .with_integral_floats(false);
    const LENIENT: bool = true;
}

impl<T: Serialize + ?Sized> Encode<T> for Json5 {
    fn encode(value: &T) -> Result<Vec<u8>, FormatError> {
        json5::to_string(&value)
            .map(String::into_bytes)
            .map_err(|e| data_from(Self::ID, e))
    }
}

impl<T: DeserializeOwned> Decode<T> for Json5 {
    fn decode(bytes: &[u8]) -> Result<T, FormatError> {
        let text = std::str::from_utf8(bytes).map_err(|e| {
            syntax_at(
                Self::ID,
                Some(Location::of_offset(bytes, e.valid_up_to())),
                e,
            )
        })?;

        json5::from_str(text).map_err(|e| {
            // `json5` is 0-based in both line and column, and reports its parser's own failures
            // with a code. The failures of the target type, which serde raises, are custom
            // messages without one.
            let location = e
                .position()
                .and_then(|position| Location::new(position.line + 1, position.column + 1));

            if e.code().is_some() {
                syntax_at(Self::ID, location, e)
            } else {
                data_at(Self::ID, location, e)
            }
        })
    }
}
