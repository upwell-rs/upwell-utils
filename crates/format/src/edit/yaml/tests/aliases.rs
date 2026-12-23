//! Texts whose aliases read as far more than the text: they open and are written unchanged, and
//! only their edits are refused.

use crate::edit::testing::{Op, applied, assert_refused};
use crate::edit::{Edit, Value};
use crate::{FormatErrorKind, Yaml};

const TOO_LARGE: &str = "the aliases make the document too large to edit";

/// A text with an anchor of `anchored`, `aliases` aliases of it, and the key `z`.
fn aliased(anchored: &str, aliases: usize) -> String {
    format!("s: &a {anchored}\nl:\n{}z: 1\n", "- *a\n".repeat(aliases))
}

#[test]
fn a_text_that_aliases_make_too_large_is_only_refused_its_edits() {
    let cases = [
        aliased(&"x".repeat(4096), 1200),
        aliased(&format!("[{}]", "0,".repeat(1000)), 300),
        aliased(&format!("0.{}1", "0".repeat(40_000)), 3000),
        aliased(&format!("!{} 1", "t".repeat(4096)), 1200),
    ];

    for source in cases {
        assert_refused::<Yaml>(&source, "z", TOO_LARGE);
    }
}

#[test]
fn a_text_with_ordinary_aliases_is_edited() {
    let long_number = "7".repeat(20_000);
    let cases = [
        aliased(&"x".repeat(4096), 100),
        aliased("{a: 1, b: [x, y], c: some text}", 2000),
        format!("s: '{long_number}'\nl: [{}]\nz: 1\n", "0,".repeat(5000)),
    ];

    for source in cases {
        assert_eq!(
            applied::<Yaml>(&source, &[Op::Set("z", Value::Int(9))]),
            source.replace("z: 1", "z: 9")
        );
    }
}

#[test]
fn an_undefined_alias_after_too_many_others_is_a_syntax_error() {
    let source = aliased(&"x".repeat(4096), 1200) + "y: *none\n";
    let Err(error) = Yaml::open(&source) else {
        panic!("the last alias has no anchor");
    };

    assert_eq!(error.kind(), FormatErrorKind::Syntax);
    assert_eq!(error.reason(), Some("an alias has no anchor before it"));
    assert_eq!(error.location().map(|at| at.line), Some(1204));
}

/// An edit after which the aliases read as too much for the smaller text.
#[test]
fn an_edit_that_leaves_too_large_a_text_is_refused_with_that_reason() {
    let source = format!(
        "{}big: {}\n",
        aliased(&"x".repeat(4096), 1120),
        "y".repeat(8192)
    );

    assert_refused::<Yaml>(&source, "big", TOO_LARGE);
}
