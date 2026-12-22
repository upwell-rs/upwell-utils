//! The dialects of the JSON family: what each of `Json`, `SonicJson` and `Json5` writes, and the
//! [`Edit`] impl that opens a [`JsonDocument`] for it.

use super::JsonDocument;
use crate::edit::Edit;
use crate::{Format, FormatError, FormatId, Limits};

/// How a dialect writes a new key.
#[derive(Clone, Copy)]
pub(super) enum Keys {
    /// In double quotes, as JSON requires.
    AlwaysQuoted,
    /// In the style of its siblings' keys, as JSON5 allows.
    LikeSiblings,
}

/// What one format of the JSON family writes. Every dialect reads the lenient syntax.
pub(super) struct Dialect {
    /// The format, for errors.
    pub(super) format: FormatId,
    /// What the format writes.
    pub(super) limits: Limits,
    /// How a new key is written.
    pub(super) keys: Keys,
}

/// Defines the dialect `$dialect` of `$format` and implements [`Edit`] for it, behind `$feature`.
macro_rules! dialect {
    ($feature:literal, $format:ty, $dialect:ident, $limits:expr, $keys:expr, $writes:literal) => {
        #[cfg(feature = $feature)]
        static $dialect: Dialect = Dialect {
            format: <$format>::ID,
            limits: $limits,
            keys: $keys,
        };

        #[doc = concat!(
            "Edits the document in place with `jsonc-parser`, keeping its comments, key order and layout, and writing ",
            $writes,
            "."
        )]
        #[cfg(feature = $feature)]
        impl Edit for $format {
            type Document = JsonDocument;

            fn open(text: &str) -> Result<Self::Document, FormatError> {
                JsonDocument::open(text, &$dialect)
            }
        }
    };
}

dialect!(
    "json",
    crate::Json,
    JSON,
    crate::Json::LIMITS,
    Keys::AlwaysQuoted,
    "strict JSON"
);
dialect!(
    "sonic-rs",
    crate::SonicJson,
    SONIC,
    crate::SonicJson::LIMITS,
    Keys::AlwaysQuoted,
    "strict JSON"
);
dialect!(
    "json5",
    crate::Json5,
    JSON5,
    crate::Json5::LIMITS.with_integral_floats(true),
    Keys::LikeSiblings,
    "JSON5"
);
