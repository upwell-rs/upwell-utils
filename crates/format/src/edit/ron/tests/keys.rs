//! Map keys that are not plain strings: keys inside `Some(…)`, keys naming unit variants, and
//! new keys their siblings' type cannot hold.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::support::int;
use super::typed::{Field, Mode, set_typed};
use crate::edit::testing::{Op, applied, segments, string};
use crate::edit::{Document, Edit, Value};
use crate::{FormatError, FormatErrorKind, Ron};

/// A unit-only enum read as map keys.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
enum Speed {
    Fast,
    Medium,
    Slow,
    None,
}

/// A config whose `speeds` map is keyed by a unit-only enum.
#[derive(Debug, PartialEq, Deserialize)]
struct Speeds {
    speeds: BTreeMap<Speed, u8>,
}

/// The `speeds` of a [`Speeds`].
fn speeds<const N: usize>(entries: [(Speed, u8); N]) -> Speeds {
    Speeds {
        speeds: BTreeMap::from(entries),
    }
}

/// A map document keyed by unit variants.
const SPEEDS: &str = "(speeds: {Fast: 1, Slow: 2})";

#[test]
fn a_map_keyed_by_unit_variants_opens_and_its_keys_are_paths() {
    let expected = speeds([(Speed::Fast, 3), (Speed::Slow, 2)]);

    assert_eq!(
        set_typed(SPEEDS, "speeds.Fast", int(3), &expected),
        "(speeds: {Fast: 3, Slow: 2})"
    );
}

#[test]
fn a_new_key_of_a_map_keyed_by_unit_variants_is_one_more_name() {
    let medium = speeds([(Speed::Fast, 1), (Speed::Medium, 5), (Speed::Slow, 2)]);
    let none = speeds([(Speed::Fast, 1), (Speed::Slow, 2), (Speed::None, 5)]);

    assert_eq!(
        set_typed(SPEEDS, "speeds.Medium", int(5), &medium),
        "(speeds: {Fast: 1, Slow: 2, Medium: 5})"
    );
    assert_eq!(
        set_typed(SPEEDS, "speeds.None", int(5), &none),
        "(speeds: {Fast: 1, Slow: 2, r#None: 5})"
    );
}

#[test]
fn a_key_naming_a_unit_variant_is_removed() {
    let written = applied::<Ron>(SPEEDS, &[Op::Remove("speeds.Fast")]);
    let read: Speeds = ron::from_str(&written).expect("the edited text reads as its type");

    assert_eq!(written, "(speeds: {Slow: 2})");
    assert_eq!(read, speeds([(Speed::Slow, 2)]));
}

#[test]
fn a_new_key_of_a_map_keyed_through_some_is_inside_some() {
    let ints = Field {
        value: BTreeMap::from([(Some(1_u8), 1_u8), (Some(2), 2)]),
    };
    let strings = Field {
        value: BTreeMap::from([(Some("a".to_string()), 1_u8), (Some("b".to_string()), 2)]),
    };
    let modes = Field {
        value: BTreeMap::from([(Some(Mode::Fast), 1_u8), (Some(Mode::Slow), 2)]),
    };

    assert_eq!(
        set_typed("(value: {Some(1): 1})", "value.2", int(2), &ints),
        "(value: {Some(1): 1, Some(2): 2})"
    );
    assert_eq!(
        set_typed("(value: {Some(\"a\"): 1})", "value.b", int(2), &strings),
        "(value: {Some(\"a\"): 1, Some(\"b\"): 2})"
    );
    assert_eq!(
        set_typed("(value: {Some(Fast): 1})", "value.Slow", int(2), &modes),
        "(value: {Some(Fast): 1, Some(Slow): 2})"
    );
}

#[test]
fn a_new_key_its_siblings_type_cannot_hold_is_refused() {
    let cases = [
        ("{1: \"a\"}", "007"),
        ("{1: \"a\"}", "x"),
        ("{true: 1}", "abc"),
        ("{1.5: 1}", "x"),
        ("{'a': 1}", "ab"),
        ("{Some(1): 1}", "x"),
        ("{Fast: 1}", "a b"),
    ];

    for (text, path) in cases {
        let mut document = Ron::open(text).expect("the document opens");

        let error = document
            .set(&segments(path), &int(1))
            .expect_err("the key is refused");

        assert_eq!(error.kind(), FormatErrorKind::Data, "{text} {path}");
        assert_eq!(error.path(), Some(path), "{text} {path}");
        assert_eq!(
            error.reason(),
            Some("the key cannot be written in the type of the map's other keys"),
            "{text} {path}"
        );
        assert_eq!(document.finish().expect("the text"), text, "{text} {path}");
    }
}

#[test]
fn a_new_key_beside_no_keys_or_string_keys_is_a_string() {
    assert_eq!(
        applied::<Ron>("{}", &[Op::Set("007", int(1))]),
        "{\n    \"007\": 1,\n}"
    );
    assert_eq!(
        applied::<Ron>("{\"a\": 1}", &[Op::Set("007", int(1))]),
        "{\"a\": 1, \"007\": 1}"
    );
}

/// The error opening `text` fails with.
fn open_error(text: &str) -> FormatError {
    match Ron::open(text) {
        Ok(_) => panic!("{text} opens"),
        Err(error) => error,
    }
}

#[test]
fn a_map_key_no_path_can_name_is_a_data_error() {
    for text in ["{(): 1}", "{(1, 2): 1}", "{[1]: 1}", "{None: 1}"] {
        let error = open_error(text);

        assert_eq!(error.kind(), FormatErrorKind::Data, "{text}");
        assert_eq!(
            error.reason(),
            Some("a map key is not a string, a scalar or a unit variant's name"),
            "{text}"
        );
        assert!(error.location().is_some(), "{text}");
    }
}

#[test]
fn an_error_after_a_unit_variant_key_is_located_in_the_text_as_written() {
    let quoted = ron::from_str::<Value>("{\"Fast\": 1, \"Slow\": 2, (): 3}")
        .expect_err("a unit key does not read");
    let unit = open_error("{Fast: 1, Slow: 2, (): 3}");
    let syntax = open_error("{Fast: 1, Slow: 2, x: }");
    let original =
        ron::from_str::<ron::Value>("{Fast: 1, Slow: 2, x: }").expect_err("a value is missing");
    let shifted = Ron::location(&quoted).expect("a located error");
    let unit_location = unit.location().expect("a located error");

    assert_eq!(unit_location.line, shifted.line);
    assert_eq!(unit_location.column + 4, shifted.column);
    assert_eq!(syntax.kind(), FormatErrorKind::Syntax);
    assert_eq!(syntax.location(), Ron::location(&original));
}

#[test]
fn a_unit_variant_as_a_value_is_not_a_key() {
    let written = applied::<Ron>("{\"a\": Fast}", &[Op::Set("b", string("Slow"))]);

    assert_eq!(written, "{\"a\": Fast, \"b\": \"Slow\"}");
}
