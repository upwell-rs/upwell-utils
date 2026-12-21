//! Setting a value: replacing an existing value's text, or adding an entry after the last one
//! of its table in its siblings' style.

use super::document::{NOT_A_FIELD, Walk};
use super::key::key;
use super::locate::{Table, Value as Located};
use super::replace::{Replacement, replacement};
use super::splice::Splices;
use crate::FormatError;
use crate::edit::Value;
use crate::edit::tree::nest;

/// The indentation of one level inside a new, empty table: `ron`'s own.
const INDENT: &str = "    ";

/// The splices that set the walk's path, the key `last` under the keys `parents`, to `value`,
/// creating missing tables, and what the edited text reads back as there; `None` when the
/// document already holds `value`.
pub(super) fn plan<'v>(
    walk: &Walk<'_>,
    last: &str,
    parents: &[&str],
    value: &'v Value,
) -> Result<Option<(Splices, &'v Value)>, FormatError> {
    let Some(root) = walk.root()? else {
        return Ok(Some((create(walk, &nest(walk.path, value))?, value)));
    };
    let mut table = walk.table(root)?.ok_or_else(|| walk.not_a_table())?;

    for (depth, segment) in parents.iter().enumerate() {
        let Some(found) = table.entry(segment) else {
            let below = walk.path.get(depth + 1..).unwrap_or_default();
            let splices = add(walk, &table, segment, &nest(below, value))?;

            return Ok(Some((splices, value)));
        };
        let child = found.value;

        table = walk.table(child)?.ok_or_else(|| walk.not_a_table())?;
    }

    match table.entry(last) {
        Some(found) => replace(walk, found.value, value),
        None => Ok(Some((add(walk, &table, last, value)?, value))),
    }
}

/// The document's first value, after whatever comments and attributes the text already holds.
fn create(walk: &Walk<'_>, value: &Value) -> Result<Splices, FormatError> {
    let text = walk.layout.text;
    let newline = walk.layout.newline();
    let separator = if text.is_empty() || text.ends_with('\n') {
        ""
    } else {
        newline
    };
    let mut splices = Splices::default();

    splices.insert(
        text.len(),
        format!("{separator}{}{newline}", walk.render(value, "")?),
    );

    Ok(splices)
}

/// Replaces the text of `old` with `value`, or `None` when it already holds `value`.
fn replace<'v>(
    walk: &Walk<'_>,
    old: Located,
    value: &'v Value,
) -> Result<Option<(Splices, &'v Value)>, FormatError> {
    let Some(Replacement { range, text, reads }) = replacement(walk, old, value)? else {
        return Ok(None);
    };
    let mut splices = Splices::default();

    splices.replace(range, text);

    Ok(Some((splices, reads)))
}

/// Adds `name: value` after the last entry of `table`, on a line of its own when the entries
/// are on lines of their own, with a trailing comma when the last entry has one.
fn add(walk: &Walk<'_>, table: &Table, name: &str, value: &Value) -> Result<Splices, FormatError> {
    let layout = walk.layout;
    let siblings = table
        .entries
        .iter()
        .map(|entry| layout.slice(entry.key.clone()))
        .collect::<Result<Vec<_>, _>>();
    let key =
        key(table.style, name, &walk.readable(siblings)?).ok_or_else(|| walk.shape(NOT_A_FIELD))?;
    let (Some(first), Some(last)) = (table.entries.first(), table.entries.last()) else {
        return add_first(walk, table, &key, value);
    };
    let newline = layout.newline();
    let indent = walk.readable(layout.indent(last.start()))?;
    let entry = format!("{key}: {}", walk.render(value, indent)?);
    let after = last.end;
    let between = walk.readable(layout.slice(table.head.end..first.start()))?;
    let mut splices = Splices::default();

    if !between.contains('\n') {
        match last.comma {
            Some(_) => splices.insert(after, format!(" {entry},")),
            None => splices.insert(after, format!(", {entry}")),
        }

        return Ok(splices);
    }

    let at = walk.readable(layout.line_break(after))?.unwrap_or(after);

    match last.comma {
        Some(_) => splices.insert(at, format!("{newline}{indent}{entry},")),
        None => {
            splices.insert(after, ",");
            splices.insert(at, format!("{newline}{indent}{entry}"));
        }
    }

    Ok(splices)
}

/// Adds the first entry of an empty map (a struct is never empty), one level deeper than the
/// line that opens it.
fn add_first(
    walk: &Walk<'_>,
    table: &Table,
    key: &str,
    value: &Value,
) -> Result<Splices, FormatError> {
    let layout = walk.layout;
    let newline = layout.newline();
    let outer = walk.readable(layout.indent(table.head.start))?;
    let inner = format!("{outer}{INDENT}");
    let entry = format!("{newline}{inner}{key}: {},", walk.render(value, &inner)?);
    let between = table.head.end..table.close.start;
    let empty = walk
        .readable(layout.slice(between.clone()))?
        .trim()
        .is_empty();
    let mut splices = Splices::default();

    if empty {
        splices.replace(between, format!("{entry}{newline}{outer}"));
    } else {
        splices.insert(table.head.end, entry);
    }

    Ok(splices)
}
