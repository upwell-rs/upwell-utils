//! A [`Value`] as the RON text an edit writes: `ron`'s pretty form, with a null as `None`, and
//! the text of a scalar written in place of a character, a unit variant or a map key.

use ron::ser::PrettyConfig;

use super::lex::{is_ident_continue, is_ident_start};
use crate::edit::Value;

/// The identifiers `ron` reads as something other than a name: a boolean, `None`, `Some` or a
/// special float.
const KEYWORDS: &[&str] = &[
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
    text.chars().next().is_some_and(is_ident_start)
        && text.chars().all(is_ident_continue)
        && !KEYWORDS.contains(&text)
}
