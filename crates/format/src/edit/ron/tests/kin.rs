//! A new anonymous struct beside anonymous structs with different fields: each field written
//! like that field in the siblings that have it, when they agree, and a null written `None`.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::lists::assert_value_refused;
use super::support::{int, set};
use super::typed::{Field, Mode, set_typed};
use crate::edit::Value;
use crate::edit::testing::{map, string};

/// A struct with a required and an optional field.
#[derive(Debug, PartialEq, Deserialize)]
pub(super) struct Xy {
    x: u8,
    y: Option<u8>,
}

/// A struct with an optional field and a nested struct with one of its own.
#[derive(Debug, PartialEq, Deserialize)]
struct Nested {
    x: u8,
    y: Option<u8>,
    inner: Pq,
}

/// The `inner` of a [`Nested`].
#[derive(Debug, PartialEq, Deserialize)]
struct Pq {
    p: u8,
    q: Option<u8>,
}

/// A struct with an optional field and a unit variant.
#[derive(Debug, PartialEq, Deserialize)]
struct Moded {
    x: u8,
    y: Option<u8>,
    m: Mode,
}

/// `Xy { x, y }`.
pub(super) fn xy(x: u8, y: Option<u8>) -> Xy {
    Xy { x, y }
}

/// `{x: x, y: y}`, or `{x: x}` without `y`.
pub(super) fn x_y(x: i128, y: Option<i128>) -> Value {
    let mut entries = vec![("x", int(x))];

    if let Some(y) = y {
        entries.push(("y", int(y)));
    }

    map(entries)
}

/// A map of `Some`s of anonymous structs whose fields differ.
const SOME_KIN: &str = "(value: {\"a\": Some((x: 1)), \"b\": Some((x: 2, y: Some(3)))})";

/// `a` and `b` of [`SOME_KIN`], and `c`.
fn some_kin(c: Option<Xy>) -> Field<BTreeMap<String, Option<Xy>>> {
    Field {
        value: BTreeMap::from([
            ("a".to_string(), Some(xy(1, None))),
            ("b".to_string(), Some(xy(2, Some(3)))),
            ("c".to_string(), c),
        ]),
    }
}

#[test]
fn a_null_map_entry_beside_somes_of_kin_is_none() {
    let written = set_typed(SOME_KIN, "value.c", Value::Null, &some_kin(None));

    assert!(written.contains("\"c\": None"), "{written}");
}

#[test]
fn a_null_entry_of_a_map_set_over_somes_of_kin_is_none() {
    let value = map(vec![
        ("a", x_y(1, None)),
        ("b", x_y(2, Some(3))),
        ("c", Value::Null),
    ]);
    let written = set_typed(SOME_KIN, "value", value, &some_kin(None));

    assert!(written.contains("\"c\": None"), "{written}");
}

#[test]
fn a_null_list_item_beside_somes_of_kin_is_none() {
    let text = "(value: [Some((x: 1)), Some((x: 2, y: Some(3)))])";
    let value = Value::Seq(vec![x_y(1, None), x_y(2, Some(3)), Value::Null]);
    let expected = Field {
        value: vec![Some(xy(1, None)), Some(xy(2, Some(3))), None],
    };
    let written = set_typed(text, "value", value, &expected);

    assert!(written.contains("None"), "{written}");
}

#[test]
fn a_new_map_entry_writes_an_optional_field_like_the_kin_that_have_it() {
    let text = "(value: {\"a\": (x: 1), \"b\": (x: 2, y: Some(3))})";
    let expected = Field {
        value: BTreeMap::from([
            ("a".to_string(), xy(1, None)),
            ("b".to_string(), xy(2, Some(3))),
            ("c".to_string(), xy(5, Some(6))),
        ]),
    };
    let written = set_typed(text, "value.c", x_y(5, Some(6)), &expected);

    assert!(written.contains("y: Some(6)"), "{written}");
}

