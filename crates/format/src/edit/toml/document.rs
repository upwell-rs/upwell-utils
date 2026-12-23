//! `TomlDocument`: the TOML editor, which changes only the lines an edit names.

use toml_edit::Document as Parsed;

use super::super::check::{split_checked, split_key};
use super::super::{Document, Edit, Value};
use super::layout::Layout;
use super::merge::{planned, set};
use super::remove::remove;
use super::set::Refusal;
use super::splice::Change;
use super::statement::steps;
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
/// table.
///
/// The entries of an inline table follow the same rules. A comment on the line of an entry, after
/// it or its comma, is about that entry, and goes with it. A new key goes above the comments below
/// the entry it follows, so it does not take them with it when it is removed.
///
/// A map set onto a table, of any style, merges into it key by key: a key both have is set in
/// place, merged the same way when both are tables, so its lines and comments stay; a key only
/// the map has is added as a new key is; a key only the table has is removed as a removed node
/// is. An array of tables set to tables merges table by table, by index; its tables past the new
/// end are removed, and new ones follow its last. A value set to what it already holds stays as
/// it is written.
///
/// A node set to one of another kind is replaced: a table by a value, a value by a table, an
/// array of tables by a plain array or a table. A table replaced by a table keeps the place of
/// its first line and the comments above it; a table replaced by a value is written in its place
/// when its table reaches there, else after the last entry of its table with the comments right
/// above it; in a dotted table, as a dotted key after its last one.
///
/// Every edit is checked once written: the edited text must parse and hold the new value at the
/// edited path, or no node there after a removal. An edit that fails the check is refused and
/// the document stays as it was. So is one that nests a value below more than 80 tables and
/// arrays, those of its path included: TOML's readers follow 80 however they are written, and
/// more only in some shapes, such as 80 arrays inside each other as the value of a root key.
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
    pub(super) fn edit(
        &mut self,
        path: &[&str],
        plan: impl FnOnce(&Layout<'_>) -> Result<Option<Change>, Refusal>,
        made: impl FnOnce(&Parsed<String>) -> bool,
    ) -> Result<bool, FormatError> {
        self.write(path, |document| planned(document, plan), made)
    }

    /// Writes the text that `edit` makes of the document for the edit at `path`, if any, as
    /// [`edit`](Self::edit) makes a change.
    fn write(
        &mut self,
        path: &[&str],
        edit: impl FnOnce(&Parsed<String>) -> Result<Option<String>, Refusal>,
        made: impl FnOnce(&Parsed<String>) -> bool,
    ) -> Result<bool, FormatError> {
        let edited = edit(&self.document).map_err(|refusal| refusal.into_error(path))?;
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
        split_checked(Toml::ID, Toml::LIMITS, path, value)?;

        self.write(
            path,
            |document| set(document, path, value).map(Some),
            |document| holds(document, path, value),
        )?;

        Ok(())
    }

    fn remove(&mut self, path: &[&str]) -> Result<bool, FormatError> {
        split_key(Toml::ID, path)?;

        self.edit(
            path,
            |layout| remove(layout, &steps(path)),
            |document| lacks(document, path),
        )
    }

    fn finish(self) -> Result<String, FormatError> {
        Ok(self.document.raw().to_string())
    }
}
