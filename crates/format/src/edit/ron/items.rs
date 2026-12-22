//! Which old item a new item of a list is written like: only one that is certain, never one
//! chosen by position.

use super::alike::alike;
use super::document::{AMBIGUOUS_ITEM, Walk};
use super::locate::{Style, Value as Located};
use super::read::read;
use super::replace::holds;
use super::shape::Shape;
use crate::FormatError;
use crate::edit::Value;

/// For each of `values`, the new items of a list, the old item among `items` to write it like.
///
/// An old item that already holds the value gives its form, each old item once and in order;
/// otherwise, when the old items are all written alike, they give theirs. Otherwise the value is
/// written like nothing, which is refused when that would drop a name an old item carries, such
/// as a variant's.
pub(super) fn likes(
    walk: &Walk<'_>,
    items: &[Located],
    values: &[Value],
) -> Result<Vec<Option<Located>>, FormatError> {
    let reads: Vec<Option<Value>> = items.iter().map(|item| old_read(walk, *item)).collect();
    let shared = alike(walk, items.iter().copied()).map(|(item, _)| item);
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

        let like = found.and_then(|at| items.get(at)).copied().or(shared);

        if like.is_none() && items.iter().any(|item| carries_name(walk, *item)) {
            return Err(walk.shape(AMBIGUOUS_ITEM));
        }

        likes.push(like);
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
fn carries_name(walk: &Walk<'_>, item: Located) -> bool {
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
