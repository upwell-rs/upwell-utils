//! JSON through `serde_json`.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::error::Category;

use crate::formats::support::{data_from, syntax_at};
use crate::{Decode, Encode, Format, FormatError, FormatId, IntRange, Limits, Location};

/// JSON: `.json`, `application/json`.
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
/// location counts characters up to and including that byte, which gives the
/// character it belongs to. The column is clamped to 1, which is what
/// `serde_json` leaves out for empty input.
fn locate(bytes: &[u8], line: usize, column: usize) -> Location {
    let line_start: usize = bytes
        .split_inclusive(|&b| b == b'\n')
        .take(line - 1)
        .map(<[u8]>::len)
        .sum();

    let at = Location::of_offset(bytes, line_start + column);

    Location {
        line: at.line,
        column: (at.column - 1).max(1),
    }
}
