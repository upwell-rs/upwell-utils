//! Whether siblings are written alike all the way down, so that one of them can stand for the
//! form of the others: the same `Some(…)`s, names and keys at every level. A unit variant is
//! alike whatever its name, since the value written supplies it.

use super::document::Walk;
use super::form::{Form, Place};
use super::kin::Kin;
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

/// How a new value among `siblings` is written, held in `place`, where a bare `None` gives no
/// form when any sibling is something else: like the first when they are all written alike all
/// the way down; as an anonymous struct, `(x: 5)`, inside the same
/// `Some(…)`s, with each field like that field in the siblings that have it (see [`Kin`]), when
/// they are all anonymous structs that differ in their fields; and like nothing otherwise.
pub(super) fn siblings(
    walk: &Walk<'_>,
    siblings: impl IntoIterator<Item = Located>,
    place: Place,
) -> Form {
    let siblings = formed(walk, siblings.into_iter().collect());

    if let Some((like, _)) = alike(walk, siblings.iter().copied()) {
        return Form::like(like, place);
    }

    match anonymous(walk, &siblings) {
        Some(somes) => Form {
            kin: Some(Kin {
                somes,
                structs: siblings.into(),
            }),
            ..Form::fresh(Place::Struct)
        },
        None => Form::fresh(place),
    }
}

/// `values` without the bare `None`s, which say only that a value is optional, unless nothing
/// else is left.
fn formed(walk: &Walk<'_>, values: Vec<Located>) -> Vec<Located> {
    let some: Vec<Located> = values
        .iter()
        .copied()
        .filter(|value| !matches!(Shape::of(walk, *value), Shape::None))
        .collect();

    if some.is_empty() { values } else { some }
}

/// How many `Some(…)`s all of `values` are inside, when they are anonymous structs under as many.
fn anonymous(walk: &Walk<'_>, values: &[Located]) -> Option<usize> {
    let (first, rest) = values.split_first()?;
    let (somes, base) = signature(walk, *first);
    let shared = (somes, Base::Struct(None));

    (base == shared.1 && rest.iter().all(|value| signature(walk, *value) == shared))
        .then_some(somes)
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
pub(super) fn inside<'a>(walk: &Walk<'a>, value: Located) -> Shape<'a> {
    let mut shape = Shape::of(walk, value);

    while let Shape::Some(inner) = shape {
        shape = Shape::of(walk, inner);
    }

    shape
}
