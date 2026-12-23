//! Values written in the form the file shows: tables as structs where a struct belongs, and
//! strings as unit variants beside unit variants, so that typed reads of the edited text work.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::support::int;
use super::typed::{Field, Mode, set_typed};
use crate::edit::Value;
use crate::edit::testing::{map, string};

/// A named struct with a plain field, a unit variant and an option.
#[derive(Debug, PartialEq, Deserialize)]
struct Point {
    x: u8,
    mode: Mode,
    port: Option<u16>,
}

/// A struct whose field names need a raw identifier.
#[derive(Debug, PartialEq, Deserialize)]
struct Dashed {
    #[serde(rename = "a-b")]
    dashed: u8,
}

/// A struct of one field, `x`.
#[derive(Debug, PartialEq, Deserialize)]
struct X {
    x: u8,
}

/// A config with a name and a struct nested two levels down.
#[derive(Debug, PartialEq, Deserialize)]
struct Config {
    name: String,
    server: Server,
}

/// The `server` of a [`Config`].
#[derive(Debug, PartialEq, Deserialize)]
struct Server {
    tls: Tls,
}

/// The `tls` of a [`Server`].
#[derive(Debug, PartialEq, Deserialize)]
struct Tls {
    on: bool,
}

/// `Mode::Slow`'s name, as a value.
fn slow() -> Value {
    string("Slow")
}

#[test]
fn a_struct_set_to_a_map_stays_a_struct_of_its_name() {
    let text = "(value: Point(x: 1, mode: Fast, port: Some(1)))";
    let value = map(vec![("x", int(2)), ("mode", slow()), ("port", int(3))]);
    let expected = Field {
        value: Point {
            x: 2,
            mode: Mode::Slow,
            port: Some(3),
        },
    };

    assert_eq!(
        set_typed(text, "value", value, &expected),
        "(value: Point(\n    x: 2,\n    mode: Slow,\n    port: Some(3),\n))"
    );
}

#[test]
fn an_anonymous_struct_set_to_a_map_stays_anonymous() {
    let text = "(value: (x: 1))";
    let expected = Field { value: X { x: 2 } };

    assert_eq!(
        set_typed(text, "value", map(vec![("x", int(2))]), &expected),
        "(value: (\n    x: 2,\n))"
    );
}

#[test]
fn a_new_table_in_a_struct_is_a_struct_down_to_its_last_key() {
    let text = "(\n    name: \"app\",\n)\n";
    let expected = Config {
        name: "app".to_string(),
        server: Server {
            tls: Tls { on: true },
        },
    };

    assert_eq!(
        set_typed(text, "server.tls.on", Value::Bool(true), &expected),
        "(\n    name: \"app\",\n    server: (\n        tls: (\n            on: true,\n        ),\n    ),\n)\n"
    );
}

#[test]
fn a_new_table_in_a_struct_writes_a_raw_field_name_raw() {
    let expected = Field {
        value: Dashed { dashed: 1 },
    };

    assert_eq!(
        set_typed("(other: 0)", "value", map(vec![("a-b", int(1))]), &expected),
        "(other: 0, value: (\n    r#a-b: 1,\n))"
    );
}

#[test]
fn a_new_table_with_a_key_no_field_can_have_is_a_map() {
    let expected = Field {
        value: BTreeMap::from([("a b".to_string(), 1_u8)]),
    };

    assert_eq!(
        set_typed("(other: 0)", "value", map(vec![("a b", int(1))]), &expected),
        "(other: 0, value: {\n    \"a b\": 1,\n})"
    );
}

#[test]
fn a_new_table_beside_maps_stays_a_map() {
    let text = "(value: {\"a\": {\"x\": 1}})";
    let expected = Field {
        value: BTreeMap::from([
            ("a".to_string(), BTreeMap::from([("x".to_string(), 1_u8)])),
            ("b".to_string(), BTreeMap::from([("x".to_string(), 2_u8)])),
        ]),
    };

    assert_eq!(
        set_typed(text, "value.b", map(vec![("x", int(2))]), &expected),
        "(value: {\"a\": {\"x\": 1}, \"b\": {\n    \"x\": 2,\n}})"
    );
}

#[test]
fn a_map_set_over_a_map_stays_a_map() {
    let expected = Field {
        value: BTreeMap::from([("b".to_string(), 2_u8)]),
    };

    assert_eq!(
        set_typed(
            "(value: {\"a\": 1})",
            "value",
            map(vec![("b", int(2))]),
            &expected
        ),
        "(value: {\n    \"b\": 2,\n})"
    );
}

#[test]
fn a_new_table_beside_structs_is_a_struct_like_them() {
    let text = "(value: {\"a\": X(x: 1)})";
    let expected = Field {
        value: BTreeMap::from([("a".to_string(), X { x: 1 }), ("b".to_string(), X { x: 2 })]),
    };

    assert_eq!(
        set_typed(text, "value.b", map(vec![("x", int(2))]), &expected),
        "(value: {\"a\": X(x: 1), \"b\": X(\n    x: 2,\n)})"
    );
}

#[test]
fn a_new_value_beside_unit_variants_is_a_unit_variant() {
    let expected = Modes {
        mode: Mode::Fast,
        value: BTreeMap::from([(Mode::Fast, Mode::Slow), (Mode::Slow, Mode::Fast)]),
    };

    assert_eq!(
        set_typed(
            "(mode: Fast, value: {Fast: Slow})",
            "value.Slow",
            string("Fast"),
            &expected
        ),
        "(mode: Fast, value: {Fast: Slow, Slow: Fast})"
    );
}

