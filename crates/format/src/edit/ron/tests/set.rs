//! Setting values: replacing one in place, and adding keys in their siblings' style.

use super::{edit, int, set};
use crate::edit::Value;
use crate::edit::check::NOT_A_MAP;
use crate::edit::testing::{Op, map, string};
use crate::edit::{Document, Edit};
use crate::{FormatError, FormatErrorKind, Ron};

/// A hand-written file: a header, line, block and nested block comments, a named struct, an
/// anonymous struct and a map.
const FILE: &str = r#"#![enable(implicit_some)]
// The app's settings.
Config(
    /* the name, /* nested ) */ shown in the title */
    name: "app (main)", // the title
    server: (
        host: "localhost",
        port: 8080,
    ),
    tags: {
        "a": 1,
        "b": 2,
    },
)
"#;

#[test]
fn setting_a_field_changes_only_its_value() {
    let written = set(FILE, "server.port", int(9090));

    assert_eq!(written, FILE.replace("8080", "9090"));
}

#[test]
fn setting_a_field_beside_comments_keeps_them() {
    let written = set(FILE, "name", string("web"));

    assert_eq!(written, FILE.replace("\"app (main)\"", "\"web\""));
}

#[test]
fn setting_a_map_key_changes_only_its_value() {
    let written = set(FILE, "tags.b", Value::Bool(false));

    assert_eq!(written, FILE.replace("\"b\": 2", "\"b\": false"));
}

#[test]
fn a_new_field_follows_its_siblings() {
    let written = set(FILE, "server.tls", Value::Bool(true));

    assert_eq!(
        written,
        FILE.replace("port: 8080,\n", "port: 8080,\n        tls: true,\n")
    );
}

#[test]
fn a_new_map_key_is_quoted_and_follows_its_siblings() {
    let written = set(FILE, "tags.c", int(3));

    assert_eq!(
        written,
        FILE.replace("\"b\": 2,\n", "\"b\": 2,\n        \"c\": 3,\n")
    );
}

#[test]
fn a_new_entry_goes_after_a_trailing_comment() {
    let text = "(\n    a: 1,\n    b: 2, // the last\n)\n";

    assert_eq!(
        set(text, "c", int(3)),
        "(\n    a: 1,\n    b: 2, // the last\n    c: 3,\n)\n"
    );
    assert_eq!(
        set("(\n    a: 1 // only\n)\n", "b", int(2)),
        "(\n    a: 1, // only\n    b: 2\n)\n"
    );
}

#[test]
fn a_new_entry_without_a_trailing_comma_stays_without_one() {
    assert_eq!(
        set("(\n    a: 1,\n    b: 2\n)", "c", int(3)),
        "(\n    a: 1,\n    b: 2,\n    c: 3\n)"
    );
}

#[test]
fn a_new_entry_on_one_line_stays_on_it() {
    let cases = [
        ("(a: 1, b: 2)", "(a: 1, b: 2, c: 3)"),
        ("(a: 1, b: 2,)", "(a: 1, b: 2, c: 3,)"),
        ("Name(a: 1)", "Name(a: 1, c: 3)"),
        ("{\"a\": 1}", "{\"a\": 1, \"c\": 3}"),
    ];

    for (text, expected) in cases {
        assert_eq!(set(text, "c", int(3)), expected, "{text}");
    }
}

#[test]
fn a_new_table_is_written_as_a_map_at_its_entrys_indentation() {
    let written = set(FILE, "server.logging.level", string("debug"));

    assert_eq!(
        written,
        FILE.replace(
            "port: 8080,\n",
            "port: 8080,\n        logging: {\n            \"level\": \"debug\",\n        },\n"
        )
    );
}

#[test]
fn a_replaced_table_is_indented_like_the_value_it_replaces() {
    let written = set(FILE, "server", map(vec![("port", int(1))]));

    assert_eq!(
        written,
        FILE.replace(
            "(\n        host: \"localhost\",\n        port: 8080,\n    )",
            "{\n        \"port\": 1,\n    }"
        )
    );
}

#[test]
fn an_empty_map_gains_its_first_key_one_level_deeper() {
    assert_eq!(
        set("(\n    extra: {},\n)", "extra.a", int(1)),
        "(\n    extra: {\n        \"a\": 1,\n    },\n)"
    );
    assert_eq!(
        set("{ /* none yet */ }", "a", int(1)),
        "{\n    \"a\": 1, /* none yet */ }"
    );
}

#[test]
fn raw_identifiers_and_raw_strings_are_read_as_ron_reads_them() {
    let text = "(\n    r#type: r#\"a \"(quoted\"#,\n    r#my-key: 'c',\n)\n";

    assert_eq!(
        set(text, "type", string("b")),
        "(\n    r#type: \"b\",\n    r#my-key: 'c',\n)\n"
    );
    assert_eq!(
        set(text, "my-key", int(1)),
        "(\n    r#type: r#\"a \"(quoted\"#,\n    r#my-key: 1,\n)\n"
    );
    assert_eq!(
        set(text, "new-key", int(1)),
        "(\n    r#type: r#\"a \"(quoted\"#,\n    r#my-key: 'c',\n    r#new-key: 1,\n)\n"
    );
}

#[test]
fn map_keys_are_matched_as_ron_reads_them() {
    let text = "{\n    1: \"one\",\n    'c': \"char\",\n    \"\\u{61}\": \"escaped\",\n}";

    assert_eq!(
        set(text, "1", int(1)),
        text.replace("\"one\"", "1"),
        "an integer key"
    );
    assert_eq!(
        set(text, "c", int(1)),
        text.replace("\"char\"", "1"),
        "a char key"
    );
    assert_eq!(
        set(text, "a", int(1)),
        text.replace("\"escaped\"", "1"),
        "an escaped key"
    );
}

