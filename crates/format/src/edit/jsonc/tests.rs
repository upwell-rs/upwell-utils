//! The JSON-family editor: each format keeps comments and layout, writes what it can hold, and
//! refuses what it cannot, with the path of the offending node.

use crate::FormatErrorKind;
use crate::edit::testing::{Op, applied, assert_repeated_keys_are_refused, set_error, string};
use crate::edit::{Document, Edit, Value};

#[cfg(any(feature = "json", feature = "sonic-rs"))]
const JSON: &str = r#"{
  "name": "app",
  "port": 8080,
  "server": {
    "host": "localhost",
    "inline": { "a": 1 }
  },
  "hosts": ["a", "b"]
}
"#;

#[cfg(feature = "json5")]
const JSON5: &str = r#"// Settings for the app.
{
  name: 'app', // the name
  port: 8080,
  server: {
    host: 'localhost',
  },
  ratio: Infinity,
}
"#;

#[cfg(any(feature = "json", feature = "sonic-rs"))]
fn assert_preserves_strict_json<F: Edit>() {
    let set = applied::<F>(JSON, &[Op::Set("server.host", string("example.org"))]);
    let added = applied::<F>(
        JSON,
        &[
            Op::Set("debug", Value::Bool(true)),
            Op::Set("logging.level.root", string("debug")),
        ],
    );
    let removed = applied::<F>(JSON, &[Op::Remove("name"), Op::Remove("hosts")]);

    assert_eq!(set, JSON.replace("\"localhost\"", "\"example.org\""));
    assert_eq!(
        added,
        JSON.replace(
            "  \"hosts\": [\"a\", \"b\"]\n",
            "  \"hosts\": [\"a\", \"b\"],\n  \"debug\": true,\n  \"logging\": {\n    \"level\": {\n      \"root\": \"debug\"\n    }\n  }\n",
        )
    );
    assert_eq!(
        removed,
        "{\n  \"port\": 8080,\n  \"server\": {\n    \"host\": \"localhost\",\n    \"inline\": { \"a\": 1 }\n  }\n}\n"
    );
    assert!(serde_json::from_str::<serde_json::Value>(&added).is_ok());
}

#[cfg(any(feature = "json", feature = "sonic-rs"))]
fn assert_refuses_what_it_cannot_hold<F: Edit>() {
    let not_a_map = set_error::<F>(JSON, "hosts.first", &string("x"));
    let root = set_error::<F>("[1]", "a", &string("x"));
    let nan = set_error::<F>(JSON, "ratio", &Value::Float(f64::NAN));

    assert_eq!(not_a_map.kind(), FormatErrorKind::Data);
    assert_eq!(not_a_map.path(), Some("hosts.first"));
    assert_eq!(root.kind(), FormatErrorKind::Data);
    assert_eq!(root.path(), Some("a"));
    assert_eq!(nan.path(), Some("ratio"));
}

/// An infinite float is refused with its path, a reason and no source.
#[cfg(any(feature = "json", feature = "sonic-rs"))]
fn assert_refuses_infinity<F: Edit>() {
    let error = set_error::<F>(JSON, "server.ratio", &Value::Float(f64::INFINITY));

    assert_eq!(error.path(), Some("server.ratio"));
    assert_eq!(error.format(), F::ID);
    assert!(error.reason().is_some());
    assert!(std::error::Error::source(&error).is_none());
}

#[cfg(feature = "json")]
mod json {
    use super::*;
    use crate::Json;

    #[test]
    fn keeps_its_layout() {
        assert_preserves_strict_json::<Json>();
    }

    #[test]
    fn refuses_what_it_cannot_hold() {
        assert_refuses_what_it_cannot_hold::<Json>();
    }

    #[test]
    fn a_comment_and_an_unquoted_key_survive_and_the_new_value_is_strict_json() {
        let text = "{\n  // the port\n  port: 80,\n}\n";
        let written = applied::<Json>(
            text,
            &[
                Op::Set("name", string("app")),
                Op::Set("ratio", Value::Float(1.5)),
            ],
        );

        assert!(written.contains("// the port"), "{written}");
        assert!(written.contains("port: 80"), "{written}");
        assert!(written.contains("\"name\": \"app\""), "{written}");
        assert!(written.contains("\"ratio\": 1.5"), "{written}");
    }

    #[test]
    fn setting_infinity_is_an_error_with_the_path() {
        assert_refuses_infinity::<Json>();
    }

    #[test]
    fn a_one_line_object_is_spread_over_lines_to_take_a_key() {
        let written = applied::<Json>(JSON, &[Op::Set("server.inline.b", Value::Float(1.5))]);

        assert_eq!(
            written,
            JSON.replace(
                "\"inline\": { \"a\": 1 }",
                "\"inline\": {\n      \"a\": 1,\n      \"b\": 1.5\n    }",
            )
        );
    }

