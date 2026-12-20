use serde::{Deserialize, Serialize};

use crate::{Decode, Encode, FormatError, FormatErrorKind, Json5};

/// A two-field record the tests encode and decode.
#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct Point {
    x: i32,
    y: i32,
}

fn decode_error(input: &[u8]) -> FormatError {
    <Json5 as Decode<Point>>::decode(input).expect_err("the input does not decode to a point")
}

#[test]
fn json5_round_trips() {
    let point = Point { x: 3, y: -4 };

    let bytes = <Json5 as Encode<Point>>::encode(&point).expect("a point encodes");
    let decoded = <Json5 as Decode<Point>>::decode(&bytes).expect("the encoded point decodes");

    assert_eq!(decoded, point);
}

#[test]
fn json5_locates_a_syntax_error() {
    let error = decode_error(b"{");

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
    assert!(error.location().is_some());
}

#[test]
fn json5_invalid_utf8_is_a_syntax_error() {
    let error = decode_error(b"\xff");

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
}

#[cfg(feature = "json")]
#[test]
fn json5_reads_plain_json() {
    let input = br#"{
        "name": "first\nsecond \u00e9",
        "nested": {"list": [1, {"deep": [true, null]}], "empty": {}},
        "max": 9223372036854775807,
        "ratio": 1.5,
        "flag": true,
        "nothing": null
    }"#;

    let json5: serde_json::Value =
        <Json5 as Decode<serde_json::Value>>::decode(input).expect("JSON5 reads the JSON");
    let json: serde_json::Value =
        <crate::Json as Decode<serde_json::Value>>::decode(input).expect("JSON reads the JSON");

    assert_eq!(json5, json);
}
