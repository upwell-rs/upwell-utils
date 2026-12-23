//! The change an edit makes to the text: a value replaced in place, or whole lines deleted and
//! new lines inserted between the others, which stay as they were.

use std::ops::Range;

use super::layout::{Layout, is_blank};
use super::statement::{Line, each};

/// What an edit changes in the text.
pub(super) enum Change {
    /// The value at `span` becomes `text`.
    Value { span: Range<usize>, text: String },
    /// Lines are deleted and inserted.
    Lines(Splice),
}

impl Change {
    /// The text of `layout` with the change made.
    pub(super) fn apply(self, layout: &Layout<'_>) -> String {
        match self {
            Self::Value { span, text } => {
                let mut edited = layout.text().to_string();

                edited.replace_range(span, &text);

                edited
            }
            Self::Lines(splice) => splice.apply(layout),
        }
    }
}

/// New lines, and whether a blank line separates them from the lines around them.
pub(super) struct Insert {
    text: String,
    blank_before: bool,
    blank_after: bool,
}

impl Insert {
    /// `text`, which ends in a line break, written as it is.
    pub(super) const fn plain(text: String) -> Self {
        Self {
            text,
            blank_before: false,
            blank_after: false,
        }
    }

    /// The same lines after a blank line, unless they start the document or follow one.
    pub(super) const fn spaced_before(mut self) -> Self {
        self.blank_before = true;

        self
    }

    /// The same lines before a blank line, unless they end the document or precede one.
    pub(super) const fn spaced_after(mut self) -> Self {
        self.blank_after = true;

        self
    }
}

/// Lines deleted from a document and lines inserted into it.
pub(super) struct Splice {
    deleted: Vec<bool>,
    inserts: Vec<(Line, Insert)>,
}

/// A piece of the edited document.
enum Piece<'t> {
    /// A line kept from the document.
    Line(&'t str),
    /// Where deleted lines were.
    Gap,
    /// New lines.
    Added(Insert),
}

impl Piece<'_> {
    /// Whether this is a kept blank line.
    fn is_blank_line(&self) -> bool {
        matches!(self, Self::Line(line) if is_blank(line))
    }
}

impl Splice {
    /// No change to a document of `lines` lines.
    pub(super) fn new(lines: usize) -> Self {
        Self {
            deleted: vec![false; lines],
            inserts: Vec::new(),
        }
    }

    /// Deletes the lines `lines`.
    pub(super) fn delete(&mut self, lines: Range<Line>) {
        for line in each(lines) {
            if let Some(deleted) = self.deleted.get_mut(line.index()) {
                *deleted = true;
            }
        }
    }

    /// Inserts `insert` before line `line`, after what was inserted there before; `line` is the
    /// end of the document.
    pub(super) fn insert(&mut self, line: Line, insert: Insert) {
        let at = self.inserts.partition_point(|(before, _)| *before <= line);

        self.inserts.insert(at, (line, insert));
    }

    /// The text of `layout` with the lines deleted and inserted. Where deleted lines leave blank
    /// lines at the start of the document or after a blank line, those blank lines go too.
    fn apply(self, layout: &Layout<'_>) -> String {
        let mut pieces = Vec::new();
        let mut inserts = self.inserts.into_iter().peekable();

        for line in each(Line::new(0)..layout.end().next()) {
            while let Some((_, insert)) = inserts.next_if(|(at, _)| *at <= line) {
                pieces.push(Piece::Added(insert));
            }

            match self.deleted.get(line.index()) {
                Some(true) => pieces.push(Piece::Gap),
                Some(false) => pieces.push(Piece::Line(layout.line(line))),
                None => {}
            }
        }

        write(&collapse(pieces))
    }
}

/// `pieces` without the gaps, and without the blank lines right after a gap that follows a
/// blank line or starts the document.
fn collapse(pieces: Vec<Piece<'_>>) -> Vec<Piece<'_>> {
    let mut kept: Vec<Piece<'_>> = Vec::new();
    let mut after_gap = false;

    for piece in pieces {
        match piece {
            Piece::Gap => after_gap = true,
            Piece::Line(line)
                if after_gap && is_blank(line) && kept.last().is_none_or(Piece::is_blank_line) => {}
            other => {
                after_gap = false;
                kept.push(other);
            }
        }
    }

    kept
}

/// The text of `pieces`, each insert separated from its neighbours as it asks.
fn write(pieces: &[Piece<'_>]) -> String {
    let mut text = String::new();
    let mut last_blank = false;

    for (at, piece) in pieces.iter().enumerate() {
        match piece {
            Piece::Line(line) => {
                text.push_str(line);
                last_blank = is_blank(line);
            }
            Piece::Added(insert) => {
                if !text.is_empty() && !text.ends_with('\n') {
                    text.push('\n');
                }

                if insert.blank_before && !text.is_empty() && !last_blank {
                    text.push('\n');
                }

                text.push_str(&insert.text);
                last_blank = false;

                if insert.blank_after
                    && pieces.get(at + 1).is_some_and(|next| !next.is_blank_line())
                {
                    text.push('\n');
                    last_blank = true;
                }
            }
            Piece::Gap => {}
        }
    }

    text
}
