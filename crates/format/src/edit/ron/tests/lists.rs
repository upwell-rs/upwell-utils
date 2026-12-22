//! The items of a list are written like an old item only when that is certain: one that holds
//! the new item, or the shared form of old items that are all alike. Otherwise the edit is
//! refused when writing the item fresh would drop a variant or type name.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::support::int;
use super::typed::{Field, Mode, set_typed};
use crate::edit::testing::{Op, applied, map, segments, string};
use crate::edit::{Document, Edit, Value};
use crate::{FormatErrorKind, Ron};

/// An enum of two tuple variants.
#[derive(Debug, PartialEq, Deserialize)]
pub(super) enum AB {
    A(u8, u8),
    B(u8, u8),
}

/// The reason a list item no old item says how to write is refused with.
const AMBIGUOUS: &str = "cannot tell which variant or type name to write for a list item";

/// `[a, b]`, what a pair of numbers reads as.
fn nums(a: i128, b: i128) -> Value {
    Value::Seq(vec![int(a), int(b)])
}

/// A list of pairs of numbers.
fn pairs(items: &[(i128, i128)]) -> Value {
    Value::Seq(items.iter().map(|(a, b)| nums(*a, *b)).collect())
}

/// `text` with `value` set to the list `items`, expected to read as `expected`.
fn set_list(text: &str, items: &[(i128, i128)], expected: Vec<AB>) -> String {
    set_typed(text, "value", pairs(items), &Field { value: expected })
}

/// That setting `value` to the list `items` of `text` is refused, with the text unchanged.
fn assert_refused(text: &str, items: &[(i128, i128)]) {
    assert_value_refused(text, &pairs(items));
}

/// That setting `value` of `text` to `items` is refused, with the text unchanged.
pub(super) fn assert_value_refused(text: &str, items: &Value) {
    let mut document = Ron::open(text).expect("the document opens");
    let error = document
        .set(&segments("value"), items)
        .expect_err("the item is refused");

    assert_eq!(error.kind(), FormatErrorKind::Data, "{text}");
    assert_eq!(error.path(), Some("value"), "{text}");
    assert_eq!(error.reason(), Some(AMBIGUOUS), "{text}");
    assert_eq!(document.finish().expect("the text"), text, "{text}");
}

const MIXED: &str = "(value: [A(1, 2), B(3, 4)])";

#[test]
fn dropping_the_first_variant_keeps_the_second_under_its_name() {
    let written = set_list(MIXED, &[(3, 4)], vec![AB::B(3, 4)]);

    assert!(written.contains("B("), "{written}");
    assert!(!written.contains("A("), "{written}");
}

#[test]
fn swapping_the_variants_keeps_each_under_its_name() {
    let written = set_list(MIXED, &[(3, 4), (1, 2)], vec![AB::B(3, 4), AB::A(1, 2)]);

    assert!(written.find("B(").expect("B") < written.find("A(").expect("A"));
}

#[test]
fn a_changed_item_among_different_variants_is_refused() {
    assert_refused(MIXED, &[(3, 5)]);
    assert_refused(MIXED, &[(1, 2), (3, 5)]);
}

#[test]
fn a_new_item_beside_different_variants_is_refused() {
    assert_refused(MIXED, &[(1, 2), (3, 4), (5, 6)]);
}

#[test]
fn a_list_of_one_variant_changes_and_grows_in_that_variant() {
    let written = set_list(
        "(value: [A(1, 2), A(3, 4)])",
        &[(1, 2), (7, 8), (5, 6)],
        vec![AB::A(1, 2), AB::A(7, 8), AB::A(5, 6)],
    );

    assert_eq!(written.matches("A(").count(), 3, "{written}");
}

#[test]
fn a_list_of_plain_numbers_is_written_as_before() {
    let value = Value::Seq(vec![int(7), int(2), int(9)]);

    assert_eq!(
        set_typed(
            "(value: [1, 2])",
            "value",
            value,
            &Field {
                value: vec![7_u8, 2, 9]
            }
        ),
        "(value: [\n    7,\n    2,\n    9,\n])"
    );
}

#[test]
fn a_list_of_unit_variants_changes_in_their_shared_form() {
    let value = Value::Seq(vec![string("Off"), string("Fast")]);
    let expected = Field {
        value: vec![super::typed::Mode::Off, super::typed::Mode::Fast],
    };

    assert_eq!(
        set_typed("(value: [Fast, Slow])", "value", value, &expected),
        "(value: [\n    Off,\n    Fast,\n])"
    );
}

/// An enum of two struct variants.
#[derive(Debug, PartialEq, Deserialize)]
enum S {
    Foo { x: u8 },
    Bar { x: u8 },
}