    #[test]
    fn an_empty_text_is_a_new_document() {
        let written = applied::<Json>(
            " \n",
            &[
                Op::Set("server.port", Value::Int(8080)),
                Op::Set("ratio", Value::Float(2.0)),
            ],
        );

        assert_eq!(
            written.trim(),
            "{\n  \"server\": {\n    \"port\": 8080\n  },\n  \"ratio\": 2.0\n}"
        );
    }

    #[test]
    fn a_repeated_key_is_not_edited_and_the_rest_is() {
        assert_repeated_keys_are_refused::<Json>(
            r#"{"a":1,"\u0061":2,"m":{"x":1},"m":{"x":2},"z":1}"#,
        );
    }

    #[test]
    fn a_syntax_error_has_a_location_and_no_source() {
        let error = Json::open("{ \"a\": }").err().expect("not well formed");

        assert_eq!(error.kind(), FormatErrorKind::Syntax);
        assert!(error.location().is_some());
        assert!(std::error::Error::source(&error).is_none());
    }

    #[test]
    fn removing_an_absent_key_is_false() {
        let mut document = Json::open(JSON).expect("opens");

        assert!(!document.remove(&["absent"]).expect("removes"));
        assert!(!document.remove(&["port", "x"]).expect("removes"));
        assert!(document.remove(&[]).is_err());
        assert!(document.set(&[], &Value::Null).is_err());
    }
}

#[cfg(feature = "sonic-rs")]
mod sonic {
    use super::*;
    use crate::SonicJson;

    #[test]
    fn keeps_its_layout() {
        assert_preserves_strict_json::<SonicJson>();
    }

    #[test]
    fn refuses_what_it_cannot_hold() {
        assert_refuses_what_it_cannot_hold::<SonicJson>();
    }

    #[test]
    fn setting_infinity_is_an_error_with_the_path() {
        assert_refuses_infinity::<SonicJson>();
    }
}

#[cfg(feature = "json5")]
mod json5 {
    use super::*;
    use crate::Json5;

    #[test]
    fn comments_unquoted_keys_and_trailing_commas_survive() {
        let written = applied::<Json5>(
            JSON5,
            &[
                Op::Set("server.host", string("example.org")),
                Op::Set("ratio", Value::Float(f64::NEG_INFINITY)),
            ],
        );

        assert_eq!(
            written,
            JSON5
                .replace("host: 'localhost'", "host: \"example.org\"")
                .replace("ratio: Infinity", "ratio: -Infinity")
        );
    }

    #[test]
    fn a_new_key_is_written_like_its_siblings() {
        let written = applied::<Json5>(
            JSON5,
            &[
                Op::Set("debug", Value::Bool(true)),
                Op::Set("logging.level.root", string("debug")),
            ],
        );

        assert_eq!(
            written,
            JSON5.replace(
                "  ratio: Infinity,\n",
                "  ratio: Infinity,\n  debug: true,\n  logging: {\n    level: {\n      root: \"debug\",\n    },\n  },\n",
            )
        );
    }

    #[test]
    fn a_single_quoted_object_gets_single_quoted_keys() {
        let written = applied::<Json5>("{ 'a': 1 }", &[Op::Set("my-key", Value::Int(2))]);

        assert_eq!(written, "{\n  'a': 1,\n  'my-key': 2\n}");
    }

    #[test]
    fn a_key_that_is_not_an_identifier_keeps_its_quotes() {
        let written = applied::<Json5>(JSON5, &[Op::Set("my-key", Value::Int(1))]);

        assert!(written.contains("  \"my-key\": 1,\n"), "{written}");
    }

    #[test]
    fn a_removed_key_takes_its_comma_and_comment() {
        let written = applied::<Json5>(JSON5, &[Op::Remove("name"), Op::Remove("ratio")]);

        assert_eq!(
            written,
            JSON5
                .replace("  name: 'app', // the name\n", "")
                .replace("  ratio: Infinity,\n", "")
        );
    }

    #[test]
    fn a_float_with_no_fraction_is_written_as_a_float() {
        let written = applied::<Json5>(JSON5, &[Op::Set("ratio", Value::Float(2.0))]);

        assert!(written.contains("ratio: 2.0"), "{written}");
    }

    #[test]
    fn a_key_that_starts_like_a_literal_is_quoted_when_the_parser_needs_it() {
        let quoted = ["true", "false", "null", "true_value", "false_x", "null_"];
        let bare = [
            "trueish",
            "true1",
            "nullable",
            "Infinity_x",
            "NaN",
            "a_true",
        ];
        let written = quoted
            .map(|key| (key, format!("\"{key}\"")))
            .into_iter()
            .chain(bare.map(|key| (key, key.to_string())));

        for (key, expected) in written {
            let written = applied::<Json5>("{ a: 1 }", &[Op::Set(key, Value::Int(2))]);

            assert_eq!(written, format!("{{\n  a: 1,\n  {expected}: 2\n}}"));
            assert!(Json5::open(&written).is_ok(), "{written}");
        }
    }

    #[test]
    fn a_repeated_key_is_not_edited_and_the_rest_is() {
        assert_repeated_keys_are_refused::<Json5>("{a: 1, 'a': 2, m: {x: 1}, m: {x: 2}, z: 1}");
    }
}
