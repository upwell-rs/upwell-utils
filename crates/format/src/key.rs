//! Looking a format up by id, extension or media type.

use crate::Format;

/// What a lookup names a format by.
///
/// - [`Key::Id`] matches a format's [`ID`](Format::ID) exactly.
/// - [`Key::Extension`] matches one of its [`EXTENSIONS`](Format::EXTENSIONS) exactly, without
///   the dot.
/// - [`Key::MediaType`] matches one of its [`MEDIA_TYPES`](Format::MEDIA_TYPES) on the essence:
///   the part before any `;`, trimmed, compared ignoring ASCII case. Parameters such as
///   `charset=utf-8` are ignored.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub enum Key<'a> {
    /// A format id.
    Id(&'a str),
    /// A file extension without the dot.
    Extension(&'a str),
    /// A media type, with or without parameters.
    MediaType(&'a str),
}

impl Key<'_> {
    /// Whether format `F` claims this key.
    #[must_use]
    pub fn matches<F: Format>(&self) -> bool {
        self.claimed_by(F::ID.as_str(), F::EXTENSIONS, F::MEDIA_TYPES)
    }

    /// Whether a format with this `id`, these `extensions` and these `media_types` claims the
    /// key.
    pub(crate) fn claimed_by(&self, id: &str, extensions: &[&str], media_types: &[&str]) -> bool {
        match *self {
            Key::Id(found) => id == found,
            Key::Extension(extension) => extensions.contains(&extension),
            Key::MediaType(media_type) => media_types
                .iter()
                .any(|candidate| media_type_matches(candidate, media_type)),
        }
    }
}

/// The essence of a media type: the part before any `;`, trimmed.
///
/// `"Application/JSON; charset=utf-8"` has the essence `"Application/JSON"`. The case is kept;
/// compare with [`media_type_matches`].
#[must_use]
pub fn media_type_essence(media_type: &str) -> &str {
    media_type
        .split_once(';')
        .map_or(media_type, |(essence, _)| essence)
        .trim()
}

/// Whether two media types have the same essence, ignoring ASCII case and parameters.
#[must_use]
pub fn media_type_matches(left: &str, right: &str) -> bool {
    media_type_essence(left).eq_ignore_ascii_case(media_type_essence(right))
}

#[cfg(test)]
mod tests;
