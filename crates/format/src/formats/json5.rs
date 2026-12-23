//! JSON5 through `json5`.

mod depth;
#[cfg(test)]
mod tests;
mod tree;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::formats::support::{data_from, syntax_at};
use crate::{Decode, Encode, Format, FormatError, FormatId, IntRange, Limits, Location};

/// JSON5: `.json5` and `.json`, `application/json5` and `application/json`.
///
/// JSON5 reads everything JSON does, so `Json5` is [`LENIENT`](Format::LENIENT) and claims the
/// JSON names too. It is chosen to read `.json` and `application/json` input. It is never chosen
/// to write them while a strict JSON format is in the set.
///
/// Text that is not valid JSON5, or is nested deeper than 128 levels, is a syntax error with a
/// location. Valid JSON5 that does not fit the target type, such as a wrong type or a missing
/// field, is a data error without a location: the text is parsed once into a value tree, and
/// the target type is read from the tree, so its `Deserialize` impl never drives the parser.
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
        let text = std::str::from_utf8(bytes)
            .map_err(|e| syntax_at(Self::ID, Some(json5_location(&bytes[..e.valid_up_to()])), e))?;

        if let Some(offset) = depth::too_deep(bytes) {
            return Err(syntax_at(
                Self::ID,
                Some(json5_location(&bytes[..offset.min(bytes.len())])),
                NestingTooDeep,
            )
            .with_reason(TOO_DEEP));
        }

        let tree =
            tree::Value::parse(text).map_err(|e| syntax_at(Self::ID, locate(bytes, &e), e))?;

        T::deserialize(tree).map_err(|e| data_from(Self::ID, e))
    }
}

/// The reason of the error for input nested past the depth limit.
const TOO_DEEP: &str = "nesting deeper than 128 levels";

/// The source of the error for input nested past the depth limit.
#[derive(Debug)]
struct NestingTooDeep;

impl std::fmt::Display for NestingTooDeep {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(TOO_DEEP)
    }
}

impl std::error::Error for NestingTooDeep {}

/// The location of `error`: the end of `bytes` for an error at the end of the input, else the
/// position `json5` reports, which is 0-based in both line and column.
fn locate(bytes: &[u8], error: &json5::Error) -> Option<Location> {
    use json5::ErrorCode::{
        EofParsingArray, EofParsingBool, EofParsingComment, EofParsingEscapeSequence,
        EofParsingIdentifier, EofParsingNull, EofParsingNumber, EofParsingObject, EofParsingString,
        EofParsingValue,
    };

    if matches!(
        error.code(),
        Some(
            EofParsingArray
                | EofParsingBool
                | EofParsingComment
                | EofParsingEscapeSequence
                | EofParsingIdentifier
                | EofParsingNull
                | EofParsingNumber
                | EofParsingObject
                | EofParsingString
                | EofParsingValue
        )
    ) {
        return Some(json5_location(bytes));
    }

    error
        .position()
        .and_then(|position| Location::new(position.line + 1, position.column + 1))
}

/// The location just past `prefix`, counting lines the way JSON5 does: LF, CR, CRLF as one
/// break, U+2028 and U+2029 each end a line. The column counts characters, as
/// [`Location::of_offset`] does.
///
/// `prefix` is the input up to the error, so it ends on a character boundary.
fn json5_location(prefix: &[u8]) -> Location {
    let mut line = 1;
    let mut column = 1;
    let mut index = 0;

    while let Some(&byte) = prefix.get(index) {
        let is_separator = matches!(
            prefix.get(index..index + 3),
            Some([0xE2, 0x80, 0xA8 | 0xA9])
        );
        let is_crlf = byte == b'\r' && prefix.get(index + 1) == Some(&b'\n');

        if is_separator {
            index += 2;
        } else if is_crlf {
            index += 1;
        }

        if is_separator || is_crlf || matches!(byte, b'\n' | b'\r') {
            line += 1;
            column = 1;
        } else if byte & 0xC0 != 0x80 {
            column += 1;
        }

        index += 1;
    }

    Location { line, column }
}
