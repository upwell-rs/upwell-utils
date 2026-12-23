//! The YAML editor: each edit changes only its own text, keeps comments and layout, and leaves
//! alone what an alias may read.

use crate::edit::testing::{
    Op, applied, assert_refused, assert_repeated_keys_are_refused, set_error, string,
};
use crate::edit::{Document, Edit, Value};
use crate::{FormatErrorKind, Location, Yaml};

const FILE: &str = "# Settings for the app.

name: app # the name
port: 8080

server:
  host: localhost # where
  flow: {a: 1, b: x}
hosts:
  - a
  - b
";

const ANCHORED: &str = "base: &b
  x: 1
other: *b
leaf: &l 1
use: *l
keep:
  inner: &i {z: 1}
  plain: 2
";

/// `text` after the editor applies `ops`.
fn edited(text: &str, ops: Vec<Op<'_>>) -> String {
    applied::<Yaml>(text, &ops)
}

#[test]
fn setting_a_key_changes_only_its_value() {
    let written = edited(FILE, vec![Op::Set("server.host", string("example.org"))]);

    assert_eq!(
        written,
        FILE.replace("host: localhost", "host: example.org")
    );
}

#[test]
fn new_keys_go_last_in_block_style() {
    let written = edited(
        FILE,
        vec![
            Op::Set("debug", Value::Bool(true)),
            Op::Set("logging.level.root", string("debug")),
            Op::Set("server.tls", string("multi\nline")),
        ],
    );

    assert_eq!(
        written,
        FILE.replace(
            "  flow: {a: 1, b: x}\n",
            "  flow: {a: 1, b: x}\n  tls: |-\n    multi\n    line\n",
        ) + "debug: true\nlogging:\n  level:\n    root: debug\n"
    );
}

#[test]
fn a_flow_mapping_stays_flow_and_strings_are_quoted() {
    let nested = Value::Map(vec![("e".to_string(), Value::Float(f64::INFINITY))]);
    let written = edited(
        FILE,
        vec![
            Op::Set("server.flow.c", string("true")),
            Op::Set("server.flow.d", nested),
        ],
    );

    assert_eq!(
        written,
        FILE.replace("{a: 1, b: x}", "{a: 1, b: x, c: 'true', d: {e: .inf}}")
    );
}

#[test]
fn a_removed_key_takes_its_line_and_comment() {
    let written = edited(
        FILE,
        vec![
            Op::Remove("name"),
            Op::Remove("server.flow.b"),
            Op::Remove("hosts"),
        ],
    );

    assert_eq!(
        written,
        "# Settings for the app.\n\nport: 8080\n\nserver:\n  host: localhost # where\n  flow: {a: 1}\n"
    );
}

#[test]
fn removing_an_absent_key_reports_false() {
    let mut document = Yaml::open(FILE).expect("valid YAML");

    assert!(!document.remove(&["nope", "deeper"]).expect("no error"));
    assert!(!document.remove(&["name", "deeper"]).expect("no error"));
    assert_eq!(document.finish().expect("writes"), FILE);
}

#[test]
fn an_empty_text_is_a_new_mapping() {
    let written = edited(
        "",
        vec![
            Op::Set("logging.level.root", string("debug")),
            Op::Set("name", string("app")),
        ],
    );

    assert_eq!(written, "logging:\n  level:\n    root: debug\nname: app\n");
}

#[test]
fn an_edit_that_would_change_what_an_alias_reads_is_refused() {
    let cases = [
        (
            "base.y",
            "a map on the path holds an anchor an alias may read",
        ),
        ("other.y", "the path runs through an alias"),
        ("leaf", "the value holds an anchor an alias may read"),
        (
            "keep.inner.z",
            "a map on the path holds an anchor an alias may read",
        ),
    ];

    for (key, expected) in cases {
        let error = set_error::<Yaml>(ANCHORED, key, &Value::Int(5));

        assert_eq!(error.kind(), FormatErrorKind::Data, "{key}: {error:?}");
        assert_eq!(error.path(), Some(key), "{key}: {error:?}");
        assert_eq!(error.reason(), Some(expected), "{key}: {error:?}");
    }
}

#[test]
fn a_key_beside_an_anchor_is_edited_in_place() {
    let written = edited(ANCHORED, vec![Op::Set("keep.plain", Value::Int(5))]);

    assert_eq!(written, ANCHORED.replace("plain: 2", "plain: 5"));
}

#[test]
fn removing_an_anchored_value_is_refused() {
    let mut document = Yaml::open(ANCHORED).expect("valid YAML");
    let error = document
        .remove(&["leaf"])
        .expect_err("an alias reads the value");

    assert_eq!(error.kind(), FormatErrorKind::Data);
    assert_eq!(error.path(), Some("leaf"));
}

