//! TOML through `toml`.

mod reason;
#[cfg(test)]
mod tests;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::formats::support::{data_at, data_from, syntax_at};
use crate::{Decode, Encode, Format, FormatError, FormatId, IntRange, Limits, Location};

/// TOML: `.toml`, `application/toml`.
///
/// Input that is not valid TOML is a syntax error with a location. Valid TOML that does not fit
/// the target type, such as a wrong type or a missing field, is a data error, located when the
/// error has a span.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Toml;

impl Format for Toml {
    const ID: FormatId = FormatId::new("toml");
    const EXTENSIONS: &'static [&'static str] = &["toml"];
    const MEDIA_TYPES: &'static [&'static str] = &["application/toml"];
    const LIMITS: Limits = Limits {
        null: false,
        ints: IntRange::I64,
        non_finite: true,
        integral_floats: true,
        root_map: true,
    };
}

impl<T: Serialize + ?Sized> Encode<T> for Toml {
    fn encode(value: &T) -> Result<Vec<u8>, FormatError> {
        toml::to_string(value)
            .map(String::into_bytes)
            .map_err(|e| data_from(Self::ID, e))
    }
}

impl<T: DeserializeOwned> Decode<T> for Toml {
    fn decode(bytes: &[u8]) -> Result<T, FormatError> {
        let text = std::str::from_utf8(bytes).map_err(|e| {
            syntax_at(
                Self::ID,
                Some(Location::of_offset(bytes, e.valid_up_to())),
                e,
            )
        })?;

        toml::from_str(text).map_err(|e| match toml::from_str::<toml::Table>(text) {
            Err(syntax) => syntax_error(bytes, syntax),
            Ok(_) => data_at(Self::ID, locate(bytes, &e), e),
        })
    }
}

/// The location of `error`'s span, when it has one.
fn locate(bytes: &[u8], error: &toml::de::Error) -> Option<Location> {
    error
        .span()
        .map(|span| Location::of_offset(bytes, span.start))
}

/// `syntax` as a located syntax error, with the fixed reason when its description is a known one.
fn syntax_error(bytes: &[u8], syntax: toml::de::Error) -> FormatError {
    let reason = reason::known(syntax.message());
    let error = syntax_at(Toml::ID, locate(bytes, &syntax), syntax);

    match reason {
        Some(reason) => error.with_reason(reason),
        None => error,
    }
}
