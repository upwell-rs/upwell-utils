//! TOML through `toml`.

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::formats::syntax_at;
use crate::{Decode, Encode, Format, FormatError, FormatId};

/// TOML: `.toml`, `application/toml`.
///
/// A decode error that points into the input is a syntax error with a location. One without a
/// position, such as a missing field, is a data error.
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
            .map_err(|e| FormatError::data(Self::ID).with_source(e))
    }
}

impl<T: DeserializeOwned> Decode<T> for Toml {
    fn decode(bytes: &[u8]) -> Result<T, FormatError> {
        let text = std::str::from_utf8(bytes).map_err(|e| {
            let position = Some(position_of(bytes, e.valid_up_to()));

            syntax_at(Self::ID, position, e)
        })?;

        toml::from_str(text).map_err(|e| match e.span() {
            Some(span) => syntax_at(Self::ID, Some(position_of(bytes, span.start)), e),
            None => FormatError::data(Self::ID).with_source(e),
        })
    }
}

/// The 1-based line and column (in characters) of the byte `offset`.
fn position_of(bytes: &[u8], offset: usize) -> (usize, usize) {
    let before = &bytes[..offset.min(bytes.len())];
    let line = before.iter().filter(|&&b| b == b'\n').count() + 1;
    let line_start = before
        .iter()
        .rposition(|&b| b == b'\n')
        .map_or(0, |at| at + 1);
    let column = before[line_start..]
        .iter()
        .filter(|&&b| b & 0xC0 != 0x80)
        .count()
        + 1;

    (line, column)
}
