//! The RON editor: each edit changes only its own text, keeps comments and layout, follows its
//! siblings' style, and reads back as the file's tree with the edit applied.

mod generated;
mod lex;
mod open;
mod remove;
mod set;
mod splice;

use super::read::read;
use crate::Ron;
use crate::edit::testing::{Op, segments};
use crate::edit::tree::{remove as remove_node, set as set_node};
use crate::edit::{Document, Edit, Value};

/// An integer value.
fn int(int: i128) -> Value {
    Value::Int(int)
}

/// The tree `ron` reads from `text`, or an empty map for a text with no value.
fn tree(text: &str) -> Value {
    read(text).unwrap_or_else(|_| Value::Map(Vec::new()))
}

/// `text` with `ops` applied by the editor, after checking that it reads back as the file's
/// tree with the same edits applied, and that a removal reports what the tree holds.
fn edit(text: &str, ops: &[Op<'_>]) -> String {
    let mut expected = tree(text);
    let mut document = Ron::open(text).expect("the document opens");

    for op in ops {
        match op {
            Op::Set(path, value) => {
                let segments = segments(path);

                document.set(&segments, value).expect("the value is set");
                set_node(&mut expected, &segments, value.clone()).expect("a map path");
            }
            Op::Remove(path) => {
                let segments = segments(path);
                let removed = document.remove(&segments).expect("the key is removed");

                assert_eq!(removed, remove_node(&mut expected, &segments), "{path}");
            }
        }
    }

    let written = document.finish().expect("the edited text");
    let reread = read(&written).expect("the edited text reads back");

    assert_eq!(reread, expected, "{written}");

    written
}

/// `text` with `path` set to `value`.
fn set(text: &str, path: &str, value: Value) -> String {
    edit(text, &[Op::Set(path, value)])
}

/// `text` with `path` removed.
fn remove(text: &str, path: &str) -> String {
    edit(text, &[Op::Remove(path)])
}
