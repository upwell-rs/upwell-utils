//! Tests for `Json5`.

use serde::{Deserialize, Serialize};

use crate::formats::float_sweep::assert_floats_round_trip;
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

/// A record with two typed fields.
#[derive(Deserialize, Debug)]
#[allow(dead_code, reason = "the fields are only decoded")]
struct Typed {
    port: u16,
    on: bool,
}

/// A record with an unknown field holding `depth` nested arrays.
fn nested_unknown_field(depth: usize) -> Vec<u8> {
    format!(
        "{{x: 1, y: 2, extra: {}{}}}",
        "[".repeat(depth),
        "]".repeat(depth)
    )
    .into_bytes()
}

#[test]
fn json5_rejects_deep_nesting_with_a_location() {
    let error = decode_error(&nested_unknown_field(100_000));

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
    assert!(error.location().is_some());
    assert!(!error.to_string().contains("[[["));
}

#[test]
fn json5_reads_nesting_at_the_limit() {
    let at_limit = nested_unknown_field(127);
    let past_limit = nested_unknown_field(128);

    assert!(<Json5 as Decode<Point>>::decode(&at_limit).is_ok());
    assert_eq!(decode_error(&past_limit).kind(), FormatErrorKind::Syntax);
}

#[test]
fn json5_does_not_count_brackets_in_strings_or_comments() {
    let brackets = "[".repeat(300);
    let input = format!(
        "{{x: 1, // {brackets}\n y: 2, /* {brackets} */ s: \"{brackets}\", t: '\\'{brackets}'}}"
    );

    #[derive(Deserialize)]
    #[allow(dead_code, reason = "the fields are only decoded")]
    struct Loose {
        x: i32,
        y: i32,
    }

    assert!(<Json5 as Decode<Loose>>::decode(input.as_bytes()).is_ok());
}

#[test]
fn json5_wrong_type_is_a_data_error() {
    let port = <Json5 as Decode<Typed>>::decode(br#"{"port": "80", "on": true}"#)
        .expect_err("a string is not a port");
    let on = <Json5 as Decode<Typed>>::decode(br#"{"port": 80, "on": "yes"}"#)
        .expect_err("a string is not a bool");

    assert_eq!(port.kind(), FormatErrorKind::Data);
    assert_eq!(on.kind(), FormatErrorKind::Data);
}

#[test]
fn json5_malformed_numbers_are_syntax_errors() {
    for input in ["[1-2]", "1.2.3", "1e5e5"] {
        let error = <Json5 as Decode<Vec<i32>>>::decode(input.as_bytes())
            .expect_err("the number is malformed");

        assert_eq!(error.kind(), FormatErrorKind::Syntax, "{input}");
    }
}

#[test]
fn json5_locates_an_error_at_the_end_of_input() {
    let error = decode_error(b"{\n\n port: 1");

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
    assert_eq!(error.location().map(|location| location.line), Some(3));
}

#[test]
fn json5_counts_brackets_after_every_line_comment_terminator() {
    for terminator in ["\n", "\r", "\u{2028}", "\u{2029}"] {
        let deep = "[".repeat(100_000);
        let input = format!("{{x: 1, y: 2, // x{terminator}extra: {deep}}}");

        let error = decode_error(input.as_bytes());

        assert_eq!(error.kind(), FormatErrorKind::Syntax, "{terminator:?}");
        assert!(error.to_string().contains("nesting deeper than 128 levels"));
    }
}

#[test]
fn json5_counts_brackets_after_a_comment_with_other_multibyte_text() {
    let deep = "[".repeat(100_000);
    let input = format!("{{x: 1, y: 2, // é’ x\nextra: {deep}}}");

    let error = decode_error(input.as_bytes());

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
    assert!(error.to_string().contains("nesting deeper than 128 levels"));
}

/// A string that falls back to empty when its own deserialization fails, as a lenient wrapper
/// type does.
#[derive(Debug)]
struct Forgiving;

impl<'de> Deserialize<'de> for Forgiving {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let _ = String::deserialize(deserializer);

        Ok(Self)
    }
}

/// A record whose first field swallows the errors of its own string.
#[derive(Deserialize, Debug)]
#[allow(dead_code, reason = "the fields are only decoded")]
struct Swallowing {
    s: Forgiving,
    a: serde::de::IgnoredAny,
}

#[test]
fn json5_rejects_deep_nesting_after_a_swallowed_string_error() {
    let deep = "[".repeat(200_000);
    let input = format!("{{s: \"x\n, a: {deep}]]], t: \"}}");

    let error = <Json5 as Decode<Swallowing>>::decode(input.as_bytes())
        .expect_err("the string is not terminated");

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
}

/// `T` read from the field, or its default when that read fails, as `serde_with`'s
/// `DefaultOnError` does.
fn lenient<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(T::deserialize(deserializer).unwrap_or_default())
}

