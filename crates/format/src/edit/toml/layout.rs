//! The layout of a parsed TOML document: its lines and its statements, the table headers and
//! key-value entries, in the order the text writes them.

use std::ops::Range;

use toml_edit::{Document, Item, Table, Value as TomlValue};

use super::render::Spacing;

/// A step from a table to a table it holds: the key, and the index when the key holds an array
/// of tables.
pub(super) type Step = (String, Option<usize>);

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

/// What a statement writes.
pub(super) enum Kind {
    /// A table header, `[table]` or `[[array]]`.
    Header,
    /// A key-value entry: where its first key starts, where its last key ends, and its value.
    Pair {
        keys_start: usize,
        keys_end: usize,
        value: Range<usize>,
    },
}

/// A header or key-value entry of the document.
pub(super) struct Statement {
    /// The key path of the node it writes, from the root.
    pub(super) keys: Vec<String>,
    /// The table whose section holds it: its own table for a header, the table of the last
    /// header above it for a key-value entry.
    pub(super) table: Vec<Step>,
    /// What it writes.
    pub(super) kind: Kind,
    /// The lines it covers.
    pub(super) lines: Range<usize>,
}

impl Statement {
    /// Whether it writes the node at `path` or a node below it.
    pub(super) fn under(&self, path: &[&str]) -> bool {
        self.keys.len() >= path.len() && self.keys.iter().zip(path).all(|(key, at)| key == at)
    }

    /// Whether it lies in the section of the table at `path`, which is not inside an array of
    /// tables.
    pub(super) fn in_section_of(&self, path: &[&str]) -> bool {
        self.table.len() == path.len()
            && self
                .table
                .iter()
                .zip(path)
                .all(|((key, index), at)| index.is_none() && key == at)
    }

    /// Whether it is a header.
    pub(super) const fn is_header(&self) -> bool {
        matches!(self.kind, Kind::Header)
    }

    /// The index, in the array of tables at depth `depth` of its table, of the table it belongs to.
    pub(super) fn index_at(&self, depth: usize) -> Option<usize> {
        self.table.get(depth.checked_sub(1)?)?.1
    }
}

/// Which lines above a statement belong to it.
pub(super) struct Prefix {
    /// The lines up to the last blank line above the statement, which are not about it.
    pub(super) detached: Range<usize>,
    /// The comment lines right above the statement, which are about it.
    pub(super) attached: Range<usize>,
    /// Whether a comment is among the detached lines.
    pub(super) detached_comments: bool,
}

