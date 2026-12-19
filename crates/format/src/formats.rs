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
use crate::{FormatError, FormatId, Location};

/// A syntax error in `format`, located when the parser gives a 1-based position.
#[cfg(any(feature = "json", feature = "toml", feature = "yaml"))]
fn syntax_at(
    format: FormatId,
    position: Option<(usize, usize)>,
    source: impl std::error::Error + Send + Sync + 'static,
) -> FormatError {
    let error = FormatError::syntax(format).with_source(source);

    match position {
        Some((line, column)) => error.with_location(Location { line, column }),
        None => error,
    }
}

#[cfg(test)]
mod tests;
