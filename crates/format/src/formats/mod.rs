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

/// The error builders the serde formats share, compiled when any of them is.
#[cfg(any(
    feature = "json",
    feature = "toml",
    feature = "yaml",
    feature = "postcard"
))]
mod support {
    use crate::{FormatError, FormatId, Location};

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
        let error = FormatError::syntax(format).with_source(source);

        match location {
            Some(location) => error.with_location(location),
            None => error,
        }
    }

    /// A data error in `format` that keeps `source`.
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
        let error = data_from(format, source);

        match location {
            Some(location) => error.with_location(location),
            None => error,
        }
    }
}

#[cfg(all(
    test,
    any(
        feature = "json",
        feature = "toml",
        feature = "yaml",
        feature = "postcard"
    )
))]
mod tests;