#[test]
fn a_repeated_key_sets_the_entry_ron_reads() {
    assert_eq!(set("(a: 1, a: 2)", "a", int(3)), "(a: 1, a: 3)");
}

#[test]
fn a_path_sees_through_some() {
    assert_eq!(
        set("(server: Some((port: 1)))", "server.port", int(2)),
        "(server: Some((port: 2)))"
    );
    assert_eq!(
        set(
            "#![enable(unwrap_variant_newtypes)]\n(server: Some(port: 1))",
            "server.host",
            string("h")
        ),
        "#![enable(unwrap_variant_newtypes)]\n(server: Some(port: 1, host: \"h\"))"
    );
}

#[test]
fn an_empty_document_gains_a_map() {
    let nested = "{\n    \"a\": {\n        \"b\": 1,\n    },\n}\n";

    assert_eq!(set("", "a.b", int(1)), nested);
    assert_eq!(set(" \n", "a.b", int(1)), format!(" \n{nested}"));
    assert_eq!(
        set("// settings\n#![enable(implicit_some)]", "a.b", int(1)),
        format!("// settings\n#![enable(implicit_some)]\n{nested}")
    );
}

#[test]
fn edits_apply_in_order() {
    let written = edit(
        FILE,
        &[
            Op::Set("server.port", int(1)),
            Op::Set("server.tls", Value::Bool(true)),
            Op::Remove("tags.a"),
            Op::Set("tags.c", int(3)),
        ],
    );

    assert_eq!(
        written,
        FILE.replace("port: 8080,\n", "port: 1,\n        tls: true,\n")
            .replace("        \"a\": 1,\n", "")
            .replace("\"b\": 2,\n", "\"b\": 2,\n        \"c\": 3,\n")
    );
}

#[test]
fn crlf_lines_stay_crlf() {
    let text = "(\r\n    a: 1,\r\n)\r\n";

    assert_eq!(
        set(text, "b", map(vec![("c", int(2))])),
        "(\r\n    a: 1,\r\n    b: {\r\n        \"c\": 2,\r\n    },\r\n)\r\n"
    );
}

/// The error setting `path` to `value` in `text`.
fn refusal(text: &str, path: &str, value: &Value) -> FormatError {
    let segments: Vec<&str> = path.split('.').collect();
    let mut document = Ron::open(text).expect("the document opens");

    document
        .set(&segments, value)
        .expect_err("the edit is refused")
}

#[test]
fn a_path_through_a_value_that_is_not_a_table_is_refused() {
    let cases = [
        ("(a: 1)", "a.b"),
        ("(a: (1, 2))", "a.b"),
        ("(a: ())", "a.b"),
        ("(a: Name())", "a.b"),
        ("(a: Name)", "a.b"),
        ("(a: [(b: 1)])", "a.b"),
        ("(a: Some(1))", "a.b"),
        ("(a: (b: \"x\"))", "a.b.c"),
        ("[1, 2]", "a"),
        ("5", "a.b"),
    ];

    for (text, path) in cases {
        let error = refusal(text, path, &int(1));

        assert_eq!(error.kind(), FormatErrorKind::Data, "{text} {path}");
        assert_eq!(error.path(), Some(path), "{text} {path}");
        assert_eq!(error.reason(), Some(NOT_A_MAP), "{text} {path}");
    }
}

#[test]
fn a_path_through_a_number_range_is_a_data_error() {
    let error = refusal("(a: 1..3)", "a.start", &int(1));

    assert_eq!(error.kind(), FormatErrorKind::Data);
    assert_eq!(error.path(), Some("a.start"));
}

#[test]
fn a_value_ron_cannot_write_is_refused_with_its_path() {
    let error = refusal("(a: 1)", "a", &int(i128::MAX));

    assert_eq!(error.kind(), FormatErrorKind::Data);
    assert_eq!(error.path(), Some("a"));
    assert!(std::error::Error::source(&error).is_none());
}

#[test]
fn the_root_is_not_replaced() {
    let mut document = Ron::open("(a: 1)").expect("the document opens");

    let set = document.set(&[], &int(1)).expect_err("the root stays");
    let remove = document.remove(&[]).expect_err("the root stays");

    assert_eq!(set.kind(), FormatErrorKind::Data);
    assert_eq!(remove.kind(), FormatErrorKind::Data);
}

#[test]
fn a_value_set_to_what_it_holds_keeps_its_text() {
    let text = "(\n    a: 1.50, // note\n    b: 0x10,\n    c: -0.0,\n)";

    assert_eq!(set(text, "a", Value::Float(1.5)), text);
    assert_eq!(set(text, "b", int(16)), text);
    assert_eq!(set(text, "c", Value::Float(-0.0)), text);
    assert_eq!(
        set(text, "c", Value::Float(0.0)),
        text.replace("-0.0", "0.0")
    );
}

#[test]
fn a_null_is_written_as_none() {
    assert_eq!(set("(a: 1)", "a", Value::Null), "(a: None)");
}

#[test]
fn non_finite_floats_are_written_and_kept() {
    let mut document = Ron::open("(a: 1)").expect("the document opens");

    document
        .set(&["a"], &Value::Float(f64::NAN))
        .expect("RON writes NaN");
    document
        .set(&["a"], &Value::Float(f64::NAN))
        .expect("a NaN already there stays");

    assert_eq!(document.finish().expect("the text"), "(a: NaN)");
}
