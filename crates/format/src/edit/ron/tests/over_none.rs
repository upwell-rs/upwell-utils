//! A value set over a bare `None` in a map is written like the map's other values, since the
//! `None` says nothing of what goes inside it; a struct field's `None`, with no siblings of its
//! type, gives `Some(…)` around a value the file shows nothing of.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::kin::{Xy, x_y, xy};
use super::lists::AB;
use super::support::{int, set};
use super::typed::{Field, Mode, Odd, set_typed};
use crate::edit::Value;
use crate::edit::testing::{map, string};

/// A named struct of one field.
#[derive(Debug, PartialEq, Deserialize)]
struct P {
    x: u8,
}

/// A map of `T`s by name, read from the field `value`.
type Named<T> = Field<BTreeMap<String, T>>;

/// The map of `entries`, read from the field `value`.
fn named<T>(entries: Vec<(&str, T)>) -> Named<T> {
    Field {
        value: entries
            .into_iter()
            .map(|(name, value)| (name.to_string(), value))
            .collect(),
    }
}

/// `[a, b]`.
fn pair(a: i128, b: i128) -> Value {
    Value::Seq(vec![int(a), int(b)])
}

/// A `None` beside a `Some` of an anonymous struct.
const NONE_BESIDE_SOME_XY: &str = "(value: {\"a\": None, \"b\": Some((x: 1, y: None))})";

#[test]
fn a_struct_over_none_beside_somes_of_structs_is_a_some_of_one() {
    let expected = named(vec![("a", Some(xy(2, None))), ("b", Some(xy(1, None)))]);
    let written = set_typed(NONE_BESIDE_SOME_XY, "value.a", x_y(2, None), &expected);

    assert!(written.contains("\"a\": Some((\n"), "{written}");
}

#[test]
fn a_map_set_over_a_none_beside_somes_of_structs_writes_a_some_of_one() {
    let value = map(vec![("a", x_y(2, None)), ("b", x_y(1, None))]);
    let expected = named(vec![("a", Some(xy(2, None))), ("b", Some(xy(1, None)))]);
    let written = set_typed(NONE_BESIDE_SOME_XY, "value", value, &expected);

    assert!(written.contains("\"a\": Some((\n"), "{written}");
}

#[test]
fn a_struct_over_none_in_a_map_inside_a_struct_is_a_some_of_one() {
    let text = "(value: (value: {\"a\": None, \"b\": Some((x: 1))}))";
    let expected = Field {
        value: named(vec![("a", Some(xy(2, None))), ("b", Some(xy(1, None)))]),
    };
    let written = set_typed(text, "value.value.a", x_y(2, None), &expected);

    assert!(written.contains("\"a\": Some((\n"), "{written}");
}

#[test]
fn a_struct_over_none_beside_somes_of_kin_is_a_some_of_kin() {
    let text = "(value: {\"a\": None, \"b\": Some((x: 1)), \"c\": Some((x: 2, y: Some(3)))})";
    let expected = named(vec![
        ("a", Some(xy(5, Some(6)))),
        ("b", Some(xy(1, None))),
        ("c", Some(xy(2, Some(3)))),
    ]);
    let written = set_typed(text, "value.a", x_y(5, Some(6)), &expected);

    assert!(written.contains("\"a\": Some((\n"), "{written}");
    assert!(written.contains("y: Some(6)"), "{written}");
}

#[test]
fn a_name_over_none_beside_somes_of_unit_variants_is_a_some_of_one() {
    let text = "(value: {\"a\": None, \"b\": Some(Fast), \"c\": Some(Off)})";
    let expected = named(vec![
        ("a", Some(Mode::Slow)),
        ("b", Some(Mode::Fast)),
        ("c", Some(Mode::Off)),
    ]);

    assert_eq!(
        set_typed(text, "value.a", string("Slow"), &expected),
        "(value: {\"a\": Some(Slow), \"b\": Some(Fast), \"c\": Some(Off)})"
    );
}

#[test]
fn a_list_over_none_beside_somes_of_a_tuple_variant_is_a_some_of_it() {
    let text = "(value: {\"a\": None, \"b\": Some(A(1, 2))})";
    let expected = named(vec![("a", Some(AB::A(3, 4))), ("b", Some(AB::A(1, 2)))]);
    let written = set_typed(text, "value.a", pair(3, 4), &expected);

    assert!(written.contains("\"a\": Some(A(\n"), "{written}");
}

