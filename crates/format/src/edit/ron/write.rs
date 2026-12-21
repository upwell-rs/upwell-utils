//! A [`Value`] as the RON text an edit writes: `ron`'s pretty form, with a null as `None`, and
//! the text of a scalar written in place of a character, a unit variant or a map key.

use ron::ser::PrettyConfig;

use super::lex::{is_ident, is_raw_ident};
use crate::edit::Value;

/// The identifiers `ron` reads as something other than a name: a boolean, `None`, `Some` or a
/// special float.
pub(super) const KEYWORDS: &[&str] = &[
    "true", "false", "None", "Some", "inf", "inff32", "inff64", "NaN", "NaNf32", "NaNf64",
];

/// `value` as `ron` writes it pretty-printed, or `None` when `ron` cannot write it.
pub(super) fn render(value: &Value) -> Option<String> {
    ron::ser::to_string_pretty(&value.nulls_as_none(), PrettyConfig::default()).ok()
}

/// `text` as a character literal, when it is one character.
pub(super) fn char_literal(text: &str) -> Option<String> {
    let mut chars = text.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return None;
    };

    ron::to_string(&c).ok()
}

/// Whether `text` is a plain identifier that `ron` reads as a name, such as a unit variant's.
pub(super) fn is_name(text: &str) -> bool {
    is_ident(text) && !KEYWORDS.contains(&text)
}

/// `name` as the identifier of a unit variant: bare when it is a plain name, raw (`r#name`) when
/// it is a keyword or holds characters only a raw identifier can, and `None` when no
/// identifier is `name`.
pub(super) fn variant(name: &str) -> Option<String> {
    if is_name(name) {
        Some(name.to_string())
    } else if is_raw_ident(name) {
        Some(format!("r#{name}"))
    } else {
        None
    }
}
