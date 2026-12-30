//! [`Edits`]: a recorded list of edits, replayed onto any format's document.

use std::fmt;

use serde::Serialize;

use super::value::to_value_at;
use super::{Document, Edit, Value};
use crate::FormatError;

/// A recorded list of edits, in order, to replay onto a document of any format that [`Edit`]s.
///
/// Its `Debug` lists the edited paths, never a value.
///
/// ```
/// use upwell_format::edit::Edits;
///
/// let mut edits = Edits::new();
///
/// edits.set(&["server", "port"], &8080)?.remove(&["debug"]);
///
/// assert_eq!(
///     format!("{edits:?}"),
///     r#"Edits { ops: [Set(["server", "port"]), Remove(["debug"])] }"#,
/// );
/// # Ok::<(), upwell_format::FormatError>(())
/// ```
#[derive(Clone, Default)]
pub struct Edits {
    ops: Vec<Op>,
}

/// One recorded edit at a key path.
#[derive(Clone)]
enum Op {
    Set { path: Vec<String>, value: Value },
    Remove { path: Vec<String> },
}

impl Edits {
    /// No edits yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Records setting the node at `path` to `value`, written as a [`Value`] now.
    ///
    /// The format the edits are applied to is not known yet, so a type with
    /// [`Wire`](crate::wire::Wire) rules for a named format takes its form for that format only
    /// when this is called inside [`within`](crate::wire::within). Such edits are for that format:
    /// record them again from the original values to apply them to another.
    ///
    /// # Errors
    ///
    /// Returns [`to_value`](super::to_value)'s error, its path prefixed with `path`, when
    /// `value` cannot be written as a [`Value`]. Nothing is recorded then.
    pub fn set<T: Serialize + ?Sized>(
        &mut self,
        path: &[&str],
        value: &T,
    ) -> Result<&mut Self, FormatError> {
        let value = to_value_at(path, value)?;

        self.ops.push(Op::Set {
            path: owned(path),
            value,
        });

        Ok(self)
    }

    /// Records removing the node at `path`.
    pub fn remove(&mut self, path: &[&str]) -> &mut Self {
        self.ops.push(Op::Remove { path: owned(path) });

        self
    }

    /// The key paths of the recorded sets, in order. Removes are skipped.
    pub fn set_paths(&self) -> impl Iterator<Item = &[String]> {
        self.ops.iter().filter_map(|op| match op {
            Op::Set { path, .. } => Some(path.as_slice()),
            Op::Remove { .. } => None,
        })
    }

    /// Drops the last recorded edit, a set or a remove, and returns whether there was one.
    ///
    /// Use it to take back an edit that failed a later check.
    pub fn undo(&mut self) -> bool {
        self.ops.pop().is_some()
    }

    /// Opens `text` as a document of `F`, replays the edits onto it in order and returns the
    /// edited text.
    ///
    /// # Errors
    ///
    /// Returns the first error of [`Edit::open`], [`Document::set`], [`Document::remove`] or
    /// [`Document::finish`], without its source even when the editor kept one.
    pub fn apply<F: Edit>(&self, text: &str) -> Result<String, FormatError> {
        self.replay::<F>(text).map_err(FormatError::without_source)
    }

    fn replay<F: Edit>(&self, text: &str) -> Result<String, FormatError> {
        let mut document = F::open(text)?;

        for op in &self.ops {
            op.replay(&mut document)?;
        }

        document.finish()
    }
}

/// `path` as owned segments.
fn owned(path: &[&str]) -> Vec<String> {
    path.iter().map(|segment| (*segment).to_string()).collect()
}

impl Op {
    fn path(&self) -> &[String] {
        match self {
            Self::Set { path, .. } | Self::Remove { path } => path,
        }
    }

    fn replay(&self, document: &mut impl Document) -> Result<(), FormatError> {
        let path: Vec<&str> = self.path().iter().map(String::as_str).collect();

        match self {
            Self::Set { value, .. } => document.set(&path, value),
            Self::Remove { .. } => document.remove(&path).map(drop),
        }
    }
}

impl fmt::Debug for Op {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Set { path, .. } => f.debug_tuple("Set").field(path).finish(),
            Self::Remove { path } => f.debug_tuple("Remove").field(path).finish(),
        }
    }
}

impl fmt::Debug for Edits {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Edits").field("ops", &self.ops).finish()
    }
}

#[cfg(test)]
mod tests;
