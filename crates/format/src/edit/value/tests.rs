//! `Value` and `to_value`: what a serde value becomes, the errors it can fail with, and the
//! serde impls of `Value` itself.

use std::collections::BTreeMap;
use std::error::Error;

use serde::ser::{SerializeMap, Serializer};
use serde::{Deserialize, Serialize};

use super::{Value, to_value};
use crate::FormatErrorKind;
use crate::edit::testing::{map, string};

/// A server's settings, a struct whose fields are of different kinds.
#[derive(Serialize)]
struct Server {
    host: String,
    port: u16,
    tags: Vec<&'static str>,
    backup: Option<String>,
    mode: Mode,
    limit: Limit,
}

/// A unit-variant enum, which becomes the name of its variant.
#[derive(Serialize)]
enum Mode {
    Fast,
}

/// A newtype-variant enum, which becomes a one-entry map from its variant to its content.
#[derive(Serialize)]
enum Limit {
    Bytes(u64),
}

#[test]
fn a_struct_becomes_a_map_in_field_order() {
    let server = Server {
        host: "localhost".to_string(),
        port: 8080,
        tags: vec!["a", "b"],
        backup: None,
        mode: Mode::Fast,
        limit: Limit::Bytes(64),
    };

    let value = to_value(&server).expect("a struct converts");

    assert_eq!(
        value,
        map(vec![
            ("host", string("localhost")),
            ("port", Value::Int(8080)),
            ("tags", Value::Seq(vec![string("a"), string("b")])),
            ("backup", Value::Null),
            ("mode", string("Fast")),
            ("limit", map(vec![("Bytes", Value::Int(64))])),
        ])
    );
}

#[test]
fn a_map_with_non_string_keys_is_an_error_with_the_path() {
    let ports = BTreeMap::from([("http", BTreeMap::from([(80_u16, true)]))]);

    let error = to_value(&ports).expect_err("an integer key is not a string");

    assert_eq!(error.kind(), FormatErrorKind::Data);
    assert_eq!(error.format().as_str(), "value");
    assert_eq!(error.path(), Some("http"));
    assert_eq!(error.reason(), Some("a map key is not a string"));
    assert!(error.source().is_none());
}

#[test]
fn a_nan_float_is_kept() {
    let value = to_value(&f64::NAN).expect("NaN converts");

    assert!(matches!(value, Value::Float(float) if float.is_nan()));
}

#[test]
fn an_integer_past_i128_is_an_error_with_the_path() {
    let error = to_value(&vec![0_u128, u128::MAX]).expect_err("u128::MAX does not fit");

    assert_eq!(error.path(), Some("[1]"));
    assert_eq!(error.reason(), Some("an integer does not fit in an i128"));
}

/// A value whose `Serialize` impl fails with a message that quotes it.
struct Leaky;

impl Serialize for Leaky {
    fn serialize<S: Serializer>(&self, _serializer: S) -> Result<S::Ok, S::Error> {
        Err(serde::ser::Error::custom("secret hunter2"))
    }
}

#[test]
fn a_custom_error_drops_its_message() {
    let error = to_value(&BTreeMap::from([("password", Leaky)])).expect_err("Leaky fails");

    assert_eq!(error.path(), Some("password"));
    assert!(!error.to_string().contains("hunter2"));
    assert!(!format!("{error:?}").contains("hunter2"));
    assert!(error.source().is_none());
}

/// A map that writes the key `a` twice.
struct Repeated;

impl Serialize for Repeated {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(3))?;

        map.serialize_entry("a", &1)?;
        map.serialize_entry("b", &2)?;
        map.serialize_entry("a", &3)?;

        map.end()
    }
}

