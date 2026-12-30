//! JSON through `sonic-rs`.

use serde::Serialize;
use serde::de::DeserializeOwned;
use sonic_rs::error::Category;

use crate::formats::support::{data_from, locate_line_column, syntax_at};
use crate::wire::Running;
use crate::{Decode, Encode, Format, FormatError, FormatId, IntRange, Limits};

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
        let _running = Running::enter::<Self>();

        sonic_rs::to_vec(value).map_err(|e| data_from(Self::ID, e))
    }
}

impl<T: DeserializeOwned> Decode<T> for SonicJson {
    fn decode(bytes: &[u8]) -> Result<T, FormatError> {
        let _running = Running::enter::<Self>();

        sonic_rs::from_slice(bytes).map_err(|e| decode_error(bytes, e))
    }
}

/// `error` as a [`FormatError`]: a syntax error, located, for malformed or truncated input, and
/// a data error for anything else.
///
/// `sonic-rs` splits serde's data errors into `TypeUnmatched` and `NotFound` and reports `Io`
/// for stream failures; all of them are data errors here.
fn decode_error(bytes: &[u8], error: sonic_rs::Error) -> FormatError {
    match error.classify() {
        Category::Syntax | Category::Eof => {
            let location =
                (error.line() > 0).then(|| locate_line_column(bytes, error.line(), error.column()));

            syntax_at(SonicJson::ID, location, error)
        }
        _ => data_from(SonicJson::ID, error),
    }
}

#[cfg(test)]
mod tests;
