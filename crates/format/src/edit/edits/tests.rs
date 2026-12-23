//! `Edits`: the recorded edits, replayed onto a document of any format, with the path of an
//! edit in the error that refuses it.

use std::error::Error;

use super::Edits;
use crate::FormatErrorKind;
use crate::edit::testing::{BAD_KEY, BAD_TEXT, First, Logged};

#[test]
fn debug_shows_paths_only() {
    let mut edits = Edits::new();

    edits
        .set(&["db", "password"], "hunter2")
        .expect("a string converts")
        .remove(&["debug"]);

    let debug = format!("{edits:?}");

    assert_eq!(
        debug,
        r#"Edits { ops: [Set(["db", "password"]), Remove(["debug"])] }"#
    );
    assert!(!debug.contains("hunter2"));
}

#[test]
fn a_value_error_is_prefixed_with_the_edit_path_and_records_nothing() {
    let mut edits = Edits::new();

    let error = edits
        .set(&["limits"], &vec![u128::MAX])
        .expect_err("u128::MAX does not fit");

    assert_eq!(error.path(), Some("limits[0]"));
    assert_eq!(format!("{edits:?}"), "Edits { ops: [] }");
}

#[test]
fn apply_replays_the_edits_in_order() {
    let mut edits = Edits::new();

    edits.set(&["a", "b"], &1).expect("an integer converts");
    edits.remove(&["c"]);

    let text = edits
        .apply::<Logged<First>>("doc")
        .expect("the edits apply");

    assert_eq!(text, "first doc\nset a.b Int(1)\nremove c");
}

#[test]
fn apply_drops_the_editor_sources() {
    let mut edits = Edits::new();

    edits.set(&[BAD_KEY], &1).expect("an integer converts");

    let open = edits
        .apply::<Logged<First>>(BAD_TEXT)
        .expect_err("the text does not open");
    let set = edits
        .apply::<Logged<First>>("doc")
        .expect_err("the key is refused");

    assert_eq!(open.kind(), FormatErrorKind::Syntax);
    assert!(open.source().is_none());
    assert_eq!(set.kind(), FormatErrorKind::Data);
    assert!(set.source().is_none());
}

#[test]
fn set_paths_skips_removes_and_keeps_order() {
    let mut edits = Edits::new();

    edits
        .set(&["b", "c"], &1)
        .expect("an integer converts")
        .remove(&["gone"])
        .set(&["a"], &2)
        .expect("an integer converts");

    let paths: Vec<&[String]> = edits.set_paths().collect();

    assert_eq!(
        paths,
        [
            &["b".to_string(), "c".to_string()][..],
            &["a".to_string()][..]
        ]
    );
}

#[test]
fn undo_drops_the_last_edit() {
    let mut edits = Edits::new();

    edits
        .set(&["a"], &1)
        .expect("an integer converts")
        .remove(&["b"]);

    assert!(edits.undo());
    assert_eq!(format!("{edits:?}"), r#"Edits { ops: [Set(["a"])] }"#);
    assert!(edits.undo());
    assert!(!edits.undo());
    assert_eq!(edits.set_paths().count(), 0);
}

#[test]
fn an_empty_first_key_keeps_its_separator_in_the_error_path() {
    let mut edits = Edits::new();
    let error = edits
        .set(&["", "b"], &u128::MAX)
        .expect_err("u128::MAX does not fit");

    assert_eq!(error.path(), Some(".b"));
}
