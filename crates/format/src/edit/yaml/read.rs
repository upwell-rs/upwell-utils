//! Reading a YAML text as the format's reader does, keeping what a [`Value`] drops: the type of
//! every key, repeated keys, and tags. An edit finds its entry in this tree, and is checked
//! against it.

use serde::de::{DeserializeSeed, IgnoredAny};

use super::budget::Budget;
use crate::edit::Value;
use crate::edit::value::same_float;
use crate::{Format, FormatError, Yaml};

/// The reason for an alias of an anchor that no node before it has.
const UNDEFINED_ALIAS: &str = "an alias has no anchor before it";

/// How the reader's message for an alias of an anchor that no node before it has starts.
const UNKNOWN_ANCHOR: &str = "unknown anchor";

/// The reason for an edit of a document that the format does not read, so that no edit of it can
/// be checked.
pub(super) const UNREAD: &str = "the format does not read the document";

/// The reason for an edit of a document whose aliases read as far more than its text.
pub(super) const TOO_LARGE: &str = "the aliases make the document too large to edit";

/// A node of a YAML document, with every alias replaced by what it reads.
#[derive(Clone, Debug)]
pub(super) enum Read {
    /// A null, a boolean, a number or a string.
    Scalar(Value),
    /// A sequence.
    Seq(Vec<Read>),
    /// A mapping: every entry in its order, a repeated key's too.
    Map(Vec<(Read, Read)>),
    /// A node with a tag that is not one of YAML's own.
    Tagged(String, Box<Read>),
}

impl Read {
    /// `text` as the format's reader reads it, or the reason no edit of it can be checked:
    /// [`UNREAD`], or [`TOO_LARGE`] when reading it takes more than its [`Budget`].
    pub(super) fn parse(text: &str) -> Result<Self, &'static str> {
        let budget = Budget::of(text);

        budget
            .deserialize(Yaml::reader(text.as_bytes()))
            .map_err(|_| if budget.is_spent() { TOO_LARGE } else { UNREAD })
    }

    /// Checks that every alias of `text`, which [`parse`](Self::parse) does not read, has its
    /// anchor before it. The parser accepts one that has none, and may see one in a text that
    /// has none, so only the format's reader decides. It does not follow the aliases here.
    ///
    /// # Errors
    ///
    /// Returns a `Syntax` error for the first such alias, where the reader finds it.
    pub(super) fn check_aliases(text: &str) -> Result<(), FormatError> {
        match Yaml::read::<IgnoredAny>(text.as_bytes()) {
            Err(error) if error.to_string().starts_with(UNKNOWN_ANCHOR) => {
                Err(FormatError::syntax(Yaml::ID)
                    .with_reason(UNDEFINED_ALIAS)
                    .located(Yaml::location(&error)))
            }
            _ => Ok(()),
        }
    }

    /// The node as a key path segment, or `None` when no segment names it: the text that
    /// [`Value`] reads the key as.
    pub(super) fn segment(&self) -> Option<String> {
        match self {
            Self::Scalar(Value::Bool(boolean)) => Some(boolean.to_string()),
            Self::Scalar(Value::Int(int)) => Some(int.to_string()),
            Self::Scalar(Value::Float(float)) => Some(float.to_string()),
            Self::Scalar(Value::Str(text)) => Some(text.clone()),
            _ => None,
        }
    }

    /// The entries of the mapping that `at` leads to, an entry's index for each mapping on the
    /// way, or `None` when it leads to no mapping.
    pub(super) fn entries_at(&mut self, at: &[usize]) -> Option<&mut Vec<(Self, Self)>> {
        match (self, at.split_first()) {
            (Self::Map(entries), None) => Some(entries),
            (Self::Map(entries), Some((index, rest))) => {
                entries.get_mut(*index)?.1.entries_at(rest)
            }
            _ => None,
        }
    }

    /// Whether the two nodes are the same: floats by their bits, and mappings with their entries
    /// in the same order.
    pub(super) fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Scalar(Value::Float(left)), Self::Scalar(Value::Float(right))) => {
                same_float(*left, *right)
            }
            (Self::Scalar(left), Self::Scalar(right)) => left == right,
            (Self::Seq(left), Self::Seq(right)) => {
                left.len() == right.len() && left.iter().zip(right).all(|(l, r)| l.same(r))
            }
            (Self::Map(left), Self::Map(right)) => {
                left.len() == right.len()
                    && left
                        .iter()
                        .zip(right)
                        .all(|((lk, lv), (rk, rv))| lk.same(rk) && lv.same(rv))
            }
            (Self::Tagged(left, inner), Self::Tagged(right, other)) => {
                left == right && inner.same(other)
            }
            _ => false,
        }
    }
}

impl From<&Value> for Read {
    fn from(value: &Value) -> Self {
        match value {
            Value::Seq(items) => Self::Seq(items.iter().map(Self::from).collect()),
            Value::Map(entries) => Self::Map(
                entries
                    .iter()
                    .map(|(key, item)| (Self::from(key.as_str()), Self::from(item)))
                    .collect(),
            ),
            scalar => Self::Scalar(scalar.clone()),
        }
    }
}

impl From<&str> for Read {
    fn from(text: &str) -> Self {
        Self::Scalar(Value::Str(text.to_string()))
    }
}
