//! Test-only editing formats that log the edits they receive, and the fixtures the editors'
//! tests share: values, key paths and the replay of edits through a format's editor.
#![allow(
    dead_code,
    reason = "each feature combination uses a different part of the fixtures"
)]

use std::marker::PhantomData;

use super::{Document, Edit, Value};
use crate::{Format, FormatError, FormatErrorKind, FormatId};

/// One edit at a dotted path.
pub(super) enum Op<'a> {
    /// Sets the node at the path to a value.
    Set(&'a str, Value),
    /// Removes the node at the path, which the document holds.
    Remove(&'a str),
}

/// A [`Value::Str`] of `text`.
pub(super) fn string(text: &str) -> Value {
    Value::Str(text.to_string())
}

/// A [`Value::Map`] of `entries`, in order.
pub(super) fn map(entries: Vec<(&str, Value)>) -> Value {
    Value::Map(
        entries
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
    )
}

/// The keys of the dotted `path`.
pub(super) fn segments(path: &str) -> Vec<&str> {
    path.split('.').collect()
}

/// The text of `text` after `F`'s editor applies `ops`, each of them in turn.
pub(super) fn applied<F: Edit>(text: &str, ops: &[Op<'_>]) -> String {
    let mut document = F::open(text).expect("the fixture opens");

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

/// The error `F`'s editor refuses setting `path` of `text` to `value` with.
pub(super) fn set_error<F: Edit>(text: &str, path: &str, value: &Value) -> FormatError {
    let mut document = F::open(text).expect("the fixture opens");

    document
        .set(&segments(path), value)
        .expect_err("the set is refused")
}

/// Checks that `F`'s editor refuses to set or remove `path` of `text` with `reason`, and leaves
/// the text as it is.
pub(super) fn assert_refused<F: Edit>(text: &str, path: &str, reason: &str) {
    let mut document = F::open(text).expect("the fixture opens");
    let segments = segments(path);
    let set = document
        .set(&segments, &Value::Int(9))
        .expect_err("the set is refused");
    let removed = document
        .remove(&segments)
        .expect_err("the remove is refused");

    for error in [set, removed] {
        assert_eq!(error.kind(), FormatErrorKind::Data, "{path} of {text:?}");
        assert_eq!(error.path(), Some(path), "{text:?}");
        assert_eq!(error.reason(), Some(reason), "{path} of {text:?}");
    }

    assert_eq!(document.finish().expect("the document writes"), text);
}

/// Checks that `F`'s editor refuses to set or remove the repeated keys `a` and `m` of `text`,
/// or anything below them, and still edits its key `z`, which is `1`.
pub(super) fn assert_repeated_keys_are_refused<F: Edit>(text: &str) {
    for path in ["a", "m", "m.x", "m.new.y"] {
        assert_refused::<F>(
            text,
            path,
            "a key on the path occurs more than once in its map",
        );
    }

    assert_eq!(
        applied::<F>(text, &[Op::Set("z", Value::Int(9))]),
        text.replace("z: 1", "z: 9").replace("\"z\":1", "\"z\":9")
    );
}

/// The text that [`Logged::open`] rejects with a syntax error that keeps a source.
pub(super) const BAD_TEXT: &str = "bad";

/// The first path segment that [`Log::set`] rejects with a data error that keeps a source.
pub(super) const BAD_KEY: &str = "fail";

/// The name of a [`Logged`] format.
pub(super) trait Name: 'static {
    /// The format's id.
    const NAME: &'static str;
}

/// A format named `N` whose documents log every edit as a line.
pub(super) struct Logged<N>(PhantomData<N>);

/// The format name `first`.
pub(super) struct First;

impl Name for First {
    const NAME: &'static str = "first";
}

/// The format name `second`.
pub(super) struct Second;

impl Name for Second {
    const NAME: &'static str = "second";
}

impl<N: Name> Format for Logged<N> {
    const ID: FormatId = FormatId::new(N::NAME);
}

impl<N: Name> Edit for Logged<N> {
    type Document = Log;

    fn open(text: &str) -> Result<Log, FormatError> {
        if text == BAD_TEXT {
            return Err(FormatError::syntax(Self::ID).with_source(std::fmt::Error));
        }

        Ok(Log {
            format: Self::ID,
            lines: vec![format!("{} {text}", N::NAME)],
        })
    }
}

/// A document that logs the edits it receives.
pub(super) struct Log {
    format: FormatId,
    lines: Vec<String>,
}

impl Document for Log {
    fn set(&mut self, path: &[&str], value: &Value) -> Result<(), FormatError> {
        if path.first() == Some(&BAD_KEY) {
            return Err(FormatError::data(self.format).with_source(std::fmt::Error));
        }

        self.lines.push(format!("set {} {value:?}", path.join(".")));

        Ok(())
    }

    fn remove(&mut self, path: &[&str]) -> Result<bool, FormatError> {
        self.lines.push(format!("remove {}", path.join(".")));

        Ok(true)
    }

    fn finish(self) -> Result<String, FormatError> {
        Ok(self.lines.join("\n"))
    }
}
