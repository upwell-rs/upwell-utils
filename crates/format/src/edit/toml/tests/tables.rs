//! Dotted, inline and header tables, arrays of tables, and what an edit refuses.

use std::error::Error;

use super::super::splice::{Change, Insert, Splice};
use super::super::verify::{holds, lacks};
use super::support::{FILE, edited, value_at};
use crate::edit::check::{NOT_A_MAP, UNVERIFIED};
use crate::edit::testing::{Op, map, set_error, string};
use crate::edit::{Document, Edit, Value};
use crate::{FormatErrorKind, Toml};

/// The dotted table of the TOML spec's own example, with a `[header]` sub-table below it.
const FRUIT: &str = "[fruit]\napple.color = \"red\"\n\n[fruit.apple.texture]\nsmooth = true\n";

#[test]
fn a_key_added_to_a_dotted_table_with_a_header_sub_table_follows_its_dotted_keys() {
    let new = edited(FRUIT, vec![Op::Set("fruit.apple.new", Value::Int(1))]);
    let taste = edited(FRUIT, vec![Op::Set("fruit.apple.taste", string("sweet"))]);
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
        vec![Op::Set("fruit.apple.texture", string("soft"))],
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
        string("soft")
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
        ("b", string("x")),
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
    assert!(holds(&placed, &["fruit", "i", "b"], &string("x")));
    assert!(!holds(
        &placed,
        &["fruit", "i"],
        &map(vec![("b", string("x"))])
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
    let servers = Value::Seq(vec![map(vec![("url", string("c"))])]);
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
            Op::Set("logging.level.root", string("debug")),
            Op::Set("name", string("app")),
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
    let error = set_error::<Toml>(FILE, "server.extra", &extra);

    assert_eq!(error.kind(), FormatErrorKind::Data);
    assert_eq!(error.path(), Some("server.extra.inner"));
    assert!(error.source().is_none());
}

#[test]
fn an_integer_outside_i64_is_refused_at_its_path() {
    let error = set_error::<Toml>(FILE, "port", &Value::Int(i128::from(u64::MAX)));

    assert_eq!(error.kind(), FormatErrorKind::Data);
    assert_eq!(error.path(), Some("port"));
    assert!(error.source().is_none());
}

#[test]
fn a_path_through_a_value_or_an_array_of_tables_is_not_a_map() {
    for path in ["name.inner", "servers.url"] {
        let error = set_error::<Toml>(FILE, path, &Value::Int(1));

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
    assert_eq!(error.reason(), Some(UNVERIFIED));
    assert!(error.source().is_none());
    assert_eq!(document.finish().expect("the document writes"), source);
}

#[test]
fn the_space_before_the_brace_follows_the_last_entry_of_an_inline_table() {
    let one = "x = { a.b = 1 }\n";
    let two = "x = { a.b = 1, c = 2 }\n";
    let deep = "x = { c = 1, a.b.d = 1 }\n";
    let int = |int| Value::Int(int);

    assert_eq!(edited(one, vec![Op::Set("x.c", int(2))]), two);
    assert_eq!(edited(two, vec![Op::Remove("x.c")]), one);
    assert_eq!(
        edited(deep, vec![Op::Set("x.z", int(2))]),
        "x = { c = 1, a.b.d = 1, z = 2 }\n"
    );
    assert_eq!(edited(deep, vec![Op::Remove("x.a")]), "x = { c = 1 }\n");
    assert_eq!(
        edited("x = {a.b=1}\n", vec![Op::Set("x.c", int(2))]),
        "x = {a.b=1, c = 2}\n"
    );
}
