#![cfg(any(feature = "json", feature = "toml", feature = "ron"))]

use serde::{Deserialize, Serialize};

/// A record the tests write and read.
#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct Point {
    x: i32,
    y: i32,
}

#[cfg(feature = "json")]
mod json {
    use super::Point;
    use crate::{Decode, Encode, Format, Json, Pretty};

    #[test]
    fn encode_is_indented() {
        let bytes =
            <Pretty<Json> as Encode<Point>>::encode(&Point { x: 1, y: 2 }).expect("encodes");
        let text = String::from_utf8(bytes).expect("utf-8");

        assert!(text.contains("\n  "), "not indented: {text:?}");
    }

    #[test]
    fn decode_equals_the_base_format() {
        let input = br#"{"x": 1, "y": 2}"#;

        let pretty = <Pretty<Json> as Decode<Point>>::decode(input).expect("decodes");
        let base = <Json as Decode<Point>>::decode(input).expect("decodes");

        assert_eq!(pretty, base);
    }

    #[test]
    fn identity_is_the_base_formats() {
        assert_eq!(<Pretty<Json> as Format>::ID, Json::ID);
        assert_eq!(<Pretty<Json> as Format>::LENIENT, Json::LENIENT);
        assert_eq!(<Pretty<Json> as Format>::EXTENSIONS, Json::EXTENSIONS);
    }
}

#[cfg(feature = "toml")]
#[test]
fn toml_encode_has_newlines() {
    use crate::{Encode, Pretty, Toml};

    let bytes = <Pretty<Toml> as Encode<Point>>::encode(&Point { x: 1, y: 2 }).expect("encodes");

    assert!(bytes.contains(&b'\n'));
}

#[cfg(feature = "ron")]
#[test]
fn ron_encode_has_newlines() {
    use crate::{Encode, Pretty, Ron};

    let bytes = <Pretty<Ron> as Encode<Point>>::encode(&Point { x: 1, y: 2 }).expect("encodes");

    assert!(bytes.contains(&b'\n'));
}