/// A record whose first field falls back to its default when the field does not read as `T`.
#[derive(Deserialize, Debug)]
#[serde(bound = "T: Deserialize<'de> + Default")]
#[allow(dead_code, reason = "the fields are only decoded")]
struct Lenient<T> {
    #[serde(deserialize_with = "lenient")]
    s: T,
    a: serde::de::IgnoredAny,
}

/// A nested record for a lenient struct field.
#[derive(Deserialize, Default, Debug)]
#[allow(dead_code, reason = "the field is only decoded")]
struct Inner {
    x: u8,
}

/// A document whose only field `s` is a string holding `a` with deep nesting, which the
/// target sees only if its read of `s` moves the parser into the string.
fn brackets_in_a_string() -> Vec<u8> {
    let depth = 200_000;
    format!(
        "{{s: \", a: {}{}, b: 1 \"}}",
        "[".repeat(depth),
        "]".repeat(depth)
    )
    .into_bytes()
}

fn assert_lenient_field_fails<T>()
where
    T: Default + for<'de> Deserialize<'de> + std::fmt::Debug,
{
    let error = <Json5 as Decode<Lenient<T>>>::decode(&brackets_in_a_string())
        .expect_err("the string holds no field a");

    assert_eq!(error.kind(), FormatErrorKind::Data);
    assert!(error.location().is_none());
}

#[test]
fn json5_lenient_fields_never_parse_inside_a_string() {
    assert_lenient_field_fails::<u32>();
    assert_lenient_field_fails::<bool>();
    assert_lenient_field_fails::<Vec<u8>>();
    assert_lenient_field_fails::<Inner>();
}

#[test]
fn json5_too_large_an_integer_is_a_data_error() {
    let error = <Json5 as Decode<u8>>::decode(b"18446744073709551615")
        .expect_err("the integer does not fit a u8");

    assert_eq!(error.kind(), FormatErrorKind::Data);
}

#[test]
fn json5_reads_non_finite_floats() {
    let floats = <Json5 as Decode<Vec<f64>>>::decode(b"[NaN, Infinity, -Infinity]")
        .expect("JSON5 has non-finite floats");

    assert!(floats[0].is_nan());
    assert_eq!(floats[1..], [f64::INFINITY, f64::NEG_INFINITY]);
}

/// The line terminators JSON5 knows, each with a name for assertion messages.
const TERMINATORS: [&str; 4] = ["\r", "\r\n", "\u{2028}", "\u{2029}"];

fn location_of(input: &[u8]) -> (usize, usize) {
    let location = decode_error(input)
        .location()
        .expect("the error has a location");

    (location.line, location.column)
}

#[test]
fn json5_end_of_input_counts_every_line_terminator() {
    for terminator in TERMINATORS {
        let input = format!("{{{terminator}\u{e9}");

        assert_eq!(location_of(input.as_bytes()), (2, 2), "{terminator:?}");
    }

    assert_eq!(location_of(b"{\r"), (2, 1));
}

#[test]
fn json5_invalid_utf8_counts_every_line_terminator() {
    for terminator in TERMINATORS {
        let mut input = format!("{{{terminator}ab").into_bytes();
        input.push(0xff);

        assert_eq!(location_of(&input), (2, 3), "{terminator:?}");
    }
}

#[test]
fn json5_depth_error_counts_every_line_terminator() {
    for terminator in TERMINATORS {
        let input = format!(
            "{{x: 1, y: 2,{terminator}extra: {}{}}}",
            "[".repeat(200),
            "]".repeat(200)
        );

        assert_eq!(location_of(input.as_bytes()), (2, 135), "{terminator:?}");
    }
}

#[test]
fn json5_parse_and_end_of_input_errors_agree_on_the_line() {
    for terminator in TERMINATORS {
        let parse = format!("{{{terminator}x: @}}");
        let end = format!("{{{terminator}x: 1,");

        let (parse_line, _) = location_of(parse.as_bytes());
        let (end_line, _) = location_of(end.as_bytes());

        assert_eq!(parse_line, 2, "{terminator:?}");
        assert_eq!(end_line, parse_line, "{terminator:?}");
    }
}

#[test]
fn json5_floats_round_trip_to_the_same_bits() {
    assert_floats_round_trip::<Json5>(&[]);
}
