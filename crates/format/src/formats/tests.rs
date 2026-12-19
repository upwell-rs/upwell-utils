use serde::{Deserialize, Serialize};

use crate::{Decode, Encode, FormatErrorKind, Location};

#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct Point {
    x: i32,
    y: i32,
}

fn round_trip<F: Encode<Point> + Decode<Point>>() {
    let point = Point { x: 3, y: -4 };

    let bytes = F::encode(&point).unwrap();
    let decoded = <F as Decode<Point>>::decode(&bytes).unwrap();

    assert_eq!(decoded, point);
}

fn syntax_error<F: Decode<Point>>(input: &[u8]) -> crate::FormatError {
    let error = F::decode(input).unwrap_err();

    assert_eq!(error.kind(), FormatErrorKind::Syntax);

    error
}

#[cfg(feature = "json")]
#[test]
fn json_round_trips_and_locates_a_syntax_error() {
    round_trip::<crate::Json>();

    let error = syntax_error::<crate::Json>(b"{\"x\": 1,\n \"y\": }");

    assert_eq!(error.location(), Some(Location { line: 2, column: 7 }));
    assert_eq!(error.to_string(), "json: syntax error at line 2, column 7");
}

#[cfg(feature = "json")]
#[test]
fn json_wrong_shape_is_a_data_error() {
    let error = <crate::Json as Decode<Point>>::decode(b"{\"x\": 1}").unwrap_err();

    assert_eq!(error.kind(), FormatErrorKind::Data);
}

#[cfg(feature = "toml")]
#[test]
fn toml_round_trips_and_locates_a_syntax_error() {
    round_trip::<crate::Toml>();

    let error = syntax_error::<crate::Toml>(b"x = 1\ny = = 2\n");

    assert_eq!(error.location(), Some(Location { line: 2, column: 5 }));
}

#[cfg(feature = "yaml")]
#[test]
fn yaml_round_trips_and_locates_a_syntax_error() {
    round_trip::<crate::Yaml>();

    let error = syntax_error::<crate::Yaml>(b"x: 1\ny: [2\n");

    assert!(error.location().is_some());
}

#[cfg(feature = "postcard")]
#[test]
fn postcard_round_trips_and_reports_truncated_input_as_data() {
    round_trip::<crate::Postcard>();

    let error = <crate::Postcard as Decode<Point>>::decode(&[0x80]).unwrap_err();

    assert_eq!(error.kind(), FormatErrorKind::Data);
    assert_eq!(error.location(), None);
}