#[test]
fn a_repeated_key_keeps_its_first_position_and_last_value() {
    let expected = map(vec![("a", Value::Int(3)), ("b", Value::Int(2))]);

    let serialized = to_value(&Repeated).expect("a map converts");
    let deserialized: Value =
        serde_json::from_str(r#"{"a": 1, "b": 2, "a": 3}"#).expect("the JSON reads");

    assert_eq!(serialized, expected);
    assert_eq!(deserialized, expected);
}

#[test]
fn a_value_round_trips_through_json() {
    let value = map(vec![
        ("null", Value::Null),
        ("big", Value::Int(i128::from(u64::MAX))),
        ("negative", Value::Int(-3)),
        ("float", Value::Float(1.5)),
        ("list", Value::Seq(vec![Value::Bool(true), string("x")])),
    ]);

    let text = serde_json::to_string(&value).expect("the value writes");
    let read =
        Value::deserialize(&mut serde_json::Deserializer::from_str(&text)).expect("the text reads");

    assert_eq!(read, value);
    assert_eq!(to_value(&value).expect("a value converts"), value);
}

/// A map that writes a value before any key.
struct ValueWithoutKey;

impl Serialize for ValueWithoutKey {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(1))?;

        map.serialize_value(&1)?;
        map.end()
    }
}

#[test]
fn a_map_value_without_a_key_is_refused() {
    let error = to_value(&ValueWithoutKey).expect_err("a value with no key is refused");

    assert_eq!(error.kind(), FormatErrorKind::Data);
    assert_eq!(error.reason(), Some("a map value has no key before it"));
}

#[cfg(feature = "ron")]
#[test]
fn bytes_read_as_a_sequence_of_integers() {
    let read: Value = ron::from_str("b\"ab\"").expect("a byte string reads");

    assert_eq!(read, Value::Seq(vec![Value::Int(97), Value::Int(98)]));
}

#[cfg(feature = "cbor")]
#[test]
fn cbor_bytes_read_as_a_sequence_of_integers() {
    let mut bytes = Vec::new();

    ciborium::into_writer(&ciborium::Value::Bytes(vec![0, 255]), &mut bytes)
        .expect("CBOR bytes write");

    let read: Value = ciborium::from_reader(bytes.as_slice()).expect("CBOR bytes read");

    assert_eq!(read, Value::Seq(vec![Value::Int(0), Value::Int(255)]));
}

#[cfg(feature = "ron")]
#[test]
fn a_map_key_inside_some_reads_as_the_key() {
    let read: Value =
        ron::from_str("{Some(1): \"a\", Some(Some(\"b\")): \"c\"}").expect("the map reads");

    assert_eq!(read, map(vec![("1", string("a")), ("b", string("c"))]));
}

#[cfg(feature = "yaml")]
#[test]
fn different_yaml_keys_that_read_as_the_same_string_are_refused() {
    use crate::{Decode, Yaml};

    let read = |text: &str| <Yaml as Decode<Value>>::decode(text.as_bytes());

    for text in ["1: a\n\"1\": b\n", "true: a\n'true': b\n", "1.0: a\n1: b\n"] {
        let error = read(text).expect_err("one of the entries would be lost");
        let source = error.source().expect("the reader's error").to_string();

        assert_eq!(error.kind(), FormatErrorKind::Data, "{text}");
        assert!(
            source.contains("two different keys of a map read as the same string"),
            "{source}"
        );
    }

    assert_eq!(
        read("1: a\n0x1: b\n").expect("the same key twice reads"),
        map(vec![("1", string("b"))])
    );
    assert_eq!(
        read("a: 1\n'a': 2\n").expect("the same key twice reads"),
        map(vec![("a", Value::Int(2))])
    );
}

#[cfg(feature = "ron")]
#[test]
fn different_ron_keys_that_read_as_the_same_string_are_refused() {
    for text in ["{1.0: 1, 1: 2}", "{'a': 1, \"a\": 2}", "{Some(1): 1, 1: 2}"] {
        let error = ron::from_str::<Value>(text).expect_err("one of the entries would be lost");

        assert!(
            error
                .to_string()
                .contains("two different keys of a map read as the same string"),
            "{error}"
        );
    }

    let repeated: Value = ron::from_str("{1: 1, 1: 2}").expect("the same key twice reads");

    assert_eq!(repeated, map(vec![("1", Value::Int(2))]));
}
