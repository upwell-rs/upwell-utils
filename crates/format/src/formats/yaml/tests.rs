//! Tests for `Yaml`.

use std::collections::BTreeMap;

use crate::formats::float_sweep::assert_floats_round_trip;
use crate::{Decode, FormatError, FormatErrorKind, Location, Yaml};

#[test]
fn yaml_floats_round_trip_to_the_same_bits() {
    assert_floats_round_trip::<Yaml>(&[]);
}

/// `text` decoded as a map of integers.
fn ints(text: &str) -> Result<BTreeMap<String, i64>, FormatError> {
    Yaml::decode(text.as_bytes())
}

#[test]
fn a_byte_order_mark_is_not_content() {
    for text in [
        "a: 1\nb: 2\n",
        "a: 1\r\nb: 2\r\n",
        "---\na: 1\nb: 2\n",
        "%YAML 1.2\n---\na: 1\nb: 2\n",
        "# c\na: 1\nb: 2\n",
        "{a: 1, b: 2}\n",
    ] {
        let read = ints(&format!("\u{feff}{text}")).expect("the text is YAML");

        assert_eq!(read, ints(text).expect("the text is YAML"), "{text:?}");
    }

    assert_eq!(ints("\u{feff}").expect("empty"), ints("").expect("empty"));
}

#[test]
fn an_error_after_a_byte_order_mark_is_located_as_without_it() {
    let cases = [
        ("a: x\n", FormatErrorKind::Data, (1, 4)),
        ("a: 1\nb: x\n", FormatErrorKind::Data, (2, 4)),
        ("a: 1\nb: @\n", FormatErrorKind::Syntax, (2, 4)),
        ("a: @\n", FormatErrorKind::Syntax, (1, 4)),
    ];

    for (text, kind, (line, column)) in cases {
        for text in [text.to_string(), format!("\u{feff}{text}")] {
            let error = ints(&text).expect_err("the text is no map of integers");

            assert_eq!(error.kind(), kind, "{text:?}");
            assert_eq!(error.location(), Location::new(line, column), "{text:?}");
        }
    }
}
