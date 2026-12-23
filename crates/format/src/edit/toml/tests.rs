use std::error::Error;

use super::set::UNWRITABLE;
use super::splice::{Change, Insert, Splice};
use super::verify::{holds, lacks};
use crate::edit::check::NOT_A_MAP;
use crate::edit::{Document, Edit, Value};
use crate::{FormatError, FormatErrorKind, Toml};

mod properties;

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
    let written = applied(source, &ops);

    tree(&written);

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
fn an_implicit_table_set_to_a_value_keeps_the_comments_above_its_first_header() {
    let source = "x = 1\n\n# detached\n\n# about\n[a.b]\nc = 1\n[d]\n";

    let written = edited(source, vec![Op::Set("a", Value::Int(5))]);

    assert_eq!(written, "x = 1\n\n# detached\n\n# about\na = 5\n[d]\n");
}

#[test]
fn removing_a_table_split_across_the_document_keeps_the_comments_of_every_section() {
    let source = "[a]\nx=1\n[b]\ny=1\n\n# keep\n\n[a.c]\nz=1\n[d]\n";

    let written = edited(source, vec![Op::Remove("a")]);

    assert_eq!(written, "[b]\ny=1\n\n# keep\n\n[d]\n");
}

#[test]
fn removing_an_array_of_tables_split_across_the_document_keeps_the_comments_of_every_table() {
    let source = "[[s]]\nu=1\n[t]\nx=1\n\n# keep\n\n[[s]]\nu=2\n[d]\n";

    let written = edited(source, vec![Op::Remove("s")]);

    assert_eq!(written, "[t]\nx=1\n\n# keep\n\n[d]\n");
}

/// A dotted table whose keys are split by other entries and comments.
const SPLIT_DOTTED: &str = "b.c = 1\n\n# keep\n\nz = 4\n\n# kept too\n\nb.d = 3\nw=1\n";

/// Each run of the dotted keys goes from its own place: the comments between them stay in
/// source order, and the document does not start with the blank line that followed `b.c`.
#[test]
fn removing_a_dotted_table_split_across_its_table_keeps_the_comments_of_every_run() {
    let written = edited(SPLIT_DOTTED, vec![Op::Remove("b")]);

    assert_eq!(written, "# keep\n\nz = 4\n\n# kept too\n\nw=1\n");
}

#[test]
fn setting_a_key_beside_a_split_dotted_table_leaves_the_table_where_it_is() {
    let written = edited(SPLIT_DOTTED, vec![Op::Set("w", Value::Int(2))]);

    assert_eq!(written, SPLIT_DOTTED.replace("w=1", "w=2"));
}

#[test]
fn a_split_dotted_table_set_to_a_map_is_written_in_place_of_its_first_key() {
    let written = edited(
        SPLIT_DOTTED,
        vec![Op::Set("b", map(vec![("c", Value::Int(2))]))],
    );

    assert_eq!(written, "b.c = 2\n\n# keep\n\nz = 4\n\n# kept too\n\nw=1\n");
}

#[test]
fn a_dotted_table_set_to_a_map_keeps_the_comments_above_it() {
    let b = map(vec![("c", Value::Int(2))]);
    let root = edited(
        "q=0\n\n# keep\n\nb.c = 1\nz = 4\n",
        vec![Op::Set("b", b.clone())],
    );
    let nested = edited(
        "[t]\nq=1\n\n# keep\n\nb.c=1\nw=1\n",
        vec![Op::Set("t.b", b)],
    );

    assert_eq!(root, "q=0\n\n# keep\n\nb.c = 2\nz = 4\n");
    assert_eq!(nested, "[t]\nq=1\n\n# keep\n\nb.c=2\nw=1\n");
}

#[test]
fn a_table_set_to_fewer_entries_keeps_the_comments_of_what_it_drops_in_place() {
    let source = "[a]\nx=1\ny=2\n\n# k\n\n[a.c]\nz=1\n[d]\n";

    let written = edited(source, vec![Op::Set("a", map(vec![("x", Value::Int(2))]))]);

    assert_eq!(written, "[a]\nx=2\n\n# k\n\n[d]\n");
}

