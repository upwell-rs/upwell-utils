//! The RON document open for editing, and what it shares between setting and removing: walking
//! a path through the document's tables and naming what stops the walk.

use super::form::{Form, Written, write};
use super::lex::{LexError, lex};
use super::locate::{Malformed, Node, Structure, Table, Value as Located};
use super::names::collision;
use super::read::{holds, lacks, read};
use super::set::Expected;
use super::splice::{Layout, Splices};
use super::{remove, set};
use crate::edit::check::{UNVERIFIED, not_a_map, shape, split_checked, split_key};
use crate::edit::value::KEYS_COLLIDE;
use crate::edit::{Document, Edit, Value};
use crate::{Format, FormatError, Location, Ron};

/// The reason for a RON text the editor cannot parse.
const SYNTAX: &str = "the text is not valid RON";

/// The reason for valid RON with a map key the editor cannot read as a key path segment.
const MAP_KEY: &str = "a map key is not a string, a scalar or a unit variant's name";

/// The reason for a document attribute the editor does not read.
const ATTRIBUTE: &str = "unsupported document attribute";

/// The reason for a path through a number range, which RON reads as a table.
const RANGE: &str = "a number range is not edited in place";

/// The reason for a document whose structure the editor cannot read.
const UNREADABLE: &str = "the RON editor cannot read the document's structure";

/// The reason for a key that no struct field can have.
pub(super) const NOT_A_FIELD: &str = "the key is not a RON field name";

/// The reason for a new map key that the type of the map's other keys cannot hold.
pub(super) const KEY_TYPE: &str = "the key cannot be written in the type of the map's other keys";

/// The reason for a value RON cannot write.
pub(super) const UNWRITABLE: &str = "the RON writer cannot write the value";

/// The reason for a list item that no old item says how to write.
pub(super) const AMBIGUOUS_ITEM: &str =
    "cannot tell which variant or type name to write for a list item";

impl Edit for Ron {
    type Document = RonDocument;

    fn open(text: &str) -> Result<RonDocument, FormatError> {
        RonDocument::open(text)
    }
}

/// A RON document open for editing, as [`Ron`]'s [`Edit`] opens it.
///
/// Setting a value replaces only that value's text, and a new key goes after the last entry of
/// its table, indented and separated like its siblings: as `field: value` in a struct and as
/// `"key": value` in a map. A new key of a map whose keys share another type (integers, floats,
/// booleans, characters, unit variant names, any of them inside `Some(…)`) is written as one
/// more of that type, and a key that type cannot hold is a `Data` error. A map key naming a unit
/// variant is a path segment by that name; a document with a map key that is not a string, a
/// scalar or a unit variant name, or with two different keys that are the same path segment (`1`
/// and `1.0`, or `Fast` and `"Fast"`), does not open. A repeated key is edited where `ron` reads
/// it, at its last entry, and removed with every entry. Removing a key deletes its entry and
/// separator. A value set to what it already holds keeps its text, comparing floats by their bits.
///
/// Values are written so that what read the file as its types reads them too. A value replacing
/// another is written in the old one's form: inside its `Some(…)`, as `Some(…)` over `None`, as
/// a bare (or `r#`) name over a unit variant, as a character over a character, and as a struct
/// of the same name over a struct, its fields like the fields they replace. A new value, or one
/// over a `None` in a map, is written like its siblings when they are all alike in a map or a
/// list, the `None`s aside (`Some(Slow)` beside `Some(Fast)`, say), and a new value also when
/// they are all bare unit variants in a struct. Otherwise it is written as `ron` writes it
/// pretty-printed, with a null as `None`, except that a table in a struct is an anonymous
/// struct, `(field: …)`, as are the tables inside it; a table with a key no field can have, even
/// raw, is a map. A new document's table is a struct, the config's root, unless it has
/// such a key.
///
/// A map set onto an existing table replaces the table's text; it is not merged key by key.
///
/// A path through a number range, which RON reads as a table of `start` and `end`, is a `Data`
/// error: the editor does not rewrite one in place.
///
/// Every edit is checked once written: the edited text must read as RON and hold the new value
/// at the edited path, or no node there after a removal. An edit that fails the check is refused
/// and the document stays as it was.
///
/// It has no `Debug`: its text holds the file's values.
pub struct RonDocument {
    text: String,
}

impl RonDocument {
    /// Opens `text`. A text with no value (empty, or only comments and `#![…]` attributes) is a
    /// new, empty document, which keeps that text above the value it gains.
    fn open(text: &str) -> Result<Self, FormatError> {
        let tokens = match lex(text) {
            Ok(tokens) => tokens,
            Err(LexError { offset, reason }) => {
                parse(text)?;

                return Err(syntax(text, offset, reason));
            }
        };
        let root = Structure::new(text, &tokens).root();

        if !matches!(root, Ok(None)) {
            parse(text)?;
        }

        if let Some(key) = collision(text, &tokens) {
            return Err(FormatError::data(Ron::ID)
                .with_reason(KEYS_COLLIDE)
                .with_location(Location::of_offset(text.as_bytes(), key.start)));
        }

        if root.is_err() {
            return Err(syntax(text, 0, ATTRIBUTE));
        }

        Ok(Self {
            text: text.to_string(),
        })
    }

