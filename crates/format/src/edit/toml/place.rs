//! Where an edit deletes and writes lines: a statement with the comments that belong to it, the
//! end of a table's entries and of everything below it, and whether a line may go in a place
//! without moving other entries into another table.

use super::layout::{Layout, Shape};
use super::render::Spacing;
use super::splice::{Insert, Splice};
use super::statement::{Line, Marked, StatementId, Step};

impl<'d> Layout<'d> {
    /// Deletes statement `id` with the comment lines right above it. The lines above those, up
    /// to the statement before, go too when they hold no comment; comments above a blank line
    /// are not about the statement, so they stay.
    pub(super) fn drop_statement(&self, id: StatementId, splice: &mut Splice) {
        let prefix = self.prefix(id);

        if !prefix.detached_comments {
            splice.delete(prefix.detached);
        }

        splice.delete(prefix.attached.start..self.statement(id).lines.end);
    }

    /// Deletes the statements `ids` but `kept`, each with the comments that belong to it.
    pub(super) fn drop_statements(
        &self,
        ids: &[StatementId],
        kept: Option<StatementId>,
        splice: &mut Splice,
    ) {
        for &id in ids {
            if Some(id) != kept {
                self.drop_statement(id, splice);
            }
        }
    }

    /// Writes `text` in place of statement `id`, below every line above it.
    pub(super) fn swap_statement(&self, id: StatementId, text: String, splice: &mut Splice) {
        let lines = self.statement(id).lines.clone();

        splice.delete(lines.clone());
        splice.insert(lines.start, Insert::plain(text));
    }

    /// The comment lines right above statement `id`.
    pub(super) fn attached_text(&self, id: StatementId) -> &'d str {
        self.lines_text(self.prefix(id).attached)
    }

    /// The line after the last statement that writes the node at `path` or a node below it:
    /// where a new table below it goes. The end of the document when there is none.
    pub(super) fn end_of(&self, path: &[Step<'_>]) -> Line {
        self.ids()
            .rev()
            .map(|id| self.statement(id))
            .find(|statement| statement.under(path))
            .map_or(self.end(), |statement| statement.lines.end)
    }

    /// The last key-value entry of the table at `path`, of `shape`: the last of its dotted keys
    /// for a dotted table, the last in its section for the root or a `[header]` table.
    pub(super) fn last_pair(&self, path: &[Step<'_>], shape: Shape) -> Option<StatementId> {
        self.ids()
            .rev()
            .find(|&id| self.is_pair_of(id, path, shape))
    }

    /// The first of the dotted keys of the dotted table at `path`.
    pub(super) fn first_dotted_pair(&self, path: &[Step<'_>]) -> Option<StatementId> {
        self.ids()
            .find(|&id| self.is_pair_of(id, path, Shape::Dotted))
    }

    /// The spacing of the last key-value entry of the table at `path`, of `shape`, or the default
    /// when it has none.
    pub(super) fn sibling_spacing(&self, path: &[Step<'_>], shape: Shape) -> Spacing<'d> {
        self.last_pair(path, shape)
            .and_then(|id| self.spacing(id))
            .unwrap_or_default()
    }

    /// Where `text`, a new key-value line of the root or the `[header]` table at `path`, goes:
    /// after its last entry, or after its header when it has none. A root with no entry gets it
    /// above the first header and the comments that belong to it, a blank line between them.
    pub(super) fn pair_slot(&self, path: &[Step<'_>], text: String) -> (Line, Insert) {
        let plain = Insert::plain(text);
        let first = self.ids().next();

        if let Some(id) = self.last_pair(path, Shape::Header) {
            return (self.statement(id).lines.end, plain);
        }

        if !path.is_empty() {
            let end = self
                .ids()
                .map(|id| self.statement(id))
                .find(|statement| statement.is_header_of(path))
                .map_or(self.end(), |header| header.lines.end);

            return (end, plain);
        }

        match first {
            None => (self.end(), plain),
            Some(first) => (self.prefix(first).attached.start, plain.spaced_after()),
        }
    }

    /// Whether a key-value entry of the root or the `[header]` table at `path` may be written in
    /// place of statement `anchor` once the statements marked `gone` are deleted: whether the
    /// last header left above it is that table's.
    pub(super) fn pair_fits_at(
        &self,
        path: &[Step<'_>],
        anchor: StatementId,
        gone: &Marked,
    ) -> bool {
        let header = self
            .ids_before(anchor)
            .find(|&id| !gone.has(id) && self.statement(id).is_header());

        match header {
            None => path.is_empty(),
            Some(id) => !path.is_empty() && self.statement(id).is_header_of(path),
        }
    }

    /// Whether a header may be written in place of statement `anchor` once the statements marked
    /// `gone` are deleted: whether no key-value entry left below it would move into its table.
    pub(super) fn header_fits_at(&self, anchor: StatementId, gone: &Marked) -> bool {
        self.ids_after(anchor)
            .find(|&id| !gone.has(id))
            .is_none_or(|id| self.statement(id).is_header())
    }

    /// Whether statement `id` is a key-value entry of the table at `path`, of `shape`: one of its
    /// dotted keys for a dotted table, one in its section for the root or a `[header]` table.
    fn is_pair_of(&self, id: StatementId, path: &[Step<'_>], shape: Shape) -> bool {
        let statement = self.statement(id);

        match shape {
            Shape::Dotted => statement.is_dotted_pair_of(path),
            _ => !statement.is_header() && statement.in_section_of(path),
        }
    }
}
