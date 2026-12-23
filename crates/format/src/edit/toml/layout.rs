//! The layout of a parsed TOML document: its lines and its statements, the table headers and
//! key-value entries, in the order the text writes them.

use std::ops::Range;

use toml_edit::{Document, Item, Table, Value as TomlValue};

use super::render::Spacing;
use super::statement::{Kind, Line, Marked, Statement, Step, each};

/// What a node of the document is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Shape {
    /// The document root.
    Root,
    /// A table with a `[header]` of its own.
    Header,
    /// A table with no header of its own, made by the headers of the tables below it.
    Implicit,
    /// A table written as dotted keys (`a.b = 1`).
    Dotted,
    /// An inline table (`{ a = 1 }`).
    Inline,
    /// An array of tables holding this many tables.
    Tables(usize),
    /// Any other value.
    Value,
}

/// A statement of a layout: its place in source order. Only the layout makes one, for a
/// statement it holds, so an id is never out of range of the layout that gave it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct StatementId(usize);

impl StatementId {
    /// The statement at `index` in source order.
    const fn new(index: usize) -> Self {
        Self(index)
    }

    /// Its place in source order.
    pub(super) const fn index(self) -> usize {
        self.0
    }
}

/// Which lines above a statement belong to it.
pub(super) struct Prefix {
    /// The lines up to the last blank line above the statement, which are not about it.
    pub(super) detached: Range<Line>,
    /// The comment lines right above the statement, which are about it.
    pub(super) attached: Range<Line>,
    /// Whether a comment is among the detached lines.
    pub(super) detached_comments: bool,
}

/// A parsed document's text, its lines and its statements in source order.
pub(super) struct Layout<'d> {
    text: &'d str,
    root: &'d Table,
    starts: Vec<usize>,
    statements: Vec<Statement<'d>>,
}

impl<'d> Layout<'d> {
    /// The layout of `document`, or `None` when the parser left a node without its place in the
    /// text.
    pub(super) fn of(document: &'d Document<String>) -> Option<Self> {
        let text = document.raw();
        let starts = std::iter::once(0)
            .chain(text.match_indices('\n').map(|(at, _)| at + 1))
            .filter(|&start| start < text.len())
            .collect();
        let mut layout = Self {
            text,
            root: document.as_table(),
            starts,
            statements: Vec::new(),
        };

        layout.collect(document.as_table(), &mut Vec::new(), 0)?;
        layout
            .statements
            .sort_by_key(|statement| statement.lines.start);

        Some(layout)
    }

