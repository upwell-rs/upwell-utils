//! The serde formats, each behind a feature of the same name.

#[cfg(feature = "cbor")]
mod cbor;
#[cfg(all(
    test,
    any(
        all(feature = "json", feature = "float_roundtrip"),
        feature = "cbor",
        feature = "form",
        feature = "json5",
        feature = "msgpack",
        feature = "postcard",
        feature = "ron",
        feature = "sonic-rs",
        feature = "toml",
        feature = "xml",
        feature = "yaml"
    )
))]
mod float_sweep;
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