#[test]
fn a_shorter_array_of_tables_keeps_the_comments_of_the_tables_it_drops_in_place() {
    let first = Value::Seq(vec![map(vec![("u", Value::Int(3))])]);
    let split = edited(
        "[[s]]\nu=1\nv=2\n\n# k2\n\n[[s]]\nu=2\n[t]\nx=1\n",
        vec![Op::Set("s", first.clone())],
    );
    let nested = edited(
        "[[s]]\nu=1\n\n# k\n\n[[s.x]]\ny=1\n\n# k2\n\n[[s]]\nu=2\n[d]\n",
        vec![Op::Set("s", first)],
    );

    assert_eq!(split, "[[s]]\nu=3\n\n# k2\n\n[t]\nx=1\n");
    assert_eq!(nested, "[[s]]\nu=3\n\n# k\n\n# k2\n\n[d]\n");
}

#[test]
fn an_array_of_tables_set_to_a_value_keeps_the_comments_of_every_table_in_place() {
    let source = "q=1\n\n# k\n\n[[s]]\nu=1\n\n# k2\n\n[[s]]\nu=2\n[t]\nx=1\n";

    let written = edited(source, vec![Op::Set("s", Value::Int(1))]);

    assert_eq!(written, "q=1\n\n# k\n\ns=1\n\n# k2\n\n[t]\nx=1\n");
}

#[test]
fn a_table_set_to_a_value_below_another_table_moves_to_its_own_with_its_comments() {
    let source = "[x]\ny=1\n\n# about a\n[a]\nb=1\n";

    let written = edited(source, vec![Op::Set("a", Value::Int(5))]);

    assert_eq!(written, "# about a\na = 5\n\n[x]\ny=1\n");
}

#[test]
fn a_value_set_in_an_implicit_table_gives_it_a_header_above_its_sub_tables() {
    let source = "x = 1\n\n# keep\n\n[a.b]\nc = 1\n[d]\n";

    let written = edited(source, vec![Op::Set("a.z", Value::Int(1))]);

    assert_eq!(
        written,
        "x = 1\n\n# keep\n\n[a]\nz = 1\n\n[a.b]\nc = 1\n[d]\n"
    );
}

#[test]
fn a_dotted_table_left_empty_before_other_keys_gets_its_header_after_its_table() {
    let source = "[t]\nb.c = 1\nw = 2\n\n[u]\n";

    let written = edited(source, vec![Op::Remove("t.b.c")]);

    assert_eq!(written, "[t]\nw = 2\n\n[t.b]\n\n[u]\n");
}

#[test]
fn a_longer_array_of_tables_adds_its_new_tables_after_its_last() {
    let source = "[[s]]\nu = 1 # one\n[t]\n";
    let servers = Value::Seq(vec![
        map(vec![("u", Value::Int(1))]),
        map(vec![("u", Value::Int(2))]),
    ]);

    let written = edited(source, vec![Op::Set("s", servers)]);

    assert_eq!(written, "[[s]]\nu = 1 # one\n\n[[s]]\nu = 2\n[t]\n");
}

#[test]
fn comments_kept_by_a_removal_go_above_a_dotted_parent_left_empty() {
    let source = "a = 1\n\n# keep\n\nb.c = 2\n";

    let written = edited(source, vec![Op::Remove("b.c")]);

    assert_eq!(written, "a = 1\n\n# keep\n\n[b]\n");
}

#[test]
fn comments_kept_by_a_removal_go_above_an_implicit_parent_left_empty() {
    let source = "x = 1\n\n# keep\n\n[a.b]\nc = 1\n[d]\n";

    let written = edited(source, vec![Op::Remove("a.b")]);

    assert_eq!(written, "x = 1\n\n# keep\n\n[a]\n[d]\n");
}

#[test]
fn a_shorter_array_of_tables_keeps_the_comments_of_the_tables_it_drops() {
    let source = "[[s]]\nu = 1\n\n# about two\n\n[[s]]\nu = 2\n";
    let servers = Value::Seq(vec![map(vec![("u", Value::Int(9))])]);

    let written = edited(source, vec![Op::Set("s", servers)]);

    assert_eq!(written, "[[s]]\nu = 9\n\n# about two\n\n");
}

