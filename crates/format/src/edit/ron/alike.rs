//! Whether siblings are written alike all the way down, so that one of them can stand for the
//! form of the others: the same `Some(…)`s, names and keys at every level. A unit variant is
//! alike whatever its name, since the value written supplies it.

use super::document::Walk;
use super::locate::{Style, Table, Value as Located};
use super::shape::{Base, Shape, signature};

/// The first of `values` and how it is written, when they are all written alike all the way
/// down; `None` when there are none or they differ.
pub(super) fn alike<'a>(
    walk: &Walk<'a>,
    values: impl IntoIterator<Item = Located>,
) -> Option<(Located, (usize, Base<'a>))> {
    let mut values = values.into_iter();
    let first = values.next()?;

    values
        .all(|value| deep(walk, first, value))
        .then(|| (first, signature(walk, first)))
}

/// Whether every one of `values` is written like the first, all the way down.
fn uniform(walk: &Walk<'_>, values: impl IntoIterator<Item = Located>) -> bool {
    let mut values = values.into_iter();

    values
        .next()
        .is_none_or(|first| values.all(|value| deep(walk, first, value)))
}

/// Whether `left` and `right` are written alike all the way down.
fn deep(walk: &Walk<'_>, left: Located, right: Located) -> bool {
    signature(walk, left) == signature(walk, right)
        && match (inside(walk, left), inside(walk, right)) {
            (Shape::Seq(left), Shape::Seq(right)) => {
                left.is_empty() == right.is_empty() && uniform(walk, left.into_iter().chain(right))
            }
            (Shape::Tuple(_, left), Shape::Tuple(_, right)) => {
                left.len() == right.len()
                    && left
                        .into_iter()
                        .zip(right)
                        .all(|(left, right)| deep(walk, left, right))
            }
            (Shape::Table(left), Shape::Table(right)) => tables(walk, &left, &right),
            _ => true,
        }
}

/// Whether the tables `left` and `right`, both structs or both maps, are written alike: structs
/// with the same fields, in order, and maps whose values are all alike.
fn tables(walk: &Walk<'_>, left: &Table, right: &Table) -> bool {
    if left.style == Style::Map {
        let values = |table: &Table| {
            table
                .entries
                .iter()
                .map(|entry| entry.value)
                .collect::<Vec<_>>()
        };

        return left.entries.is_empty() == right.entries.is_empty()
            && uniform(walk, values(left).into_iter().chain(values(right)));
    }

    left.entries.len() == right.entries.len()
        && left
            .entries
            .iter()
            .zip(&right.entries)
            .all(|(left, right)| left.name == right.name && deep(walk, left.value, right.value))
}

/// The shape of `value` under its `Some(…)`s.
fn inside<'a>(walk: &Walk<'a>, value: Located) -> Shape<'a> {
    let mut shape = Shape::of(walk, value);

    while let Shape::Some(inner) = shape {
        shape = Shape::of(walk, inner);
    }

    shape
}