#[test]
fn a_new_list_item_writes_an_optional_field_like_the_kin_that_have_it() {
    let text = "(value: [(x: 1), (x: 2, y: Some(3))])";
    let value = Value::Seq(vec![x_y(1, None), x_y(2, Some(3)), x_y(5, Some(6))]);
    let expected = Field {
        value: vec![xy(1, None), xy(2, Some(3)), xy(5, Some(6))],
    };
    let written = set_typed(text, "value", value, &expected);

    assert!(written.contains("y: Some(6)"), "{written}");
}

#[test]
fn a_new_map_entry_beside_somes_of_kin_writes_an_optional_field_like_theirs() {
    let written = set_typed(
        SOME_KIN,
        "value.c",
        x_y(5, Some(6)),
        &some_kin(Some(xy(5, Some(6)))),
    );

    assert!(written.contains("\"c\": Some("), "{written}");
    assert!(written.contains("y: Some(6)"), "{written}");
}

#[test]
fn a_new_map_entry_writes_the_fields_of_nested_kin_like_theirs() {
    let text = "(value: {\"a\": (x: 1, inner: (p: 1)), \
                \"b\": (x: 2, y: Some(3), inner: (p: 2, q: Some(4)))})";
    let inner = map(vec![("p", int(6)), ("q", int(7))]);
    let value = map(vec![("x", int(5)), ("inner", inner)]);
    let expected = Field {
        value: BTreeMap::from([
            (
                "a".to_string(),
                Nested {
                    x: 1,
                    y: None,
                    inner: Pq { p: 1, q: None },
                },
            ),
            (
                "b".to_string(),
                Nested {
                    x: 2,
                    y: Some(3),
                    inner: Pq { p: 2, q: Some(4) },
                },
            ),
            (
                "c".to_string(),
                Nested {
                    x: 5,
                    y: None,
                    inner: Pq { p: 6, q: Some(7) },
                },
            ),
        ]),
    };
    let written = set_typed(text, "value.c", value, &expected);

    assert!(written.contains("q: Some(7)"), "{written}");
}

#[test]
fn a_new_map_entry_writes_a_field_of_unit_variants_as_one() {
    let text = "(value: {\"a\": (x: 1, m: Fast), \"b\": (x: 2, y: Some(3), m: Slow)})";
    let value = map(vec![("x", int(5)), ("m", string("Off"))]);
    let moded = |x: u8, y: Option<u8>, m: Mode| Moded { x, y, m };
    let expected = Field {
        value: BTreeMap::from([
            ("a".to_string(), moded(1, None, Mode::Fast)),
            ("b".to_string(), moded(2, Some(3), Mode::Slow)),
            ("c".to_string(), moded(5, None, Mode::Off)),
        ]),
    };
    let written = set_typed(text, "value.c", value, &expected);

    assert!(written.contains("m: Off"), "{written}");
}

/// `{x: 5, m: [5, 6]}`, a struct whose `m` the kin below write under different names.
fn named_m() -> Value {
    map(vec![("x", int(5)), ("m", Value::Seq(vec![int(5), int(6)]))])
}

#[test]
fn a_new_list_item_is_refused_when_its_kin_name_a_field_differently() {
    let text = "(value: [(x: 1, m: A(1, 2)), (x: 2, y: Some(3), m: B(3, 4))])";
    let value = Value::Seq(vec![
        map(vec![("x", int(1)), ("m", Value::Seq(vec![int(1), int(2)]))]),
        map(vec![
            ("x", int(2)),
            ("y", int(3)),
            ("m", Value::Seq(vec![int(3), int(4)])),
        ]),
        named_m(),
    ]);

    assert_value_refused(text, &value);
}

#[test]
fn a_new_map_entry_writes_a_field_its_kin_name_differently_like_nothing() {
    let text = "(value: {\"a\": (x: 1, m: A(1, 2)), \"b\": (x: 2, y: Some(3), m: B(3, 4))})";
    let written = set(text, "value.c", named_m());

    assert!(written.contains("\"c\": ("), "{written}");
    assert_eq!(written.matches("A(").count(), 1, "{written}");
    assert_eq!(written.matches("B(").count(), 1, "{written}");
}

