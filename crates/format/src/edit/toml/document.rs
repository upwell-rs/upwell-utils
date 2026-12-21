//! `TomlDocument`: the TOML editor, which changes only the lines an edit names.

use toml_edit::Document as Parsed;

use super::super::check::{check_at, root_replaced};
use super::super::{Document, Edit, Value};
use super::layout::Layout;
use super::remove::remove;
use super::set::{Refusal, set};
use super::splice::Change;
use super::verify::{holds, lacks};
use crate::{Format, FormatError, Location, Toml};

impl Edit for Toml {
    type Document = TomlDocument;

    fn open(text: &str) -> Result<TomlDocument, FormatError> {
        TomlDocument::open(text)
    }
}

/// A TOML document open for editing, as [`Toml`]'s [`Edit`] opens it.
///
/// An edit changes only the lines of the node it names; every other line is written back as it
/// was read, in its place: comments, blank lines, key order, quoting and the style of every
/// table. A set of an existing value replaces only the value and keeps the comments around it. A
/// new key goes after the last entry of its table, spaced like its siblings, and a new table
/// takes the style of the table it is added to: a `[header]` table after the last table below
/// the one it is added to, dotted keys in a dotted table, an inline table in an inline one.
///
/// A removed node takes its lines with it, and the comments right above each of them. Comments
/// above a blank line are not about what follows, so they stay where they are. A table that a
/// removal leaves empty, and that has no header of its own, gets one, so it still reads as a
/// table. A table replaced by another keeps the place of its header and the comments above it; a
/// table replaced by a value is written in its place when its table reaches there, else after
/// the last entry of its table with the comments right above it; in a dotted table, as a dotted
/// key after its last one.
///
/// Every edit is checked once written: the edited text must parse and hold the new value at the
/// edited path, or no node there after a removal. An edit that fails the check is refused and
/// the document stays as it was.
pub struct TomlDocument {
    document: Parsed<String>,
}

impl TomlDocument {
    /// Parses `text` with `toml_edit`. An empty text is a new, empty document.
    fn open(text: &str) -> Result<Self, FormatError> {
        let document = Parsed::parse(text.to_string()).map_err(|error| {
            let syntax = FormatError::syntax(Toml::ID);

            match error.span() {
                Some(span) => {
                    syntax.with_location(Location::of_offset(text.as_bytes(), span.start))
                }
                None => syntax,
            }
        })?;

        Ok(Self { document })
    }

    /// Makes the change that `plan` finds for the edit at `path`, if any, and parses the edited
    /// text. A change the parser refuses, or whose text `made` finds does not read as the edit,
    /// is not made. `false` when `plan` finds none.
    fn edit(
        &mut self,
        path: &[&str],
        plan: impl FnOnce(&Layout<'_>) -> Result<Option<Change>, Refusal>,
        made: impl FnOnce(&Parsed<String>) -> bool,
    ) -> Result<bool, FormatError> {
        let edited = Layout::of(&self.document)
            .ok_or(Refusal::Unwritable)
            .and_then(|layout| Ok(plan(&layout)?.map(|change| change.apply(&layout))))
            .map_err(|refusal| refusal.into_error(path))?;
        let Some(edited) = edited else {
            return Ok(false);
        };

        let document = Parsed::parse(edited)
            .ok()
            .filter(|document| made(document))
            .ok_or_else(|| Refusal::Unwritable.into_error(path))?;

        self.document = document;

        Ok(true)
    }
}

impl Document for TomlDocument {
    fn set(&mut self, path: &[&str], value: &Value) -> Result<(), FormatError> {
        check_at(Toml::ID, Toml::LIMITS, path, value)?;

        if path.is_empty() {
            return Err(root_replaced(Toml::ID));
        }

        self.edit(
            path,
            |layout| set(layout, path, value).map(Some),
            |document| holds(document, path, value),
        )?;

        Ok(())
    }

    fn remove(&mut self, path: &[&str]) -> Result<bool, FormatError> {
        if path.is_empty() {
            return Err(root_replaced(Toml::ID));
        }

        self.edit(
            path,
            |layout| remove(layout, path),
            |document| lacks(document, path),
        )
    }

    fn finish(self) -> Result<String, FormatError> {
        Ok(self.document.raw().to_string())
    }
}
