use std::error::Error;

use crate::edit::check::NOT_A_MAP;
use crate::edit::{Document, Edit, Value};
use crate::{FormatError, FormatErrorKind, Toml};

const FILE: &str = r#"# Settings for the app.

name = "app"   # the name
port=8080

[server]
host = "localhost" # where
  tls.enabled = true
inline = { a = 1, b = "x" }

[[servers]]
url = "a"

[[servers]]
url = "b"
"#;

enum Op<'a> {
    Set(&'a str, Value),
    Remove(&'a str),
}

fn text(raw: &str) -> Value {
    Value::Str(raw.to_string())
}

fn map(entries: Vec<(&str, Value)>) -> Value {
    Value::Map(
        entries
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
    )
}

fn segments(path: &str) -> Vec<&str> {
    path.split('.').collect()
}

fn edited(source: &str, ops: Vec<Op<'_>>) -> String {
    let mut document = Toml::open(source).expect("the fixture opens");

    for op in ops {
        match op {
            Op::Set(path, value) => document
                .set(&segments(path), &value)
                .expect("the set applies"),
            Op::Remove(path) => assert!(
                document
                    .remove(&segments(path))
                    .expect("the remove applies"),
                "{path} is present"
            ),
        }
    }

    let written = document.finish().expect("the document writes");

    written
        .parse::<::toml::Table>()
        .expect("the edited text is TOML");

    written
}

fn set_error(source: &str, path: &str, value: &Value) -> FormatError {
    let mut document = Toml::open(source).expect("the fixture opens");

    document
        .set(&segments(path), value)
        .expect_err("the set is refused")
}

#[test]
fn setting_a_key_changes_only_its_value() {
    let written = edited(FILE, vec![Op::Set("server.host", text("example.org"))]);

    assert_eq!(written, FILE.replace("\"localhost\"", "\"example.org\""));
}

#[test]
fn a_new_key_is_spaced_like_its_siblings() {
    let written = edited(FILE, vec![Op::Set("debug", Value::Bool(true))]);

    assert_eq!(
        written,
        FILE.replace("port=8080\n", "port=8080\ndebug=true\n")
    );
}

#[test]
fn a_new_table_is_a_header_table_at_the_end() {
    let written = edited(FILE, vec![Op::Set("logging.level.root", text("debug"))]);

    assert_eq!(
        written,
        format!("{FILE}\n[logging.level]\nroot = \"debug\"\n")
    );
}

#[test]
fn dotted_and_inline_tables_keep_their_style() {
    let written = edited(
        FILE,
        vec![
            Op::Set("server.tls.cert", text("c")),
            Op::Set("server.inline.c", Value::Int(2)),
        ],
    );

    assert_eq!(
        written,
        FILE.replace(
            "  tls.enabled = true\ninline = { a = 1, b = \"x\" }\n",
            "  tls.enabled = true\n  tls.cert = \"c\"\ninline = { a = 1, b = \"x\", c = 2 }\n",
        )
    );
}

#[test]
fn a_removed_key_takes_its_comments_but_not_the_ones_above_a_blank_line() {
    let written = edited(FILE, vec![Op::Remove("name")]);

    assert_eq!(written, FILE.replace("name = \"app\"   # the name\n", ""));
}

#[test]
fn removing_the_last_key_of_a_table_keeps_the_comments_above_a_blank_line() {
    let source = "[a]\nx = 1\n\n# about the section below\n\ny = 2\n";

    let written = edited(source, vec![Op::Remove("a.y")]);

    assert_eq!(written, "[a]\nx = 1\n\n# about the section below\n\n");
}

#[test]
fn removing_the_last_root_key_moves_the_comments_above_a_blank_line_to_the_next_header() {
    let source = "x = 1\n\n# about the section below\n\ny = 2\n[t]\nz = 3\n";

    let written = edited(source, vec![Op::Remove("y")]);

    assert_eq!(
        written,
        "x = 1\n\n# about the section below\n\n[t]\nz = 3\n"
    );
}

#[test]
fn removing_a_header_table_keeps_the_comments_above_a_blank_line_before_it() {
    let source = "x = 1\n\n# about x\n\n# about a\n[a]\nb = 1\n\n[c]\n";

    let written = edited(source, vec![Op::Remove("a")]);

    assert_eq!(written, "x = 1\n\n# about x\n\n[c]\n");
}

#[test]
fn a_header_table_set_to_a_value_is_spaced_like_its_siblings_and_keeps_its_comments() {
    let source = "x = 1\n\n# about a\n[a]\nb = 1\n\n[c]\n";

    let written = edited(source, vec![Op::Set("a", Value::Int(5))]);

    assert_eq!(written, "x = 1\n\n# about a\na = 5\n\n[c]\n");
}

#[test]
fn an_array_of_tables_set_to_a_value_is_spaced_like_its_siblings_and_keeps_its_comments() {
    let source = "x=1\n\n# about a\n[[a]]\nb = 1\n";

    let written = edited(source, vec![Op::Set("a", Value::Seq(Vec::new()))]);

    assert_eq!(written, "x=1\n\n# about a\na=[]\n");
}

#[test]
fn an_array_of_tables_set_to_a_map_keeps_the_place_and_comments_of_its_first_table() {
    let source = "x = 1\n\n# servers\n[[s]]\nu = 1\n";

    let written = edited(source, vec![Op::Set("s", map(vec![("u", Value::Int(2))]))]);

    assert_eq!(written, "x = 1\n\n# servers\n[s]\nu = 2\n");
}

#[test]
fn removing_from_an_inline_table_keeps_its_spacing() {
    let written = edited(FILE, vec![Op::Remove("server.inline.b")]);

    assert_eq!(written, FILE.replace("{ a = 1, b = \"x\" }", "{ a = 1 }"));
}

#[test]
fn a_dotted_table_left_empty_still_reads_as_a_table() {
    let written = edited(FILE, vec![Op::Remove("server.tls.enabled")]);

    assert!(written.contains("[server.tls]\n"), "{written}");
}

#[test]
fn an_array_of_tables_stays_one() {
    let servers = Value::Seq(vec![map(vec![("url", text("c"))])]);
    let written = edited(FILE, vec![Op::Set("servers", servers)]);

    assert!(
        written.ends_with("inline = { a = 1, b = \"x\" }\n\n[[servers]]\nurl = \"c\"\n"),
        "{written}"
    );
}

#[test]
fn a_replaced_table_keeps_its_header_and_place() {
    let server = map(vec![
        ("x", Value::Int(1)),
        ("sub", map(vec![("y", Value::Int(2))])),
    ]);
    let written = edited(FILE, vec![Op::Set("server", server)]);

    assert!(
        written.contains("port=8080\n\n[server]\nx = 1\n\n[server.sub]\ny = 2\n\n[[servers]]"),
        "{written}"
    );
}

#[test]
fn an_empty_text_is_a_new_document() {
    let written = edited(
        "",
        vec![
            Op::Set("logging.level.root", text("debug")),
            Op::Set("name", text("app")),
        ],
    );

    assert_eq!(
        written,
        "name = \"app\"\n\n[logging.level]\nroot = \"debug\"\n"
    );
}

#[test]
fn removing_an_absent_key_reports_false() {
    let mut document = Toml::open(FILE).expect("the fixture opens");

    assert!(!document.remove(&["missing"]).expect("the root is a table"));
    assert!(
        !document
            .remove(&["name", "inner"])
            .expect("a value has no keys")
    );
    assert_eq!(document.finish().expect("the document writes"), FILE);
}

#[test]
fn a_value_toml_cannot_write_is_refused_at_its_path() {
    let extra = map(vec![("inner", Value::Null)]);
    let error = set_error(FILE, "server.extra", &extra);

    assert_eq!(error.kind(), FormatErrorKind::Data);
    assert_eq!(error.path(), Some("server.extra.inner"));
    assert!(error.source().is_none());
}

#[test]
fn an_integer_outside_i64_is_refused_at_its_path() {
    let error = set_error(FILE, "port", &Value::Int(i128::from(u64::MAX)));

    assert_eq!(error.kind(), FormatErrorKind::Data);
    assert_eq!(error.path(), Some("port"));
    assert!(error.source().is_none());
}

#[test]
fn a_path_through_a_value_or_an_array_of_tables_is_not_a_map() {
    for path in ["name.inner", "servers.url"] {
        let error = set_error(FILE, path, &Value::Int(1));

        assert_eq!(error.kind(), FormatErrorKind::Data, "{path}");
        assert_eq!(error.path(), Some(path));
        assert_eq!(error.reason(), Some(NOT_A_MAP), "{path}");
        assert!(error.source().is_none(), "{path}");
    }
}

#[test]
fn the_root_is_not_replaced() {
    let mut document = Toml::open(FILE).expect("the fixture opens");

    let set = document.set(&[], &Value::Int(1)).expect_err("empty path");
    let remove = document.remove(&[]).expect_err("empty path");

    for error in [set, remove] {
        assert_eq!(error.kind(), FormatErrorKind::Data);
        assert!(error.source().is_none());
    }
}

#[test]
fn malformed_text_is_a_syntax_error_with_a_location_and_no_source() {
    let Err(error) = Toml::open("a = 1\nb = = 2\n") else {
        panic!("the text is not TOML");
    };

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
    assert_eq!(error.location().map(|location| location.line), Some(2));
    assert!(error.source().is_none());
}
