//! TOML through `toml`.

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::formats::{data_from, location_at, syntax_at};
use crate::{Decode, Encode, Format, FormatError, FormatId, Location};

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
        let text = std::str::from_utf8(bytes)
            .map_err(|e| syntax_at(Self::ID, Some(location_at(bytes, e.valid_up_to())), e))?;

        toml::from_str(text).map_err(|e| match toml::from_str::<toml::Table>(text) {
            Err(syntax) => syntax_at(Self::ID, locate(bytes, &syntax), syntax),
            Ok(_) => {
                let location = locate(bytes, &e);
                let error = data_from(Self::ID, e);

                match location {
                    Some(location) => error.with_location(location),
                    None => error,
                }
            }
        })
    }
}

/// The location of `error`'s span, when it has one.
fn locate(bytes: &[u8], error: &toml::de::Error) -> Option<Location> {
    error.span().map(|span| location_at(bytes, span.start))
}
