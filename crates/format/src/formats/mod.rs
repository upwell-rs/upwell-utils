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
#[cfg(all(feature = "edit", feature = "json5"))]
pub(crate) use json5::MAX_DEPTH as JSON5_DEPTH;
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
mod support;

#[cfg(test)]
pub(crate) mod testing;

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