#[test]
fn a_path_through_a_scalar_or_a_sequence_is_not_a_map() {
    for key in ["name.inner", "hosts.first"] {
        let error = set_error::<Yaml>(FILE, key, &Value::Int(1));

        assert_eq!(error.kind(), FormatErrorKind::Data, "{key}: {error:?}");
        assert_eq!(error.path(), Some(key), "{key}: {error:?}");
        assert_eq!(
            error.reason(),
            Some("a parent of the key is not a map"),
            "{key}: {error:?}"
        );
    }
}

#[test]
fn the_root_is_not_replaced() {
    let mut document = Yaml::open(FILE).expect("valid YAML");

    assert_eq!(
        document.set(&[], &Value::Null).expect_err("root").kind(),
        FormatErrorKind::Data
    );
    assert_eq!(
        document.remove(&[]).expect_err("root").kind(),
        FormatErrorKind::Data
    );
}

#[test]
fn a_value_the_format_cannot_write_is_refused_with_its_path() {
    let nested = Value::Map(vec![("big".to_string(), Value::Int(i128::MAX))]);
    let error = set_error::<Yaml>(FILE, "server.limits", &nested);

    assert_eq!(error.kind(), FormatErrorKind::Data);
    assert_eq!(error.path(), Some("server.limits.big"));
}

#[test]
fn invalid_text_is_a_syntax_error_that_never_quotes_the_text() {
    let Err(error) = Yaml::open("key: [unclosed\n  - secret-token: }{") else {
        panic!("the text is not YAML");
    };

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
    assert!(std::error::Error::source(&error).is_none());
    assert!(!error.to_string().contains("secret-token"));
}

#[test]
fn a_comment_or_directive_outside_the_document_is_kept() {
    let set = |text| edited(text, vec![Op::Set("b", Value::Int(2))]);

    assert_eq!(set("# Config\n---\na: 1\n"), "# Config\n---\na: 1\nb: 2\n");
    assert_eq!(set("# hi\n"), "# hi\nb: 2\n");
    assert_eq!(
        set("%YAML 1.2\n---\na: 1\n"),
        "%YAML 1.2\n---\na: 1\nb: 2\n"
    );
}

#[test]
fn a_file_with_more_than_one_document_is_refused() {
    let Err(error) = Yaml::open("a: 1\n---\nb: 2\n") else {
        panic!("two documents are refused");
    };

    assert_eq!(error.kind(), FormatErrorKind::Data);
    assert_eq!(
        error.reason(),
        Some("the YAML editor edits a file with one document")
    );
}

#[test]
fn an_alias_without_an_anchor_before_it_is_a_syntax_error() {
    let cases = [
        ("a: *missing\n", (1, 4)),
        ("a: *b\nb: &b 1\n", (1, 4)),
        ("# *x\na:\n  - *x\n", (3, 5)),
        ("%YAML 1.2\n---\na: [*m]\n", (3, 5)),
        ("*x : 1\n", (1, 1)),
    ];

    for (text, (line, column)) in cases {
        let Err(error) = Yaml::open(text) else {
            panic!("{text:?} has an undefined alias");
        };

        assert_eq!(error.kind(), FormatErrorKind::Syntax, "{text:?}");
        assert_eq!(error.location(), Location::new(line, column), "{text:?}");
        assert_eq!(
            error.reason(),
            Some("an alias has no anchor before it"),
            "{text:?}"
        );
    }
}

#[test]
fn defined_aliases_and_text_that_looks_like_one_open() {
    let texts = [
        ANCHORED,
        "a: &x-y_1 {k: 1}\nb:\n  <<: *x-y_1\n",
        "&k a: 1\n*k : 2\n",
        "a: [&q 1, *q]\n",
        "a: !t &z 1\nb: *z\n",
        "a: &n\nb: *n\n",
        "a: |\n  *not\n  x\n",
        "a: x\n  *not\n",
        "a: \"x\n  *no\"\n",
        "a: '*no' # *no\nb: 2 *b\n",
    ];

    for text in texts {
        let document = Yaml::open(text).expect("valid YAML");

        assert_eq!(document.finish().expect("writes"), text);
    }
}

#[test]
fn a_tagged_root_is_not_edited() {
    for text in [
        "!Config\na: 1\n",
        "--- !Config {a: 1}\n",
        "&r !Config\na: 1\n",
        "!Config &r\na: 1\n",
    ] {
        for path in ["a", "b.c"] {
            assert_refused::<Yaml>(text, path, "the path runs through a tagged node");
        }
    }
}

#[test]
fn a_repeated_key_is_not_edited_and_the_rest_is() {
    assert_repeated_keys_are_refused::<Yaml>("a: 1\n'a': 2\nm: {x: 1}\nm: {x: 2}\nz: 1\n");
}
