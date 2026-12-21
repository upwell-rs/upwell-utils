//! Writing a value over an existing one, so that what read the old value as its type reads the
//! new one too: inside a `Some(…)`, as `Some(…)` over a `None`, as a name over a unit variant and
//! as a character over a character.

use std::ops::Range;

use super::document::Walk;
use super::lex::Kind;
use super::locate::{Structure, Value as Located};
use super::write::{char_literal, is_name, variant};
use crate::FormatError;
use crate::edit::Value;

/// The extension under which a bare value reads as `Some` of it.
const IMPLICIT_SOME: &str = "implicit_some";

/// What `ron` reads a unit variant as: a null.
static NULL: Value = Value::Null;

/// What an existing value's text is, as far as writing over it goes.
#[derive(Clone, Copy)]
enum Shape<'a> {
    /// `Some(…)`, and what it holds.
    Some(Located),
    /// `None`.
    None,
    /// A bare name, such as a unit variant, without its `r#`.
    Variant(&'a str),
    /// A character literal.
    Char,
    /// Anything else.
    Other,
}

/// New text for a byte range of the document, and what it reads back as.
pub(super) struct Replacement<'v> {
    pub(super) range: Range<usize>,
    pub(super) text: String,
    pub(super) reads: &'v Value,
}

/// The replacement that sets `old` to `value`, or `None` when `old` already holds it.
///
/// A value inside `Some(…)` is replaced inside it, unless the new value is a null, which writes
/// `None`. A value over `None` is written as `Some(…)`, unless the document enables
/// `implicit_some`. A string that is a plain name is written bare over a unit variant, which
/// holds the string of its own name, and a keyword or a name only a raw identifier can hold as
/// `r#name`; a one-character string over a character is a character. Only `None` and `()` hold
/// a null: a `Some(…)` never does, whatever it holds.
pub(super) fn replacement<'v>(
    walk: &Walk<'_>,
    old: Located,
    value: &'v Value,
) -> Result<Option<Replacement<'v>>, FormatError> {
    let shape = shape(&walk.structure, old);

    if let (Shape::Some(inner), false) = (shape, matches!(value, Value::Null)) {
        return replacement(walk, inner, value);
    }

    if held(walk, shape, value) {
        return Ok(None);
    }

    let range = walk.readable(walk.structure.span(old))?;
    let indent = walk.readable(walk.layout.indent(range.start))?;
    let (text, reads) = match written_as_old(walk, shape, value, indent)? {
        Some(written) => written,
        None => (walk.render(value, indent)?, value),
    };

    Ok(Some(Replacement { range, text, reads }))
}

/// What the text of `value` is.
fn shape<'a>(structure: &Structure<'a>, value: Located) -> Shape<'a> {
    if let Some(inner) = structure.some_inner(value) {
        return Shape::Some(inner);
    }

    match structure.single(value) {
        Some((Kind::Ident, "None")) => Shape::None,
        Some((Kind::Ident, text)) => match text.strip_prefix("r#") {
            Some(raw) => Shape::Variant(raw),
            None if is_name(text) => Shape::Variant(text),
            None => Shape::Other,
        },
        Some((Kind::Char, text)) if text.starts_with('\'') => Shape::Char,
        _ => Shape::Other,
    }
}

/// Whether a value of `shape` at the walk's path already holds `value`.
fn held(walk: &Walk<'_>, shape: Shape<'_>, value: &Value) -> bool {
    match (shape, value) {
        (Shape::Variant(name), Value::Str(text)) => name == text,
        (Shape::Variant(_) | Shape::Some(_), _) => false,
        _ => walk.holds(value),
    }
}

/// `value` written in the form of a value of `shape`, and what it reads back as, or `None`
/// when it is written as `ron` writes it.
fn written_as_old<'v>(
    walk: &Walk<'_>,
    shape: Shape<'_>,
    value: &'v Value,
    indent: &str,
) -> Result<Option<(String, &'v Value)>, FormatError> {
    let written = match (shape, value) {
        (Shape::None, _) if !walk.structure.enables(IMPLICIT_SOME) => {
            Some((format!("Some({})", walk.render(value, indent)?), value))
        }
        (Shape::Variant(_), Value::Str(text)) => variant(text).map(|name| (name, &NULL)),
        (Shape::Char, Value::Str(text)) => char_literal(text).map(|literal| (literal, value)),
        _ => None,
    };

    Ok(written)
}
