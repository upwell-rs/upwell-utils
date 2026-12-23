//! A value written over a bare `None` in a map. The `None` says only that the map's values are
//! optional, not what goes inside them, so the new value is written like the other values of
//! the map: `Some(Slow)` beside `Some(Fast)`, and bare beside bare values, which read as an
//! option only under `implicit_some` and otherwise make the `None` a variant of their enum. A
//! struct field's `None` has no siblings of its type, so a value over it is written like the
//! `None`: inside `Some(…)`, as the file shows nothing of it.

use super::document::Walk;
use super::form::{Form, Place, entry_form};
use super::locate::{Style, Table, Value as Located};
use super::shape::Shape;

/// How a value replacing `old`, the value of an entry of `table`, is written: like `old`, or,
/// over a bare `None` in a map, like the map's other values (see [`over_none`]).
pub(super) fn entry_replacing(walk: &Walk<'_>, table: &Table, old: Located) -> Form {
    let place = Place::of(table.style);

    match table.style {
        Style::Map => over_none(walk, old, place, || entry_form(walk, table)),
        Style::Struct => Form::like(old, place),
    }
}

/// How a value replacing `old`, held in `place`, is written: in the form `siblings` gives when
/// `old` is a bare `None` and the form says more than a `None` does; like `old` otherwise. A
/// null is written `None` in either.
pub(super) fn over_none(
    walk: &Walk<'_>,
    old: Located,
    place: Place,
    siblings: impl FnOnce() -> Form,
) -> Form {
    if !matches!(Shape::of(walk, old), Shape::None) {
        return Form::like(old, place);
    }

    let form = siblings();
    let gives_form = form.kin.is_some()
        || form
            .like
            .is_some_and(|like| !matches!(Shape::of(walk, like), Shape::None));

    if gives_form {
        form
    } else {
        Form::like(old, place)
    }
}
