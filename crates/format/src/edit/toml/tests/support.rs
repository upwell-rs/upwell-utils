//! The fixtures and checks the TOML editor's tests share.

use crate::Toml;
use crate::edit::Value;
use crate::edit::testing::{Op, applied as applied_with};

/// A file with comments, odd spacing, a dotted key, an inline table and an array of tables.
pub(super) const FILE: &str = r#"# Settings for the app.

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

/// `source` after the editor applies `ops`, checking that the result is TOML.
pub(super) fn edited(source: &str, ops: Vec<Op<'_>>) -> String {
    let written = applied(source, &ops);

    tree(&written);

    written
}

/// `source` after the editor applies `ops`, without the check of [`edited`].
pub(super) fn applied(source: &str, ops: &[Op<'_>]) -> String {
    applied_with::<Toml>(source, ops)
}

/// The tree `text` reads as.
pub(super) fn tree(text: &str) -> ::toml::Table {
    text.parse().expect("the edited text is TOML")
}

/// The value of the node at `path` of `text`, as an edit writes it.
pub(super) fn value_at(text: &str, path: &[&str]) -> Value {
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
