#[cfg(any(
    feature = "json",
    feature = "toml",
    feature = "yaml",
    feature = "postcard"
))]
use serde::{Deserialize, Serialize};

#[cfg(any(feature = "json", feature = "toml", feature = "yaml"))]
use crate::Location;
#[cfg(any(
    feature = "json",
    feature = "toml",
    feature = "yaml",
    feature = "postcard"
))]
use crate::{Decode, Encode, FormatError, FormatErrorKind};

#[cfg(any(
    feature = "json",
    feature = "toml",
    feature = "yaml",
    feature = "postcard"
))]
/// A two-field record the format tests encode and decode.
#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct Point {
    x: i32,
    y: i32,
}

#[cfg(any(
    feature = "json",
    feature = "toml",
    feature = "yaml",
    feature = "postcard"
))]
fn round_trip<F: Encode<Point> + Decode<Point>>() {
    let point = Point { x: 3, y: -4 };

    let bytes = F::encode(&point).expect("a point encodes");
    let decoded = <F as Decode<Point>>::decode(&bytes).expect("the encoded point decodes");

    assert_eq!(decoded, point);
}

#[cfg(any(
    feature = "json",
    feature = "toml",
    feature = "yaml",
    feature = "postcard"
))]
fn decode_error<F: Decode<Point>>(input: &[u8], kind: FormatErrorKind) -> FormatError {
    let error = F::decode(input).expect_err("the input does not decode to a point");

    assert_eq!(error.kind(), kind);

    error
}

#[cfg(feature = "json")]
#[test]
fn json_round_trips() {
    round_trip::<crate::Json>();
}

#[cfg(feature = "json")]
#[test]
fn json_locates_a_syntax_error() {
    let input = b"{\"x\": 1,\n \"y\": }";

    let error = decode_error::<crate::Json>(input, FormatErrorKind::Syntax);

    assert_eq!(error.location(), Some(Location { line: 2, column: 7 }));
    assert_eq!(error.to_string(), "json: syntax error at line 2, column 7");
}

#[cfg(feature = "json")]
#[test]
fn json_wrong_shape_is_a_data_error() {
    let _ = decode_error::<crate::Json>(b"{\"x\": 1}", FormatErrorKind::Data);
}

#[cfg(feature = "json")]
#[test]
fn json_empty_input_reports_a_column_from_one() {
    let error = decode_error::<crate::Json>(b"", FormatErrorKind::Syntax);

    assert_eq!(error.location(), Some(Location { line: 1, column: 1 }));
}

#[cfg(feature = "toml")]
#[test]
fn toml_round_trips() {
    round_trip::<crate::Toml>();
}

#[cfg(feature = "toml")]
#[test]
fn toml_locates_a_syntax_error() {
    let input = b"x = 1\ny = = 2\n";

    let error = decode_error::<crate::Toml>(input, FormatErrorKind::Syntax);

    assert_eq!(error.location(), Some(Location { line: 2, column: 5 }));
}

#[cfg(feature = "toml")]
#[test]
fn toml_wrong_type_and_missing_field_are_data_errors() {
    let _ = decode_error::<crate::Toml>(b"x = \"a\"\ny = 2\n", FormatErrorKind::Data);
    let _ = decode_error::<crate::Toml>(b"x = 1\n", FormatErrorKind::Data);
}

#[cfg(feature = "toml")]
#[test]
fn toml_invalid_utf8_is_a_syntax_error_at_the_bad_byte() {
    let input = b"x = 1\ny = \"\xc3\xa9\xff\"\n";

    let error = decode_error::<crate::Toml>(input, FormatErrorKind::Syntax);

    assert_eq!(error.location(), Some(Location { line: 2, column: 7 }));
}

#[cfg(feature = "yaml")]
#[test]
fn yaml_round_trips() {
    round_trip::<crate::Yaml>();
}

#[cfg(feature = "yaml")]
#[test]
fn yaml_locates_a_syntax_error() {
    let input = b"x: 1\ny: [2\n";

    let error = decode_error::<crate::Yaml>(input, FormatErrorKind::Syntax);

    assert!(error.location().is_some());
}

#[cfg(feature = "yaml")]
#[test]
fn yaml_wrong_type_and_missing_field_are_data_errors() {
    let _ = decode_error::<crate::Yaml>(b"x: a\ny: 2\n", FormatErrorKind::Data);
    let _ = decode_error::<crate::Yaml>(b"x: 1\n", FormatErrorKind::Data);
}

/// The location of the syntax error in `template` with `word` in place of `{}`.
#[cfg(any(feature = "json", feature = "toml", feature = "yaml"))]
fn location_with<F: Decode<Point>>(template: &str, word: &str) -> Location {
    let input = template.replace("{}", word);
    let error = decode_error::<F>(input.as_bytes(), FormatErrorKind::Syntax);

    error.location().expect("the syntax error is located")
}

#[cfg(feature = "json")]
#[test]
fn json_counts_the_column_in_characters() {
    let template = "{\"z\": \"{}\", \"y\": }";

    let ascii = location_with::<crate::Json>(template, "eee");
    let accented = location_with::<crate::Json>(template, "\u{e9}\u{e9}\u{e9}");

    assert_eq!(accented, ascii);
}

#[cfg(feature = "json")]
#[test]
fn json_counts_a_column_ending_inside_a_multi_byte_character() {
    let template = "[\"{}";

    let ascii = location_with::<crate::Json>(template, "e");
    let accented = location_with::<crate::Json>(template, "\u{e9}");

    assert_eq!(accented, ascii);
}

#[cfg(feature = "toml")]
#[test]
fn toml_counts_the_column_in_characters() {
    let template = "x = \"{}\", y = = 2";

    let ascii = location_with::<crate::Toml>(template, "eee");
    let accented = location_with::<crate::Toml>(template, "\u{e9}\u{e9}\u{e9}");

    assert_eq!(accented, ascii);
}

#[cfg(feature = "yaml")]
#[test]
fn yaml_counts_the_column_in_characters() {
    let template = "x: \"{}\"\ny: [2\n";

    let ascii = location_with::<crate::Yaml>(template, "eee");
    let accented = location_with::<crate::Yaml>(template, "\u{e9}\u{e9}\u{e9}");

    assert_eq!(accented, ascii);
}

#[cfg(feature = "postcard")]
#[test]
fn postcard_round_trips() {
    round_trip::<crate::Postcard>();
}

#[cfg(feature = "postcard")]
#[test]
fn postcard_reports_truncated_input_as_data() {
    let error = decode_error::<crate::Postcard>(&[0x80], FormatErrorKind::Data);

    assert_eq!(error.location(), None);
}