#[test]
fn a_table_set_to_a_table_keeps_the_comments_of_its_other_sections() {
    let source = "[a]\nx=1\n[b]\ny=1\n\n# keep\n\n[a.c]\nz=1\n[d]\n";
    let a = map(vec![("x", Value::Int(2))]);

    let written = edited(source, vec![Op::Set("a", a)]);

    assert_eq!(written, "[a]\nx=2\n[b]\ny=1\n\n# keep\n\n[d]\n");
}

/// The dotted table of the TOML spec's own example, with a `[header]` sub-table below it.
const FRUIT: &str = "[fruit]\napple.color = \"red\"\n\n[fruit.apple.texture]\nsmooth = true\n";

#[test]
fn a_key_added_to_a_dotted_table_with_a_header_sub_table_follows_its_dotted_keys() {
    let new = edited(FRUIT, vec![Op::Set("fruit.apple.new", Value::Int(1))]);
    let taste = edited(FRUIT, vec![Op::Set("fruit.apple.taste", text("sweet"))]);
    let map_added = edited(
        "a.b=1\nz=1\n[a.c]\nx=1\n",
        vec![Op::Set("a.n", map(vec![("q", Value::Int(1))]))],
    );

    assert_eq!(
        new,
        "[fruit]\napple.color = \"red\"\napple.new = 1\n\n[fruit.apple.texture]\nsmooth = true\n"
    );
    assert_eq!(
        taste,
        "[fruit]\napple.color = \"red\"\napple.taste = \"sweet\"\n\n[fruit.apple.texture]\nsmooth = true\n"
    );
    assert_eq!(map_added, "a.b=1\na.n.q=1\nz=1\n[a.c]\nx=1\n");
    assert_eq!(value_at(&new, &["fruit", "apple", "new"]), Value::Int(1));
    assert_eq!(value_at(&map_added, &["a", "n", "q"]), Value::Int(1));
}

#[test]
fn a_header_table_below_a_dotted_table_set_to_a_value_becomes_one_of_its_dotted_keys() {
    let spec = edited(FRUIT, vec![Op::Set("fruit.apple.texture", Value::Int(1))]);
    let before_veg = edited(
        "[fruit]\napple.color = \"red\"\n# about texture\n[fruit.apple.texture]\nsmooth = true\n[veg]\n",
        vec![Op::Set("fruit.apple.texture", text("soft"))],
    );

    assert_eq!(spec, "[fruit]\napple.color = \"red\"\napple.texture = 1\n");
    assert_eq!(
        before_veg,
        "[fruit]\napple.color = \"red\"\n# about texture\napple.texture = \"soft\"\n[veg]\n"
    );
    assert_eq!(
        value_at(&spec, &["fruit", "apple", "texture"]),
        Value::Int(1)
    );
    assert_eq!(
        value_at(&before_veg, &["fruit", "apple", "texture"]),
        text("soft")
    );
}

#[test]
fn an_array_of_tables_below_a_dotted_table_set_to_a_value_becomes_one_of_its_dotted_keys() {
    let source = "a.b=1\nz=1\n[[a.s]]\nu=1\n[t]\nk=1\n";

    let written = edited(source, vec![Op::Set("a.s", Value::Int(1))]);

    assert_eq!(written, "a.b=1\na.s=1\nz=1\n[t]\nk=1\n");
    assert_eq!(value_at(&written, &["a", "s"]), Value::Int(1));
}

#[test]
fn a_dotted_table_after_its_own_header_sub_table_is_replaced_at_its_first_dotted_key() {
    let source = "[t.a.c]\nx=1\n[t]\na.b=1\n[u]\n";

    let value = edited(source, vec![Op::Set("t.a", Value::Int(5))]);
    let table = edited(
        source,
        vec![Op::Set("t.a", map(vec![("q", Value::Int(1))]))],
    );

    assert_eq!(value, "[t]\na=5\n[u]\n");
    assert_eq!(table, "[t]\na.q=1\n[u]\n");
    assert_eq!(value_at(&value, &["t", "a"]), Value::Int(5));
    assert_eq!(value_at(&table, &["t", "a", "q"]), Value::Int(1));
}