/// `{x: x}`, what a struct of one field reads as.
fn x(x: i128) -> Value {
    map(vec![("x", int(x))])
}

#[test]
fn struct_variants_with_different_names_are_not_alike() {
    assert_value_refused("(value: [Foo(x: 1), Bar(x: 2)])", &Value::Seq(vec![x(3)]));
}

#[test]
fn lists_whose_inner_names_differ_are_not_alike() {
    let inner = Value::Seq(vec![Value::Seq(vec![nums(5, 6)])]);

    assert_value_refused("(value: [[A(1, 2)], [B(3, 4)]])", &inner);
}

#[test]
fn structs_whose_field_names_differ_are_not_alike() {
    let items = Value::Seq(vec![map(vec![("m", nums(5, 6))])]);

    assert_value_refused("(value: [(m: A(1, 2)), (m: B(3, 4))])", &items);
}

#[test]
fn lists_alike_all_the_way_down_change_and_grow_in_that_form() {
    let items = |at: i128| Value::Seq(vec![nums(at, at + 1)]);
    let value = Value::Seq(vec![items(5), items(7), items(9)]);
    let expected = Field {
        value: vec![vec![AB::A(5, 6)], vec![AB::A(7, 8)], vec![AB::A(9, 10)]],
    };
    let written = set_typed("(value: [[A(1, 2)], [A(3, 4)]])", "value", value, &expected);

    assert_eq!(written.matches("A(").count(), 3, "{written}");

    let value = Value::Seq(vec![x(3), x(4), x(5)]);
    let expected = Field {
        value: vec![S::Foo { x: 3 }, S::Foo { x: 4 }, S::Foo { x: 5 }],
    };
    let written = set_typed("(value: [Foo(x: 1), Foo(x: 2)])", "value", value, &expected);

    assert_eq!(written.matches("Foo(").count(), 3, "{written}");
}

#[test]
fn lists_of_different_unit_variants_are_alike() {
    let value = Value::Seq(vec![Value::Seq(vec![string("Slow")])]);
    let expected = Field {
        value: vec![vec![Mode::Slow]],
    };

    assert_eq!(
        set_typed("(value: [[Fast], [Slow]])", "value", value, &expected),
        "(value: [\n    [\n        Slow,\n    ],\n])"
    );
}

#[test]
fn a_new_map_entry_beside_different_struct_variants_is_not_written_as_one() {
    let text = "(value: {\"a\": Foo(x: 1), \"b\": Bar(x: 2)})";
    let written = applied::<Ron>(text, &[Op::Set("value.c", x(3))]);

    assert_eq!(written.matches("Foo(").count(), 1, "{written}");
    assert_eq!(written.matches("Bar(").count(), 1, "{written}");
}

/// A struct with a required and an optional field.
#[derive(Debug, PartialEq, Deserialize)]
struct Xy {
    x: u8,
    y: Option<u8>,
}

/// An `Xy` with only `x`.
fn xy(x: u8) -> Xy {
    Xy { x, y: None }
}

#[test]
fn a_new_map_entry_beside_structs_with_different_fields_is_an_anonymous_struct() {
    let text = "(value: {\"a\": (x: 1), \"b\": (x: 2, y: Some(3))})";
    let expected = Field {
        value: BTreeMap::from([
            ("a".to_string(), xy(1)),
            ("b".to_string(), Xy { x: 2, y: Some(3) }),
            ("c".to_string(), xy(5)),
        ]),
    };
    let written = set_typed(text, "value.c", x(5), &expected);

    assert!(written.contains("\"c\": (\n"), "{written}");
}

#[test]
fn a_new_map_entry_beside_somes_of_structs_with_different_fields_is_a_some_of_one() {
    let text = "(value: {\"a\": Some((x: 1)), \"b\": Some((x: 2, y: Some(3)))})";
    let expected = Field {
        value: BTreeMap::from([
            ("a".to_string(), Some(xy(1))),
            ("b".to_string(), Some(Xy { x: 2, y: Some(3) })),
            ("c".to_string(), Some(xy(5))),
        ]),
    };
    let written = set_typed(text, "value.c", x(5), &expected);

    assert!(written.contains("\"c\": Some("), "{written}");
}

#[test]
fn a_new_list_item_beside_structs_with_different_fields_is_an_anonymous_struct() {
    let text = "(value: {\"k\": [(x: 1), (x: 2, y: Some(3))]})";
    let value = Value::Seq(vec![x(1), x(2), x(5)]);
    let expected = Field {
        value: BTreeMap::from([("k".to_string(), vec![xy(1), xy(2), xy(5)])]),
    };

    set_typed(text, "value.k", value, &expected);
}
