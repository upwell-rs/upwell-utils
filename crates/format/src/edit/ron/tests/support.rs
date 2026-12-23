//! The fixtures and checks the RON editor's tests share.

use super::super::read::read;
use crate::Ron;
use crate::edit::testing::{Op, segments};
use crate::edit::tree::{remove as remove_node, set as set_node};
use crate::edit::{Document, Edit, Value};

/// An integer value.
pub(super) fn int(int: i128) -> Value {
    Value::Int(int)
}

/// The tree `ron` reads from `text`, or an empty map for a text with no value.
pub(super) fn tree(text: &str) -> Value {
    read(text).unwrap_or_else(|_| Value::Map(Vec::new()))
}

/// `text` with `ops` applied by the editor, after checking that it reads back as the file's
/// tree with the same edits applied, and that a removal reports what the tree holds.
pub(super) fn edit(text: &str, ops: &[Op<'_>]) -> String {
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
pub(super) fn set(text: &str, path: &str, value: Value) -> String {
    edit(text, &[Op::Set(path, value)])
}

/// `text` with `path` removed.
pub(super) fn remove(text: &str, path: &str) -> String {
    edit(text, &[Op::Remove(path)])
}

/// A small, seeded xorshift generator, so a failure replays.
pub(super) struct Rng(pub(super) u64);

impl Rng {
    /// The next number of the sequence.
    pub(super) fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;

        self.0
    }

    /// A number below `bound`.
    pub(super) fn below(&mut self, bound: usize) -> usize {
        usize::try_from(self.next() % bound as u64).expect("a small bound")
    }

    /// True one time in `one_in`.
    pub(super) fn chance(&mut self, one_in: usize) -> bool {
        self.below(one_in) == 0
    }

    /// One of `items`.
    pub(super) fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.below(items.len())]
    }
}
