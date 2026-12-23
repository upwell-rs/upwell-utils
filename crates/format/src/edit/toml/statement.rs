//! The statements of a TOML document, the table headers and key-value entries, and the lines and
//! statement ids an edit names them by.

use std::ops::Range;

/// A step from a table to a node it holds: the key, borrowed from the parsed document or the
/// edit, and the index when the key holds an array of tables. In the path of an edit, a step
/// with no index names the whole array, a step with one a single table of it.
pub(super) type Step<'d> = (&'d str, Option<usize>);

/// The path `keys`, through no array of tables.
pub(super) fn steps<'p>(keys: &[&'p str]) -> Vec<Step<'p>> {
    keys.iter().map(|&key| (key, None)).collect()
}

/// The keys of `path`, without the indexes.
pub(super) fn keys<'p>(path: &[Step<'p>]) -> Vec<&'p str> {
    path.iter().map(|&(key, _)| key).collect()
}

/// The path `path` with `key` added.
pub(super) fn child<'p>(path: &[Step<'p>], key: &'p str) -> Vec<Step<'p>> {
    path.iter().copied().chain([(key, None)]).collect()
}

/// A line of the document, counted from 0. The line count names the end of the document.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) struct Line(usize);

impl Line {
    /// Line `index`.
    pub(super) const fn new(index: usize) -> Self {
        Self(index)
    }

    /// The number of the line, counted from 0.
    pub(super) const fn index(self) -> usize {
        self.0
    }

    /// The line after it.
    pub(super) const fn next(self) -> Self {
        Self(self.0 + 1)
    }
}

/// The lines of `lines`, in order.
pub(super) fn each(lines: Range<Line>) -> impl DoubleEndedIterator<Item = Line> {
    (lines.start.0..lines.end.0).map(Line)
}

/// A statement of a document's layout: its place in source order. Only the layout makes one, for
/// a statement it holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct StatementId(usize);

impl StatementId {
    /// The statement at `index` in source order.
    pub(super) const fn new(index: usize) -> Self {
        Self(index)
    }

    /// Its place in source order.
    pub(super) const fn index(self) -> usize {
        self.0
    }
}

/// A set of the statements of a layout.
pub(super) struct Marked(Vec<bool>);

impl Marked {
    /// The statements `ids` of a layout of `count` statements.
    pub(super) fn new(count: usize, ids: &[StatementId]) -> Self {
        let mut marked = vec![false; count];

        for id in ids {
            if let Some(mark) = marked.get_mut(id.0) {
                *mark = true;
            }
        }

        Self(marked)
    }

    /// Whether statement `id` is marked.
    pub(super) fn has(&self, id: StatementId) -> bool {
        self.0.get(id.0).copied().unwrap_or(false)
    }
}

/// What a statement writes.
pub(super) enum Kind {
    /// A table header, `[table]` or `[[array]]`.
    Header,
    /// A key-value entry: the bytes where its first key starts and its last key ends, and the
    /// bytes of its value.
    Pair {
        keys_start: usize,
        keys_end: usize,
        value: Range<usize>,
    },
}

/// A header or key-value entry of the document.
pub(super) struct Statement<'d> {
    /// The steps to the node it writes, from the root.
    steps: Vec<Step<'d>>,
    /// How many of `steps` lead to the table whose section holds it: all of them for a header,
    /// those to the table of the last header above it for a key-value entry.
    section: usize,
    /// What it writes.
    pub(super) kind: Kind,
    /// The lines it covers.
    pub(super) lines: Range<Line>,
}

impl<'d> Statement<'d> {
    /// The statement that writes the node at `steps`, in the section of the table at the first
    /// `section` of them, on `lines`.
    pub(super) const fn new(
        steps: Vec<Step<'d>>,
        section: usize,
        kind: Kind,
        lines: Range<Line>,
    ) -> Self {
        Self {
            steps,
            section,
            kind,
            lines,
        }
    }

    /// The number of keys of the path of the node it writes.
    pub(super) const fn depth(&self) -> usize {
        self.steps.len()
    }

    /// The number of keys of the path of the table whose section holds it.
    pub(super) const fn section_depth(&self) -> usize {
        self.section
    }

    /// Whether it writes the node at `path` or a node below it. A step of `path` with no index
    /// takes in every table of an array of tables.
    pub(super) fn under(&self, path: &[Step<'_>]) -> bool {
        self.steps.len() >= path.len()
            && self
                .steps
                .iter()
                .zip(path)
                .all(|((key, index), (at, at_index))| {
                    key == at && (at_index.is_none() || index == at_index)
                })
    }

    /// Whether it lies in the section of the table at `path`, a table of an array of tables
    /// only when `path` names it by its index.
    pub(super) fn in_section_of(&self, path: &[Step<'_>]) -> bool {
        self.section == path.len() && self.steps.iter().zip(path).all(|(step, at)| step == at)
    }

    /// Whether it is a header.
    pub(super) const fn is_header(&self) -> bool {
        matches!(self.kind, Kind::Header)
    }

    /// Whether it is the header of the table at `path`.
    pub(super) fn is_header_of(&self, path: &[Step<'_>]) -> bool {
        self.is_header() && self.steps.len() == path.len() && self.in_section_of(path)
    }

    /// Whether it is a key-value entry of the dotted table at `path`, written as dotted keys in
    /// the section of a table above it; an entry in the section of a `[header]` sub-table of the
    /// dotted table is not.
    pub(super) fn is_dotted_pair_of(&self, path: &[Step<'_>]) -> bool {
        !self.is_header() && self.section < path.len() && self.under(path)
    }

    /// The index, in the array of tables at depth `depth` of its path, of the table it belongs
    /// to.
    pub(super) fn index_at(&self, depth: usize) -> Option<usize> {
        self.steps.get(depth.checked_sub(1)?)?.1
    }
}
