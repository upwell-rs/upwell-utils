//! Setting a node, where a map set onto a table merges into it key by key. A key both have is
//! set in place, merged the same way when both are tables; a key only the new map has is added
//! after the table's last entry; a key only the table has is removed with the comments that
//! belong to it. An array of tables set to tables merges table by table, by index, then drops the
//! tables past the new end and adds the new ones after its last. Each of these steps is one
//! change of the set, remove or resize planners, laid out on the text the step before wrote.

use std::borrow::Cow;

use toml_edit::Document as Parsed;

use super::super::Value;
use super::layout::{Layout, Shape};
use super::remove::remove;
use super::render::is_tables;
use super::replace::resize;
use super::set::{Refusal, set as set_node};
use super::splice::Change;
use super::statement::{Step, child, steps};

/// The text of `document` with the node at the non-empty `path` set to `value`.
pub(super) fn set(
    document: &Parsed<String>,
    path: &[&str],
    value: &Value,
) -> Result<String, Refusal> {
    let mut draft = Draft {
        document: Cow::Borrowed(document),
    };

    draft.set(&steps(path), value)?;

    Ok(draft.document.raw().to_string())
}

/// The text of `document` with the change `plan` finds made, or `None` when it finds none.
pub(super) fn planned(
    document: &Parsed<String>,
    plan: impl FnOnce(&Layout<'_>) -> Result<Option<Change>, Refusal>,
) -> Result<Option<String>, Refusal> {
    let layout = Layout::of(document).ok_or(Refusal::Unwritable)?;

    Ok(plan(&layout)?.map(|change| change.apply(&layout)))
}

/// The keys among `keys` that `entries` lacks, which a merge removes.
pub(super) fn stale<'k>(
    keys: impl IntoIterator<Item = &'k str>,
    entries: &[(String, Value)],
) -> Vec<String> {
    keys.into_iter()
        .filter(|key| entries.iter().all(|(new, _)| new != key))
        .map(str::to_string)
        .collect()
}

/// A document changed one step at a time, each step laid out on the text the one before wrote.
/// It borrows the document until the first change parses a new one.
struct Draft<'a> {
    document: Cow<'a, Parsed<String>>,
}

impl Draft<'_> {
    /// Makes the change that `plan` finds, if any, and parses the changed text.
    fn change(
        &mut self,
        plan: impl FnOnce(&Layout<'_>) -> Result<Option<Change>, Refusal>,
    ) -> Result<(), Refusal> {
        let Some(edited) = planned(&self.document, plan)? else {
            return Ok(());
        };

        self.document = Cow::Owned(Parsed::parse(edited).map_err(|_| Refusal::Unwritable)?);

        Ok(())
    }

    /// Sets the node at `path` to `value`: merged into when both are tables or arrays of tables,
    /// else in one change.
    fn set(&mut self, path: &[Step<'_>], value: &Value) -> Result<(), Refusal> {
        let shape = Layout::of(&self.document)
            .ok_or(Refusal::Unwritable)?
            .shape(path);

        match (shape, value) {
            (Some(Shape::Header | Shape::Implicit | Shape::Dotted), Value::Map(entries)) => {
                self.merge(path, entries)
            }
            (Some(Shape::Tables(count)), Value::Seq(items)) if is_tables(items) => {
                self.merge_tables(path, count, items)
            }
            _ => self.change(|layout| set_node(layout, path, value).map(Some)),
        }
    }

    /// Merges `entries` into the table at `path`: each of them set, then the keys they lack
    /// removed.
    fn merge(&mut self, path: &[Step<'_>], entries: &[(String, Value)]) -> Result<(), Refusal> {
        let stale = stale(
            Layout::of(&self.document)
                .ok_or(Refusal::Unwritable)?
                .keys(path),
            entries,
        );

        for (key, value) in entries {
            self.set(&child(path, key), value)?;
        }

        for key in &stale {
            self.change(|layout| remove(layout, &child(path, key)))?;
        }

        Ok(())
    }

    /// Merges the tables `items` into the array of tables at `path`, of `count` tables, by index,
    /// then drops its tables past the end of `items` and adds the new ones after its last.
    fn merge_tables(
        &mut self,
        path: &[Step<'_>],
        count: usize,
        items: &[Value],
    ) -> Result<(), Refusal> {
        let ((key, _), table) = path.split_last().ok_or(Refusal::Unwritable)?;

        for (index, item) in items.iter().take(count).enumerate() {
            let Value::Map(entries) = item else {
                return Err(Refusal::Unwritable);
            };
            let element: Vec<Step<'_>> =
                table.iter().copied().chain([(*key, Some(index))]).collect();

            self.merge(&element, entries)?;
        }

        self.change(|layout| resize(layout, path, count, items).map(Some))
    }
}
