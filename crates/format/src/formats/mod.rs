//! The serde formats, each behind a feature of the same name.

#[cfg(feature = "json")]
mod json;
#[cfg(feature = "postcard")]
mod postcard;
#[cfg(feature = "toml")]
mod toml;
#[cfg(feature = "yaml")]
mod yaml;

#[cfg(feature = "json")]
pub use json::Json;
#[cfg(feature = "postcard")]
pub use postcard::Postcard;
#[cfg(feature = "toml")]
pub use toml::Toml;
#[cfg(feature = "yaml")]
pub use yaml::Yaml;

#[cfg(any(feature = "json", feature = "toml", feature = "yaml"))]
use crate::Location;
#[cfg(any(
    feature = "json",
    feature = "toml",
    feature = "yaml",
    feature = "postcard"
))]
use crate::{FormatError, FormatId};

/// A syntax error in `format`, located when the parser gives a position.
#[cfg(any(feature = "json", feature = "toml", feature = "yaml"))]
fn syntax_at(
    format: FormatId,
    location: Option<Location>,
    source: impl std::error::Error + Send + Sync + 'static,
) -> FormatError {
    let error = FormatError::syntax(format).with_source(source);

    match location {
        Some(location) => error.with_location(location),
        None => error,
    }
}

/// A data error in `format` that keeps `source`.
#[cfg(any(
    feature = "json",
    feature = "toml",
    feature = "yaml",
    feature = "postcard"
))]
fn data_from(
    format: FormatId,
    source: impl std::error::Error + Send + Sync + 'static,
) -> FormatError {
    FormatError::data(format).with_source(source)
}

/// The 1-based line and column of the byte `offset` in `bytes`, counting the column in characters.
#[cfg(any(feature = "json", feature = "toml"))]
fn location_at(bytes: &[u8], offset: usize) -> Location {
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

    Location { line, column }
}

#[cfg(test)]
mod tests;
