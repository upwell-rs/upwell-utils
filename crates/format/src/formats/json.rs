//! JSON through `serde_json`.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::error::Category;

use crate::formats::support::{data_from, syntax_at};
use crate::{Decode, Encode, Format, FormatError, FormatId, IntRange, Limits, Location};

/// JSON: `.json`, `application/json`.
///
/// By default `serde_json` may read a float slightly off, usually by one bit,
/// mostly one with 16 or 17 significant digits or a large exponent. With the
/// `float_roundtrip` feature every float decodes to the nearest `f64`, so an
/// encoded finite `f64` reads back unchanged, and parsing floats is slower. The
/// feature turns on `serde_json`'s `float_roundtrip`, which cargo shares with
/// every other user of `serde_json` in the build.
///
/// NaN and the infinities are written as `null`, with or without the feature.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Json;

impl Format for Json {
    const ID: FormatId = FormatId::new("json");
    const EXTENSIONS: &'static [&'static str] = &["json"];
    const MEDIA_TYPES: &'static [&'static str] = &["application/json"];
    const LIMITS: Limits = Limits {
        null: true,
        ints: IntRange::I64OrU64,
        non_finite: false,
        integral_floats: true,
        root_map: false,
    };
}

impl<T: Serialize + ?Sized> Encode<T> for Json {
    fn encode(value: &T) -> Result<Vec<u8>, FormatError> {
        serde_json::to_vec(value).map_err(|e| data_from(Self::ID, e))
    }
}

impl<T: DeserializeOwned> Decode<T> for Json {
    fn decode(bytes: &[u8]) -> Result<T, FormatError> {
        serde_json::from_slice(bytes).map_err(|e| match e.classify() {
            Category::Data | Category::Io => data_from(Self::ID, e),
            Category::Syntax | Category::Eof => {
                let location = (e.line() > 0).then(|| locate(bytes, e.line(), e.column()));

                syntax_at(Self::ID, location, e)
            }
        })
    }
}

/// The character location of `serde_json`'s 1-based `line` and byte `column`.
///
/// `serde_json`'s column is the 1-based byte of the last byte it read, so the
/// location is the character that byte belongs to. A column of 0, which
/// `serde_json` leaves for empty input, is the start of the line.
fn locate(bytes: &[u8], line: usize, column: usize) -> Location {
    let line_start: usize = bytes
        .split_inclusive(|&b| b == b'\n')
        .take(line - 1)
        .map(<[u8]>::len)
        .sum();

    Location::of_offset(bytes, line_start + column.saturating_sub(1))
}

#[cfg(all(test, feature = "float_roundtrip"))]
mod tests;
