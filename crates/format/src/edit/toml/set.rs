//! What setting a node changes in the text: a value replaced in place, an inline table merged
//! into, or a new entry or table written at the end of its table.

use std::ops::Range;

use toml_edit::Value as TomlValue;

use super::super::check::{Fault, not_a_map};
use super::super::{Value, tree};
use super::inline;
use super::layout::{Layout, Shape};
use super::render::{Style, header_text, inline as inline_value, pair_text, table_text};
use super::replace;
use super::splice::{Change, Insert, Splice};
use super::statement::{Line, Step, keys};
use super::verify::value_holds;
use crate::{Format, FormatError, Toml};

/// The reason for an edit the editor could not write into the document. The edit is refused
/// and the document stays as it was.
pub(super) const UNWRITABLE: &str = "the edit cannot be written into the document";

/// Why an edit is refused.
pub(super) enum Refusal {
    /// A node on the path is not a map.
    NotAMap,
    /// The value cannot be written.
    Fault(Fault),
    /// The editor could not lay the edit out in the document.
    Unwritable,
}

impl From<Fault> for Refusal {
    fn from(fault: Fault) -> Self {
        Self::Fault(fault)
    }
}

impl Refusal {
    /// The error for an edit at `path` refused this way.
    pub(super) fn into_error(self, path: &[&str]) -> FormatError {
        match self {
            Self::NotAMap => not_a_map(Toml::ID, path),
            Self::Fault(fault) => fault.into_error(Toml::ID, path),
            Self::Unwritable => Fault::new(UNWRITABLE).into_error(Toml::ID, path),
        }
    }
}

/// What setting the node at the non-empty `path` of `layout` to `value` changes. A value that
/// already holds `value` stays as it is, and a map set onto an inline table merges into it;
/// [`merge`](super::merge) merges a map into the other tables.
pub(super) fn set(
    layout: &Layout<'_>,
    path: &[Step<'_>],
    value: &Value,
) -> Result<Change, Refusal> {
    let Some(((last, _), parents)) = path.split_last() else {
        return Err(Refusal::Unwritable);
    };

    for depth in 0..parents.len() {
        let at = &path[..=depth];

        match layout.shape(at) {
            None => {
                let nested = tree::nest(&keys(&path[depth + 1..]), value);

                return insert(layout, &path[..depth], path[depth].0, &nested);
            }
            Some(Shape::Header | Shape::Implicit | Shape::Dotted) => {}
            Some(Shape::Inline) => {
                return set_inline(layout, at, &keys(&path[depth + 1..]), value);
            }
            Some(_) => return Err(Refusal::NotAMap),
        }
    }

    match layout.shape(path) {
        None => insert(layout, parents, last, value),
        Some(Shape::Value | Shape::Inline) => set_value(layout, path, value),
        Some(old) => replace::replace(layout, parents, last, old, value),
    }
}

/// What setting the value at `path` to `value` changes: nothing when it holds `value`, the
/// entries that differ for a map set onto an inline table, else the value.
fn set_value(layout: &Layout<'_>, path: &[Step<'_>], value: &Value) -> Result<Change, Refusal> {
    let (span, mut old) = parse_value(layout, path)?;

    if value_holds(&old, value) {
        return Ok(Change::Lines(Splice::new(layout.line_count())));
    }

    if let (Some(table), Value::Map(entries)) = (old.as_inline_table_mut(), value) {
        inline::merge(table, entries)?;

        return Ok(Change::Value {
            span,
            text: old.to_string(),
        });
    }

    Ok(Change::Value {
        span,
        text: inline_value(value)?.to_string(),
    })
}

/// What a set of `rest` below the inline table at `at` to `value` changes: the inline table,
/// written again with its spacing.
fn set_inline(
    layout: &Layout<'_>,
    at: &[Step<'_>],
    rest: &[&str],
    value: &Value,
) -> Result<Change, Refusal> {
    let (span, mut edited) = parse_value(layout, at)?;

    inline::set(&mut edited, rest, value)?;

    Ok(Change::Value {
        span,
        text: edited.to_string(),
    })
}

/// The place of the value at `at` and the value parsed from it, for an edit inside it.
pub(super) fn parse_value(
    layout: &Layout<'_>,
    at: &[Step<'_>],
) -> Result<(Range<usize>, TomlValue), Refusal> {
    let span = layout.value_span(at).ok_or(Refusal::Unwritable)?;
    let parsed = layout
        .text()
        .get(span.clone())
        .and_then(|text| text.parse::<TomlValue>().ok())
        .ok_or(Refusal::Unwritable)?;

    Ok((span, parsed))
}

/// What adding `key` = `value` to the table at `table`, which does not hold `key`, changes. A
/// dotted table gets dotted keys after its last one. The root or a `[header]` table gets a value
/// after its last entry and a map as a new `[header]` table after its last sub-table; a table
/// with no header of its own gets one, above its first sub-table, for a value.
fn insert(
    layout: &Layout<'_>,
    table: &[Step<'_>],
    key: &str,
    value: &Value,
) -> Result<Change, Refusal> {
    let shape = layout.shape(table).ok_or(Refusal::Unwritable)?;
    let mut splice = Splice::new(layout.line_count());

    match (shape, value) {
        (Shape::Dotted, _) => {
            let (line, text) = dotted_entry(layout, table, key, value)?;

            splice.insert(line, Insert::plain(text));
        }
        (_, Value::Map(entries)) => {
            let text = table_text(&keys(table), key, entries)?;

            splice.insert(layout.end_of(table), Insert::plain(text).spaced_before());
        }
        (Shape::Implicit, _) => {
            let first = layout
                .under(table)
                .first()
                .copied()
                .ok_or(Refusal::Unwritable)?;
            let text = header_text(table, Some((key, value)))?;
            let insert = Insert::plain(text).spaced_before().spaced_after();

            splice.insert(layout.prefix(first).attached.start, insert);
        }
        _ => {
            let text = header_pair_text(layout, table, shape, key, value)?;
            let (line, insert) = layout.pair_slot(table, text);

            splice.insert(line, insert);
        }
    }

    Ok(Change::Lines(splice))
}

/// The line that writes `key` = `value` in the root or the `[header]` table at `table`, of
/// `shape`, spaced like the last key-value entry of that table.
pub(super) fn header_pair_text(
    layout: &Layout<'_>,
    table: &[Step<'_>],
    shape: Shape,
    key: &str,
    value: &Value,
) -> Result<String, Refusal> {
    let spacing = layout.sibling_spacing(table, shape);

    Ok(pair_text(&spacing, &[key], value, Style::Header)?)
}

/// The lines that write `key` = `value` in the dotted table at `table`, and the line they go
/// before: after its last dotted key, spaced like it, with keys from the table whose section
/// holds that key.
pub(super) fn dotted_entry(
    layout: &Layout<'_>,
    table: &[Step<'_>],
    key: &str,
    value: &Value,
) -> Result<(Line, String), Refusal> {
    let last = layout
        .last_pair(table, Shape::Dotted)
        .ok_or(Refusal::Unwritable)?;
    let statement = layout.statement(last);
    let relative = table
        .get(statement.section_depth()..)
        .ok_or(Refusal::Unwritable)?;
    let keys: Vec<&str> = keys(relative).into_iter().chain([key]).collect();
    let spacing = layout.spacing(last).unwrap_or_default();
    let text = pair_text(&spacing, &keys, value, Style::Dotted)?;

    Ok((statement.lines.end, text))
}
