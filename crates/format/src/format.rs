//! The format traits.

use crate::{FormatError, FormatId, Limits};

/// A data format: its id, and the file extensions and media types that name it.
///
/// A format is usually a unit struct that implements [`Encode`] and [`Decode`] for the types it
/// handles. The traits carry no state, so a format is chosen by type.
pub trait Format: 'static {
    /// The format's id.
    const ID: FormatId;

    /// The file extensions that name this format, without the dot (`"json"`), matched exactly.
    const EXTENSIONS: &'static [&'static str] = &[];

    /// The media types that name this format (`"application/json"`), matched on the essence,
    /// ignoring case and parameters. For a [lenient](Self::LENIENT) format the first is its own
    /// type and the rest are claimed for reading only: negotiation offers the format only for the
    /// first.
    const MEDIA_TYPES: &'static [&'static str] = &[];

    /// What a document of the format can hold and read back. Defaults to [`Limits::ANY`].
    const LIMITS: Limits = Limits::ANY;

    /// Whether the format reads a superset of what the other formats sharing its names read, as
    /// JSON5 does over JSON.
    ///
    /// A lenient format is preferred for reading and avoided for writing. Negotiation offers it
    /// only for the first of its [media types](Self::MEDIA_TYPES), so it never answers a request
    /// for a stricter type it merely reads.
    const LENIENT: bool = false;

    /// Whether the format is binary rather than text a person can read. The `wire` module's
    /// `Text` and `Binary` rules go by it. Defaults to `false`.
    const BINARY: bool = false;
}

/// Encodes a `T` into bytes in this format.
pub trait Encode<T: ?Sized>: Format {
    /// Encodes `value`.
    ///
    /// # Errors
    ///
    /// Returns a [`FormatError`] when the value cannot be written in this format.
    fn encode(value: &T) -> Result<Vec<u8>, FormatError>;
}

/// Decodes a `T` from bytes in this format.
pub trait Decode<T>: Format {
    /// Decodes a value from `bytes`.
    ///
    /// # Errors
    ///
    /// Returns a [`FormatError`] when the bytes are not valid in this format or do not describe
    /// a `T`. The error never prints the bytes.
    fn decode(bytes: &[u8]) -> Result<T, FormatError>;
}