/// A parsed document's text, its lines and its statements in source order.
pub(super) struct Layout<'d> {
    text: &'d str,
    root: &'d Table,
    starts: Vec<usize>,
    statements: Vec<Statement>,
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

    /// Line `line`, with its line break.
    pub(super) fn line(&self, line: usize) -> &'d str {
        let start = self.starts[line];
        let end = self
            .starts
            .get(line + 1)
            .copied()
            .unwrap_or(self.text.len());

        &self.text[start..end]
    }

    /// The statements in source order.
    pub(super) fn statements(&self) -> &[Statement] {
        &self.statements
    }

    /// Statement `index`.
    pub(super) fn statement(&self, index: usize) -> &Statement {
        &self.statements[index]
    }

    /// The indexes of the statements that write the node at `path` or a node below it.
    pub(super) fn under(&self, path: &[&str]) -> Vec<usize> {
        (0..self.statements.len())
            .filter(|&index| self.statements[index].under(path))
            .collect()
    }

    /// What the node at `path` is, or `None` when the document has none there. A path through
    /// a value or an array of tables finds none.
    pub(super) fn shape(&self, path: &[&str]) -> Option<Shape> {
        let Some(item) = self.item(path) else {
            return path.is_empty().then_some(Shape::Root);
        };
        let shape = match item {
            Item::Table(table) if table.is_dotted() => Shape::Dotted,
            Item::Table(table) if table.is_implicit() => Shape::Implicit,
            Item::Table(_) => Shape::Header,
            Item::Value(TomlValue::InlineTable(_)) => Shape::Inline,
            Item::Value(_) => Shape::Value,
            Item::ArrayOfTables(array) => Shape::Tables(array.len()),
            Item::None => return None,
        };

        Some(shape)
    }

    /// The number of entries of the table at `path`.
    pub(super) fn entries(&self, path: &[&str]) -> usize {
        let table = match self.item(path) {
            Some(item) => item.as_table(),
            None => path.is_empty().then_some(self.root),
        };

        table.map_or(0, |table| table.iter().count())
    }

    /// The place in the text of the value at `path`.
    pub(super) fn value_span(&self, path: &[&str]) -> Option<Range<usize>> {
        self.item(path)?.as_value()?.span()
    }

    /// The lines above statement `index` that come after the statement before it.
    pub(super) fn prefix(&self, index: usize) -> Prefix {
        let start = index
            .checked_sub(1)
            .map_or(0, |before| self.statements[before].lines.end);
        let end = self.statements[index].lines.start;
        let split = (start..end)
            .rev()
            .find(|&line| is_blank(self.line(line)))
            .map_or(start, |blank| blank + 1);

        Prefix {
            detached: start..split,
            attached: split..end,
            detached_comments: (start..split).any(|line| !is_blank(self.line(line))),
        }
    }

    /// The text of the lines `lines`.
    pub(super) fn lines_text(&self, lines: Range<usize>) -> &'d str {
        let Some(start) = self.starts.get(lines.start) else {
            return "";
        };
        let end = self
            .starts
            .get(lines.end)
            .copied()
            .unwrap_or(self.text.len());

        &self.text[*start..end]
    }

    /// The whitespace around statement `index`'s keys and `=`, when it is a key-value entry.
    pub(super) fn spacing(&self, index: usize) -> Option<Spacing> {
        let statement = &self.statements[index];
        let Kind::Pair {
            keys_start,
            keys_end,
            value,
        } = &statement.kind
        else {
            return None;
        };
        let line_start = self.starts[statement.lines.start];
        let (before, after) = self.text[*keys_end..value.start].split_once('=')?;

        Some(Spacing::new(
            &self.text[line_start..*keys_start],
            before,
            after,
        ))
    }

    /// The item at the non-empty `path`, found through tables only.
    fn item(&self, path: &[&str]) -> Option<&'d Item> {
        let (last, parents) = path.split_last()?;
        let mut table = self.root;

        for segment in parents {
            table = table.get(segment)?.as_table()?;
        }

        table.get(last)
    }

    /// Adds the statements of `table`, at `steps`, whose section is that of the table at the
    /// first `header` steps.
    fn collect(&mut self, table: &'d Table, steps: &mut Vec<Step>, header: usize) -> Option<()> {
        for (key, item) in table.iter() {
            match item {
                Item::Value(value) => {
                    let leaf = table.key(key)?.span()?;

                    steps.push((key.to_string(), None));
                    self.push_pair(steps, header, leaf, value.span()?);
                    steps.pop();
                }
                Item::Table(child) => {
                    steps.push((key.to_string(), None));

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
                        steps.push((key.to_string(), Some(index)));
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
    fn push_header(&mut self, steps: &[Step], start: usize) {
        let line = self.line_of(start);

        self.statements.push(Statement {
            keys: keys_of(steps),
            table: steps.to_vec(),
            kind: Kind::Header,
            lines: line..line + 1,
        });
    }

    /// Adds the key-value entry of the node at `steps`, in the section of the table at the first
    /// `header` steps, with its last key at `leaf` and its value at `value`.
    fn push_pair(
        &mut self,
        steps: &[Step],
        header: usize,
        leaf: Range<usize>,
        value: Range<usize>,
    ) {
        let line = self.line_of(leaf.start);
        let line_start = self.starts[line];
        let indent = self.text[line_start..leaf.start].len()
            - self.text[line_start..leaf.start].trim_start().len();
        let last = self.line_of(value.end.saturating_sub(1).max(value.start));

        self.statements.push(Statement {
            keys: keys_of(steps),
            table: steps[..header].to_vec(),
            kind: Kind::Pair {
                keys_start: line_start + indent,
                keys_end: leaf.end,
                value,
            },
            lines: line..last + 1,
        });
    }

    /// The line that holds byte `offset`.
    fn line_of(&self, offset: usize) -> usize {
        self.starts
            .partition_point(|&start| start <= offset)
            .saturating_sub(1)
    }
}

/// Whether `line` holds only whitespace.
pub(super) fn is_blank(line: &str) -> bool {
    line.trim().is_empty()
}

/// The keys of `steps`.
fn keys_of(steps: &[Step]) -> Vec<String> {
    steps.iter().map(|(key, _)| key.clone()).collect()
}
