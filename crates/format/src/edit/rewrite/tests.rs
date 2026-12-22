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
