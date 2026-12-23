//! JSON through `sonic-rs`.

use serde::Serialize;
use serde::de::DeserializeOwned;
use sonic_rs::error::Category;

use crate::formats::support::{data_from, syntax_at};
use crate::{Decode, Encode, Format, FormatError, FormatId, IntRange, Limits, Location};

/// JSON through `sonic-rs`: `.json`, `application/json`.
///
/// It is ahead of `Json` in [`Enabled`](crate::Enabled), so turning on
/// `sonic-rs` takes over plain JSON in both directions.
///
/// It reads `-0.0` as `0.0`: `sonic-rs` drops the sign of a negative zero.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct SonicJson;

impl Format for SonicJson {
    const ID: FormatId = FormatId::new("sonic-json");
    const EXTENSIONS: &'static [&'static str] = &["json"];
    const MEDIA_TYPES: &'static [&'static str] = &["application/json"];
    /// JSON reads integers as `i64` or `u64` and has no infinite or NaN number.
    const LIMITS: Limits = Limits::ANY
        .with_ints(IntRange::I64OrU64)
        .with_non_finite(false);
}

impl<T: Serialize + ?Sized> Encode<T> for SonicJson {
    fn encode(value: &T) -> Result<Vec<u8>, FormatError> {
        sonic_rs::to_vec(value).map_err(|e| data_from(Self::ID, e))
    }
}

impl<T: DeserializeOwned> Decode<T> for SonicJson {
    fn decode(bytes: &[u8]) -> Result<T, FormatError> {
        sonic_rs::from_slice(bytes).map_err(|e| match e.classify() {
            Category::Syntax | Category::Eof => {
                let location = (e.line() > 0).then(|| locate(bytes, e.line(), e.column()));

                syntax_at(Self::ID, location, e)
            }
            // `sonic-rs` splits serde's data errors into `TypeUnmatched` and `NotFound`
            // (and reports `Io` for stream failures); all of them are data errors here.
            _ => data_from(Self::ID, e),
        })
    }
}

/// The character location of `sonic-rs`'s 1-based `line` and byte `column`.
///
/// `sonic-rs`'s column is the 1-based byte of the character it stopped at, so the
/// location is the character that byte belongs to. A column of 0 is the start of
/// the line.
fn locate(bytes: &[u8], line: usize, column: usize) -> Location {
    let line_start: usize = bytes
        .split_inclusive(|&b| b == b'\n')
        .take(line - 1)
        .map(<[u8]>::len)
        .sum();

    Location::of_offset(bytes, line_start + column.saturating_sub(1))
}

#[cfg(test)]
mod tests;