    /// The text of the document.
    pub(super) const fn text(&self) -> &'d str {
        self.text
    }

    /// The number of lines.
    pub(super) const fn line_count(&self) -> usize {
        self.starts.len()
    }

    /// The end of the document, after its last line.
    pub(super) const fn end(&self) -> Line {
        Line::new(self.starts.len())
    }

    /// Line `line`, with its line break; empty past the end of the document.
    pub(super) fn line(&self, line: Line) -> &'d str {
        self.lines_text(line..line.next())
    }

    /// The ids of the statements, in source order.
    pub(super) fn ids(&self) -> impl DoubleEndedIterator<Item = StatementId> + use<> {
        (0..self.statements.len()).map(StatementId::new)
    }

    /// The ids of the statements before statement `id`, nearest first.
    pub(super) fn ids_before(&self, id: StatementId) -> impl Iterator<Item = StatementId> + use<> {
        (0..id.index()).rev().map(StatementId::new)
    }

    /// The ids of the statements after statement `id`, in source order.
    pub(super) fn ids_after(&self, id: StatementId) -> impl Iterator<Item = StatementId> + use<> {
        (id.index() + 1..self.statements.len()).map(StatementId::new)
    }

    /// Statement `id`, which this layout made.
    pub(super) fn statement(&self, id: StatementId) -> &Statement<'d> {
        &self.statements[id.index()]
    }

    /// The statements `ids`, marked.
    pub(super) fn mark(&self, ids: &[StatementId]) -> Marked {
        Marked::new(self.statements.len(), ids)
    }

    /// The ids of the statements that write the node at `path` or a node below it.
    pub(super) fn under(&self, path: &[Step<'_>]) -> Vec<StatementId> {
        self.ids()
            .filter(|&id| self.statement(id).under(path))
            .collect()
    }

    /// What the node at `path` is, or `None` when the document has none there. A path through
    /// a value, or through an array of tables by a step with no index, finds none; a table of an
    /// array of tables is a `[header]` table.
    pub(super) fn shape(&self, path: &[Step<'_>]) -> Option<Shape> {
        if path.last().is_some_and(|(_, index)| index.is_some()) {
            return self.table(path).map(|_| Shape::Header);
        }

        match self.item(path) {
            Some(item) => item_shape(item),
            None => path.is_empty().then_some(Shape::Root),
        }
    }

    /// The number of entries of the table at `path`.
    pub(super) fn entries(&self, path: &[Step<'_>]) -> usize {
        self.table(path).map_or(0, |table| table.iter().count())
    }

    /// The keys of the table at `path`, in the order the document holds them.
    pub(super) fn keys(&self, path: &[Step<'_>]) -> Vec<&'d str> {
        self.table(path)
            .map(|table| table.iter().map(|(key, _)| key).collect())
            .unwrap_or_default()
    }

    /// The place in the text of the value at `path`.
    pub(super) fn value_span(&self, path: &[Step<'_>]) -> Option<Range<usize>> {
        self.item(path)?.as_value()?.span()
    }

    /// The lines above statement `id` that come after the statement before it.
    pub(super) fn prefix(&self, id: StatementId) -> Prefix {
        let start = self
            .ids_before(id)
            .next()
            .map_or(Line::new(0), |before| self.statement(before).lines.end);
        let end = self.statement(id).lines.start;
        let split = each(start..end)
            .rev()
            .find(|&line| is_blank(self.line(line)))
            .map_or(start, Line::next);

        Prefix {
            detached: start..split,
            attached: split..end,
            detached_comments: each(start..split).any(|line| !is_blank(self.line(line))),
        }
    }

    /// The text of the lines `lines`.
    pub(super) fn lines_text(&self, lines: Range<Line>) -> &'d str {
        let start = self.start_of(lines.start);
        let end = self.start_of(lines.end).max(start);

        self.text.get(start..end).unwrap_or_default()
    }

    /// The whitespace around statement `id`'s keys and `=`, when it is a key-value entry.
    pub(super) fn spacing(&self, id: StatementId) -> Option<Spacing<'d>> {
        let statement = self.statement(id);
        let Kind::Pair {
            keys_start,
            keys_end,
            value,
        } = &statement.kind
        else {
            return None;
        };
        let line_start = self.start_of(statement.lines.start);
        let (before, after) = self.text.get(*keys_end..value.start)?.split_once('=')?;

        Some(Spacing::new(
            self.text.get(line_start..*keys_start)?,
            before,
            after,
        ))
    }

    /// The item at the non-empty `path`, whose last step has no index, found through tables
    /// only.
    fn item(&self, path: &[Step<'_>]) -> Option<&'d Item> {
        let ((last, index), parents) = path.split_last()?;

        if index.is_some() {
            return None;
        }

        self.table(parents)?.get(last)
    }

    /// The table, not inline, at `path`: the root for an empty one.
    fn table(&self, path: &[Step<'_>]) -> Option<&'d Table> {
        let mut table = self.root;

        for &(key, index) in path {
            let item = table.get(key)?;

            table = match index {
                None => item.as_table()?,
                Some(index) => item.as_array_of_tables()?.get(index)?,
            };
        }

        Some(table)
    }

    /// Adds the statements of `table`, at `steps`, whose section is that of the table at the
    /// first `header` steps.
    fn collect(
        &mut self,
        table: &'d Table,
        steps: &mut Vec<Step<'d>>,
        header: usize,
    ) -> Option<()> {
        for (key, item) in table.iter() {
            match item {
                Item::Value(value) => {
                    let leaf = table.key(key)?.span()?;

                    steps.push((key, None));
                    self.push_pair(steps, header, leaf, value.span()?)?;
                    steps.pop();
                }
                Item::Table(child) => {
                    steps.push((key, None));

                    if child.is_dotted() {
                        self.collect(child, steps, header)?;
                    } else {
                        if !child.is_implicit() {
                            self.push_header(steps, child.span()?.start);
                        }

                        self.collect(child, steps, steps.len())?;
                    }

                    steps.pop();
                }
                Item::ArrayOfTables(array) => {
                    for (index, child) in array.iter().enumerate() {
                        steps.push((key, Some(index)));
                        self.push_header(steps, child.span()?.start);
                        self.collect(child, steps, steps.len())?;
                        steps.pop();
                    }
                }
                Item::None => {}
            }
        }

        Some(())
    }

    /// Adds the header of the table at `steps`, which starts at byte `start`.
    fn push_header(&mut self, steps: &[Step<'d>], start: usize) {
        let line = self.line_of(start);

        self.statements.push(Statement::new(
            steps.to_vec(),
            steps.len(),
            Kind::Header,
            line..line.next(),
        ));
    }

    /// Adds the key-value entry of the node at `steps`, in the section of the table at the first
    /// `header` steps, with its last key at `leaf` and its value at `value`.
    fn push_pair(
        &mut self,
        steps: &[Step<'d>],
        header: usize,
        leaf: Range<usize>,
        value: Range<usize>,
    ) -> Option<()> {
        let line = self.line_of(leaf.start);
        let line_start = self.start_of(line);
        let keys = self.text.get(line_start..leaf.start)?;
        let indent = keys.len() - keys.trim_start().len();
        let last = self.line_of(value.end.saturating_sub(1).max(value.start));
        let kind = Kind::Pair {
            keys_start: line_start + indent,
            keys_end: leaf.end,
            value,
        };

        self.statements.push(Statement::new(
            steps.to_vec(),
            header,
            kind,
            line..last.next(),
        ));

        Some(())
    }

    /// The byte where line `line` starts: the length of the text past the last line.
    fn start_of(&self, line: Line) -> usize {
        self.starts
            .get(line.index())
            .copied()
            .unwrap_or(self.text.len())
    }

    /// The line that holds byte `offset`.
    fn line_of(&self, offset: usize) -> Line {
        Line::new(
            self.starts
                .partition_point(|&start| start <= offset)
                .saturating_sub(1),
        )
    }
}

/// What `item` is, or `None` for an item that is no node.
fn item_shape(item: &Item) -> Option<Shape> {
    match item {
        Item::Table(table) if table.is_dotted() => Some(Shape::Dotted),
        Item::Table(table) if table.is_implicit() => Some(Shape::Implicit),
        Item::Table(_) => Some(Shape::Header),
        Item::Value(TomlValue::InlineTable(_)) => Some(Shape::Inline),
        Item::Value(_) => Some(Shape::Value),
        Item::ArrayOfTables(array) => Some(Shape::Tables(array.len())),
        Item::None => None,
    }
}

/// Whether `line` holds only whitespace.
pub(super) fn is_blank(line: &str) -> bool {
    line.trim().is_empty()
}
