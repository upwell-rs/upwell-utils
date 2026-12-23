//! Writing a value over an existing one, so that what read the old value as its type reads the
//! new one too: in the old value's form ([`form`](super::form)), and inside its `Some(…)`.

use std::borrow::Cow;
use std::ops::Range;

use super::document::Walk;
use super::form::Form;
use super::locate::Value as Located;
use super::read::{find, same};
use super::shape::Shape;
use crate::FormatError;
use crate::edit::Value;

/// New text for a byte range of the document, and what it reads back as.
pub(super) struct Replacement<'v> {
    pub(super) range: Range<usize>,
    pub(super) text: String,
    pub(super) reads: Cow<'v, Value>,
}

/// The replacement that sets `old` to `value`, written in `form`, or `None` when `old` already
/// holds it.
///
/// A value inside `Some(…)` is replaced inside it, like what it holds, unless the new value is a
/// null, which writes `None`. Anything else is written in `form`, which is like `old` but over a
/// bare `None` in a map (see [`over_none`](super::over_none)): a unit variant holds the string of
/// its own name, and only `None` and `()` hold a null, never a `Some(…)`, whatever it holds.
pub(super) fn replacement<'v>(
    walk: &Walk<'_>,
    old: Located,
    value: &'v Value,
    form: Form,
) -> Result<Option<Replacement<'v>>, FormatError> {
    let shape = Shape::of(walk, old);

    if let (Shape::Some(inner), false) = (&shape, matches!(value, Value::Null)) {
        return replacement(walk, *inner, value, Form::like(*inner, form.place));
    }

    if held(walk, &shape, value) {
        return Ok(None);
    }

    let range = walk.readable(walk.structure.span(old))?;
    let indent = walk.readable(walk.layout.indent(range.start))?;
    let written = walk.write(value, form, indent)?;

    Ok(Some(Replacement {
        range,
        text: written.text,
        reads: written.reads,
    }))
}

/// Whether a value of `shape` at the walk's path already holds `value`.
fn held(walk: &Walk<'_>, shape: &Shape<'_>, value: &Value) -> bool {
    walk.tree().is_some_and(|document| {
        find(&document, walk.path).is_some_and(|read| holds(walk, shape, read, value))
    })
}

/// Whether a value of `shape`, which reads as `read`, holds `value`, all the way down: a unit
/// variant holds the string of its name, `Some(…)` what it holds but never a null, a table the
/// map of the same keys, in order, each held by its own entry, and a list or a tuple the list of
/// as many items, each held by its own item. Anything else holds what it reads as.
pub(super) fn holds(walk: &Walk<'_>, shape: &Shape<'_>, read: &Value, value: &Value) -> bool {
    let within = |located: Located, read: &Value, value: &Value| {
        holds(walk, &Shape::of(walk, located), read, value)
    };

    match (shape, read, value) {
        (Shape::Some(_), _, Value::Null) => false,
        (Shape::Some(inner), ..) => within(*inner, read, value),
        (Shape::Variant(name), _, Value::Str(text)) => name == text,
        (Shape::Variant(_), ..) => false,
        (Shape::Table(table), Value::Map(reads), Value::Map(entries)) => {
            reads.len() == entries.len()
                && reads
                    .iter()
                    .zip(entries)
                    .all(|((key, read), (name, value))| {
                        key == name
                            && table
                                .entry(key)
                                .is_some_and(|entry| within(entry.value, read, value))
                    })
        }
        (Shape::Seq(items) | Shape::Tuple(_, items), Value::Seq(reads), Value::Seq(values)) => {
            items.len() == reads.len()
                && reads.len() == values.len()
                && items
                    .iter()
                    .zip(reads.iter().zip(values))
                    .all(|(item, (read, value))| within(*item, read, value))
        }
        _ => same(read, value),
    }
}