/// A struct with a mode and a map of modes.
#[derive(Debug, PartialEq, Deserialize)]
struct Modes {
    mode: Mode,
    value: BTreeMap<Mode, Mode>,
}

#[test]
fn a_new_field_beside_unit_variants_only_is_a_unit_variant() {
    let expected = Field { value: Mode::Slow };

    assert_eq!(
        set_typed("(other: Fast)", "value", slow(), &expected),
        "(other: Fast, value: Slow)"
    );
}

#[test]
fn a_list_of_unit_variants_set_to_names_stays_unit_variants() {
    let names = Value::Seq(vec![string("Off"), string("Fast")]);
    let expected = Field {
        value: vec![Mode::Off, Mode::Fast],
    };

    assert_eq!(
        set_typed("(value: [Fast, Slow])", "value", names, &expected),
        "(value: [\n    Off,\n    Fast,\n])"
    );
}

#[test]
fn a_new_value_beside_some_unit_variants_is_some_unit_variant() {
    let both = Field {
        value: BTreeMap::from([
            ("a".to_string(), Some(Mode::Fast)),
            ("b".to_string(), Some(Mode::Slow)),
        ]),
    };
    let none = Field {
        value: BTreeMap::from([("a".to_string(), Some(Mode::Fast)), ("b".to_string(), None)]),
    };
    let text = "(value: {\"a\": Some(Fast)})";

    assert_eq!(
        set_typed(text, "value.b", slow(), &both),
        "(value: {\"a\": Some(Fast), \"b\": Some(Slow)})"
    );
    assert_eq!(
        set_typed(text, "value.b", Value::Null, &none),
        "(value: {\"a\": Some(Fast), \"b\": None})"
    );
}

#[test]
fn a_new_value_beside_none_is_some() {
    let expected = Field {
        value: BTreeMap::from([("a".to_string(), None), ("b".to_string(), Some(5_u8))]),
    };

    assert_eq!(
        set_typed("(value: {\"a\": None})", "value.b", int(5), &expected),
        "(value: {\"a\": None, \"b\": Some(5)})"
    );
}

#[test]
fn a_new_string_beside_strings_or_nothing_stays_quoted() {
    let strings = Field {
        value: BTreeMap::from([
            ("a".to_string(), "x".to_string()),
            ("b".to_string(), "Slow".to_string()),
        ]),
    };
    let list = Field {
        value: vec!["Slow".to_string()],
    };
    let alone = Field {
        value: BTreeMap::from([("b".to_string(), "Slow".to_string())]),
    };

    assert_eq!(
        set_typed("(value: {\"a\": \"x\"})", "value.b", slow(), &strings),
        "(value: {\"a\": \"x\", \"b\": \"Slow\"})"
    );
    assert_eq!(
        set_typed("(value: [\"x\"])", "value", Value::Seq(vec![slow()]), &list),
        "(value: [\n    \"Slow\",\n])"
    );
    assert_eq!(
        set_typed("(value: {})", "value.b", slow(), &alone),
        "(value: {\n    \"b\": \"Slow\",\n})"
    );
}

#[test]
fn a_new_field_beside_fields_of_other_forms_stays_quoted() {
    let expected = Named {
        mode: Mode::Fast,
        value: 1,
        name: "Slow".to_string(),
    };

    assert_eq!(
        set_typed("(mode: Fast, value: 1)", "name", slow(), &expected),
        "(mode: Fast, value: 1, name: \"Slow\")"
    );
}

/// A struct with a mode, a number and a name.
#[derive(Debug, PartialEq, Deserialize)]
struct Named {
    mode: Mode,
    value: u8,
    name: String,
}

/// A config with a name and a list of servers.
#[derive(Debug, PartialEq, Deserialize)]
struct Servers {
    name: String,
    servers: Vec<Host>,
}

/// A server of [`Servers`].
#[derive(Debug, PartialEq, Deserialize)]
struct Host {
    host: String,
}

#[test]
fn a_new_document_is_a_struct_its_config_reads() {
    let expected = Server {
        tls: Tls { on: true },
    };

    assert_eq!(
        set_typed("", "tls.on", Value::Bool(true), &expected),
        "(\n    tls: (\n        on: true,\n    ),\n)\n"
    );
}

#[test]
fn a_map_set_over_a_map_writes_a_new_key_like_the_other_values() {
    let value = map(vec![("a", slow()), ("c", string("Off"))]);
    let expected = Field {
        value: BTreeMap::from([("a".to_string(), Mode::Slow), ("c".to_string(), Mode::Off)]),
    };

    assert_eq!(
        set_typed("(value: {\"a\": Fast})", "value", value, &expected),
        "(value: {\n    \"a\": Slow,\n    \"c\": Off,\n})"
    );
}

#[test]
fn a_map_set_over_a_map_of_unit_variant_keys_writes_its_keys_bare() {
    let expected = Field {
        value: BTreeMap::from([(Mode::Slow, 2_u8)]),
    };

    assert_eq!(
        set_typed(
            "(value: {Fast: 1})",
            "value",
            map(vec![("Slow", int(2))]),
            &expected
        ),
        "(value: {\n    Slow: 2,\n})"
    );
}

#[test]
fn a_new_table_in_a_struct_writes_the_tables_in_its_lists_as_structs() {
    let servers = Value::Seq(vec![map(vec![("host", string("x"))])]);
    let expected = Servers {
        name: "a".to_string(),
        servers: vec![Host {
            host: "x".to_string(),
        }],
    };

    assert_eq!(
        set_typed("(name: \"a\")", "servers", servers, &expected),
        "(name: \"a\", servers: [\n    (\n        host: \"x\",\n    ),\n])"
    );
}
