//! Writing a value over an existing one, so that what read the old value as its type reads the
//! new one too: in the old value's form ([`form`](super::form)), and inside its `Some(…)`.

use std::borrow::Cow;
use std::ops::Range;

use super::document::Walk;
use super::form::{Form, Place};
use super::locate::Value as Located;
use super::shape::Shape;
use crate::FormatError;
use crate::edit::Value;

/// New text for a byte range of the document, and what it reads back as.
pub(super) struct Replacement<'v> {
    pub(super) range: Range<usize>,
    pub(super) text: String,
    pub(super) reads: Cow<'v, Value>,
}

/// The replacement that sets `old`, a value held in `place`, to `value`, or `None` when `old`
/// already holds it.
///
/// A value inside `Some(…)` is replaced inside it, unless the new value is a null, which writes
/// `None`. Anything else is written like `old`: a unit variant holds the string of its own
/// name, and only `None` and `()` hold a null, never a `Some(…)`, whatever it holds.
pub(super) fn replacement<'v>(
    walk: &Walk<'_>,
    old: Located,
    value: &'v Value,
    place: Place,
) -> Result<Option<Replacement<'v>>, FormatError> {
    let shape = Shape::of(walk, old);

    if let (Shape::Some(inner), false) = (&shape, matches!(value, Value::Null)) {
        return replacement(walk, *inner, value, place);
    }

    if held(walk, &shape, value) {
        return Ok(None);
    }

    let range = walk.readable(walk.structure.span(old))?;
    let indent = walk.readable(walk.layout.indent(range.start))?;
    let form = Form {
        like: Some(old),
        place,
    };
    let written = walk.write(value, form, indent)?;

    Ok(Some(Replacement {
        range,
        text: written.text,
        reads: written.reads,
    }))
}

/// Whether a value of `shape` at the walk's path already holds `value`.
fn held(walk: &Walk<'_>, shape: &Shape<'_>, value: &Value) -> bool {
    match (shape, value) {
        (Shape::Variant(name), Value::Str(text)) => name == text,
        (Shape::Variant(_) | Shape::Some(_), _) => false,
        _ => walk.holds(value),
    }
}