    /// Plans an edit at `path` against the current text with `plan`, applies it, and keeps the
    /// edited text when it reads as RON and as the planned [`Outcome`] at `path`. `plan` returns
    /// `None` when there is nothing to change.
    fn edit<'v>(
        &mut self,
        path: &[&str],
        plan: impl FnOnce(Walk<'_>) -> Result<Option<(Splices, Outcome<'v>)>, FormatError>,
    ) -> Result<bool, FormatError> {
        let tokens = lex(&self.text).map_err(|_| unreadable(path))?;
        let walk = Walk {
            structure: Structure::new(&self.text, &tokens),
            layout: Layout { text: &self.text },
            path,
        };
        let Some((splices, outcome)) = plan(walk)? else {
            return Ok(false);
        };
        let edited = splices
            .apply(&self.text)
            .map_err(|Malformed| unreadable(path))?;

        read(&edited)
            .ok()
            .filter(|document| outcome.made(document, path))
            .ok_or_else(|| shape(Ron::ID, path, UNVERIFIED))?;

        self.text = edited;

        Ok(true)
    }
}

impl Document for RonDocument {
    fn set(&mut self, path: &[&str], value: &Value) -> Result<(), FormatError> {
        let (last, parents) = split_checked(Ron::ID, Ron::LIMITS, path, value)?;

        self.edit(path, |walk| {
            let planned = set::plan(&walk, last, parents, value)?;

            Ok(planned.map(|(splices, reads)| (splices, Outcome::Holds(reads))))
        })
        .map(drop)
    }

    fn remove(&mut self, path: &[&str]) -> Result<bool, FormatError> {
        let (last, parents) = split_key(Ron::ID, path)?;

        self.edit(path, |walk| {
            let planned = remove::plan(&walk, last, parents)?;

            Ok(planned.map(|splices| (splices, Outcome::Lacks)))
        })
    }

    fn finish(self) -> Result<String, FormatError> {
        Ok(self.text)
    }
}

/// What the edited text must read as at the edited path.
enum Outcome<'v> {
    /// The value, as `ron` reads the text the edit wrote, at the path's first keys.
    Holds(Expected<'v>),
    /// No node.
    Lacks,
}

impl Outcome<'_> {
    /// Whether `document`, the edited text as read, shows the outcome at `path`.
    fn made(&self, document: &Value, path: &[&str]) -> bool {
        match self {
            Self::Holds(Expected { depth, reads }) => path
                .get(..*depth)
                .is_some_and(|keys| holds(document, keys, reads)),
            Self::Lacks => lacks(document, path),
        }
    }
}

/// An edit at `path` being planned against the document's current text.
pub(super) struct Walk<'a> {
    pub(super) structure: Structure<'a>,
    pub(super) layout: Layout<'a>,
    pub(super) path: &'a [&'a str],
}

impl Walk<'_> {
    /// The document's value, or `None` when it has none yet.
    pub(super) fn root(&self) -> Result<Option<Located>, FormatError> {
        self.readable(self.structure.root())
    }

    /// What `value` is.
    pub(super) fn node(&self, value: Located) -> Result<Node, FormatError> {
        self.readable(self.structure.node(value))
    }

    /// The table `value` is, or `None` when it is not a table. A number range is a `Data` error.
    pub(super) fn table(&self, value: Located) -> Result<Option<Table>, FormatError> {
        match self.node(value)? {
            Node::Table(table) => Ok(Some(table)),
            Node::Range => Err(self.shape(RANGE)),
            Node::Other => Ok(None),
        }
    }

    /// A `Data` error for the path, with a fixed `reason`.
    pub(super) fn shape(&self, reason: &'static str) -> FormatError {
        shape(Ron::ID, self.path, reason)
    }

    /// The error for a path that crosses a node that is not a table.
    pub(super) fn not_a_table(&self) -> FormatError {
        not_a_map(Ron::ID, self.path)
    }

    /// The error for a document whose structure the editor cannot read.
    pub(super) fn unreadable(&self) -> FormatError {
        unreadable(self.path)
    }

    /// `result`, with a [`Malformed`] structure as the error for an unreadable document.
    pub(super) fn readable<T>(&self, result: Result<T, Malformed>) -> Result<T, FormatError> {
        result.map_err(|Malformed| self.unreadable())
    }

    /// `value` written in `form`, laid out at `indent`.
    pub(super) fn write<'v>(
        &self,
        value: &'v Value,
        form: Form,
        indent: &str,
    ) -> Result<Written<'v>, FormatError> {
        let written = write(self, value, form)?;

        Ok(Written {
            text: self.layout.indented(&written.text, indent),
            reads: written.reads,
        })
    }

    /// The document as read: the tree edits are checked against, or `None` when the text does
    /// not read as one.
    pub(super) fn tree(&self) -> Option<Value> {
        read(self.layout.text).ok()
    }
}

/// The text no longer reads as the RON the editor understands: a gap in the editor, since
/// [`RonDocument::open`] checked it.
fn unreadable(path: &[&str]) -> FormatError {
    shape(Ron::ID, path, UNREADABLE)
}

/// Checks that `text` reads as the tree the editor checks edits against: a syntax error where
/// `ron` finds it in `text` when it is not RON, and a `Data` error when it is RON with a map
/// key no path can name, or two that one path would name.
fn parse(text: &str) -> Result<(), FormatError> {
    let Err(unread) = read(text) else {
        return Ok(());
    };
    let reason = match &unread.code {
        ron::Error::Message(message) if message == KEYS_COLLIDE => KEYS_COLLIDE,
        _ => MAP_KEY,
    };
    let error = match ron::from_str::<ron::Value>(text) {
        Ok(_) => FormatError::data(Ron::ID)
            .with_reason(reason)
            .located(Ron::location(&unread)),
        Err(error) => FormatError::syntax(Ron::ID)
            .with_reason(SYNTAX)
            .located(Ron::location(&error)),
    };

    Err(error)
}

/// A syntax error of RON at byte `offset` of `text`, with a fixed `reason`.
fn syntax(text: &str, offset: usize, reason: &'static str) -> FormatError {
    FormatError::syntax(Ron::ID)
        .with_location(Location::of_offset(text.as_bytes(), offset))
        .with_reason(reason)
}
