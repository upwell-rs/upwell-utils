//! Values set to what they already hold: the text stays as it was, comments included, however
//! the file writes the value, unit variants and `Some(…)` inside tables and lists included.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::support::int;
use super::typed::{Field, Mode, set_typed};
use crate::edit::Value;
use crate::edit::testing::{map, string};

/// A named struct with a plain field and a unit variant.
#[derive(Debug, PartialEq, Deserialize)]
struct P2 {
    x: u8,
    mode: Mode,
}

/// A struct with a map of modes.
#[derive(Debug, PartialEq, Deserialize)]
struct Modes {
    map: BTreeMap<Mode, Mode>,
}

#[test]
fn a_map_of_unit_variants_set_to_what_it_holds_keeps_its_text() {
    let text = "(map: {\n    // c\n    Fast: Slow,\n})";
    let expected = Modes {
        map: BTreeMap::from([(Mode::Fast, Mode::Slow)]),
    };

    assert_eq!(
        set_typed(text, "map", map(vec![("Fast", string("Slow"))]), &expected),
        text
    );
}

#[test]
fn a_struct_holding_a_unit_variant_set_to_what_it_holds_keeps_its_text() {
    let text = "(value: P2(\n    // c\n    x: 1,\n    mode: Fast,\n))";
    let value = map(vec![("x", int(1)), ("mode", string("Fast"))]);
    let expected = Field {
        value: P2 {
            x: 1,
            mode: Mode::Fast,
        },
    };

    assert_eq!(set_typed(text, "value", value, &expected), text);
}

#[test]
fn a_list_of_options_set_to_what_it_holds_keeps_its_text() {
    let text = "(value: [\n    // c\n    Some(Fast),\n    None,\n])";
    let value = Value::Seq(vec![string("Fast"), Value::Null]);
    let expected = Field {
        value: vec![Some(Mode::Fast), None],
    };

    assert_eq!(set_typed(text, "value", value, &expected), text);
}

#[test]
fn a_table_set_to_another_value_of_a_unit_variant_is_rewritten() {
    let text = "(value: {Fast: Slow})";
    let expected = Field {
        value: BTreeMap::from([(Mode::Fast, Mode::Off)]),
    };

    assert_eq!(
        set_typed(text, "value", map(vec![("Fast", string("Off"))]), &expected),
        "(value: {\n    Fast: Off,\n})"
    );
}

/// `["Fast", 1]`, what a tuple of a unit variant and a number reads as.
fn pair(mode: &str, n: i128) -> Value {
    Value::Seq(vec![string(mode), int(n)])
}

#[test]
fn a_table_holding_a_tuple_set_to_what_it_holds_keeps_its_text() {
    let text = "(value: (\n    // c\n    pair: (Fast, 1),\n    n: 2,\n))";
    let value = map(vec![("pair", pair("Fast", 1)), ("n", int(2))]);
    let expected = Field {
        value: Pairs {
            pair: (Mode::Fast, 1),
            n: 2,
        },
    };

    assert_eq!(set_typed(text, "value", value, &expected), text);
}

/// A struct with a tuple field.
#[derive(Debug, PartialEq, Deserialize)]
struct Pairs {
    pair: (Mode, u8),
    n: u8,
}

#[test]
fn a_list_of_tuples_set_to_what_it_holds_keeps_its_text() {
    let text = "(value: [\n    // c\n    (Fast, 1),\n])";
    let value = Value::Seq(vec![pair("Fast", 1)]);
    let expected = Field {
        value: vec![(Mode::Fast, 1_u8)],
    };

    assert_eq!(set_typed(text, "value", value, &expected), text);
}

#[test]
fn a_tuple_set_to_what_it_holds_keeps_its_text() {
    let text = "(value: (\n    // c\n    Fast,\n    1,\n))";
    let expected = Field {
        value: (Mode::Fast, 1_u8),
    };

    assert_eq!(set_typed(text, "value", pair("Fast", 1), &expected), text);
}

#[test]
fn a_tuple_set_to_another_value_is_written_as_a_tuple_of_the_old_forms() {
    let expected = Field {
        value: (Mode::Slow, 2_u8),
    };

    assert_eq!(
        set_typed("(value: (Fast, 1))", "value", pair("Slow", 2), &expected),
        "(value: (\n    Slow,\n    2,\n))"
    );
}

#[test]
fn a_tuple_of_numbers_set_to_what_it_holds_keeps_its_text_and_to_another_is_a_tuple() {
    let text = "(value: (1, 2))";
    let same = Value::Seq(vec![int(1), int(2)]);
    let other = Value::Seq(vec![int(3), int(4)]);

    assert_eq!(
        set_typed(
            text,
            "value",
            same,
            &Field {
                value: (1_u8, 2_u8)
            }
        ),
        text
    );
    assert_eq!(
        set_typed(
            text,
            "value",
            other,
            &Field {
                value: (3_u8, 4_u8)
            }
        ),
        "(value: (\n    3,\n    4,\n))"
    );
}