#[test]
fn a_map_over_none_beside_somes_of_a_named_struct_is_a_some_of_it() {
    let text = "(value: {\"a\": None, \"b\": Some(P(x: 1))})";
    let expected = named(vec![("a", Some(P { x: 2 })), ("b", Some(P { x: 1 }))]);
    let written = set_typed(text, "value.a", map(vec![("x", int(2))]), &expected);

    assert!(written.contains("\"a\": Some(P(\n"), "{written}");
}

#[test]
fn a_value_over_none_beside_somes_of_different_names_guesses_none() {
    let text = "(value: {\"a\": None, \"b\": Some(A(1, 2)), \"c\": Some(B(3, 4))})";
    let written = set(text, "value.a", pair(5, 6));

    assert!(written.contains("\"a\": Some([\n"), "{written}");
}

#[test]
fn a_name_over_none_beside_bare_unit_variants_is_bare_like_them() {
    let expected = named(vec![("a", Odd::Fast), ("b", Odd::Fast)]);

    assert_eq!(
        set_typed(
            "(value: {\"a\": None, \"b\": Fast})",
            "value.a",
            string("Fast"),
            &expected
        ),
        "(value: {\"a\": Fast, \"b\": Fast})"
    );
}

#[test]
fn a_struct_over_none_under_implicit_some_is_bare_like_its_siblings() {
    let text = "#![enable(implicit_some)]\n(value: {\"a\": None, \"b\": (x: 1)})";
    let expected = named(vec![("a", Some(xy(2, None))), ("b", Some(xy(1, None)))]);
    let written = set_typed(text, "value.a", x_y(2, None), &expected);

    assert!(written.contains("\"a\": (\n"), "{written}");
}

#[test]
fn a_struct_over_a_none_field_is_a_some_of_an_anonymous_struct() {
    for text in ["(value: None)", "Field(value: None)"] {
        let expected = Field {
            value: Some(xy(2, None)),
        };
        let written = set_typed(text, "value", x_y(2, None), &expected);

        assert!(written.contains("value: Some((\n"), "{written}");
    }
}

#[test]
fn a_struct_over_a_none_field_under_implicit_some_is_bare() {
    let text = "#![enable(implicit_some)]\n(value: None)";
    let expected = Field {
        value: Some(xy(2, None)),
    };
    let written = set_typed(text, "value", x_y(2, None), &expected);

    assert!(written.contains("value: (\n"), "{written}");
}

#[test]
fn a_string_over_a_none_field_beside_unit_variants_stays_quoted() {
    assert_eq!(
        set("(value: None, mode: Fast)", "value", string("Slow")),
        "(value: Some(\"Slow\"), mode: Fast)"
    );
}

#[test]
fn a_struct_over_some_none_is_written_inside_its_some() {
    let text = "(value: {\"a\": Some(None), \"b\": Some(Some((x: 1)))})";
    let written = set(text, "value.a", x_y(2, None));

    assert!(written.contains("\"a\": Some(Some({\n"), "{written}");
}

#[test]
fn a_null_over_none_keeps_its_text() {
    let text = "(value: {\"a\": None, // optional\n \"b\": Some((x: 1, y: None))})";

    assert_eq!(set(text, "value.a", Value::Null), text);
}

#[test]
fn a_null_in_a_map_set_over_a_none_is_none() {
    let value = map(vec![("a", Value::Null), ("b", x_y(1, None))]);
    let expected = named(vec![("a", None), ("b", Some(xy(1, None)))]);
    let written = set_typed(NONE_BESIDE_SOME_XY, "value", value, &expected);

    assert!(written.contains("\"a\": None"), "{written}");
}

#[test]
fn a_none_list_item_set_to_a_struct_is_a_some_like_the_other_items() {
    let text = "(value: [None, Some((x: 1))])";
    let value = Value::Seq(vec![x_y(2, None), x_y(1, None)]);
    let expected: Field<Vec<Option<Xy>>> = Field {
        value: vec![Some(xy(2, None)), Some(xy(1, None))],
    };

    set_typed(text, "value", value, &expected);
}

#[test]
fn a_value_over_none_with_no_other_form_is_a_some_of_it_fresh() {
    assert_eq!(
        set("(value: {\"a\": None})", "value.a", int(5)),
        "(value: {\"a\": Some(5)})"
    );
    assert!(
        set(
            "(value: {\"a\": None, \"b\": None})",
            "value.a",
            x_y(2, None)
        )
        .contains("\"a\": Some({\n"),
    );
}
