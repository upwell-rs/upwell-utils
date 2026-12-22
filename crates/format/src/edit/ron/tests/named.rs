//! Named tuples (`Name(a, b)`, tuple variants) set to what they hold keep their text and, set to
//! something else, are written under their name, so a typed read still works.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::support::int;
use super::typed::{Field, Mode, set_typed};
use crate::Ron;
use crate::edit::Value;
use crate::edit::testing::{Op, applied, map, string};

/// A tuple struct with a unit variant.
#[derive(Debug, PartialEq, Deserialize)]
struct ZPair(Mode, u8);

/// An enum with a tuple variant.
#[derive(Debug, PartialEq, Deserialize)]
enum ZE {
    V(Mode, u8),
}

/// A struct with a tuple struct field.
#[derive(Debug, PartialEq, Deserialize)]
struct Holder {
    pair: ZPair,
    n: u8,
}

/// `["Fast", 1]`, what such a tuple reads as.
fn pair(mode: &str, n: i128) -> Value {
    Value::Seq(vec![string(mode), int(n)])
}

#[test]
fn a_tuple_struct_set_to_what_it_holds_keeps_its_text() {
    let text = "(value: ZPair(\n    // c\n    Fast,\n    1,\n))";
    let expected = Field {
        value: ZPair(Mode::Fast, 1),
    };

    assert_eq!(set_typed(text, "value", pair("Fast", 1), &expected), text);
}

#[test]
fn a_tuple_variant_set_to_what_it_holds_keeps_its_text() {
    let text = "(value: V(\n    // c\n    Fast,\n    1,\n))";
    let expected = Field {
        value: ZE::V(Mode::Fast, 1),
    };

    assert_eq!(set_typed(text, "value", pair("Fast", 1), &expected), text);
}

#[test]
fn a_table_holding_a_tuple_struct_set_to_what_it_holds_keeps_its_text() {
    let text = "(value: (\n    // c\n    pair: ZPair(Fast, 1),\n    n: 2,\n))";
    let value = map(vec![("pair", pair("Fast", 1)), ("n", int(2))]);
    let expected = Field {
        value: Holder {
            pair: ZPair(Mode::Fast, 1),
            n: 2,
        },
    };

    assert_eq!(set_typed(text, "value", value, &expected), text);
}

#[test]
fn a_list_of_tuple_structs_set_to_what_it_holds_keeps_its_text() {
    let text = "(value: [\n    // c\n    ZPair(Fast, 1),\n])";
    let value = Value::Seq(vec![pair("Fast", 1)]);
    let expected = Field {
        value: vec![ZPair(Mode::Fast, 1)],
    };

    assert_eq!(set_typed(text, "value", value, &expected), text);
}

#[test]
fn a_tuple_struct_set_to_another_value_is_written_under_its_name() {
    let expected = Field {
        value: ZPair(Mode::Slow, 2),
    };

    assert_eq!(
        set_typed(
            "(value: ZPair(Fast, 1))",
            "value",
            pair("Slow", 2),
            &expected
        ),
        "(value: ZPair(\n    Slow,\n    2,\n))"
    );
}

#[test]
fn a_tuple_variant_set_to_another_value_is_written_under_its_name() {
    let expected = Field {
        value: ZE::V(Mode::Off, 3),
    };

    assert_eq!(
        set_typed("(value: V(Fast, 1))", "value", pair("Off", 3), &expected),
        "(value: V(\n    Off,\n    3,\n))"
    );
}

#[test]
fn some_of_a_unit_variant_set_to_its_name_keeps_its_text() {
    let text = "(value: Some(\n    // c\n    Fast,\n))";
    let expected = Field {
        value: Some(Mode::Fast),
    };

    assert_eq!(set_typed(text, "value", string("Fast"), &expected), text);
}

/// An enum of two tuple variants.
#[derive(Debug, PartialEq, Deserialize)]
enum AB {
    A(u8, u8),
    B(u8, u8),
}

/// `[a, b]`, what a pair of numbers reads as.
fn nums(a: i128, b: i128) -> Value {
    Value::Seq(vec![int(a), int(b)])
}

#[test]
fn a_list_of_different_tuple_variants_is_written_with_each_item_under_its_own_name() {
    let value = Value::Seq(vec![nums(1, 2), nums(3, 5)]);
    let expected = Field {
        value: vec![AB::A(1, 2), AB::B(3, 5)],
    };

    assert_eq!(
        set_typed("(value: [A(1, 2), B(3, 4)])", "value", value, &expected),
        "(value: [\n    A(\n        1,\n        2,\n    ),\n    B(\n        3,\n        5,\n    ),\n])"
    );
}

#[test]
fn a_list_of_one_tuple_struct_grown_by_one_writes_the_new_item_like_it() {
    let value = Value::Seq(vec![pair("Fast", 1), pair("Slow", 2)]);
    let expected = Field {
        value: vec![ZPair(Mode::Fast, 1), ZPair(Mode::Slow, 2)],
    };

    assert_eq!(
        set_typed("(value: [ZPair(Fast, 1)])", "value", value, &expected),
        "(value: [\n    ZPair(\n        Fast,\n        1,\n    ),\n    ZPair(\n        Slow,\n        2,\n    ),\n])"
    );
}

#[test]
fn a_list_of_different_tuple_variants_grown_by_one_writes_the_new_item_as_a_plain_list() {
    let value = Value::Seq(vec![nums(1, 2), nums(3, 4), nums(5, 6)]);
    let written = applied::<Ron>("(value: [A(1, 2), B(3, 4)])", &[Op::Set("value", value)]);

    assert_eq!(
        written,
        "(value: [\n    A(\n        1,\n        2,\n    ),\n    B(\n        3,\n        4,\n    ),\n    [\n        5,\n        6,\n    ],\n])"
    );
}

#[test]
fn siblings_naming_a_tuple_struct_raw_or_not_are_alike() {
    let text = "(value: {\"a\": ZPair(Fast, 1), \"c\": r#ZPair(Off, 3)})";
    let expected = Field {
        value: BTreeMap::from([
            ("a".to_string(), ZPair(Mode::Fast, 1)),
            ("b".to_string(), ZPair(Mode::Slow, 2)),
            ("c".to_string(), ZPair(Mode::Off, 3)),
        ]),
    };
    let written = set_typed(text, "value.b", pair("Slow", 2), &expected);

    assert!(written.contains("\"b\": ZPair("), "{written}");
}
