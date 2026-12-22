//! The error builders and text helpers the serde formats share.

use crate::{FormatError, FormatId, Location};

/// `error` with `location`, when there is one.
fn located(error: FormatError, location: Option<Location>) -> FormatError {
    match location {
        Some(location) => error.with_location(location),
        None => error,
    }
}

/// A syntax error in `format`, located when the parser gives a position.
#[allow(
    dead_code,
    reason = "only the formats that locate syntax errors use it"
)]
pub(super) fn syntax_at(
    format: FormatId,
    location: Option<Location>,
    source: impl std::error::Error + Send + Sync + 'static,
) -> FormatError {
    located(FormatError::syntax(format).with_source(source), location)
}

/// A data error in `format` that keeps `source`.
#[allow(
    dead_code,
    reason = "only the formats that decode or encode with it use it"
)]
pub(super) fn data_from(
    format: FormatId,
    source: impl std::error::Error + Send + Sync + 'static,
) -> FormatError {
    FormatError::data(format).with_source(source)
}

/// A data error in `format` that keeps `source`, located when the parser gives a position.
#[allow(dead_code, reason = "only the formats that locate data errors use it")]
pub(super) fn data_at(
    format: FormatId,
    location: Option<Location>,
    source: impl std::error::Error + Send + Sync + 'static,
) -> FormatError {
    located(data_from(format, source), location)
}

/// The reason of the error for input nested past a depth limit. It names no number, since
/// the limit differs between parsers.
#[allow(dead_code, reason = "only the formats with a depth limit use it")]
const TOO_DEEP: &str = "nesting is too deep";

/// The source of the error for input nested past a depth limit.
#[allow(dead_code, reason = "only the formats with a depth limit use it")]
#[derive(Debug)]
struct NestingTooDeep;

impl std::fmt::Display for NestingTooDeep {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(TOO_DEEP)
    }
}

impl std::error::Error for NestingTooDeep {}

/// A syntax error in `format` for input nested past a depth limit, located when the parser
/// gives a position.
#[allow(dead_code, reason = "only the formats with a depth limit use it")]
pub(super) fn too_deep(format: FormatId, location: Option<Location>) -> FormatError {
    syntax_at(format, location, NestingTooDeep).with_reason(TOO_DEEP)
}

/// The location of byte `offset` in binary input: line 1, and the offset plus 1 as the
/// column. Binary input has no lines or characters, so [`Location::of_offset`] does not fit.
#[allow(dead_code, reason = "only the binary formats locate errors by byte")]
pub(super) fn byte_location(offset: usize) -> Option<Location> {
    Location::new(1, offset.checked_add(1)?)
}

/// The reason of the error for input that goes on after the value.
#[allow(dead_code, reason = "only the binary formats check for trailing input")]
const TRAILING: &str = "input continues after the value";

/// The source of the error for input that goes on after the value.
#[allow(dead_code, reason = "only the binary formats check for trailing input")]
#[derive(Debug)]
struct TrailingInput;

impl std::fmt::Display for TrailingInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(TRAILING)
    }
}

impl std::error::Error for TrailingInput {}

/// A syntax error in binary `format` when `rest`, the input left after the value, is not
/// empty.
///
/// `rest` must be a suffix of `bytes`; the error is located at the [`byte_location`] where
/// it starts.
#[allow(dead_code, reason = "only the binary formats check for trailing input")]
pub(super) fn reject_trailing(
    format: FormatId,
    bytes: &[u8],
    rest: &[u8],
) -> Result<(), FormatError> {
    if rest.is_empty() {
        return Ok(());
    }

    let offset = bytes.len() - rest.len();

    Err(syntax_at(format, byte_location(offset), TrailingInput).with_reason(TRAILING))
}

/// `bytes` as text, or else a syntax error in `format` located at the first byte that is not
/// UTF-8.
#[allow(dead_code, reason = "only the text formats that read a `str` use it")]
pub(super) fn utf8(format: FormatId, bytes: &[u8]) -> Result<&str, FormatError> {
    std::str::from_utf8(bytes).map_err(|error| {
        let location = Location::of_offset(bytes, error.valid_up_to());

        syntax_at(format, Some(location), error)
    })
}

/// The character location of a JSON parser's 1-based `line` and byte `column`.
///
/// The column is the 1-based byte the parser stopped at, so the location is the character that
/// byte belongs to. A column of 0, which a parser leaves for empty input, is the start of the
/// line.
#[allow(
    dead_code,
    reason = "only the JSON parsers report a line and a byte column"
)]
pub(super) fn locate_line_column(bytes: &[u8], line: usize, column: usize) -> Location {
    let line_start: usize = bytes
        .split_inclusive(|&b| b == b'\n')
        .take(line - 1)
        .map(<[u8]>::len)
        .sum();

    Location::of_offset(bytes, line_start + column.saturating_sub(1))
}