/// `holds` and `lacks`, the checks run after every edit, tell a value at its path from one
/// written in another table.
#[test]
fn holds_tells_a_value_at_its_path_from_one_in_another_table() {
    let parse = |text: &str| toml_edit::Document::parse(text.to_string()).expect("TOML");
    let misplaced = parse("[fruit]\ntexture = 1\n");
    let placed =
        parse("[fruit]\napple.texture = 1\ni = { a = [1.5, nan], b = \"x\" }\n[[s]]\nu = true\n");
    let inline = map(vec![
        (
            "a",
            Value::Seq(vec![Value::Float(1.5), Value::Float(f64::NAN)]),
        ),
        ("b", text("x")),
    ]);
    let tables = Value::Seq(vec![map(vec![("u", Value::Bool(true))])]);

    assert!(!holds(
        &misplaced,
        &["fruit", "apple", "texture"],
        &Value::Int(1)
    ));
    assert!(holds(
        &placed,
        &["fruit", "apple", "texture"],
        &Value::Int(1)
    ));
    assert!(!holds(
        &placed,
        &["fruit", "apple", "texture"],
        &Value::Int(2)
    ));
    assert!(holds(&placed, &["fruit", "i"], &inline));
    assert!(holds(&placed, &["fruit", "i", "b"], &text("x")));
    assert!(!holds(
        &placed,
        &["fruit", "i"],
        &map(vec![("b", text("x"))])
    ));
    assert!(holds(&placed, &["s"], &tables));
    assert!(lacks(&placed, &["fruit", "texture"]));
    assert!(lacks(&placed, &["s", "u"]));
    assert!(!lacks(&placed, &["fruit", "i", "a"]));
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
fn a_table_set_to_a_table_keeps_its_header_and_place() {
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

#[test]
fn a_table_set_to_a_map_merges_into_it_and_keeps_the_comments_of_what_it_keeps() {
    let written = edited(
        "[a]\nx=1  # port\ny=2\n",
        vec![Op::Set("a", map(vec![("x", Value::Int(2))]))],
    );

    assert_eq!(written, "[a]\nx=2  # port\n");
}

#[test]
fn a_table_set_to_a_map_merges_into_its_sub_tables_too() {
    let source = "[a]\nx = 1\n\n# about b\n[a.b]\ny = 1  # y\nz = 2\n\n# about c\n[a.c]\nw = 1\n";
    let a = map(vec![
        ("x", Value::Int(1)),
        ("b", map(vec![("y", Value::Int(3)), ("n", Value::Int(4))])),
    ]);

    let written = edited(source, vec![Op::Set("a", a)]);

    assert_eq!(
        written,
        "[a]\nx = 1\n\n# about b\n[a.b]\ny = 3  # y\nn = 4\n"
    );
}

#[test]
fn a_dotted_table_set_to_a_map_merges_into_it() {
    let b = map(vec![("c", Value::Int(3)), ("e", Value::Int(4))]);

    let written = edited("b.c = 1  # c\nb.d = 2\n", vec![Op::Set("b", b)]);

    assert_eq!(written, "b.c = 3  # c\nb.e = 4\n");
}

/// An array of tables whose tables both have comments of their own.
const SERVERS: &str =
    "# servers\n[[s]]\nu = 1  # one\nv = 1\n\n# two\n[[s]]\nu = 2  # second\n[t]\n";

#[test]
fn an_array_of_tables_set_to_fewer_tables_merges_the_ones_it_keeps() {
    let servers = Value::Seq(vec![map(vec![("u", Value::Int(5))])]);

    let written = edited(SERVERS, vec![Op::Set("s", servers)]);

    assert_eq!(written, "# servers\n[[s]]\nu = 5  # one\n[t]\n");
}

#[test]
fn an_array_of_tables_set_to_more_tables_merges_the_ones_it_has_and_adds_the_rest() {
    let servers = Value::Seq(vec![
        map(vec![("u", Value::Int(1)), ("v", Value::Int(1))]),
        map(vec![("u", Value::Int(7))]),
        map(vec![("u", Value::Int(3))]),
    ]);

    let written = edited(SERVERS, vec![Op::Set("s", servers)]);

    assert_eq!(
        written,
        "# servers\n[[s]]\nu = 1  # one\nv = 1\n\n# two\n[[s]]\nu = 7  # second\n\n[[s]]\nu = 3\n[t]\n"
    );
}

#[test]
fn an_inline_table_set_to_a_map_merges_into_it() {
    let written = edited(
        "t = { a = 1, b = 2 }\n",
        vec![Op::Set("t", map(vec![("a", Value::Int(3))]))],
    );

    assert_eq!(written, "t = { a = 3 }\n");
}

#[test]
fn a_map_that_empties_a_dotted_inline_key_writes_it_as_an_empty_table() {
    let emptied = || map(vec![("a", map(vec![]))]);
    let both = map(vec![("a", map(vec![])), ("c", Value::Int(2))]);
    let deep = map(vec![(
        "x",
        map(vec![
            ("a", map(vec![("b", map(vec![]))])),
            ("d", Value::Int(1)),
        ]),
    )]);

    assert_eq!(
        edited("x = { a.b = 1, c = 2 }\n", vec![Op::Set("x", both)]),
        "x = { a = {}, c = 2 }\n"
    );
    assert_eq!(
        edited("x = { a.b = 1 }\n", vec![Op::Set("x", emptied())]),
        "x = { a = {} }\n"
    );
    assert_eq!(
        edited("[t]\nx = { a.b.c = 1, d = 1 }\n", vec![Op::Set("t", deep)]),
        "[t]\nx = { a.b = {}, d = 1 }\n"
    );
}

#[test]
fn removing_the_last_key_of_a_dotted_inline_table_writes_it_as_an_empty_table() {
    let written = edited("x = { a.b = 1, c = 2 }\n", vec![Op::Remove("x.a.b")]);

    assert_eq!(written, "x = { a = {}, c = 2 }\n");
}

#[test]
fn a_float_set_to_the_zero_of_the_other_sign_is_rewritten() {
    assert_eq!(
        edited("a = 0.0\n", vec![Op::Set("a", Value::Float(-0.0))]),
        "a = -0.0\n"
    );
    assert_eq!(
        edited("a = -0.0\n", vec![Op::Set("a", Value::Float(0.0))]),
        "a = 0.0\n"
    );
}

#[test]
fn a_float_set_to_the_value_it_holds_keeps_its_text() {
    assert_eq!(
        edited("a = 1.0  # one\n", vec![Op::Set("a", Value::Float(1.0))]),
        "a = 1.0  # one\n"
    );
}

/// The after-edit check refuses a change that writes the value in another table than the one
/// the edit names, and leaves the document as it was.
#[test]
fn an_edit_whose_change_writes_into_another_table_is_refused() {
    let source = "[a]\nx = 1\n\n[b]\ny = 2\n";
    let path = ["a", "z"];
    let value = Value::Int(3);
    let mut document = Toml::open(source).expect("the fixture opens");

    let error = document
        .edit(
            &path,
            |layout| {
                let mut splice = Splice::new(layout.line_count());

                splice.insert(layout.end(), Insert::plain("z = 3\n".to_string()));

                Ok(Some(Change::Lines(splice)))
            },
            |edited| holds(edited, &path, &value),
        )
        .expect_err("the misplaced change is refused");

    assert_eq!(error.kind(), FormatErrorKind::Data);
    assert_eq!(error.path(), Some("a.z"));
    assert_eq!(error.reason(), Some(UNWRITABLE));
    assert!(error.source().is_none());
    assert_eq!(document.finish().expect("the document writes"), source);
}

/// The tree `text` reads as.
fn tree(text: &str) -> ::toml::Table {
    text.parse().expect("the edited text is TOML")
}

/// The value of the node at `path` of `text`, as an edit writes it.
fn value_at(text: &str, path: &[&str]) -> Value {
    let table = tree(text);
    let (last, parents) = path.split_last().expect("a non-empty path");
    let parent = parents.iter().fold(&table, |current, key| {
        current
            .get(*key)
            .and_then(::toml::Value::as_table)
            .expect("a parent table")
    });

    crate::edit::to_value(&parent[*last]).expect("a TOML value converts")
}

/// The text of `source` after `ops`, without the checks of [`edited`].
fn applied(source: &str, ops: &[Op<'_>]) -> String {
    let mut document = Toml::open(source).expect("the fixture opens");

    for op in ops {
        match op {
            Op::Set(path, value) => document
                .set(&segments(path), value)
                .expect("the set applies"),
            Op::Remove(path) => assert!(
                document
                    .remove(&segments(path))
                    .expect("the remove applies"),
                "{path} is present"
            ),
        }
    }

    document.finish().expect("the document writes")
}
