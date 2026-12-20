use crate::FormatErrorKind;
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

fn string(text: &str) -> Value {
    Value::Str(text.to_string())
}

fn segments(path: &str) -> Vec<&str> {
    path.split('.').collect()
}

fn sets<F: Edit>(text: &str, edits: &[(&str, Value)]) -> String {
    let mut document = F::open(text).expect("the fixture opens");

    for (path, value) in edits {
        document
            .set(&segments(path), value)
            .expect("the set applies");
    }

    document.finish().expect("the document writes")
}

fn removes<F: Edit>(text: &str, paths: &[&str]) -> String {
    let mut document = F::open(text).expect("the fixture opens");

    for path in paths {
        assert!(
            document
                .remove(&segments(path))
                .expect("the remove applies")
        );
    }

    document.finish().expect("the document writes")
}

fn set_error<F: Edit>(text: &str, path: &str, value: &Value) -> crate::FormatError {
    let mut document = F::open(text).expect("the fixture opens");

    document
        .set(&segments(path), value)
        .expect_err("the set is refused")
}

#[cfg(any(feature = "json", feature = "sonic-rs"))]
fn assert_preserves_strict_json<F: Edit>() {
    let set = sets::<F>(JSON, &[("server.host", string("example.org"))]);
    let added = sets::<F>(
        JSON,
        &[
            ("debug", Value::Bool(true)),
            ("logging.level.root", string("debug")),
        ],
    );
    let removed = removes::<F>(JSON, &["name", "hosts"]);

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
    let infinite = set_error::<F>(JSON, "server.ratio", &Value::Float(f64::INFINITY));

    assert_eq!(not_a_map.kind(), FormatErrorKind::Data);
    assert_eq!(not_a_map.path(), Some("hosts"));
    assert_eq!(root.kind(), FormatErrorKind::Data);
    assert_eq!(root.path(), Some(""));
    assert_eq!(nan.path(), Some("ratio"));
    assert_eq!(infinite.path(), Some("server.ratio"));
    assert!(infinite.reason().is_some());
    assert!(std::error::Error::source(&infinite).is_none());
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
        let written = sets::<Json>(
            text,
            &[("name", string("app")), ("ratio", Value::Float(1.5))],
        );

        assert!(written.contains("// the port"), "{written}");
        assert!(written.contains("port: 80"), "{written}");
        assert!(written.contains("\"name\": \"app\""), "{written}");
        assert!(written.contains("\"ratio\": 1.5"), "{written}");
    }

    #[test]
    fn setting_infinity_is_an_error_with_the_path() {
        let error = set_error::<Json>(JSON, "server.ratio", &Value::Float(f64::INFINITY));

        assert_eq!(error.path(), Some("server.ratio"));
        assert_eq!(error.format(), <Json as crate::Format>::ID);
    }

    #[test]
    fn a_one_line_object_is_spread_over_lines_to_take_a_key() {
        let written = sets::<Json>(JSON, &[("server.inline.b", Value::Float(1.5))]);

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
        let written = sets::<Json>(
            " \n",
            &[
                ("server.port", Value::Int(8080)),
                ("ratio", Value::Float(2.0)),
            ],
        );

        assert_eq!(
            written.trim(),
            "{\n  \"server\": {\n    \"port\": 8080\n  },\n  \"ratio\": 2.0\n}"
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
}

#[cfg(feature = "json5")]
mod json5 {
    use super::*;
    use crate::Json5;

    #[test]
    fn comments_unquoted_keys_and_trailing_commas_survive() {
        let written = sets::<Json5>(
            JSON5,
            &[
                ("server.host", string("example.org")),
                ("ratio", Value::Float(f64::NEG_INFINITY)),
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
        let written = sets::<Json5>(
            JSON5,
            &[
                ("debug", Value::Bool(true)),
                ("logging.level.root", string("debug")),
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
        let written = sets::<Json5>("{ 'a': 1 }", &[("my-key", Value::Int(2))]);

        assert_eq!(written, "{\n  'a': 1,\n  'my-key': 2\n}");
    }

    #[test]
    fn a_key_that_is_not_an_identifier_keeps_its_quotes() {
        let written = sets::<Json5>(JSON5, &[("my-key", Value::Int(1))]);

        assert!(written.contains("  \"my-key\": 1,\n"), "{written}");
    }

    #[test]
    fn a_removed_key_takes_its_comma_and_comment() {
        let written = removes::<Json5>(JSON5, &["name", "ratio"]);

        assert_eq!(
            written,
            JSON5
                .replace("  name: 'app', // the name\n", "")
                .replace("  ratio: Infinity,\n", "")
        );
    }

    #[test]
    fn a_float_with_no_fraction_is_refused() {
        let error = set_error::<Json5>(JSON5, "ratio", &Value::Float(2.0));

        assert_eq!(error.kind(), FormatErrorKind::Data);
        assert_eq!(error.path(), Some("ratio"));
    }
}
