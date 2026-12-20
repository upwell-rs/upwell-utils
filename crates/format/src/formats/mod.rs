//! The serde formats, each behind a feature of the same name.

#[cfg(all(
    test,
    any(
        all(feature = "json", feature = "float_roundtrip"),
        feature = "json5",
        feature = "postcard",
        feature = "ron",
        feature = "sonic-rs",
        feature = "toml",
        feature = "yaml"
    )
))]
mod float_sweep;
#[cfg(feature = "cbor")]
mod cbor;
#[cfg(feature = "form")]
mod form;
#[cfg(feature = "json")]
mod json;
#[cfg(feature = "json5")]
mod json5;
#[cfg(feature = "msgpack")]
mod msgpack;
#[cfg(feature = "postcard")]
mod postcard;
mod pretty;
#[cfg(feature = "ron")]
mod ron;
#[cfg(feature = "sonic-rs")]
mod sonic;
#[cfg(feature = "toml")]
mod toml;
#[cfg(feature = "xml")]
mod xml;
#[cfg(feature = "yaml")]
mod yaml;

#[cfg(feature = "cbor")]
pub use cbor::Cbor;
#[cfg(feature = "form")]
pub use form::Form;
#[cfg(feature = "json")]
pub use json::Json;
#[cfg(feature = "json5")]
pub use json5::Json5;
#[cfg(feature = "msgpack")]
pub use msgpack::MessagePack;
#[cfg(feature = "postcard")]
pub use postcard::Postcard;
pub use pretty::Pretty;
#[cfg(feature = "ron")]
pub use ron::Ron;
#[cfg(feature = "sonic-rs")]
pub use sonic::SonicJson;
#[cfg(feature = "toml")]
pub use toml::Toml;
#[cfg(feature = "xml")]
pub use xml::Xml;
#[cfg(feature = "yaml")]
pub use yaml::Yaml;

/// The error builders the serde formats share, compiled when any of them is.
#[cfg(any(
    feature = "json",
    feature = "toml",
    feature = "yaml",
    feature = "postcard",
    feature = "json5",
    feature = "ron",
    feature = "sonic-rs",
    feature = "form",
    feature = "cbor",
    feature = "msgpack",
    feature = "xml"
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