#[test]
fn a_null_list_item_beside_somes_of_kin_with_names_is_none() {
    let text = "(value: [Some((x: 1, m: Fast)), Some((x: 2, y: Some(3), m: Slow))])";
    let moded = |x: i128, y: Option<i128>, m: &str| {
        let Value::Map(mut entries) = x_y(x, y) else {
            return Value::Null;
        };

        entries.push(("m".to_string(), string(m)));

        Value::Map(entries)
    };
    let value = Value::Seq(vec![
        moded(1, None, "Fast"),
        moded(2, Some(3), "Slow"),
        Value::Null,
    ]);
    let expected = Field {
        value: vec![
            Some(Moded {
                x: 1,
                y: None,
                m: Mode::Fast,
            }),
            Some(Moded {
                x: 2,
                y: Some(3),
                m: Mode::Slow,
            }),
            None,
        ],
    };

    set_typed(text, "value", value, &expected);
}

/// A map of anonymous structs whose `y` is `None` in one and `Some` in the other.
const NONE_KIN: &str = "(value: {\"a\": (x: 1, y: None), \"b\": (x: 2, y: Some(3))})";

/// `a` and `b` of [`NONE_KIN`], and `c`.
fn none_kin(c: Xy) -> Field<BTreeMap<String, Xy>> {
    Field {
        value: BTreeMap::from([
            ("a".to_string(), xy(1, None)),
            ("b".to_string(), xy(2, Some(3))),
            ("c".to_string(), c),
        ]),
    }
}

#[test]
fn a_new_map_entry_writes_a_field_like_its_kin_that_are_not_none() {
    let written = set_typed(
        NONE_KIN,
        "value.c",
        x_y(5, Some(6)),
        &none_kin(xy(5, Some(6))),
    );

    assert!(written.contains("y: Some(6)"), "{written}");
}

#[test]
fn a_new_map_entry_writes_a_null_field_beside_none_and_some_as_none() {
    let value = map(vec![("x", int(5)), ("y", Value::Null)]);
    let written = set_typed(NONE_KIN, "value.c", value, &none_kin(xy(5, None)));

    assert!(written.contains("y: None"), "{written}");
}

#[test]
fn a_new_list_item_writes_a_field_like_its_kin_that_are_not_none() {
    let text = "(value: [(x: 1, y: None), (x: 2, y: Some(3))])";
    let first = map(vec![("x", int(1)), ("y", Value::Null)]);
    let value = Value::Seq(vec![first, x_y(2, Some(3)), x_y(5, Some(6))]);
    let expected = Field {
        value: vec![xy(1, None), xy(2, Some(3)), xy(5, Some(6))],
    };
    let written = set_typed(text, "value", value, &expected);

    assert!(written.contains("y: Some(6)"), "{written}");
}

#[test]
fn a_new_list_item_beside_a_none_item_is_written_like_the_others() {
    let text = "(value: [Some((x: 1)), None])";
    let value = Value::Seq(vec![x_y(1, None), Value::Null, x_y(5, None)]);
    let expected = Field {
        value: vec![Some(X { x: 1 }), None, Some(X { x: 5 })],
    };
    let written = set_typed(text, "value", value, &expected);

    assert!(written.contains("Some((\n"), "{written}");
}

/// A struct of one field, `x`.
#[derive(Debug, PartialEq, Deserialize)]
struct X {
    x: u8,
}

#[test]
fn a_new_list_item_is_refused_when_its_kin_that_are_not_none_name_a_field_differently() {
    let text = "(value: [(x: 1, m: None), (x: 2, m: Some(A(1, 2))), (x: 3, m: Some(B(3, 4)))])";
    let pair = |a: i128, b: i128| Value::Seq(vec![int(a), int(b)]);
    let value = Value::Seq(vec![
        map(vec![("x", int(1)), ("m", Value::Null)]),
        map(vec![("x", int(2)), ("m", pair(1, 2))]),
        map(vec![("x", int(3)), ("m", pair(3, 4))]),
        named_m(),
    ]);

    assert_value_refused(text, &value);
}
