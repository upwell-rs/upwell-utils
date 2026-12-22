//! Which old item a new item of a list is written like: only one that is certain, never one
//! chosen by position.

use super::alike::siblings;
use super::document::{AMBIGUOUS_ITEM, Walk};
use super::form::{Form, Place};
use super::locate::{Style, Value as Located};
use super::read::read;
use super::replace::holds;
use super::shape::Shape;
use crate::FormatError;
use crate::edit::Value;

/// For each of `values`, the new items of a list held in `place`, the form to write it in.
///
/// An old item among `items` that already holds the value gives its form, each old item once and
/// in order; otherwise the old items give the form they share (see [`siblings`]). Otherwise the
/// value is written like nothing, which is refused when that would drop a name an old item
/// carries, such as a variant's; beside anonymous structs, when it would drop one a field of
/// theirs carries (see [`Kin::certain`](super::kin::Kin::certain)).
pub(super) fn likes(
    walk: &Walk<'_>,
    items: &[Located],
    values: &[Value],
    place: Place,
) -> Result<Vec<Form>, FormatError> {
    let reads: Vec<Option<Value>> = items.iter().map(|item| old_read(walk, *item)).collect();
    let shared = siblings(walk, items.iter().copied(), place);
    let mut used = vec![false; items.len()];
    let mut likes = Vec::with_capacity(values.len());

    for value in values {
        let found = items
            .iter()
            .zip(&reads)
            .zip(&used)
            .position(|((item, read), used)| {
                !used
                    && read
                        .as_ref()
                        .is_some_and(|read| holds(walk, &Shape::of(walk, *item), read, value))
            });

        if let Some(slot) = found.and_then(|at| used.get_mut(at)) {
            *slot = true;
        }

        if let Some(old) = found.and_then(|at| items.get(at)) {
            likes.push(Form::like(*old, place));

            continue;
        }

        let certain = match &shared.kin {
            Some(kin) => kin.certain(walk, value),
            None => shared.like.is_some() || !items.iter().any(|item| carries_name(walk, *item)),
        };

        if !certain {
            return Err(walk.shape(AMBIGUOUS_ITEM));
        }

        likes.push(shared.clone());
    }

    Ok(likes)
}

/// What the text of `item` reads as on its own, or `None` when it does not.
fn old_read(walk: &Walk<'_>, item: Located) -> Option<Value> {
    let range = walk.structure.span(item).ok()?;
    let text = walk.layout.slice(range).ok()?;

    read(text).ok()
}

/// Whether `item`, or anything inside it, is written with a name that a value written fresh
/// would not have: a bare unit variant, a named tuple or a named struct.
pub(super) fn carries_name(walk: &Walk<'_>, item: Located) -> bool {
    match Shape::of(walk, item) {
        Shape::Variant(_) => true,
        Shape::Some(inner) => carries_name(walk, inner),
        Shape::Tuple(name, items) => {
            name.is_some() || items.into_iter().any(|item| carries_name(walk, item))
        }
        Shape::Seq(items) => items.into_iter().any(|item| carries_name(walk, item)),
        Shape::Table(table) => {
            (table.style == Style::Struct && walk.structure.name(item).is_some())
                || table
                    .entries
                    .iter()
                    .any(|entry| carries_name(walk, entry.value))
        }
        Shape::None | Shape::Char | Shape::Other => false,
    }
}
