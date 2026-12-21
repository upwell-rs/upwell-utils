//! Where an edit deletes and writes lines: a statement with the comments that belong to it, the
//! end of a table's entries and of everything below it, and whether a line may go in a place
//! without moving other entries into another table.

use super::layout::{Layout, Shape, Statement};
use super::render::Spacing;
use super::splice::{Insert, Splice};

impl Layout<'_> {
    /// Deletes statement `index` with the comment lines right above it. The lines above those,
    /// up to the statement before, go too when they hold no comment; comments above a blank line
    /// are not about the statement, so they stay.
    pub(super) fn drop_statement(&self, index: usize, splice: &mut Splice) {
        let prefix = self.prefix(index);

        if !prefix.detached_comments {
            splice.delete(prefix.detached);
        }

        splice.delete(prefix.attached.start..self.statement(index).lines.end);
    }

    /// Deletes the statements `indexes` but `kept`, each with the comments that belong to it.
    pub(super) fn drop_statements(
        &self,
        indexes: &[usize],
        kept: Option<usize>,
        splice: &mut Splice,
    ) {
        for &index in indexes {
            if Some(index) != kept {
                self.drop_statement(index, splice);
            }
        }
    }

    /// Writes `text` in place of statement `index`, below every line above it.
    pub(super) fn swap_statement(&self, index: usize, text: String, splice: &mut Splice) {
        let lines = self.statement(index).lines.clone();

        splice.delete(lines.clone());
        splice.insert(lines.start, Insert::plain(text));
    }

    /// The comment lines right above statement `index`.
    pub(super) fn attached_text(&self, index: usize) -> &str {
        self.lines_text(self.prefix(index).attached)
    }

    /// The line after the last statement that writes the node at `path` or a node below it:
    /// where a new table below it goes. The end of the document when there is none.
    pub(super) fn end_of(&self, path: &[&str]) -> usize {
        self.statements()
            .iter()
            .rev()
            .find(|statement| statement.under(path))
            .map_or(self.line_count(), |statement| statement.lines.end)
    }

    /// The last key-value entry of the table at `path`, of `shape`: the last below it for a
    /// dotted table, the last in its section for the root or a `[header]` table.
    pub(super) fn last_pair(&self, path: &[&str], shape: Shape) -> Option<usize> {
        (0..self.statements().len()).rev().find(|&index| {
            let statement = self.statement(index);

            !statement.is_header()
                && match shape {
                    Shape::Dotted => statement.under(path),
                    _ => statement.in_section_of(path),
                }
        })
    }

    /// The spacing of the last key-value entry of the table at `path`, of `shape`, or the default
    /// when it has none.
    pub(super) fn sibling_spacing(&self, path: &[&str], shape: Shape) -> Spacing {
        self.last_pair(path, shape)
            .and_then(|index| self.spacing(index))
            .unwrap_or_default()
    }

    /// Where `text`, a new key-value line of the root or the `[header]` table at `path`, goes:
    /// after its last entry, or after its header when it has none. A root with no entry gets it
    /// above the first header and the comments that belong to it, a blank line between them.
    pub(super) fn pair_slot(&self, path: &[&str], text: String) -> (usize, Insert) {
        let plain = Insert::plain(text);
        let own_header = |statement: &Statement| {
            statement.is_header()
                && statement.keys.len() == path.len()
                && statement.in_section_of(path)
        };

        if let Some(index) = self.last_pair(path, Shape::Header) {
            return (self.statement(index).lines.end, plain);
        }

        if !path.is_empty() {
            let end = self
                .statements()
                .iter()
                .find(|statement| own_header(statement))
                .map_or(self.line_count(), |header| header.lines.end);

            return (end, plain);
        }

        if self.statements().is_empty() {
            return (self.line_count(), plain);
        }

        (self.prefix(0).attached.start, plain.spaced_after())
    }

    /// Whether a key-value entry of the root or the `[header]` table at `path` may be written in
    /// place of statement `anchor` once the statements marked `gone` are deleted: whether the
    /// last header left above it is that table's.
    pub(super) fn pair_fits_at(&self, path: &[&str], anchor: usize, gone: &[bool]) -> bool {
        let header = (0..anchor)
            .rev()
            .find(|&index| !gone[index] && self.statement(index).is_header());

        match header {
            None => path.is_empty(),
            Some(index) => {
                let header = self.statement(index);

                !path.is_empty() && header.keys.len() == path.len() && header.in_section_of(path)
            }
        }
    }

    /// Whether a header may be written in place of statement `anchor` once the statements marked
    /// `gone` are deleted: whether no key-value entry left below it would move into its table.
    pub(super) fn header_fits_at(&self, anchor: usize, gone: &[bool]) -> bool {
        (anchor + 1..self.statements().len())
            .find(|&index| !gone[index])
            .is_none_or(|index| self.statement(index).is_header())
    }

    /// Marks the statements of `indexes`.
    pub(super) fn mask(&self, indexes: &[usize]) -> Vec<bool> {
        let mut mask = vec![false; self.statements().len()];

        for &index in indexes {
            mask[index] = true;
        }

        mask
    }
}
