//! `Rewrite`: the whole-document rewrite, which edits the decoded tree and writes it again in
//! the format's pretty form.

use std::error::Error;

use super::Rewrite;
use crate::edit::{Document, Value};
use crate::{Decode, Encode, Format, FormatError, FormatErrorKind, FormatId, Json};

fn open(text: &str) -> Rewrite<Json> {
    Rewrite::open(text).expect("the text is JSON")
}

#[test]
fn set_and_remove_round_trip() {
    let mut document = open(r#"{"server": {"port": 80, "host": "a"}, "debug": true}"#);

    document
        .set(&["server", "port"], &Value::Int(8080))
        .expect("the port is a key of a map");
    document
        .set(&["log", "level"], &Value::Str("info".to_string()))
        .expect("missing maps are created");

    assert!(document.remove(&["debug"]).expect("the root is a map"));
    assert!(!document.remove(&["missing"]).expect("the root is a map"));

    let text = document.finish().expect("the document writes");
    let read: serde_json::Value = serde_json::from_str(&text).expect("the output is JSON");

    assert!(text.contains("\n  "), "the output is pretty: {text}");
    assert_eq!(
        read,
        serde_json::json!({"server": {"port": 8080, "host": "a"}, "log": {"level": "info"}})
    );
}

#[test]
fn an_empty_text_is_an_empty_document() {
    let mut document = open("  \n");

    document
        .set(&["a"], &Value::Int(1))
        .expect("the root is a map");

    assert_eq!(
        document.finish().expect("the document writes"),
        "{\n  \"a\": 1\n}"
    );
}

#[test]
fn a_value_the_format_cannot_hold_is_an_error_with_the_path() {
    let mut document = open("{}");

    let error = document
        .set(&["a", "b"], &Value::Seq(vec![Value::Float(f64::NAN)]))
        .expect_err("JSON has no NaN");

    assert_eq!(error.kind(), FormatErrorKind::Data);
    assert_eq!(error.path(), Some("a.b[0]"));
    assert_eq!(
        error.reason(),
        Some("the format cannot write a non-finite float")
    );
}

#[test]
fn shape_errors_name_the_path() {
    let mut document = open(r#"{"a": 1}"#);

    let through_scalar = document
        .set(&["a", "b"], &Value::Null)
        .expect_err("`a` is not a map");
    let root = document.set(&[], &Value::Null).expect_err("the root stays");

    assert_eq!(through_scalar.path(), Some("a.b"));
    assert_eq!(
        through_scalar.reason(),
        Some("a parent of the key is not a map")
    );
    assert_eq!(root.reason(), Some("the document root is not replaced"));
}

#[test]
fn a_syntax_error_keeps_its_location_and_drops_its_source() {
    let Err(error) = Rewrite::<Json>::open("{\n  \"a\": }") else {
        panic!("the text is not JSON");
    };

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
    assert!(error.location().is_some());
    assert!(error.source().is_none());
}

#[test]
fn debug_prints_the_format_only() {
    let document = open(r#"{"password": "hunter2"}"#);

    assert_eq!(
        format!("{document:?}"),
        "Rewrite { format: FormatId(\"json\"), .. }"
    );
}

/// A format defined outside the crate's pretty forms, with a writer of its own.
struct Foreign;

/// `Foreign`'s writer: compact JSON.
struct ForeignWriter;

impl Format for Foreign {
    const ID: FormatId = FormatId::new("foreign");
}

impl Format for ForeignWriter {
    const ID: FormatId = FormatId::new("foreign");
}

impl Decode<Value> for Foreign {
    fn decode(bytes: &[u8]) -> Result<Value, FormatError> {
        Json::decode(bytes)
    }
}

impl Encode<Value> for ForeignWriter {
    fn encode(value: &Value) -> Result<Vec<u8>, FormatError> {
        Json::encode(value)
    }
}

#[test]
fn a_format_outside_the_crate_names_its_own_writer() {
    let mut document =
        Rewrite::<Foreign, ForeignWriter>::open(r#"{"a": 1}"#).expect("the text is JSON");

    document
        .set(&["b"], &Value::Int(2))
        .expect("the root is a map");

    assert_eq!(
        document.finish().expect("the document writes"),
        r#"{"a":1,"b":2}"#
    );
}

#[cfg(feature = "json5")]
#[test]
fn a_value_the_writer_cannot_hold_is_refused_and_one_already_there_is_not() {
    use crate::Json5;

    let mut document =
        Rewrite::<Json5, Json>::open("{old: NaN}").expect("the text is JSON5 with a NaN");

    let error = document
        .set(&["n"], &Value::Float(f64::NAN))
        .expect_err("the writer turns NaN into null");

    document
        .set(&["m"], &Value::Int(1))
        .expect("the writer writes an integer");

    assert_eq!(error.format(), Json::ID);
    assert_eq!(error.path(), Some("n"));
    assert_eq!(
        error.reason(),
        Some("the format cannot write a non-finite float")
    );
    assert_eq!(
        document.finish().expect("the document writes"),
        r#"{"old":null,"m":1}"#
    );
}

#[cfg(feature = "yaml")]
#[test]
fn keys_that_read_as_the_same_string_are_a_data_error_with_a_reason() {
    for (text, line) in [("1: hunter2\n\"1\": b\n", 1), ("1: a\n0x1: b\n'1': c\n", 1)] {
        let Err(error) = Rewrite::<crate::Yaml>::open(text) else {
            panic!("one of the entries would be lost");
        };

        assert_eq!(error.kind(), FormatErrorKind::Data, "{text:?}");
        assert_eq!(
            error.reason(),
            Some("two different keys of a map read as the same string"),
            "{text:?}"
        );
        assert_eq!(error.location().map(|at| at.line), Some(line), "{text:?}");
        assert!(error.source().is_none(), "{text:?}");
    }
}

#[cfg(feature = "yaml")]
#[test]
fn a_key_that_reads_like_the_reason_is_not_the_reason() {
    const REASON: &str = "two different keys of a map read as the same string";

    for text in [
        format!("{REASON}: {{[]: 1}}\n"),
        format!("\"{REASON} at line 1 column 2\": {{[]: 1}}\n"),
        format!("\"a: {REASON}\": {{[]: 1}}\n"),
    ] {
        let Err(error) = Rewrite::<crate::Yaml>::open(&text) else {
            panic!("a sequence is no key");
        };

        assert_eq!(error.reason(), None, "{text:?}");
        assert!(error.location().is_some(), "{text:?}");
    }

    let Err(error) = Rewrite::<crate::Yaml>::open("m:\n  1: a\n  '1': b\n") else {
        panic!("one of the entries would be lost");
    };

    assert_eq!(error.reason(), Some(REASON));
}

#[cfg(feature = "ron")]
#[test]
fn ron_keys_that_read_as_the_same_string_have_the_reason() {
    let Err(error) = Rewrite::<crate::Ron>::open("{1: 2, \"1\": 3}") else {
        panic!("one of the entries would be lost");
    };

    assert_eq!(
        error.reason(),
        Some("two different keys of a map read as the same string")
    );
}
